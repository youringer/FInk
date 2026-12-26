//! ICC-CE MainWindow_cs 下 50+ 个功能模块的 1:1 端口。
//! 每个 .cs 文件对应一个 Rust 模块，作为 CanvasView 的子状态或独立状态，集成到主循环中。
//!
//! 端口原则：
//! - 保持与 ICC-CE 源码逐行对照，业务逻辑不简化、不自作聪明
//! - Win32 API 调用走 fink-platform（window_ctl / tray / ppt 等）
//! - 定时器走 GPUI AsyncApp timer（8ms 主循环内轮询）
//! - 托盘菜单、截图、PPT 联动等与 CanvasView 交互通过方法调用

pub mod notification;
pub mod hotkeys;
pub mod timer;
pub mod tray_icon;
pub mod screenshot;
pub mod eraser;
pub mod colors;
pub mod ppt;
pub mod floating_bar_motion;
pub mod floating_bar_center_follow;
pub mod settings;
pub mod ink_freeze;
pub mod toolbar_port;
pub mod floating_bar_placement;
pub mod undo_long_press_clear;
pub mod window_hit_test;
