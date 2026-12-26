//! 工具栏内容弹窗（端口自 ICC-CE ToolsPopupContent / FloatingBarToolsPopupContent）
//! - 计时器/随机点名/单选/保存/打开/回放/截图/形状绘制/重做/手册/设置
//! - 关闭按钮
//!
//! 注：GPUI 无原生阴影/卡片，实际交互由宿主（fink-app）按需驱动，
//! 本控件只负责 UI 渲染与交互事件回传。

use gpui::{
    div, prelude::*, px, rgba, svg, Context, MouseButton,
};
use crate::theme::Theme;

/// 工具栏内容弹窗状态
pub struct ToolsPopupContentState {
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

impl Default for ToolsPopupContentState {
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

/// 渲染工具栏内容弹窗
pub fn render_tools_popup_content(
    state: &ToolsPopupContentState,
    cx: &mut Context<ToolsPopupContentState>,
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

    const TOOLS: [(&str, &str, bool); 13] = [
        ("timer", "计时器", true),
        ("random_draw", "随机点名", true),
        ("single_draw", "单选", true),
        ("save", "保存", true),
        ("open", "打开", true),
        ("replay", "回放", true),
        ("screenshot", "截图", true),
        ("shape_draw", "形状绘制", true),
        ("redo", "重做", true),
        ("manual", "手册", true),
        ("settings", "设置", true),
        ("eraser", "橡皮擦", true),
        ("pen_palette", "笔颜色", true),
    ];

    let tools_panel = div()
        .flex().flex_wrap().gap(px(6.))
        .child(
            div()
                .text_size(px(10.))
                .text_color(muted)
                .child("工具开关")
        )
        .into_any_element();

    let close_btn = div()
        .id("tools-close")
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
        .id("tools-popup-content")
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
                .child("工具设置")
        )
        .child(tools_panel)
        .child(close_btn)
        .into_any_element();

    panel.into_any_element()
}
