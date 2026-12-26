//! ICC-CE `BoardToolbarButton` 1:1 端口。
//!
//! 悬浮工具栏上的单个按钮：图标 + 标签，按位置（First/Middle/Last/Single）
//! 自动调整圆角，支持按下高亮、禁用半透明。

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

/// 按钮在工具栏中的位置，决定圆角形状（对照 ICC-CE ButtonPosition）
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ButtonPosition {
    /// 第一位：左圆角
    First,
    /// 中间位：无圆角
    #[default]
    Middle,
    /// 最后一位：右圆角
    Last,
    /// 单独一位：全圆角
    Single,
}

/// BoardToolbarButton 状态
pub struct BoardToolbarButtonState {
    /// 按钮标签
    pub label: String,
    /// 图标 SVG 路径数据（不含颜色，由调用方按主题上色）
    pub icon_data: Vec<u8>,
    /// 按钮位置
    pub position: ButtonPosition,
    /// 是否启用
    pub is_enabled: bool,
    /// 是否处于按下态
    pub is_pressed: bool,
    /// 鼠标是否悬停
    pub is_hovered: bool,
}

impl Default for BoardToolbarButtonState {
    fn default() -> Self {
        Self {
            label: String::new(),
            icon_data: Vec::new(),
            position: ButtonPosition::Middle,
            is_enabled: true,
            is_pressed: false,
            is_hovered: false,
        }
    }
}

/// 渲染 BoardToolbarButton（对照 ICC-CE BoardToolbarButton.xaml + .xaml.cs）
pub fn render_board_toolbar_button(
    state: &BoardToolbarButtonState,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    let dark = view.dark_mode;
    let fg = Theme::ink(dark);
    let bg = Theme::toolbar_bg(dark);
    let border = Theme::toolbar_border(dark);

    // 按下高亮色（对照 ICC-CE InkResourceCache.GetBrush(Color.FromArgb(80, 24, 24, 27)）
    let pressed_bg = if dark { argb_to_rgba(0x8018181b) } else { argb_to_rgba(0x80f8fafc) };

    // 禁用时透明度 0.4（对照 ICC-CE UpdateIconOpacity）
    let opacity = if state.is_enabled { 1.0 } else { 0.4 };
    let is_enabled = state.is_enabled;
    let is_pressed = state.is_pressed;

    // 按位置决定圆角（对照 ICC-CE UpdateCornerRadius）
    let corner_radius = match state.position {
        ButtonPosition::First => px(5.),
        ButtonPosition::Middle => px(0.),
        ButtonPosition::Last => px(5.),
        ButtonPosition::Single => px(5.),
    };

    let label = state.label.clone();
    let icon_data = state.icon_data.clone();

    let mut container = div()
        .id("board-toolbar-button")
        .w(px(60.))
        .h(px(50.))
        .bg(if is_pressed { pressed_bg } else { bg })
        .border_1().border_color(border)
        .rounded(corner_radius)
        .opacity(opacity)
        .flex().flex_col().items_center()
        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.mark_press("board-toolbar-button");
                v.status = "工具栏按钮：按下".to_string();
                cx.notify();
            }
        }))
        .on_mouse_up(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.status = "工具栏按钮：抬起".to_string();
                cx.notify();
            }
        }));

    // 图标：固定 20x20，上方居中
    container = container.child(
        div()
            .w(px(20.)).h(px(20.))
            .child(svg().data(&icon_data).w(px(20.)).h(px(20.))
                .text_color(if is_enabled { fg } else { Theme::muted(dark) }))
            .flex_none(),
    );

    // 标签：下方居中，字号 12px
    if !label.is_empty() {
        container = container.child(
            div()
                .mt(px(4.))
                .text_size(px(12.))
                .text_color(if is_enabled { fg } else { Theme::muted(dark) })
                .child(label)
                .flex_none(),
        );
    }

    container.into_any_element()
}
