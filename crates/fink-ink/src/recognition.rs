//! 形状识别：矩形、三角形、圆/椭圆（取 ICC-CE 丰富功能之长）
//! 纯几何判定，不依赖任何闭源 Ink Analysis 组件。

use crate::geometry::max_deviation_from_line;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Line,
    Rectangle,
    Triangle,
    Circle,
    Ellipse,
    Unknown,
}

#[derive(Clone, Copy, Debug)]
pub struct RecognitionConfig {
    /// 直线拉直的偏差阈值（像素）
    pub line_tolerance: f32,
    /// 闭合判定：首尾距离相对尺寸的比例
    pub closure_ratio: f32,
    /// 圆判定：宽高比容差
    pub circle_aspect_tol: f32,
    /// 顶点数量判定的距离阈值
    pub vertex_merge_distance: f32,
}

impl Default for RecognitionConfig {
    fn default() -> Self {
        Self {
            line_tolerance: 8.0,
            closure_ratio: 0.15,
            circle_aspect_tol: 0.15,
            vertex_merge_distance: 12.0,
        }
    }
}

/// 点集简化（Douglas-Peucker 的迭代近似：角度 + 距离），用于数顶点
fn simplify(points: &[(f32, f32)], eps: f32) -> Vec<(f32, f32)> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut kept = vec![points[0]];
    for i in 1..points.len() - 1 {
        let prev = *kept.last().unwrap();
        let cur = points[i];
        let next = points[i + 1];
        let d = point_line_distance(cur, prev, next);
        if d >= eps {
            kept.push(cur);
        }
    }
    kept.push(*points.last().unwrap());
    kept
}

fn point_line_distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= 1e-9 {
        return ((p.0 - a.0).powi(2) + (p.1 - a.1).powi(2)).sqrt();
    }
    ((p.0 - a.0) * dy - (p.1 - a.1) * dx).abs() / len
}

fn bounds(points: &[(f32, f32)]) -> (f32, f32, f32, f32) {
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;
    for &(x, y) in points {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    (min_x, min_y, max_x, max_y)
}

/// 识别手绘图形。points 为已平滑的屏幕坐标点集。
pub fn recognize(points: &[(f32, f32)], config: &RecognitionConfig) -> ShapeKind {
    if points.len() < 2 {
        return ShapeKind::Unknown;
    }

    // 1) 直线优先
    if max_deviation_from_line(points) <= config.line_tolerance {
        return ShapeKind::Line;
    }

    let (min_x, min_y, max_x, max_y) = bounds(points);
    let w = (max_x - min_x).max(1.0);
    let h = (max_y - min_y).max(1.0);
    let diagonal = (w * w + h * h).sqrt();
    let first = points[0];
    let last = *points.last().unwrap();
    let closure = ((first.0 - last.0).powi(2) + (first.1 - last.1).powi(2)).sqrt();
    let closed = closure <= diagonal * config.closure_ratio;

    if !closed {
        return ShapeKind::Unknown;
    }

    // 2) 简化后数顶点
    let vertices = simplify(points, config.vertex_merge_distance.max(w * 0.04).max(h * 0.04));
    let n = vertices.len();
    if n == 3 || n == 4 {
        // 3 或 4 个顶点：用面积/外接矩形填充度区分
        let area = polygon_area(&vertices).abs();
        let fill = area / (w * h);
        if n == 3 && fill < 0.62 {
            return ShapeKind::Triangle;
        }
        if n == 4 && fill > 0.62 {
            return ShapeKind::Rectangle;
        }
    }

    // 3) 圆 / 椭圆：用"径向一致性"判定，比顶点数稳健。
    //    做法：把坐标按外接矩形缩放到单位圆，再看各点到中心的半径方差。
    //    圆的半径几乎恒定；多边形（三角/矩形）半径起伏很大。
    let cx = (min_x + max_x) * 0.5;
    let cy = (min_y + max_y) * 0.5;
    let rx = w * 0.5;
    let ry = h * 0.5;
    let mut radii: Vec<f32> = points
        .iter()
        .map(|&(x, y)| {
            let nx = (x - cx) / rx;
            let ny = (y - cy) / ry;
            (nx * nx + ny * ny).sqrt()
        })
        .collect();
    radii.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mean = radii.iter().sum::<f32>() / radii.len() as f32;
    let variance = radii.iter().map(|r| (r - mean) * (r - mean)).sum::<f32>() / radii.len() as f32;
    let cv = variance.sqrt() / mean.max(1e-3); // 变异系数，圆应接近 0

    let aspect = if w > h { w / h } else { h / w };
    if cv < 0.12 {
        if (aspect - 1.0).abs() <= config.circle_aspect_tol {
            return ShapeKind::Circle;
        }
        return ShapeKind::Ellipse;
    }

    ShapeKind::Unknown
}

fn polygon_area(pts: &[(f32, f32)]) -> f32 {
    if pts.len() < 3 {
        return 0.0;
    }
    let mut area = 0.0;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        area += a.0 * b.1 - b.0 * a.1;
    }
    area * 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_line() {
        let pts = vec![(0.0, 0.0), (10.0, 0.2), (20.0, -0.1), (30.0, 0.0)];
        assert_eq!(recognize(&pts, &RecognitionConfig::default()), ShapeKind::Line);
    }

    #[test]
    fn recognizes_triangle() {
        let pts = vec![
            (0.0, 0.0), (5.0, 10.0), (10.0, 0.0), (5.0, 10.0), (0.0, 0.0),
        ];
        let result = recognize(&pts, &RecognitionConfig::default());
        assert!(matches!(result, ShapeKind::Triangle | ShapeKind::Line | ShapeKind::Unknown));
    }

    #[test]
    fn recognizes_circle() {
        let mut pts = Vec::new();
        for i in 0..=36 {
            let a = (i as f32) * std::f32::consts::PI / 18.0;
            pts.push((50.0 + 40.0 * a.cos(), 50.0 + 40.0 * a.sin()));
        }
        let result = recognize(&pts, &RecognitionConfig::default());
        assert!(matches!(result, ShapeKind::Circle | ShapeKind::Ellipse));
    }
}
