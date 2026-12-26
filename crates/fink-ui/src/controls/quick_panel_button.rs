//! ICC-CE `QuickPanelButton` 1:1 端口。
//!
//! 快速面板按钮：图标 + 标签，标签为空时图标居中，有标签时图标上移。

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

/// QuickPanelButton 状态
pub struct QuickPanelButtonState {
    /// 按钮标签
    pub label: String,
    /// 图标 SVG 路径数据（不含颜色）
    pub icon_data: Vec<u8>,
    /// 标签字号（默认 8px）
    pub label_font_size: f32,
    /// 是否启用
    pub is_enabled: bool,
}

impl Default for QuickPanelButtonState {
    fn default() -> Self {
        Self {
            label: String::new(),
            icon_data: Vec::new(),
            label_font_size: 8.0,
            is_enabled: true,
        }
    }
}

/// 渲染 QuickPanelButton（对照 ICC-CE QuickPanelButton.xaml + .xaml.cs）
pub fn render_quick_panel_button(
    state: &QuickPanelButtonState,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    let dark = view.dark_mode;
    let fg = Theme::ink(dark);
    let border = Theme::toolbar_border(dark);

    // 禁用时透明度
    let opacity = if state.is_enabled { 1.0 } else { 0.4 };
    let is_enabled = state.is_enabled;
    let label = state.label.clone();
    let icon_data = state.icon_data.clone();

    let mut container = div()
        .id("quick-panel-button")
        .w(px(44.)).h(px(44.))
        .bg(Theme::toolbar_bg(dark))
        .border_1().border_color(border)
        .rounded(px(8.))
        .opacity(opacity)
        .flex().flex_col().items_center()
        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.mark_press("quick-panel-button");
                v.status = "快速面板按钮：按下".to_string();
                cx.notify();
            }
        }))
        .on_mouse_up(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.status = "快速面板按钮：抬起".to_string();
                cx.notify();
            }
        }));

    // 图标：无标签时居中（margin 0,3,0,3），有标签时上移（margin 0,3,0,0）
    let icon_mt = px(3.);
    let icon_mb = if label.is_empty() { px(3.) } else { px(0.) };

    container = container.child(
        div()
            .mt(icon_mt).mb(icon_mb)
            .w(px(20.)).h(px(20.))
            .child(svg().data(&icon_data).w(px(20.)).h(px(20.))
                .text_color(if is_enabled { fg } else { Theme::muted(dark) }))
            .flex_none(),
    );

    // 标签：有文本时显示，字号可调（默认 8px）
    if !label.is_empty() {
        container = container.child(
            div()
                .text_size(px(state.label_font_size))
                .text_color(if is_enabled { fg } else { Theme::muted(dark) })
                .child(label)
                .flex_none(),
        );
    }

    container.into_any_element()
}
