//! 悬浮主栏：单行紧凑图标按钮 + 二级弹出菜单
//! 启动即底部悬浮窗（可点可拖动）；点笔进入批注层，工具栏仍在（不穿透时可点）。

use gpui::{div, prelude::*, px, rgba, svg, Context, MouseButton};
use crate::canvas_view::{CanvasView, SubMenu, Tool};
use crate::icons::icon;
use crate::theme::{Theme, PALETTE};
use fink_platform::WindowMode;

fn icon_color(active: bool, dark: bool) -> u32 {
    if active { 0xffffff } else if dark { 0x9aa5b4 } else { 0x5b6472 }
}

/// 图标按钮（图标 + 小字标签）
fn icon_button(
    id: String,
    ico: &str,
    label: &str,
    active: bool,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
    action: impl Fn(&mut CanvasView, &mut Context<CanvasView>) + 'static + Clone,
) -> gpui::AnyElement {
    let dark = view.dark_mode;
    let bg = if active { Theme::accent(dark) } else { rgba(0x00_000000) };
    let fg = icon_color(active, dark);
    let svg_data = icon(ico, fg);
    div()
        .id(id)
        .flex().flex_col().items_center().justify_center()
        .w(px(44.)).py(px(4.))
        .rounded(px(7.))
        .bg(bg)
        .hover(|el| el.bg(if active { Theme::accent(dark) } else { Theme::selected_tool_bg(dark) }))
        .child(svg().data(&svg_data).w(px(19.)).h(px(19.)).text_color(gpui::rgb(fg)).flex_none())
        .child(div().text_size(px(10.)).mt(px(1.))
            .text_color(if active { rgba(0xff_ffffff) } else { Theme::muted(dark) })
            .child(label.to_string()))
        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _ev, _w, cx| action(this, cx)))
        .into_any_element()
}

fn separator(dark: bool) -> gpui::AnyElement {
    div().w(px(1.)).h(px(30.)).mx(px(3.)).bg(Theme::toolbar_border(dark)).flex_none().into_any_element()
}

/// 二级菜单容器（浮在主栏上方）
fn submenu_bar(dark: bool, inner: gpui::AnyElement) -> gpui::AnyElement {
    div()
        .flex().items_center().gap(px(2.))
        .px(px(10.)).py(px(5.)).mb(px(4.))
        .bg(Theme::toolbar_bg(dark))
        .border_1().border_color(Theme::toolbar_border(dark))
        .rounded(px(10.))
        .child(inner)
        .into_any_element()
}

/// 渲染悬浮主栏（单行 + 可选二级菜单）
pub fn render_toolbar(view: &CanvasView, cx: &mut Context<CanvasView>) -> gpui::AnyElement {
    let dark = view.dark_mode;
    let mut content = div().flex().flex_col().items_center();

    // ---- 二级菜单 ----
    match view.submenu {
        Some(SubMenu::Shapes) => {
            let mut row = div().flex().items_center().gap(px(2.));
            let shapes: [(Tool, &str, &str); 8] = [
                (Tool::Line, "line", "直线"), (Tool::Arrow, "arrow", "箭头"),
                (Tool::Dashed, "dashed", "虚线"), (Tool::Parallel, "parallel", "平行"),
                (Tool::Rectangle, "rect", "矩形"), (Tool::Circle, "circle", "正圆"),
                (Tool::Ellipse, "ellipse", "椭圆"), (Tool::Axis2D, "axis", "坐标"),
            ];
            for (t, ico, label) in shapes {
                let active = view.tool == t;
                row = row.child(icon_button(format!("tool-{:?}", t), ico, label, active, view, cx,
                    move |v, cx| { v.set_tool(t, cx); v.close_submenu(cx); }));
            }
            content = content.child(submenu_bar(dark, row.into_any_element()));
        }
        Some(SubMenu::Colors) => {
            let mut row = div().flex().items_center().gap(px(6.)).px(px(6.));
            for (i, color) in PALETTE.iter().enumerate() {
                let c = *color;
                let (cr, cg, cb, ca) = fink_render::unpack_color(c);
                row = row.child(
                    div().id(format!("color-{}", i))
                        .w(px(24.)).h(px(24.)).rounded(px(12.))
                        .bg(gpui::Rgba { r: cr, g: cg, b: cb, a: ca })
                        .border_2()
                        .border_color(if view.color == c { Theme::accent(dark) } else { rgba(0x00_000000) })
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _ev, _w, cx| this.set_color(c, cx))),
                );
            }
            content = content.child(submenu_bar(dark, row.into_any_element()));
        }
        Some(SubMenu::More) => {
            let mut row = div().flex().items_center().gap(px(2.));
            row = row
                .child(icon_button("undo".to_string(), "undo", "撤销", false, view, cx, |v, cx| v.undo(cx)))
                .child(icon_button("redo".to_string(), "redo", "重做", false, view, cx, |v, cx| v.redo(cx)))
                .child(icon_button("clear".to_string(), "clear", "清屏", false, view, cx, |v, cx| v.clear(cx)))
                .child(separator(dark))
                .child(icon_button("prev".to_string(), "prev", "上页", false, view, cx, |v, cx| v.prev_page(cx)))
                .child(icon_button("next".to_string(), "next", "下页", false, view, cx, |v, cx| v.next_page(cx)))
                .child(icon_button("addpage".to_string(), "addpage", "新页", false, view, cx, |v, cx| v.add_page(cx)))
                .child(icon_button("zoom-out".to_string(), "zoomout", "缩小", false, view, cx, |v, cx| v.zoom_out(cx)))
                .child(icon_button("zoom-in".to_string(), "zoomin", "放大", false, view, cx, |v, cx| v.zoom_in(cx)))
                .child(icon_button("reset-view".to_string(), "reset", "复位", false, view, cx, |v, cx| v.reset_view(cx)))
                .child(icon_button("grid".to_string(), "grid", "网格", view.show_grid, view, cx, |v, cx| v.toggle_grid(cx)))
                .child(separator(dark))
                .child(icon_button("save".to_string(), "save", "保存", false, view, cx, |v, cx| v.save_document(cx)))
                .child(icon_button("open".to_string(), "open", "打开", false, view, cx, |v, cx| v.open_document(cx)))
                .child(icon_button("playback".to_string(), "play", "回放", false, view, cx, |v, cx| v.start_playback(cx)))
                .child(icon_button("update".to_string(), "update", "更新", false, view, cx, |v, cx| v.check_update(cx)))
                .child(separator(dark))
                .child(icon_button("timer".to_string(), "timer", "计时", false, view, cx, |v, cx| v.start_countdown(cx)))
                .child(icon_button("dice".to_string(), "dice", "点名", false, view, cx, |v, cx| v.pick_name(cx)))
                .child(icon_button("camera".to_string(), "camera", "截图", false, view, cx, |v, cx| v.take_screenshot(cx)))
                .child(icon_button("gif".to_string(), "gif", "GIF", false, view, cx, |v, cx| v.export_gif(cx)))
                .child(icon_button("shape".to_string(), "shape", "识别", false, view, cx, |v, cx| v.recognize_composite(cx)))
                .child(separator(dark))
                .child(icon_button("exhibit".to_string(), "camera", "展台", view.exhibit_open, view, cx, |v, cx| v.toggle_exhibit(cx)));
            content = content.child(submenu_bar(dark, row.into_any_element()));
        }
        None => {}
    }

    // ---- 主栏一行 ----
    let mut bar = div().flex().items_center().gap(px(2.));
    let pens: [(Tool, &str, &str); 5] = [
        (Tool::Pen, "pen", "硬笔"), (Tool::Brush, "brush", "软笔"),
        (Tool::Highlighter, "marker", "荧光"), (Tool::Laser, "laser", "激光"),
        (Tool::Eraser, "eraser", "橡皮"),
    ];
    for (t, ico, label) in pens {
        let active = view.tool == t;
        bar = bar.child(icon_button(format!("tool-{:?}", t), ico, label, active, view, cx,
            move |v, cx| v.set_tool(t, cx)));
    }
    bar = bar.child(separator(dark));
    bar = bar.child(icon_button("geosub".to_string(), "shape", "几何▼",
        view.submenu == Some(SubMenu::Shapes), view, cx, |v, cx| v.toggle_submenu(SubMenu::Shapes, cx)));
    bar = bar.child(icon_button("colorsub".to_string(), "penonly", "颜色●",
        view.submenu == Some(SubMenu::Colors), view, cx, |v, cx| v.toggle_submenu(SubMenu::Colors, cx)));
    bar = bar.child(separator(dark));
    bar = bar.child(icon_button("undo".to_string(), "undo", "撤销", false, view, cx, |v, cx| v.undo(cx)));
    bar = bar.child(icon_button("redo".to_string(), "redo", "重做", false, view, cx, |v, cx| v.redo(cx)));
    bar = bar.child(icon_button("clear".to_string(), "clear", "清屏", false, view, cx, |v, cx| v.clear(cx)));
    bar = bar.child(separator(dark));
    bar = bar.child(icon_button("board".to_string(), "grid", "白板",
        view.window_mode == WindowMode::Board, view, cx, |v, cx| v.switch_mode(WindowMode::Board, cx)));
    bar = bar.child(icon_button("settings".to_string(), "settings", "设置", view.show_settings, view, cx, |v, cx| v.toggle_settings(cx)));
    bar = bar.child(icon_button("moresub".to_string(), "collapse", "更多▦",
        view.submenu == Some(SubMenu::More), view, cx, |v, cx| v.toggle_submenu(SubMenu::More, cx)));
    bar = bar.child(separator(dark));
    if view.window_mode == WindowMode::Overlay {
        bar = bar.child(icon_button("done".to_string(), "zoomout", "完成", false, view, cx,
            |v, cx| v.switch_mode(WindowMode::FloatingBar, cx)));
    } else {
        bar = bar.child(icon_button("annotate".to_string(), "annotate", "批注", false, view, cx,
            |v, cx| v.switch_mode(WindowMode::Overlay, cx)));
    }

    content = content.child(bar);
    div()
        .px(px(10.)).py(px(6.))
        .bg(Theme::toolbar_bg(dark))
        .border_1().border_color(Theme::toolbar_border(dark))
        .rounded(px(12.))
        .child(content)
        .into_any_element()
}
