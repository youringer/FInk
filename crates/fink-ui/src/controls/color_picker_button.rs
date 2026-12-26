//! ICC-CE `ColorPickerButton` 1:1 端口。
//!
//! 颜色选择按钮：一个彩色圆点，可勾选显示对勾，尺寸可调。

use gpui::{
    div, prelude::*, px, svg, Context, MouseButton,
};
use crate::canvas_view::CanvasView;
use crate::theme::{Theme, PALETTE};

/// 将 ARGB u32 (0xAARRGGBB) 转换为 gpui::Rgba (0.0-1.0)
fn argb_to_rgba(argb: u32) -> gpui::Rgba {
    gpui::Rgba {
        r: ((argb >> 16) & 0xff) as f32 / 255.0,
        g: ((argb >> 8) & 0xff) as f32 / 255.0,
        b: (argb & 0xff) as f32 / 255.0,
        a: ((argb >> 24) & 0xff) as f32 / 255.0,
    }
}

/// ColorPickerButton 状态
pub struct ColorPickerButtonState {
    /// 按钮颜色（ARGB u32）
    pub color: u32,
    /// 是否被选中（显示对勾）
    pub is_checked: bool,
    /// 按钮尺寸（默认 13px）
    pub button_size: f32,
    /// 对勾尺寸（默认 8px）
    pub check_icon_size: f32,
    /// 对勾填充色（ARGB u32，默认白色）
    pub check_icon_fill: u32,
    /// 是否启用
    pub is_enabled: bool,
}

impl Default for ColorPickerButtonState {
    fn default() -> Self {
        Self {
            color: PALETTE[0],
            is_checked: false,
            button_size: 13.0,
            check_icon_size: 8.0,
            check_icon_fill: 0xffffffff,
            is_enabled: true,
        }
    }
}

/// 渲染 ColorPickerButton（对照 ICC-CE ColorPickerButton.xaml + .xaml.cs）
pub fn render_color_picker_button(
    state: &ColorPickerButtonState,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    let dark = view.dark_mode;
    let border = Theme::toolbar_border(dark);

    // 禁用时透明度
    let opacity = if state.is_enabled { 1.0 } else { 0.4 };
    let is_enabled = state.is_enabled;
    let is_checked = state.is_checked;

    let color_rgba = argb_to_rgba(state.color);
    let check_fill = argb_to_rgba(state.check_icon_fill);

    // 对勾 SVG（Lucide check 风格，用 16 进制颜色）
    let check_hex = format!("{:02x}{:02x}{:02x}",
        (check_fill.r * 255.0) as u32,
        (check_fill.g * 255.0) as u32,
        (check_fill.b * 255.0) as u32);
    let check_svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"#{}\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><polyline points=\"20 6 9 17 4 12\"/></svg>",
        state.check_icon_size as u32, state.check_icon_size as u32, check_hex);

    let mut container = div()
        .id("color-picker-button")
        .w(px(state.button_size))
        .h(px(state.button_size))
        .bg(color_rgba)
        .border_1().border_color(border)
        .rounded(px(state.button_size / 2.0))
        .opacity(opacity)
        .flex().items_center().justify_center()
        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.mark_press("color-picker-button");
                v.status = "颜色选择按钮：按下".to_string();
                cx.notify();
            }
        }))
        .on_mouse_up(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.status = "颜色选择按钮：抬起".to_string();
                cx.notify();
            }
        }));

    if is_checked {
        container = container.child(
            div()
                .w(px(state.check_icon_size)).h(px(state.check_icon_size))
                .child(svg().data(check_svg.as_bytes()).flex_none())
                .flex_none(),
        );
    }

    container.into_any_element()
}
