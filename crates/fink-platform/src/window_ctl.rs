//! 窗口系统能力：超级置顶、鼠标穿透、全局热键
//! 窗口置顶控制与置顶投票/穿透滚轮。

use winapi::shared::minwindef::DWORD;
use winapi::shared::windef::{HDC, HWND};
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
    EnumDisplayMonitors, GetMonitorInfoW, MONITORINFOEXW, MONITOR_DEFAULTTONULL,
};
use winapi::shared::windef::{HMONITOR, RECT};
use std::ptr;

/// 窗口形态：悬浮批注覆盖层 / 普通白板窗口 / PPT 联动层
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowMode {
    /// 启动默认：底部居中的悬浮工具条（小窗、置顶、可点、可拖动）
    FloatingBar,
    /// 全屏透明置顶层，铺在任意程序之上书写
    Overlay,
    /// 普通/白板窗口（内嵌视频展台）
    Board,
    /// PPT 联动层：全屏透明置顶，跟随 PPT 放映，页码与墨迹随幻灯页切换
    PPT,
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
    // 离底部仅 8px：浮动栏紧贴任务栏上方，且窗口本身 HWND_TOPMOST，
    // 确保不会被任务栏遮挡（“任务栏浮在工具栏上面”问题）。
    let y = sh - h - 8;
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
/// 切换形态的样式（置顶/穿透/边框）。
///
/// 关键：这里**不再改窗口尺寸**。尺寸由 GPUI 在 open_window 时用
/// window_bounds 一次性确定。此前本函数用 Win32 SetWindowPos 改尺寸，
/// 而 GPUI 内部的 logical_size 仍停在旧值，命中测试坐标与视觉位置错位，
/// 表现为"要点按钮下方才能点到、有的点不上、写字落点偏"。
pub fn set_mode(hwnd: HWND, mode: WindowMode) {
    match mode {
        WindowMode::FloatingBar => {
            set_click_through(hwnd, false);
            set_topmost(hwnd, true);
            // 不再运行时改边框/尺寸：窗口已由 WindowOptions/TitlebarOptions
            // 一次性定为全屏无边框。运行时改样式会让 GPUI 的 border_offset
            // 失配，表现为"要点按钮下方才能点到、有的点不上"。
        }
        WindowMode::Overlay => {
            set_topmost(hwnd, true);
            // 覆盖层默认穿透，否则盖住整个屏幕，下层没法用
            set_click_through(hwnd, true);
        }
        WindowMode::Board => {
            set_click_through(hwnd, false);
            set_topmost(hwnd, false);
        }
        WindowMode::PPT => {
            // PPT 联动层：全屏透明置顶，跟随 PPT 放映窗口。
            // 默认穿透（不挡 PPT 放映），批注激活时再取消穿透接收笔/触摸。
            set_topmost(hwnd, true);
            set_click_through(hwnd, true);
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

/// 单个显示器信息
#[derive(Clone, Debug, Default)]
pub struct MonitorInfo {
    pub handle: HMONITOR,
    /// 显示器虚拟屏幕坐标矩形（左、右、上、下）
    pub rect: (i32, i32, i32, i32),
    /// 工作区矩形（扣除任务栏）
    pub work_rect: (i32, i32, i32, i32),
    /// 是否为主显示器
    pub is_primary: bool,
}

/// 枚举所有显示器（多显示器支持）。返回主显示器优先排序后的列表。
pub fn enum_monitors() -> Vec<MonitorInfo> {
    let mut monitors: Vec<MonitorInfo> = Vec::new();

    unsafe extern "system" fn callback(
        hmon: HMONITOR,
        _hdc: winapi::shared::windef::HDC,
        lprc: *mut RECT,
        dw_data: winapi::shared::minwindef::LPARAM,
    ) -> winapi::shared::minwindef::BOOL {
        let vec_ptr = dw_data as *mut Vec<MonitorInfo>;
        if vec_ptr.is_null() {
            return 0;
        }
        let vec = &mut *vec_ptr;

        let rc = if lprc.is_null() {
            RECT { left: 0, top: 0, right: 0, bottom: 0 }
        } else {
            *lprc
        };

        let mut mi: MONITORINFOEXW = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFOEXW>() as DWORD;
        if GetMonitorInfoW(hmon, &mut mi as *mut _ as *mut winapi::um::winuser::MONITORINFO) == 0 {
            return 1;
        }

        let is_primary = (mi.dwFlags & 1) != 0; // MONITORINFOF_PRIMARY

        vec.push(MonitorInfo {
            handle: hmon,
            rect: (rc.left, rc.top, rc.right, rc.bottom),
            work_rect: (
                mi.rcWork.left, mi.rcWork.top, mi.rcWork.right, mi.rcWork.bottom,
            ),
            is_primary,
        });
        1
    }

    unsafe {
        EnumDisplayMonitors(
            ptr::null_mut(),
            ptr::null_mut(),
            Some(callback),
            &mut monitors as *mut Vec<MonitorInfo> as winapi::shared::minwindef::LPARAM,
        );
    }

    // 主显示器排在前面
    monitors.sort_by(|a, b| b.is_primary.cmp(&a.is_primary));
    monitors
}

/// 主显示器尺寸（供 GPUI 在创建窗口时用 window_bounds 设定初始尺寸）
pub fn screen_size() -> (i32, i32) {
    let monitors = enum_monitors();
    monitors.first().map_or_else(
        || unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) },
        |m| (m.rect.2 - m.rect.0, m.rect.3 - m.rect.1),
    )
}

/// 获取主显示器信息
pub fn primary_monitor() -> Option<MonitorInfo> {
    enum_monitors().into_iter().find(|m| m.is_primary)
}

/// 获取所有显示器信息
pub fn all_monitors() -> Vec<MonitorInfo> {
    enum_monitors()
}

/// 按索引获取显示器信息（0=主显示器，1+=其他显示器），越界返回主显示器
pub fn monitor_at(index: usize) -> Option<MonitorInfo> {
    let monitors = enum_monitors();
    monitors.get(index).cloned().or_else(|| monitors.first().cloned())
}

/// 将窗口移动到指定显示器（按 MonitorInfo rect 铺满或置于工作区）
pub fn move_window_to_monitor(hwnd: HWND, index: usize) {
    let monitor = match monitor_at(index) {
        Some(m) => m,
        None => return,
    };
    let (left, top, right, bottom) = monitor.work_rect;
    let w = right - left;
    let h = bottom - top;
    unsafe {
        SetWindowPos(hwnd, HWND_TOPMOST, left, top, w, h, SWP_SHOWWINDOW | SWP_FRAMECHANGED);
    }
}
