//! 批注画布视图
//!
//! - 用 GPUI canvas 原语 + PathBuilder 自绘墨迹（不依赖任何现成绘图控件）
//! - 鼠标事件走 GPUI；触摸/手写笔走 fink-platform 的 Win32 通道（绕开 GPUI 触摸缺口）
//! - 落笔实时用轻量平滑 + 墨迹预测，抬笔用高质量平滑重算

use std::sync::mpsc::TryRecvError;

use gpui::{
    canvas, div, prelude::*, App, Bounds, Context, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Render, Rgba, Window,
};

use fink_ink::{
    pressure::PenConfig, smooth_stroke, stroke_model::ModelerConfig, SmoothConfig, Stroke,
    StrokeModeler, StrokePoint, StrokeStyle,
};
use fink_render::{stroke_to_paths, style_opacity};
use fink_platform::PointerReceiver;

use crate::theme::{Theme, PALETTE};

/// 当前工具
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Pen,
    Brush,
    Highlighter,
    Laser,
    Eraser,
    Line,
    Arrow,
    Dashed,
    Parallel,
    Rectangle,
    Circle,
    Ellipse,
    Axis2D,
}

impl Tool {
    pub fn label(&self) -> &'static str {
        match self {
            Tool::Pen => "硬笔",
            Tool::Brush => "软笔",
            Tool::Highlighter => "荧光",
            Tool::Laser => "激光",
            Tool::Eraser => "橡皮",
            Tool::Line => "直线",
            Tool::Arrow => "箭头",
            Tool::Dashed => "虚线",
            Tool::Parallel => "平行线",
            Tool::Rectangle => "矩形",
            Tool::Circle => "正圆",
            Tool::Ellipse => "椭圆",
            Tool::Axis2D => "坐标系",
        }
    }

    /// 是否为两点锚定的几何工具
    pub fn is_shape(&self) -> bool {
        matches!(
            self,
            Tool::Line | Tool::Arrow | Tool::Dashed | Tool::Parallel
                | Tool::Rectangle | Tool::Circle | Tool::Ellipse | Tool::Axis2D
        )
    }

    fn to_shape_kind(&self) -> Option<fink_ink::ShapeTool> {
        match self {
            Tool::Line => Some(fink_ink::ShapeTool::Line),
            Tool::Arrow => Some(fink_ink::ShapeTool::Arrow),
            Tool::Dashed => Some(fink_ink::ShapeTool::DashedLine),
            Tool::Parallel => Some(fink_ink::ShapeTool::Parallel),
            Tool::Rectangle => Some(fink_ink::ShapeTool::Rectangle),
            Tool::Circle => Some(fink_ink::ShapeTool::Circle),
            Tool::Ellipse => Some(fink_ink::ShapeTool::Ellipse),
            Tool::Axis2D => Some(fink_ink::ShapeTool::Axis2D),
            _ => None,
        }
    }
}

/// 画布视图状态
pub struct CanvasView {
    /// 已完成笔迹
    strokes: Vec<Stroke>,
    /// 正在书写的笔迹
    drawing: Option<Stroke>,
    /// 笔迹建模器（实时平滑 + 预测）
    modeler: StrokeModeler,
    /// 当前工具
    pub tool: Tool,
    /// 当前颜色 ARGB
    pub color: u32,
    /// 基础笔宽
    width: f32,
    /// 压感/笔锋参数
    pen_cfg: PenConfig,
    /// 采样序号
    next_id: u64,
    /// Win32 指针事件接收端（触摸/笔）
    pointer_rx: Option<PointerReceiver>,
    /// 性能统计：上一帧笔迹段数
    last_segments: usize,
    /// 几何工具起点锚点（落笔时记录）
    shape_anchor: Option<(f32, f32)>,
    /// 几何工具当前终点（移动时更新）
    last_shape_end: Option<(f32, f32)>,
    /// 重做栈（撤销的笔迹暂存于此）
    redo_stack: Vec<Stroke>,
    /// 深浅色主题
    pub dark_mode: bool,
}

impl CanvasView {
    pub fn new(pointer_rx: Option<PointerReceiver>) -> Self {
        Self {
            strokes: Vec::new(),
            drawing: None,
            modeler: StrokeModeler::new(ModelerConfig::default()),
            tool: Tool::Pen,
            color: PALETTE[0],
            width: 4.0,
            pen_cfg: PenConfig::default(),
            next_id: 1,
            pointer_rx,
            last_segments: 0,
            shape_anchor: None,
            last_shape_end: None,
            redo_stack: Vec::new(),
            dark_mode: false,
        }
    }

    pub fn set_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        self.tool = tool;
        cx.notify();
    }

    pub fn set_color(&mut self, color: u32, cx: &mut Context<Self>) {
        self.color = color;
        cx.notify();
    }

    pub fn set_width(&mut self, width: f32, cx: &mut Context<Self>) {
        self.width = width.clamp(1.0, 40.0);
        self.pen_cfg.base_width = self.width;
        cx.notify();
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.strokes.pop() {
            self.redo_stack.push(s);
            cx.notify();
        }
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.redo_stack.pop() {
            self.strokes.push(s);
            cx.notify();
        }
    }

    /// 新落笔时清空重做栈（分支后旧的重做历史失效）
    fn invalidate_redo(&mut self) {
        self.redo_stack.clear();
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.dark_mode = !self.dark_mode;
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        if !self.strokes.is_empty() {
            // 清屏整体入撤销栈：用最后一条承载标记不可行，改为逐条压回
            // 这里简单处理：清屏不可撤销，但清空 redo
            self.strokes.clear();
        }
        self.redo_stack.clear();
        self.drawing = None;
        self.shape_anchor = None;
        self.last_shape_end = None;
        cx.notify();
    }

    pub fn stroke_count(&self) -> usize {
        self.strokes.len()
    }

    pub fn strokes(&self) -> &[Stroke] {
        &self.strokes
    }

    fn style(&self) -> StrokeStyle {
        match self.tool {
            Tool::Brush => StrokeStyle::Brush,
            Tool::Highlighter => StrokeStyle::Highlighter,
            Tool::Laser => StrokeStyle::Laser,
            _ => StrokeStyle::Pen,
        }
    }

    /// 处理来自 Win32 的触摸/笔指针事件。由主程序在轮询中调用。
    pub fn poll_pointer(&mut self, cx: &mut Context<Self>) {
        if self.pointer_rx.is_none() {
            return;
        }
        // 先把事件取到局部 Vec，避免持有 &self.pointer_rx 借用时再调用 &mut self 方法
        let mut events = Vec::new();
        {
            // 此处借用仅覆盖收集阶段
            let rx = self.pointer_rx.as_ref().unwrap();
            loop {
                match rx.try_recv() {
                    Ok(ev) => events.push(ev),
                    Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
                }
            }
        }
        let event_count = events.len();
        for ev in events {
            let x = ev.x;
            let y = ev.y;
            let pressure = if ev.simulated_pressure { 1.0 } else { ev.pressure };
            match ev.phase {
                fink_platform::PointerPhase::Down => self.begin_stroke(x, y, pressure),
                fink_platform::PointerPhase::Move => self.append_point(x, y, pressure),
                fink_platform::PointerPhase::Up | fink_platform::PointerPhase::Cancel => {
                    self.end_stroke()
                }
            }
        }
        if event_count > 0 {
            cx.notify();
        }
    }

    fn begin_stroke(&mut self, x: f32, y: f32, pressure: f32) {
        self.invalidate_redo();
        if self.tool.is_shape() {
            // 几何工具：记录起点，预览由 points_to_strokes 逐帧生成
            self.shape_anchor = Some((x, y));
            self.last_shape_end = Some((x, y));
            self.drawing = Some(self.make_shape_preview(x, y, x, y));
            return;
        }
        self.modeler.begin();
        let mut s = Stroke::new(self.next_id, self.style(), self.color, self.width);
        if self.tool == Tool::Highlighter || self.tool == Tool::Laser {
            s.opacity = style_opacity(s.style);
        }
        let p = StrokePoint::new(x, y, pressure, 0.0, self.next_id);
        s.push(p);
        self.modeler.push(s.points[0]);
        self.next_id += 1;
        self.drawing = Some(s);
    }

    fn append_point(&mut self, x: f32, y: f32, pressure: f32) {
        if self.tool.is_shape() {
            if self.shape_anchor.is_some() {
                self.last_shape_end = Some((x, y));
                self.drawing = Some(self.make_shape_preview_at_current(x, y));
            }
            return;
        }
        let Some(s) = self.drawing.as_mut() else { return };
        let t = (self.modeler.rendered().len() as f32) * 4.0;
        let p = StrokePoint::new(x, y, pressure, t, self.next_id);
        s.push(p);
        self.modeler.push(p);
        self.next_id += 1;
    }

    /// 用当前锚点与给定终点生成几何预览（只返回第一段，预览够用）
    fn make_shape_preview(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Stroke {
        let groups = self.shape_point_groups(x0, y0, x1, y1);
        let pts = groups.into_iter().next().unwrap_or_default();
        let mut s = Stroke::new(self.next_id, StrokeStyle::Shape, self.color, self.width);
        for (i, (x, y)) in pts.into_iter().enumerate() {
            s.push(StrokePoint::new(x, y, 1.0, i as f32 * 4.0, self.next_id + i as u64));
        }
        s
    }

    fn make_shape_preview_at_current(&self, x1: f32, y1: f32) -> Stroke {
        let Some((x0, y0)) = self.shape_anchor else {
            return Stroke::new(self.next_id, StrokeStyle::Shape, self.color, self.width);
        };
        self.make_shape_preview(x0, y0, x1, y1)
    }

    /// 生成几何工具的点集分组（每组一条 Stroke）
    fn shape_point_groups(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<Vec<(f32, f32)>> {
        use fink_ink::shapes as g;
        let Some(kind) = self.tool.to_shape_kind() else {
            return vec![vec![(x0, y0), (x1, y1)]];
        };
        match kind {
            g::ShapeTool::Line => vec![g::line(x0, y0, x1, y1, 2)],
            g::ShapeTool::DashedLine => g::dashed_line(x0, y0, x1, y1, 12.0, 8.0, 2),
            g::ShapeTool::Arrow => g::arrow(x0, y0, x1, y1, 16.0),
            g::ShapeTool::Parallel => g::parallel_lines(x0, y0, x1, y1, 3, 12.0),
            g::ShapeTool::Rectangle => vec![g::rectangle(x0, y0, x1, y1)],
            g::ShapeTool::Circle => {
                let r = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
                vec![g::circle(x0, y0, r, 48)]
            }
            g::ShapeTool::Ellipse => {
                let rx = (x1 - x0).abs();
                let ry = (y1 - y0).abs();
                vec![g::ellipse(x0, y0, rx, ry, 48)]
            }
            g::ShapeTool::Axis2D => g::axis_2d(x0, y0, (x1 - x0).abs().max(40.0), 12.0),
            g::ShapeTool::Axis3D => vec![g::line(x0, y0, x1, y1, 2)],
        }
    }

    fn end_stroke(&mut self) {
        if self.tool.is_shape() {
            self.drawing = None;
            let Some((x0, y0)) = self.shape_anchor.take() else { return };
            // 抬起时的终点：从预览笔迹的最后一个点取
            // （append 已把预览更新到当前位置）
            let (x1, y1) = self.last_shape_end.unwrap_or((x0, y0));
            let groups = self.shape_point_groups(x0, y0, x1, y1);
            for pts in groups {
                if pts.len() < 2 {
                    continue;
                }
                let mut s = Stroke::new(self.next_id, StrokeStyle::Shape, self.color, self.width);
                for (i, (x, y)) in pts.into_iter().enumerate() {
                    s.push(StrokePoint::new(x, y, 1.0, i as f32 * 4.0, self.next_id + i as u64));
                }
                self.next_id += 16;
                self.strokes.push(s);
            }
            return;
        }
        if let Some(mut s) = self.drawing.take() {
            // 抬笔后高质量平滑，替换最终几何
            let final_pts = self.modeler.finish(SmoothConfig::high_quality());
            if !final_pts.is_empty() {
                s.points = final_pts.iter().copied().collect();
            }
            if s.len() >= 2 {
                self.strokes.push(s);
            }
        }
    }

    fn on_mouse_down_local(&mut self, ev: &MouseDownEvent) {
        if ev.button != MouseButton::Left {
            return;
        }
        self.begin_stroke(ev.position.x.as_f32(), ev.position.y.as_f32(), 1.0);
    }

    fn on_mouse_move_local(&mut self, ev: &MouseMoveEvent) {
        if self.drawing.is_none() {
            return;
        }
        // 只在按住左键时续笔（ MouseMoveEvent 没有 button 字段，用 drawing 状态判断）
        self.append_point(ev.position.x.as_f32(), ev.position.y.as_f32(), 1.0);
    }

    fn on_mouse_up_local(&mut self, _ev: &MouseUpEvent) {
        self.end_stroke();
    }
}

impl Render for CanvasView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        let strokes_snapshot: Vec<Stroke> = self.strokes.clone();
        let live: Option<Stroke> = self.drawing.clone();
        let cfg = self.pen_cfg;
        let tool_label = self.tool.label().to_string();
        let stroke_count = self.strokes.len();
        let dark = self.dark_mode;

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(Theme::canvas_bg(dark))
            // 顶部工具栏
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(gpui::px(10.))
                    .px(gpui::px(14.))
                    .py(gpui::px(10.))
                    .bg(Theme::toolbar_bg(dark))
                    .border_b_1()
                    .border_color(Theme::toolbar_border(dark))
                    .child(
                        div()
                            .text_size(gpui::px(14.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(Theme::ink(dark))
                            .child("枫墨 FInk"),
                    )
                    .child(
                        div()
                            .ml(gpui::px(12.))
                            .text_size(gpui::px(12.))
                            .text_color(Theme::muted(dark))
                            .child(format!("当前：{}　笔迹：{}", tool_label, stroke_count)),
                    ),
            )
            .child(crate::toolbar::render_toolbar(self, cx))
            // 画布区：占满剩余空间，承载书写与自绘墨迹
            .child(
                div()
                    .flex_1()
                    .relative()
                    .bg(Theme::canvas_bg(dark))
                    .child(
                        canvas(
                            move |_bounds: Bounds<gpui::Pixels>, _window: &mut Window, _cx: &mut App| {
                                let mut rendered: Vec<(gpui::Path<gpui::Pixels>, (f32, f32, f32, f32))> =
                                    Vec::new();
                                for s in &strokes_snapshot {
                                    for seg in stroke_to_paths(s, &cfg) {
                                        rendered.push(seg);
                                    }
                                }
                                if let Some(live) = &live {
                                    let preview = smooth_stroke(live, SmoothConfig::realtime());
                                    let mut preview_stroke = live.clone();
                                    preview_stroke.points = preview.iter().copied().collect();
                                    let with_prediction =
                                        if preview_stroke.len() >= 2 { preview_stroke } else { live.clone() };
                                    for seg in stroke_to_paths(&with_prediction, &cfg) {
                                        rendered.push(seg);
                                    }
                                }
                                rendered
                            },
                            move |_bounds: Bounds<gpui::Pixels>,
                                  rendered: Vec<(gpui::Path<gpui::Pixels>, (f32, f32, f32, f32))>,
                                  window: &mut Window,
                                  _cx: &mut App| {
                                for (path, (r, g, b, a)) in rendered {
                                    window.paint_path(path, Rgba { r, g, b, a });
                                }
                            },
                        )
                        .size_full(),
                    )
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, ev, _window, _cx| {
                        this.on_mouse_down_local(ev);
                    }))
                    .on_mouse_move(cx.listener(|this, ev, _window, _cx| {
                        this.on_mouse_move_local(ev);
                    }))
                    .on_mouse_up(MouseButton::Left, cx.listener(|this, ev, _window, _cx| {
                        this.on_mouse_up_local(ev);
                    })),
            )
    }
}
