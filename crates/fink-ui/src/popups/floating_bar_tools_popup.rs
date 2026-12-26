//! 浮动栏工具弹窗（端口自 ICC-CE FloatingBarToolsPopupContent）
//! - 工具栏按钮附着设置
//! - 关闭按钮
//!
//! 注：GPUI 无原生阴影/卡片，实际交互由宿主（fink-app）按需驱动，
//! 本控件只负责 UI 渲染与交互事件回传。

use gpui::{
    div, prelude::*, px, rgba, svg, Context, MouseButton,
};
use crate::theme::Theme;

/// 浮动栏工具弹窗状态
pub struct FloatingBarToolsPopupState {
    pub visible: bool,
    pub dark: bool,
    pub timer: bool,
    pub random_draw: bool,
    pub single_draw: bool,
    pub save: bool,
    pub open: bool,
    pub replay: bool,
    pub screenshot: bool,
    pub shape_draw: bool,
    pub redo: bool,
    pub manual: bool,
    pub settings: bool,
    pub hovered_close: bool,
}

impl Default for FloatingBarToolsPopupState {
    fn default() -> Self {
        Self {
            visible: false,
            dark: false,
            timer: true,
            random_draw: true,
            single_draw: true,
            save: true,
            open: true,
            replay: true,
            screenshot: true,
            shape_draw: true,
            redo: true,
            manual: true,
            settings: true,
            hovered_close: false,
        }
    }
}

/// 渲染浮动栏工具弹窗
pub fn render_floating_bar_tools_popup(
    state: &FloatingBarToolsPopupState,
    cx: &mut Context<FloatingBarToolsPopupState>,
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

    let tool_items = [
        ("timer", "计时器", state.timer),
        ("random_draw", "随机点名", state.random_draw),
        ("single_draw", "单选", state.single_draw),
        ("save", "保存", state.save),
        ("open", "打开", state.open),
        ("replay", "回放", state.replay),
        ("screenshot", "截图", state.screenshot),
        ("shape_draw", "形状绘制", state.shape_draw),
        ("redo", "重做", state.redo),
        ("manual", "手册", state.manual),
        ("settings", "设置", state.settings),
    ];

    let tools_panel = div()
        .flex().flex_col().gap(px(4.))
        .child(
            div()
                .text_size(px(10.))
                .text_color(muted)
                .child("工具开关")
        )
        .child(
            div()
                .flex().flex_wrap().gap(px(6.))
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(if state.timer { accent } else { muted })
                        .child("计时器")
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(if state.random_draw { accent } else { muted })
                        .child("随机点名")
                )
        )
        .into_any_element();

    let close_btn = div()
        .id("floating-tools-close")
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
        .id("floating-bar-tools-popup")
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
                .child("浮动栏工具设置")
        )
        .child(tools_panel)
        .child(close_btn)
        .into_any_element();

    panel.into_any_element()
}
