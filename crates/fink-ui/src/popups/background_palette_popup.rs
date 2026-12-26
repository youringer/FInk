//! 背景调色板弹窗（端口自 ICC-CE BackgroundPalettePopupContent）
//! - 白板/黑板/深色模式背景选择
//! - 背景颜色选择 + RGB 滑块
//! - 应用/关闭按钮
//!
//! 注：GPUI 无原生 Slider/ComboBox，实际交互由宿主（fink-app）按需驱动，
//! 本控件只负责 UI 渲染与交互事件回传。

use gpui::{
    div, prelude::*, px, rgba, svg, Context, MouseButton,
};
use crate::theme::Theme;

/// 背景调色板弹窗状态
pub struct BackgroundPalettePopupState {
    pub visible: bool,
    pub dark: bool,
    pub whiteboard_mode: bool,
    pub blackboard_mode: bool,
    pub dark_mode: bool,
    pub bg_r: u8,
    pub bg_g: u8,
    pub bg_b: u8,
    pub hovered_whiteboard: bool,
    pub hovered_blackboard: bool,
    pub hovered_dark: bool,
    pub hovered_apply: bool,
    pub hovered_close: bool,
}

impl Default for BackgroundPalettePopupState {
    fn default() -> Self {
        Self {
            visible: false,
            dark: false,
            whiteboard_mode: true,
            blackboard_mode: false,
            dark_mode: false,
            bg_r: 255,
            bg_g: 255,
            bg_b: 255,
            hovered_whiteboard: false,
            hovered_blackboard: false,
            hovered_dark: false,
            hovered_apply: false,
            hovered_close: false,
        }
    }
}

/// 渲染背景调色板弹窗
pub fn render_background_palette_popup(
    state: &BackgroundPalettePopupState,
    cx: &mut Context<BackgroundPalettePopupState>,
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

    let mode_btn = |label: &'static str, active: bool, hovered: bool, id: &'static str, cx: &mut Context<BackgroundPalettePopupState>| {
        div()
            .id(id)
            .w(px(50.)).h(px(30.))
            .flex().items_center().justify_center()
            .bg(if active { accent } else { if hovered { rgba(0x11_ffffff) } else { rgba(0x00_ffffff) } })
            .border_1().border_color(border)
            .rounded(px(4.))
            .text_size(px(10.))
            .text_color(if active { fg } else { muted })
            .font_weight(gpui::FontWeight::BOLD)
            .child(label)
            .on_hover(cx.listener(move |this, hovering, _w, cx| {
                match id {
                    "bg-whiteboard" => this.hovered_whiteboard = *hovering,
                    "bg-blackboard" => this.hovered_blackboard = *hovering,
                    "bg-darkmode" => this.hovered_dark = *hovering,
                    _ => {}
                }
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _ev, _w, cx| {
                match id {
                    "bg-whiteboard" => {
                        this.whiteboard_mode = true;
                        this.blackboard_mode = false;
                        this.dark_mode = false;
                    }
                    "bg-blackboard" => {
                        this.whiteboard_mode = false;
                        this.blackboard_mode = true;
                        this.dark_mode = false;
                    }
                    "bg-darkmode" => {
                        this.whiteboard_mode = false;
                        this.blackboard_mode = false;
                        this.dark_mode = true;
                    }
                    _ => {}
                }
                cx.notify();
            }))
            .into_any_element()
    };

    let whiteboard_btn = mode_btn("白板", state.whiteboard_mode, state.hovered_whiteboard, "bg-whiteboard", cx);
    let blackboard_btn = mode_btn("黑板", state.blackboard_mode, state.hovered_blackboard, "bg-blackboard", cx);
    let darkmode_btn = mode_btn("深色", state.dark_mode, state.hovered_dark, "bg-darkmode", cx);

    let color_preview = div()
        .id("bg-color-preview")
        .w(px(100.)).h(px(40.))
        .bg(rgba((state.bg_r as u32) << 16 | (state.bg_g as u32) << 8 | state.bg_b as u32 | 0xff000000))
        .border_1().border_color(border)
        .rounded(px(4.))
        .flex_none()
        .into_any_element();

    let rgb_row = |label: &'static str, value: u8, cx: &mut Context<BackgroundPalettePopupState>| {
        div()
            .flex().items_center().gap(px(8.))
            .child(
                div()
                    .w(px(20.))
                    .text_size(px(10.))
                    .text_color(fg)
                    .child(label)
            )
            .child(
                div()
                    .w(px(100.))
                    .h(px(6.))
                    .bg(rgba(0x22_ffffff))
                    .rounded(px(3.))
                    .child(
                        div()
                            .w(px((value as f32 / 255.0) * 100.0))
                            .h(px(6.))
                            .bg(accent)
                            .rounded(px(3.))
                            .flex_none()
                    )
                    .flex_none()
            )
            .child(
                div()
                    .w(px(30.))
                    .text_size(px(10.))
                    .text_color(fg)
                    .child(value.to_string())
            )
            .into_any_element()
    };

    let r_row = rgb_row("R:", state.bg_r, cx);
    let g_row = rgb_row("G:", state.bg_g, cx);
    let b_row = rgb_row("B:", state.bg_b, cx);

    let apply_btn = div()
        .id("bg-apply")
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
        .id("bg-close")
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
        .id("background-palette-popup")
        .absolute()
        .top(px(20.)).right(px(20.))
        .w(px(320.))
        .flex().flex_col().items_stretch().gap(px(8.))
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
                .child("背景设置")
        )
        .child(
            div().flex().items_center().justify_center().gap(px(10.))
                .child(whiteboard_btn)
                .child(blackboard_btn)
                .child(darkmode_btn)
        )
        .child(
            div().flex().items_center().justify_center().gap(px(8.))
                .child(color_preview)
        )
        .child(r_row)
        .child(g_row)
        .child(b_row)
        .child(
            div().flex().items_center().justify_between().gap(px(10.))
                .child(apply_btn)
                .child(close_btn)
        )
        .into_any_element();

    panel.into_any_element()
}
