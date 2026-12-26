//! 手势弹窗（端口自 ICC-CE GesturePopupContent）
//! - 多点触控
//! - 双指平移
//! - 双指缩放
//! - 双指旋转
//! - 关闭按钮
//!
//! 注：GPUI 无原生 ToggleSwitch，实际交互由宿主（fink-app）按需驱动，
//! 本控件只负责 UI 渲染与交互事件回传。

use gpui::{
    div, prelude::*, px, rgba, svg, Context, MouseButton,
};
use crate::theme::Theme;

/// 手势弹窗状态
pub struct GesturePopupState {
    pub visible: bool,
    pub dark: bool,
    pub multi_touch: bool,
    pub two_finger_translate: bool,
    pub two_finger_zoom: bool,
    pub two_finger_rotation: bool,
    pub hovered_close: bool,
}

impl Default for GesturePopupState {
    fn default() -> Self {
        Self {
            visible: false,
            dark: false,
            multi_touch: true,
            two_finger_translate: true,
            two_finger_zoom: true,
            two_finger_rotation: true,
            hovered_close: false,
        }
    }
}

/// 渲染手势弹窗
pub fn render_gesture_popup(
    state: &GesturePopupState,
    cx: &mut Context<GesturePopupState>,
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

    let gesture_row = |icon: &str, label: &'static str, value: bool, id: &'static str, cx: &mut Context<GesturePopupState>| {
        div()
            .id(id)
            .flex().items_center().gap(px(8.))
            .child(
                div()
                    .w(px(24.)).h(px(24.))
                    .bg(rgba(0x22_ffffff))
                    .rounded(px(4.))
                    .flex().items_center().justify_center()
                    .child(
                        svg().data(icon.as_bytes())
                            .w(px(14.)).h(px(14.))
                            .text_color(fg)
                            .flex_none()
                    )
            )
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(if value { accent } else { muted })
                    .child(label)
            )
            .into_any_element()
    };

    let close_btn = div()
        .id("gesture-close")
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
        .id("gesture-popup")
        .absolute()
        .top(px(20.)).right(px(20.))
        .w(px(260.))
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
                .child("手势操作")
        )
        .child(
            div().flex().flex_col().gap(px(6.))
                .child(gesture_row("M12 2L2 12h14l-10-10Z", "多点触控", state.multi_touch, "gesture-multi-touch", cx))
                .child(gesture_row("M3 3h18v18H3z", "双指平移", state.two_finger_translate, "gesture-translate", cx))
                .child(gesture_row("M12 2L2 12h14l-10-10Z", "双指缩放", state.two_finger_zoom, "gesture-zoom", cx))
                .child(gesture_row("M3 3h18v18H3z", "双指旋转", state.two_finger_rotation, "gesture-rotate", cx))
        )
        .child(
            div().flex().items_center().justify_center().gap(px(10.))
                .child(close_btn)
        )
        .into_any_element();

    panel.into_any_element()
}
