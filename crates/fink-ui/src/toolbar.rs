//! 自绘浮动工具栏：工具切换、调色盘、笔宽、撤销/清屏
//! 交互采用 GPUI 声明式元素，动效走 transform/opacity（轻量、可打断）

use gpui::{div, prelude::*, px, rgba, Context, Element, MouseButton};
use crate::canvas_view::{CanvasView, Tool};
use crate::theme::{Theme, PALETTE};

/// 渲染工具栏（作为画布 view 的一部分），通过传入的 view 触发更新
pub fn render_toolbar(
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> impl Element {
    let tools = [
        (Tool::Pen, "硬笔"),
        (Tool::Brush, "软笔"),
        (Tool::Highlighter, "荧光"),
        (Tool::Laser, "激光"),
        (Tool::Line, "直线"),
        (Tool::Arrow, "箭头"),
        (Tool::Dashed, "虚线"),
        (Tool::Parallel, "平行线"),
        (Tool::Rectangle, "矩形"),
        (Tool::Circle, "正圆"),
        (Tool::Ellipse, "椭圆"),
        (Tool::Axis2D, "坐标系"),
        (Tool::Eraser, "橡皮"),
    ];

    let mut bar = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .px(px(12.))
        .py(px(8.))
        .bg(Theme::toolbar_bg(view.dark_mode))
        .border_1()
        .border_color(Theme::toolbar_border(view.dark_mode))
        .rounded(px(10.));

    for (tool, label) in tools {
        let active = view.tool == tool;
        let t = tool;
        let el = div()
            .id(format!("tool-{:?}", t))
            .px(px(10.))
            .py(px(5.))
            .rounded(px(6.))
            .bg(if active { Theme::selected_tool_bg(view.dark_mode) } else { rgba(0x00_000000) })
            .text_color(if active { Theme::accent(view.dark_mode) } else { Theme::muted(view.dark_mode) })
            .text_size(px(12.))
            .child(label)
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _ev, _w, cx| {
                this.set_tool(t, cx);
            }));
        bar = bar.child(el);
    }

    // 调色盘
    for (i, color) in PALETTE.iter().enumerate() {
        let c = *color;
        bar = bar.child(
            div()
                .id(format!("color-{}", i))
                .w(px(16.))
                .h(px(16.))
                .rounded(px(8.))
                .bg(rgba(c))
                .border_1()
                .border_color(if view.color == c { Theme::accent(view.dark_mode) } else { Theme::toolbar_border(view.dark_mode) })
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, _ev, _w, cx| {
                    this.set_color(c, cx);
                })),
        );
    }

    bar.child(
        div()
            .id("undo")
            .px(px(10.))
            .py(px(5.))
            .text_size(px(12.))
            .text_color(Theme::muted(view.dark_mode))
            .child("撤销")
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| this.undo(cx))),
    )
    .child(
        div()
            .id("redo")
            .px(px(10.))
            .py(px(5.))
            .text_size(px(12.))
            .text_color(Theme::muted(view.dark_mode))
            .child("重做")
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| this.redo(cx))),
    )
    .child(
        div()
            .id("clear")
            .px(px(10.))
            .py(px(5.))
            .text_size(px(12.))
            .text_color(Theme::muted(view.dark_mode))
            .child("清屏")
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| this.clear(cx))),
    )
    .child(
        div()
            .id("theme")
            .px(px(10.))
            .py(px(5.))
            .text_size(px(12.))
            .text_color(Theme::muted(view.dark_mode))
            .child(if view.dark_mode { "浅色" } else { "深色" })
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| this.toggle_theme(cx))),
    )
}
