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
}

impl Tool {
    pub fn label(&self) -> &'static str {
        match self {
            Tool::Pen => "硬笔",
            Tool::Brush => "软笔",
            Tool::Highlighter => "荧光",
            Tool::Laser => "激光",
            Tool::Eraser => "橡皮",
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
        self.strokes.pop();
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.strokes.clear();
        self.drawing = None;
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
        let Some(s) = self.drawing.as_mut() else { return };
        let t = (self.modeler.rendered().len() as f32) * 4.0;
        let p = StrokePoint::new(x, y, pressure, t, self.next_id);
        s.push(p);
        self.modeler.push(p);
        self.next_id += 1;
    }

    fn end_stroke(&mut self) {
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

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(Theme::canvas_bg())
            // 顶部工具栏
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(gpui::px(10.))
                    .px(gpui::px(14.))
                    .py(gpui::px(10.))
                    .bg(Theme::toolbar_bg())
                    .border_b_1()
                    .border_color(Theme::toolbar_border())
                    .child(
                        div()
                            .text_size(gpui::px(14.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(Theme::ink())
                            .child("枫墨 FInk"),
                    )
                    .child(
                        div()
                            .ml(gpui::px(12.))
                            .text_size(gpui::px(12.))
                            .text_color(Theme::muted())
                            .child(format!("当前：{}　笔迹：{}", tool_label, stroke_count)),
                    ),
            )
            .child(crate::toolbar::render_toolbar(self, cx))
            // 画布区：占满剩余空间，承载书写与自绘墨迹
            .child(
                div()
                    .flex_1()
                    .relative()
                    .bg(Theme::canvas_bg())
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
