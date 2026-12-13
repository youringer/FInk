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

pub use pointer::{PointerDevice, PointerEvent, PointerPhase};
pub use gesture::{Gesture, GestureConfig, GestureRecognizer};
pub use win32_input::{channel, install, uninstall, PointerReceiver};
pub use uia::{apply_topmost, diagnose, is_topmost, TopmostLevel, UiaStatus};
pub use screenshot::{capture_screen, save_bmp, screenshot_path, CapturedImage};
pub use hotkey::{Hotkey, HotkeyAction, HotkeyConfig, parse_hotkey};
pub use camera::{ExhibitInput, crop, grab_frame};
