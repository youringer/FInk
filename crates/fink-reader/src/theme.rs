//! 枫阅桌面端主题：Win7 Aero + Win10 Fluent 双版本
//!
//! - Win7：Aero 毛玻璃、蓝色渐变标题栏 (#DBECFD~#F5F9FE)、圆角按钮、内发光反馈
//! - Win10：Fluent 亚克力、克制圆角 (2px/8px)、#0078d4 品牌蓝、光感深度
//! - 无 AI 设计感、无渐变滥用、轻量美观
//! - 省电模式：黑白主题、零动画

use gpui::Rgba;

/// 操作系统版本风格
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsStyle {
    Win7,   // Aero
    Win10,  // Fluent
}

/// 阅读模式
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadMode {
    Normal,   // 普通
    Night,    // 夜间
    PowerSave, // 省电（黑白，无动画）
}

/// 主题色板
pub struct Theme {
    pub os: OsStyle,
    pub mode: ReadMode,
}

impl Theme {
    pub fn new(os: OsStyle) -> Self {
        Self { os, mode: ReadMode::Normal }
    }

    /// 主背景色（窗口/画布底）
    pub fn canvas_bg(&self) -> Rgba {
        match (self.os, self.mode) {
            (OsStyle::Win7, ReadMode::PowerSave) => gpui::rgb(0x000000),
            (OsStyle::Win7, ReadMode::Night) => gpui::rgb(0x1a1a1a),
            (OsStyle::Win7, _) => gpui::rgb(0xf4f3ef), // 纸米色
            (OsStyle::Win10, ReadMode::PowerSave) => gpui::rgb(0x000000),
            (OsStyle::Win10, ReadMode::Night) => gpui::rgb(0x121212),
            (OsStyle::Win10, _) => gpui::rgb(0xfafafa),
        }
    }

    /// 卡片/面板背景
    pub fn surface(&self) -> Rgba {
        match (self.os, self.mode) {
            (OsStyle::Win7, ReadMode::PowerSave) => gpui::rgb(0x111111),
            (OsStyle::Win7, ReadMode::Night) => gpui::rgb(0x252525),
            (OsStyle::Win7, _) => gpui::rgb(0xffffff),
            (OsStyle::Win10, ReadMode::PowerSave) => gpui::rgb(0x111111),
            (OsStyle::Win10, ReadMode::Night) => gpui::rgb(0x1e1e1e),
            (OsStyle::Win10, _) => gpui::rgb(0xffffff),
        }
    }

    /// 主文字色
    pub fn ink(&self) -> Rgba {
        match self.mode {
            ReadMode::PowerSave => gpui::rgb(0xffffff),
            ReadMode::Night => gpui::rgb(0xd4d4d4),
            _ => gpui::rgb(0x262522),
        }
    }

    /// 次要文字色
    pub fn ink_sub(&self) -> Rgba {
        match self.mode {
            ReadMode::PowerSave => gpui::rgb(0xaaaaaa),
            ReadMode::Night => gpui::rgb(0x8a8a8a),
            _ => gpui::rgb(0x8a6a52),
        }
    }

    /// 强调色（Win7 蓝 / Win10 Fluent 蓝）
    pub fn accent(&self) -> Rgba {
        if self.mode == ReadMode::PowerSave {
            return gpui::rgb(0xffffff);
        }
        match self.os {
            OsStyle::Win7 => gpui::rgb(0x4a90e2), // Win7 蓝
            OsStyle::Win10 => gpui::rgb(0x0078d4), // Fluent 蓝
        }
    }

    /// 强调色深色（按下/悬停）
    pub fn accent_strong(&self) -> Rgba {
        match self.os {
            OsStyle::Win7 => gpui::rgb(0x2c5f9e),
            OsStyle::Win10 => gpui::rgb(0x106ebe),
        }
    }

    /// 边框色
    pub fn border(&self) -> Rgba {
        match self.mode {
            ReadMode::PowerSave => gpui::rgb(0x333333),
            ReadMode::Night => gpui::rgb(0x3d362e),
            _ => gpui::rgb(0xe7e2d8),
        }
    }

    /// 分割线色
    pub fn divider(&self) -> Rgba {
        match self.mode {
            ReadMode::PowerSave => gpui::rgb(0x222222),
            ReadMode::Night => gpui::rgb(0x2b2723),
            _ => gpui::rgb(0xd8cabc),
        }
    }

    /// 省电模式开关
    pub fn power_save(&self) -> bool {
        self.mode == ReadMode::PowerSave
    }

    /// 是否启用动画（省电模式关闭动画）
    pub fn animations(&self) -> bool {
        self.mode != ReadMode::PowerSave
    }

    /// 圆角半径（Win10 更克制）
    pub fn radius_card(&self) -> f32 {
        if self.power_save() { return 4.0; }
        match self.os {
            OsStyle::Win7 => 10.0,
            OsStyle::Win10 => 8.0,
        }
    }

    pub fn radius_btn(&self) -> f32 {
        if self.power_save() { return 2.0; }
        match self.os {
            OsStyle::Win7 => 14.0,
            OsStyle::Win10 => 2.0,
        }
    }

    /// 标题栏高度
    pub fn title_height(&self) -> f32 {
        match self.os {
            OsStyle::Win7 => 30.0,
            OsStyle::Win10 => 40.0,
        }
    }

    /// 任务栏文字小窗背景
    pub fn taskbar_bg(&self) -> Rgba {
        match self.mode {
            ReadMode::PowerSave => gpui::rgb(0x111111),
            ReadMode::Night => gpui::rgb(0x1e1e1e),
            _ if self.os == OsStyle::Win7 => gpui::rgba(0xf4f3efe0),
            _ => gpui::rgba(0xfafafae0),
        }
    }
}

// 兼容别名：有些旧代码用 Rgua
type Rgua = Rgba;

/// Win7 Aero 标题栏渐变色
pub const AERO_TOP: u32 = 0xDBECFD;
pub const AERO_BOTTOM: u32 = 0xF5F9FE;

/// Win10 Fluent 品牌蓝
pub const FLUENT_BLUE: u32 = 0x0078d4;

/// 省电黑白
pub const POWERSAVE_BG: u32 = 0x000000;
pub const POWERSAVE_FG: u32 = 0xffffff;
