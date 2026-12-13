//! 实时平滑 / 手抖修正
//! 提供两档：轻量（落笔实时）与高质量（抬笔后重算）。
//! 核心是 Chaikin 角切割 + 自适应 Catmull-Rom 插值，兼顾流畅与保形。

use crate::stroke::{Stroke, StrokePoint};

/// 平滑强度配置
#[derive(Clone, Copy, Debug)]
pub struct SmoothConfig {
    /// Chaikin 迭代次数（0=不平滑）
    pub iterations: u8,
    /// 是否做 Catmull-Rom 加密
    pub interpolate: bool,
    /// 每个线段插值出的子段数
    pub subdivisions: usize,
    /// 抖动阈值：距离小于此值的相邻点视为噪声并合并
    pub min_distance: f32,
}

impl Default for SmoothConfig {
    fn default() -> Self {
        Self { iterations: 0, interpolate: false, subdivisions: 4, min_distance: 0.5 }
    }
}

impl SmoothConfig {
    /// 落笔实时：极低延迟，只去噪不重采样
    pub fn realtime() -> Self {
        Self { iterations: 0, interpolate: false, subdivisions: 1, min_distance: 1.0 }
    }

    /// 抬笔高质量：角切割 + 插值，得到顺滑最终墨迹
    pub fn high_quality() -> Self {
        Self { iterations: 2, interpolate: true, subdivisions: 4, min_distance: 0.35 }
    }
}

/// 去除距离过近的抖动点（保留首尾）
pub fn deduplicate(points: &[StrokePoint], min_distance: f32) -> Vec<StrokePoint> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut out: Vec<StrokePoint> = Vec::with_capacity(points.len());
    out.push(points[0]);
    for &p in &points[1..points.len() - 1] {
        if p.distance_to(out.last().unwrap()) >= min_distance {
            out.push(p);
        }
    }
    out.push(*points.last().unwrap());
    out
}

/// Chaikin 角切割：把每条边的 1/4 与 3/4 处作为新点，快速收敛到平滑曲线
pub fn chaikin(points: &[StrokePoint], iterations: u8) -> Vec<StrokePoint> {
    if points.len() < 3 || iterations == 0 {
        return points.to_vec();
    }
    let mut current = points.to_vec();
    for _ in 0..iterations {
        if current.len() < 3 {
            break;
        }
        let mut next = Vec::with_capacity(current.len() * 2);
        next.push(current[0]);
        for w in current.windows(2) {
            let a = &w[0];
            let b = &w[1];
            let q = lerp_point(a, b, 0.25);
            let r = lerp_point(a, b, 0.75);
            next.push(q);
            next.push(r);
        }
        next.push(*current.last().unwrap());
        current = next;
    }
    current
}

fn lerp_point(a: &StrokePoint, b: &StrokePoint, t: f32) -> StrokePoint {
    StrokePoint {
        x: a.x + (b.x - a.x) * t,
        y: a.y + (b.y - a.y) * t,
        pressure: a.pressure + (b.pressure - a.pressure) * t,
        tilt_x: a.tilt_x + (b.tilt_x - a.tilt_x) * t,
        tilt_y: a.tilt_y + (b.tilt_y - a.tilt_y) * t,
        t: a.t + (b.t - a.t) * t,
        id: b.id,
    }
}

/// Catmull-Rom 插值（均匀参数），在相邻点间加密采样
fn catmull_rom(p0: &StrokePoint, p1: &StrokePoint, p2: &StrokePoint, p3: &StrokePoint, t: f32) -> StrokePoint {
    let t2 = t * t;
    let t3 = t2 * t;
    let calc = |a: f32, b: f32, c: f32, d: f32| -> f32 {
        0.5 * ((2.0 * b) + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
            + (-a + 3.0 * b - 3.0 * c + d) * t3)
    };
    StrokePoint {
        x: calc(p0.x, p1.x, p2.x, p3.x),
        y: calc(p0.y, p1.y, p2.y, p3.y),
        pressure: calc(p0.pressure, p1.pressure, p2.pressure, p3.pressure).clamp(0.0, 1.0),
        tilt_x: calc(p0.tilt_x, p1.tilt_x, p2.tilt_x, p3.tilt_x),
        tilt_y: calc(p0.tilt_y, p1.tilt_y, p2.tilt_y, p3.tilt_y),
        t: p1.t + (p2.t - p1.t) * t,
        id: p2.id,
    }
}

/// 对点集做 Catmull-Rom 加密
pub fn interpolate(points: &[StrokePoint], subdivisions: usize) -> Vec<StrokePoint> {
    if points.len() < 3 || subdivisions < 2 {
        return points.to_vec();
    }
    let n = points.len();
    let mut out = Vec::with_capacity((n - 1) * subdivisions + 1);
    for i in 0..n - 1 {
        let p0 = &points[i.saturating_sub(1)];
        let p1 = &points[i];
        let p2 = &points[i + 1];
        let p3 = &points[(i + 2).min(n - 1)];
        for s in 0..subdivisions {
            out.push(catmull_rom(p0, p1, p2, p3, s as f32 / subdivisions as f32));
        }
    }
    out.push(*points.last().unwrap());
    out
}

/// 按配置平滑一条笔迹，返回新的点集（不修改原笔迹）
pub fn smooth_stroke(stroke: &Stroke, config: SmoothConfig) -> Vec<StrokePoint> {
    if stroke.is_empty() {
        return Vec::new();
    }
    let mut pts = deduplicate(&stroke.points, config.min_distance);
    if config.iterations > 0 {
        pts = chaikin(&pts, config.iterations);
    }
    if config.interpolate {
        pts = interpolate(&pts, config.subdivisions);
    }
    pts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stroke::{StrokeStyle, PointId};

    fn make_stroke(pts: &[(f32, f32)]) -> Stroke {
        let mut s = Stroke::new(1, StrokeStyle::Pen, 0xff000000, 5.0);
        for (i, &(x, y)) in pts.iter().enumerate() {
            s.push(StrokePoint::new(x, y, 1.0, i as f32 * 10.0, i as PointId));
        }
        s
    }

    #[test]
    fn dedup_removes_close_points() {
        let pts = vec![
            StrokePoint::new(0.0, 0.0, 1.0, 0.0, 1),
            StrokePoint::new(0.1, 0.0, 1.0, 1.0, 2),
            StrokePoint::new(10.0, 0.0, 1.0, 2.0, 3),
        ];
        let out = deduplicate(&pts, 0.5);
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn chaikin_smooths_corner() {
        let s = make_stroke(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)]);
        let out = chaikin(&s.points, 1);
        assert!(out.len() > s.len());
    }

    #[test]
    fn high_quality_produces_more_points() {
        let s = make_stroke(&[(0.0, 0.0), (10.0, 5.0), (20.0, 0.0), (30.0, 8.0)]);
        let out = smooth_stroke(&s, SmoothConfig::high_quality());
        assert!(out.len() > s.len());
    }
}
