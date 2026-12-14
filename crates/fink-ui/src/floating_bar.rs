//! 悬浮主栏（独立窗口）
//!
//! 这是启动即见的底部小窗，永远置顶、可点、可拖动；批注层是另一个全屏透明窗口。
//! 分两个窗口才能同时做到「工具栏可交互」和「画布区域穿透」。

use gpui::{Context, Entity, Window};
use crate::canvas_view::{CanvasView, Tool};

/// 二级菜单类型
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubMenu {
    Shapes,
    Colors,
    More,
    More2,
}

/// 悬浮主栏视图（持有画布实体引用，按钮直接操作画布）
pub struct FloatingBarView {
    canvas: Entity<CanvasView>,
    hwnd: usize,
    pub submenu: Option<SubMenu>,
    // 由画布同步过来的显示状态
    pub tool: Tool,
    pub color: u32,
    pub dark_mode: bool,
    pub window_mode: fink_platform::WindowMode,
    pub show_settings: bool,
    pub status: String,
}

impl FloatingBarView {
    pub fn new(canvas: Entity<CanvasView>) -> Self {
        Self {
            canvas,
            hwnd: 0,
            submenu: None,
            tool: Tool::Pen,
            color: 0xff_c0392b,
            dark_mode: false,
            window_mode: fink_platform::WindowMode::FloatingBar,
            show_settings: false,
            status: String::new(),
        }
    }

    pub fn set_hwnd(&mut self, hwnd: usize) {
        self.hwnd = hwnd;
        if hwnd != 0 {
            fink_platform::place_floating_bar(hwnd as _);
        }
    }

    /// 由轮询任务同步画布状态（工具栏只显示，不持有业务状态）
    pub fn sync_from_canvas(&mut self, canvas: &CanvasView) {
        self.tool = canvas.tool;
        self.color = canvas.color;
        self.dark_mode = canvas.dark_mode;
        self.window_mode = canvas.window_mode;
        self.show_settings = canvas.show_settings;
        self.status = canvas.status.clone();
    }

    pub fn canvas_entity(&self) -> &Entity<CanvasView> {
        &self.canvas
    }

    /// 切换二级菜单（再点同一个收起），并调整窗口高度避免菜单被裁切
    pub fn toggle_submenu(&mut self, which: SubMenu, cx: &mut Context<Self>) {
        self.submenu = if self.submenu == Some(which) { None } else { Some(which) };
        if self.hwnd != 0 {
            fink_platform::place_floating_bar_with_menu(self.hwnd as _, self.submenu.is_some());
        }
        cx.notify();
    }

    pub fn close_submenu(&mut self, cx: &mut Context<Self>) {
        if self.submenu.is_some() {
            self.submenu = None;
            if self.hwnd != 0 {
                fink_platform::place_floating_bar_with_menu(self.hwnd as _, false);
            }
            cx.notify();
        }
    }
}

impl gpui::Render for FloatingBarView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        crate::toolbar::render_toolbar(self, cx)
    }
}
