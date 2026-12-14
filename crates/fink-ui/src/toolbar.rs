//! 工具栏：SVG 图标按钮 + 分组分隔（Fluent/Material 风格）
//! 图标用 GPUI svg().data() 内嵌，选中态朱砂底白图标，未选中灰图标+hover 底。

use gpui::{div, prelude::*, px, rgba, svg, Context, MouseButton};
use crate::canvas_view::{CanvasView, Tool};
use crate::icons::icon;
use crate::theme::{Theme, PALETTE};

/// 图标颜色：选中白，未选中灰
fn icon_color(active: bool, dark: bool) -> u32 {
    if active { 0xffffff } else if dark { 0x9aa5b4 } else { 0x5b6472 }
}

/// 图标按钮（图标 + 下方小字标签）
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
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .w(px(46.))
        .py(px(5.))
        .rounded(px(7.))
        .bg(bg)
        .hover(|el| el.bg(if active { Theme::accent(dark) } else { Theme::selected_tool_bg(dark) }))
        .child(
            svg()
                .data(&svg_data)
                .w(px(20.))
                .h(px(20.))
                .text_color(gpui::rgb(fg))
                .flex_none(),
        )
        .child(
            div()
                .text_size(px(10.))
                .mt(px(2.))
                .text_color(if active { rgba(0xff_ffffff) } else { Theme::muted(dark) })
                .child(label.to_string()),
        )
        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _ev, _w, cx| action(this, cx)))
        .into_any_element()
}

/// 分组分隔线
fn separator(dark: bool) -> gpui::AnyElement {
    div()
        .w(px(1.))
        .h(px(32.))
        .mx(px(4.))
        .bg(Theme::toolbar_border(dark))
        .flex_none()
        .into_any_element()
}

/// 渲染工具栏
pub fn render_toolbar(view: &CanvasView, cx: &mut Context<CanvasView>) -> gpui::AnyElement {
    // 收起态：细条 + 展开按钮
    if view.toolbar_collapsed {
        return div()
            .flex().items_center().gap(px(8.))
            .px(px(12.)).py(px(4.))
            .bg(Theme::toolbar_bg(view.dark_mode))
            .border_1().border_color(Theme::toolbar_border(view.dark_mode))
            .rounded(px(10.))
            .child(div().text_size(px(12.)).text_color(Theme::muted(view.dark_mode)).child("工具栏已收起"))
            .child(icon_button("collapse".to_string(), "expand", "展开", false, view, cx, |v, cx| v.toggle_toolbar(cx)))
            .into_any_element();
    }

    let dark = view.dark_mode;
    // 正弦透明度淡入淡出（不影响高度，避免裁切多行按钮）
    let eased = view.toolbar_eased();
    let bg = Theme::toolbar_bg(dark);
    let faded = gpui::Rgba { r: bg.r, g: bg.g, b: bg.b, a: bg.a * (eased.opacity.max(0.3) as f32) };

    // 固定三行，每行不换行，布局稳定（避免 flex_wrap 把组拆散）
    let mut row1 = div().flex().items_center().gap(px(2.));
    let mut row2 = div().flex().items_center().gap(px(2.));
    let mut row3 = div().flex().items_center().gap(px(2.));

    // 组1：书写
    let tools: [(Tool, &str, &str); 5] = [
        (Tool::Pen, "pen", "硬笔"), (Tool::Brush, "brush", "软笔"),
        (Tool::Highlighter, "marker", "荧光"), (Tool::Laser, "laser", "激光"),
        (Tool::Eraser, "eraser", "橡皮"),
    ];
    for (t, ico, label) in tools {
        let active = view.tool == t;
        row1 = row1.child(icon_button(format!("tool-{:?}", t), ico, label, active, view, cx,
            move |v, cx| v.set_tool(t, cx)));
    }
    row1 = row1.child(separator(dark));

    // 组2：几何
    let shapes: [(Tool, &str, &str); 8] = [
        (Tool::Line, "line", "直线"), (Tool::Arrow, "arrow", "箭头"),
        (Tool::Dashed, "dashed", "虚线"), (Tool::Parallel, "parallel", "平行"),
        (Tool::Rectangle, "rect", "矩形"), (Tool::Circle, "circle", "正圆"),
        (Tool::Ellipse, "ellipse", "椭圆"), (Tool::Axis2D, "axis", "坐标"),
    ];
    for (t, ico, label) in shapes {
        let active = view.tool == t;
        row1 = row1.child(icon_button(format!("tool-{:?}", t), ico, label, active, view, cx,
            move |v, cx| v.set_tool(t, cx)));
    }
    row1 = row1.child(separator(dark));

    // 组3：调色盘（圆点）
    for (i, color) in PALETTE.iter().enumerate() {
        let c = *color;
        // PALETTE 存 ARGB（笔迹色），GPUI bg 要 RRGGBBAA，需转换
        let (cr, cg, cb, ca) = fink_render::unpack_color(c);
        let display_color = gpui::Rgba { r: cr, g: cg, b: cb, a: ca };
        row2 = row2.child(
            div().id(format!("color-{}", i))
                .w(px(18.)).h(px(18.)).rounded(px(9.))
                .bg(display_color)
                .border_2()
                .border_color(if view.color == c { Theme::accent(dark) } else { rgba(0x00_000000) })
                .ml(px(2.))
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, _ev, _w, cx| this.set_color(c, cx))),
        );
    }
    row2 = row2.child(separator(dark));

    // 组4：编辑
    row2 = row2
        .child(icon_button("undo".to_string(), "undo", "撤销", false, view, cx, |v, cx| v.undo(cx)))
        .child(icon_button("redo".to_string(), "redo", "重做", false, view, cx, |v, cx| v.redo(cx)))
        .child(icon_button("clear".to_string(), "clear", "清屏", false, view, cx, |v, cx| v.clear(cx)))
        .child(separator(dark));

    // 组5：页面与视图
    row2 = row2
        .child(icon_button("prev".to_string(), "prev", "上页", false, view, cx, |v, cx| v.prev_page(cx)))
        .child(icon_button("next".to_string(), "next", "下页", false, view, cx, |v, cx| v.next_page(cx)))
        .child(icon_button("addpage".to_string(), "addpage", "新页", false, view, cx, |v, cx| v.add_page(cx)))
        .child(icon_button("zoom-out".to_string(), "zoomout", "缩小", false, view, cx, |v, cx| v.zoom_out(cx)))
        .child(icon_button("zoom-in".to_string(), "zoomin", "放大", false, view, cx, |v, cx| v.zoom_in(cx)))
        .child(icon_button("reset-view".to_string(), "reset", "复位", false, view, cx, |v, cx| v.reset_view(cx)))
        .child(icon_button("grid".to_string(), "grid", if view.show_grid { "网格" } else { "无网" }, view.show_grid, view, cx, |v, cx| v.toggle_grid(cx)))
        .child(separator(dark));

    // 组6：存盘/回放/设置
    row3 = row3
        .child(icon_button("save".to_string(), "save", "保存", false, view, cx, |v, cx| v.save_document(cx)))
        .child(icon_button("open".to_string(), "open", "打开", false, view, cx, |v, cx| v.open_document(cx)))
        .child(icon_button("playback".to_string(), "play", "回放", false, view, cx, |v, cx| v.start_playback(cx)))
        .child(icon_button("settings".to_string(), "settings", "设置", view.show_settings, view, cx, |v, cx| v.toggle_settings(cx)))
        .child(icon_button("update".to_string(), "update", "更新", false, view, cx, |v, cx| v.check_update(cx)))
        .child(separator(dark));

    // 组7：形态与教学
    let mode_ico = if view.window_mode == fink_platform::WindowMode::Overlay { "pin" } else { "overlay" };
    let mode_label = if view.window_mode == fink_platform::WindowMode::Overlay { "白板" } else { "悬浮" };
    row3 = row3
        .child(icon_button("window-mode".to_string(), mode_ico, mode_label, false, view, cx, |v, cx| v.toggle_window_mode(cx)))
        .child(icon_button("annotation".to_string(), "annotate", if view.annotating { "完成" } else { "批注" }, view.annotating, view, cx, |v, cx| v.toggle_annotation(cx)))
        .child(icon_button("blocker".to_string(), "block", "拦截", view.blocker_enabled, view, cx, |v, cx| v.toggle_blocker(cx)))
        .child(icon_button("countdown".to_string(), "timer", "计时", false, view, cx, |v, cx| v.start_countdown(cx)))
        .child(icon_button("pick".to_string(), "dice", "点名", false, view, cx, |v, cx| v.pick_name(cx)))
        .child(icon_button("screenshot".to_string(), "camera", "截图", false, view, cx, |v, cx| v.take_screenshot(cx)))
        .child(icon_button("gif".to_string(), "gif", "GIF", false, view, cx, |v, cx| v.export_gif(cx)))
        .child(icon_button("composite".to_string(), "shape", "识别", false, view, cx, |v, cx| v.recognize_composite(cx)))
        .child(icon_button("collapse".to_string(), "collapse", "收起", false, view, cx, |v, cx| v.toggle_toolbar(cx)));

    div()
        .flex().flex_col().gap(px(2.))
        .px(px(10.)).py(px(6.))
        .bg(faded)
        .border_1().border_color(Theme::toolbar_border(dark))
        .rounded(px(10.))
        .child(row1)
        .child(row2)
        .child(row3)
        .into_any_element()
}
