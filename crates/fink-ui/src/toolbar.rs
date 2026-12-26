//! ICC-CE FloatingToolbar 1:1 复刻
//!
//! 主条布局严格对照 ICC-CE `ToolbarRegistry::CreateDefaultLayout()`：
//! FloatingToolbar（悬浮栏，底部居中）：
//!   cursor → pen → select → roaming → eraser → eraserByStrokes → shapeDraw →
//!   quickColorPalette → clear → undo → redo → cursorWithDel → inkFreeze →
//!   insertImage → save → open → replay → screenshot → timer → rand → single →
//!   manual → whiteboard → videoBooth → miniWhiteboard → tools → settings →
//!   fold → gesture → exit
//! BoardToolbar（白板栏）：
//!   select → pen → roaming → eraser → eraserByStrokes → shape → undo → redo →
//!   clear → insertImage → save → open → replay → screenshot → timer → rand →
//!   single → manual → prevPage → pageInfo → nextPage → addNewPage →
//!   backgroundColor → videoBooth → tools → miniWhiteboard → settings → gesture → exit
//!
//! 显隐规则对照 ICC-CE ToolbarRuleset：
//!   AlwaysShow 始终可见；AnnotationOnly 仅批注模式可见；PPTOnly 仅演示模式可见
//!   独立边框段（fold/gesture/exit）各为固定方形胶囊，不参与跨度补间。
//!
//! 动画：接入 `animation.rs` Timeline（400ms EaseOutBack，可打断倒放），
//! 内容段折叠/展开走 FLIP 过渡（位移 + 透明度共用同一时间轴）。
//! 按压使用 Spring（0.94~0.97 缩放回弹），接入 CanvasView.press_springs / press_position。

use gpui::{
    div, prelude::*, px, rgba, svg, Context, MouseButton,
};
use crate::animation::{GlowPulse, Timeline};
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
    /// 倒计时面板（ICC-CE CountdownTimerWindow）
    Countdown,
    /// 点名面板（ICC-CE RandWindow）
    Rand,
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

/// 是否按按钮规则判断可见
fn rule_visible(rule: HidingRule, view: &CanvasView) -> bool {
    match rule {
        HidingRule::AlwaysShow => true,
        HidingRule::AnnotationOnly => is_annotating(view),
        HidingRule::PPTOnly => is_ppt_mode(view),
    }
}

/// 工具栏状态（弹出面板）
pub struct ToolbarState {
    pub panel: Option<Panel>,
}
impl ToolbarState {
    pub fn new() -> Self { Self { panel: None } }
}

/// 主条按钮规范（对照 ICC-CE ToolbarItem / SharedToolbarComponents）
struct ToolbarItem {
    id: &'static str,
    ico: &'static str,
    label: &'static str,
    rule: HidingRule,
    /// 是否为独立边框段（fold/gesture/exit 等固定方形胶囊，不参与跨度补间）
    separate: bool,
    /// 红色强调样式（清空、退出）
    red: bool,
}

/// 是否处于“笔”工具族（软笔/硬笔/荧光/激光）
fn is_pen_tool(view: &CanvasView) -> bool {
    matches!(
        view.tool,
        Tool::Pen | Tool::Brush | Tool::Highlighter | Tool::Laser
    )
}

/// 是否处于几何工具
fn is_shape_tool(view: &CanvasView) -> bool {
    view.tool.is_shape()
}

/// FloatingToolbar 按钮列表（1:1 ICC-CE LibraryOrder，含独立边框段）
fn floating_items() -> Vec<ToolbarItem> {
    vec![
        // 内容段：鼠标 → 笔 → 选择 → 漫游 → 橡皮 → 笔画擦 → 图形 → 快速调色 → 清空
        ToolbarItem { id: "cursor",       ico: "cursor_f", label: "光标",    rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "pen",          ico: "brush_f",  label: "软笔",    rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "select",       ico: "mouse_f",  label: "选择",    rule: HidingRule::AnnotationOnly, separate: false, red: false },
        ToolbarItem { id: "roaming",      ico: "gesture",  label: "漫游",    rule: HidingRule::AnnotationOnly, separate: false, red: false },
        ToolbarItem { id: "eraser",       ico: "eraser_f", label: "橡皮",    rule: HidingRule::AnnotationOnly, separate: false, red: false },
        ToolbarItem { id: "eraserByStrokes", ico: "eraserByStrokes", label: "笔画擦", rule: HidingRule::AnnotationOnly, separate: false, red: false },
        ToolbarItem { id: "shapeDraw",    ico: "shape_f",  label: "图形",    rule: HidingRule::AnnotationOnly, separate: false, red: false },
        ToolbarItem { id: "quickColorPalette", ico: "color", label: "调色", rule: HidingRule::AnnotationOnly, separate: false, red: false },
        ToolbarItem { id: "clear",        ico: "clear_f",  label: "清空",    rule: HidingRule::AlwaysShow, separate: false, red: true },
        // 组合组：撤销 → 重做 → 光标带删除 → 墨迹冻结
        ToolbarItem { id: "undo",         ico: "undo_f",   label: "撤回",    rule: HidingRule::AnnotationOnly, separate: false, red: false },
        ToolbarItem { id: "redo",         ico: "redo_f",   label: "重做",    rule: HidingRule::AnnotationOnly, separate: false, red: false },
        ToolbarItem { id: "cursorWithDel",ico: "cursor",   label: "清除+鼠标",rule: HidingRule::AnnotationOnly, separate: false, red: false },
        ToolbarItem { id: "inkFreeze",    ico: "freeze_f", label: "定格",    rule: HidingRule::AlwaysShow, separate: false, red: false },
        // 插入图片 → 保存 → 打开 → 回放 → 截图 → 倒计时 → 随机抽选 → 单人抽选 → 说明书
        ToolbarItem { id: "insertImage",  ico: "image",    label: "插入图片",rule: HidingRule::AnnotationOnly, separate: false, red: false },
        ToolbarItem { id: "save",         ico: "save",     label: "保存",    rule: HidingRule::AnnotationOnly, separate: false, red: false },
        ToolbarItem { id: "open",         ico: "open",     label: "打开",    rule: HidingRule::AnnotationOnly, separate: false, red: false },
        ToolbarItem { id: "replay",       ico: "play",     label: "回放",    rule: HidingRule::AnnotationOnly, separate: false, red: false },
        ToolbarItem { id: "screenshot",   ico: "camera",   label: "截图",    rule: HidingRule::AnnotationOnly, separate: false, red: false },
        ToolbarItem { id: "timer",        ico: "timer",    label: "倒计时",  rule: HidingRule::AnnotationOnly, separate: false, red: false },
        ToolbarItem { id: "rand",         ico: "dice",     label: "随机抽选",rule: HidingRule::AnnotationOnly, separate: false, red: false },
        ToolbarItem { id: "single",       ico: "dice",     label: "单人抽选",rule: HidingRule::AnnotationOnly, separate: false, red: false },
        ToolbarItem { id: "manual",       ico: "more_f",   label: "说明书",  rule: HidingRule::AnnotationOnly, separate: false, red: false },
        // 白板 → 视频展台 → 迷你白板 → 工具 → 设置
        ToolbarItem { id: "whiteboard",   ico: "board_f",  label: "白板",    rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "videoBooth",   ico: "camera",   label: "视频展台",rule: HidingRule::AnnotationOnly, separate: false, red: false },
        ToolbarItem { id: "miniWhiteboard",ico: "board_f", label: "迷你白板",rule: HidingRule::AnnotationOnly, separate: false, red: false },
        ToolbarItem { id: "tools",        ico: "more_f",   label: "更多",    rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "settings",     ico: "settings", label: "设置",    rule: HidingRule::AlwaysShow, separate: false, red: false },
        // 独立边框段：fold → gesture → exit（固定方形胶囊，不参与跨度补间）
        ToolbarItem { id: "fold",         ico: "fold_f",   label: "折叠",    rule: HidingRule::AlwaysShow, separate: true,  red: false },
        ToolbarItem { id: "gesture",      ico: "gesture_f",label: "手势",    rule: HidingRule::AnnotationOnly, separate: true,  red: false },
        ToolbarItem { id: "exit",         ico: "exit_f",   label: "退出",    rule: HidingRule::PPTOnly,      separate: true,  red: true },
    ]
}

/// BoardToolbar 按钮列表（1:1 ICC-CE LibraryOrder）
fn board_items() -> Vec<ToolbarItem> {
    vec![
        ToolbarItem { id: "select",        ico: "mouse_f",  label: "选择",     rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "pen",           ico: "brush_f",  label: "软笔",      rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "roaming",       ico: "gesture",  label: "漫游",      rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "eraser",        ico: "eraser_f", label: "橡皮",      rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "eraserByStrokes", ico: "eraserByStrokes", label: "笔画擦", rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "shape",         ico: "shape_f",  label: "图形",      rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "undo",          ico: "undo_f",   label: "撤回",      rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "redo",          ico: "redo_f",   label: "重做",      rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "clear",         ico: "clear_f",  label: "清空",      rule: HidingRule::AlwaysShow, separate: false, red: true },
        ToolbarItem { id: "insertImage",   ico: "image",    label: "插入图片",  rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "save",          ico: "save",     label: "保存",      rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "open",          ico: "open",     label: "打开",      rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "replay",        ico: "play",     label: "回放",      rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "screenshot",    ico: "camera",   label: "截图",      rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "timer",         ico: "timer",    label: "倒计时",    rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "rand",          ico: "dice",     label: "随机抽选",  rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "single",        ico: "dice",     label: "单人抽选",  rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "manual",        ico: "more_f",   label: "说明书",    rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "prevPage",      ico: "chevron_left", label: "上一页", rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "pageInfo",      ico: "more_f",   label: "页码",      rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "nextPage",      ico: "chevron_right", label: "下一页",rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "addNewPage",    ico: "addpage",  label: "新建页",    rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "backgroundColor", ico: "color",  label: "背景色",    rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "videoBooth",    ico: "camera",   label: "视频展台",  rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "tools",         ico: "more_f",   label: "工具",      rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "miniWhiteboard",ico: "board_f",  label: "迷你白板",  rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "settings",      ico: "settings", label: "设置",      rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "gesture",       ico: "gesture_f",label: "手势",      rule: HidingRule::AlwaysShow, separate: false, red: false },
        ToolbarItem { id: "exit",          ico: "exit_f",   label: "退出",      rule: HidingRule::AlwaysShow, separate: false, red: true },
    ]
}

/// 按钮按压缩放范围（Inkeys 按压缩放 0.94~0.97）
const PRESS_SCALE_MIN: f32 = 0.94;
const PRESS_SCALE_MAX: f32 = 1.00;

/// 主条按钮：上方图标 + 下方中文标签（内容段，50×52）
fn main_btn(
    id: &'static str,
    ico: &'static str,
    label: &'static str,
    active: bool,
    disabled: bool,
    rule: HidingRule,
    red: bool,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
    action: impl Fn(&mut CanvasView, &mut Context<CanvasView>) + 'static + Clone,
) -> gpui::AnyElement {
    if !rule_visible(rule, view) {
        return div().into_any_element();
    }

    let dark = view.dark_mode;
    let fg = if disabled { 0xb8c0cb } else { ink(active, dark) };
    let data = if ico.ends_with("_f") { icon_filled(ico, fg) } else { icon(ico, fg) };
    let press_pos = view.press_position(id);
    let scale = 1.0 - (1.0 - PRESS_SCALE_MIN) * press_pos; // 1.0 -> 0.94
    let btn_w = px(50.0 * scale);
    let btn_h = px(52.0 * scale);
    let icon_w = px(18.0 * scale);
    let icon_h = px(18.0 * scale);
    // 按压瞬间叠加光影高亮（Inkeys「按压流转的动态光影」）
    let base_bg = if active { 0xd6_f0ea_ff } else { 0x00_00_00_00 };
    let press_bg = press_bg_color(base_bg, view.press_feedback(id), dark);
    // 选中态 GlowPulse 呼吸光影
    let glow = if active {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64() * 1000.0)
            .unwrap_or(0.0);
        let g = GlowPulse::value(now, 2400.0);
        let base = rgba(0xd6_f0ea_ff);
        let target = rgba(0xb2_e8e2_ff);
        gpui::Rgba {
            r: base.r + (target.r - base.r) * g as f32,
            g: base.g + (target.g - base.g) * g as f32,
            b: base.b + (target.b - base.b) * g as f32,
            a: base.a,
        }
    } else {
        press_bg
    };
    div()
        .id(id)
        .w(btn_w).h(btn_h)
        .flex().flex_col().items_center().justify_center().gap(px(2.))
        .rounded(px(9.))
        .bg(glow)
        .hover(|el| el.bg(if active { rgba(0xd6_f0ea_ff) } else { Theme::selected_tool_bg(dark) }))
        .child(svg().data(&data).w(icon_w).h(icon_h)
            .text_color(gpui::rgb(if red { 0xc0_392b } else { fg })).flex_none())
        .child(div().text_size(px(11.)).line_height(px(13.))
            .text_color(if active { rgba(0x0c_7a6b_ff) } else if red { gpui::rgb(0xc0_392b) } else { Theme::muted(dark) })
            .child(label))
        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _ev, _w, cx| {
            if !disabled { this.mark_press(id); action(this, cx) }
        }))
        .into_any_element()
}

/// 独立边框段按钮（固定方形胶囊 58×58，不参与跨度补间）
fn separate_btn(
    id: &'static str,
    ico: &'static str,
    label: &'static str,
    active: bool,
    rule: HidingRule,
    red: bool,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
    action: impl Fn(&mut CanvasView, &mut Context<CanvasView>) + 'static + Clone,
) -> gpui::AnyElement {
    if !rule_visible(rule, view) {
        return div().into_any_element();
    }

    let dark = view.dark_mode;
    let fg = ink(active, dark);
    let data = if ico.ends_with("_f") { icon_filled(ico, fg) } else { icon(ico, fg) };
    let press_pos = view.press_position(id);
    let scale = 1.0 - (1.0 - PRESS_SCALE_MIN) * press_pos;
    let btn_w = px(58.0 * scale);
    let btn_h = px(58.0 * scale);
    let icon_w = px(20.0 * scale);
    let icon_h = px(20.0 * scale);
    let base = if active { 0xd6_f0ea_ff } else { 0xf5f7faff };
    let press_bg = press_bg_color(base, view.press_feedback(id), dark);
    // 选中态 GlowPulse 呼吸光影
    let glow = if active {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64() * 1000.0)
            .unwrap_or(0.0);
        let g = GlowPulse::value(now, 2400.0);
        let base = rgba(0xd6_f0ea_ff);
        let target = rgba(0xb2_e8e2_ff);
        gpui::Rgba {
            r: base.r + (target.r - base.r) * g as f32,
            g: base.g + (target.g - base.g) * g as f32,
            b: base.b + (target.b - base.b) * g as f32,
            a: base.a,
        }
    } else {
        press_bg
    };
    div()
        .id(id)
        .w(btn_w).h(btn_h)
        .mx(px(2.))
        .flex().flex_col().items_center().justify_center().gap(px(2.))
        .rounded(px(8.))
        .border_2().border_color(Theme::toolbar_border(dark))
        .bg(glow)
        .hover(|el| el.bg(if active { rgba(0xd6_f0ea_ff) } else { Theme::selected_tool_bg(dark) }))
        .child(svg().data(&data).w(icon_w).h(icon_h)
            .text_color(gpui::rgb(if red { 0xc0_392b } else { fg })).flex_none())
        .child(div().text_size(px(10.)).line_height(px(12.))
            .text_color(if active { rgba(0x0c_7a6b_ff) } else if red { gpui::rgb(0xc0_392b) } else { Theme::muted(dark) })
            .child(label))
        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _ev, _w, cx| {
            this.mark_press(id);
            action(this, cx)
        }))
        .into_any_element()
}

/// 分隔线（对照 ICC-CE builtin.separator）
fn sep(dark: bool) -> gpui::AnyElement {
    div().w(px(1.)).h(px(28.)).mx(px(3.)).bg(Theme::toolbar_border(dark)).flex_none().into_any_element()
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

/// 按钮按压光影高亮色（inkeys「随交互流转的动态光影」）：
/// 按 strength 把 base 色朝白色（深色主题）/朱砂（浅色主题）插值。
fn press_bg_color(base: u32, strength: f32, dark: bool) -> gpui::Rgba {
    if strength <= 0.0 {
        return gpui::rgba(base);
    }
    let (r, g, b, _a) = fink_render::unpack_color(base);
    let (tr, tg, tb) = if dark { (1.0, 1.0, 1.0) } else { (0.84, 0.30, 0.24) };
    let s = strength.clamp(0.0, 1.0);
    let c = |cur: f32, target: f32| -> u8 {
        (((cur * (1.0 - s) + target * s) * 255.0).round() as u8).min(255)
    };
    let (r8, g8, b8) = (c(r, tr), c(g, tg), c(b, tb));
    gpui::rgba(((r8 as u32) << 24) | ((g8 as u32) << 16) | ((b8 as u32) << 8) | 0xff)
}

/// 按钮动作分发：根据 item.id 调用 CanvasView 对应方法
fn run_item_action(
    id: &str,
    view: &mut CanvasView,
    cx: &mut Context<CanvasView>,
) {
    match id {
        "cursor" => view.set_tool(Tool::Cursor, cx),
        "pen" => view.toggle_panel(Panel::Pen, cx),
        "select" => view.set_tool(Tool::Select, cx),
        "roaming" => { view.status = "漫游：已开启（可拖动画布）".to_string(); cx.notify(); }
        "eraser" => view.set_tool(Tool::Eraser, cx),
        "eraserByStrokes" => {
            view.erase_mode = if view.erase_mode == crate::canvas_view::EraseMode::Point {
                crate::canvas_view::EraseMode::Stroke
            } else {
                crate::canvas_view::EraseMode::Point
            };
            view.set_tool(Tool::Eraser, cx);
        }
        "shapeDraw" => view.toggle_panel(Panel::Shapes, cx),
        "quickColorPalette" => view.toggle_panel(Panel::QuickColor, cx),
        "clear" => view.clear(cx),
        "undo" => view.undo(cx),
        "redo" => view.redo(cx),
        "cursorWithDel" => {
            view.set_tool(Tool::Cursor, cx);
            view.annotating = false;
            fink_platform::set_annotation_active_addr(view.hwnd, false);
        }
        "inkFreeze" => view.toggle_freeze(cx),
        "insertImage" => { view.status = "插入图片：请从本地选择图片".to_string(); cx.notify(); }
        "save" => view.save_document(cx),
        "open" => view.open_document(cx),
        "replay" => view.start_playback(cx),
        "screenshot" => view.take_screenshot(cx),
        "timer" => view.toggle_countdown_panel(cx),
        "rand" => view.toggle_rand_panel(cx),
        "single" => view.pick_name(cx),
        "manual" => { view.status = "说明书：已打开".to_string(); cx.notify(); }
        "whiteboard" => {
            if view.window_mode == WindowMode::Board {
                view.switch_mode(WindowMode::FloatingBar, cx);
            } else {
                view.switch_mode(WindowMode::Board, cx);
            }
        }
        "videoBooth" => view.toggle_exhibit(cx),
        "miniWhiteboard" => view.toggle_mini_whiteboard(cx),
        "tools" => view.toggle_panel(Panel::More, cx),
        "settings" => view.toggle_settings(cx),
        "fold" => view.toggle_collapsed(cx),
        "gesture" => view.toggle_gesture(cx),
        "exit" => view.exit_app(cx),
        // BoardToolbar 专用
        "prevPage" => view.prev_page(cx),
        "nextPage" => view.next_page(cx),
        "addNewPage" => view.add_page(cx),
        "backgroundColor" => {
            view.board_bg_mode = (view.board_bg_mode + 1) % 4;
            cx.notify();
        }
        _ => {}
    }
}

/// 主条按钮的 active 状态
fn item_active(id: &str, view: &CanvasView) -> bool {
    match id {
        "cursor" => view.tool == Tool::Cursor,
        "pen" => is_pen_tool(view),
        "select" => view.tool == Tool::Select,
        "eraser" => view.tool == Tool::Eraser,
        "shapeDraw" => is_shape_tool(view),
        "inkFreeze" => view.frozen,
        "whiteboard" => view.window_mode == WindowMode::Board,
        "fold" => view.toolbar_collapsed,
        "gesture" => view.gesture_enabled,
        _ => false,
    }
}

/// 渲染一条工具栏（主条 + 左上方弹出面板）
fn render_toolbar_bar(
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
    state: &ToolbarState,
    items: &[ToolbarItem],
) -> gpui::AnyElement {
    let dark = view.dark_mode;
    let mut stack = div().flex().flex_col().items_start().gap(px(8.));

    // ---- 弹出面板（浮在主条上方偏左）----
    let active_panel = if state.panel.is_some() { state.panel } else { view.last_panel };
    match active_panel {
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
                grid = grid.child(main_btn(
                    "", ico, label, active, false,
                    HidingRule::AlwaysShow, false,
                    view, cx, move |v, cx| v.set_tool(t, cx),
                ));
            }
            stack = stack.child(panel_shell(dark, grid.into_any_element()));
        }
        Some(Panel::More) => {
            let mut grid = div().flex().flex_wrap().gap(px(4.)).w(px(470.));
            grid = grid
                .child(main_btn("undo", "undo_f", "撤回", false, false, HidingRule::AlwaysShow, false, view, cx, |v, cx| v.undo(cx)))
                .child(main_btn("redo", "redo_f", "重做", false, false, HidingRule::AlwaysShow, false, view, cx, |v, cx| v.redo(cx)))
                .child(main_btn("save", "save", "保存", false, false, HidingRule::AlwaysShow, false, view, cx, |v, cx| v.save_document(cx)))
                .child(main_btn("open", "open", "打开", false, false, HidingRule::AlwaysShow, false, view, cx, |v, cx| v.open_document(cx)))
                .child(main_btn("replay", "play", "回放", false, false, HidingRule::AlwaysShow, false, view, cx, |v, cx| v.start_playback(cx)))
                .child(main_btn("timer", "timer", "计时", false, false, HidingRule::AlwaysShow, false, view, cx, |v, cx| v.toggle_countdown_panel(cx)))
                .child(main_btn("dice", "dice", "点名", false, false, HidingRule::AlwaysShow, false, view, cx, |v, cx| v.toggle_rand_panel(cx)))
                .child(main_btn("camera", "camera", "截图", false, false, HidingRule::AlwaysShow, false, view, cx, |v, cx| v.take_screenshot(cx)))
                .child(main_btn("palmErase", "eraser", "手掌擦", false, view.palm_erase_enabled, HidingRule::AlwaysShow, false, view, cx, |v, cx| v.toggle_palm_erase(cx)))
                .child(main_btn("clone", "copy", "克隆", false, false, HidingRule::AnnotationOnly, false, view, cx, |v, cx| v.clone_selection(cx)))
                .child(main_btn("update", "update", "更新", false, false, HidingRule::AlwaysShow, false, view, cx, |v, cx| v.check_update(cx)))
                .child(main_btn("exit", "exit", "退出", false, false, HidingRule::PPTOnly, true, view, cx, |v, cx| v.exit_app(cx)));
            stack = stack.child(panel_shell(dark, grid.into_any_element()));
        }
        Some(Panel::Countdown) => {
            stack = stack.child(panel_shell(dark, render_countdown_panel(view, cx, dark)));
        }
        Some(Panel::Rand) => {
            stack = stack.child(panel_shell(dark, render_rand_panel(view, cx, dark)));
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

    let mut content = div().flex().items_center().px(px(5.)).py(px(3.))
        .bg(Theme::toolbar_bg(dark))
        .border_1().border_color(Theme::toolbar_border(dark))
        .rounded(px(12.));

    // 分离独立边框段与内容段
    let (normal_items, separate_items): (Vec<&ToolbarItem>, Vec<&ToolbarItem>) =
        items.iter().partition(|it| !it.separate);

    for item in normal_items {
        let &ToolbarItem { id, ico, label, rule, red, .. } = item;
        content = content.child(main_btn(
            id,
            ico,
            label,
            item_active(id, view),
            false,
            rule,
            red,
            view,
            cx,
            move |v, cx| run_item_action(id, v, cx),
        ));
        // 相邻按钮之间不加分隔线，只在清空后加一条（对照 ICC-CE 分隔符位置）
        if item.id == "clear" {
            content = content.child(sep(dark));
        }
    }

    // 独立边框段（各自方形胶囊，不与内容段共享边框）
    let mut separate = div().flex().items_center().gap(px(4.));
    for item in separate_items {
        let &ToolbarItem { id, ico, label, rule, red, .. } = item;
        separate = separate.child(separate_btn(
            id,
            ico,
            label,
            item_active(id, view),
            rule,
            red,
            view,
            cx,
            move |v, cx| run_item_action(id, v, cx),
        ));
    }

    // FLIP 动画：内容段（preview + main）随折叠动画缩放/淡出到 0，
    // 独立边框段（fold/gesture/exit）始终可见，不参与缩放。
    let anim = view.toolbar_eased();
    let content_opacity = if view.toolbar_collapsed {
        (1.0 - anim.opacity) as f32
    } else {
        anim.opacity as f32
    };
    let content_scale = if view.toolbar_collapsed {
        (1.0 - anim.value) as f32
    } else {
        anim.value as f32
    };

    let content_el = div()
        .flex().items_center().gap(px(0.))
        .opacity(content_opacity)
        .w(px(300.0 * content_scale.max(0.1)))
        .child(preview)
        .child(content);

    let row = div().flex().items_center().gap(px(0.))
        .child(content_el)
        .child(separate);

    // inkeys 风格回弹：面板沿 EaseOutBack 时间轴从下方弹入，透明度走正弦曲线。
    let panel_eased = view.panel_eased();
    let panel_offset_px = ((1.0 - panel_eased.value) * 18.0) as f32;
    let panel_el = if active_panel.is_some() {
        div()
            .opacity(panel_eased.opacity as f32)
            .mt(px(panel_offset_px))
            .child(stack)
    } else {
        stack
    };

    div().flex().flex_col().items_center().justify_end().size_full().pb(px(20.))
        .child(div().flex().justify_center().child(row))
        .child(panel_el)
        .into_any_element()
}

/// ==== ICC-CE CountdownTimerWindow（倒计时面板） ====

fn tb_section(title: &'static str, dark: bool) -> gpui::AnyElement {
    div()
        .mt(px(10.))
        .mb(px(4.))
        .text_size(px(12.))
        .text_color(Theme::accent(dark))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .child(title)
        .into_any_element()
}

fn tb_row(label: &'static str, value: String, dark: bool) -> gpui::AnyElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .py(px(7.))
        .px(px(4.))
        .border_b_1().border_color(Theme::toolbar_border(dark))
        .child(div().text_size(px(13.)).text_color(Theme::ink(dark)).child(label))
        .child(div().text_size(px(12.)).text_color(Theme::muted(dark)).child(value))
        .into_any_element()
}

/// 倒计时面板：小时/分钟/秒调整、开始/暂停/停止、进度条、超时正计时
fn render_countdown_panel(view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    let cd = &view.countdown;
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64() * 1000.0)
        .unwrap_or(0.0);
    let running = cd.is_running();
    let finished = cd.is_finished(now_ms);
    let overtime = cd.is_overtime;

    let hour = cd.hour();
    let minute = cd.minute();
    let second = cd.second();

    fn countdown_btn<F>(
        id: &'static str, icon_name: &str, active: bool, dark: bool,
        view: &CanvasView, cx: &mut Context<CanvasView>,
        action: F,
    ) -> gpui::AnyElement
    where
        F: Fn(&mut CanvasView, &mut Context<CanvasView>) + 'static + Clone,
    {
        let fg = if active { 0x0c_7a6b } else if dark { 0xc9d1dc } else { 0x2b3440 };
        let data = icon(icon_name, fg);
        let press_id = id.to_string();
        div()
            .id(id)
            .w(px(44.)).h(px(44.))
            .rounded(px(8.))
            .bg(gpui::rgba(if active { 0xd6_f0ea_ff } else { 0x00_00_00_00 }))
            .hover(|el| el.bg(Theme::selected_tool_bg(dark)))
            .flex().flex_col().items_center().justify_center().gap(px(2.))
            .child(svg().data(&data).w(px(18.)).h(px(18.)).text_color(gpui::rgb(fg)).flex_none())
            .child(div().text_size(px(10.)).text_color(Theme::muted(dark)).child(id))
            .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                v.mark_press(&press_id);
                action(v, cx);
            }))
            .into_any_element()
    }

    div()
        .flex().flex_col().items_start().gap(px(10.))
        .w(px(460.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("倒计时"))
        .child(
            div().flex().items_center().justify_center().gap(px(8.))
                .child(
                    div().flex().flex_col().items_center().gap(px(2.))
                        .child(countdown_btn("h-up", "chevron_up", false, dark, view, cx, |v, _cx| { v.countdown_adjust_hour(1); }))
                        .child(div().w(px(22.)).h(px(22.)).rounded(px(4.)).bg(Theme::selected_tool_bg(dark)))
                        .child(countdown_btn("h-down", "chevron_down", false, dark, view, cx, |v, _cx| { v.countdown_adjust_hour(-1); }))
                )
                .child(div().text_size(px(28.)).text_color(Theme::ink(dark)).child(format!("{:02}", hour)))
                .child(div().text_size(px(16.)).text_color(Theme::muted(dark)).child(":"))
                .child(
                    div().flex().flex_col().items_center().gap(px(2.))
                        .child(countdown_btn("m-up", "chevron_up", false, dark, view, cx, |v, _cx| { v.countdown_adjust_minute(1); }))
                        .child(div().w(px(22.)).h(px(22.)).rounded(px(4.)).bg(Theme::selected_tool_bg(dark)))
                        .child(countdown_btn("m-down", "chevron_down", false, dark, view, cx, |v, _cx| { v.countdown_adjust_minute(-1); }))
                )
                .child(div().text_size(px(28.)).text_color(Theme::ink(dark)).child(format!("{:02}", minute)))
                .child(div().text_size(px(16.)).text_color(Theme::muted(dark)).child(":"))
                .child(
                    div().flex().flex_col().items_center().gap(px(2.))
                        .child(countdown_btn("s-up", "chevron_up", false, dark, view, cx, |v, _cx| { v.countdown_adjust_second(1); }))
                        .child(div().w(px(22.)).h(px(22.)).rounded(px(4.)).bg(Theme::selected_tool_bg(dark)))
                        .child(countdown_btn("s-down", "chevron_down", false, dark, view, cx, |v, _cx| { v.countdown_adjust_second(-1); }))
                )
                .child(div().text_size(px(28.)).text_color(Theme::ink(dark)).child(format!("{:02}", second)))
        )
        .child(tb_section("进度", dark))
        .child(
            div().w_full().h(px(10.))
                .bg(muted_bg(dark))
                .rounded(px(5.))
                .child(
                    div().w(px(460. * cd.progress(now_ms) as f32)).h_full()
                        .bg(Theme::accent(dark)).rounded(px(5.))
                )
        )
        .child(
            div().flex().gap(px(8.))
                .child(
                    div().px(px(14.)).py(px(8.)).rounded(px(8.))
                        .bg(if running { Theme::muted(dark) } else { Theme::accent(dark) })
                        .text_size(px(13.)).text_color(gpui::rgb(0xffffff))
                        .child(if running { "暂停" } else { "开始" })
                        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                            if running { v.countdown_pause(now_ms); }
                            else { v.countdown_start(now_ms); }
                            cx.notify();
                        })))
                .child(
                    div().px(px(14.)).py(px(8.)).rounded(px(8.))
                        .border_1().border_color(Theme::toolbar_border(dark))
                        .text_size(px(13.)).text_color(Theme::muted(dark))
                        .child("停止")
                        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                            v.countdown_stop();
                            cx.notify();
                        }))),
        )
        .child(
            div().flex().gap(px(8.))
                .child(
                    div().px(px(14.)).py(px(8.)).rounded(px(8.))
                        .border_1().border_color(Theme::toolbar_border(dark))
                        .text_size(px(13.)).text_color(Theme::muted(dark))
                        .child(if overtime { "退出超时" } else { "超时计时" })
                        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                            if overtime { v.countdown_stop(); }
                            else { v.countdown_enter_overtime(); }
                            cx.notify();
                        })))
                .child(
                    div().px(px(14.)).py(px(8.)).rounded(px(8.))
                        .bg(if finished { Theme::accent(dark) } else { gpui::rgba(0x00_00_00_00) })
                        .text_size(px(13.)).text_color(if finished { gpui::rgb(0xffffff) } else { Theme::muted(dark) })
                        .child("重置")
                        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                            v.countdown_stop();
                            cx.notify();
                        }))),
        )
        .child(tb_row("状态",
            if running { "进行中".to_string() } else if finished { "已结束".to_string() } else if overtime { "超时中".to_string() } else { "就绪".to_string() }, dark))
        .into_any_element()
}

/// ==== ICC-CE RandWindow（点名面板）====

fn render_rand_panel(view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    let total = view.name_picker.as_ref().map(|p| p.total()).unwrap_or(view.rand_names.len());
    let picked = view.name_picker.as_ref().map(|p| p.picked_count()).unwrap_or(0);
    let take = view.rand_total_count;
    let result = view.rand_last_result.as_deref().unwrap_or("点击「开始点名」随机抽取");

    div()
        .flex().flex_col().items_start().gap(px(10.))
        .w(px(460.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("点名"))
        .child(tb_section("名单", dark))
        .child(tb_row("总人数", format!("{} 人", total), dark))
        .child(tb_row("已抽取", format!("{} 人", picked), dark))
        .child(
            div().flex().items_center().gap(px(8.))
                .child(rand_count_btn("-", dark, view, cx, |v, _cx| { v.rand_adjust_count(-1); }))
                .child(div().text_size(px(20.)).text_color(Theme::ink(dark))
                    .child(format!("抽取 {}", take)))
                .child(rand_count_btn("+", dark, view, cx, |v, _cx| { v.rand_adjust_count(1); }))
        )
        .child(
            div().flex().gap(px(8.))
                .child(
                    div().px(px(14.)).py(px(8.)).rounded(px(8.))
                        .bg(if view.rand_is_not_repeat { Theme::accent(dark) } else { gpui::rgba(0x00_00_00_00) })
                        .border_1().border_color(Theme::toolbar_border(dark))
                        .text_size(px(13.)).text_color(if view.rand_is_not_repeat { gpui::rgb(0xffffff) } else { Theme::muted(dark) })
                        .child(if view.rand_is_not_repeat { "不重复：开" } else { "不重复：关" })
                        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                            v.rand_toggle_not_repeat();
                            cx.notify();
                        })))
                .child(
                    div().px(px(14.)).py(px(8.)).rounded(px(8.))
                        .bg(if view.rand_auto_close_ms > 0 { Theme::accent(dark) } else { gpui::rgba(0x00_00_00_00) })
                        .border_1().border_color(Theme::toolbar_border(dark))
                        .text_size(px(13.)).text_color(if view.rand_auto_close_ms > 0 { gpui::rgb(0xffffff) } else { Theme::muted(dark) })
                        .child(if view.rand_auto_close_ms > 0 { "自动关闭：开" } else { "自动关闭：关" })
                        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                            v.rand_toggle_auto_close();
                            cx.notify();
                        })))
                .child(
                    div().px(px(14.)).py(px(8.)).rounded(px(8.))
                        .bg(Theme::toolbar_bg(dark))
                        .border_1().border_color(Theme::toolbar_border(dark))
                        .text_size(px(13.)).text_color(Theme::muted(dark))
                        .child("导入名单")
                        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                            v.rand_import_names(cx);
                            cx.notify();
                        }))),
        )
        .child(
            div().px(px(20.)).py(px(10.)).rounded(px(10.))
                .bg(Theme::accent(dark)).text_size(px(14.)).text_color(gpui::rgb(0xffffff))
                .child("开始点名")
                .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                    v.pick_name_multi(take, cx);
                    cx.notify();
                })))
        .child(tb_section("抽取结果", dark))
        .child(div().w_full().px(px(12.)).py(px(12.))
            .bg(Theme::toolbar_bg(dark))
            .border_1().border_color(Theme::toolbar_border(dark))
            .rounded(px(8.))
            .text_size(px(15.))
            .text_color(Theme::ink(dark))
            .child(result.to_string()))
        .into_any_element()
}

/// 抽取人数调节按钮（+/-）
fn rand_count_btn(
    label: &'static str, dark: bool,
    view: &CanvasView, cx: &mut Context<CanvasView>,
    action: impl Fn(&mut CanvasView, &mut Context<CanvasView>) + 'static + Clone,
) -> gpui::AnyElement {
    div()
        .id(format!("rand-{}", label))
        .w(px(36.)).h(px(36.))
        .rounded(px(6.))
        .bg(Theme::selected_tool_bg(dark))
        .flex().items_center().justify_center()
        .child(div().text_size(px(14.)).text_color(Theme::ink(dark)).child(label))
        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            v.mark_press(format!("rand-{}", label).as_str());
            action(v, cx);
        }))
        .into_any_element()
}

/// 浅色主题下的 muted 背景（用于进度条轨道）
fn muted_bg(dark: bool) -> gpui::Rgba {
    if dark { gpui::rgba(0x2a_33_3c_ff) } else { gpui::rgba(0xe8_ec_f2_ff) }
}

/// ink 颜色（主笔色）：active/暗色下不同
fn ink(active: bool, dark: bool) -> u32 {
    if active { 0x0c_7a6b } else if dark { 0xc9d1dc } else { 0x2b3440 }
}

/// 渲染工具栏（主条 + 左上方弹出面板）。
/// 根据 view.window_mode 决定渲染 FloatingToolbar 还是 BoardToolbar。
pub fn render_toolbar(
    view: &CanvasView, cx: &mut Context<CanvasView>, state: &ToolbarState,
) -> gpui::AnyElement {
    match view.window_mode {
        WindowMode::Board => {
            render_toolbar_bar(view, cx, state, &board_items())
        }
        _ => {
            render_toolbar_bar(view, cx, state, &floating_items())
        }
    }
}
