//! 笔颜色面板弹窗（端口自 ICC-CE PenPalettePopupContent）
//! - 普通笔/荧光笔/激光笔标签页
//! - 笔画样式（实时/点阵/速度/关闭）
//! - 笔触宽度/透明度
//! - 激光笔淡出时间
//! - 关闭按钮
//!
//! 注：GPUI 无原生 TabControl/ComboBox/Slider，实际交互由宿主（fink-app）按需驱动，
//! 本控件只负责 UI 渲染与交互事件回传。

use gpui::{
    div, prelude::*, px, rgba, svg, Context, MouseButton,
};
use crate::theme::Theme;

/// 笔颜色标签页
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PenPaletteTab {
    #[default]
    DefaultPen,
    HighlighterPen,
    LaserPen,
}

/// 笔画样式
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PenStyle {
    #[default]
    RealTime,
    PointSet,
    Velocity,
    Off,
}

/// 笔颜色面板弹窗状态
pub struct PenPalettePopupState {
    pub visible: bool,
    pub dark: bool,
    pub tab: PenPaletteTab,
    pub pen_style: PenStyle,
    pub nib_mode: bool,
    pub ink_to_shape: bool,
    pub highlighter_overlap: bool,
    pub pen_width_index: usize,
    pub pen_width: f32,
    pub pen_alpha: u8,
    pub laser_fade_time: f32,
    pub laser_fade_speed: f32,
    pub hovered_close: bool,
}

impl Default for PenPalettePopupState {
    fn default() -> Self {
        Self {
            visible: false,
            dark: false,
            tab: PenPaletteTab::DefaultPen,
            pen_style: PenStyle::RealTime,
            nib_mode: false,
            ink_to_shape: false,
            highlighter_overlap: false,
            pen_width_index: 2,
            pen_width: 5.0,
            pen_alpha: 255,
            laser_fade_time: 3.0,
            laser_fade_speed: 1.0,
            hovered_close: false,
        }
    }
}

const PEN_WIDTH_PRESETS: [f32; 5] = [4.0, 7.0, 10.0, 14.0, 18.0];
const PEN_WIDTH_LABELS: [&str; 5] = ["1", "2.5", "5", "10", "17.5"];

/// 渲染笔颜色面板弹窗
pub fn render_pen_palette_popup(
    state: &PenPalettePopupState,
    cx: &mut Context<PenPalettePopupState>,
) -> gpui::AnyElement {
    if !state.visible {
        return div().into_any_element();
    }

    let dark = state.dark;
    let fg = Theme::ink(dark);
    let muted = Theme::muted(dark);
    let bg = if dark { rgba(0x1c222bff) } else { rgba(0xf5f7faff) };
    let border = Theme::toolbar_border(dark);
    let accent = Theme::accent(dark);

    let close_btn = div()
        .id("pen-palette-close")
        .w(px(24.)).h(px(24.))
        .flex().items_center().justify_center()
        .rounded(px(6.))
        .child(
            svg().data("M6 18L18 6M6 6l12 12".as_bytes())
                .w(px(14.)).h(px(14.))
                .text_color(muted)
                .flex_none()
        )
        .on_hover(cx.listener(|this, hovering, _w, cx| {
            this.hovered_close = *hovering;
            cx.notify();
        }))
        .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| {
            this.visible = false;
            cx.notify();
        }))
        .into_any_element();

    let panel = div()
        .id("pen-palette-popup")
        .absolute()
        .top(px(20.)).right(px(20.))
        .w(px(280.))
        .flex().flex_col().items_stretch().gap(px(10.))
        .p(px(12.))
        .bg(bg)
        .border_1().border_color(border)
        .rounded(px(10.))
        .shadow_2xl()
        .child(
            div()
                .text_size(px(12.))
                .text_color(fg)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child("笔颜色设置")
        )
        .child(
            div().flex().items_center().gap(px(6.))
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(if matches!(state.tab, PenPaletteTab::DefaultPen) { accent } else { muted })
                        .child("普通笔")
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(if matches!(state.tab, PenPaletteTab::HighlighterPen) { accent } else { muted })
                        .child("荧光笔")
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(if matches!(state.tab, PenPaletteTab::LaserPen) { accent } else { muted })
                        .child("激光笔")
                )
        )
        .child(
            div()
                .text_size(px(10.))
                .text_color(fg)
                .child(format!("宽度: {}", PEN_WIDTH_LABELS[state.pen_width_index]))
        )
        .child(
            div()
                .text_size(px(10.))
                .text_color(fg)
                .child(format!("透明度: {}%", state.pen_alpha))
        )
        .child(close_btn)
        .into_any_element();

    panel.into_any_element()
}
