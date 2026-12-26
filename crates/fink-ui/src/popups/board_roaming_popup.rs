//! 画板漫游弹窗（端口自 ICC-CE BoardRoamingPopupContent）
//! - 视口位置 + 缩放提示
//! - 双指缩放/旋转指示
//! - 关闭按钮
//!
//! 注：GPUI 无原生触摸/鼠标捕获 API，实际交互由宿主（fink-app）按需驱动，
//! 本控件只负责 UI 渲染与交互事件回传。

use gpui::{
    div, prelude::*, px, rgba, Context, MouseButton,
};
use crate::theme::Theme;

/// 画板漫游弹窗状态
pub struct BoardRoamingPopupState {
    pub visible: bool,
    pub dark: bool,
    pub viewport_left: f32,
    pub viewport_top: f32,
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub canvas_width: f32,
    pub canvas_height: f32,
    pub scale_hint: String,
    pub two_finger_zoom: bool,
    pub two_finger_rotation: bool,
    pub is_dragging_viewport: bool,
    pub hovered_close: bool,
}

impl Default for BoardRoamingPopupState {
    fn default() -> Self {
        Self {
            visible: false,
            dark: false,
            viewport_left: 0.0,
            viewport_top: 0.0,
            viewport_width: 375.0,
            viewport_height: 667.0,
            canvas_width: 1000.0,
            canvas_height: 1000.0,
            scale_hint: "100%".to_string(),
            two_finger_zoom: false,
            two_finger_rotation: false,
            is_dragging_viewport: false,
            hovered_close: false,
        }
    }
}

/// 渲染画板漫游弹窗
pub fn render_board_roaming_popup(
    state: &BoardRoamingPopupState,
    cx: &mut Context<BoardRoamingPopupState>,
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

    let close_btn = div()
        .id("board-roaming-close")
        .w(px(24.)).h(px(24.))
        .flex().items_center().justify_center()
        .rounded(px(6.))
        .child(
            div()
                .text_size(px(14.))
                .text_color(muted)
                .child("✕")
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
        .id("board-roaming-popup")
        .absolute()
        .top(px(20.)).right(px(20.))
        .w(px(300.))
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
                .child("画板漫游")
        )
        .child(
            div()
                .text_size(px(10.))
                .text_color(muted)
                .child(format!("视口: {}×{}", state.viewport_width as i32, state.viewport_height as i32))
        )
        .child(
            div()
                .text_size(px(10.))
                .text_color(muted)
                .child(format!("画布: {}×{}", state.canvas_width as i32, state.canvas_height as i32))
        )
        .child(
            div()
                .text_size(px(10.))
                .text_color(muted)
                .child(format!("缩放: {}", state.scale_hint))
        )
        .child(
            div()
                .text_size(px(10.))
                .text_color(if state.two_finger_zoom { accent } else { muted })
                .child(if state.two_finger_zoom { "双指缩放: 开启" } else { "双指缩放: 关闭" })
        )
        .child(
            div()
                .text_size(px(10.))
                .text_color(if state.two_finger_rotation { accent } else { muted })
                .child(if state.two_finger_rotation { "双指旋转: 开启" } else { "双指旋转: 关闭" })
        )
        .child(close_btn)
        .into_any_element();

    panel.into_any_element()
}
