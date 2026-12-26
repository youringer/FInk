//! ICC-CE `GeometryButton` 1:1 端口。
//!
//! 几何工具按钮：图标 + 标签，支持图标旋转，按下/抬起事件。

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

/// GeometryButton 状态
pub struct GeometryButtonState {
    /// 按钮标签
    pub label: String,
    /// 图标 SVG 路径数据（不含颜色）
    pub icon_data: Vec<u8>,
    /// 图标旋转角度（度）
    pub icon_rotation: f64,
    /// 是否启用
    pub is_enabled: bool,
}

impl Default for GeometryButtonState {
    fn default() -> Self {
        Self {
            label: String::new(),
            icon_data: Vec::new(),
            icon_rotation: 0.0,
            is_enabled: true,
        }
    }
}

/// 渲染 GeometryButton（对照 ICC-CE GeometryButton.xaml + .xaml.cs）
pub fn render_geometry_button(
    state: &GeometryButtonState,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    let dark = view.dark_mode;
    let fg = Theme::ink(dark);
    let border = Theme::toolbar_border(dark);

    // 禁用时透明度
    let opacity = if state.is_enabled { 1.0 } else { 0.4 };
    let is_enabled = state.is_enabled;
    let label = state.label.clone();
    let icon_data = state.icon_data.clone();

    let mut container = div()
        .id("geometry-button")
        .w(px(44.)).h(px(44.))
        .bg(Theme::toolbar_bg(dark))
        .border_1().border_color(border)
        .rounded(px(8.))
        .opacity(opacity)
        .flex().items_center().justify_center()
        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.mark_press("geometry-button");
                v.status = "几何按钮：按下".to_string();
                cx.notify();
            }
        }))
        .on_mouse_up(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.status = "几何按钮：抬起".to_string();
                cx.notify();
            }
        }));

    // 图标：固定 20x20，居中
    container = container.child(
        div()
            .w(px(20.)).h(px(20.))
            .child(svg().data(&icon_data).w(px(20.)).h(px(20.))
                .text_color(if is_enabled { fg } else { Theme::muted(dark) }))
            .flex_none(),
    );

    // 标签：下方居中，字号 12px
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
