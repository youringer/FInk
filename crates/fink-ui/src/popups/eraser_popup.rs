//! 橡皮擦弹窗（端口自 ICC-CE EraserPopupContent）
//! - 橡皮擦大小选择
//! - 橡皮擦模式（点擦/笔画擦/全部擦除）
//! - 关闭按钮
//!
//! 注：GPUI 无原生下拉/单选，实际交互由宿主（fink-app）按需驱动，
//! 本控件只负责 UI 渲染与交互事件回传。

use gpui::{
    div, prelude::*, px, rgba, svg, Context, MouseButton,
};
use crate::theme::Theme;

/// 橡皮擦弹窗状态
pub struct EraserPopupState {
    pub visible: bool,
    pub dark: bool,
    pub eraser_size_index: usize,
    pub eraser_mode_index: usize,
    pub hovered_apply: bool,
    pub hovered_close: bool,
}

impl Default for EraserPopupState {
    fn default() -> Self {
        Self {
            visible: false,
            dark: false,
            eraser_size_index: 1,
            eraser_mode_index: 0,
            hovered_apply: false,
            hovered_close: false,
        }
    }
}

/// 渲染橡皮擦弹窗
pub fn render_eraser_popup(
    state: &EraserPopupState,
    cx: &mut Context<EraserPopupState>,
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

    let sizes = ["小", "中", "大", "特大"];
    let modes = ["点擦", "笔画擦", "全部擦除"];

    let size_row = div()
        .flex().items_center().gap(px(8.))
        .child(
            div()
                .text_size(px(10.))
                .text_color(fg)
                .child("大小")
        )
        .child(
            div()
                .flex().items_center().gap(px(4.))
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(if state.eraser_size_index == 0 { accent } else { muted })
                        .child(sizes[0])
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(if state.eraser_size_index == 1 { accent } else { muted })
                        .child(sizes[1])
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(if state.eraser_size_index == 2 { accent } else { muted })
                        .child(sizes[2])
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(if state.eraser_size_index == 3 { accent } else { muted })
                        .child(sizes[3])
                )
        )
        .into_any_element();

    let mode_row = div()
        .flex().items_center().gap(px(8.))
        .child(
            div()
                .text_size(px(10.))
                .text_color(fg)
                .child("模式")
        )
        .child(
            div()
                .flex().items_center().gap(px(4.))
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(if state.eraser_mode_index == 0 { accent } else { muted })
                        .child(modes[0])
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(if state.eraser_mode_index == 1 { accent } else { muted })
                        .child(modes[1])
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(if state.eraser_mode_index == 2 { accent } else { muted })
                        .child(modes[2])
                )
        )
        .into_any_element();

    let apply_btn = div()
        .id("eraser-apply")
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
        .id("eraser-close")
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
        .id("eraser-popup")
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
                .child("橡皮擦设置")
        )
        .child(size_row)
        .child(mode_row)
        .child(
            div().flex().items_center().justify_between().gap(px(10.))
                .child(apply_btn)
                .child(close_btn)
        )
        .into_any_element();

    panel.into_any_element()
}
