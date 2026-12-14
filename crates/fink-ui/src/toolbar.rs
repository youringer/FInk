//! 自绘浮动工具栏：工具切换、调色盘、笔宽、撤销/清屏、多页/视图/存盘回放
//! 交互采用 GPUI 声明式元素，动效走 transform/opacity（轻量、可打断）

use gpui::{div, prelude::*, px, rgba, Context, Element, MouseButton};
use crate::canvas_view::{CanvasView, Tool};
use crate::theme::{Theme, PALETTE};

/// 工具栏按钮：渲染一个可点击文本按钮
fn button(
    id: &'static str,
    label: &str,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
    action: fn(&mut CanvasView, &mut Context<CanvasView>),
) -> impl Element {
    div()
        .id(id)
        .px(px(9.))
        .py(px(5.))
        .rounded(px(6.))
        .text_size(px(12.))
        .text_color(Theme::muted(view.dark_mode))
        .hover(|el| el.bg(Theme::selected_tool_bg(view.dark_mode)))
        .child(label.to_string())
        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _ev, _w, cx| {
            action(this, cx);
        }))
}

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

    // 动效：EaseOutBack 位移 + 正弦透明度，共用 0→1 时间轴
    let eased = view.toolbar_eased();
    let anim_h = ((44.0 * eased.value.max(0.0)).clamp(0.0, 52.0)) as f32;
    let bg = Theme::toolbar_bg(view.dark_mode);
    let faded = gpui::Rgba {
        r: bg.r, g: bg.g, b: bg.b,
        a: bg.a * (eased.opacity.max(0.15) as f32),
    };
    let mut bar = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .px(px(12.))
        .py(px(8.))
        .h(px(anim_h))
        .bg(faded)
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

    // 编辑操作
    bar = bar
        .child(button("undo", "撤销", view, cx, |v, cx| v.undo(cx)))
        .child(button("redo", "重做", view, cx, |v, cx| v.redo(cx)))
        .child(button("clear", "清屏", view, cx, |v, cx| v.clear(cx)))
        .child(button("theme", if view.dark_mode { "浅色" } else { "深色" }, view, cx, |v, cx| v.toggle_theme(cx)))
        .child(button("settings", "设置", view, cx, |v, cx| v.toggle_settings(cx)))
        .child(button("update", "检查更新", view, cx, |v, cx| v.check_update(cx)));

    // 橡皮模式（选中橡皮时显示）
    if view.tool == Tool::Eraser {
        let label = match view.erase_mode {
            crate::canvas_view::EraseMode::Point => "点擦",
            crate::canvas_view::EraseMode::Stroke => "笔画擦",
        };
        bar = bar.child(button("erase-mode", label, view, cx, |v, cx| v.toggle_erase_mode(cx)));
    }

    // 多页
    bar = bar
        .child(button("prev-page", "◀页", view, cx, |v, cx| v.prev_page(cx)))
        .child(button("next-page", "页▶", view, cx, |v, cx| v.next_page(cx)))
        .child(button("add-page", "+页", view, cx, |v, cx| v.add_page(cx)));

    // 视图变换
    bar = bar
        .child(button("zoom-out", "缩小", view, cx, |v, cx| v.zoom_out(cx)))
        .child(button("zoom-in", "放大", view, cx, |v, cx| v.zoom_in(cx)))
        .child(button("reset-view", "复位", view, cx, |v, cx| v.reset_view(cx)))
        .child(button("grid", if view.show_grid { "网格" } else { "无网" }, view, cx, |v, cx| v.toggle_grid(cx)))
        .child(button("pen-only", if view.gestures.config().pen_only { "仅笔" } else { "全输入" }, view, cx, |v, cx| v.toggle_pen_only(cx)))
        .child(button("beautify", if view.auto_beautify { "美化开" } else { "美化关" }, view, cx, |v, cx| v.toggle_beautify(cx)));

    // 存盘 / 回放
    bar = bar
        .child(button("save", "保存", view, cx, |v, cx| v.save_document(cx)))
        .child(button("open", "打开", view, cx, |v, cx| v.open_document(cx)))
        .child(button("playback", "回放", view, cx, |v, cx| v.start_playback(cx)));

    // 窗口形态：悬浮批注 ↔ 白板
    let mode_label = match view.window_mode {
        fink_platform::WindowMode::Overlay => "白板模式",
        fink_platform::WindowMode::Board => "悬浮批注",
    };
    let ann_label = if view.annotating { "完成批注" } else { "开始批注" };
    bar = bar
        .child(button("window-mode", mode_label, view, cx, |v, cx| v.toggle_window_mode(cx)))
        .child(button("annotation", ann_label, view, cx, |v, cx| v.toggle_annotation(cx)));

    // 工具栏展开/收起（动效）
    let collapse_label = if view.toolbar_collapsed { "展开栏" } else { "收起栏" };
    bar = bar.child(button("collapse", collapse_label, view, cx, |v, cx| v.toggle_toolbar(cx)));

    // 教学工具
    bar.child(button("countdown", "计时60", view, cx, |v, cx| v.start_countdown(cx)))
        .child(button("countdown-stop", "停表", view, cx, |v, cx| v.stop_countdown(cx)))
        .child(button("pick", "点名", view, cx, |v, cx| v.pick_name(cx)))
        .child(button("screenshot", "截图", view, cx, |v, cx| v.take_screenshot(cx)))
        .child(button("gif", "导出GIF", view, cx, |v, cx| v.export_gif(cx)))
        .child(button("composite", "组合识别", view, cx, |v, cx| v.recognize_composite(cx)))
        .child(button("save-settings", "存设置", view, cx, |v, cx| v.save_settings(cx)))
        .child(button("load-settings", "读设置", view, cx, |v, cx| v.load_settings(cx)))
}
