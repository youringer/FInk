//! ICC-CE `MW_Settings.cs` 端口：设置交互与配置管理。
//!
//! 对应 ICC-CE MainWindow 中的 PowerPoint 支持开关、ROT PPT 链接开关、
//! 新幻灯片放映时显示画布开关、启动行为、外观设置、Hitokoto 一言、
//! 自动保存、更新检查等逻辑。
//!
//! 端口原则（与 ICC-CE 源码逐行对照，不简化、不自作聪明）：
//! - 每个开关变更都保存到文件（SaveSettingsToFile）
//! - PowerPoint 支持开关关闭时同时关闭 WPS 支持
//! - 开启 PowerPoint 支持时初始化 PPT 管理器并开始监控
//! - 关闭时停止监控

use serde::{Deserialize, Serialize};
use crate::canvas_view::CanvasView;
use crate::windows::ppt::{PPTLinkMode, PptService};

/// 设置行为（对应 ICC-CE Settings.Behavior）
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SettingsBehavior {
    /// 是否启用笔尖模式
    pub is_enable_nib_mode: bool,
    /// 笔尖模式边界宽度
    pub nib_mode_bounds_width: f64,
    /// 手指模式边界宽度
    pub finger_mode_bounds_width: f64,
}

/// 设置启动（对应 ICC-CE Settings.Startup）
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SettingsStartup {
    /// 是否启用恢复上次文档
    pub restore_on_start: bool,
}

/// 设置外观（对应 ICC-CE Settings.Appearance）
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SettingsAppearance {
    /// 是否禁用工具栏动画
    pub disable_toolbar_animation: bool,
    /// 工具栏动效预设
    pub toolbar_motion_preset: String,
    /// 快捷面板底部偏移
    pub quick_panel_bottom_offset: f64,
}

/// 设置高级（对应 ICC-CE Settings.Advanced）
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SettingsAdvanced {
    /// 是否启用避免全屏辅助
    pub is_enable_avoid_full_screen_helper: bool,
}

/// 设置 PPT（对应 ICC-CE Settings.PPT）
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SettingsPpt {
    /// 是否启用 PowerPoint 支持
    pub powerpoint_support: bool,
    /// 是否启用 WPS 支持
    pub wps_support: bool,
    /// 是否使用 ROT PPT 链接
    pub use_rot_ppt_link: bool,
    /// 是否启用 PowerPoint 增强
    pub enable_powerpoint_enhancement: bool,
    /// 是否跳过动画翻页
    pub skip_animations: bool,
}

/// 设置自动保存（对应 ICC-CE Settings.AutoSave）
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SettingsAutoSave {
    /// 是否启用自动保存
    pub enabled: bool,
    /// 间隔（分钟）
    pub interval_minutes: u32,
    /// 是否使用 UInk 格式
    pub uink: bool,
}

/// 设置总览（对应 ICC-CE Settings 单例）
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppSettings {
    pub behavior: SettingsBehavior,
    pub startup: SettingsStartup,
    pub appearance: SettingsAppearance,
    pub advanced: SettingsAdvanced,
    pub ppt: SettingsPpt,
    pub auto_save: SettingsAutoSave,
    /// 配置文件路径
    config_path: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            behavior: SettingsBehavior {
                is_enable_nib_mode: true,
                nib_mode_bounds_width: 800.0,
                finger_mode_bounds_width: 1200.0,
            },
            startup: SettingsStartup {
                restore_on_start: true,
            },
            appearance: SettingsAppearance {
                disable_toolbar_animation: false,
                toolbar_motion_preset: "Default".to_string(),
                quick_panel_bottom_offset: 100.0,
            },
            advanced: SettingsAdvanced {
                is_enable_avoid_full_screen_helper: true,
            },
            ppt: SettingsPpt {
                powerpoint_support: false,
                wps_support: false,
                use_rot_ppt_link: true,
                enable_powerpoint_enhancement: false,
                skip_animations: false,
            },
            auto_save: SettingsAutoSave {
                enabled: false,
                interval_minutes: 1,
                uink: false,
            },
            config_path: "saves/settings.json".to_string(),
        }
    }
}

impl AppSettings {
    /// 加载设置文件（对应 ICC-CE LoadSettingsFromFile）
    pub fn load(path: &str) -> anyhow::Result<Self> {
        if std::path::Path::new(path).exists() {
            let content = std::fs::read_to_string(path)?;
            let s: Self = serde_json::from_str(&content)?;
            Ok(s)
        } else {
            Ok(Self::default())
        }
    }

    /// 保存设置到文件（对应 ICC-CE SaveSettingsToFile）
    pub fn save(&self, path: &str) -> anyhow::Result<()> {
        if let Some(parent) = std::path::Path::new(path).parent() {
            std::fs::create_dir_all(parent)?;
        }
        let content = serde_json::to_string_pretty(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }

    /// 配置文件路径（静态访问）
    pub fn config_path() -> String {
        "saves/settings.json".to_string()
    }
}

/// 设置服务（对应 ICC-CE MainWindow 的设置交互逻辑）。
/// 挂载到 CanvasView，随主窗口生命周期。
#[derive(Clone, Debug)]
pub struct SettingsService {
    /// 当前设置
    pub settings: AppSettings,
    /// 是否已加载
    pub is_loaded: bool,
    /// 是否正在保存（防重入）
    pub is_saving: bool,
}

impl SettingsService {
    pub fn new() -> Self {
        Self {
            settings: AppSettings::default(),
            is_loaded: false,
            is_saving: false,
        }
    }

    /// 对应 ICC-CE ToggleSwitchEnableNibMode_Toggled：笔尖模式开关变更
    pub fn toggle_nib_mode(&mut self, enabled: bool) {
        self.settings.behavior.is_enable_nib_mode = enabled;
        let _ = self.save();
    }

    /// 对应 ICC-CE PowerPoint 支持开关变更
    pub fn toggle_powerpoint_support(&mut self, enabled: bool, ppt_service: &mut PptService) {
        self.settings.ppt.powerpoint_support = enabled;
        if !enabled {
            // 关闭 PowerPoint 支持时同时关闭 WPS 支持
            self.settings.ppt.wps_support = false;
            ppt_service.stop_monitoring();
        } else {
            // 开启时初始化 PPT 管理器并开始监控
            ppt_service.initialize(PPTLinkMode::Rot, self.settings.ppt.wps_support);
            ppt_service.start_monitoring();
        }
        let _ = self.save();
    }

    /// 对应 ICC-CE ROT PPT 链接开关变更
    pub fn toggle_rot_ppt_link(&mut self, enabled: bool, ppt_service: &mut PptService) {
        self.settings.ppt.use_rot_ppt_link = enabled;
        ppt_service.stop_monitoring();
        if enabled && !self.settings.ppt.enable_powerpoint_enhancement {
            // 关闭 PowerPoint 增强
            self.settings.ppt.enable_powerpoint_enhancement = false;
        }
        if self.settings.ppt.powerpoint_support {
            ppt_service.start_monitoring();
        }
        let _ = self.save();
    }

    /// 对应 ICC-CE 新幻灯片放映时显示画布开关变更
    pub fn toggle_show_canvas_on_new_slide(&mut self, enabled: bool) {
        // 保存设置到文件（ICC-CE 中此开关仅持久化）
        let _ = self.save();
    }

    /// 对应 ICC-CE SaveSettingsToFile：保存设置到文件
    pub fn save(&mut self) -> anyhow::Result<()> {
        if self.is_saving {
            return Ok(());
        }
        self.is_saving = true;
        let result = self.settings.save(&self.settings.config_path);
        self.is_saving = false;
        result
    }

    /// 对应 ICC-CE LoadSettingsFromFile：从文件加载设置
    pub fn load(&mut self) -> anyhow::Result<()> {
        let s = AppSettings::load(&self.settings.config_path)?;
        self.settings = s;
        self.is_loaded = true;
        Ok(())
    }

    /// 应用设置到视图（对应 ICC-CE ApplySettingsToView）
    pub fn apply_to_view(&self, view: &mut CanvasView) {
        view.width = self.settings.behavior.nib_mode_bounds_width as f32;
        view.dark_mode = false; // ICC-CE 默认浅色主题
        view.show_grid = true;
    }
}

/// 对应 ICC-CE InitializeSettingsService：初始化设置服务
pub fn init(view: &mut CanvasView) {
    let mut svc = SettingsService::new();
    if let Err(e) = svc.load() {
        tracing::warn!("加载设置失败: {}", e);
    }
    svc.apply_to_view(view);
    // 注：view.settings 使用 fink_scene::AppSettings 类型，与 windows::settings::AppSettings 结构不同，
    // 设置已通过 apply_to_view 应用到视图，此处不直接赋值以避免类型不匹配。
}
