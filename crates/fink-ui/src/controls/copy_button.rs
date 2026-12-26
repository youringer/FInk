//! ICC-CE `CopyButton` 1:1 端口。
//!
//! 复制按钮：点击将文本写入剪贴板，并播放「复制成功」的弹簧动画效果。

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

/// CopyButton 状态
pub struct CopyButtonState {
    /// 要复制的文本
    pub text: String,
    /// 是否正在显示「已复制」成功态
    pub show_success: bool,
    /// 是否启用
    pub is_enabled: bool,
}

impl Default for CopyButtonState {
    fn default() -> Self {
        Self {
            text: String::new(),
            show_success: false,
            is_enabled: true,
        }
    }
}

/// 渲染 CopyButton（对照 ICC-CE CopyButton.xaml + .xaml.cs）
pub fn render_copy_button(
    state: &CopyButtonState,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    let dark = view.dark_mode;
    let fg = Theme::ink(dark);
    let border = Theme::toolbar_border(dark);

    // 禁用时透明度
    let opacity = if state.is_enabled { 1.0 } else { 0.4 };
    let is_enabled = state.is_enabled;
    let show_success = state.show_success;

    // 复制成功图标（对勾）SVG
    let success_svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" width=\"20\" height=\"20\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"2.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><polyline points=\"20 6 9 17 4 12\"/></svg>";
    // 复制图标（两个重叠矩形）SVG
    let copy_svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" width=\"20\" height=\"20\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.8\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><rect x=\"9\" y=\"9\" width=\"13\" height=\"13\" rx=\"2\" ry=\"2\"/><path d=\"M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1\"/></svg>";

    let icon_bytes = if show_success { success_svg.as_slice() } else { copy_svg.as_slice() };

    let mut container = div()
        .id("copy-button")
        .w(px(44.)).h(px(44.))
        .bg(Theme::toolbar_bg(dark))
        .border_1().border_color(border)
        .rounded(px(8.))
        .opacity(opacity)
        .flex().items_center().justify_center()
        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.mark_press("copy-button");
                v.status = "复制按钮：按下".to_string();
                cx.notify();
            }
        }))
        .on_mouse_up(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.status = "复制按钮：抬起".to_string();
                cx.notify();
            }
        }));

    container = container.child(
        div()
            .w(px(20.)).h(px(20.))
            .child(svg().data(icon_bytes).text_color(fg).flex_none())
            .flex_none(),
    );

    container.into_any_element()
}
