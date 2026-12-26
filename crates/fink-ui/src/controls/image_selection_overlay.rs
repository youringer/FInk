//! 图片/元素选择叠加层（端口自 ICC-CE ImageSelectionOverlay）
//! - 四个角调整大小手柄（TopLeft/TopRight/BottomLeft/BottomRight）
//! - 旋转手柄 + 旋转连线
//! - 移动表面（拖拽整体）
//! - 元素模式 / 笔画模式（元素模式显示框架和手柄，笔画模式隐藏）
//! - 触摸与鼠标互斥，防止触摸屏合成鼠标事件导致抖动
//!
//! 注：GPUI 无原生触摸/鼠标捕获 API，实际交互由宿主（fink-app）按需驱动，
//! 本控件只负责 UI 渲染与交互事件回传。

use gpui::{
    div, prelude::*, px, rgba, Context, MouseButton,
};
use crate::theme::Theme;

/// 调整大小的角
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ImageResizeCorner {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// 选择叠加层模式
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SelectionOverlayMode {
    #[default]
    Element,
    Stroke,
}

/// 调整大小增量事件
pub struct ImageResizeDeltaEvent {
    pub corner: ImageResizeCorner,
    pub canvas_delta: (f32, f32),
    pub lock_aspect_ratio: bool,
}

/// 移动增量事件
pub struct ImageMoveDeltaEvent {
    pub canvas_delta: (f32, f32),
}

/// 旋转增量事件
pub struct ImageRotateDeltaEvent {
    pub angle_delta: f32,
}

/// 选择叠加层状态
pub struct ImageSelectionOverlayState {
    pub mode: SelectionOverlayMode,
    pub center: (f32, f32),        // 画布中心
    pub width: f32,
    pub height: f32,
    pub rotation_angle: f32,       // 角度
    pub is_resizing: bool,
    pub is_rotating: bool,
    pub is_moving: bool,
    pub active_corner: Option<ImageResizeCorner>,
    pub hovered_corner: Option<ImageResizeCorner>,
    pub hovered_rotation: bool,
    pub hovered_move: bool,
    pub dark: bool,
}

impl Default for ImageSelectionOverlayState {
    fn default() -> Self {
        Self {
            mode: SelectionOverlayMode::Element,
            center: (0.0, 0.0),
            width: 200.0,
            height: 150.0,
            rotation_angle: 0.0,
            is_resizing: false,
            is_rotating: false,
            is_moving: false,
            active_corner: None,
            hovered_corner: None,
            hovered_rotation: false,
            hovered_move: false,
            dark: false,
        }
    }
}

const HANDLE_SIZE: f32 = 12.0;
const ROTATION_HANDLE_HIT_SIZE: f32 = 28.0;
const ROTATION_HANDLE_OFFSET: f32 = 28.0;

fn handle_color(dark: bool, hovered: bool) -> gpui::Rgba {
    if hovered { rgba(0xffffffff) } else { rgba(0xffffff) }
}

fn frame_color(dark: bool) -> u32 {
    if dark { 0x22d3a9 } else { 0x22d3a9 }
}

/// 渲染选择叠加层
pub fn render_image_selection_overlay(
    state: &ImageSelectionOverlayState,
    cx: &mut Context<ImageSelectionOverlayState>,
) -> gpui::AnyElement {
    let dark = state.dark;
    let frame = frame_color(dark);
    let handle_hover = |hovered: bool| -> gpui::Rgba { if hovered { rgba(0xffffffff) } else { rgba(0xffffff) } };

    let left = state.center.0 - state.width / 2.0;
    let top = state.center.1 - state.height / 2.0;
    let h = HANDLE_SIZE / 2.0;
    let rh = ROTATION_HANDLE_HIT_SIZE / 2.0;
    let mid_x = state.width / 2.0;

    // 旋转连线（从顶边中心向上延伸）
    let rotation_line = div()
        .absolute()
        .left(px(mid_x)).top(px(0.))
        .w(px(1.5)).h(px(ROTATION_HANDLE_OFFSET))
        .bg(rgba(frame))
        .flex_none()
        .into_any_element();

    // 旋转手柄
    let rotation_handle = div()
        .id("rotation-handle")
        .absolute()
        .left(px(mid_x - rh)).top(px(-ROTATION_HANDLE_OFFSET - rh))
        .w(px(ROTATION_HANDLE_HIT_SIZE)).h(px(ROTATION_HANDLE_HIT_SIZE))
        .bg(rgba(0x00000000))
        .rounded(px(ROTATION_HANDLE_HIT_SIZE / 2.0))
        .child(
            div()
                .w(px(14.)).h(px(14.))
                .bg(rgba(frame))
                .rounded(px(7.))
                .border_1().border_color(rgba(frame))
                .flex_none()
        )
        .on_hover(cx.listener(|this, hovering, _w, cx| {
            this.hovered_rotation = *hovering;
            cx.notify();
        }))
        .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| {
            this.is_rotating = true;
            cx.notify();
        }))
        .into_any_element();

    // 四个角手柄
    let corner = |name: &str, corner: ImageResizeCorner, x: f32, y: f32, hovered: bool| {
        let is_active = state.active_corner == Some(corner);
        div()
            .id(format!("handle-{}", name))
            .absolute()
            .left(px(x)).top(px(y))
            .w(px(HANDLE_SIZE)).h(px(HANDLE_SIZE))
            .bg(handle_hover(hovered))
            .border_1().border_color(rgba(frame))
            .rounded(px(HANDLE_SIZE / 2.0))
            .flex_none()
            .on_hover(cx.listener(move |this, hovering, _w, cx| {
                this.hovered_corner = if *hovering { Some(corner) } else { None };
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _ev, _w, cx| {
                this.is_resizing = true;
                this.active_corner = Some(corner);
                cx.notify();
            }))
            .into_any_element()
    };

    let tl = corner("tl", ImageResizeCorner::TopLeft, -h, -h, state.hovered_corner == Some(ImageResizeCorner::TopLeft));
    let tr = corner("tr", ImageResizeCorner::TopRight, state.width - h, -h, state.hovered_corner == Some(ImageResizeCorner::TopRight));
    let bl = corner("bl", ImageResizeCorner::BottomLeft, -h, state.height - h, state.hovered_corner == Some(ImageResizeCorner::BottomLeft));
    let br = corner("br", ImageResizeCorner::BottomRight, state.width - h, state.height - h, state.hovered_corner == Some(ImageResizeCorner::BottomRight));

    // 移动表面（覆盖整个区域，用于拖拽整体）
    let move_surface = div()
        .id("move-surface")
        .absolute()
        .left(px(0.)).top(px(0.))
        .w(px(state.width)).h(px(state.height))
        .bg(rgba(0x00000000))
        .flex_none()
        .on_hover(cx.listener(|this, hovering, _w, cx| {
            this.hovered_move = *hovering;
            cx.notify();
        }))
        .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| {
            this.is_moving = true;
            cx.notify();
        }))
        .into_any_element();

    // 框架边框
    let frame_border = if state.mode == SelectionOverlayMode::Element {
        div()
            .id("frame-border")
            .absolute()
            .left(px(0.)).top(px(0.))
            .w(px(state.width)).h(px(state.height))
            .border_1().border_color(rgba(frame))
            .bg(rgba(0x00000000))
            .flex_none()
            .into_any_element()
    } else {
        div().into_any_element()
    };

    let overlay = div()
        .id("image-selection-overlay")
        .absolute()
        .left(px(left)).top(px(top))
        .w(px(state.width)).h(px(state.height))
        .bg(rgba(0x00000000))
        .child(frame_border)
        .child(move_surface)
        .child(rotation_line)
        .child(rotation_handle)
        .child(tl).child(tr).child(bl).child(br)
        .into_any_element();

    overlay.into_any_element()
}
