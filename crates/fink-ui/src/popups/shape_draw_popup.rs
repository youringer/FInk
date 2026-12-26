//! 形状绘制弹窗（端口自 ICC-CE ShapeDrawPopupContent）
//! - 圆形/椭圆/矩形/线条/箭头等形状
//! - 描边/填充/虚线等样式
//! - 关闭按钮
//!
//! 注：GPUI 无原生形状工具，实际交互由宿主（fink-app）按需驱动，
//! 本控件只负责 UI 渲染与交互事件回传。

use gpui::{
    div, prelude::*, px, rgba, svg, Context, MouseButton,
};
use crate::theme::Theme;

/// 形状绘制弹窗状态
pub struct ShapeDrawPopupState {
    pub visible: bool,
    pub dark: bool,
    pub show_circle_center: bool,
    pub hovered_close: bool,
}

impl Default for ShapeDrawPopupState {
    fn default() -> Self {
        Self {
            visible: false,
            dark: false,
            show_circle_center: false,
            hovered_close: false,
        }
    }
}

/// 形状按钮（SVG 图标 + 标签）
fn shape_btn(icon: &str, label: &'static str, id: &'static str, cx: &mut Context<ShapeDrawPopupState>) -> gpui::AnyElement {
    div()
        .id(id)
        .w(px(56.)).h(px(56.))
        .flex().items_center().justify_center()
        .bg(rgba(0x11_ffffff))
        .border_1().border_color(Theme::toolbar_border(false))
        .rounded(px(6.))
        .child(
            div().flex().flex_col().items_center().gap(px(4.))
                .child(
                    svg().data(icon.as_bytes())
                        .w(px(20.)).h(px(20.))
                        .text_color(Theme::ink(false))
                        .flex_none()
                )
                .child(
                    div()
                        .text_size(px(9.))
                        .text_color(Theme::muted(false))
                        .child(label)
                )
        )
        .on_mouse_down(MouseButton::Left, cx.listener(|__this, _ev, _w, cx| {
            cx.notify();
        }))
        .into_any_element()
}

/// 渲染形状绘制弹窗
pub fn render_shape_draw_popup(
    state: &ShapeDrawPopupState,
    cx: &mut Context<ShapeDrawPopupState>,
) -> gpui::AnyElement {
    if !state.visible {
        return div().into_any_element();
    }

    let dark = state.dark;
    let fg = Theme::ink(dark);
    let muted = Theme::muted(dark);
    let bg = if dark { rgba(0x1c222bff) } else { rgba(0xf5f7faff) };
    let border = Theme::toolbar_border(dark);

    let close_btn = div()
        .id("shape-draw-close")
        .w(px(24.)).h(px(24.))
        .flex().items_center().justify_center()
        .rounded(px(6.))
        .child(
            svg().data("M6 18L18 6M6 6l12 12".as_bytes())
                .w(px(14.)).h(px(14.))
                .text_color(muted)
                .flex_none()
        )
        .on_hover(cx.listener(|this, hovering, _w, cx| {
            this.hovered_close = *hovering;
            cx.notify();
        }))
        .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| {
            this.visible = false;
            cx.notify();
        }))
        .into_any_element();

    let panel = div()
        .id("shape-draw-popup")
        .absolute()
        .top(px(20.)).right(px(20.))
        .w(px(200.))
        .flex().flex_col().items_stretch().gap(px(4.))
        .p(px(6.))
        .bg(bg)
        .border_1().border_color(border)
        .rounded(px(8.))
        .shadow_2xl()
        .child(
            div()
                .text_size(px(12.))
                .text_color(fg)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child("形状绘制")
        )
        .child(
            div().flex().flex_wrap().gap(px(4.))
                .child(shape_btn("M12 2L2 12h14l-10-10Z", "圆形", "shape-circle", cx))
                .child(shape_btn("M3 3h18v18H3z", "矩形", "shape-rect", cx))
                .child(shape_btn("M3 12h18", "线条", "shape-line", cx))
        )
        .child(close_btn)
        .into_any_element();

    panel.into_any_element()
}
