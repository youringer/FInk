//! ICC-CE `MW_PPT.cs` 端口：PPT 联动（ROT/COM/Agent 架构）。
//!
//! 对应 ICC-CE MainWindow 中的 PPT 幻灯片放映检测、翻页、墨迹跟随保存、
//! 放映开始/结束事件、PPT 管理器初始化等。

use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicBool;
use anyhow::{bail, Result};
use fink_scene::ppt::{PptLink, PptController, SlideInfo, LinkState, PptBackend};
use fink_platform::ppt::{RotPptController, ComPptController};

/// PPT 链接模式（对应 ICC-CE PPTLinkMode）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PPTLinkMode {
    Rot,
    Com,
    Agent,
}

/// PPT 状态
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PPTState {
    Idle,
    Connected,
    SlideShowActive,
    Lost,
}

/// 幻灯片页键（对应 ICC-CE PptPageKey）
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PptPageKey {
    pub position: usize,
    pub slide_id: Option<i32>,
}

impl PptPageKey {
    pub fn at(position: usize, slide_id: Option<i32>) -> Self {
        Self { position, slide_id }
    }
}

use crate::canvas_view::CanvasView;

/// 对应 ICC-CE InitializePPTService：初始化 PPT 联动服务
pub fn init(view: &mut CanvasView) {
    view.ppt_service = Some(PptService::new());
}

/// PPT 联动服务状态（挂载到 CanvasView，随主窗口生命周期）
pub struct PptService {
    /// 链接模式
    pub link_mode: PPTLinkMode,
    /// 是否支持 WPS
    pub support_wps: bool,
    /// 是否跳过动画翻页
    pub skip_animations: bool,
    /// 是否启用 PPT 支持
    pub powerpoint_support: bool,
    /// 是否增强 PowerPoint
    pub enable_enhancement: bool,
    /// 当前 PPT 状态
    pub state: PPTState,
    /// 当前放映页码（0-based）
    pub current_slide_index: usize,
    /// 总页数
    pub total_slides: usize,
    /// 演示文稿名称
    pub presentation_name: Option<String>,
    /// 放映结束重入保护
    pub is_entered_slide_show_end: AtomicBool,
    /// 进入 PPT 放映前的浮动栏形态
    pub floating_bar_folded_before_ppt: bool,
    /// 长按翻页定时器状态
    pub long_press_timer_active: bool,
    pub long_press_is_next: bool,
    /// 最后一次播放页码
    pub last_playback_page: i32,
    /// 当前放映位置
    pub current_show_position: i32,
    /// 幻灯片页表（SlideID 映射）
    pub slide_ids: Vec<i32>,
    /// 已确认的页表
    pub confirmed_slide_ids: Vec<i32>,
    /// 存档页（位置 -> 墨迹字节）
    pub archive_pages: HashMap<i32, Vec<u8>>,
    /// 未认领的存档页
    pub unclaimed_archive_pages: HashSet<i32>,
    /// 真实 COM/ROT 控制器（ROT 查找已运行的 PowerPoint，Com 创建新实例）
    pub controller: Option<RotPptController>,
}

impl PptService {
    pub fn new() -> Self {
        Self {
            link_mode: PPTLinkMode::Rot,
            support_wps: false,
            skip_animations: false,
            powerpoint_support: false,
            enable_enhancement: false,
            state: PPTState::Idle,
            current_slide_index: 0,
            total_slides: 0,
            presentation_name: None,
            is_entered_slide_show_end: AtomicBool::new(false),
            floating_bar_folded_before_ppt: false,
            long_press_timer_active: false,
            long_press_is_next: true,
            last_playback_page: 0,
            current_show_position: 0,
            slide_ids: Vec::new(),
            confirmed_slide_ids: Vec::new(),
            archive_pages: HashMap::new(),
            unclaimed_archive_pages: HashSet::new(),
            controller: None,
        }
    }

    /// 对应 ICC-CE InitializePPTManagers：初始化 PPT 管理器
    pub fn initialize(&mut self, link_mode: PPTLinkMode, support_wps: bool) {
        self.link_mode = link_mode;
        self.support_wps = support_wps;
        self.state = PPTState::Connected;
    }

    /// 对应 ICC-CE StartPPTMonitoring：启动 PPT 监控
    pub fn start_monitoring(&mut self) {
        if self.powerpoint_support {
            self.state = PPTState::Connected;
        }
    }

    /// 对应 ICC-CE StopPPTMonitoring：停止 PPT 监控
    pub fn stop_monitoring(&mut self) {
        self.state = PPTState::Idle;
    }

    /// 对应 ICC-CE DetectPPT：检测当前是否有正在放映的 PowerPoint（通过 ROT/COM）
    pub fn detect(&mut self) -> Result<bool> {
        match &mut self.controller {
            Some(ctrl) => ctrl.detect().map(|found| {
                self.state = if found {
                    PPTState::Connected
                } else {
                    PPTState::Idle
                };
                found
            }),
            None => Ok(false),
        }
    }

    /// 对应 ICC-CE CurrentPPTSlide：获取当前幻灯片信息（通过 ROT/COM）
    pub fn current_slide(&mut self) -> Result<SlideInfo> {
        match &mut self.controller {
            Some(ctrl) => {
                let info = ctrl.current_slide()?;
                self.current_slide_index = info.index;
                self.total_slides = info.total;
                self.presentation_name = Some(info.key.clone());
                Ok(info)
            }
            None => bail!("PPT ROT 控制器未就绪"),
        }
    }

    /// 对应 ICC-CE NavigatePPT：翻页（delta 为 +1/-1，通过 ROT/COM 调用）
    pub fn navigate(&mut self, delta: i32) -> Result<()> {
        match &mut self.controller {
            Some(ctrl) => {
                ctrl.navigate(delta)?;
                // 翻页后刷新当前页信息
                let _ = self.current_slide();
                Ok(())
            }
            None => bail!("PPT ROT 控制器未就绪"),
        }
    }

    /// 对应 ICC-CE RefreshPPTPageKeyHook：刷新 PageUp/PageDown 钩子
    pub fn should_install_page_key_hook(
        &self,
        enable_hook: bool,
        in_presentation_mode: bool,
        is_in_slideshow: bool,
        is_external_active: bool,
    ) -> bool {
        enable_hook
            && in_presentation_mode
            && is_in_slideshow
            && !is_external_active
    }

    /// 对应 ICC-CE CurrentPPTSlideIndex：当前 PPT 幻灯片索引（0-based）
    pub fn current_index(&self) -> usize {
        if self.current_show_position > 0 {
            (self.current_show_position - 1) as usize
        } else {
            0
        }
    }

    /// 对应 ICC-CE SaveShowCanvas：保存当前画布墨迹到幻灯片
    pub fn save_show_canvas(&mut self, position: i32, stroke_bytes: Vec<u8>) {
        if position > 0 {
            self.archive_pages.insert(position, stroke_bytes);
        }
    }

    /// 对应 ICC-CE LoadPptShowArchiveAsync：加载 PPT 墨迹存档
    pub fn load_archive_page(&self, position: i32) -> Option<&Vec<u8>> {
        self.archive_pages.get(&position)
    }

    /// 对应 ICC-CE ClaimArchivePage：认领存档页
    pub fn claim_archive_page(&mut self, position: i32) {
        if let Some(bytes) = self.archive_pages.get(&position) {
            self.unclaimed_archive_pages.remove(&position);
        }
    }
}

/// 对应 ICC-CE PptSlideMap：幻灯片页表
#[derive(Clone, Debug, Default)]
pub struct PptSlideMap {
    pub ids: Vec<Option<i32>>,
    pub complete: bool,
}

// ============================================================================
// SafePptController：安全的 PPT 控制器包装器
//
// 避免在启动时初始化 COM 库（CoInitialize），防止在 GPUI 窗口回调
// 线程中导致 Segmentation fault。需要时再动态创建 RotPptController。
// ============================================================================

/// 安全的 PPT 控制器：内部持有 Option<RotPptController>，
/// 不在构造时初始化 COM，避免启动崩溃。
pub struct SafePptController {
    inner: Option<RotPptController>,
}

impl SafePptController {
    pub fn new() -> Self {
        Self { inner: None }
    }

    /// 懒加载：首次需要 PPT 时创建 RotPptController（初始化 COM）。
    pub fn ensure_loaded(&mut self) -> Result<()> {
        if self.inner.is_none() {
            self.inner = Some(RotPptController::new()?);
        }
        Ok(())
    }

    pub fn is_loaded(&self) -> bool {
        self.inner.is_some()
    }
}

impl Default for SafePptController {
    fn default() -> Self {
        Self::new()
    }
}

impl PptController for SafePptController {
    fn backend(&self) -> PptBackend {
        PptBackend::Rot
    }

    fn detect(&self) -> Result<bool> {
        match &self.inner {
            Some(ctrl) => ctrl.detect(),
            None => Ok(false),
        }
    }

    fn current_slide(&self) -> Result<SlideInfo> {
        match &self.inner {
            Some(ctrl) => ctrl.current_slide(),
            None => bail!("PPT 控制器未初始化，请先启用 PPT 联动"),
        }
    }

    fn navigate(&self, delta: i32) -> Result<()> {
        match &self.inner {
            Some(ctrl) => ctrl.navigate(delta),
            None => bail!("PPT 控制器未初始化，请先启用 PPT 联动"),
        }
    }
}

impl PptSlideMap {
    pub fn key(&self, index: usize) -> Option<i32> {
        self.ids.get(index).copied().flatten()
    }
}
