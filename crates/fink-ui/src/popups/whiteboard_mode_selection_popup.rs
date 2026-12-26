//! 白板模式选择弹窗（端口自 ICC-CE WhiteboardModeSelectionPopupContent）
//! - 全屏白板
//! - 小白板
//! - 关闭按钮（点击外部自动关闭由宿主处理）
//!
//! 注：GPUI 无原生阴影/卡片，实际交互由宿主（fink-app）按需驱动，
//! 本控件只负责 UI 渲染与交互事件回传。

use gpui::{
    div, prelude::*, px, rgba, svg, Context, MouseButton,
};
use crate::theme::Theme;

/// 白板模式选择弹窗状态
pub struct WhiteboardModeSelectionPopupState {
    pub visible: bool,
    pub dark: bool,
    pub hovered_full: bool,
    pub hovered_mini: bool,
    pub hovered_close: bool,
}

impl Default for WhiteboardModeSelectionPopupState {
    fn default() -> Self {
        Self {
            visible: false,
            dark: false,
            hovered_full: false,
            hovered_mini: false,
            hovered_close: false,
        }
    }
}

/// 渲染白板模式选择弹窗
pub fn render_whiteboard_mode_selection_popup(
    state: &WhiteboardModeSelectionPopupState,
    cx: &mut Context<WhiteboardModeSelectionPopupState>,
) -> gpui::AnyElement {
    if !state.visible {
        return div().into_any_element();
    }

    let dark = state.dark;
    let fg = Theme::ink(dark);
    let muted = Theme::muted(dark);
    let bg = if dark { rgba(0x1c222bff) } else { rgba(0xf5f7faff) };
    let border = Theme::toolbar_border(dark);

    let menu_item = |label: &'static str, hovered: bool, id: &'static str, cx: &mut Context<WhiteboardModeSelectionPopupState>| {
        div()
            .id(id)
            .flex().items_center().gap(px(8.))
            .px(px(10.)).py(px(6.))
            .bg(if hovered { rgba(0x11_ffffff) } else { rgba(0x00_ffffff) })
            .rounded(px(4.))
            .child(
                svg().data("M3 3h18v18H3z".as_bytes())
                    .w(px(14.)).h(px(14.))
                    .text_color(Theme::accent(dark))
                    .flex_none()
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(fg)
                    .child(label)
            )
            .on_hover(cx.listener(move |this, hovering, _w, cx| {
                match id {
                    "wb-full" => this.hovered_full = *hovering,
                    "wb-mini" => this.hovered_mini = *hovering,
                    _ => {}
                }
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(|__this, _ev, _w, cx| {
                cx.notify();
            }))
            .into_any_element()
    };

    // 关闭按钮
    let close_btn = div()
        .id("wb-close")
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
        .id("whiteboard-mode-popup")
        .absolute()
        .top(px(20.)).right(px(20.))
        .w(px(200.))
        .flex().flex_col().items_stretch().gap(px(4.))
        .p(px(6.))
        .bg(bg)
        .border_1().border_color(border)
        .rounded(px(8.))
        .shadow_2xl()
        .child(menu_item("全屏白板", state.hovered_full, "wb-full", cx))
        .child(
            div().flex().items_center().gap(px(8.))
                .px(px(10.)).py(px(6.))
                .bg(if state.hovered_mini { rgba(0x11_ffffff) } else { rgba(0x00_ffffff) })
                .rounded(px(4.))
                .mt(px(2.))
                .hover(|el| el.bg(rgba(0x11_ffffff)))
                .child(
                    svg().data("M3 3h18v18H3z".as_bytes())
                        .w(px(14.)).h(px(14.))
                        .text_color(Theme::accent(dark))
                        .flex_none()
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(fg)
                        .child("小白板")
                )
                .on_mouse_down(MouseButton::Left, cx.listener(|_, _ev, _w, cx| {
                    cx.notify();
                }))
        )
        .child(close_btn)
        .into_any_element();

    panel.into_any_element()
}
