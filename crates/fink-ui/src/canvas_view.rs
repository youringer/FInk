//! 批注画布视图
//!
//! - 用 GPUI canvas 原语 + PathBuilder 自绘墨迹（不依赖任何现成绘图控件）
//! - 鼠标事件走 GPUI；触摸/手写笔走 fink-platform 的 Win32 通道（绕开 GPUI 触摸缺口）
//! - 笔迹一律存世界坐标，渲染时经 ViewTransform 变换；网格随视图缩放平移
//! - 落笔实时用轻量平滑 + 墨迹预测，抬笔用高质量平滑重算

use std::path::Path;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

use gpui::{
    canvas, div, prelude::*, App, Bounds, Context, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PathBuilder, Point, Render, Rgba, ScrollDelta,
    ScrollEvent, Window,
};

/// 从 ScrollDelta 提取 (x, y) 的 f32 值
fn scroll_delta_xy(delta: &ScrollDelta) -> (f32, f32) {
    match delta {
        ScrollDelta::Pixels(p) => (p.x.as_f32(), p.y.as_f32()),
        ScrollDelta::Lines(p) => (p.x, p.y),
    }
}

use fink_ink::{
    erase_by_point, erase_by_stroke, pressure::PenConfig, smooth_stroke,
    stroke_model::ModelerConfig, EraseResult, SmoothConfig, Stroke, StrokeModeler,
    StrokePoint, StrokeStyle,
};
use fink_render::{stroke_to_paths, style_opacity};
use fink_platform::{Gesture, GestureConfig, GestureRecognizer, PointerReceiver, ppt::RotPptController};
use fink_scene::{
    encode_gif, fade_alpha, AppSettings, CanvasDoc, CountdownTimer, IndexedFrame,
    InkDocument, NamePicker, PptLink, SlideInfo, ViewTransform,
};

use crate::theme::{Theme, PALETTE};

/// 当前工具
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// 选择/套索：在批注层选中已有笔迹（对应 ICC-CE builtin.select，AnnotationOnly 显隐规则）。
    Select,
    /// 光标/鼠标：不书写，画布区笔输入透传给下层应用（可点选、拖动下层窗口）。
    /// 始终显示（对应 ICC-CE builtin.cursor，AlwaysShow 显隐规则）。
    Cursor,
    Pen,
    Brush,
    Highlighter,
    Laser,
    Eraser,
    Line,
    Arrow,
    Dashed,
    Parallel,
    Rectangle,
    Circle,
    Ellipse,
    Axis2D,
}

impl Tool {
    pub fn label(&self) -> &'static str {
        match self {
            Tool::Select => "选择",
            Tool::Cursor => "光标",
            Tool::Pen => "硬笔",
            Tool::Brush => "软笔",
            Tool::Highlighter => "荧光",
            Tool::Laser => "激光",
            Tool::Eraser => "橡皮",
            Tool::Line => "直线",
            Tool::Arrow => "箭头",
            Tool::Dashed => "虚线",
            Tool::Parallel => "平行线",
            Tool::Rectangle => "矩形",
            Tool::Circle => "正圆",
            Tool::Ellipse => "椭圆",
            Tool::Axis2D => "坐标系",
        }
    }

    /// 是否为两点锚定的几何工具（不含选择/光标，它们不产生笔迹）
    pub fn is_shape(&self) -> bool {
        matches!(
            self,
            Tool::Line | Tool::Arrow | Tool::Dashed | Tool::Parallel
                | Tool::Rectangle | Tool::Circle | Tool::Ellipse | Tool::Axis2D
        )
    }

    fn to_shape_kind(&self) -> Option<fink_ink::ShapeTool> {
        match self {
            Tool::Line => Some(fink_ink::ShapeTool::Line),
            Tool::Arrow => Some(fink_ink::ShapeTool::Arrow),
            Tool::Dashed => Some(fink_ink::ShapeTool::DashedLine),
            Tool::Parallel => Some(fink_ink::ShapeTool::Parallel),
            Tool::Rectangle => Some(fink_ink::ShapeTool::Rectangle),
            Tool::Circle => Some(fink_ink::ShapeTool::Circle),
            Tool::Ellipse => Some(fink_ink::ShapeTool::Ellipse),
            Tool::Axis2D => Some(fink_ink::ShapeTool::Axis2D),
            _ => None,
        }
    }
}

/// 橡皮模式：点擦（局部打断）/ 笔画擦（整条删除）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EraseMode {
    Point,
    Stroke,
}

/// 回放播放状态
struct PlaybackState {
    frames: Vec<Vec<Stroke>>,
    index: usize,
    last_advance: Instant,
}

/// 画布视图状态
pub struct CanvasView {
    /// 多页画布文档（笔迹存世界坐标）
    pub doc: CanvasDoc,
    /// 正在书写的笔迹（世界坐标）
    drawing: Option<Stroke>,
    /// 笔迹建模器（实时平滑 + 预测）
    modeler: StrokeModeler,
    /// 当前工具
    pub tool: Tool,
    /// 当前颜色 ARGB
    pub color: u32,
    /// 基础笔宽
    pub width: f32,
    /// 压感/笔锋参数
    pen_cfg: PenConfig,
    /// 采样序号
    next_id: u64,
    /// Win32 指针事件接收端（触摸/笔）
    pointer_rx: Option<PointerReceiver>,
    /// 性能统计：上一帧笔迹段数
    last_segments: usize,
    /// 几何工具起点锚点（世界坐标）
    shape_anchor: Option<(f32, f32)>,
    /// 几何工具当前终点（世界坐标）
    last_shape_end: Option<(f32, f32)>,
    /// 重做栈（撤销的笔迹暂存于此）
    redo_stack: Vec<Stroke>,
    /// 深浅色主题
    pub dark_mode: bool,
    /// 视图变换（平移/缩放/旋转）
    pub view: ViewTransform,
    /// 是否显示背景网格
    pub show_grid: bool,
    /// 橡皮模式
    pub erase_mode: EraseMode,
    /// 回放状态（Some 时画面显示回放帧）
    playback: Option<PlaybackState>,
    /// 多指手势识别器
    pub gestures: GestureRecognizer,
    /// 倒计时器（教学工具）
    pub countdown: CountdownTimer,
    /// 随机点名器（教学工具）
    pub name_picker: Option<NamePicker>,
    /// 抽奖结果展示
    pub last_picked: Option<String>,
    /// 倒计时到点是否已提示（避免每帧重复通知）
    countdown_announced: bool,
    /// 上次倒计时刷新时刻（毫秒）
    last_countdown_tick: f64,
    /// 上次自动保存时刻（毫秒）
    last_autosave_ms: f64,
    /// 激光笔迹创建时刻（笔迹 id → 毫秒），用于淡出
    laser_created: std::collections::HashMap<u64, f64>,
    /// 抬笔时自动把手绘图形美化为规整图形
    pub auto_beautify: bool,
    /// 状态栏提示文案
    pub status: String,
    /// 窗口句柄（地址值），用于悬浮覆盖层形态切换
    pub hwnd: usize,
    /// 是否处于定格（页面冻结）状态：冻结后禁止新书写，切到光标模式
    pub frozen: bool,
    /// 当前窗口形态
    pub window_mode: fink_platform::WindowMode,
    /// 是否处于批注模式（覆盖层接收笔/触摸）
    pub annotating: bool,
    /// PPT 联动控制器（ROT 模式，查找已运行的 PowerPoint）
    pub ppt_controller: Option<RotPptController>,
    /// PPT 联动状态机
    pub ppt_link: PptLink<RotPptController>,
    /// 是否在 PPT 放映模式下（用于显隐 PPTOnly 工具栏按钮）
    pub ppt_active: bool,
    /// 上次 PPT 轮询时刻（毫秒），用于限制联动检测频率
    last_ppt_poll_ms: f64,
    /// 是否显示设置面板
    pub show_settings: bool,
    /// 设置面板绑定的配置副本
    pub settings: AppSettings,
    /// 手势模式总开关（对应 ICC-CE builtin.gesture，独立边框段）
    pub gesture_enabled: bool,
    /// 更新检查结果回传通道
    update_rx: Option<std::sync::mpsc::Receiver<String>>,
    /// 更新状态文案
    pub update_status: String,
    /// 工具栏展开/收起动效（共用时间轴，可打断倒放）
    pub toolbar_anim: crate::animation::Timeline,
    /// 工具栏是否处于收起态
    pub toolbar_collapsed: bool,
    /// 端点吸附开关
    pub snap_enabled: bool,
    /// 悬浮窗拦截规则
    pub block_rules: Vec<fink_platform::BlockRule>,
    /// 置顶投票
    pub topmost_vote: fink_platform::TopmostVote,
    /// 拦截功能开关
    pub blocker_enabled: bool,
    /// 上次前台窗口标题（避免重复处理）
    last_foreground_title: String,
    /// 精简工具栏二级菜单状态
    pub toolbar_state: crate::toolbar::ToolbarState,
    /// 白板内嵌视频展台是否显示
    pub exhibit_open: bool,
    /// 视频展台定格
    pub exhibit_frozen: bool,
    /// 视频展台最近抓取的画面（BMP 路径，带序号避免图片缓存）
    pub exhibit_frame: Option<std::path::PathBuf>,
    /// 展台采集错误提示
    pub exhibit_error: Option<String>,
    exhibit_frame_seq: u64,
    /// 上次展台刷新时刻（毫秒）
    last_exhibit_refresh: f64,
    /// 上次拦截检测时刻
    last_blocker_check: f64,
    /// 系统托盘图标（持有到窗口关闭）
    tray: Option<fink_platform::TrayIcon>,
}

impl CanvasView {
    pub fn hwnd(&self) -> usize { self.hwnd }

    pub fn new(pointer_rx: Option<PointerReceiver>) -> Self {
        let mut view = Self {
            doc: CanvasDoc::new(),
            drawing: None,
            modeler: StrokeModeler::new(ModelerConfig::default()),
            tool: Tool::Pen,
            color: PALETTE[0],
            width: 4.0,
            pen_cfg: PenConfig::default(),
            next_id: 1,
            pointer_rx,
            last_segments: 0,
            shape_anchor: None,
            last_shape_end: None,
            redo_stack: Vec::new(),
            dark_mode: false,
            view: ViewTransform::new(),
            show_grid: true,
            erase_mode: EraseMode::Point,
            playback: None,
            gestures: GestureRecognizer::new(GestureConfig::default()),
            countdown: CountdownTimer::new(60),
            name_picker: None,
            last_picked: None,
            countdown_announced: false,
            last_countdown_tick: 0.0,
            last_autosave_ms: 0.0,
            laser_created: std::collections::HashMap::new(),
            auto_beautify: false,
            status: "就绪".to_string(),
            hwnd: 0,
            frozen: false,
            // 启动时 main.rs 已切到 Overlay 并解除穿透，内部状态须与之保持一致，
            // 否则渲染走 FloatingBar 分支、工具栏点位与命中测试错位。
            window_mode: fink_platform::WindowMode::Overlay,
            annotating: true,
            show_settings: false,
            settings: AppSettings::default(),
            gesture_enabled: true,
            update_rx: None,
            update_status: "未检查更新".to_string(),
            toolbar_anim: crate::animation::Timeline::started_open(
                crate::animation::BASE_DURATION_MS,
            ),
            toolbar_collapsed: false,
            snap_enabled: true,
            block_rules: fink_platform::default_rules(),
            topmost_vote: fink_platform::TopmostVote::default(),
            blocker_enabled: false,
            last_foreground_title: String::new(),
            toolbar_state: crate::toolbar::ToolbarState::new(),
            exhibit_open: false,
            exhibit_frozen: false,
            exhibit_frame: None,
            exhibit_error: None,
            exhibit_frame_seq: 0,
            last_exhibit_refresh: 0.0,
            last_blocker_check: 0.0,
            tray: None,
            ppt_controller: None,
            ppt_link: PptLink::new(RotPptController::new().unwrap_or_default()),
            ppt_active: false,
            last_ppt_poll_ms: 0.0,
        };
        // 启动时恢复：静默加载上次设置与文档（AppSettings.restore_on_start）
        if let Ok(s) = AppSettings::load(&AppSettings::config_path()) {
            if s.automation.restore_on_start {
                view.apply_settings(&s);
            }
        }
        if let Ok(doc) = InkDocument::load(&Self::save_path()) {
            view.doc = CanvasDoc::from_document(doc);
            view.status = "已恢复上次墨迹".to_string();
        }
        view
    }

    /// 把设置应用到视图（无 cx，供启动恢复用）
    fn apply_settings(&mut self, s: &AppSettings) {
        self.settings = s.clone();
        self.width = s.pen.width.clamp(1.0, 40.0);
        self.pen_cfg.base_width = self.width;
        self.color = s.pen.color;
        self.auto_beautify = s.pen.auto_beautify;
        self.dark_mode = s.canvas.dark_mode;
        self.show_grid = s.canvas.show_grid;
        self.snap_enabled = s.canvas.snap_enabled;
        let cfg = *self.gestures.config();
        self.gestures = fink_platform::GestureRecognizer::new(
            fink_platform::GestureConfig { pen_only: s.canvas.pen_only, ..cfg }
        );
    }

    pub fn set_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        self.tool = tool;
        // 选择/光标模式：画布笔输入不产生墨迹，可点选下层；其余工具恢复书写
        fink_platform::set_select_mode_addr(self.hwnd, matches!(tool, Tool::Select | Tool::Cursor));
        // 点笔/几何工具直接进入批注层（悬浮栏形态下）
        if self.window_mode == fink_platform::WindowMode::FloatingBar
            && !matches!(tool, Tool::Select | Tool::Cursor)
        {
            self.switch_mode(fink_platform::WindowMode::Overlay, cx);
        }
        cx.notify();
    }

    pub fn set_color(&mut self, color: u32, cx: &mut Context<Self>) {
        self.color = color;
        cx.notify();
    }

    pub fn set_width(&mut self, width: f32, cx: &mut Context<Self>) {
        self.width = width.clamp(1.0, 40.0);
        self.pen_cfg.base_width = self.width;
        cx.notify();
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.doc.current_page_mut().strokes.pop() {
            self.redo_stack.push(s);
            cx.notify();
        }
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.redo_stack.pop() {
            self.doc.current_page_mut().strokes.push(s);
            cx.notify();
        }
    }

    /// 新落笔时清空重做栈（分支后旧的重做历史失效）
    fn invalidate_redo(&mut self) {
        self.redo_stack.clear();
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.dark_mode = !self.dark_mode;
        self.settings.canvas.dark_mode = self.dark_mode;
        cx.notify();
    }

    pub fn toggle_grid(&mut self, cx: &mut Context<Self>) {
        self.show_grid = !self.show_grid;
        self.settings.canvas.show_grid = self.show_grid;
        cx.notify();
    }

    pub fn toggle_erase_mode(&mut self, cx: &mut Context<Self>) {
        self.erase_mode = match self.erase_mode {
            EraseMode::Point => EraseMode::Stroke,
            EraseMode::Stroke => EraseMode::Point,
        };
        self.status = match self.erase_mode {
            EraseMode::Point => "橡皮：点擦".to_string(),
            EraseMode::Stroke => "橡皮：笔画擦".to_string(),
        };
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.doc.current_page_mut().strokes.clear();
        self.redo_stack.clear();
        self.drawing = None;
        self.shape_anchor = None;
        self.last_shape_end = None;
        cx.notify();
    }

    pub fn stroke_count(&self) -> usize {
        self.doc.current_strokes().len()
    }

    pub fn strokes(&self) -> &[Stroke] {
        self.doc.current_strokes()
    }

    // ---- 多页 ----

    pub fn add_page(&mut self, cx: &mut Context<Self>) {
        self.playback = None;
        self.redo_stack.clear();
        self.doc.add_page();
        self.status = format!("新建第 {} 页", self.doc.current + 1);
        cx.notify();
    }

    pub fn next_page(&mut self, cx: &mut Context<Self>) {
        self.playback = None;
        self.redo_stack.clear();
        if self.doc.next_page() {
            self.status = format!("第 {} / {} 页", self.doc.current + 1, self.doc.page_count());
        }
        cx.notify();
    }

    pub fn prev_page(&mut self, cx: &mut Context<Self>) {
        self.playback = None;
        self.redo_stack.clear();
        if self.doc.prev_page() {
            self.status = format!("第 {} / {} 页", self.doc.current + 1, self.doc.page_count());
        }
        cx.notify();
    }

    // ---- 视图变换 ----

    pub fn zoom_in(&mut self, cx: &mut Context<Self>) {
        self.view.zoom *= 1.25;
        self.view.clamp_zoom();
        self.status = format!("缩放 {:.0}%", self.view.zoom * 100.0);
        cx.notify();
    }

    pub fn zoom_out(&mut self, cx: &mut Context<Self>) {
        self.view.zoom /= 1.25;
        self.view.clamp_zoom();
        self.status = format!("缩放 {:.0}%", self.view.zoom * 100.0);
        cx.notify();
    }

    pub fn reset_view(&mut self, cx: &mut Context<Self>) {
        self.view = ViewTransform::new();
        self.status = "视图已复位".to_string();
        cx.notify();
    }

    /// 滚轮：以光标为锚缩放；Shift+滚轮：横向平移；Alt+滚轮：旋转
    pub fn on_scroll(&mut self, x: f32, y: f32, dx: f32, dy: f32, shift: bool, alt: bool, cx: &mut Context<Self>) {
        if alt {
            self.view.rotate_at(x, y, -dy * 0.002);
        } else if shift {
            self.view.pan(-dy, 0.0);
        } else {
            let factor = if dy > 0.0 { 1.0 / 1.1 } else { 1.1 };
            self.view.zoom_at(x, y, factor);
        }
        let _ = dx;
        cx.notify();
    }

    // ---- 存盘 / 回放 ----

    fn save_path() -> std::path::PathBuf {
        Path::new("E:/FInk/saves").join("current.fink.json")
    }

    pub fn save_document(&mut self, cx: &mut Context<Self>) {
        self.playback = None;
        match self.doc.doc.save(&Self::save_path()) {
            Ok(_) => self.status = format!("已保存：{}", Self::save_path().display()),
            Err(e) => self.status = format!("保存失败：{}", e),
        }
        cx.notify();
    }

    pub fn open_document(&mut self, cx: &mut Context<Self>) {
        match InkDocument::load(&Self::save_path()) {
            Ok(doc) => {
                self.doc = CanvasDoc::from_document(doc);
                self.playback = None;
                self.redo_stack.clear();
                self.status = format!("已打开：{} 页", self.doc.page_count());
            }
            Err(e) => self.status = format!("打开失败：{}", e),
        }
        cx.notify();
    }

    pub fn start_playback(&mut self, cx: &mut Context<Self>) {
        let frames = self.doc.doc.playback_frames(self.doc.current);
        if frames.is_empty() {
            self.status = "当前页无笔迹可回放".to_string();
        } else {
            self.status = format!("回放 {}/{}", 1, frames.len());
            self.playback = Some(PlaybackState { frames, index: 0, last_advance: Instant::now() });
        }
        cx.notify();
    }

    /// 由主循环（每 8ms）驱动回放帧推进
    fn advance_playback(&mut self) {
        let mut should_clear = false;
        if let Some(pb) = self.playback.as_mut() {
            if pb.last_advance.elapsed() >= Duration::from_millis(350) {
                pb.index += 1;
                pb.last_advance = Instant::now();
                if pb.index >= pb.frames.len() {
                    should_clear = true;
                }
            }
        }
        if should_clear {
            self.playback = None;
            self.status = "回放结束".to_string();
        }
    }

    fn style(&self) -> StrokeStyle {
        match self.tool {
            Tool::Brush => StrokeStyle::Brush,
            Tool::Highlighter => StrokeStyle::Highlighter,
            Tool::Laser => StrokeStyle::Laser,
            _ => StrokeStyle::Pen,
        }
    }

    /// 处理来自 Win32 的触摸/笔指针事件。由主程序在轮询中调用。
    pub fn poll_pointer(&mut self, cx: &mut Context<Self>) {
        // 悬浮窗拦截：每 500ms 检测前台窗口，命中规则则投票置顶+解除穿透
        if self.blocker_enabled && self.hwnd != 0 {
            let now = Self::now_ms();
            if now - self.last_blocker_check > 500.0 {
                self.last_blocker_check = now;
                if let Ok(fg) = fink_platform::foreground_window() {
                    if fg.title != self.last_foreground_title {
                        self.last_foreground_title = fg.title.clone();
                        let action = fink_platform::resolve_action(
                            &self.block_rules, &fg.title, &fg.class,
                        );
                        let on_top = matches!(action, Some(fink_platform::BlockAction::AnnotateOnTop));
                        self.topmost_vote.set("blocker", on_top);
                        let should = self.topmost_vote.should_be_topmost();
                        fink_platform::set_topmost_addr(self.hwnd, should);
                        if should && self.window_mode == fink_platform::WindowMode::Overlay {
                            // 命中规则时自动进入批注（解除穿透）
                            self.annotating = true;
                            fink_platform::set_annotation_active_addr(self.hwnd, true);
                        }
                        self.status = if on_top {
                            format!("拦截：浮于「{}」之上", fg.title.chars().take(16).collect::<String>())
                        } else {
                            "拦截：穿透中".to_string()
                        };
                        cx.notify();
                    }
                }
            }
        }
        // 工具栏动效推进（运行中每帧通知 GPUI 重绘）
        if self.toolbar_anim.is_running() {
            let now = Self::now_ms();
            let _ = self.toolbar_anim.advance(now);
            cx.notify();
        }
        // 更新检查结果回传
        if let Some(rx) = &self.update_rx {
            if let Ok(msg) = rx.try_recv() {
                self.update_status = msg.clone();
                self.status = msg;
                self.update_rx = None;
            }
        }
        // 回放推进
        if self.playback.is_some() {
            self.advance_playback();
        }
        // 自动保存（每 120 秒，静默）
        let now_autosave = Self::now_ms();
        if now_autosave - self.last_autosave_ms >= 120_000.0 {
            self.last_autosave_ms = now_autosave;
            let _ = self.doc.doc.save(&Self::save_path());
        }
        // 倒计时到点提示（仅一次）
        if self.countdown.is_running() && self.countdown.is_finished(Self::now_ms())
            && !self.countdown_announced
        {
            self.countdown_announced = true;
            self.status = "⏰ 时间到！".to_string();
            cx.notify();
        }
        if !self.countdown.is_running() {
            self.countdown_announced = false;
        }
        // PPT 联动轮询（每 1 秒检测一次运行中的 PowerPoint/WPS，低频不影响书写）
        if self.last_ppt_poll_ms == 0.0 {
            self.last_ppt_poll_ms = Self::now_ms();
        }
        let now_ms = Self::now_ms();
        if now_ms - self.last_ppt_poll_ms >= 1000.0 {
            self.last_ppt_poll_ms = now_ms;
            if let Ok(()) = self.ppt_link.poll() {
                self.ppt_active = matches!(self.ppt_link.state(), fink_scene::ppt::LinkState::Linked(_));
                if let fink_scene::ppt::LinkState::Lost = self.ppt_link.state() {
                    self.status = "PPT 联动已断开".to_string();
                }
            }
        }
        if self.pointer_rx.is_none() {
            return;
        }
        let mut events = Vec::new();
        {
            let rx = self.pointer_rx.as_ref().unwrap();
            loop {
                match rx.try_recv() {
                    Ok(ev) => events.push(ev),
                    Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
                }
            }
        }
        let event_count = events.len();
        // 先喂给手势识别器，收集本次产生的手势与需屏蔽书写标记
        let mut gestures: Vec<Gesture> = Vec::new();
        let mut writing_blocked = false;
        for ev in &events {
            gestures.push(self.gestures.feed(ev));
        }
        if self.gestures.active_count() >= 2 {
            writing_blocked = true;
        }
        // 应用手势（仅在手势模式开启时生效；关闭时仅用于书写防误触）
        if self.gesture_enabled {
            for g in &gestures {
                match *g {
                    Gesture::Transform { dx, dy, zoom, rotate, cx: gx, cy: gy } => {
                        self.view.pan(dx, dy);
                        self.view.zoom_at(gx, gy, zoom);
                        if rotate.abs() > 1e-5 {
                            self.view.rotate_at(gx, gy, rotate);
                        }
                        writing_blocked = true;
                    }
                    Gesture::Undo => {
                        if let Some(s) = self.doc.current_page_mut().strokes.pop() {
                            self.redo_stack.push(s);
                        }
                        writing_blocked = true;
                    }
                    Gesture::Redo => {
                        if let Some(s) = self.redo_stack.pop() {
                            self.doc.current_page_mut().strokes.push(s);
                        }
                        writing_blocked = true;
                    }
                    Gesture::None => {}
                }
            }
        }
        // 多指期间若正在单指书写，取消当前笔迹（避免手势混入墨迹）
        if writing_blocked && self.drawing.is_some() {
            self.drawing = None;
            self.shape_anchor = None;
        }
        // 未屏蔽的事件走正常书写路径
        if !writing_blocked {
            for ev in &events {
                let pressure = if ev.simulated_pressure { 1.0 } else { ev.pressure };
                match ev.phase {
                    fink_platform::PointerPhase::Down => self.begin_stroke(ev.x, ev.y, pressure),
                    fink_platform::PointerPhase::Move => self.append_point(ev.x, ev.y, pressure),
                    fink_platform::PointerPhase::Up | fink_platform::PointerPhase::Cancel => {
                        self.end_stroke()
                    }
                }
            }
        }
        // 倒计时/激光淡出期间持续刷新显示（每秒一次足够）
        let now_ms = Self::now_ms();
        let needs_tick = self.countdown.is_running() || !self.laser_created.is_empty();
        let refresh = needs_tick && (now_ms as u64 / 500) != (self.last_countdown_tick as u64 / 500);
        if refresh {
            self.last_countdown_tick = now_ms;
            // 清理完全淡出的激光笔迹
            let expired: Vec<u64> = self.laser_created.iter()
                .filter(|(_, &created)| fade_alpha(created, now_ms, 1000, 1500) <= 0.0)
                .map(|(&id, _)| id).collect();
            if !expired.is_empty() {
                let page = self.doc.current_page_mut();
                page.strokes.retain(|s| !expired.contains(&s.id));
                for id in expired { self.laser_created.remove(&id); }
            }
        }
        if event_count > 0 || refresh {
            cx.notify();
        }
    }

    /// 设置窗口句柄（main 在拿到 HWND 后调用）
    pub fn set_hwnd(&mut self, hwnd: usize) {
        self.hwnd = hwnd;
        if hwnd != 0 {
            let hwnd_ptr = hwnd as *mut core::ffi::c_void;
            match fink_platform::TrayIcon::add(hwnd_ptr as _, "枫墨 FInk - 屏幕批注") {
                Ok(t) => self.tray = Some(t),
                Err(e) => tracing::warn!("托盘图标创建失败: {}", e),
            }
        }
    }

    /// 切换工具栏弹出面板（再点同一个收起）
    pub fn toggle_panel(&mut self, which: crate::toolbar::Panel, cx: &mut Context<Self>) {
        let cur = self.toolbar_state.panel;
        self.toolbar_state.panel = if cur == Some(which) { None } else { Some(which) };
        cx.notify();
    }

    /// 关闭工具栏弹出面板（不触发重绘，用于落笔时收起）
    pub fn close_panel(&mut self) {
        self.toolbar_state.panel = None;
    }

    /// 退出程序：先存盘再结束进程
    pub fn exit_app(&mut self, cx: &mut Context<Self>) {
        let _ = self.doc.doc.save(&Self::save_path());
        cx.notify();
        std::process::exit(0);
    }

    /// 切换批注模式：覆盖层在"穿透（不挡下层）"与"接收笔迹"之间切换。
    /// 悬浮形态下用全局热键唤醒，否则穿透时工具栏也点不到。
    pub fn toggle_annotation(&mut self, cx: &mut Context<Self>) {
        self.annotating = !self.annotating;
        fink_platform::set_annotation_active_addr(self.hwnd, self.annotating);
        self.status = if self.annotating { "批注模式：落笔书写".to_string() } else { "穿透模式：下层可操作".to_string() };
        cx.notify();
    }

    /// 切换定格（页面冻结）：冻结后禁止新书写，自动切到光标模式，按钮切为“解除定格”
    /// 对应 ICC-CE ToggleInkFreeze：冻结页面、切光标、阻断新墨迹。
    pub fn toggle_freeze(&mut self, cx: &mut Context<Self>) {
        self.frozen = !self.frozen;
        if self.frozen {
            // 冻结：切光标模式，禁止书写
            self.tool = Tool::Cursor;
            fink_platform::set_select_mode_addr(self.hwnd, true);
            self.annotating = false;
            fink_platform::set_annotation_active_addr(self.hwnd, false);
            self.status = "定格：页面已冻结，切到光标".to_string();
        } else {
            self.annotating = true;
            fink_platform::set_annotation_active_addr(self.hwnd, true);
            self.status = "解除定格：可恢复书写".to_string();
        }
        cx.notify();
    }

    /// 切换窗口形态：悬浮覆盖层 ↔ 白板窗口
    /// 热键用的三态循环：悬浮栏 → 批注层 → 白板 → 悬浮栏
    pub fn toggle_window_mode(&mut self, cx: &mut Context<Self>) {
        use fink_platform::WindowMode::*;
        let next = match self.window_mode {
            FloatingBar => Overlay,
            Overlay => Board,
            Board => FloatingBar,
        };
        self.switch_mode(next, cx);
    }

    /// 切换到指定形态（统一处理置顶/穿透/尺寸/状态）
    pub fn switch_mode(&mut self, mode: fink_platform::WindowMode, cx: &mut Context<Self>) {
        use fink_platform::WindowMode::*;
        if self.hwnd == 0 { return; }
        self.window_mode = mode;
        // 只切换置顶/穿透，绝不改窗口样式或尺寸——GPUI 的窗口从创建起就是
        // 全屏无边框，样式/尺寸由 GPUI 管。运行时用 Win32 改这些会让 GPUI
        // 的 border_offset / logical_size 失配，命中坐标错位（按钮点不上）。
        match mode {
            FloatingBar => {
                fink_platform::set_topmost_addr(self.hwnd, true);
                fink_platform::set_annotation_active_addr(self.hwnd, false); // 可点
            }
            Overlay => {
                fink_platform::set_topmost_addr(self.hwnd, true);
                fink_platform::set_annotation_active_addr(self.hwnd, true);  // 可写
            }
            Board => {
                fink_platform::set_topmost_addr(self.hwnd, false);
                fink_platform::set_annotation_active_addr(self.hwnd, false); // 可点
            }
        }
        self.annotating = mode == Overlay;
        self.status = match mode {
            FloatingBar => "悬浮主栏 · 点笔开始批注".to_string(),
            Overlay => "批注中 · 工具栏可点".to_string(),
            Board => "白板 · 内嵌视频展台".to_string(),
        };
        cx.notify();
    }

    /// 点笔/工具时自动进入批注层（一键书写）
    pub fn ensure_annotating(&mut self, cx: &mut Context<Self>) {
        if self.window_mode != fink_platform::WindowMode::Overlay {
            self.switch_mode(fink_platform::WindowMode::Overlay, cx);
        }
    }

    /// 切换"仅笔书写"：屏蔽触摸与鼠标，只接受手写笔
    pub fn toggle_pen_only(&mut self, cx: &mut Context<Self>) {
        let cfg = *self.gestures.config();
        self.gestures = GestureRecognizer::new(GestureConfig { pen_only: !cfg.pen_only, ..cfg });
        self.status = if !cfg.pen_only { "仅笔书写：开".to_string() } else { "仅笔书写：关".to_string() };
        self.settings.canvas.pen_only = !cfg.pen_only;
        cx.notify();
    }

    // ---- 教学工具 ----

    fn now_ms() -> f64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64() * 1000.0)
            .unwrap_or(0.0)
    }

    /// 启动 60 秒倒计时
    pub fn start_countdown(&mut self, cx: &mut Context<Self>) {
        self.countdown.start(Self::now_ms());
        self.countdown_announced = false;
        self.status = "倒计时已启动".to_string();
        cx.notify();
    }

    pub fn stop_countdown(&mut self, cx: &mut Context<Self>) {
        self.countdown.stop();
        self.status = "倒计时已停止".to_string();
        cx.notify();
    }

    /// 随机点名：默认用一组示例名单；再点时延续不放回，抽完自动重置
    pub fn pick_name(&mut self, cx: &mut Context<Self>) {
        if self.name_picker.is_none() {
            let seed = (Self::now_ms() as u64) as u32;
            let names: Vec<String> = ["张三", "李四", "王五", "赵六", "钱七", "孙八", "周九", "吴十"]
                .iter().map(|s| s.to_string()).collect();
            self.name_picker = Some(NamePicker::new(names, seed));
        }
        let picker = self.name_picker.as_mut().unwrap();
        match picker.pick() {
            Some(name) => {
                self.last_picked = Some(name.clone());
                self.status = format!("点名：{}", name);
            }
            None => {
                picker.reset();
                self.last_picked = None;
                self.status = "名单已抽完，已重置".to_string();
            }
        }
        cx.notify();
    }

    /// 截图保存到 E 盘
    pub fn take_screenshot(&mut self, cx: &mut Context<Self>) {
        match fink_platform::capture_screen() {
            Ok(img) => {
                let path = fink_platform::screenshot_path("E:/FInk/screenshots", "fink");
                match fink_platform::save_bmp(&img, &path) {
                    Ok(_) => self.status = format!("截图已保存：{}", path.display()),
                    Err(e) => self.status = format!("截图保存失败：{}", e),
                }
            }
            Err(e) => self.status = format!("截图失败：{}", e),
        }
        cx.notify();
    }

    /// 时间胶囊：把当前页回放帧导出为 GIF（二值墨色，320×180）
    pub fn export_gif(&mut self, cx: &mut Context<Self>) {
        let frames = self.doc.doc.playback_frames(self.doc.current);
        if frames.is_empty() {
            self.status = "当前页无笔迹可导出".to_string();
            cx.notify();
            return;
        }
        let (gw, gh) = (320u16, 180u16);
        let mut out_frames: Vec<IndexedFrame> = Vec::with_capacity(frames.len());
        for frame in frames {
            let mut buf = vec![0u8; gw as usize * gh as usize]; // 0 = 白底
            for s in &frame {
                for p in &s.points {
                    let x = (p.x / 4.0) as i32;
                    let y = (p.y / 4.0) as i32;
                    if x >= 0 && x < gw as i32 && y >= 0 && y < gh as i32 {
                        buf[(y as usize) * gw as usize + x as usize] = 1; // 1 = 墨色
                    }
                }
            }
            out_frames.push(IndexedFrame::new(gw, gh, buf, 12));
        }
        // 调色板：白 + 朱砂
        let palette = vec![(250u8, 251u8, 252u8), (192u8, 57u8, 43u8)];
        match encode_gif(&out_frames, &palette) {
            Ok(bytes) => {
                let path = std::path::Path::new("E:/FInk/saves/timecapsule.gif");
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                match std::fs::write(path, bytes) {
                    Ok(_) => self.status = format!("GIF 已导出：{}（{} 帧）", path.display(), out_frames.len()),
                    Err(e) => self.status = format!("GIF 写入失败：{}", e),
                }
            }
            Err(e) => self.status = format!("GIF 编码失败：{}", e),
        }
        cx.notify();
    }

    /// 检查更新（后台线程走加速源，结果由 poll 回传）
    pub fn check_update(&mut self, cx: &mut Context<Self>) {
        if self.update_rx.is_some() {
            self.status = "正在检查更新".to_string();
            cx.notify();
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.update_rx = Some(rx);
        self.update_status = "检查中…".to_string();
        std::thread::spawn(move || {
            let mut updater = fink_updater::Updater::new(fink_updater::UpdaterConfig {
                channel: fink_updater::UpdateChannel::Stable,
                ..Default::default()
            });
            let result = match updater.check(env!("CARGO_PKG_VERSION")) {
                Ok(fink_updater::UpdateCheck::UpToDate) => "已是最新版本".to_string(),
                Ok(fink_updater::UpdateCheck::Available(release)) => {
                    format!("发现新版本 {}：到下载页获取", release.version)
                }
                Err(e) => format!("检查失败：{}", e),
            };
            let _ = tx.send(result);
        });
        cx.notify();
    }

    /// 切换白板内嵌视频展台
    pub fn toggle_exhibit(&mut self, cx: &mut Context<Self>) {
        self.exhibit_open = !self.exhibit_open;
        if self.exhibit_open { self.refresh_exhibit(cx); }
        self.status = if self.exhibit_open { "视频展台已打开" } else { "视频展台已关闭" }.to_string();
        cx.notify();
    }

    /// 抓取屏幕一帧作为展台画面（实物展台：屏幕区域采集）
    pub fn refresh_exhibit(&mut self, cx: &mut Context<Self>) {
        if self.exhibit_frozen { return; }
        let input = fink_platform::ExhibitInput::Screen;
        match fink_platform::grab_frame(&input) {
            Ok(frame) => {
                self.exhibit_error = None;
                self.exhibit_frame_seq = self.exhibit_frame_seq.wrapping_add(1);
                let path = std::path::PathBuf::from(format!(
                    "E:/FInk/tmp/exhibit_{}.bmp", self.exhibit_frame_seq
                ));
                if let Err(e) = fink_platform::save_bmp(&frame, &path) {
                    self.status = format!("展台抓帧失败: {}", e);
                } else {
                    self.exhibit_frame = Some(path);
                }
            }
            Err(e) => {
                self.exhibit_error = Some(e.to_string());
                self.status = format!("展台采集失败: {}", e);
            }
        }
        self.last_exhibit_refresh = Self::now_ms();
        cx.notify();
    }

    /// 视频展台定格/继续
    pub fn toggle_exhibit_freeze(&mut self, cx: &mut Context<Self>) {
        self.exhibit_frozen = !self.exhibit_frozen;
        cx.notify();
    }

    /// 切换悬浮窗拦截（检测前台 PPT/白板自动浮上去批注）
    pub fn toggle_blocker(&mut self, cx: &mut Context<Self>) {
        self.blocker_enabled = !self.blocker_enabled;
        if !self.blocker_enabled {
            self.topmost_vote.clear("blocker");
            if self.hwnd != 0 {
                fink_platform::set_topmost_addr(self.hwnd, false);
            }
        }
        self.status = if self.blocker_enabled { "悬浮窗拦截：开" } else { "悬浮窗拦截：关" }.to_string();
        cx.notify();
    }

    /// 切换端点吸附
    pub fn toggle_snap(&mut self, cx: &mut Context<Self>) {
        self.snap_enabled = !self.snap_enabled;
        self.settings.canvas.snap_enabled = self.snap_enabled;
        self.status = if self.snap_enabled { "端点吸附：开" } else { "端点吸附：关" }.to_string();
        cx.notify();
    }

    /// 组合图形识别：对当前页所有笔迹尝试识别同心圆/相切圆/球截面
    pub fn recognize_composite(&mut self, cx: &mut Context<Self>) {
        let strokes = self.doc.current_strokes();
        if strokes.len() < 2 {
            self.status = "至少需要两笔才能识别组合图形".to_string();
            cx.notify();
            return;
        }
        let groups: Vec<Vec<(f32, f32)>> = strokes.iter()
            .map(|s| s.points.iter().map(|p| (p.x, p.y)).collect())
            .collect();
        let cfg = fink_ink::recognition::RecognitionConfig::default();
        let kind = fink_ink::recognition::recognize_multi(&groups, &cfg);
        self.status = match kind {
            fink_ink::recognition::ShapeKind::ConcentricCircles => "识别：同心圆".to_string(),
            fink_ink::recognition::ShapeKind::TangentCircles => "识别：相切圆".to_string(),
            fink_ink::recognition::ShapeKind::SphereSection => "识别：球截面".to_string(),
            _ => "未识别为组合图形".to_string(),
        };
        cx.notify();
    }

    /// 展开/收起浮动工具栏（动效可打断倒放）
    pub fn toggle_toolbar(&mut self, cx: &mut Context<Self>) {
        let now = Self::now_ms();
        self.toolbar_collapsed = !self.toolbar_collapsed;
        if self.toolbar_collapsed {
            self.toolbar_anim.collapse(now);
        } else {
            self.toolbar_anim.expand(now);
        }
        cx.notify();
    }

    /// 切换工具栏收起/展开（对应 ICC-CE builtin.fold，独立边框段）
    pub fn toggle_collapsed(&mut self, cx: &mut Context<Self>) {
        self.toggle_toolbar(cx);
    }

    /// PPT 下一页（对应 ICC-CE PPT 联动翻页）
    pub fn ppt_next(&mut self, cx: &mut Context<Self>) {
        if let Err(e) = self.ppt_link.next() {
            self.status = format!("PPT 下一页失败：{}", e);
        } else if let fink_scene::ppt::LinkState::Linked(info) = self.ppt_link.state() {
            self.status = format!("PPT 第 {} / {} 页", info.index + 1, info.total);
        }
        cx.notify();
    }

    /// PPT 上一页
    pub fn ppt_prev(&mut self, cx: &mut Context<Self>) {
        if let Err(e) = self.ppt_link.prev() {
            self.status = format!("PPT 上一页失败：{}", e);
        } else if let fink_scene::ppt::LinkState::Linked(info) = self.ppt_link.state() {
            self.status = format!("PPT 第 {} / {} 页", info.index + 1, info.total);
        }
        cx.notify();
    }

    /// 切换手势模式（对应 ICC-CE builtin.gesture，独立边框段）
    /// 多指手势识别已在 poll_pointer 中处理；此处仅切换开关并反馈状态。
    pub fn toggle_gesture(&mut self, cx: &mut Context<Self>) {
        self.gesture_enabled = !self.gesture_enabled;
        self.status = if self.gesture_enabled { "手势：开（多指可平移/缩放/撤回/重做）" } else { "手势：关" }.to_string();
        cx.notify();
    }

    /// 当前工具栏动效值（供 render 取 transform/opacity）
    pub fn toolbar_eased(&self) -> crate::animation::Eased {
        self.toolbar_anim.current()
    }

    /// 打开/关闭设置面板
    pub fn toggle_settings(&mut self, cx: &mut Context<Self>) {
        self.show_settings = !self.show_settings;
        self.sync_settings();
        cx.notify();
    }

    /// 把当前视图状态同步到 settings 副本
    fn sync_settings(&mut self) {
        self.settings.pen.width = self.width;
        self.settings.pen.color = self.color;
        self.settings.pen.auto_beautify = self.auto_beautify;
        self.settings.canvas.dark_mode = self.dark_mode;
        self.settings.canvas.show_grid = self.show_grid;
        self.settings.canvas.pen_only = self.gestures.config().pen_only;
        self.settings.canvas.snap_enabled = self.snap_enabled;
    }

    pub fn toggle_pressure(&mut self, cx: &mut Context<Self>) {
        self.sync_settings();
        self.settings.pen.pressure_enabled = !self.settings.pen.pressure_enabled;
        // pressure_gain=0 即忽略压感
        self.pen_cfg.pressure_gain = if self.settings.pen.pressure_enabled { 1.0 } else { 0.0 };
        cx.notify();
    }

    pub fn toggle_prediction(&mut self, cx: &mut Context<Self>) {
        self.sync_settings();
        self.settings.pen.prediction_enabled = !self.settings.pen.prediction_enabled;
        let mut cfg = fink_ink::ModelerConfig::default();
        cfg.enabled = self.settings.pen.prediction_enabled;
        self.modeler = StrokeModeler::new(cfg);
        cx.notify();
    }

    pub fn toggle_autosave(&mut self, cx: &mut Context<Self>) {
        self.sync_settings();
        self.settings.automation.auto_save = !self.settings.automation.auto_save;
        cx.notify();
    }

    pub fn toggle_restore(&mut self, cx: &mut Context<Self>) {
        self.sync_settings();
        self.settings.automation.restore_on_start = !self.settings.automation.restore_on_start;
        cx.notify();
    }

    /// 恢复默认设置并应用
    pub fn reset_settings(&mut self, cx: &mut Context<Self>) {
        let s = AppSettings::default();
        self.apply_settings(&s);
        self.status = "已恢复默认设置".to_string();
        cx.notify();
    }

    /// 保存当前设置为 JSON
    pub fn save_settings(&mut self, cx: &mut Context<Self>) {
        let mut s = AppSettings::default();
        s.pen.width = self.width;
        s.pen.color = self.color;
        s.pen.auto_beautify = self.auto_beautify;
        s.canvas.dark_mode = self.dark_mode;
        s.canvas.show_grid = self.show_grid;
        s.canvas.pen_only = self.gestures.config().pen_only;
        match s.save(&AppSettings::config_path()) {
            Ok(_) => self.status = "设置已保存".to_string(),
            Err(e) => self.status = format!("设置保存失败：{}", e),
        }
        cx.notify();
    }

    /// 从 JSON 加载设置
    pub fn load_settings(&mut self, cx: &mut Context<Self>) {
        match AppSettings::load(&AppSettings::config_path()) {
            Ok(s) => {
                self.apply_settings(&s);
                self.status = "设置已加载".to_string();
            }
            Err(e) => self.status = format!("设置加载失败：{}", e),
        }
        cx.notify();
    }

    /// 屏幕坐标落笔 → 转世界坐标
    fn begin_stroke(&mut self, sx: f32, sy: f32, pressure: f32) {
        if self.tool == Tool::Eraser {
            self.apply_erase(sx, sy);
            return;
        }
        self.invalidate_redo();
        let (mut x, mut y) = self.view.screen_to_world(sx, sy);
        // 端点吸附：落笔靠近已有笔画端点时自动对齐（可用设置开关）
        if self.snap_enabled && !self.tool.is_shape() {
            let groups: Vec<Vec<(f32, f32)>> = self.doc.current_strokes().iter()
                .map(|s| s.points.iter().map(|p| (p.x, p.y)).collect())
                .collect();
            let cfg = fink_ink::SnapConfig {
                radius: 14.0 / self.view.zoom.max(0.1), // 屏幕 14px 对应的世界距离
                include_vertices: false,
            };
            let r = fink_ink::snap_point(x, y, &groups, &cfg);
            if r.snapped { x = r.x; y = r.y; }
        }
        if self.tool.is_shape() {
            self.shape_anchor = Some((x, y));
            self.last_shape_end = Some((x, y));
            self.drawing = Some(self.make_shape_preview(x, y, x, y));
            return;
        }
        self.modeler.begin();
        let mut s = Stroke::new(self.next_id, self.style(), self.color, self.width);
        if self.tool == Tool::Highlighter || self.tool == Tool::Laser {
            s.opacity = style_opacity(s.style);
        }
        let p = StrokePoint::new(x, y, pressure, 0.0, self.next_id);
        s.push(p);
        self.modeler.push(s.points[0]);
        self.next_id += 1;
        self.drawing = Some(s);
    }

    /// 屏幕坐标续笔 → 转世界坐标
    fn append_point(&mut self, sx: f32, sy: f32, pressure: f32) {
        if self.tool == Tool::Eraser {
            self.apply_erase(sx, sy);
            return;
        }
        let (x, y) = self.view.screen_to_world(sx, sy);
        if self.tool.is_shape() {
            if self.shape_anchor.is_some() {
                self.last_shape_end = Some((x, y));
                self.drawing = Some(self.make_shape_preview_at_current(x, y));
            }
            return;
        }
        let Some(s) = self.drawing.as_mut() else { return };
        let t = (self.modeler.rendered().len() as f32) * 4.0;
        let p = StrokePoint::new(x, y, pressure, t, self.next_id);
        s.push(p);
        self.modeler.push(p);
        self.next_id += 1;
    }

    /// 应用橡皮（世界坐标命中半径换算为屏幕 20px）
    fn apply_erase(&mut self, sx: f32, sy: f32) {
        self.invalidate_redo();
        let (wx, wy) = self.view.screen_to_world(sx, sy);
        let radius = 20.0 / self.view.zoom.max(1e-3);
        let page = self.doc.current_page_mut();
        let old = page.strokes.clone();
        match self.erase_mode {
            EraseMode::Point => {
                let results = erase_by_point(&old, wx, wy, radius, 2);
                let mut next = Vec::with_capacity(old.len());
                for (i, s) in old.into_iter().enumerate() {
                    match results.iter().find(|(idx, _)| *idx == i).map(|(_, r)| r) {
                        Some(EraseResult::Split(segs)) => next.extend(segs.iter().cloned()),
                        Some(EraseResult::Removed) => {}
                        _ => next.push(s),
                    }
                }
                page.strokes = next;
            }
            EraseMode::Stroke => {
                let hits = erase_by_stroke(&old, wx, wy, radius);
                page.strokes = old
                    .into_iter()
                    .enumerate()
                    .filter(|(i, _)| !hits.contains(i))
                    .map(|(_, s)| s)
                    .collect();
            }
        }
    }

    /// 用当前锚点与给定终点生成几何预览（世界坐标）
    fn make_shape_preview(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Stroke {
        let groups = self.shape_point_groups(x0, y0, x1, y1);
        let pts = groups.into_iter().next().unwrap_or_default();
        let mut s = Stroke::new(self.next_id, StrokeStyle::Shape, self.color, self.width);
        for (i, (x, y)) in pts.into_iter().enumerate() {
            s.push(StrokePoint::new(x, y, 1.0, i as f32 * 4.0, self.next_id + i as u64));
        }
        s
    }

    fn make_shape_preview_at_current(&self, x1: f32, y1: f32) -> Stroke {
        let Some((x0, y0)) = self.shape_anchor else {
            return Stroke::new(self.next_id, StrokeStyle::Shape, self.color, self.width);
        };
        self.make_shape_preview(x0, y0, x1, y1)
    }

    /// 生成几何工具的点集分组（每组一条 Stroke，世界坐标）
    fn shape_point_groups(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<Vec<(f32, f32)>> {
        use fink_ink::shapes as g;
        let Some(kind) = self.tool.to_shape_kind() else {
            return vec![vec![(x0, y0), (x1, y1)]];
        };
        match kind {
            g::ShapeTool::Line => vec![g::line(x0, y0, x1, y1, 2)],
            g::ShapeTool::DashedLine => g::dashed_line(x0, y0, x1, y1, 12.0, 8.0, 2),
            g::ShapeTool::Arrow => g::arrow(x0, y0, x1, y1, 16.0),
            g::ShapeTool::Parallel => g::parallel_lines(x0, y0, x1, y1, 3, 12.0),
            g::ShapeTool::Rectangle => vec![g::rectangle(x0, y0, x1, y1)],
            g::ShapeTool::Circle => {
                let r = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
                vec![g::circle(x0, y0, r, 48)]
            }
            g::ShapeTool::Ellipse => {
                let rx = (x1 - x0).abs();
                let ry = (y1 - y0).abs();
                vec![g::ellipse(x0, y0, rx, ry, 48)]
            }
            g::ShapeTool::Axis2D => g::axis_2d(x0, y0, (x1 - x0).abs().max(40.0), 12.0),
            g::ShapeTool::Axis3D => vec![g::line(x0, y0, x1, y1, 2)],
        }
    }

    fn end_stroke(&mut self) {
        if self.tool.is_shape() {
            self.drawing = None;
            let Some((x0, y0)) = self.shape_anchor.take() else { return };
            let (x1, y1) = self.last_shape_end.unwrap_or((x0, y0));
            let groups = self.shape_point_groups(x0, y0, x1, y1);
            let page = self.doc.current_page_mut();
            for pts in groups {
                if pts.len() < 2 {
                    continue;
                }
                let mut s = Stroke::new(self.next_id, StrokeStyle::Shape, self.color, self.width);
                for (i, (x, y)) in pts.into_iter().enumerate() {
                    s.push(StrokePoint::new(x, y, 1.0, i as f32 * 4.0, self.next_id + i as u64));
                }
                self.next_id += 16;
                page.strokes.push(s);
            }
            return;
        }
        if let Some(mut s) = self.drawing.take() {
            let final_pts = self.modeler.finish(SmoothConfig::high_quality());
            if !final_pts.is_empty() {
                s.points = final_pts.iter().copied().collect();
            }
            self.last_segments = s.len().saturating_sub(1);
            if s.len() >= 2 {
                // 手写美化：只做轻度平滑去抖，保留手写笔迹形状，不替换成规整几何
                // （规整化会丢失手写味道，观感生硬）
                if self.auto_beautify && s.style == StrokeStyle::Pen {
                    let pts: Vec<(f32, f32)> = s.points.iter().map(|p| (p.x, p.y)).collect();
                    if pts.len() >= 3 {
                        let smoothed = fink_ink::smooth_stroke(&s, SmoothConfig::high_quality());
                        if smoothed.len() >= 2 {
                            s.points = smoothed.iter().copied().collect();
                            self.status = "已平滑笔迹".to_string();
                        }
                    }
                }
                if s.style == StrokeStyle::Laser {
                    self.laser_created.insert(s.id, Self::now_ms());
                }
                self.doc.current_page_mut().strokes.push(s);
            }
        }
    }

    /// 切换自动美化
    pub fn toggle_beautify(&mut self, cx: &mut Context<Self>) {
        self.auto_beautify = !self.auto_beautify;
        self.settings.pen.auto_beautify = self.auto_beautify;
        self.status = if self.auto_beautify { "自动美化：开".to_string() } else { "自动美化：关".to_string() };
        cx.notify();
    }

    fn on_mouse_down_local(&mut self, ev: &MouseDownEvent) {
        if ev.button != MouseButton::Left {
            return;
        }
        // 选择模式下不产生墨迹（画布点击透给下层）
        if self.tool == Tool::Select {
            return;
        }
        // 落笔时收起工具栏弹出面板（避免面板挡住书写区）
        self.close_panel();
        self.begin_stroke(ev.position.x.as_f32(), ev.position.y.as_f32(), 1.0);
    }

    fn on_mouse_move_local(&mut self, ev: &MouseMoveEvent) {
        if self.tool == Tool::Select {
            return;
        }
        if self.drawing.is_none() && self.tool != Tool::Eraser {
            return;
        }
        self.append_point(ev.position.x.as_f32(), ev.position.y.as_f32(), 1.0);
    }

    fn on_mouse_up_local(&mut self, _ev: &MouseUpEvent) {
        self.end_stroke();
    }
}

impl Render for CanvasView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        // 窗口尺寸由 GPUI 在 open_window 时通过 window_bounds 一次性确定，
        // 不在 render 或 set_mode 里用 Win32 改尺寸——否则命中测试坐标与
        // 视觉位置错位（"要点按钮下方才能点到"）。
        // 回放中显示回放帧，否则显示当前页世界坐标笔迹
        let mut strokes_snapshot: Vec<Stroke> = if let Some(pb) = &self.playback {
            pb.frames.get(pb.index).cloned().unwrap_or_default()
        } else {
            self.doc.current_strokes().to_vec()
        };
        // 激光笔墨迹随时间淡出（停留 1 秒后在 1.5 秒内渐隐）
        let now = Self::now_ms();
        for s in strokes_snapshot.iter_mut() {
            if s.style == StrokeStyle::Laser {
                if let Some(&created) = self.laser_created.get(&s.id) {
                    s.opacity = 0.5 * fade_alpha(created, now, 1000, 1500);
                }
            }
        }
        let live: Option<Stroke> = self.drawing.clone();
        let cfg = self.pen_cfg;
        let view = self.view;
        let show_grid = self.show_grid && self.window_mode == fink_platform::WindowMode::Board;
        let dark = self.dark_mode;
        let tool_label = self.tool.label().to_string();
        let stroke_count = self.stroke_count();
        let _segments = self.last_segments;
        let page_info = format!("{} / {}", self.doc.current + 1, self.doc.page_count());
        let status = self.status.clone();
        let countdown_text = if self.countdown.is_running() {
            format!(" ⏱{}", self.countdown.display(Self::now_ms()))
        } else {
            String::new()
        };
        let picked_text = self.last_picked.clone().unwrap_or_default();
        let overlay = self.window_mode == fink_platform::WindowMode::Overlay;
        // 悬浮层也显示工具栏：切到悬浮即进入批注（不穿透），工具栏可点，
        // 用户能一键点「完成」回到穿透，不必记热键。
        let settings_panel: gpui::AnyElement = if self.show_settings {
            crate::settings_view::render_settings(self, cx).into_any_element()
        } else {
            div().into_any_element()
        };
        let chrome: gpui::AnyElement = {
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(gpui::px(10.))
                        .px(gpui::px(14.))
                        .py(gpui::px(10.))
                        .bg(Theme::toolbar_bg(dark))
                        .border_b_1()
                        .border_color(Theme::toolbar_border(dark))
                        .child(
                            div()
                                .text_size(gpui::px(14.))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(Theme::ink(dark))
                                .child("枫墨 FInk"),
                        )
                        .child(
                            div()
                                .ml(gpui::px(16.))
                                .text_size(gpui::px(12.))
                                .text_color(Theme::muted(dark))
                                .child(format!(
                                    "{} · {} · {} 笔{}{}{}",
                                    status, page_info, tool_label, stroke_count,
                                    if countdown_text.is_empty() { String::new() } else { format!(" · {}", countdown_text) },
                                    if picked_text.is_empty() { String::new() } else { format!(" · {}", picked_text) },
                                )),
                        ),
                )
                .into_any_element()
        };

        let canvas_area: gpui::AnyElement =
            div()
                .flex_1()
                .relative()
                // 画布层始终透明：不透明背景会在白板下盖住后续绘制的工具栏。
                // 白板底色由最外层容器提供，网格/笔迹由 paint_path 画在透明层上。
                .bg(gpui::rgba(0x00_000000))
                .child(
                        canvas(
                            move |bounds: Bounds<gpui::Pixels>, _window: &mut Window, _cx: &mut App| {
                                let mut rendered: Vec<(gpui::Path<gpui::Pixels>, (f32, f32, f32, f32))> =
                                    Vec::new();
                                let w = bounds.size.width.as_f32();
                                let h = bounds.size.height.as_f32();

                                // 背景网格（世界坐标网格线 → 屏幕坐标）
                                if show_grid {
                                    let mut spacing = 50.0f32;
                                    let mut grid = fink_scene::grid_range(w, h, &view, spacing);
                                    // 限制线数，避免极端缩放下画爆
                                    let mut guard = 0;
                                    while (((grid.0 .1 - grid.0 .0) / grid.2) as usize > 300
                                        || ((grid.1 .1 - grid.1 .0) / grid.2) as usize > 300)
                                        && guard < 8
                                    {
                                        spacing *= 2.0;
                                        grid = fink_scene::grid_range(w, h, &view, spacing);
                                        guard += 1;
                                    }
                                    let ((gx0, gx1), (gy0, gy1), step) = grid;
                                    let (gr, gg, gb) = if dark { (0.20, 0.23, 0.28) } else { (0.92, 0.93, 0.95) };
                                    let mut x = gx0;
                                    while x <= gx1 {
                                        let (ax, ay) = view.world_to_screen(x, gy0);
                                        let (bx, by) = view.world_to_screen(x, gy1);
                                        let mut b = PathBuilder::stroke(gpui::px(1.0));
                                        b.move_to(Point { x: gpui::px(ax), y: gpui::px(ay) });
                                        b.line_to(Point { x: gpui::px(bx), y: gpui::px(by) });
                                        if let Ok(p) = b.build() {
                                            rendered.push((p, (gr, gg, gb, 0.35)));
                                        }
                                        x += step;
                                    }
                                    let mut y = gy0;
                                    while y <= gy1 {
                                        let (ax, ay) = view.world_to_screen(gx0, y);
                                        let (bx, by) = view.world_to_screen(gx1, y);
                                        let mut b = PathBuilder::stroke(gpui::px(1.0));
                                        b.move_to(Point { x: gpui::px(ax), y: gpui::px(ay) });
                                        b.line_to(Point { x: gpui::px(bx), y: gpui::px(by) });
                                        if let Ok(p) = b.build() {
                                            rendered.push((p, (gr, gg, gb, 0.35)));
                                        }
                                        y += step;
                                    }
                                }

                                // 笔迹（世界 → 屏幕）
                                for s in &strokes_snapshot {
                                    let screen_stroke = view.transform_stroke(s);
                                    for seg in stroke_to_paths(&screen_stroke, &cfg) {
                                        rendered.push(seg);
                                    }
                                }
                                if let Some(live) = &live {
                                    let preview = smooth_stroke(live, SmoothConfig::realtime());
                                    let mut preview_stroke = live.clone();
                                    preview_stroke.points = preview.iter().copied().collect();
                                    let with_prediction =
                                        if preview_stroke.len() >= 2 { preview_stroke } else { live.clone() };
                                    let screen_live = view.transform_stroke(&with_prediction);
                                    for seg in stroke_to_paths(&screen_live, &cfg) {
                                        rendered.push(seg);
                                    }
                                }
                                rendered
                            },
                            move |_bounds: Bounds<gpui::Pixels>,
                                  rendered: Vec<(gpui::Path<gpui::Pixels>, (f32, f32, f32, f32))>,
                                  window: &mut Window,
                                  _cx: &mut App| {
                                for (path, (r, g, b, a)) in rendered {
                                    window.paint_path(path, Rgba { r, g, b, a });
                                }
                            },
                        )
                        .size_full(),
                    )
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, ev, _window, _cx| {
                        this.on_mouse_down_local(ev);
                    }))
                    .on_mouse_move(cx.listener(|this, ev, _window, _cx| {
                        this.on_mouse_move_local(ev);
                    }))
                    .on_mouse_up(MouseButton::Left, cx.listener(|this, _ev, _window, _cx| {
                        this.on_mouse_up_local(_ev);
                    }))
                    .on_scroll(cx.listener(|this, ev: &ScrollEvent, _window, cx| {
                        let pos = ev.position;
                        let (dx, dy) = scroll_delta_xy(&ev.delta);
                        this.on_scroll(pos.x.as_f32(), pos.y.as_f32(), dx, dy,
                            ev.modifiers.shift, ev.modifiers.alt, cx);
                    }))
            .into_any_element();

        // 单窗口架构：画布铺满 + 底部精简工具栏。写字链路（Win32 指针钩子）直接作用在本窗口。
        let toolbar_el = crate::toolbar::render_toolbar(self, cx, &self.toolbar_state);
        // 统一渲染：三种模式共用同一套 canvas + toolbar 布局，避免不同分支
        // 因元素 move/布局差异导致白板模式工具栏不显示、点不动。
        div()
            .size_full()
            .relative()
            .bg(if self.window_mode == fink_platform::WindowMode::Board {
                Theme::canvas_bg(dark)
            } else {
                gpui::rgba(0x00_000000)
            })
            .child(
                div().absolute().top(gpui::px(0.)).left(gpui::px(0.))
                    .right(gpui::px(0.)).bottom(gpui::px(0.))
                    .child(canvas_area)
.child(if self.exhibit_open {
                                div()
                                    .absolute().top(gpui::px(16.)).right(gpui::px(16.))
                                    .w(gpui::px(300.)).h(gpui::px(210.))
                                    .bg(Theme::toolbar_bg(dark))
                                    .border_1().border_color(Theme::toolbar_border(dark))
                                    .rounded(gpui::px(10.))
                                    .flex().flex_col().items_center().justify_center().gap(gpui::px(6.))
                                    .child(div().text_size(gpui::px(13.)).text_color(Theme::ink(dark))
                                        .child(if self.exhibit_frozen { "视频展台 · 已定格" } else { "视频展台" }))
                                    .child(div().w(gpui::px(270.)).h(gpui::px(140.))
                                        .bg(gpui::rgba(0x11_000000)).rounded(gpui::px(6.)).overflow_hidden()
                                        .child({
                                            let frame = self.exhibit_frame.clone();
                                            if let Some(path) = frame {
                                                gpui::img(path.as_path()).w_full().h_full().into_any_element()
                                            } else {
                                                div().size_full().flex().items_center().justify_center()
                                                    .text_size(gpui::px(11.)).text_color(Theme::muted(dark))
                                                    .child(if self.exhibit_error.is_some() { "屏幕采集不可用" } else { "正在采集屏幕…" })
                                                    .into_any_element()
                                            }
                                        }))
                                    .child(
                                        div().flex().gap(gpui::px(6.))
                                            .child(
                                                div().id("ex-refresh").px(gpui::px(9.)).py(gpui::px(3.))
                                                    .rounded(gpui::px(5.)).bg(Theme::selected_tool_bg(dark))
                                                    .text_size(gpui::px(11.)).text_color(Theme::ink(dark))
                                                    .child("抓拍")
                                                    .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| v.refresh_exhibit(cx))),
                                            )
                                            .child(
                                                div().id("ex-freeze").px(gpui::px(9.)).py(gpui::px(3.))
                                                    .rounded(gpui::px(5.)).bg(Theme::selected_tool_bg(dark))
                                                    .text_size(gpui::px(11.)).text_color(Theme::ink(dark))
                                                    .child("定格")
                                                    .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| v.toggle_exhibit_freeze(cx))),
                                            )
                                            .child(
                                                div().id("ex-close").px(gpui::px(9.)).py(gpui::px(3.))
                                                    .rounded(gpui::px(5.)).bg(Theme::selected_tool_bg(dark))
                                                    .text_size(gpui::px(11.)).text_color(Theme::ink(dark))
                                                    .child("关闭")
                                                    .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| v.toggle_exhibit(cx))),
                                            ),
                                    )
                                    .into_any_element()
                            } else {
                                div().into_any_element()
                            })
            )
            .child(
                div().absolute().bottom(gpui::px(0.)).left(gpui::px(0.)).right(gpui::px(0.))
                    .child(toolbar_el),
            )
            .child(
                // 顶栏：三种形态都常驻，避免白板/覆盖层找不到状态与退出入口
                div().absolute().top(gpui::px(0.)).left(gpui::px(0.)).right(gpui::px(0.))
                    .child(chrome).into_any_element()
            )
            .child(settings_panel)
            .into_any_element()
    }
}
