//! 无限画布状态：视图变换 + 多页管理 + 背景网格
//!
//! 纯几何逻辑，不依赖 GPUI，可单测。笔迹一律存世界坐标，
//! 屏幕坐标通过 ViewTransform 双向换算；渲染时对每条笔迹施加同一变换。

use crate::storage::{InkDocument, Page};
use fink_ink::Stroke;

/// 视图变换：平移 (tx,ty)、缩放 zoom、旋转 rotation（弧度）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewTransform {
    pub tx: f32,
    pub ty: f32,
    pub zoom: f32,
    pub rotation: f32,
}

impl Default for ViewTransform {
    fn default() -> Self {
        Self { tx: 0.0, ty: 0.0, zoom: 1.0, rotation: 0.0 }
    }
}

impl ViewTransform {
    pub fn new() -> Self {
        Self::default()
    }

    /// 缩放范围保护，避免除零与极端缩放
    pub fn clamp_zoom(&mut self) {
        self.zoom = self.zoom.clamp(0.15, 12.0);
    }

    /// 世界坐标 → 屏幕坐标
    pub fn world_to_screen(&self, x: f32, y: f32) -> (f32, f32) {
        let c = self.rotation.cos();
        let s = self.rotation.sin();
        let rx = x * c - y * s;
        let ry = x * s + y * c;
        (rx * self.zoom + self.tx, ry * self.zoom + self.ty)
    }

    /// 屏幕坐标 → 世界坐标（world_to_screen 的逆）
    pub fn screen_to_world(&self, x: f32, y: f32) -> (f32, f32) {
        let z = if self.zoom.abs() < 1e-6 { 1e-6 } else { self.zoom };
        let rx = (x - self.tx) / z;
        let ry = (y - self.ty) / z;
        let c = self.rotation.cos();
        let s = self.rotation.sin();
        // 逆旋转矩阵 = [[c, s], [-s, c]]
        (rx * c + ry * s, -rx * s + ry * c)
    }

    /// 以屏幕锚点为中心缩放：锚点下的世界坐标保持不变（滚轮缩放手感）
    pub fn zoom_at(&mut self, screen_x: f32, screen_y: f32, factor: f32) {
        let (wx, wy) = self.screen_to_world(screen_x, screen_y);
        self.zoom *= factor;
        self.clamp_zoom();
        let (nx, ny) = self.world_to_screen(wx, wy);
        self.tx += screen_x - nx;
        self.ty += screen_y - ny;
    }

    /// 以屏幕锚点为中心旋转：锚点下的世界坐标保持不变
    pub fn rotate_at(&mut self, screen_x: f32, screen_y: f32, delta: f32) {
        let (wx, wy) = self.screen_to_world(screen_x, screen_y);
        self.rotation += delta;
        let (nx, ny) = self.world_to_screen(wx, wy);
        self.tx += screen_x - nx;
        self.ty += screen_y - ny;
    }

    /// 平移（屏幕像素增量）
    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.tx += dx;
        self.ty += dy;
    }

    /// 把一条笔迹整体变换到屏幕坐标（渲染前调用，不修改原笔迹）
    pub fn transform_stroke(&self, stroke: &Stroke) -> Stroke {
        let mut out = stroke.clone();
        for p in out.points.iter_mut() {
            let (x, y) = self.world_to_screen(p.x, p.y);
            p.x = x;
            p.y = y;
            // 线宽随缩放等比变化，保持在屏幕上的视觉粗细一致
        }
        out.width = (stroke.width * self.zoom).max(0.5);
        out
    }
}

/// 多页画布文档：在 InkDocument 之上维护"当前页"与增删切换
#[derive(Clone, Debug)]
pub struct CanvasDoc {
    pub doc: InkDocument,
    pub current: usize,
}

impl Default for CanvasDoc {
    fn default() -> Self {
        Self::new()
    }
}

impl CanvasDoc {
    pub fn new() -> Self {
        Self { doc: InkDocument::new(), current: 0 }
    }

    pub fn from_document(doc: InkDocument) -> Self {
        let current = doc.pages.len().saturating_sub(1);
        Self { doc, current }
    }

    pub fn page_count(&self) -> usize {
        self.doc.pages.len()
    }

    pub fn current_page(&self) -> &Page {
        &self.doc.pages[self.current]
    }

    pub fn current_page_mut(&mut self) -> &mut Page {
        &mut self.doc.pages[self.current]
    }

    pub fn current_strokes(&self) -> &[Stroke] {
        &self.current_page().strokes
    }

    /// 切换当前页，越界时钳制
    pub fn goto_page(&mut self, index: usize) {
        self.current = index.min(self.doc.pages.len().saturating_sub(1));
    }

    pub fn next_page(&mut self) -> bool {
        if self.current + 1 < self.doc.pages.len() {
            self.current += 1;
            true
        } else {
            false
        }
    }

    pub fn prev_page(&mut self) -> bool {
        if self.current > 0 {
            self.current -= 1;
            true
        } else {
            false
        }
    }

    /// 在末尾新增空白页并切过去
    pub fn add_page(&mut self) -> usize {
        let index = self.doc.pages.len();
        self.doc.pages.push(Page::new(index));
        self.current = index;
        index
    }

    /// 删除指定页（至少保留一页），返回被删页索引；无可删时返回 None
    pub fn delete_page(&mut self, index: usize) -> Option<usize> {
        if self.doc.pages.len() <= 1 || index >= self.doc.pages.len() {
            return None;
        }
        self.doc.pages.remove(index);
        // 修正 index 字段与当前页指针
        for (i, p) in self.doc.pages.iter_mut().enumerate() {
            p.index = i;
        }
        if self.current >= self.doc.pages.len() {
            self.current = self.doc.pages.len() - 1;
        } else if self.current > index {
            self.current -= 1;
        }
        Some(index)
    }
}

/// 生成网格线在世界坐标中的位置（含原点两侧，覆盖视口范围）
/// 返回 (min, max, step)，渲染循环按 step 递增画直线。
pub fn grid_range(viewport_w: f32, viewport_h: f32, view: &ViewTransform, spacing: f32) -> ((f32, f32), (f32, f32), f32) {
    let s = spacing.max(1.0);
    // 视口四角反变换到世界坐标，取包围盒
    let corners = [
        view.screen_to_world(0.0, 0.0),
        view.screen_to_world(viewport_w, 0.0),
        view.screen_to_world(0.0, viewport_h),
        view.screen_to_world(viewport_w, viewport_h),
    ];
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;
    for (x, y) in corners {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    let start_x = (min_x / s).floor() * s;
    let start_y = (min_y / s).floor() * s;
    ((start_x, max_x), (start_y, max_y), s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fink_ink::{StrokePoint, StrokeStyle};

    #[test]
    fn roundtrip_identity_transform() {
        let t = ViewTransform::default();
        let (sx, sy) = t.world_to_screen(12.5, -7.0);
        let (wx, wy) = t.screen_to_world(sx, sy);
        assert!((wx - 12.5).abs() < 1e-4);
        assert!((wy + 7.0).abs() < 1e-4);
    }

    #[test]
    fn roundtrip_with_pan_zoom_rotation() {
        let t = ViewTransform { tx: 100.0, ty: -40.0, zoom: 1.7, rotation: 0.6 };
        let (sx, sy) = t.world_to_screen(33.0, 21.0);
        let (wx, wy) = t.screen_to_world(sx, sy);
        assert!((wx - 33.0).abs() < 1e-3);
        assert!((wy - 21.0).abs() < 1e-3);
    }

    #[test]
    fn zoom_at_keeps_anchor_world_point() {
        let mut t = ViewTransform { tx: 50.0, ty: 60.0, zoom: 1.0, rotation: 0.3 };
        let anchor = (200.0, 150.0);
        let before = t.screen_to_world(anchor.0, anchor.1);
        t.zoom_at(anchor.0, anchor.1, 1.5);
        let after = t.screen_to_world(anchor.0, anchor.1);
        assert!((before.0 - after.0).abs() < 1e-3);
        assert!((before.1 - after.1).abs() < 1e-3);
    }

    #[test]
    fn rotate_at_keeps_anchor_world_point() {
        let mut t = ViewTransform { tx: 30.0, ty: 20.0, zoom: 1.2, rotation: 0.0 };
        let anchor = (180.0, 90.0);
        let before = t.screen_to_world(anchor.0, anchor.1);
        t.rotate_at(anchor.0, anchor.1, 0.4);
        let after = t.screen_to_world(anchor.0, anchor.1);
        assert!((before.0 - after.0).abs() < 1e-3);
        assert!((before.1 - after.1).abs() < 1e-3);
    }

    #[test]
    fn transform_stroke_scales_points_and_width() {
        let mut s = Stroke::new(1, StrokeStyle::Pen, 0xff000000, 4.0);
        s.push(StrokePoint::new(10.0, 10.0, 1.0, 0.0, 1));
        s.push(StrokePoint::new(20.0, 10.0, 1.0, 1.0, 2));
        let t = ViewTransform { tx: 5.0, ty: 5.0, zoom: 2.0, rotation: 0.0 };
        let out = t.transform_stroke(&s);
        assert!((out.points[0].x - 25.0).abs() < 1e-4);
        assert!((out.width - 8.0).abs() < 1e-4);
        // 原笔迹未被修改
        assert!((s.points[0].x - 10.0).abs() < 1e-4);
    }

    #[test]
    fn canvas_doc_page_management() {
        let mut d = CanvasDoc::new();
        assert_eq!(d.page_count(), 1);
        let p2 = d.add_page();
        assert_eq!(p2, 1);
        assert_eq!(d.current, 1);
        assert!(d.prev_page());
        assert_eq!(d.current, 0);
        assert!(!d.prev_page());
        assert!(d.next_page());
        assert_eq!(d.delete_page(1), Some(1));
        assert_eq!(d.page_count(), 1);
        assert_eq!(d.delete_page(0), None);
    }

    #[test]
    fn grid_range_covers_viewport() {
        let t = ViewTransform::default();
        let ((x0, x1), (y0, y1), step) = grid_range(800.0, 600.0, &t, 50.0);
        assert!(x0 <= 0.0 && x1 >= 800.0);
        assert!(y0 <= 0.0 && y1 >= 600.0);
        assert_eq!(step, 50.0);
    }
}
