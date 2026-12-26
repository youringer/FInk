//! ICC-CE `PenColorButton` 1:1 端口。
//!
//! 笔颜色按钮：彩色边框 + 背景色，支持荧光笔半透明、选中对勾。

use gpui::{
    div, prelude::*, px, svg, Context, MouseButton,
};
use crate::canvas_view::CanvasView;
use crate::theme::{Theme, PALETTE};

/// 将 ARGB u32 (0xAARRGGBB) 转换为 gpui::Rgba (0.0-1.0)
fn argb_to_rgba(argb: u32) -> gpui::Rgba {
    gpui::Rgba {
        r: ((argb >> 16) & 0xff) as f32 / 255.0,
        g: ((argb >> 8) & 0xff) as f32 / 255.0,
        b: (argb & 0xff) as f32 / 255.0,
        a: ((argb >> 24) & 0xff) as f32 / 255.0,
    }
}

/// PenColorButton 状态
pub struct PenColorButtonState {
    /// 按钮颜色（ARGB u32）
    pub color: u32,
    /// 边框颜色（ARGB u32，默认灰色）
    pub border_color: u32,
    /// 是否为荧光笔（荧光笔时显示透明网格覆盖层，背景半透明）
    pub is_highlighter: bool,
    /// 是否被选中（显示对勾）
    pub is_checked: bool,
    /// 对勾图标来源（SVG 路径数据）
    pub check_icon_data: Vec<u8>,
    /// 是否启用
    pub is_enabled: bool,
}

impl Default for PenColorButtonState {
    fn default() -> Self {
        Self {
            color: PALETTE[0],
            border_color: 0xff808080,
            is_highlighter: false,
            is_checked: false,
            check_icon_data: b"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" width=\"16\" height=\"16\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"2.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><polyline points=\"20 6 9 17 4 12\"/></svg>".to_vec(),
            is_enabled: true,
        }
    }
}

/// 渲染 PenColorButton（对照 ICC-CE PenColorButton.xaml + .xaml.cs）
pub fn render_pen_color_button(
    state: &PenColorButtonState,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    let dark = view.dark_mode;
    let border = Theme::toolbar_border(dark);

    // 禁用时透明度
    let opacity = if state.is_enabled { 1.0 } else { 0.4 };
    let is_enabled = state.is_enabled;
    let is_highlighter = state.is_highlighter;
    let is_checked = state.is_checked;

    let color_rgba = argb_to_rgba(state.color);
    let border_rgba = argb_to_rgba(state.border_color);

    // 荧光笔时背景半透明 0.75（对照 ICC-CE OnIsHighlighterChanged）
    let bg = if is_highlighter {
        gpui::Rgba {
            r: color_rgba.r,
            g: color_rgba.g,
            b: color_rgba.b,
            a: color_rgba.a * 0.75,
        }
    } else {
        color_rgba
    };

    let check_icon_data = state.check_icon_data.clone();

    let mut container = div()
        .id("pen-color-button")
        .w(px(32.)).h(px(32.))
        .bg(bg)
        .border_2().border_color(border_rgba)
        .rounded(px(6.))
        .opacity(opacity)
        .flex().items_center().justify_center()
        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.mark_press("pen-color-button");
                v.status = "笔颜色按钮：按下".to_string();
                cx.notify();
            }
        }))
        .on_mouse_up(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.status = "笔颜色按钮：抬起".to_string();
                cx.notify();
            }
        }));

    // 荧光笔时显示透明网格覆盖层（对照 ICC-CE TransparentGridImage）
    if is_highlighter {
        container = container.child(
            div()
                .w_full().h_full()
                .bg(gpui::rgba(0xffffff33))
                .rounded(px(4.))
                .flex_none(),
        );
    }

    // 选中时显示对勾（对照 ICC-CE CheckViewbox）
    if is_checked {
        container = container.child(
            div()
                .w(px(16.)).h(px(16.))
                .child(svg().data(&check_icon_data).flex_none())
                .flex_none(),
        );
    }

    container.into_any_element()
}
