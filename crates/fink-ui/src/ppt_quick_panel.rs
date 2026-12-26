//! ICC-CE PPTQuickPanel 1:1 复刻
//!
//! PPT 侧滑快捷面板：左侧箭头展开/折叠（Timeline 动画）、
//! WinMM 主音量/静音（复用 fink_platform::audio）、音量图标三态（静音/低/高）、
//! 音量滑块（分段条 + +/- 微调）、PPT 图片关联到当前幻灯页并随翻页显隐、
//! 插入图片/截图/放大镜入口。
//!
//! 对照 ICC-CE `PPTQuickPanel.xaml.cs`。

use gpui::{
    div, prelude::*, px, rgba, svg, Context, MouseButton, Rgba,
};
use crate::animation::{GlowPulse, Timeline};
use crate::canvas_view::CanvasView;
use crate::icons::{icon, icon_filled};
use crate::theme::{Theme, PALETTE};

/// Rgba → u32 (0xRRGGBB)，供 icon() 使用（icon 期望 u32 颜色）
fn rgba_to_u32(color: Rgba) -> u32 {
    let r = (color.r * 255.0).round() as u32;
    let g = (color.g * 255.0).round() as u32;
    let b = (color.b * 255.0).round() as u32;
    (r << 16) | (g << 8) | b
}

/// PPT 快捷面板状态
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PptQuickPanelState {
    /// 折叠：只露出左侧箭头
    Collapsed,
    /// 展开：滑出完整面板
    Expanded,
}

/// 面板布局
pub struct PptQuickPanel {
    pub state: PptQuickPanelState,
    /// 展开/折叠动画
    pub anim: Timeline,
    /// 当前音量百分比 0..=100
    pub volume: u32,
    /// 是否静音
    pub muted: bool,
    /// 当前 PPT 页关联的图片数量（本会话计数，用于显示）
    pub ppt_image_count: usize,
    /// 放大镜是否开启
    pub magnifier_open: bool,
}

impl PptQuickPanel {
    pub fn new() -> Self {
        // 启动时读取系统音量
        let volume = fink_platform::get_volume().unwrap_or(0);
        let muted = fink_platform::is_muted().unwrap_or(false);
        Self {
            state: PptQuickPanelState::Collapsed,
            anim: Timeline::new(crate::animation::PANEL_DURATION_MS),
            volume: volume.clamp(0, 100),
            muted,
            ppt_image_count: 0,
            magnifier_open: false,
        }
    }

    pub fn toggle(&mut self, now_ms: f64) {
        match self.state {
            PptQuickPanelState::Collapsed => {
                self.state = PptQuickPanelState::Expanded;
                self.anim.expand(now_ms);
            }
            PptQuickPanelState::Expanded => {
                self.state = PptQuickPanelState::Collapsed;
                self.anim.collapse(now_ms);
            }
        }
    }

    pub fn eased(&self) -> crate::animation::Eased {
        self.anim.current()
    }

    /// 刷新系统音量显示（由 poll_pointer 定时调用）
    pub fn refresh_volume(&mut self) {
        self.volume = fink_platform::get_volume().unwrap_or(0);
        self.volume = self.volume.clamp(0, 100);
        self.muted = fink_platform::is_muted().unwrap_or(false);
    }

    /// 设置音量（0..=100），取消静音
    pub fn set_volume(&mut self, v: u32) {
        let v = v.clamp(0, 100);
        self.volume = v;
        let _ = fink_platform::set_volume(v);
        if v > 0 {
            let _ = fink_platform::set_mute(false);
            self.muted = false;
        }
    }

    /// 音量增减（步长 5）
    pub fn adjust_volume(&mut self, delta: i32) {
        let n = self.volume as i32 + delta;
        self.set_volume(n.max(0).min(100) as u32);
    }

    /// 切换静音
    pub fn toggle_mute(&mut self) {
        let _ = fink_platform::set_mute(!self.muted);
        self.muted = !self.muted;
    }

    /// 音量图标名
    pub fn volume_icon(&self) -> &'static str {
        if self.muted || self.volume == 0 {
            "volume_off"
        } else if self.volume < 50 {
            "volume_low"
        } else {
            "volume_high"
        }
    }
}

/// 音量分段滑块：共 20 段，点击段落设定音量
fn volume_slider_panel(
    panel: &PptQuickPanel,
    dark: bool,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    let segments = 20;
    let active_seg = (panel.volume as f32 / 100.0 * segments as f32).round() as usize;
    let mut row = div().flex().items_center().gap(px(2.));
    for i in 0..segments {
        let active = i < active_seg;
        let press_id = format!("volseg-{}", i);
        row = row.child(
            div()
                .id(press_id.clone())
                .w(px(12.))
                .h(px(6.))
                .rounded(px(2.))
                .bg(if active {
                    Theme::accent(dark)
                } else if panel.muted {
                    rgba(0x44_44_44_ff)
                } else {
                    Theme::toolbar_border(dark)
                })
                .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                    v.mark_press(&press_id);
                    let vol = ((i + 1) as f32 / segments as f32 * 100.0).round() as u32;
                    v.ppt_set_volume(vol, cx);
                    cx.notify();
                }))
                .into_any_element(),
        );
    }
    row.into_any_element()
}

/// 音量区块
fn volume_block(
    panel: &PptQuickPanel,
    dark: bool,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    let fg = if panel.muted { rgba(0xc0_392b_ff) } else { Theme::ink(dark) };
    let fg_u32 = rgba_to_u32(fg);
    let mute_data = icon(panel.volume_icon(), fg_u32);
    let press_id = "ppt-volume-mute".to_string();
    let down_id = "ppt-volume-down".to_string();
    let up_id = "ppt-volume-up".to_string();
    let down_data = icon("chevron_down", fg_u32);
    let up_data = icon("chevron_up", fg_u32);

    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .w(px(36.))
                        .h(px(36.))
                        .rounded(px(6.))
                        .bg(if panel.muted {
                            Theme::selected_tool_bg(dark)
                        } else {
                            rgba(0x00_00_00_00)
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(svg().data(&mute_data).w(px(18.)).h(px(18.)).text_color(fg).flex_none())
                        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                            v.mark_press(&press_id);
                            v.ppt_toggle_mute(cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(
                            div()
                                .w(px(24.))
                                .h(px(24.))
                                .rounded(px(4.))
                                .bg(Theme::selected_tool_bg(dark))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(svg().data(&down_data).w(px(10.)).h(px(10.)).text_color(fg).flex_none())
                                .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                                    v.mark_press(&down_id);
                                    v.ppt_adjust_volume(-5, cx);
                                    cx.notify();
                                }))
                                .into_any_element(),
                        )
                        .child(
                            div()
                                .text_size(px(14.))
                                .text_color(Theme::ink(dark))
                                .child(format!("{}%", panel.volume))
                        )
                        .child(
                            div()
                                .w(px(24.))
                                .h(px(24.))
                                .rounded(px(4.))
                                .bg(Theme::selected_tool_bg(dark))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(svg().data(&up_data).w(px(10.)).h(px(10.)).text_color(fg).flex_none())
                                .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                                    v.mark_press(&up_id);
                                    v.ppt_adjust_volume(5, cx);
                                    cx.notify();
                                }))
                                .into_any_element(),
                        ),
                )
                .into_any_element(),
        )
        .child(div().text_size(px(11.)).text_color(Theme::muted(dark)).child("主音量"))
        .child(volume_slider_panel(panel, dark, view, cx))
        .into_any_element()
}

/// PPT 图片关联区块
fn ppt_images_block(
    panel: &PptQuickPanel,
    dark: bool,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    let press_insert = "ppt-insert-image".to_string();
    let press_screenshot = "ppt-insert-screenshot".to_string();
    let press_clear = "ppt-clear-images".to_string();

    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(8.))
        .child(div().text_size(px(13.)).text_color(Theme::accent(dark)).font_weight(gpui::FontWeight::SEMIBOLD).child("PPT 图片关联"))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(div().text_size(px(12.)).text_color(Theme::ink(dark)).child("当前页图片"))
                .child(div().text_size(px(12.)).text_color(Theme::muted(dark)).child(format!("{} 张", panel.ppt_image_count)))
                .into_any_element(),
        )
        .child(
            div()
                .flex()
                .gap(px(6.))
                .child(
                    div()
                        .px(px(10.))
                        .py(px(5.))
                        .rounded(px(6.))
                        .bg(Theme::accent(dark))
                        .text_size(px(12.))
                        .text_color(gpui::rgb(0xffffff))
                        .child("插入图片")
                        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                            v.mark_press(&press_insert);
                            v.status = "PPT：插入图片入口（文件选择）".to_string();
                            cx.notify();
                        }))
                        .into_any_element(),
                )
                .child(
                    div()
                        .px(px(10.))
                        .py(px(5.))
                        .rounded(px(6.))
                        .bg(Theme::toolbar_bg(dark))
                        .border_1()
                        .border_color(Theme::toolbar_border(dark))
                        .text_size(px(12.))
                        .text_color(Theme::muted(dark))
                        .child("截图插入")
                        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                            v.mark_press(&press_screenshot);
                            v.take_screenshot(cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                )
                .child(
                    div()
                        .px(px(10.))
                        .py(px(5.))
                        .rounded(px(6.))
                        .bg(rgba(0x00_00_00_00))
                        .border_1()
                        .border_color(Theme::toolbar_border(dark))
                        .text_size(px(12.))
                        .text_color(rgba(0xc0_392b_ff))
                        .child("清空本页")
                        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                            v.mark_press(&press_clear);
                            v.ppt_clear_images(cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
        )
        .into_any_element()
}

/// 放大镜/其它区块
fn magnifier_block(
    panel: &PptQuickPanel,
    dark: bool,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    let press_id = "ppt-magnifier".to_string();
    let fg = Theme::ink(dark);
    let fg_u32 = rgba_to_u32(fg);
    let mag_data = icon("magnifier", fg_u32);

    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .w(px(36.))
                        .h(px(36.))
                        .rounded(px(6.))
                        .bg(if panel.magnifier_open {
                            Theme::selected_tool_bg(dark)
                        } else {
                            rgba(0x00_00_00_00)
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(svg().data(&mag_data).w(px(16.)).h(px(16.)).text_color(fg).flex_none())
                        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                            v.mark_press(&press_id);
                            v.ppt_toggle_magnifier(cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(Theme::ink(dark))
                        .child(if panel.magnifier_open { "放大镜：开" } else { "放大镜：关" })
                )
                .into_any_element(),
        )
        .into_any_element()
}

/// 分段标题
fn ppt_section(title: &'static str, dark: bool) -> gpui::AnyElement {
    div()
        .mt(px(10.))
        .mb(px(4.))
        .text_size(px(12.))
        .text_color(Theme::accent(dark))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .child(title)
        .into_any_element()
}

/// 渲染 PPT 快捷面板（右侧滑出，仅 PPT 放映时显示）
pub fn render_ppt_quick_panel(
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
    panel: &PptQuickPanel,
) -> gpui::AnyElement {
    let dark = view.dark_mode;
    let eased = panel.eased();
    // 折叠时宽度只剩箭头（44px），展开时 340px；width 随 eased.value 0->1 插值
    let width = if panel.state == PptQuickPanelState::Collapsed {
        44.0 + (340.0 - 44.0) * (1.0 - eased.value)
    } else {
        44.0 + (340.0 - 44.0) * eased.value
    };
    let show_content = eased.value > 0.02;

    let arrow_angle = if panel.state == PptQuickPanelState::Expanded { 0.0 } else { 180.0 };

    let fg = Theme::ink(dark);
    let fg_u32 = rgba_to_u32(fg);
    let arrow_data = icon("chevron_left", fg_u32);

    div()
        .absolute()
        .top(px(0.))
        .right(px(0.))
        .bottom(px(0.))
        .w(px(width.max(44.0) as f32))
        .bg(Theme::toolbar_bg(dark))
        .border_1()
        .border_color(Theme::toolbar_border(dark))
        .rounded(px(12.))
        .shadow_2xl()
        .opacity(eased.opacity as f32)
        .flex()
        .flex_col()
        .child(
            // 左侧箭头：点击展开/折叠
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .py(px(14.))
                .border_b_1()
                .border_color(Theme::toolbar_border(dark))
                .bg(Theme::toolbar_bg(dark))
                .child(
                    div()
                        .id("ppt-quick-arrow".to_string())
                        .w(px(36.))
                        .h(px(36.))
                        .rounded(px(6.))
                        .bg(Theme::selected_tool_bg(dark))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            // 简单箭头：折叠时指向右（展开），展开时指向左（折叠）
                            svg()
                                .data(&arrow_data)
                                .w(px(12.))
                                .h(px(12.))
                                .text_color(fg)
                                .flex_none(),
                        )
                        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                            v.ppt_toggle_quick_panel(cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                )
                .into_any_element(),
        )
        .child(
            if show_content {
                div()
                    .flex_1()
                    .flex_auto()
                    .p(px(14.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(ppt_section("音量", dark))
                    .child(volume_block(panel, dark, view, cx))
                    .child(ppt_section("图片", dark))
                    .child(ppt_images_block(panel, dark, view, cx))
                    .child(ppt_section("工具", dark))
                    .child(magnifier_block(panel, dark, view, cx))
                    .into_any_element()
            } else {
                div().into_any_element()
            },
        )
        .into_any_element()
}
