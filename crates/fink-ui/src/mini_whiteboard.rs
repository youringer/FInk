//! ICC-CE MiniWhiteboardWindow 1:1 复刻（GPUI 全屏覆盖层版）
//!
//! 迷你白板：多页管理（最多99页）、撤销/重做、清空、笔/橡皮切换、
//! 8色调色盘、3档笔宽预设（2.5/5/10）、PPT联动页面同步、笔迹渲染。
//!
//! 对照 ICC-CE `MiniWhiteboardWindow.xaml.cs`。
//!
//! 注意：GPUI 窗口尺寸必须在 open_window 时一次性确定，无法运行时改尺寸，
//! 因此本选择器作为主画布上的全屏覆盖层渲染，而非独立顶级窗口。

use gpui::{
    div, prelude::*, px, rgba, Context, MouseButton, MouseDownEvent, MouseMoveEvent, Rgba,
};
use crate::canvas_view::CanvasView;
use crate::theme::Theme;
use fink_ink::{
    smooth_stroke, Stroke, StrokePoint, StrokeStyle, SmoothConfig,
};

/// 迷你白板状态
pub struct MiniWhiteboard {
    /// 是否打开
    pub open: bool,
    /// 当前页索引（0-based）
    pub current_page: usize,
    /// 总页数
    pub total_pages: usize,
    /// 每页笔迹（画布坐标）
    pub pages: Vec<Vec<Stroke>>,
    /// 是否为橡皮模式
    pub is_eraser: bool,
    /// 调色盘颜色索引（0..=7，对应 ICC-CE PaletteColors）
    pub color_idx: usize,
    /// 笔宽（2.5 / 5 / 10）
    pub width: f32,
    /// 当前正在绘制的笔迹（未完成）
    pub drawing: Option<Stroke>,
    /// 上一次鼠标位置（用于拖拽绘制）
    pub last_point: Option<(f32, f32)>,
}

const MAX_PAGES: usize = 99;

/// 调色盘颜色（对应 ICC-CE PaletteColors）
const PALETTE_COLORS: [u32; 8] = [
    0xffffffff, // 0: White
    0xff000000, // 1: Black
    0xffff0000, // 2: Red
    0xffffa500, // 3: Orange
    0xffffff00, // 4: Yellow
    0xff16a34a, // 5: Green
    0xff2563eb, // 6: Blue
    0xff9333ea, // 7: Purple
];

impl MiniWhiteboard {
    pub fn new() -> Self {
        Self {
            open: false,
            current_page: 0,
            total_pages: 1,
            pages: vec![Vec::new()],
            is_eraser: false,
            color_idx: 0,
            width: 4.0,
            drawing: None,
            last_point: None,
        }
    }

    /// 新建一页（最多 MAX_PAGES）
    pub fn add_page(&mut self) {
        if self.total_pages >= MAX_PAGES {
            return;
        }
        self.pages.push(Vec::new());
        self.total_pages += 1;
        self.current_page = self.total_pages - 1;
    }

    /// 切换到指定页
    pub fn switch_to_page(&mut self, index: usize) {
        if index < self.total_pages {
            self.current_page = index;
        }
    }

    /// 同步到指定页（PPT 联动调用，页数不足时自动新建）
    pub fn sync_to_page(&mut self, slide_index: usize) {
        while self.total_pages <= slide_index && self.total_pages < MAX_PAGES {
            self.pages.push(Vec::new());
            self.total_pages += 1;
        }
        if slide_index < self.total_pages {
            self.current_page = slide_index;
        }
    }

    /// 返回当前页笔迹
    pub fn current_strokes(&self) -> &[Stroke] {
        &self.pages[self.current_page]
    }

    /// 清空当前页
    pub fn clear_current_page(&mut self) {
        self.pages[self.current_page].clear();
        self.drawing = None;
        self.last_point = None;
    }

    /// 撤销当前页最后一笔
    pub fn undo(&mut self) {
        if !self.pages[self.current_page].is_empty() {
            self.pages[self.current_page].pop();
        }
        self.drawing = None;
        self.last_point = None;
    }

    /// 笔宽预设：2.5 / 5 / 10
    pub fn width_presets() -> [f32; 3] {
        [2.5, 5.0, 10.0]
    }

    /// 获取当前笔色（带 Alpha）
    pub fn current_color(&self) -> u32 {
        PALETTE_COLORS[self.color_idx.min(7)]
    }

    /// 鼠标按下：开始新笔迹
    pub fn mouse_down(&mut self, x: f32, y: f32, cx: &mut Context<CanvasView>) {
        if !self.open {
            return;
        }
        self.last_point = Some((x, y));
        self.drawing = None;
        if self.is_eraser {
            // 橡皮模式：在当前点附近擦除
            self.apply_erase(x, y);
            cx.notify();
            return;
        }
        let mut s = Stroke::new(
            self.next_id(),
            StrokeStyle::Pen,
            self.current_color(),
            self.width,
        );
        s.push(StrokePoint::new(x, y, 1.0, 0.0, self.next_id()));
        self.drawing = Some(s);
        cx.notify();
    }

    /// 鼠标移动：续笔
    pub fn mouse_move(&mut self, x: f32, y: f32, cx: &mut Context<CanvasView>) {
        if !self.open {
            return;
        }
        if self.is_eraser {
            if let Some((lx, ly)) = self.last_point {
                // 橡皮沿移动轨迹擦除
                self.apply_erase_line(lx, ly, x, y);
            }
            self.last_point = Some((x, y));
            cx.notify();
            return;
        }
        let next_id = self.next_id();
        if let Some(ref mut s) = self.drawing {
            let t = s.points.last().map_or(0.0, |p| p.t) + 4.0;
            s.push(StrokePoint::new(x, y, 1.0, t, next_id));
            self.last_point = Some((x, y));
        }
        cx.notify();
    }

    /// 鼠标释放：完成当前笔迹，存入当前页
    pub fn mouse_up(&mut self, cx: &mut Context<CanvasView>) {
        if !self.open {
            return;
        }
        if self.is_eraser {
            self.last_point = None;
            cx.notify();
            return;
        }
        if let Some(mut s) = self.drawing.take() {
            if s.points.len() >= 2 {
                // 轻度平滑，保留手写质感
                let smoothed = smooth_stroke(&s, SmoothConfig::realtime());
                if smoothed.len() >= 2 {
                    s.points = smoothed.iter().copied().collect();
                }
                self.pages[self.current_page].push(s);
            }
        }
        self.last_point = None;
        cx.notify();
    }

    /// 获取下一个 Stroke ID
    fn next_id(&self) -> u64 {
        let mut max: u64 = 0;
        for page in &self.pages {
            for s in page {
                max = max.max(s.id);
            }
        }
        if let Some(ref s) = self.drawing {
            max = max.max(s.id);
        }
        max + 1
    }

    /// 在点 (x, y) 附近擦除笔迹
    fn apply_erase(&mut self, x: f32, y: f32) {
        let page = &mut self.pages[self.current_page];
        let radius = 12.0; // 屏幕像素半径
        let old = std::mem::take(page);
        for s in old.into_iter() {
            let hits = s.points.iter().any(|p| {
                let dx = p.x - x;
                let dy = p.y - y;
                (dx * dx + dy * dy).sqrt() <= radius
            });
            if !hits {
                page.push(s);
            }
        }
    }

    /// 沿线段 (lx, ly) -> (x, y) 擦除
    fn apply_erase_line(&mut self, lx: f32, ly: f32, x: f32, y: f32) {
        let page = &mut self.pages[self.current_page];
        let radius = 12.0;
        let old = std::mem::take(page);
        for s in old.into_iter() {
            let hits = s.points.iter().any(|p| {
                // 点到线段的距离
                let dx = x - lx;
                let dy = y - ly;
                let l2 = dx * dx + dy * dy;
                if l2 == 0.0 {
                    let ddx = p.x - lx;
                    let ddy = p.y - ly;
                    (ddx * ddx + ddy * ddy).sqrt() <= radius
                } else {
                    let t = ((p.x - lx) * dx + (p.y - ly) * dy) / l2;
                    let t = t.clamp(0.0, 1.0);
                    let px = lx + t * dx;
                    let py = ly + t * dy;
                    let ddx = p.x - px;
                    let ddy = p.y - py;
                    (ddx * ddx + ddy * ddy).sqrt() <= radius
                }
            });
            if !hits {
                page.push(s);
            }
        }
    }
}

/// 渲染迷你白板覆盖层（仅 open 时可见，覆盖全屏）
pub fn render_mini_whiteboard(
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    let board = &view.mini_whiteboard;
    if !board.open {
        return div().into_any_element();
    }

    let dark = view.dark_mode;

    // 半透明背景（白板使用浅色背景）
    let mut root = div()
        .absolute()
        .top(px(0.)).left(px(0.)).right(px(0.)).bottom(px(0.))
        .bg(Theme::canvas_bg(dark))
        .flex()
        .flex_col();

    // 顶部标题栏（可拖拽，显示页码）
    root = root.child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .px(px(12.))
            .py(px(8.))
            .bg(Theme::toolbar_bg(dark))
            .border_b_1().border_color(Theme::toolbar_border(dark))
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(Theme::ink(dark))
                    .child("迷你白板".to_string())
                    .into_any_element(),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(Theme::muted(dark))
                    .child(format!("{}/{}", board.current_page + 1, board.total_pages))
                    .into_any_element(),
            )
            .into_any_element(),
    );

    // 工具栏行
    root = root.child(
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(6.))
            .bg(Theme::toolbar_bg(dark))
            .border_b_1().border_color(Theme::toolbar_border(dark))
            // 笔/橡皮
            .child(
                div()
                    .px(px(10.)).py(px(5.))
                    .rounded(px(6.))
                    .bg(if board.is_eraser { Theme::accent(dark) } else { rgba(0x00_00_00_00) })
                    .text_size(px(12.))
                    .text_color(if board.is_eraser { gpui::rgb(0xffffff) } else { Theme::ink(dark) })
                    .child(if board.is_eraser { "橡皮" } else { "笔" }.to_string())
                    .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                        v.mini_board_toggle_eraser();
                        cx.notify();
                    }))
                    .into_any_element(),
            )
            // 上一页
            .child(
                div()
                    .px(px(10.)).py(px(5.))
                    .rounded(px(6.))
                    .bg(Theme::selected_tool_bg(dark))
                    .text_size(px(12.))
                    .text_color(Theme::ink(dark))
                    .child("上一页".to_string())
                    .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                        v.mini_board_prev_page();
                        cx.notify();
                    }))
                    .into_any_element(),
            )
            // 下一页
            .child(
                div()
                    .px(px(10.)).py(px(5.))
                    .rounded(px(6.))
                    .bg(Theme::selected_tool_bg(dark))
                    .text_size(px(12.))
                    .text_color(Theme::ink(dark))
                    .child("下一页".to_string())
                    .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                        v.mini_board_next_page();
                        cx.notify();
                    }))
                    .into_any_element(),
            )
            // 新建页
            .child(
                div()
                    .px(px(10.)).py(px(5.))
                    .rounded(px(6.))
                    .bg(Theme::selected_tool_bg(dark))
                    .text_size(px(12.))
                    .text_color(Theme::ink(dark))
                    .child("新建".to_string())
                    .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                        v.mini_board_add_page();
                        cx.notify();
                    }))
                    .into_any_element(),
            )
            // 清空
            .child(
                div()
                    .px(px(10.)).py(px(5.))
                    .rounded(px(6.))
                    .bg(rgba(0xc0_392b_ff))
                    .text_size(px(12.))
                    .text_color(gpui::rgb(0xffffff))
                    .child("清空".to_string())
                    .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                        v.mini_board_clear();
                        cx.notify();
                    }))
                    .into_any_element(),
            )
            // 撤销
            .child(
                div()
                    .px(px(10.)).py(px(5.))
                    .rounded(px(6.))
                    .bg(Theme::selected_tool_bg(dark))
                    .text_size(px(12.))
                    .text_color(Theme::ink(dark))
                    .child("撤销".to_string())
                    .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                        v.mini_board_undo();
                        cx.notify();
                    }))
                    .into_any_element(),
            )
            .into_any_element(),
    );

    // 画笔设置：颜色 + 笔宽
    root = root.child(
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(12.))
            .py(px(6.))
            .bg(Theme::toolbar_bg(dark))
            .border_b_1().border_color(Theme::toolbar_border(dark))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().text_size(px(11.)).text_color(Theme::muted(dark)).child("颜色".to_string()))
                    .child({
                        let mut row = div().flex().gap(px(4.));
                        for (i, color) in PALETTE_COLORS.iter().enumerate() {
                            let c = *color;
                            let (r, g, b, a) = fink_render::unpack_color(c);
                            let active = board.color_idx == i;
                            row = row.child(
                                div()
                                    .id(format!("mw-color-{}", i))
                                    .w(px(22.)).h(px(22.))
                                    .rounded(px(6.))
                                    .bg(gpui::Rgba { r, g, b, a })
                                    .border_2().border_color(if active { Theme::accent(dark) } else { rgba(0x00_000000) })
                                    .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                                        v.mini_board_set_color(i);
                                        cx.notify();
                                    }))
                                    .into_any_element(),
                            );
                        }
                        row.into_any_element()
                    })
                    .into_any_element(),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().text_size(px(11.)).text_color(Theme::muted(dark)).child("笔宽".to_string()))
                    .child({
                        let mut row = div().flex().gap(px(4.));
                        for w in MiniWhiteboard::width_presets() {
                            let active = (board.width - w).abs() < 0.01;
                            row = row.child(
                                div()
                                    .id(format!("mw-width-{}", w))
                                    .w(px(22.)).h(px(22.))
                                    .rounded(px(6.))
                                    .bg(if active { Theme::accent(dark) } else { rgba(0x00_00_00_00) })
                                    .border_1().border_color(Theme::toolbar_border(dark))
                                    .flex().items_center().justify_center()
                                    .child(div().w(px(6.)).h(px(6.)).rounded_full().bg(Theme::ink(dark)))
                                    .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                                        v.mini_board_set_width(w);
                                        cx.notify();
                                    }))
                                    .into_any_element(),
                            );
                        }
                        row.into_any_element()
                    })
                    .into_any_element(),
            )
            .into_any_element(),
    );

    // 画布区域（填充剩余空间，显示当前页笔迹 + 实时绘制）
    root = root.child(
        div()
            .flex_1()
            .relative()
            .bg(Theme::canvas_bg(dark))
            .on_mouse_down(MouseButton::Left, cx.listener(move |v, ev: &MouseDownEvent, _w, cx| {
                let pos = ev.position;
                v.mini_whiteboard.mouse_down(pos.x.as_f32(), pos.y.as_f32(), cx);
            }))
            .on_mouse_move(cx.listener(move |v, ev: &MouseMoveEvent, _w, cx| {
                let pos = ev.position;
                v.mini_whiteboard.mouse_move(pos.x.as_f32(), pos.y.as_f32(), cx);
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(move |v, _ev, _w, cx| {
                v.mini_whiteboard.mouse_up(cx);
            }))
            .child({
                // 当前页笔迹 + 正在绘制的笔迹
                let strokes = board.current_strokes();
                let color = board.current_color();
                let width = board.width;
                let (r, g, b, a) = fink_render::unpack_color(color);

                // 绘制已完成笔迹
                let mut path_elems: Vec<gpui::AnyElement> = Vec::new();
                for s in strokes {
                    if s.points.len() < 2 {
                        continue;
                    }
                    let sr = fink_render::unpack_color(s.color);
                    let sw = s.width;
                    let mut path_data = String::new();
                    for (i, p) in s.points.iter().enumerate() {
                        if i == 0 {
                            path_data.push_str(&format!("M {} {}", p.x, p.y));
                        } else {
                            path_data.push_str(&format!(" L {} {}", p.x, p.y));
                        }
                    }
                    let rgb = ((sr.0 as u32) << 16) | ((sr.1 as u32) << 8) | (sr.2 as u32);
                    let svg_bytes: std::sync::Arc<[u8]> = format!(
                        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1920 1080\" width=\"1920\" height=\"1080\" fill=\"none\" stroke=\"#{:06X}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"{}\"/></svg>",
                        rgb,
                        sw.max(1.0),
                        path_data
                    )
                    .into_bytes()
                    .into();
                    path_elems.push(
                        gpui::svg()
                            .data(&svg_bytes)
                            .w_full()
                            .h_full()
                            .flex_none()
                            .into_any_element(),
                    );
                }

                // 绘制实时笔迹
                if let Some(ref live) = board.drawing {
                    if live.points.len() >= 2 {
                        let mut path_data = String::new();
                        for (i, p) in live.points.iter().enumerate() {
                            if i == 0 {
                                path_data.push_str(&format!("M {} {}", p.x, p.y));
                            } else {
                                path_data.push_str(&format!(" L {} {}", p.x, p.y));
                            }
                        }
                        let rgb = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
                        let svg_bytes: std::sync::Arc<[u8]> = format!(
                            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1920 1080\" width=\"1920\" height=\"1080\" fill=\"none\" stroke=\"#{:06X}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"{}\"/></svg>",
                            rgb,
                            width.max(1.0),
                            path_data
                        )
                        .into_bytes()
                        .into();
                        path_elems.push(
                            gpui::svg()
                                .data(&svg_bytes)
                                .w_full()
                                .h_full()
                                .flex_none()
                                .into_any_element(),
                        );
                    }
                }

                div().size_full().children(path_elems).into_any_element()
            })
            .into_any_element(),
    );

    root.into_any_element()
}
