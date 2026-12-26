//! ICC-CE `LabeledToggleSwitch` 1:1 端口。
//!
//! 「标签 + 开关 + 提示」组合，替代旧的 iNKORE 版实现。

use gpui::{
    div, prelude::*, px, Context, MouseButton,
};
use crate::canvas_view::CanvasView;
use crate::theme::Theme;

/// 将 ARGB u32 (0xAARRGGBB) 转换为 gpui::Rgba (0.0-1.0)
fn argb_to_rgba(argb: u32) -> gpui::Rgba {
    gpui::Rgba {
        r: ((argb >> 16) & 0xff) as f32 / 255.0,
        g: ((argb >> 8) & 0xff) as f32 / 255.0,
        b: (argb & 0xff) as f32 / 255.0,
        a: ((argb >> 24) & 0xff) as f32 / 255.0,
    }
}

/// LabeledToggleSwitch 状态
pub struct LabeledToggleSwitchState {
    /// 标签文本
    pub label: String,
    /// 提示文本（为空时隐藏）
    pub hint: String,
    /// 开关是否开启
    pub is_on: bool,
    /// 是否显示（false 时整个控件不渲染）
    pub show_when: bool,
    /// 是否启用
    pub is_enabled: bool,
}

impl Default for LabeledToggleSwitchState {
    fn default() -> Self {
        Self {
            label: String::new(),
            hint: String::new(),
            is_on: false,
            show_when: true,
            is_enabled: true,
        }
    }
}

/// 渲染 LabeledToggleSwitch（对照 ICC-CE LabeledToggleSwitch.xaml + .xaml.cs）
pub fn render_labeled_toggle_switch(
    state: &LabeledToggleSwitchState,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    // show_when 为 false 时整个控件不渲染（对照 ICC-CE Visibility = Collapsed）
    if !state.show_when {
        return div().into_any_element();
    }

    let dark = view.dark_mode;
    let fg = Theme::ink(dark);
    let muted = Theme::muted(dark);
    let border = Theme::toolbar_border(dark);

    // 开关轨道尺寸
    let track_w = px(44.);
    let track_h = px(26.);
    let knob_size = px(20.);

    // 开关颜色：开启时朱砂，关闭时中性
    let track_on = Theme::accent(dark);
    let track_off = argb_to_rgba(if dark { 0xff2c3542 } else { 0xffe3e7ed });
    let knob_color = gpui::rgb(0xffffffff);

    let track_bg = if state.is_on { track_on } else { track_off };

    // 旋钮位置：开启时在右侧，关闭时在左侧（使用 margin-left 实现）
    let knob_ml = if state.is_on { px(22.) } else { px(2.) };

    // 禁用时透明度
    let opacity = if state.is_enabled { 1.0 } else { 0.4 };
    let is_enabled = state.is_enabled;
    let label = state.label.clone();
    let hint = state.hint.clone();

    let mut container = div()
        .id("labeled-toggle-switch")
        .flex().flex_col().items_start()
        .gap(px(4.))
        .opacity(opacity)
        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.mark_press("labeled-toggle-switch");
                v.status = "开关：切换".to_string();
                cx.notify();
            }
        }));

    // 第一行：标签 + 开关（左右分布）
    let row = div()
        .flex().items_center().justify_between()
        .w_full()
        .child(
            div()
                .text_size(px(14.))
                .text_color(if is_enabled { fg } else { muted })
                .child(label)
                .flex_none(),
        )
        .child(
            div()
                .w(track_w).h(track_h)
                .bg(track_bg)
                .border_1().border_color(border)
                .rounded(track_h / 2.0)
                .flex().items_center().justify_center()
                .child(
                    div()
                        .w(knob_size).h(knob_size)
                        .bg(knob_color)
                        .rounded_full()
                        .ml(knob_ml)
                        .flex_none(),
                )
                .flex_none(),
        );

    container = container.child(row);

    // 第二行：提示文本（为空时不渲染）
    if !hint.is_empty() {
        container = container.child(
            div()
                .text_size(px(12.))
                .text_color(muted)
                .child(hint)
                .flex_none(),
        );
    }

    container.into_any_element()
}
