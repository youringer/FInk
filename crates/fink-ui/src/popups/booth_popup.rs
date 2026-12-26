//! 展台弹窗（端口自 ICC-CE BoothPopupContent）
//! - 展台模式开关
//! - 关闭按钮
//!
//! 注：GPUI 无原生阴影/卡片，实际交互由宿主（fink-app）按需驱动，
//! 本控件只负责 UI 渲染与交互事件回传。

use gpui::{
    div, prelude::*, px, rgba, svg, Context, MouseButton,
};
use crate::theme::Theme;

/// 展台弹窗状态
pub struct BoothPopupState {
    pub visible: bool,
    pub dark: bool,
    pub hovered_apply: bool,
    pub hovered_close: bool,
}

impl Default for BoothPopupState {
    fn default() -> Self {
        Self {
            visible: false,
            dark: false,
            hovered_apply: false,
            hovered_close: false,
        }
    }
}

/// 渲染展台弹窗
pub fn render_booth_popup(
    state: &BoothPopupState,
    cx: &mut Context<BoothPopupState>,
) -> gpui::AnyElement {
    if !state.visible {
        return div().into_any_element();
    }

    let dark = state.dark;
    let fg = Theme::ink(dark);
    let muted = Theme::muted(dark);
    let bg = if dark { rgba(0x1c222bff) } else { rgba(0xf5f7faff) };
    let border = Theme::toolbar_border(dark);
    let accent = Theme::accent(dark);

    let apply_btn = div()
        .id("booth-apply")
        .flex().items_center().justify_center()
        .px(px(12.)).py(px(6.))
        .bg(if state.hovered_apply { rgba(0x11_ffffff) } else { accent })
        .rounded(px(4.))
        .text_size(px(10.))
        .text_color(fg)
        .font_weight(gpui::FontWeight::BOLD)
        .child("应用")
        .on_hover(cx.listener(|this, hovering, _w, cx| {
            this.hovered_apply = *hovering;
            cx.notify();
        }))
        .on_mouse_down(MouseButton::Left, cx.listener(|_, _ev, _w, cx| {
            cx.notify();
        }))
        .into_any_element();

    let close_btn = div()
        .id("booth-close")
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
        .id("booth-popup")
        .absolute()
        .top(px(20.)).right(px(20.))
        .w(px(240.))
        .flex().flex_col().items_stretch().gap(px(10.))
        .p(px(12.))
        .bg(bg)
        .border_1().border_color(border)
        .rounded(px(10.))
        .shadow_2xl()
        .child(
            div()
                .text_size(px(12.))
                .text_color(fg)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child("展台模式")
        )
        .child(
            div()
                .text_size(px(10.))
                .text_color(muted)
                .child("开启展台模式后，内容将同步到远程显示设备。")
        )
        .child(
            div().flex().items_center().justify_between().gap(px(10.))
                .child(apply_btn)
                .child(close_btn)
        )
        .into_any_element();

    panel.into_any_element()
}
