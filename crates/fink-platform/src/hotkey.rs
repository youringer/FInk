//! 全局热键：可配置的快捷键组合（纯解析逻辑可单测 + Win32 注册）
//! 支持 Ctrl / Alt / Shift / Win + 单键，如 "Ctrl+Shift+A"、"F12"。

use std::collections::HashMap;
use std::sync::atomic::{AtomicI32, Ordering};

/// 修饰键位掩码（与 Win32 MOD_* 对齐）
pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_WIN: u32 = 0x0008;

/// 解析后的热键
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotkey {
    pub mods: u32,
    /// 虚拟键码（VK_*），A-Z 用其 ASCII 大写值
    pub vk: u32,
}

/// 解析快捷键字符串，失败返回错误信息
pub fn parse_hotkey(s: &str) -> Result<Hotkey, String> {
    let parts: Vec<&str> = s.split('+').map(|p| p.trim()).filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return Err("空热键".to_string());
    }
    let mut mods = 0u32;
    let mut key: Option<u32> = None;
    for part in parts {
        let up = part.to_uppercase();
        let m = match up.as_str() {
            "CTRL" | "CONTROL" => Some(MOD_CONTROL),
            "ALT" => Some(MOD_ALT),
            "SHIFT" => Some(MOD_SHIFT),
            "WIN" | "META" | "SUPER" => Some(MOD_WIN),
            _ => None,
        };
        if let Some(m) = m {
            mods |= m;
            continue;
        }
        let vk = parse_key(&up).ok_or_else(|| format!("无法识别的键: {}", part))?;
        if key.is_some() {
            return Err("只能指定一个主键".to_string());
        }
        key = Some(vk);
    }
    let vk = key.ok_or_else(|| "缺少主键".to_string())?;
    Ok(Hotkey { mods, vk })
}

/// 主键 → VK 码：单字母/数字、F1-F12、以及常见键名
fn parse_key(up: &str) -> Option<u32> {
    if up.len() == 1 {
        let b = up.as_bytes()[0];
        if b.is_ascii_uppercase() || b.is_ascii_digit() {
            return Some(b as u32);
        }
        return match up {
            "-" => Some(0xBD), "=" => Some(0xBB), "[" => Some(0xDB),
            "]" => Some(0xDD), ";" => Some(0xBA), "'" => Some(0xC0),
            "," => Some(0xBC), "." => Some(0xBE), "/" => Some(0xBF),
            _ => None,
        };
    }
    if let Some(n) = up.strip_prefix('F') {
        if let Ok(v) = n.parse::<u32>() {
            if (1..=24).contains(&v) {
                return Some(0x6F + v); // VK_F1 = 0x70 → 0x6F + n
            }
        }
    }
    let named = match up {
        "SPACE" => 0x20, "ENTER" | "RETURN" => 0x0D, "ESC" | "ESCAPE" => 0x1B,
        "TAB" => 0x09, "BACKSPACE" => 0x08, "DELETE" | "DEL" => 0x2E,
        "INSERT" => 0x2D, "HOME" => 0x24, "END" => 0x23,
        "PAGEUP" => 0x21, "PAGEDOWN" => 0x22,
        "UP" => 0x26, "DOWN" => 0x28, "LEFT" => 0x25, "RIGHT" => 0x27,
        "PRINT" => 0x2A, "PAUSE" => 0x13,
        _ => return None,
    };
    Some(named)
}

/// 热键动作（上层把动作绑定到具体命令）
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HotkeyAction {
    ToggleTopmost,
    Undo,
    Redo,
    Clear,
    Screenshot,
    TogglePenOnly,
    ToggleTheme,
}

/// 热键配置表：动作 → 组合。可序列化为 JSON 持久化。
#[derive(Clone, Debug)]
pub struct HotkeyConfig {
    map: HashMap<HotkeyAction, String>,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        let mut map = HashMap::new();
        map.insert(HotkeyAction::ToggleTopmost, "Ctrl+Shift+Space".into());
        map.insert(HotkeyAction::Undo, "Ctrl+Z".into());
        map.insert(HotkeyAction::Redo, "Ctrl+Y".into());
        map.insert(HotkeyAction::Clear, "Ctrl+Shift+C".into());
        map.insert(HotkeyAction::Screenshot, "Ctrl+Shift+S".into());
        map.insert(HotkeyAction::TogglePenOnly, "Ctrl+Shift+P".into());
        map.insert(HotkeyAction::ToggleTheme, "Ctrl+Shift+T".into());
        Self { map }
    }
}

impl HotkeyConfig {
    pub fn get(&self, action: HotkeyAction) -> Option<&str> {
        self.map.get(&action).map(|s| s.as_str())
    }

    /// 设置热键，返回解析结果（无效组合不写入）
    pub fn set(&mut self, action: HotkeyAction, combo: &str) -> Result<(), String> {
        parse_hotkey(combo)?;
        self.map.insert(action, combo.to_string());
        Ok(())
    }

    /// 解析所有有效热键，供 Win32 RegisterHotKey 使用
    pub fn resolved(&self) -> Vec<(HotkeyAction, Hotkey)> {
        self.map.iter()
            .filter_map(|(a, s)| parse_hotkey(s).ok().map(|h| (*a, h)))
            .collect()
    }

    pub fn actions(&self) -> Vec<HotkeyAction> {
        self.map.keys().copied().collect()
    }
}

/// Win32 热键 ID 分配器：每个 (动作,热键) 分配唯一 id
static NEXT_ID: AtomicI32 = AtomicI32::new(1);

pub fn next_hotkey_id() -> i32 {
    NEXT_ID.fetch_add(1, Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_simple_combo() {
        let h = parse_hotkey("Ctrl+Shift+A").unwrap();
        assert_eq!(h.mods, MOD_CONTROL | MOD_SHIFT);
        assert_eq!(h.vk, b'A' as u32);
    }

    #[test]
    fn parse_function_key() {
        assert_eq!(parse_hotkey("F12").unwrap().vk, 0x7B);
    }

    #[test]
    fn parse_named_key_case_insensitive() {
        let h = parse_hotkey("ctrl+space").unwrap();
        assert_eq!(h.mods, MOD_CONTROL);
        assert_eq!(h.vk, 0x20);
    }

    #[test]
    fn reject_invalid() {
        assert!(parse_hotkey("Ctrl+F99").is_err());
        assert!(parse_hotkey("Ctrl+Nope").is_err());
        assert!(parse_hotkey("Ctrl+").is_err() || parse_hotkey("Ctrl").is_err());
    }

    #[test]
    fn config_defaults_resolve() {
        let cfg = HotkeyConfig::default();
        assert_eq!(cfg.resolved().len(), cfg.actions().len());
        assert_eq!(cfg.get(HotkeyAction::Undo), Some("Ctrl+Z"));
    }

    #[test]
    fn config_rejects_bad_custom() {
        let mut cfg = HotkeyConfig::default();
        assert!(cfg.set(HotkeyAction::Undo, "Ctrl+Bogus").is_err());
        assert_eq!(cfg.get(HotkeyAction::Undo), Some("Ctrl+Z"));
    }
}
