//! 窗口系统能力：超级置顶、鼠标穿透、全局热键
//! 对应 Inkeys 超级置顶与 ICC-CE 的置顶投票/穿透滚轮。

use winapi::shared::minwindef::DWORD;
use winapi::shared::windef::HWND;
use winapi::um::winuser::{
    SetWindowPos, GetWindowLongW, SetWindowLongW, RegisterHotKey, UnregisterHotKey,
    HWND_TOPMOST, HWND_NOTOPMOST, SWP_NOMOVE, SWP_NOSIZE, SWP_NOACTIVATE,
    GWL_EXSTYLE, WS_EX_TRANSPARENT, WS_EX_LAYERED, MOD_ALT, MOD_CONTROL, MOD_SHIFT,
    WM_HOTKEY,
};

/// 设置/取消超级置顶
pub fn set_topmost(hwnd: HWND, topmost: bool) {
    let insert = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
    unsafe {
        SetWindowPos(
            hwnd, insert, 0, 0, 0, 0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// 设置鼠标穿透（批注画布不拦截下层应用的点击）
pub fn set_click_through(hwnd: HWND, enabled: bool) {
    unsafe {
        // GetWindowLongW 返回 i32(LONG)，样式常量是 DWORD(u32)，需转换后位运算
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as DWORD;
        let new_ex = if enabled {
            ex | WS_EX_TRANSPARENT | WS_EX_LAYERED
        } else {
            ex & !WS_EX_TRANSPARENT
        };
        SetWindowLongW(hwnd, GWL_EXSTYLE, new_ex as i32);
    }
}

/// 全局热键（返回注册是否成功）。mods 用本模块导出的 MOD_CTRL 等常量。
pub fn register_hotkey(hwnd: HWND, id: i32, mods: u32, vk: u32) -> bool {
    unsafe { RegisterHotKey(hwnd, id, mods, vk) != 0 }
}

pub fn unregister_hotkey(hwnd: HWND, id: i32) {
    unsafe { UnregisterHotKey(hwnd, id) };
}

/// 修饰键常量（LPARAM/isize 风格），供 register_hotkey 使用
pub const MOD_CTRL: u32 = MOD_CONTROL as u32;
pub const MOD_ALT_KEY: u32 = MOD_ALT as u32;
pub const MOD_SHIFT_KEY: u32 = MOD_SHIFT as u32;
pub const HOTKEY_MSG: u32 = WM_HOTKEY;
