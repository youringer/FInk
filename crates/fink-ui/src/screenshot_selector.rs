//! ICC-CE ScreenshotSelectorWindow 1:1 复刻（GPUI 全屏覆盖层版）
//!
//! 区域截图选择器：矩形选区、手绘选区、全屏截图、选区尺寸显示、
//! 半透明遮罩、控制点调整（8 个控制点拖拽缩放/移动）、
//! 空白双击全选、Esc 取消 / Enter 确认。
//!
//! 对照 ICC-CE `ScreenshotSelectorWindow.xaml.cs`。
//!
//! 注意：GPUI 窗口尺寸必须在 open_window 时一次性确定，无法运行时改尺寸，
//! 因此本选择器作为主画布上的全屏覆盖层渲染，而非独立顶级窗口。

use gpui::{
    div, prelude::*, px, rgba, Context, MouseButton, Rgba, Radians, Transformation,
};
use crate::canvas_view::CanvasView;
use crate::theme::Theme;

/// 控制点类型
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlPointType {
    None,
    TopLeft, TopRight, BottomLeft, BottomRight,
    Top, Bottom, Left, Right,
    Move,
    Rotate,
}

/// 控制点绘制半径（屏幕像素），命中测试以此为半径
const CONTROL_POINT_SIZE: f32 = 8.0;
/// 命中测试额外容差
const CONTROL_POINT_HIT_RADIUS: f32 = 6.0;

/// 矩形（画布坐标）
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f32, pub y: f32, pub w: f32, pub h: f32,
}

impl Rect {
    pub fn right(&self) -> f32 { self.x + self.w }
    pub fn bottom(&self) -> f32 { self.y + self.h }
    pub fn center(&self) -> (f32, f32) { (self.x + self.w / 2.0, self.y + self.h / 2.0) }

    /// 控制点中心位置（屏幕坐标）
    pub fn control_point_pos(&self, tp: ControlPointType) -> (f32, f32) {
        match tp {
            ControlPointType::TopLeft => (self.x, self.y),
            ControlPointType::TopRight => (self.right(), self.y),
            ControlPointType::BottomLeft => (self.x, self.bottom()),
            ControlPointType::BottomRight => (self.right(), self.bottom()),
            ControlPointType::Top => (self.center().0, self.y),
            ControlPointType::Bottom => (self.center().0, self.bottom()),
            ControlPointType::Left => (self.x, self.center().1),
            ControlPointType::Right => (self.right(), self.center().1),
            _ => self.center(),
        }
    }
}

/// 截图选择器状态
pub struct ScreenshotSelector {
    /// 选择器是否打开
    pub open: bool,
    /// 是否处于手绘模式（false = 矩形模式）
    pub is_freehand: bool,
    /// 是否正在拖拽选区
    pub is_selecting: bool,
    /// 是否处于控制点调整模式
    pub is_adjusting: bool,
    /// 是否正在移动整个选区
    pub is_moving: bool,
    /// 拖拽起点
    pub start_point: (f32, f32),
    /// 当前鼠标点
    pub current_point: (f32, f32),
    /// 上次鼠标位置（用于控制点拖拽增量）
    pub last_mouse_position: (f32, f32),
    /// 手绘路径点
    pub freehand_points: Vec<(f32, f32)>,
    /// 当前选区矩形
    pub current_selection: Option<Rect>,
    /// 当前活动的控制点
    pub active_control_point: ControlPointType,
    /// 手绘路径（优化后）
    pub selected_path: Option<Vec<(f32, f32)>>,
    /// 最终选区（屏幕坐标：x, y, w, h），供 confirm 截图使用
    pub selected_area: Option<(i32, i32, u32, u32)>,
    /// 选区旋转角度（弧度，0 = 不旋转）
    pub rotation: f32,
}

impl ScreenshotSelector {
    pub fn new() -> Self {
        Self {
            open: false,
            is_freehand: false,
            is_selecting: false,
            is_adjusting: false,
            is_moving: false,
            start_point: (0.0, 0.0),
            current_point: (0.0, 0.0),
            last_mouse_position: (0.0, 0.0),
            freehand_points: Vec::new(),
            current_selection: None,
            active_control_point: ControlPointType::None,
            selected_path: None,
            selected_area: None,
            rotation: 0.0,
        }
    }

    /// 重置所有选择状态（切换模式 / 重新开始时调用）
    pub fn reset(&mut self) {
        self.is_selecting = false;
        self.is_adjusting = false;
        self.is_moving = false;
        self.active_control_point = ControlPointType::None;
        self.freehand_points.clear();
        self.current_selection = None;
        self.selected_path = None;
        self.selected_area = None;
    }

    /// 返回最终选区（屏幕坐标）
    pub fn selected_area(&self) -> Option<(i32, i32, u32, u32)> {
        self.selected_area
    }

    /// 判断点 (x, y) 是否落在 rect 的某个控制点上，返回控制点类型
    pub fn control_point_at(&self, x: f32, y: f32) -> Option<ControlPointType> {
        let rect = self.current_selection?;
        let half = CONTROL_POINT_SIZE / 2.0 + CONTROL_POINT_HIT_RADIUS;
        let (cx, cy) = rect.center();

        // 角点优先（角点同时也在边上，先判断角避免歧义）
        for (tp, (px, py)) in [
            (ControlPointType::TopLeft, rect.control_point_pos(ControlPointType::TopLeft)),
            (ControlPointType::TopRight, rect.control_point_pos(ControlPointType::TopRight)),
            (ControlPointType::BottomLeft, rect.control_point_pos(ControlPointType::BottomLeft)),
            (ControlPointType::BottomRight, rect.control_point_pos(ControlPointType::BottomRight)),
            (ControlPointType::Top, rect.control_point_pos(ControlPointType::Top)),
            (ControlPointType::Bottom, rect.control_point_pos(ControlPointType::Bottom)),
            (ControlPointType::Left, rect.control_point_pos(ControlPointType::Left)),
            (ControlPointType::Right, rect.control_point_pos(ControlPointType::Right)),
        ] {
            let (rpx, rpy) = rotate_point(px, py, cx, cy, self.rotation);
            if (x - rpx).abs() <= half && (y - rpy).abs() <= half {
                return Some(tp);
            }
        }

        // 旋转控制点：位于选区上方中点偏移处，围绕中心旋转
        let rot_radius = rect.h.max(1.0) / 2.0 + 24.0;
        let (rot_px, rot_py) = rotate_point(cx + rot_radius, cy, cx, cy, self.rotation);
        if (x - rot_px).abs() <= half && (y - rot_py).abs() <= half {
            return Some(ControlPointType::Rotate);
        }

        None
    }

    /// 鼠标按下：开始新的矩形/手绘选区，或开始控制点调整
    pub fn mouse_down(&mut self, x: f32, y: f32) {
        // 如果正在调整控制点，优先处理调整逻辑
        if self.is_adjusting {
            if let Some(tp) = self.control_point_at(x, y) {
                self.active_control_point = tp;
                self.is_moving = tp == ControlPointType::Move;
                self.last_mouse_position = (x, y);
                self.start_point = (x, y);
                return;
            }
            // 点击选区外：结束调整，重新开始选择
            self.is_adjusting = false;
            self.active_control_point = ControlPointType::None;
        }

        // 如果正在选择，先重置
        if self.is_selecting {
            self.is_selecting = false;
        }

        // 点击在现有选区上的控制点上 → 进入调整模式
        if let Some(rect) = self.current_selection {
            if let Some(tp) = self.control_point_at(x, y) {
                self.active_control_point = tp;
                self.is_adjusting = true;
                self.is_moving = tp == ControlPointType::Move;
                self.last_mouse_position = (x, y);
                self.start_point = (x, y);
                return;
            }
            // 点击选区内部（非控制点）→ 整体移动
            if x >= rect.x && x <= rect.right() && y >= rect.y && y <= rect.bottom() {
                self.active_control_point = ControlPointType::Move;
                self.is_adjusting = true;
                self.is_moving = true;
                self.last_mouse_position = (x, y);
                self.start_point = (x, y);
                return;
            }
        }

        // 否则开始新的矩形/手绘选区
        self.is_selecting = true;
        self.start_point = (x, y);
        self.current_point = (x, y);
        if self.is_freehand {
            self.freehand_points.clear();
            self.freehand_points.push((x, y));
        }
    }

    /// 鼠标移动：更新当前点与选区预览，或拖拽控制点调整大小/位置
    pub fn mouse_move(&mut self, x: f32, y: f32) {
        if self.is_adjusting {
            let dx = x - self.last_mouse_position.0;
            let dy = y - self.last_mouse_position.1;
            self.last_mouse_position = (x, y);

            if let Some(mut rect) = self.current_selection {
                match self.active_control_point {
                    ControlPointType::Move => {
                        rect.x += dx;
                        rect.y += dy;
                    }
                    ControlPointType::TopLeft => {
                        let new_x = (rect.x + dx).min(rect.right() - 5.0);
                        let new_y = (rect.y + dy).min(rect.bottom() - 5.0);
                        rect.w += rect.x - new_x;
                        rect.h += rect.y - new_y;
                        rect.x = new_x;
                        rect.y = new_y;
                    }
                    ControlPointType::TopRight => {
                        let new_right = (rect.right() + dx).max(rect.x + 5.0);
                        let new_y = (rect.y + dy).min(rect.bottom() - 5.0);
                        rect.w = new_right - rect.x;
                        rect.h += rect.y - new_y;
                        rect.y = new_y;
                    }
                    ControlPointType::BottomLeft => {
                        let new_x = (rect.x + dx).min(rect.right() - 5.0);
                        let new_bottom = (rect.bottom() + dy).max(rect.y + 5.0);
                        rect.w += rect.x - new_x;
                        rect.h = new_bottom - rect.y;
                        rect.x = new_x;
                    }
                    ControlPointType::BottomRight => {
                        let new_right = (rect.right() + dx).max(rect.x + 5.0);
                        let new_bottom = (rect.bottom() + dy).max(rect.y + 5.0);
                        rect.w = new_right - rect.x;
                        rect.h = new_bottom - rect.y;
                    }
                    ControlPointType::Top => {
                        let new_y = (rect.y + dy).min(rect.bottom() - 5.0);
                        rect.h += rect.y - new_y;
                        rect.y = new_y;
                    }
                    ControlPointType::Bottom => {
                        rect.h = (rect.bottom() + dy).max(rect.y + 5.0) - rect.y;
                    }
                    ControlPointType::Left => {
                        let new_x = (rect.x + dx).min(rect.right() - 5.0);
                        rect.w += rect.x - new_x;
                        rect.x = new_x;
                    }
                    ControlPointType::Right => {
                        rect.w = (rect.right() + dx).max(rect.x + 5.0) - rect.x;
                    }
                    ControlPointType::Rotate => {
                        // 围绕选区中心计算鼠标角度变化，更新 rotation
                        let (cx, cy) = rect.center();
                        let curr_angle = (y - cy).atan2(x - cx);
                        let prev_angle = (self.last_mouse_position.1 - cy)
                            .atan2(self.last_mouse_position.0 - cx);
                        self.rotation += curr_angle - prev_angle;
                    }
                    ControlPointType::None => {}
                }
                // 限制不超出屏幕
                rect.x = rect.x.max(0.0);
                rect.y = rect.y.max(0.0);
                if rect.x + rect.w > 1920.0 {
                    rect.w = 1920.0 - rect.x;
                }
                if rect.y + rect.h > 1080.0 {
                    rect.h = 1080.0 - rect.y;
                }
                self.current_selection = Some(rect);
                let (sx, sy, sw, sh) = self.world_to_screen(rect);
                self.selected_area = Some((sx, sy, sw, sh));
                return;
            }
        }

        if !self.is_selecting {
            return;
        }
        self.current_point = (x, y);
        if self.is_freehand {
            self.freehand_points.push((x, y));
        }
    }

    /// 鼠标释放：结束选择，进入调整模式（矩形）或确定手绘选区
    pub fn mouse_up(&mut self) {
        if self.is_adjusting {
            self.is_adjusting = false;
            self.active_control_point = ControlPointType::None;
            self.is_moving = false;
            return;
        }
        if !self.is_selecting {
            return;
        }
        self.is_selecting = false;

        if self.is_freehand {
            if self.freehand_points.len() > 1 {
                let bounds = self.path_bounds(&self.freehand_points);
                if bounds.w > 5.0 && bounds.h > 5.0 {
                    self.current_selection = Some(bounds);
                    let (sx, sy, sw, sh) = self.world_to_screen(bounds);
                    self.selected_area = Some((sx, sy, sw, sh));
                }
            }
            self.freehand_points.clear();
        } else {
            let rect = self.get_selection_rectangle();
            if rect.w > 5.0 && rect.h > 5.0 {
                self.current_selection = Some(rect);
                let (sx, sy, sw, sh) = self.world_to_screen(rect);
                self.selected_area = Some((sx, sy, sw, sh));
                self.is_adjusting = true;
            } else {
                self.current_selection = None;
                self.selected_area = None;
            }
        }
    }

    /// 全屏选区
    pub fn select_fullscreen(&mut self, screen_w: f32, screen_h: f32) {
        self.is_freehand = false;
        self.is_selecting = false;
        self.is_adjusting = false;
        self.current_selection = Some(Rect { x: 0.0, y: 0.0, w: screen_w, h: screen_h });
        self.selected_area = Some((0, 0, screen_w as u32, screen_h as u32));
    }

    /// 矩形选区：从起点到当前点
    fn get_selection_rectangle(&self) -> Rect {
        let x = self.start_point.0.min(self.current_point.0);
        let y = self.start_point.1.min(self.current_point.1);
        let w = (self.current_point.0 - self.start_point.0).abs();
        let h = (self.current_point.1 - self.start_point.1).abs();
        Rect { x, y, w, h }
    }

    /// 手绘路径边界框
    fn path_bounds(&self, points: &[(f32, f32)]) -> Rect {
        if points.is_empty() {
            return Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
        }
        let mut min_x = points[0].0;
        let mut min_y = points[0].1;
        let mut max_x = points[0].0;
        let mut max_y = points[0].1;
        for &(px, py) in points {
            min_x = min_x.min(px);
            min_y = min_y.min(py);
            max_x = max_x.max(px);
            max_y = max_y.max(py);
        }
        Rect { x: min_x, y: min_y, w: max_x - min_x, h: max_y - min_y }
    }

/// 画布坐标转屏幕坐标（当前 1:1，后续可按 DPI 缩放）
fn world_to_screen(&self, rect: Rect) -> (i32, i32, u32, u32) {
    (
        rect.x as i32,
        rect.y as i32,
        rect.w.max(0.0) as u32,
        rect.h.max(0.0) as u32,
    )
}

}

/// 围绕中心点旋转一个点（角度：弧度）
fn rotate_point(px: f32, py: f32, cx: f32, cy: f32, angle: f32) -> (f32, f32) {
    let cos = angle.cos();
    let sin = angle.sin();
    let dx = px - cx;
    let dy = py - cy;
    (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
}

/// 渲染截图选择器覆盖层（仅 open 时可见，覆盖全屏）
pub fn render_selector_overlay(
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    let selector = &view.screenshot_selector;
    if !selector.open {
        return div().into_any_element();
    }

    let dark = view.dark_mode;

    // 获取屏幕尺寸（用于全屏遮罩）
    let screen_w = 1920.0_f32; // TODO: 从 view 或平台层获取真实尺寸
    let screen_h = 1080.0_f32;

    // 全屏半透明遮罩（选区外变暗，选区内保持原色）
    let mut root = div()
        .absolute()
        .top(px(0.)).left(px(0.)).right(px(0.)).bottom(px(0.))
        .bg(rgba(0x00_00_00_99))
        .flex()
        .flex_col()
        .items_center()
        .justify_center();

        // 提示文字
        let hint = if selector.is_freehand {
            "手绘模式：拖拽绘制任意形状选区"
        } else {
            "矩形模式：拖拽选取区域，双击空白全选，拖拽边框/控制点调整大小，拖拽旋转点旋转选区"
        };

        // 选区预览 + 尺寸标注（支持旋转）
        if let Some(rect) = selector.current_selection {
            let size_text = format!("{} × {}", rect.w as i32, rect.h as i32);
            let (cx, cy) = rect.center();

            // 旋转边框：用 SVG 绘制并围绕中心旋转
            let border_svg = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"3\" stroke-linecap=\"round\"><rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" rx=\"0\"/></svg>",
                rect.w.max(1.0), rect.h.max(1.0), rect.w.max(1.0), rect.h.max(1.0), rect.w.max(1.0), rect.h.max(1.0)
            );
            let border_bytes: std::sync::Arc<[u8]> = border_svg.into_bytes().into();

            root = root.child(
                div()
                    .absolute()
                    .top(px(rect.y)).left(px(rect.x))
                    .w(px(rect.w.max(1.0))).h(px(rect.h.max(1.0)))
                    .child(
                        gpui::svg()
                            .data(&border_bytes)
                            .w_full()
                            .h_full()
                            .with_transformation(Transformation::rotate(Radians(selector.rotation)))
                            .flex_none(),
                    )
                    .into_any_element(),
            );

        // 尺寸信息标签（位于选区上方）
        root = root.child(
            div()
                .absolute()
                .top(px(rect.y.max(0.0) - 28.)).left(px(rect.x))
                .bg(Theme::toolbar_bg(dark))
                .border_1().border_color(Theme::toolbar_border(dark))
                .rounded(px(4.))
                .px(px(8.)).py(px(3.))
                .text_size(px(11.))
                .text_color(Theme::ink(dark))
                .child(size_text)
                .into_any_element(),
        );

        // 8 个控制点（矩形四角和边中点，随旋转调整位置）
        let control_points = [
            ControlPointType::TopLeft,
            ControlPointType::TopRight,
            ControlPointType::BottomLeft,
            ControlPointType::BottomRight,
            ControlPointType::Top,
            ControlPointType::Bottom,
            ControlPointType::Left,
            ControlPointType::Right,
        ];
        for cp in control_points {
            let (cpx, cpy) = rect.control_point_pos(cp);
            let (rcpx, rcpy) = rotate_point(cpx, cpy, cx, cy, selector.rotation);
            root = root.child(
                div()
                    .absolute()
                    .top(px(rcpy - CONTROL_POINT_SIZE / 2.0))
                    .left(px(rcpx - CONTROL_POINT_SIZE / 2.0))
                    .w(px(CONTROL_POINT_SIZE))
                    .h(px(CONTROL_POINT_SIZE))
                    .bg(rgba(0xffffff))
                    .border_1().border_color(rgba(0x00_00_00))
                    .rounded(px(2.))
                    .flex_none()
                    .into_any_element(),
            );
        }

        // 如果在移动整个选区，在中心显示一个移动控制点
        if selector.active_control_point == ControlPointType::Move {
            root = root.child(
                div()
                    .absolute()
                    .top(px(cy - CONTROL_POINT_SIZE / 2.0))
                    .left(px(cx - CONTROL_POINT_SIZE / 2.0))
                    .w(px(CONTROL_POINT_SIZE))
                    .h(px(CONTROL_POINT_SIZE))
                    .bg(Theme::accent(dark))
                    .border_1().border_color(rgba(0x00_00_00))
                    .rounded_full()
                    .flex_none()
                    .into_any_element(),
            );
        }

        // 旋转控制点：位于选区上方中点偏移处，围绕中心旋转
        // 半径 = 选区高度/2 + 24px，角度 = 当前旋转角 + 90度（在上方中点）
        let rot_radius = rect.h.max(1.0) / 2.0 + 24.0;
        let rot_angle = selector.rotation + std::f32::consts::FRAC_PI_2;
        let (rot_px, rot_py) = rotate_point(cx + rot_radius, cy, cx, cy, selector.rotation);
        root = root.child(
            div()
                .absolute()
                .top(px(rot_py - CONTROL_POINT_SIZE / 2.0))
                .left(px(rot_px - CONTROL_POINT_SIZE / 2.0))
                .w(px(CONTROL_POINT_SIZE))
                .h(px(CONTROL_POINT_SIZE))
                .bg(Theme::accent(dark))
                .border_1().border_color(rgba(0x00_00_00))
                .rounded_full()
                .flex_none()
                .into_any_element(),
        );
    }

    // 顶部提示栏
    root = root.child(
        div()
            .absolute()
            .top(px(20.)).left(px(20.))
            .bg(Theme::toolbar_bg(dark))
            .border_1().border_color(Theme::toolbar_border(dark))
            .rounded(px(8.))
            .px(px(12.)).py(px(8.))
            .text_size(px(13.))
            .text_color(Theme::ink(dark))
            .child(hint)
            .into_any_element(),
    );

    // 底部操作栏
    root = root.child(
        div()
            .absolute()
            .bottom(px(30.)).left(px(50.)).right(px(50.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .child(
                div()
                    .px(px(16.)).py(px(8.))
                    .rounded(px(6.))
                    .bg(Theme::accent(dark))
                    .text_size(px(13.))
                    .text_color(gpui::rgb(0xffffff))
                    .child("确认截图 (Enter)")
                    .into_any_element(),
            )
            .child(
                div()
                    .px(px(16.)).py(px(8.))
                    .rounded(px(6.))
                    .bg(rgba(0x44_44_44_ff))
                    .text_size(px(13.))
                    .text_color(Theme::muted(dark))
                    .child("取消 (Esc)")
                    .into_any_element(),
            )
            .child(
                div()
                    .px(px(16.)).py(px(8.))
                    .rounded(px(6.))
                    .bg(Theme::accent(dark))
                    .text_size(px(13.))
                    .text_color(gpui::rgb(0xffffff))
                    .child("旋转 90°")
                    .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| {
                        v.rotate_selector(std::f32::consts::FRAC_PI_2, cx);
                    })),
            )
            .into_any_element(),
        );

    // 手绘路径预览（白色线条）
    if selector.is_freehand && !selector.freehand_points.is_empty() {
        let pts = &selector.freehand_points;
        let mut path_data = String::new();
        for (i, (px, py)) in pts.iter().enumerate() {
            if i == 0 {
                path_data.push_str(&format!("M {} {}", px, py));
            } else {
                path_data.push_str(&format!(" L {} {}", px, py));
            }
        }
        let path_bytes: std::sync::Arc<[u8]> = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"{}\"/></svg>",
            screen_w, screen_h, screen_w, screen_h, path_data
        ).into_bytes().into();

        root = root.child(
            div()
                .absolute()
                .top(px(0.)).left(px(0.))
                .w(px(screen_w)).h(px(screen_h))
                .child(
                    gpui::svg()
                        .data(&path_bytes)
                        .w_full()
                        .h_full()
                        .flex_none(),
                )
                .into_any_element(),
        );
    }

    root.into_any_element()
}
