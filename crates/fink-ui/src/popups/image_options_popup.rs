//! 图片选项弹窗（端口自 ICC-CE ImageOptionsPopupContent）
//! - 截图插入
//! - 文件选择插入
//! - 关闭按钮
//!
//! 注：GPUI 无原生文件选择器，实际交互由宿主（fink-app）按需驱动，
//! 本控件只负责 UI 渲染与交互事件回传。

use gpui::{
    div, prelude::*, px, rgba, svg, Context, MouseButton,
};
use crate::theme::Theme;

/// 图片选项弹窗状态
pub struct ImageOptionsPopupState {
    pub visible: bool,
    pub dark: bool,
    pub hovered_screenshot: bool,
    pub hovered_select_file: bool,
    pub hovered_close: bool,
}

impl Default for ImageOptionsPopupState {
    fn default() -> Self {
        Self {
            visible: false,
            dark: false,
            hovered_screenshot: false,
            hovered_select_file: false,
            hovered_close: false,
        }
    }
}

/// 渲染图片选项弹窗
pub fn render_image_options_popup(
    state: &ImageOptionsPopupState,
    cx: &mut Context<ImageOptionsPopupState>,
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

    let option_row = |icon_svg: &str, label: &'static str, hovered: bool, id: &'static str, cx: &mut Context<ImageOptionsPopupState>| {
        div()
            .id(id)
            .flex().items_center().gap(px(6.))
            .px(px(6.)).py(px(4.))
            .bg(if hovered { rgba(0xf0f9ff) } else { rgba(0x00_ffffff) })
            .rounded(px(3.))
            .child(
                div()
                    .w(px(16.)).h(px(16.))
                    .bg(accent)
                    .rounded(px(2.))
                    .flex().items_center().justify_center()
                    .child(
                        svg().data(icon_svg.as_bytes())
                            .w(px(10.)).h(px(10.))
                            .text_color(rgba(0xffffffff))
                            .flex_none()
                    )
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(fg)
                    .child(label)
            )
            .on_hover(cx.listener(move |this, hovering, _w, cx| {
                match id {
                    "img-screenshot" => this.hovered_screenshot = *hovering,
                    "img-select-file" => this.hovered_select_file = *hovering,
                    _ => {}
                }
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(|_, _ev, _w, cx| {
                cx.notify();
            }))
            .into_any_element()
    };

    let screenshot_btn = option_row(
        "M12 2L2 12h14l-10-10Z",
        "截图",
        state.hovered_screenshot,
        "img-screenshot",
        cx,
    );
    let select_file_btn = option_row(
        "M3 3h18v18H3z",
        "选择文件",
        state.hovered_select_file,
        "img-select-file",
        cx,
    );

    let close_btn = div()
        .id("img-close")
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
        .id("image-options-popup")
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
                .child("插入图片")
        )
        .child(screenshot_btn)
        .child(select_file_btn)
        .child(close_btn)
        .into_any_element();

    panel.into_any_element()
}
