//! 悬浮主栏渲染（独立窗口里的单行工具栏 + 二级弹出菜单）

use gpui::{div, prelude::*, px, rgba, svg, Context, MouseButton};
use crate::canvas_view::{CanvasView, Tool};
use crate::floating_bar::{FloatingBarView, SubMenu};
use crate::icons::icon;
use crate::theme::{Theme, PALETTE};
use fink_platform::WindowMode;

fn icon_color(active: bool, dark: bool) -> u32 {
    if active { 0xffffff } else if dark { 0x9aa5b4 } else { 0x5b6472 }
}

/// 图标按钮：点击时通过共享实体操作画布
fn icon_button(
    id: String,
    ico: &str,
    label: &str,
    active: bool,
    bar: &FloatingBarView,
    cx: &mut Context<FloatingBarView>,
    action: impl Fn(&mut FloatingBarView, &mut Context<FloatingBarView>) + 'static + Clone,
) -> gpui::AnyElement {
    let dark = bar.dark_mode;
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

fn submenu_bar(dark: bool, inner: gpui::AnyElement) -> gpui::AnyElement {
    div()
        .flex().items_center().justify_center().gap(px(2.))
        .px(px(10.)).py(px(5.)).mb(px(3.))
        .bg(Theme::toolbar_bg(dark))
        .border_1().border_color(Theme::toolbar_border(dark))
        .rounded(px(10.))
        .child(inner)
        .into_any_element()
}

/// 在画布实体上执行操作
fn on_canvas<F>(bar: &mut FloatingBarView, cx: &mut Context<FloatingBarView>, f: F)
where
    F: FnOnce(&mut CanvasView, &mut Context<CanvasView>) + 'static + Send,
{
    let canvas = bar.canvas_entity().clone();
    cx.update_entity(&canvas, |canvas, cx| f(canvas, cx));
}

/// 渲染悬浮主栏（单行 + 可选二级菜单）
pub fn render_toolbar(bar: &FloatingBarView, cx: &mut Context<FloatingBarView>) -> gpui::AnyElement {
    let dark = bar.dark_mode;
    let mut content = div().flex().flex_col().items_center().gap(px(4.));

    // ---- 二级菜单 ----
    match bar.submenu {
        Some(SubMenu::Shapes) => {
            let mut row = div().flex().items_center().gap(px(2.));
            let shapes: [(Tool, &str, &str); 8] = [
                (Tool::Line, "line", "直线"), (Tool::Arrow, "arrow", "箭头"),
                (Tool::Dashed, "dashed", "虚线"), (Tool::Parallel, "parallel", "平行"),
                (Tool::Rectangle, "rect", "矩形"), (Tool::Circle, "circle", "正圆"),
                (Tool::Ellipse, "ellipse", "椭圆"), (Tool::Axis2D, "axis", "坐标"),
            ];
            for (t, ico, label) in shapes {
                let active = bar.tool == t;
                row = row.child(icon_button(format!("tool-{:?}", t), ico, label, active, bar, cx,
                    move |bar, cx| {
                        on_canvas(bar, cx, move |v, cx| v.set_tool(t, cx));
                        bar.close_submenu(cx);
                    }));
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
                        .border_color(if bar.color == c { Theme::accent(dark) } else { rgba(0x00_000000) })
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _ev, _w, cx| {
                            on_canvas(this, cx, move |v, cx| v.set_color(c, cx));
                        })),
                );
            }
            content = content.child(submenu_bar(dark, row.into_any_element()));
        }
        Some(SubMenu::More) => {
            // 第一行：展台 / 撤销重做清屏 / 页面 / 视图 / 存盘回放
            let mut row1 = div().flex().items_center().gap(px(2.));
            row1 = row1
                .child(icon_button("exhibit".into(), "camera", "展台", bar.window_mode == WindowMode::Board, bar, cx, |bar, cx| {
                    on_canvas(bar, cx, |v, cx| { v.switch_mode(WindowMode::Board, cx); v.toggle_exhibit(cx); });
                }))
                .child(separator(dark))
                .child(icon_button("undo".into(), "undo", "撤销", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.undo(cx))))
                .child(icon_button("redo".into(), "redo", "重做", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.redo(cx))))
                .child(icon_button("clear".into(), "clear", "清屏", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.clear(cx))))
                .child(separator(dark))
                .child(icon_button("prev".into(), "prev", "上页", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.prev_page(cx))))
                .child(icon_button("next".into(), "next", "下页", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.next_page(cx))))
                .child(icon_button("addpage".into(), "addpage", "新页", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.add_page(cx))))
                .child(icon_button("zoom-out".into(), "zoomout", "缩小", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.zoom_out(cx))))
                .child(icon_button("zoom-in".into(), "zoomin", "放大", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.zoom_in(cx))))
                .child(icon_button("reset-view".into(), "reset", "复位", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.reset_view(cx))))
                .child(icon_button("grid".into(), "grid", "网格", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.toggle_grid(cx))))
                .child(separator(dark))
                .child(icon_button("save".into(), "save", "保存", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.save_document(cx))))
                .child(icon_button("open".into(), "open", "打开", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.open_document(cx))))
                .child(icon_button("playback".into(), "play", "回放", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.start_playback(cx))));
            content = content.child(submenu_bar(dark, row1.into_any_element()));
        }
        Some(SubMenu::More2) => {
            // 教学 / 截图 / 识别
            let mut row2 = div().flex().items_center().gap(px(2.));
            row2 = row2
                .child(icon_button("timer".into(), "timer", "计时", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.start_countdown(cx))))
                .child(icon_button("dice".into(), "dice", "点名", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.pick_name(cx))))
                .child(icon_button("camera".into(), "camera", "截图", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.take_screenshot(cx))))
                .child(icon_button("gif".into(), "gif", "GIF", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.export_gif(cx))))
                .child(icon_button("shape".into(), "shape", "识别", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.recognize_composite(cx))))
                .child(separator(dark))
                .child(icon_button("update".into(), "update", "更新", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.check_update(cx))));
            content = content.child(submenu_bar(dark, row2.into_any_element()));
        }
        None => {}
    }

    // ---- 主栏一行 ----
    let mut bar_row = div().flex().items_center().gap(px(2.));
    let pens: [(Tool, &str, &str); 5] = [
        (Tool::Pen, "pen", "硬笔"), (Tool::Brush, "brush", "软笔"),
        (Tool::Highlighter, "marker", "荧光"), (Tool::Laser, "laser", "激光"),
        (Tool::Eraser, "eraser", "橡皮"),
    ];
    for (t, ico, label) in pens {
        let active = bar.tool == t;
        bar_row = bar_row.child(icon_button(format!("tool-{:?}", t), ico, label, active, bar, cx,
            move |bar, cx| on_canvas(bar, cx, move |v, cx| v.set_tool(t, cx))));
    }
    bar_row = bar_row.child(separator(dark));
    bar_row = bar_row.child(icon_button("geosub".into(), "shape", "几何▼",
        bar.submenu == Some(SubMenu::Shapes), bar, cx, |bar, cx| bar.toggle_submenu(SubMenu::Shapes, cx)));
    bar_row = bar_row.child(icon_button("colorsub".into(), "penonly", "颜色●",
        bar.submenu == Some(SubMenu::Colors), bar, cx, |bar, cx| bar.toggle_submenu(SubMenu::Colors, cx)));
    bar_row = bar_row.child(separator(dark));
    bar_row = bar_row.child(icon_button("undo".into(), "undo", "撤销", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.undo(cx))));
    bar_row = bar_row.child(icon_button("redo".into(), "redo", "重做", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.redo(cx))));
    bar_row = bar_row.child(icon_button("clear".into(), "clear", "清屏", false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.clear(cx))));
    bar_row = bar_row.child(separator(dark));
    bar_row = bar_row.child(icon_button("board".into(), "grid", "白板",
        bar.window_mode == WindowMode::Board, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| v.switch_mode(WindowMode::Board, cx))));
    bar_row = bar_row.child(icon_button("exhibit-main".into(), "camera", "展台",
        false, bar, cx, |bar, cx| on_canvas(bar, cx, |v, cx| {
            v.switch_mode(WindowMode::Board, cx);
            v.toggle_exhibit(cx);
        })));
    bar_row = bar_row.child(icon_button("settings".into(), "settings", "设置", bar.show_settings, bar, cx,
        |bar, cx| on_canvas(bar, cx, |v, cx| v.toggle_settings(cx))));
    bar_row = bar_row.child(icon_button("moresub".into(), "collapse", "更多①",
        bar.submenu == Some(SubMenu::More), bar, cx, |bar, cx| bar.toggle_submenu(SubMenu::More, cx)));
    bar_row = bar_row.child(icon_button("moresub2".into(), "collapse", "更多②",
        bar.submenu == Some(SubMenu::More2), bar, cx, |bar, cx| bar.toggle_submenu(SubMenu::More2, cx)));
    bar_row = bar_row.child(separator(dark));
    if bar.window_mode == WindowMode::Overlay {
        bar_row = bar_row.child(icon_button("done".into(), "zoomout", "完成", false, bar, cx,
            |bar, cx| on_canvas(bar, cx, |v, cx| v.switch_mode(WindowMode::FloatingBar, cx))));
    } else {
        bar_row = bar_row.child(icon_button("annotate".into(), "annotate", "批注", false, bar, cx,
            |bar, cx| on_canvas(bar, cx, |v, cx| v.switch_mode(WindowMode::Overlay, cx))));
    }

    content = content.child(bar_row);
    div()
        .px(px(10.)).py(px(6.))
        .bg(Theme::toolbar_bg(dark))
        .border_1().border_color(Theme::toolbar_border(dark))
        .rounded(px(12.))
        .child(content)
        .into_any_element()
}
