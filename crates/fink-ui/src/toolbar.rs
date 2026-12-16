//! ICC-CE FloatingToolbar 1:1 复刻
//!
//! 主条布局严格对照 ICC-CE `ToolbarRegistry::CreateDefaultLayout()`：
//!   cursor → pen → quickColorPalette → inkFreeze → clear
//!   → 组合组 [eraser, eraserByStrokes, select, shapeDraw, undo, redo, cursorWithDel]
//!   → separator → whiteboard → tools → fold(独立边框) → gesture(独立边框) → exit(独立边框, PPTOnly)
//!
//! 显隐规则对照 ICC-CE ToolbarRuleset：
//!   AlwaysShow 始终可见；AnnotationOnly 仅批注模式可见；PPTOnly 仅演示模式可见
//!   独立边框段（fold/gesture/exit）各为固定方形胶囊，不参与跨度补间。
//!
//! 动画：接入 `animation.rs` Timeline（400ms EaseOutBack，可打断倒放），
//! 内容段折叠/展开走 FLIP 过渡（位移 + 透明度共用同一时间轴）。

use gpui::{
    div, prelude::*, px, rgba, svg, Context, MouseButton,
};
use crate::canvas_view::{CanvasView, Tool};
use crate::icons::{icon, icon_filled};
use crate::theme::{Theme, PALETTE};
use fink_platform::WindowMode;

/// 工具栏弹出面板类型
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    /// 笔型面板：笔迹预览 + 笔型列表 + 粗细 + 调色盘
    Pen,
    /// 快速调色盘：直接点选颜色（对应 ICC-CE builtin.quickColorPalette）
    QuickColor,
    /// 几何形状面板
    Shapes,
    /// 更多工具面板
    More,
}

/// 显隐规则（对照 ICC-CE ToolbarRuleset）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HidingRule {
    /// 始终显示（对应 AlwaysShow）
    AlwaysShow,
    /// 仅批注模式显示（对应 AnnotationOnly，非选择/光标工具时）
    AnnotationOnly,
    /// 仅演示/白板模式显示（对应 PPTOnly，PPT 联动放映中可见）
    PPTOnly,
}

/// 是否处于批注模式：非选择/光标工具，且窗口处于 Overlay 形态
fn is_annotating(view: &CanvasView) -> bool {
    !matches!(view.tool, Tool::Select | Tool::Cursor)
        && view.window_mode == WindowMode::Overlay
}

/// 是否处于 PPT/演示模式（与运行中的 PowerPoint/WPS 联动时有幻灯片在放映）
fn is_ppt_mode(view: &CanvasView) -> bool {
    view.ppt_active
}

/// 按按钮规则判断是否应可见
fn rule_visible(rule: HidingRule, view: &CanvasView) -> bool {
    match rule {
        HidingRule::AlwaysShow => true,
        HidingRule::AnnotationOnly => is_annotating(view),
        HidingRule::PPTOnly => is_ppt_mode(view),
    }
}

pub struct ToolbarState {
    pub panel: Option<Panel>,
}
impl ToolbarState {
    pub fn new() -> Self { Self { panel: None } }
}

fn ink(active: bool, dark: bool) -> u32 {
    if active { 0x0c_7a6b } else if dark { 0xc9d1dc } else { 0x2b3440 }
}

/// 主条按钮：上方图标 + 下方中文标签
fn btn(
    id: &str, ico: &str, label: &str, active: bool, disabled: bool,
    rule: HidingRule,
    view: &CanvasView, cx: &mut Context<CanvasView>,
    action: impl Fn(&mut CanvasView, &mut Context<CanvasView>) + 'static + Clone,
) -> gpui::AnyElement {
    // 显隐规则过滤：不可见则不渲染（占位空元素，保持布局稳定）
    if !rule_visible(rule, view) {
        return div().into_any_element();
    }

    let dark = view.dark_mode;
    let fg = if disabled { 0xb8c0cb } else { ink(active, dark) };
    // 以 _f 结尾的图标用实心填充（参考 Inkeys 粗体工具栏）
    let data = if ico.ends_with("_f") { icon_filled(ico, fg) } else { icon(ico, fg) };
    let red = matches!(id, "clear");
    div()
        .id(id.to_string())
        .w(px(50.)).h(px(52.))
        .flex().flex_col().items_center().justify_center().gap(px(2.))
        .rounded(px(9.))
        .bg(if active { rgba(0xd6_f0ea_ff) } else { rgba(0x00_000000) })
        .hover(|el| el.bg(if active { rgba(0xd6_f0ea_ff) } else { Theme::selected_tool_bg(dark) }))
        .child(svg().data(&data).w(px(18.)).h(px(18.)).text_color(gpui::rgb(if red { 0xc0_392b } else { fg })).flex_none())
        .child(div().text_size(px(11.)).line_height(px(13.))
            .text_color(if active { rgba(0x0c_7a6b_ff) } else if red { gpui::rgb(0xc0_392b) } else { Theme::muted(dark) })
            .child(label.to_string()))
        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _ev, _w, cx| {
            if !disabled { action(this, cx) }
        }))
        .into_any_element()
}

/// 分隔线（对照 ICC-CE builtin.separator）
fn sep(dark: bool) -> gpui::AnyElement {
    div().w(px(1.)).h(px(28.)).mx(px(3.)).bg(Theme::toolbar_border(dark)).flex_none().into_any_element()
}

/// 独立边框段按钮（对照 ICC-CE ShowSeparateBorder=true，固定方形胶囊 58×58）
fn separate_btn(
    id: &str, ico: &str, label: &str, active: bool, rule: HidingRule,
    view: &CanvasView, cx: &mut Context<CanvasView>,
    action: impl Fn(&mut CanvasView, &mut Context<CanvasView>) + 'static + Clone,
) -> gpui::AnyElement {
    if !rule_visible(rule, view) {
        return div().into_any_element();
    }

    let dark = view.dark_mode;
    let fg = ink(active, dark);
    let red = matches!(id, "exit");
    let data = if ico.ends_with("_f") { icon_filled(ico, fg) } else { icon(ico, fg) };
    div()
        .id(id.to_string())
        .w(px(58.)).h(px(58.))
        .mx(px(2.))
        .flex().flex_col().items_center().justify_center().gap(px(2.))
        .rounded(px(8.))
        .border_2().border_color(Theme::toolbar_border(dark))
        .bg(if active { rgba(0xd6_f0ea_ff) } else { Theme::toolbar_bg(dark) })
        .hover(|el| el.bg(if active { rgba(0xd6_f0ea_ff) } else { Theme::selected_tool_bg(dark) }))
        .child(svg().data(&data).w(px(20.)).h(px(20.)).text_color(gpui::rgb(if red { 0xc0_392b } else { fg })).flex_none())
        .child(div().text_size(px(10.)).line_height(px(12.))
            .text_color(if active { rgba(0x0c_7a6b_ff) } else if red { gpui::rgb(0xc0_392b) } else { Theme::muted(dark) })
            .child(label.to_string()))
        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _ev, _w, cx| {
            action(this, cx)
        }))
        .into_any_element()
}

/// 笔迹曲线预览（用 SVG path 模拟 Inkeys 顶部的流畅曲线）
fn stroke_preview(dark: bool) -> gpui::AnyElement {
    let c = if dark { 0xe8edf3 } else { 0x2b3440 };
    let bytes = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 300 46\" width=\"300\" height=\"46\" fill=\"none\" stroke=\"#{:06x}\" stroke-width=\"3\" stroke-linecap=\"round\"><path d=\"M4 30 C 40 4, 70 6, 105 24 S 175 42, 210 18 S 265 6, 296 22\"/></svg>",
        c & 0xff_ffff
    ).into_bytes();
    let data: std::sync::Arc<[u8]> = bytes.into();
    let brush = icon_filled("preview_brush_f", 0xd9_3b2f);
    let brush: std::sync::Arc<[u8]> = brush.into();
    div().w_full().flex().items_center()
        .child(svg().data(&data).w(px(280.)).h(px(46.))
            .text_color(gpui::rgb(if dark { 0xe8edf3 } else { 0x2b3440 })))
        .child(svg().data(&brush).w(px(28.)).h(px(28.)).text_color(gpui::rgb(0xd9_3b2f)))
        .into_any_element()
}

/// 快速调色盘面板：色球网格（对应 ICC-CE builtin.quickColorPalette）
fn quick_color_panel(dark: bool, view: &CanvasView, cx: &mut Context<CanvasView>) -> gpui::AnyElement {
    let mut colors = div().flex().flex_wrap().gap(px(6.));
    for (i, color) in PALETTE.iter().enumerate() {
        let c = *color;
        let (r, g, b, a) = fink_render::unpack_color(c);
        colors = colors.child(div().id(format!("qc-{}", i)).w(px(30.)).h(px(30.)).rounded(px(6.))
            .bg(gpui::Rgba { r, g, b, a })
            .border_2().border_color(if view.color == c { Theme::accent(dark) } else { rgba(0x00_000000) })
            .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| v.set_color(c, cx))));
    }
    div().w(px(200.)).flex().flex_col().items_start().gap(px(8.))
        .child(div().text_size(px(11.)).text_color(Theme::muted(dark)).child("快速调色"))
        .child(colors)
        .into_any_element()
}

/// 面板外壳（左上方浮层，白底圆角 + 阴影 + 细边框）
fn panel_shell(dark: bool, inner: gpui::AnyElement) -> gpui::AnyElement {
    div()
        .w(px(470.))
        .p(px(14.))
        .bg(Theme::toolbar_bg(dark))
        .border_1().border_color(Theme::toolbar_border(dark))
        .rounded(px(12.))
        .child(inner)
        .into_any_element()
}

/// 渲染工具栏（主条 + 左上方弹出面板）
pub fn render_toolbar(
    view: &CanvasView, cx: &mut Context<CanvasView>, state: &ToolbarState,
) -> gpui::AnyElement {
    let dark = view.dark_mode;
    let mut stack = div().flex().flex_col().items_start().gap(px(8.));

    // ---- 弹出面板（浮在主条上方偏左）----
    match state.panel {
        Some(Panel::Pen) => {
            let mut col = div().flex().flex_col().items_start().gap(px(8.)).w(px(430.));
            col = col.child(stroke_preview(dark));

            let mut pens = div().flex().items_center().gap(px(4.));
            let pen_types: [(Tool, &str, &str); 4] = [
                (Tool::Brush, "brush", "软笔"), (Tool::Laser, "laser", "激光"),
                (Tool::Highlighter, "marker", "荧光"), (Tool::Pen, "pen", "硬笔"),
            ];
            for (t, ico, label) in pen_types {
                let active = view.tool == t;
                let pdata = icon(ico, ink(active, dark));
                pens = pens.child(div().id(format!("pt-{:?}", t)).h(px(38.)).w(px(62.))
                    .flex().flex_col().items_center().justify_center().gap(px(2.))
                    .rounded(px(6.)).bg(if active { rgba(0xd6_f0ea_ff) } else { rgba(0x00_000000) })
                    .child(svg().data(&pdata).w(px(16.)).h(px(16.)).text_color(gpui::rgb(ink(active, dark))))
                    .child(div().text_size(px(10.)).text_color(Theme::ink(dark)).child(label))
                    .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| v.set_tool(t, cx))));
            }
            col = col.child(div().flex().items_center().gap(px(6.))
                .child(div().text_size(px(11.)).text_color(Theme::muted(dark)).child("笔型"))
                .child(pens));

            let mut sizes = div().flex().items_center().gap(px(9.));
            for (i, r) in [2.0f32, 3.0, 4.5, 6.0, 8.0].iter().enumerate() {
                let active = (view.width as i32) == (i as i32 + 2);
                sizes = sizes.child(div().id(format!("sz-{}", i))
                    .w(px(*r * 2.5)).h(px(*r * 2.5)).rounded(px(*r * 1.25))
                    .bg(if active { Theme::accent(dark) } else { Theme::muted(dark) })
                    .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| v.set_width(i as f32 + 2.0, cx))));
            }
            col = col.child(div().flex().items_center().gap(px(6.))
                .child(div().text_size(px(11.)).text_color(Theme::muted(dark)).child("大小"))
                .child(sizes));

            let mut colors = div().flex().items_center().gap(px(5.));
            for (i, color) in PALETTE.iter().enumerate() {
                let c = *color;
                let (r, g, b, a) = fink_render::unpack_color(c);
                colors = colors.child(div().id(format!("pc-{}", i)).w(px(26.)).h(px(26.)).rounded(px(5.))
                    .bg(gpui::Rgba { r, g, b, a })
                    .border_2().border_color(if view.color == c { Theme::accent(dark) } else { rgba(0x00_000000) })
                    .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| v.set_color(c, cx))));
            }
            col = col.child(div().flex().items_center().gap(px(6.))
                .child(div().text_size(px(11.)).text_color(Theme::muted(dark)).child("颜色"))
                .child(colors));
            stack = stack.child(panel_shell(dark, col.into_any_element()));
        }
        Some(Panel::QuickColor) => {
            stack = stack.child(panel_shell(dark, quick_color_panel(dark, view, cx)));
        }
        Some(Panel::Shapes) => {
            let mut grid = div().flex().flex_wrap().gap(px(4.)).w(px(400.));
            let shapes: [(Tool, &str, &str); 8] = [
                (Tool::Line, "line", "直线"), (Tool::Arrow, "arrow", "箭头"),
                (Tool::Dashed, "dashed", "虚线"), (Tool::Parallel, "parallel", "平行"),
                (Tool::Rectangle, "rect", "矩形"), (Tool::Circle, "circle", "正圆"),
                (Tool::Ellipse, "ellipse", "椭圆"), (Tool::Axis2D, "axis", "坐标"),
            ];
            for (t, ico, label) in shapes {
                let active = view.tool == t;
                grid = grid.child(btn(&format!("sh-{:?}", t), ico, label, active, false, HidingRule::AlwaysShow, view, cx,
                    move |v, cx| v.set_tool(t, cx)));
            }
            stack = stack.child(panel_shell(dark, grid.into_any_element()));
        }
        Some(Panel::More) => {
            let mut grid = div().flex().flex_wrap().gap(px(4.)).w(px(470.));
            grid = grid
                .child(btn("undo", "undo_f", "撤回", false, false, HidingRule::AlwaysShow, view, cx, |v, cx| v.undo(cx)))
                .child(btn("redo", "redo_f", "重做", false, false, HidingRule::AlwaysShow, view, cx, |v, cx| v.redo(cx)))
                .child(btn("save", "save", "保存", false, false, HidingRule::AlwaysShow, view, cx, |v, cx| v.save_document(cx)))
                .child(btn("open", "open", "打开", false, false, HidingRule::AlwaysShow, view, cx, |v, cx| v.open_document(cx)))
                .child(btn("play", "play", "回放", false, false, HidingRule::AlwaysShow, view, cx, |v, cx| v.start_playback(cx)))
                .child(btn("timer", "timer", "计时", false, false, HidingRule::AlwaysShow, view, cx, |v, cx| v.start_countdown(cx)))
                .child(btn("dice", "dice", "点名", false, false, HidingRule::AlwaysShow, view, cx, |v, cx| v.pick_name(cx)))
                .child(btn("camera", "camera", "截图", false, false, HidingRule::AlwaysShow, view, cx, |v, cx| v.take_screenshot(cx)))
                .child(btn("update", "update", "更新", false, false, HidingRule::AlwaysShow, view, cx, |v, cx| v.check_update(cx)))
                .child(btn("exit", "exit", "退出", false, false, HidingRule::PPTOnly, view, cx, |v, cx| v.exit_app(cx)));
            stack = stack.child(panel_shell(dark, grid.into_any_element()));
        }
        None => {}
    }

    // ---- 主条：左侧独立笔预览框 + 按钮按 ICC-CE 顺序排列 ----
    let preview_color = 0xd9_3b2f;
    let preview_data: std::sync::Arc<[u8]> = icon_filled("preview_brush_f", preview_color).into();
    let preview = div().w(px(56.)).h(px(52.)).mr(px(8.))
        .flex().items_center().justify_center().rounded(px(10.))
        .border_1().border_color(Theme::toolbar_border(dark))
        .bg(if dark { rgba(0x33_ffffff) } else { rgba(0xf2_f4f7_ff) })
        .child(svg().data(&preview_data).w(px(30.)).h(px(30.)).text_color(gpui::rgb(preview_color)));

    let pen_tool = matches!(view.tool, Tool::Pen | Tool::Brush | Tool::Highlighter | Tool::Laser);
    let is_shape = view.tool.is_shape();

    // 内容段（无独立边框）：cursor → pen → quickColorPalette → inkFreeze → clear → [组合组]
    let mut main = div().flex().items_center().px(px(5.)).py(px(3.))
        .bg(Theme::toolbar_bg(dark))
        .border_1().border_color(Theme::toolbar_border(dark))
        .rounded(px(12.));

    main = main
        // builtin.cursor：光标，AlwaysShow
        .child(btn("cursor", "cursor_f", "光标", view.tool == Tool::Cursor, false, HidingRule::AlwaysShow, view, cx,
            |v, cx| v.set_tool(Tool::Cursor, cx)))
        // builtin.pen：软笔，AlwaysShow
        .child(btn("pen", "brush_f", "软笔", pen_tool, false, HidingRule::AlwaysShow, view, cx,
            |v, cx| v.toggle_panel(Panel::Pen, cx)))
        // builtin.quickColorPalette：快速调色盘，AnnotationOnly
        .child(btn("quickColorPalette", "color", "调色", false, false, HidingRule::AnnotationOnly, view, cx,
            |v, cx| v.toggle_panel(Panel::QuickColor, cx)))
        // builtin.inkFreeze：定格，AlwaysShow
        .child(btn("inkFreeze", "freeze_f", "定格", view.frozen, false, HidingRule::AlwaysShow, view, cx, |v, cx| v.toggle_freeze(cx)))
        // builtin.clear：清空，AlwaysShow，红色强调
        .child(btn("clear", "clear_f", "清空", false, false, HidingRule::AlwaysShow, view, cx, |v, cx| v.clear(cx)))
        // ---- 组合组（AnnotationOnly）：eraser, eraserByStrokes, select, shapeDraw, undo, redo, cursorWithDel ----
        .child(btn("eraser", "eraser_f", "擦除", view.tool == Tool::Eraser, false, HidingRule::AnnotationOnly, view, cx,
            |v, cx| v.set_tool(Tool::Eraser, cx)))
        .child(btn("eraserByStrokes", "eraserByStrokes", "笔画擦", false, false, HidingRule::AnnotationOnly, view, cx,
            |v, cx| { v.erase_mode = if v.erase_mode == crate::canvas_view::EraseMode::Point { crate::canvas_view::EraseMode::Stroke } else { crate::canvas_view::EraseMode::Point }; v.set_tool(Tool::Eraser, cx); }))
        .child(btn("select", "mouse_f", "选择", view.tool == Tool::Select, false, HidingRule::AnnotationOnly, view, cx,
            |v, cx| v.set_tool(Tool::Select, cx)))
        .child(btn("shapeDraw", "shape_f", "几何", is_shape, false, HidingRule::AnnotationOnly, view, cx,
            |v, cx| v.toggle_panel(Panel::Shapes, cx)))
        .child(btn("undo", "undo_f", "撤回", false, false, HidingRule::AnnotationOnly, view, cx, |v, cx| v.undo(cx)))
        .child(btn("redo", "redo_f", "重做", false, false, HidingRule::AnnotationOnly, view, cx, |v, cx| v.redo(cx)))
        .child(btn("cursorWithDel", "cursor", "清除+鼠标", false, false, HidingRule::AnnotationOnly, view, cx,
            |v, cx| { v.set_tool(Tool::Cursor, cx); v.annotating = false; fink_platform::set_annotation_active_addr(v.hwnd, false); }));

    // 分隔线（builtin.separator，AlwaysShow）
    main = main.child(sep(dark));

    // whiteboard → tools（AlwaysShow，仍在内容段）
    main = main
        .child(btn("whiteboard", "board_f", if view.window_mode == WindowMode::Board { "退出白板" } else { "白板" }, view.window_mode == WindowMode::Board, false, HidingRule::AlwaysShow, view, cx,
            |v, cx| {
                if v.window_mode == WindowMode::Board {
                    v.switch_mode(fink_platform::WindowMode::FloatingBar, cx);
                } else {
                    v.switch_mode(fink_platform::WindowMode::Board, cx);
                }
            }))
        .child(btn("tools", "more_f", "更多", state.panel == Some(Panel::More), false, HidingRule::AlwaysShow, view, cx,
            |v, cx| v.toggle_panel(Panel::More, cx)));

    // 独立边框段（各自方形胶囊，不与内容段共享边框）：fold → gesture → exit
    let mut separate = div().flex().items_center().gap(px(4.));
    separate = separate
        .child(separate_btn("fold", "fold_f", "折叠", view.toolbar_collapsed, HidingRule::AlwaysShow, view, cx, |v, cx| v.toggle_collapsed(cx)))
        .child(separate_btn("gesture", "gesture_f", "手势", false, HidingRule::AnnotationOnly, view, cx, |v, cx| v.toggle_gesture(cx)))
        .child(separate_btn("exit", "exit_f", "退出", false, HidingRule::PPTOnly, view, cx, |v, cx| v.exit_app(cx)));

    // FLIP 动画：内容段（preview + main）随折叠动画缩放/淡出到 0，
    // 独立边框段（fold/gesture/exit）始终可见，不参与缩放。
    let anim = view.toolbar_eased();
    let content_opacity = if view.toolbar_collapsed {
        (1.0 - anim.opacity) as f32
    } else {
        anim.opacity as f32
    };
    // 位移补间：内容段宽度随 EaseOutBack 曲线缩放，独立边框段不参与
    let content_scale = if view.toolbar_collapsed {
        (1.0 - anim.value) as f32
    } else {
        anim.value as f32
    };

    let content = div()
        .flex().items_center().gap(px(0.))
        .opacity(content_opacity)
        // 位移补间：宽度按 EaseOutBack 曲线缩放（模拟 ICC-CE 跨度补间）
        .w(px(300.0 * content_scale.max(0.1)))
        .child(preview)
        .child(main);

    let row = div().flex().items_center().gap(px(0.))
        .child(content)
        .child(separate);

    // FLIP 动画：面板展开/收起时的过渡
    let panel_el = match state.panel {
        Some(_) => {
            div()
                .opacity(anim.opacity as f32)
                .child(stack)
        }
        None => {
            stack
        }
    };

    div().flex().flex_col().items_center().justify_end().size_full().pb(px(20.))
        .child(div().flex().justify_center().child(row))
        .child(panel_el)
        .into_any_element()
}
