//! 枫阅桌面端：任务栏小说文字小窗（摸鱼模式）
//!
//! 一个常驻置顶的小窗，贴任务栏上方，显示当前阅读小说的章节文字，
//! 适合在工作时“摸鱼”偷偷看小说。无 .NET，纯 Win32 + GPUI。

use gpui::{
    div, prelude::*, App, Bounds, Context, Render, SharedString, Window, WindowBounds,
    WindowOptions, px, AnyElement,
};
use gpui_platform::application;
use winapi::shared::windef::HWND;
use winapi::um::winuser;

/// 任务栏小窗：常驻置顶，显示小说文字
pub struct TaskbarWindow {
    /// 父窗口句柄（主阅读器）
    parent_hwnd: HWND,
    /// 显示文字
    pub text: String,
    /// 是否可见
    pub visible: bool,
}

impl TaskbarWindow {
    pub fn new(parent_hwnd: usize) -> Self {
        let hwnd = parent_hwnd as HWND;
        // 创建小窗：贴底部任务栏上方，宽度适中，高度约 60px
        unsafe {
            let sw = winuser::GetSystemMetrics(winuser::SM_CXSCREEN);
            let sh = winuser::GetSystemMetrics(winuser::SM_CYSCREEN);
            let w = 400i32;
            let h = 64i32;
            let x = (sw - w) / 2;
            let y = sh - h - 100; // 离底部 100px，避开任务栏
            let class_name: Vec<u16> = "STATIC\0".encode_utf16().collect();
            let _win = winuser::CreateWindowExW(
                winuser::WS_EX_TOPMOST | winuser::WS_EX_TOOLWINDOW,
                class_name.as_ptr(),
                std::ptr::null(),
                winuser::WS_POPUP | winuser::WS_VISIBLE,
                x, y, w, h,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
        }
        Self {
            parent_hwnd: hwnd,
            text: String::new(),
            visible: true,
        }
    }

    pub fn set_text(&mut self, text: String) {
        self.text = text;
        // 更新窗口显示（简化：实际可用 GPUI 重绘）
        unsafe {
            if self.parent_hwnd != std::ptr::null_mut() {
                winuser::InvalidateRect(self.parent_hwnd, std::ptr::null_mut(), 0);
            }
        }
    }

    pub fn show(&mut self) {
        self.visible = true;
    }

    pub fn hide(&mut self) {
        self.visible = false;
    }
}

/// GPUI 版任务栏小窗（作为独立窗口运行）
pub fn run_taskbar_window(text: String) {
    let app = application();
    app.run(|cx: &mut App| {
        let (sw, sh) = fink_platform::screen_size();
        let _ = sw;
        let _ = sh;
        let bounds = Bounds {
            origin: gpui::point(px(0.0), px(0.0)),
            size: gpui::size(px(400.), px(64.)),
        };
        let _ = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                is_resizable: false,
                ..Default::default()
            },
            move |_window, cx| {
                let view = cx.new(|_cx| TaskbarView { text });
                view
            },
        );
    });
}

pub struct TaskbarView {
    pub text: String,
}

impl Render for TaskbarView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> AnyElement {
        div()
            .size_full()
            .bg(gpui::rgba(0xf4f3efe0))
            .border_1()
            .border_color(gpui::rgb(0xd8cabc))
            .rounded(gpui::px(8.))
            .flex()
            .items_center()
            .px(gpui::px(12.))
            .child(div().text_size(gpui::px(13.)).text_color(gpui::rgb(0x262522)).child(SharedString::from(self.text.clone())))
            .into_any_element()
    }
}
