//! ICC-CE `LabeledSettingsCard` 1:1 端口。
//!
//! 设置卡片：图标 + 标题/说明 + 右侧开关。图标支持字形、图片、UIElement 三种来源。

use gpui::{
    div, prelude::*, px, svg, Context, MouseButton,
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

/// LabeledSettingsCard 状态
pub struct LabeledSettingsCardState {
    /// 标题
    pub header: String,
    /// 说明文本（为空时隐藏）
    pub description: String,
    /// 图标 SVG 路径数据（为空时不显示图标列）
    pub icon_data: Option<Vec<u8>>,
    /// 标题图标 SVG 路径数据（作为图标的备选）
    pub header_icon_data: Option<Vec<u8>>,
    /// 开关是否开启
    pub is_on: bool,
    /// 是否显示（false 时整个控件不渲染）
    pub show_when: bool,
    /// 开关名称（调试/持久化用）
    pub switch_name: String,
    /// 是否启用
    pub is_enabled: bool,
}

impl Default for LabeledSettingsCardState {
    fn default() -> Self {
        Self {
            header: String::new(),
            description: String::new(),
            icon_data: None,
            header_icon_data: None,
            is_on: false,
            show_when: true,
            switch_name: String::new(),
            is_enabled: true,
        }
    }
}

/// 渲染 LabeledSettingsCard（对照 ICC-CE LabeledSettingsCard.xaml + .xaml.cs）
pub fn render_labeled_settings_card(
    state: &LabeledSettingsCardState,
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

    // 禁用时透明度
    let opacity = if state.is_enabled { 1.0 } else { 0.4 };
    let is_enabled = state.is_enabled;
    let is_on = state.is_on;
    let header = state.header.clone();
    let description = state.description.clone();
    let icon_data = state.icon_data.clone();
    let header_icon_data = state.header_icon_data.clone();

    let mut container = div()
        .id("labeled-settings-card")
        .flex().items_center()
        .gap(px(10.))
        .opacity(opacity)
        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.mark_press("labeled-settings-card");
                v.status = "设置卡片：切换开关".to_string();
                cx.notify();
            }
        }))
        .on_mouse_up(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.status = "设置卡片：开关切换".to_string();
                cx.notify();
            }
        }));

    // 图标列：有图标时显示，无图标时隐藏整列（对照 ICC-CE IconHost）
    let has_icon = icon_data.is_some() || header_icon_data.is_some();
    if has_icon {
        let icon_svg = icon_data.as_ref().or(header_icon_data.as_ref());
        if let Some(data) = icon_svg {
            container = container.child(
                div()
                    .w(px(20.)).h(px(20.))
                    .child(svg().data(data).w(px(20.)).h(px(20.))
                        .text_color(if is_enabled { fg } else { muted }))
                    .flex_none(),
            );
        }
    }

    // 标题 + 说明列
    let mut text_col = div()
        .flex().flex_col().items_start()
        .child(
            div()
                .text_size(px(14.))
                .text_color(if is_enabled { fg } else { muted })
                .child(header)
                .flex_none(),
        );

    if !description.is_empty() {
        text_col = text_col.child(
            div()
                .mt(px(2.))
                .text_size(px(12.))
                .text_color(muted)
                .child(description)
                .flex_none(),
        );
    }

    container = container.child(text_col);

    // 右侧开关（对照 ICC-CE SettingsSwitch / ToggleSwitch）
    let track_w = px(44.);
    let track_h = px(26.);
    let knob_size = px(20.);
    let track_on = Theme::accent(dark);
    let track_off = argb_to_rgba(if dark { 0xff2c3542 } else { 0xffe3e7ed });
    let knob_ml = if is_on { px(22.) } else { px(2.) };

    container = container.child(
        div()
            .w(track_w).h(track_h)
            .bg(if is_on { track_on } else { track_off })
            .border_1().border_color(border)
            .rounded(track_h / 2.0)
            .flex().items_center().justify_center()
            .child(
                div()
                    .w(knob_size).h(knob_size)
                    .bg(gpui::rgb(0xffffffff))
                    .rounded_full()
                    .ml(knob_ml)
                    .flex_none(),
            )
            .flex_none(),
    );

    container.into_any_element()
}
