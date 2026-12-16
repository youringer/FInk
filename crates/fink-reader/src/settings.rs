//! 枫阅桌面端：设置持久化（读写 E:/FInk/saves/reader_settings.json）

use serde::{Deserialize, Serialize};

use crate::theme::{OsStyle, ReadMode};

/// 持久化到本地的阅读设置
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub font_size: f32,
    pub line_spacing: f32,
    pub os: String,        // "win7" | "win10"
    pub mode: String,      // "normal" | "night" | "powersave"
    pub osc: bool,         // 任务栏小窗开启
    pub osc_text: String,  // 任务栏显示的小说文字
    pub topmost: bool,     // UIA 置顶
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            font_size: 17.0,
            line_spacing: 2.0,
            os: "win10".into(),
            mode: "normal".into(),
            osc: false,
            osc_text: String::new(),
            topmost: true,
        }
    }
}

impl Settings {
    pub fn path() -> std::path::PathBuf {
        std::path::Path::new("E:/FInk/saves").join("reader_settings.json")
    }

    pub fn load() -> Self {
        match std::fs::read_to_string(Self::path()) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all("E:/FInk/saves");
        let _ = std::fs::write(Self::path(), serde_json::to_string_pretty(self).unwrap_or_default());
    }

    pub fn theme_os(&self) -> OsStyle {
        match self.os.as_str() { "win7" => OsStyle::Win7, _ => OsStyle::Win10 }
    }

    pub fn read_mode(&self) -> ReadMode {
        match self.mode.as_str() {
            "night" => ReadMode::Night,
            "powersave" => ReadMode::PowerSave,
            _ => ReadMode::Normal,
        }
    }
}
