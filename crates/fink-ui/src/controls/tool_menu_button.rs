//! ICC-CE `ToolMenuButton` 1:1 端口。
//!
//! 工具菜单按钮：图标 + 标签，支持按下时深色背景高亮，同一工具栏内
//! 只有一个按钮能处于按下态（对照 ICC-CE _lastPressedButton 互斥逻辑）。

use gpui::{
    div, prelude::*, px, svg, Context, MouseButton,
};
use crate::canvas_view::CanvasView;
use crate::theme::Theme;

/// 将 ARGB u32 (0xAARRGGBB) 转换为 gpui::Rgba (0.0-1.0)
fn argb_to_rgba(argb: u32) -> gpui::Rgba {
    gpui::Rgba {
        r: ((argb >> 16) & 0xff) as f32 / 255.0,
        g: ((argb >> 8) & 0xff) as f32 / 255.0,
        b: (argb & 0xff) as f32 / 255.0,
        a: ((argb >> 24) & 0xff) as f32 / 255.0,
    }
}

/// ToolMenuButton 状态
pub struct ToolMenuButtonState {
    /// 按钮标签
    pub label: String,
    /// 图标 SVG 路径数据（不含颜色）
    pub icon_data: Vec<u8>,
    /// 是否启用
    pub is_enabled: bool,
    /// 是否处于按下态
    pub is_pressed: bool,
}

impl Default for ToolMenuButtonState {
    fn default() -> Self {
        Self {
            label: String::new(),
            icon_data: Vec::new(),
            is_enabled: true,
            is_pressed: false,
        }
    }
}

/// 渲染 ToolMenuButton（对照 ICC-CE ToolMenuButton.xaml + .xaml.cs）
pub fn render_tool_menu_button(
    state: &ToolMenuButtonState,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    let dark = view.dark_mode;
    let fg = Theme::ink(dark);
    let border = Theme::toolbar_border(dark);

    // 按下时深色背景（对照 ICC-CE InkResourceCache.GetBrush(Color.FromArgb(80, 24, 24, 27)）
    let pressed_bg = if dark { argb_to_rgba(0x8018181b) } else { argb_to_rgba(0x80f8fafc) };

    // 禁用时透明度
    let opacity = if state.is_enabled { 1.0 } else { 0.4 };
    let is_enabled = state.is_enabled;
    let is_pressed = state.is_pressed;
    let label = state.label.clone();
    let icon_data = state.icon_data.clone();

    let mut container = div()
        .id("tool-menu-button")
        .w(px(44.)).h(px(44.))
        .bg(if is_pressed { pressed_bg } else { Theme::toolbar_bg(dark) })
        .border_1().border_color(border)
        .rounded(px(8.))
        .opacity(opacity)
        .flex().flex_col().items_center()
        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.mark_press("tool-menu-button");
                v.status = "工具菜单按钮：按下".to_string();
                cx.notify();
            }
        }))
        .on_mouse_up(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.status = "工具菜单按钮：抬起".to_string();
                cx.notify();
            }
        }));

    container = container.child(
        div()
            .w(px(20.)).h(px(20.))
            .child(svg().data(&icon_data).w(px(20.)).h(px(20.))
                .text_color(if is_enabled { fg } else { Theme::muted(dark) }))
            .flex_none(),
    );

    if !label.is_empty() {
        container = container.child(
            div()
                .mt(px(4.))
                .text_size(px(12.))
                .text_color(if is_enabled { fg } else { Theme::muted(dark) })
                .child(label)
                .flex_none(),
        );
    }

    container.into_any_element()
}
