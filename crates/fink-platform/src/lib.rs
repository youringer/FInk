//! fink-platform —— 枫墨平台输入与系统能力层
//!
//! 直接对接 Win32，绕开 GPUI 触摸/压感缺口：
//! - 指针事件（鼠标/触摸/笔，含压感与倾斜）
//! - 超级置顶、鼠标穿透、全局热键

pub mod pointer;
pub mod win32_input;
pub mod window_ctl;
pub mod uia;
pub mod gesture;
pub mod screenshot;
pub mod hotkey;
pub mod camera;
pub mod audio;
pub mod blocker;
pub mod logging;
pub mod single_instance;
pub mod tray;
pub mod ppt;
pub mod webdav;

/// 当前 UNIX 毫秒（供日志与时间戳用）
pub fn now_ms_u64() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub use pointer::{PointerDevice, PointerEvent, PointerPhase};
pub use gesture::{Gesture, GestureConfig, GestureRecognizer};
pub use win32_input::{channel, hotkey_channel, install, uninstall, HotkeyReceiver, PointerReceiver, is_select_mode, set_select_mode, set_select_mode_addr};
pub use uia::{apply_topmost, diagnose, is_topmost, TopmostLevel, UiaStatus};
pub use window_ctl::{
    client_size_addr, hide_from_taskbar, is_click_through, register_hotkey, register_hotkey_addr, screen_size, set_annotation_active, set_annotation_active_addr,
    place_floating_bar, place_floating_bar_with_menu, set_borderless, set_click_through, set_mode,
    set_mode_addr, set_opacity, setup_toolbar_window, set_topmost, set_topmost_addr,
    unregister_hotkey,
    WindowMode, MOD_ALT_KEY, MOD_CTRL, MOD_SHIFT_KEY,
    all_monitors, primary_monitor, enum_monitors, MonitorInfo,
    monitor_at, move_window_to_monitor,
};
pub use screenshot::{capture_screen, capture_region, save_bmp, screenshot_path, CapturedImage};
pub use hotkey::{Hotkey, HotkeyAction, HotkeyConfig, parse_hotkey};
pub use camera::{ExhibitInput, crop, grab_frame};
pub use audio::{get_volume, set_volume, is_muted, set_mute};
pub use blocker::{
    default_rules, foreground_window, resolve_action, BlockAction, BlockRule, ForegroundWindow,
    TopmostVote,
};
pub use logging::{
    crash_log_path, current_log_path, install_panic_hook, log_dir, Level, LevelFilter, LogBuffer,
    LogEntry,
};
pub use single_instance::{notify_already_running, SingleInstance};
pub use tray::{TrayIcon, TRAY_ID, WM_TRAY};
