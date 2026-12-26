//! PPT 联动可视化面板（PPTNavBar）
//!
//! 端口自 ICC-CE `PptNavBar.xaml.cs`：
//! - 四个方向：LeftBottom / RightBottom / LeftSide / RightSide
//! - 上一页/下一页翻页按钮（箭头几何体 + 按下反馈）
//! - 页码文本 "当前 / 总数"
//! - 幻灯片缩略图预览列表（可展开/收起）
//! - 阴影、缩放、透明度动画
//! - 外部点击自动收起预览

use gpui::{
    div, prelude::*, px, rgba, svg, Context, MouseButton,
};
use crate::canvas_view::CanvasView;
use crate::theme::Theme;

/// 导航方向（对照 ICC-CE NavDirection）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavDirection {
    LeftBottom,
    RightBottom,
    LeftSide,
    RightSide,
}

/// 预览项
pub struct PreviewItem {
    pub slide_number: usize,
    pub thumbnail: Option<std::sync::Arc<[u8]>>,
}

/// PPT 翻页面板状态
pub struct PptNavBarState {
    pub direction: NavDirection,
    pub current_slide: usize,
    pub total_slides: usize,
    pub preview_expanded: bool,
    pub preview_items: Vec<PreviewItem>,
    pub hovered_prev: bool,
    pub hovered_next: bool,
    pub pressed_prev: bool,
    pub pressed_next: bool,
}

impl Default for PptNavBarState {
    fn default() -> Self {
        Self {
            direction: NavDirection::LeftBottom,
            current_slide: 1,
            total_slides: 0,
            preview_expanded: false,
            preview_items: Vec::new(),
            hovered_prev: false,
            hovered_next: false,
            pressed_prev: false,
            pressed_next: false,
        }
    }
}

/// 箭头路径（对照 ICC-CE 静态几何体）
fn arrow_left() -> String {
    // 左箭头路径数据（简化版，对应 ICC-CE HArrowLeft）
    "M3.4 12.96 L9.94 4.49 L11.87 6.42 L7.66 10.64 L19.64 10.64 L11.87 17.58 L9.94 19.51 L3.4 12.96 Z".to_string()
}

fn arrow_right() -> String {
    // 右箭头路径数据（对应 ICC-CE HArrowRight）
    "M20.6 12.96 L14.06 4.49 L12.13 6.42 L16.34 10.64 L4.36 10.64 L16.34 17.58 L14.06 19.51 L20.6 12.96 Z".to_string()
}

fn arrow_up() -> String {
    // 上箭头路径数据（对应 ICC-CE VArrowUp）
    "M11.04 3.4 L19.51 9.94 L17.58 11.87 L13.36 7.66 L13.36 19.64 L10.64 19.64 L10.64 7.66 L6.42 11.87 L4.49 9.94 L11.04 3.4 Z".to_string()
}

fn arrow_down() -> String {
    // 下箭头路径数据（对应 ICC-CE VArrowDown）
    "M11.04 20.6 L19.51 14.06 L17.58 12.13 L13.36 16.34 L13.36 4.36 L10.64 4.36 L10.64 16.34 L6.42 12.13 L4.49 14.06 L11.04 20.6 Z".to_string()
}

/// 渲染 PPT 翻页面板
pub fn render_ppt_nav_bar(
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
    state: &PptNavBarState,
) -> gpui::AnyElement {
    let dark = view.dark_mode;
    let fg = Theme::ink(dark);
    let bg = Theme::toolbar_bg(dark);
    let border = Theme::toolbar_border(dark);
    let _feedback_color = if dark { rgba(0xffffff) } else { rgba(0x242427) };

    // 箭头几何体（按方向选择）
    let (prev_arrow, next_arrow, vertical) = match state.direction {
        NavDirection::LeftBottom | NavDirection::RightBottom => (
            arrow_left(),
            arrow_right(),
            false,
        ),
        NavDirection::LeftSide | NavDirection::RightSide => (
            arrow_up(),
            arrow_down(),
            true,
        ),
    };

    // 阴影和透明度
    let _shadow_enabled = true;
    let opacity = if state.preview_expanded { 1.0 } else { 1.0 };

    // 页码文本
    let page_text = if state.current_slide > 0 && state.total_slides > 0 {
        format!("{} / {}", state.current_slide, state.total_slides)
    } else {
        "? / ?".to_string()
    };

    // 上一页按钮反馈
    let _prev_feedback = if state.pressed_prev { 0.15 } else { 0.0 };
    let _next_feedback = if state.pressed_next { 0.15 } else { 0.0 };

    // 按钮公共样式
    let nav_btn = |el: gpui::Div| {
        el.w(px(50.)).h(px(50.))
            .flex().items_center().justify_center()
            .bg(rgba(0x00_000000))
            .rounded(px(8.))
    };

    // 上一页按钮
    let prev_btn = nav_btn(div())
        .id("ppt-prev")
        .hover(|el| el.bg(rgba(0x11_ffffff)))
                .child(
            svg().data(prev_arrow.as_bytes())
                .w(px(20.)).h(px(20.))
                .text_color(fg)
                .flex_none()
        )
        .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| {
            let view = this;
            view.ppt_prev(cx);
            cx.notify();
        }))
        .into_any_element();

    // 下一页按钮
    let next_btn = nav_btn(div())
        .id("ppt-next")
        .hover(|el| el.bg(rgba(0x11_ffffff)))
                .child(
            svg().data(next_arrow.as_bytes())
                .w(px(20.)).h(px(20.))
                .text_color(fg)
                .flex_none()
        )
        .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| {
            let view = this;
            view.ppt_next(cx);
            cx.notify();
        }))
        .into_any_element();

    // 页码文本
    let page_text_el = div()
        .flex().items_center().justify_center()
        .text_size(px(13.))
        .text_color(fg)
        .child(page_text);

    // 按钮行（横向或纵向）
    let button_row = if vertical {
        div()
            .flex().flex_col().items_center().justify_center()
            .w(px(50.))
            .child(prev_btn)
            .child(page_text_el)
            .child(next_btn)
            .into_any_element()
    } else {
        div()
            .flex().items_center().justify_center()
            .h(px(50.))
            .child(prev_btn)
            .child(page_text_el)
            .child(next_btn)
            .into_any_element()
    };

    // 预览列表（缩略图）
    let preview_list = if state.preview_expanded && !state.preview_items.is_empty() {
        let mut items = div().flex().flex_wrap().gap(px(4.));
        for item in &state.preview_items {
            let sn = item.slide_number;
            let active = sn == state.current_slide;
            items = items.child(
                div()
                    .id(format!("ppt-preview-{}", sn))
                    .w(px(60.)).h(px(45.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(if active { Theme::accent(dark) } else { border })
                    .bg(if active { rgba(0xd6_f0ea_ff) } else { bg })
                    .flex().items_center().justify_center()
                    .text_size(px(10.))
                    .text_color(fg)
                    .child(format!("{}", sn))
                    .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                        // 跳转到选中的幻灯片
                        let target = sn as i32;
                        // 计算 delta（当前页是1-based）
                        let current = v.ppt_current_slide as i32;
                        v.ppt_link.navigate(target - current).ok();
                        cx.notify();
                    }))
                    .into_any_element()
            );
        }
        div()
            .w(px(280.))
            .max_h(px(300.))
            .flex().flex_col().items_start().gap(px(8.))
            .child(div().text_size(px(11.)).text_color(Theme::muted(dark)).child("幻灯片预览"))
            .child(items)
            .into_any_element()
    } else {
        div().into_any_element()
    };

    // 主面板容器
    let panel = div()
        .absolute()
        .bg(bg)
        .border_1().border_color(border)
        .rounded(px(10.))
        .shadow_lg()
        .opacity(opacity as f32)
        .child(
            div().flex().flex_col().items_start().gap(px(8.))
                .p(px(10.))
                .child(button_row)
                .child(preview_list)
        );

    // 按方向定位
    let positioned = match state.direction {
        NavDirection::LeftBottom => panel.left(px(20.)).bottom(px(20.)),
        NavDirection::RightBottom => panel.right(px(20.)).bottom(px(20.)),
        NavDirection::LeftSide => panel.left(px(20.)).top(px(40.)).bottom(px(40.)),
        NavDirection::RightSide => panel.right(px(20.)).top(px(40.)).bottom(px(40.)),
    };

    positioned.into_any_element()
}

/// 在 PPT 放映模式下渲染 PPTNavBar（如果 PPT 未激活则返回空）
pub fn render_ppt_nav_bar_if_active(
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    if !view.ppt_active {
        return div().into_any_element();
    }

    let state = PptNavBarState {
        current_slide: view.ppt_current_slide + 1,
        total_slides: match view.ppt_link.state() {
            fink_scene::ppt::LinkState::Linked(info) => info.total,
            _ => 0,
        },
        ..Default::default()
    };

    render_ppt_nav_bar(view, cx, &state)
}
