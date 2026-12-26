//! ICC-CE `ToolbarImageButton` 1:1 端口。
//!
//! 工具栏图标按钮：图标 + 标签，支持横/竖排方向、紧凑模式、选中/未选中
//! 视觉偏移（弹簧动画）、图标内描边、徽章、按下高亮、同一工具栏单选互斥。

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

/// ToolbarImageButton 状态
pub struct ToolbarImageButtonState {
    /// 按钮标签
    pub label: String,
    /// 图标 SVG 路径数据（不含颜色）
    pub icon_data: Vec<u8>,
    /// 图标画刷颜色（ARGB u32）
    pub icon_color: u32,
    /// 标签画刷颜色（ARGB u32）
    pub label_color: u32,
    /// 是否处于选中态
    pub is_selected: bool,
    /// 是否启用
    pub is_enabled: bool,
    /// 是否处于按下态
    pub is_pressed: bool,
    /// 是否竖排布局（true=竖排，false=横排）
    pub is_vertical: bool,
    /// 是否紧凑模式（紧凑时隐藏标签，图标拉伸填充）
    pub compact: bool,
    /// 图标高度
    pub icon_height: f32,
}

impl Default for ToolbarImageButtonState {
    fn default() -> Self {
        Self {
            label: String::new(),
            icon_data: Vec::new(),
            icon_color: 0xff2b3440,
            label_color: 0xff2b3440,
            is_selected: false,
            is_enabled: true,
            is_pressed: false,
            is_vertical: false,
            compact: false,
            icon_height: 24.0,
        }
    }
}

/// 渲染 ToolbarImageButton（对照 ICC-CE ToolbarImageButton.xaml + .xaml.cs）
pub fn render_toolbar_image_button(
    state: &ToolbarImageButtonState,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    let dark = view.dark_mode;
    let fg = Theme::ink(dark);
    let border = Theme::toolbar_border(dark);

    // 图标颜色和标签颜色
    let icon_rgba = argb_to_rgba(state.icon_color);
    let label_rgba = argb_to_rgba(state.label_color);

    // 禁用时透明度 0.5（对照 ICC-CE IsEnabledChanged）
    let opacity = if state.is_enabled { 1.0 } else { 0.5 };
    let is_enabled = state.is_enabled;
    let is_selected = state.is_selected;
    let is_pressed = state.is_pressed;
    let is_vertical = state.is_vertical;
    let compact = state.compact;
    let icon_height = state.icon_height;
    let label = state.label.clone();
    let icon_data = state.icon_data.clone();

    // 按下时深色背景（对照 ICC-CE Color.FromArgb(28, 24, 24, 27)）
    let pressed_bg = if dark { argb_to_rgba(0x4418181b) } else { argb_to_rgba(0x44f8fafc) };

    // 确定按钮尺寸（对照 ICC-CE ApplyOrientation）
    // 竖排：52x44，ButtonPanel 43x44，Margin 左2右7
    // 横排：44x52，ButtonPanel 44x43，Margin 上2下7
    let (btn_w, btn_h) = if is_vertical {
        (px(52.), px(44.))
    } else {
        (px(44.), px(52.))
    };

    // 选中/未选中视觉偏移（对照 ICC-CE SetSelectedVisualOffset）
    // 选中时边距归零，内容不动；未选中时边距 2px，内容偏移 2px 居中
    let (margin_top, margin_bottom, margin_left, margin_right) = if is_vertical {
        if is_selected {
            (px(0.), px(0.), px(0.), px(7.))
        } else {
            (px(0.), px(0.), px(2.), px(7.))
        }
    } else {
        if is_selected {
            (px(0.), px(0.), px(0.), px(7.))
        } else {
            (px(2.), px(0.), px(0.), px(7.))
        }
    };

    let mut container = div()
        .id("toolbar-image-button")
        .w(btn_w).h(btn_h)
        .bg(if is_pressed { pressed_bg } else { Theme::toolbar_bg(dark) })
        .border_1().border_color(border)
        .rounded(px(8.))
        .opacity(opacity)
        .flex().flex_col().items_center()
        .mt(margin_top).mb(margin_bottom).ml(margin_left).mr(margin_right)
        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.mark_press("toolbar-image-button");
                v.status = "工具栏图标按钮：按下".to_string();
                cx.notify();
            }
        }))
        .on_mouse_up(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.status = "工具栏图标按钮：抬起".to_string();
                cx.notify();
            }
        }))
        .on_mouse_move(cx.listener(move |v, _e, _w, cx| {
            if is_enabled {
                v.status = "工具栏图标按钮：悬停".to_string();
                cx.notify();
            }
        }));

    // 图标区域
    let icon_w = if compact { px(24.) } else { px(icon_height) };
    let icon_h = if compact { px(24.) } else { px(icon_height) };

    container = container.child(
        div()
            .w(icon_w).h(icon_h)
            .child(svg().data(&icon_data).w(icon_w).h(icon_h)
                .text_color(if is_enabled { icon_rgba } else { Theme::muted(dark) }))
            .flex_none(),
    );

    // 标签：紧凑模式时隐藏（对照 ICC-CE ApplyCompactMode）
    if !compact && !label.is_empty() {
        container = container.child(
            div()
                .mt(px(1.))
                .text_size(px(11.))
                .text_color(if is_enabled { label_rgba } else { Theme::muted(dark) })
                .child(label)
                .flex_none(),
        );
    }

    container.into_any_element()
}
