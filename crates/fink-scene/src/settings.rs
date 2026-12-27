//! 完整设置面板配置（可序列化持久化，可单测）

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// 书写相关设置
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PenSettings {
    pub width: f32,
    pub color: u32,
    pub pressure_enabled: bool,
    pub prediction_enabled: bool,
    pub auto_beautify: bool,
}

impl Default for PenSettings {
    fn default() -> Self {
        Self {
            width: 4.0,
            color: 0xff1f2430,
            pressure_enabled: true,
            prediction_enabled: true,
            auto_beautify: false,
        }
    }
}

/// 画布与视图设置
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct CanvasSettings {
    pub show_grid: bool,
    pub grid_size: f32,
    pub dark_mode: bool,
    pub pen_only: bool,
    pub palm_reject: bool,
    /// 手掌擦大橡皮半径（像素，屏幕坐标），对应 ICC-CE boundwidth 类参数
    pub palm_erase_radius: f32,
    pub snap_enabled: bool,
}

impl Default for CanvasSettings {
    fn default() -> Self {
        Self {
            show_grid: true,
            grid_size: 50.0,
            dark_mode: false,
            pen_only: false,
            palm_reject: true,
            palm_erase_radius: 55.0,
            snap_enabled: true,
        }
    }
}

/// 自动化设置
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AutomationSettings {
    pub auto_save: bool,
    pub auto_save_interval_sec: u32,
    pub restore_on_start: bool,
    pub silent_update_hour: u32,
    pub auto_screenshot_on_page_change: bool,
}

impl Default for AutomationSettings {
    fn default() -> Self {
        Self {
            auto_save: true,
            auto_save_interval_sec: 120,
            restore_on_start: true,
            silent_update_hour: 3,
            auto_screenshot_on_page_change: false,
        }
    }
}

/// 完整设置（一个 JSON 文件）
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AppSettings {
    pub pen: PenSettings,
    pub canvas: CanvasSettings,
    pub automation: AutomationSettings,
    /// 热键组合（动作名 → 组合字符串），与 fink-platform 热键解析对接
    pub hotkeys: std::collections::HashMap<String, String>,
}

impl AppSettings {
    pub fn validate(&self) -> Result<(), String> {
        if !(1.0..=40.0).contains(&self.pen.width) {
            return Err("笔宽需在 1..=40 之间".into());
        }
        if !(8.0..=200.0).contains(&self.canvas.grid_size) {
            return Err("网格尺寸需在 8..=200 之间".into());
        }
        if self.automation.auto_save_interval_sec < 10 {
            return Err("自动保存间隔不得小于 10 秒".into());
        }
        if self.automation.silent_update_hour > 23 {
            return Err("静默更新时段需在 0..=23 之间".into());
        }
        Ok(())
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        self.validate()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| e.to_string())
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let json = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let s: Self = serde_json::from_str(&json).map_err(|e| e.to_string())?;
        s.validate()?;
        Ok(s)
    }

    pub fn config_path() -> PathBuf {
        Path::new("E:/FInk/settings.json").to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        assert!(AppSettings::default().validate().is_ok());
    }

    #[test]
    fn validation_catches_bad_width() {
        let mut s = AppSettings::default();
        s.pen.width = 100.0;
        assert!(s.validate().is_err());
    }

    #[test]
    fn roundtrip_save_load() {
        let dir = Path::new("E:/FInk/tmp/settings_test");
        let path = dir.join("settings.json");
        let mut s = AppSettings::default();
        s.canvas.dark_mode = true;
        s.automation.auto_save_interval_sec = 60;
        s.save(&path).unwrap();
        let loaded = AppSettings::load(&path).unwrap();
        assert!(loaded.canvas.dark_mode);
        assert_eq!(loaded.automation.auto_save_interval_sec, 60);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn rejects_invalid_interval() {
        let mut s = AppSettings::default();
        s.automation.auto_save_interval_sec = 1;
        assert!(s.save(&Path::new("E:/FInk/tmp/bad.json")).is_err());
    }
}
