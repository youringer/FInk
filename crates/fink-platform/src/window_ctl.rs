//! 窗口系统能力：超级置顶、鼠标穿透、全局热键
//! 窗口置顶控制与置顶投票/穿透滚轮。

use winapi::shared::minwindef::DWORD;
use winapi::shared::windef::HWND;
use winapi::um::winuser::{
    SetWindowPos, GetWindowLongW, SetWindowLongW, RegisterHotKey, UnregisterHotKey,
    GetSystemMetrics, SetLayeredWindowAttributes, GetClientRect,
    HWND_TOPMOST, HWND_NOTOPMOST, SWP_NOMOVE, SWP_NOSIZE, SWP_NOACTIVATE,
    SWP_FRAMECHANGED, SWP_SHOWWINDOW,
    GWL_EXSTYLE, GWL_STYLE, WS_EX_TRANSPARENT, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_APPWINDOW,
    WS_CAPTION, WS_THICKFRAME, WS_SYSMENU, WS_MAXIMIZEBOX, WS_MINIMIZEBOX,
    WS_BORDER, WS_DLGFRAME,
    LWA_ALPHA, MOD_ALT, MOD_CONTROL, MOD_SHIFT,
    SM_CXSCREEN, SM_CYSCREEN, WM_HOTKEY,
};

/// 窗口形态：悬浮批注覆盖层 / 普通白板窗口
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowMode {
    /// 启动默认：底部居中的悬浮工具条（小窗、置顶、可点、可拖动）
    FloatingBar,
    /// 全屏透明置顶层，铺在任意程序之上书写
    Overlay,
    /// 普通/白板窗口（内嵌视频展台）
    Board,
}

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

/// 注册全局热键（hwnd 地址版）
pub fn register_hotkey_addr(hwnd_addr: usize, id: i32, mods: u32, vk: u32) -> bool {
    if hwnd_addr == 0 { return false; }
    register_hotkey(hwnd_addr as HWND, id, mods, vk)
}

/// 置顶控制（hwnd 地址版）
pub fn set_topmost_addr(hwnd_addr: usize, topmost: bool) {
    if hwnd_addr != 0 { set_topmost(hwnd_addr as HWND, topmost); }
}

/// 修饰键常量（LPARAM/isize 风格），供 register_hotkey 使用
pub const MOD_CTRL: u32 = MOD_CONTROL as u32;
pub const MOD_ALT_KEY: u32 = MOD_ALT as u32;
pub const MOD_SHIFT_KEY: u32 = MOD_SHIFT as u32;
pub const HOTKEY_MSG: u32 = WM_HOTKEY;

/// 设置窗口为无边框（悬浮覆盖层用）
pub fn set_borderless(hwnd: HWND, borderless: bool) {
    unsafe {
        let style = GetWindowLongW(hwnd, GWL_STYLE) as DWORD;
        let strip = WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_MAXIMIZEBOX | WS_MINIMIZEBOX | WS_BORDER | WS_DLGFRAME;
        let new_style = if borderless { style & !strip } else { style | WS_CAPTION | WS_THICKFRAME | WS_SYSMENU };
        SetWindowLongW(hwnd, GWL_STYLE, new_style as i32);
        SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, 0, 0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    }
}

/// 铺满主屏（多显示器时用主屏尺寸）
fn fill_primary_screen(hwnd: HWND) {
    let w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    unsafe {
        SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, w, h, SWP_SHOWWINDOW | SWP_FRAMECHANGED);
    }
}

/// 恢复为居中普通窗口尺寸
/// 悬浮主栏窗口：置顶、无边框、不穿透（按钮可点）
pub fn setup_toolbar_window(hwnd: HWND) {
    set_topmost(hwnd, true);
    set_click_through(hwnd, false);
    set_borderless(hwnd, true);
    place_floating_bar(hwnd);
}

/// 把悬浮主栏放到屏幕底部居中。菜单展开时加高窗口，主栏仍贴底。
pub fn place_floating_bar(hwnd: HWND) {
    place_floating_bar_with_menu(hwnd, false);
}

/// menu_open 时窗口加高 64px，让上方二级菜单不被裁切
pub fn place_floating_bar_with_menu(hwnd: HWND, menu_open: bool) {
    let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let sh = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    let (w, h) = (760, if menu_open { 184 } else { 96 });
    let x = (sw - w) / 2;
    let y = sh - h - 48; // 离底部 48px（避开任务栏）
    unsafe {
        SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_SHOWWINDOW | SWP_FRAMECHANGED);
    }
}

fn restore_window_size(hwnd: HWND) {
    let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let sh = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    // 铺满屏幕工作区：GPUI 内部 bounds 在全屏启动时已固定为屏幕尺寸，
    // 若这里把窗口缩到 3/4，absolute().bottom(0) 会定位到窗口外，
    // 工具栏被裁掉（"白板看不到按钮/点不动"）。保持整屏尺寸最稳妥。
    unsafe {
        SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, sw, sh, SWP_SHOWWINDOW | SWP_FRAMECHANGED);
    }
}

/// 设置窗口透明度（0..=255，仅对 WS_EX_LAYERED 生效）
pub fn set_opacity(hwnd: HWND, alpha: u8) {
    unsafe {
        SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);
    }
}

/// 切换到指定形态。
/// Overlay：全屏透明置顶，但【默认鼠标穿透】——不挡下层应用操作，
///         只有激活批注模式（set_annotation_active(true)）时才接收笔/触摸。
/// Board：普通窗口，用于白板独立书写。
pub fn set_mode(hwnd: HWND, mode: WindowMode) {
    match mode {
        WindowMode::FloatingBar => {
            // 悬浮主栏：小窗、置顶、无边框、不穿透（按钮可点）
            set_click_through(hwnd, false);
            set_topmost(hwnd, true);
            set_borderless(hwnd, true);
            unsafe {
                let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as DWORD;
                SetWindowLongW(hwnd, GWL_EXSTYLE, (ex | WS_EX_LAYERED) as i32);
            }
            place_floating_bar(hwnd);
        }
        WindowMode::Overlay => {
            set_topmost(hwnd, true);
            set_borderless(hwnd, true);
            unsafe {
                let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as DWORD;
                SetWindowLongW(hwnd, GWL_EXSTYLE, (ex | WS_EX_LAYERED) as i32);
            }
            fill_primary_screen(hwnd);
            // 关键：覆盖层默认穿透，否则盖住整个屏幕，下层没法用
            set_click_through(hwnd, true);
        }
        WindowMode::Board => {
            set_click_through(hwnd, false);
            set_topmost(hwnd, false);
            set_borderless(hwnd, false);
            restore_window_size(hwnd);
        }
    }
}

/// 激活/退出批注模式（hwnd 以地址值传入，供不依赖 winapi 的上层调用）
pub fn set_annotation_active_addr(hwnd_addr: usize, active: bool) {
    if hwnd_addr == 0 { return; }
    set_click_through(hwnd_addr as HWND, !active);
}

/// 激活/退出批注模式。激活时取消穿透以接收笔与触摸输入；
/// 退出时恢复穿透，下层应用照常操作。
pub fn set_annotation_active(hwnd: HWND, active: bool) {
    set_click_through(hwnd, !active);
}

/// 切换窗口形态（hwnd 地址版，供上层调用）
pub fn set_mode_addr(hwnd_addr: usize, mode: WindowMode) {
    if hwnd_addr == 0 { return; }
    set_mode(hwnd_addr as HWND, mode);
}

/// 当前是否处于穿透（非批注）状态
pub fn is_click_through(hwnd: HWND) -> bool {
    unsafe { (GetWindowLongW(hwnd, GWL_EXSTYLE) as DWORD & WS_EX_TRANSPARENT) != 0 }
}

/// 从任务栏/Alt-Tab 隐藏窗口（批注工具只在托盘显示，不占任务栏图标）。
/// WS_EX_TOOLWINDOW 让窗口成为工具窗口，任务栏与 Alt-Tab 都不列出。
pub fn hide_from_taskbar(hwnd: HWND) {
    unsafe {
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as DWORD;
        let ex = (ex | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW;
        SetWindowLongW(hwnd, GWL_EXSTYLE, ex as i32);
    }
}

/// 读取窗口实际客户区尺寸。set_mode 用 Win32 SetWindowPos 改尺寸后，
/// GPUI 内部 bounds 不会自动同步，需用此值调用 Window::resize 对齐。
pub fn client_size_addr(hwnd_addr: usize) -> (f32, f32) {
    if hwnd_addr == 0 { return (0.0, 0.0); }
    unsafe {
        let mut rc: winapi::shared::windef::RECT = std::mem::zeroed();
        if GetClientRect(hwnd_addr as HWND, &mut rc) == 0 { return (0.0, 0.0); }
        ((rc.right - rc.left) as f32, (rc.bottom - rc.top) as f32)
    }
}
