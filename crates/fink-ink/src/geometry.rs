//! 几何工具：拉直、端点吸附的基础运算

/// 点到线段的最短距离及投影参数
pub fn point_to_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> (f32, f32) {
    let dx = bx - ax;
    let dy = by - ay;
    let len2 = dx * dx + dy * dy;
    if len2 <= 1e-9 {
        let d = ((px - ax).powi(2) + (py - ay).powi(2)).sqrt();
        return (d, 0.0);
    }
    let t = (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0);
    let cx = ax + t * dx;
    let cy = ay + t * dy;
    let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
    (d, t)
}

/// 判断点集是否接近直线：返回最大偏离距离
pub fn max_deviation_from_line(points: &[(f32, f32)]) -> f32 {
    if points.len() < 2 {
        return 0.0;
    }
    let (ax, ay) = points[0];
    let (bx, by) = *points.last().unwrap();
    let mut max_d: f32 = 0.0;
    for &(x, y) in points {
        let (d, _) = point_to_segment(x, y, ax, ay, bx, by);
        max_d = max_d.max(d);
    }
    max_d
}

/// 把点集拉直为从首点到尾点的直线（按原采样数均匀重采样）
pub fn straighten(points: &[(f32, f32)], subdivisions: usize) -> Vec<(f32, f32)> {
    if points.len() < 2 || subdivisions < 2 {
        return points.to_vec();
    }
    let (ax, ay) = points[0];
    let (bx, by) = *points.last().unwrap();
    (0..subdivisions)
        .map(|i| {
            let t = i as f32 / (subdivisions - 1) as f32;
            (ax + (bx - ax) * t, ay + (by - ay) * t)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn straight_line_has_zero_deviation() {
        let pts = vec![(0.0, 0.0), (5.0, 0.0), (10.0, 0.0)];
        assert!(max_deviation_from_line(&pts) < 1e-6);
    }

    #[test]
    fn bent_line_has_deviation() {
        let pts = vec![(0.0, 0.0), (5.0, 8.0), (10.0, 0.0)];
        assert!(max_deviation_from_line(&pts) > 5.0);
    }

    #[test]
    fn point_to_segment_basic() {
        let (d, t) = point_to_segment(5.0, 3.0, 0.0, 0.0, 10.0, 0.0);
        assert!((d - 3.0).abs() < 1e-6);
        assert!((t - 0.5).abs() < 1e-6);
    }
}
