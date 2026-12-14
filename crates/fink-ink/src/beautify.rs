//! 手写美化与端点吸附（纯几何，可单测）
//! - snap_endpoint：把笔迹端点吸附到附近已有端点或网格交点
//! - beautify：按识别出的图形类型，把手绘点集替换为规整几何
//! - concentric_circles / tangent_circles / sphere_section：教学常用图形生成

use crate::recognition::ShapeKind;

/// 端点吸附结果：吸附后的 (x, y)，以及是否发生了吸附
fn snap_point(
    p: (f32, f32),
    anchors: &[(f32, f32)],
    grid: f32,
    tolerance: f32,
) -> ((f32, f32), bool) {
    // 优先吸附到已有端点
    let mut best: Option<((f32, f32), f32)> = None;
    for &a in anchors {
        let d = ((p.0 - a.0).powi(2) + (p.1 - a.1).powi(2)).sqrt();
        if d <= tolerance && best.map(|(_, bd)| d < bd).unwrap_or(true) {
            best = Some((a, d));
        }
    }
    if let Some((a, _)) = best {
        return (a, true);
    }
    // 其次吸附到网格交点
    if grid > 0.0 {
        let gx = (p.0 / grid).round() * grid;
        let gy = (p.1 / grid).round() * grid;
        let d = ((p.0 - gx).powi(2) + (p.1 - gy).powi(2)).sqrt();
        if d <= tolerance {
            return ((gx, gy), true);
        }
    }
    (p, false)
}

/// 吸附一条笔迹的首尾端点到锚点集合或网格
pub fn snap_endpoint(
    points: &[(f32, f32)],
    anchors: &[(f32, f32)],
    grid: f32,
    tolerance: f32,
) -> (Vec<(f32, f32)>, bool) {
    if points.is_empty() {
        return (Vec::new(), false);
    }
    let mut out = points.to_vec();
    let (first, s1) = snap_point(points[0], anchors, grid, tolerance);
    out[0] = first;
    let (last, s2) = snap_point(*points.last().unwrap(), anchors, grid, tolerance);
    *out.last_mut().unwrap() = last;
    (out, s1 || s2)
}

/// 按识别结果把手绘点集美化为规整图形。
/// 返回规整后的点集；无法美化时返回原样。
pub fn beautify(points: &[(f32, f32)], kind: ShapeKind, subdivisions: usize) -> Vec<(f32, f32)> {
    if points.len() < 2 {
        return points.to_vec();
    }
    let (min_x, min_y, max_x, max_y) = {
        let mut a = f32::MAX;
        let mut b = f32::MAX;
        let mut c = f32::MIN;
        let mut d = f32::MIN;
        for &(x, y) in points {
            a = a.min(x);
            b = b.min(y);
            c = c.max(x);
            d = d.max(y);
        }
        (a, b, c, d)
    };
    let n = subdivisions.max(8);
    match kind {
        ShapeKind::Line => crate::geometry::straighten(points, n),
        ShapeKind::Rectangle => {
            let corners = [(min_x, min_y), (max_x, min_y), (max_x, max_y), (min_x, max_y), (min_x, min_y)];
            resample_polyline(&corners, n)
        }
        ShapeKind::Triangle => {
            let (cx, _) = ((min_x + max_x) * 0.5, (min_y + max_y) * 0.5);
            let corners = [(cx, min_y), (max_x, max_y), (min_x, max_y), (cx, min_y)];
            resample_polyline(&corners, n)
        }
        ShapeKind::Circle | ShapeKind::Ellipse => {
            let cx = (min_x + max_x) * 0.5;
            let cy = (min_y + max_y) * 0.5;
            let rx = (max_x - min_x) * 0.5;
            let ry = (max_y - min_y) * 0.5;
            let mut out = Vec::with_capacity(n + 1);
            for i in 0..=n {
                let a = (i as f32) * std::f32::consts::TAU / (n as f32);
                out.push((cx + rx * a.cos(), cy + ry * a.sin()));
            }
            out
        }
        // 组合图形（同心圆/相切圆/球截面）由多笔识别处理，单笔美化保持原样
        ShapeKind::ConcentricCircles | ShapeKind::TangentCircles | ShapeKind::SphereSection
        | ShapeKind::Unknown => points.to_vec(),
    }
}

/// 沿折线均匀重采样（保持闭合）
fn resample_polyline(poly: &[(f32, f32)], count: usize) -> Vec<(f32, f32)> {
    let mut seg_len = Vec::with_capacity(poly.len().saturating_sub(1));
    let mut total = 0.0f32;
    for w in poly.windows(2) {
        let d = ((w[0].0 - w[1].0).powi(2) + (w[0].1 - w[1].1).powi(2)).sqrt();
        seg_len.push(d);
        total += d;
    }
    if total <= 1e-6 {
        return poly.to_vec();
    }
    let mut out = Vec::with_capacity(count + 1);
    for i in 0..=count {
        let target = total * (i as f32 / count as f32);
        let mut acc = 0.0f32;
        for (j, &len) in seg_len.iter().enumerate() {
            if acc + len >= target || j == seg_len.len() - 1 {
                let t = ((target - acc) / len.max(1e-6)).clamp(0.0, 1.0);
                out.push((
                    poly[j].0 + (poly[j + 1].0 - poly[j].0) * t,
                    poly[j].1 + (poly[j + 1].1 - poly[j].1) * t,
                ));
                break;
            }
            acc += len;
        }
    }
    out
}

/// 同心圆：给定中心、半径列表与每圆分段数
pub fn concentric_circles(cx: f32, cy: f32, radii: &[f32], segments: usize) -> Vec<Vec<(f32, f32)>> {
    radii.iter().map(|&r| {
        (0..=segments)
            .map(|i| {
                let a = (i as f32) * std::f32::consts::TAU / (segments as f32);
                (cx + r * a.cos(), cy + r * a.sin())
            })
            .collect()
    }).collect()
}

/// 相切圆：在水平线上依次外切，返回各圆点集
pub fn tangent_circles(x0: f32, y: f32, radii: &[f32], segments: usize) -> Vec<Vec<(f32, f32)>> {
    let mut out = Vec::new();
    let mut cx = x0;
    for (i, &r) in radii.iter().enumerate() {
        out.push(concentric_circles(cx, y, &[r], segments).remove(0));
        if i + 1 < radii.len() {
            // 相邻外切：圆心距 = 当前半径 + 下一半径
            cx += r + radii[i + 1];
        }
    }
    out
}

/// 球截面：用一组同心椭圆表示球体截面的透视（ry = rx * flatten）
pub fn sphere_section(cx: f32, cy: f32, radius: f32, flatten: f32, count: usize, segments: usize) -> Vec<Vec<(f32, f32)>> {
    (0..count).map(|k| {
        let t = if count <= 1 { 0.0 } else { (k as f32) / (count - 1) as f32 * 2.0 - 1.0 };
        let rx = radius * (1.0 - t * t).max(0.0).sqrt();
        let ry = rx * flatten;
        let yy = cy + t * radius * flatten;
        (0..=segments)
            .map(|i| {
                let a = (i as f32) * std::f32::consts::TAU / (segments as f32);
                (cx + rx * a.cos(), yy + ry * a.sin())
            })
            .collect()
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snap_to_nearby_anchor() {
        let (pts, snapped) = snap_endpoint(&[(10.0, 10.0), (50.0, 50.0)], &[(12.0, 11.0)], 0.0, 5.0);
        assert!(snapped);
        assert_eq!(pts[0], (12.0, 11.0));
        assert_eq!(pts[1], (50.0, 50.0));
    }

    #[test]
    fn snap_to_grid() {
        let (pts, snapped) = snap_endpoint(&[(48.0, 49.0), (100.0, 100.0)], &[], 10.0, 3.0);
        assert!(snapped);
        assert_eq!(pts[0], (50.0, 50.0));
    }

    #[test]
    fn beautify_rectangle_is_axis_aligned() {
        let hand = vec![(0.0, 0.0), (98.0, 2.0), (100.0, 99.0), (1.0, 100.0), (0.0, 0.0)];
        let out = beautify(&hand, ShapeKind::Rectangle, 16);
        assert!(out.len() >= 16);
        // 所有点落在规整矩形边界上（允许微小浮点误差）
        for &(x, y) in &out {
            assert!((x - 0.0).abs() < 0.5 || (x - 100.0).abs() < 0.5
                || (y - 0.0).abs() < 0.5 || (y - 100.0).abs() < 0.5);
        }
    }

    #[test]
    fn concentric_count_matches() {
        let circles = concentric_circles(0.0, 0.0, &[10.0, 20.0, 30.0], 12);
        assert_eq!(circles.len(), 3);
        assert_eq!(circles[0].len(), 13);
    }

    #[test]
    fn sphere_section_ellipse_widths() {
        let rings = sphere_section(0.0, 0.0, 50.0, 0.4, 5, 16);
        assert_eq!(rings.len(), 5);
        // 中间环最宽
        let width = |pts: &[(f32, f32)]| {
            pts.iter().map(|p| p.0).fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)))
        };
        let (min_mid, max_mid) = width(&rings[2]);
        let (min_edge, max_edge) = width(&rings[0]);
        assert!(max_mid - min_mid > max_edge - min_edge);
    }
}
