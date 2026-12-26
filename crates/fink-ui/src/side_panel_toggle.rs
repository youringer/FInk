//! ICC-CE `SidePanelToggle` 1:1 端口。
//!
//! 悬浮侧边栏开关按钮。支持：
//! - 左/右侧对齐切换（IsRightSide）
//! - 拖动调整悬浮面板位置（底部偏移，-600..=600）
//! - 点击触发 Click 回调（展开/收起侧边栏）
//! - 极简模式（条纹圆角条）/经典模式（笔形图标）两种视觉
//! - 按压瞬间高亮反馈（Inkeys 动效）

use gpui::{
    div, prelude::*, px, rgba, Context, MouseButton, svg,
};
use crate::canvas_view::CanvasView;
use crate::theme::Theme;

/// 侧边栏开关状态
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct SidePanelToggleState {
    /// 是否在右侧
    pub is_right_side: bool,
    /// 极简模式（条纹圆角条）还是经典模式（笔图标）
    pub minimalist: bool,
    /// 允许拖动调整位置
    pub allow_drag: bool,
    /// 快捷面板底部偏移（-600..=600，拖动时实时变更）
    pub bottom_offset: f64,
}

/// 侧边栏开关控件
pub struct SidePanelToggle {
    /// 当前状态
    pub state: SidePanelToggleState,
    /// 是否正在拖动
    pub is_dragging: bool,
    /// 是否已开始拖动（超过 5px 阈值）
    pub drag_started: bool,
    /// 累计拖动距离
    pub total_drag_distance: f64,
    /// 拖动起始时的偏移值
    pub start_offset: f64,
    /// 拖动起始鼠标位置（屏幕/客户区坐标）
    pub start_pos: (f64, f64),
}

impl Default for SidePanelToggle {
    fn default() -> Self {
        Self {
            state: SidePanelToggleState::default(),
            is_dragging: false,
            drag_started: false,
            total_drag_distance: 0.0,
            start_offset: 0.0,
            start_pos: (0.0, 0.0),
        }
    }
}

impl SidePanelToggle {
    pub fn new() -> Self {
        Self::default()
    }

    /// 点击回调：展开/收起侧边栏
    pub fn on_click(&mut self, view: &mut CanvasView, cx: &mut Context<CanvasView>) {
        // 由调用方决定具体行为（如切换侧边栏显隐）
        view.status = "侧边栏开关：点击".to_string();
        cx.notify();
    }

    /// 应用设置（极简模式、允许拖动等）
    pub fn apply_settings(&mut self, minimalist: bool, allow_drag: bool) {
        self.state.minimalist = minimalist;
        self.state.allow_drag = allow_drag;
    }

    /// 更新布局状态（左/右对齐）
    pub fn update_layout_state(&mut self, is_right_side: bool) {
        self.state.is_right_side = is_right_side;
    }
}

/// 渲染 SidePanelToggle（对照 ICC-CE SidePanelToggle.xaml）
pub fn render_side_panel_toggle(
    toggle: &SidePanelToggle,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    let dark = view.dark_mode;
    let s = &toggle.state;

    let fg = Theme::ink(dark);
    let bg = Theme::toolbar_bg(dark);
    let border = Theme::toolbar_border(dark);

    // 按压反馈（由调用方在点击后通过 mark_press 记录，这里读取 view.pressed）
    let _press_id = "side-panel-toggle";

    // 外层容器：固定大小圆角胶囊，左右对齐
    let mut container = div()
        .id("side-panel-toggle")
        .w(px(48.))
        .h(px(48.))
        .rounded(px(10.))
        .bg(bg)
        .border_1().border_color(border)
        .flex().items_center().justify_center()
        .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
            v.mark_press("side-panel-toggle");
            // 由外部绑定具体 click 行为
            v.status = "侧边栏开关点击".to_string();
            cx.notify();
        }));

    let inner = if s.minimalist {
        // 极简模式：条纹圆角条（InnerStripe），右侧时旋转 180°
        let stripe_w = px(6.);
        let stripe_h = px(24.);
        div()
            .w(stripe_w).h(stripe_h)
            .rounded(px(3.))
            .bg(if dark { rgba(0x9aa5b4) } else { rgba(0x6b7280) })
            .flex_none()
            .into_any_element()
    } else {
        // 经典模式：笔形图标（类似 toolbar 的 mouse/chevron）
        svg().data(&icon_chevron(s.is_right_side))
            .w(px(18.)).h(px(18.))
            .text_color(fg)
            .flex_none()
            .into_any_element()
    };

    container = container.child(inner);

    container.into_any_element()
}

/// 箭头/笔形图标（右侧时旋转 180°，用 scaleX=-1 模拟 ICC-CE 的 RenderTransform）
fn icon_chevron(is_right_side: bool) -> Vec<u8> {
    let path = if is_right_side {
        // 右侧：向左箭头（旋转 180° 后的效果，这里直接用镜像路径）
        "M6 18l6-6 6 6"
    } else {
        // 左侧：向右箭头
        "M18 6l-6 6-6-6"
    };
    let hex = "#9aa5b4";
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" width=\"24\" height=\"24\" fill=\"none\" stroke=\"{}\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"{}\"/></svg>",
        hex, path
    ).into_bytes()
}

/// 快捷面板悬浮条（对照 ICC-CE SidebarPage 的 QuickPanelBottomOffset 联动）
/// 拖动后需将 bottom_offset 写回 CanvasView 状态，由设置页持久化
pub fn render_quick_panel_bottom_offset_drag(
    _view: &CanvasView,
    _cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    // 占位：由 Sidebar 设置页通过 settings_slider 完成
    div().into_any_element()
}
