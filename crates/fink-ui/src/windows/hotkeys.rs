//! ICC-CE `MW_Hotkeys.cs` 端口：全局热键、PPT 翻页钩子、滚轮穿透。
//!
//! 对应 ICC-CE MainWindow 中的 PageUp/PageDown 钩子、滚轮穿透注入、各类工具切换热键等。

use gpui::{Context};
use fink_platform::{set_click_through};
use std::ffi::c_void;
use winapi::shared::windef::HWND;
use winapi::um::winuser::{
    SendInput, INPUT, MOUSEINPUT, MOUSEEVENTF_WHEEL, INPUT_MOUSE,
};

/// 按键枚举（对应 ICC-CE 中的键值）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Down,
    PageDown,
    Right,
    N,
    Space,
    Up,
    PageUp,
    Left,
    P,
    Other,
}

/// 滚轮穿透状态（对应 ICC-CE `_wheelPassthroughInProgress` / `_lastForwardedWheelTick`）
pub struct WheelPassthrough {
    pub in_progress: bool,
    pub last_forwarded_tick_ms: u64,
}

impl WheelPassthrough {
    pub fn new() -> Self {
        Self {
            in_progress: false,
            last_forwarded_tick_ms: 0,
        }
    }

    /// 对应 ICC-CE ForwardMouseWheelToUnderlyingWindow。
    /// 临时给自身加 WS_EX_TRANSPARENT，注入同方向滚轮，系统会按 Z 序派发到下层窗口。
    pub fn forward_mouse_wheel(&mut self, hwnd: isize, delta: i16, now_ms: u64) -> bool {
        if self.in_progress {
            return false;
        }
        if now_ms - self.last_forwarded_tick_ms < 16 {
            return false;
        }

        self.in_progress = true;
        self.last_forwarded_tick_ms = now_ms;

        // 记录原始 ExStyle 并加 WS_EX_TRANSPARENT
        unsafe { set_click_through(hwnd as HWND, true) };

        // 注入滚轮事件
        unsafe {
            let mut input = INPUT {
                type_: INPUT_MOUSE,
                u: std::mem::zeroed(),
            };
            *input.u.mi_mut() = MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: delta as u32,
                dwFlags: MOUSEEVENTF_WHEEL,
                time: 0,
                dwExtraInfo: 0,
            };
            SendInput(1, &mut input, std::mem::size_of::<INPUT>() as i32);
        }

        true
    }

    pub fn finish_restore(&mut self, hwnd: isize) {
        unsafe { set_click_through(hwnd as HWND, false) };
        self.in_progress = false;
    }
}

/// PPT 翻页热键处理（对应 ICC-CE Main_Grid_PreviewKeyDown / KeyExit 等）
pub struct HotkeyHandler {
    pub wheel: WheelPassthrough,
}

impl HotkeyHandler {
    pub fn new() -> Self {
        Self {
            wheel: WheelPassthrough::new(),
        }
    }

    /// 对应 ICC-CE Main_Grid_PreviewKeyDown：PPT 放映模式下的方向键翻页
    pub fn on_key_down(&self, key: Key, ppt_active: bool, current_mode: i32) -> Option<PageAction> {
        if !ppt_active || current_mode != 0 {
            return None;
        }

        match key {
            Key::Down | Key::PageDown | Key::Right | Key::N | Key::Space => {
                Some(PageAction::Next)
            }
            Key::Up | Key::PageUp | Key::Left | Key::P => {
                Some(PageAction::Prev)
            }
            _ => None,
        }
    }

    /// 对应 ICC-CE KeyExit：退出 PPT 放映
    pub fn on_exit(&self, current_mode: i32, ppt_active: bool) -> Option<ExitAction> {
        if current_mode != 0 {
            return Some(ExitAction::SwitchToBlackboard);
        }
        if ppt_active {
            return Some(ExitAction::ExitPPT);
        }
        None
    }

    /// 对应 ICC-CE KeyChangeToDrawTool / KeyChangeToEraser 等工具切换
    pub fn on_switch_tool(&self, tool: SwitchTool, folded: bool) -> SwitchToolAction {
        if folded {
            SwitchToolAction::UnfoldThen(tool)
        } else {
            SwitchToolAction::Direct(tool)
        }
    }
}

/// 页面翻页动作
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageAction {
    Next,
    Prev,
}

/// 退出动作
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExitAction {
    SwitchToBlackboard,
    ExitPPT,
}

/// 要切换的工具
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchTool {
    Draw,
    Eraser,
    Select,
    Board,
    Line,
}

/// 切换工具动作
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchToolAction {
    /// 先展开浮动栏，再切工具
    UnfoldThen(SwitchTool),
    /// 直接切
    Direct(SwitchTool),
}
