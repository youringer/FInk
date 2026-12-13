//! 几何工具：参数化图形生成（取 ICC-CE 丰富几何工具之长）
//! 每个函数把"两个锚点 + 参数"转成点集，交给普通笔迹管线渲染。

/// 几何工具类型
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeTool {
    Line,        /// 直线
    DashedLine,  /// 虚线
    Arrow,       /// 带箭头直线
    Parallel,    /// 平行线（多条）
    Rectangle,   /// 矩形/正方形
    Circle,      /// 正圆
    Ellipse,     /// 椭圆
    /// 平面直角坐标系
    Axis2D,
    /// 空间直角坐标系
    Axis3D,
}

/// 生成直线点集
pub fn line(x0: f32, y0: f32, x1: f32, y1: f32, segments: usize) -> Vec<(f32, f32)> {
    let n = segments.max(2);
    (0..n)
        .map(|i| {
            let t = i as f32 / (n - 1) as f32;
            (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t)
        })
        .collect()
}

/// 生成虚线：返回多段（每段是连续点集）
pub fn dashed_line(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    dash_len: f32,
    gap_len: f32,
    segments_per_dash: usize,
) -> Vec<Vec<(f32, f32)>> {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let total = (dx * dx + dy * dy).sqrt();
    if total < 1e-4 {
        return Vec::new();
    }
    let ux = dx / total;
    let uy = dy / total;
    let period = dash_len + gap_len;
    if period <= 0.0 {
        return Vec::new();
    }
    let mut dashes = Vec::new();
    let mut s = 0.0;
    while s < total {
        let e = (s + dash_len).min(total);
        let mut seg = Vec::new();
        for i in 0..segments_per_dash.max(2) {
            let t = s + (e - s) * (i as f32 / (segments_per_dash.max(2) - 1) as f32);
            seg.push((x0 + ux * t, y0 + uy * t));
        }
        dashes.push(seg);
        s += period;
    }
    dashes
}

/// 生成带箭头直线：主线 + 两条箭头翼
pub fn arrow(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    head_len: f32,
) -> Vec<Vec<(f32, f32)>> {
    let mut parts = vec![line(x0, y0, x1, y1, 2)];
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-4 {
        return parts;
    }
    let ux = dx / len;
    let uy = dy / len;
    let h = head_len.min(len * 0.4);
    let spread = 0.5; // 箭头张角弧度的一半
    for sign in [-1.0f32, 1.0] {
        let angle = sign * spread;
        let cos_a = angle.cos();
        let sin_a = angle.sin();
        let wx = ux * cos_a - uy * sin_a;
        let wy = ux * sin_a + uy * cos_a;
        parts.push(line(x1, y1, x1 - wx * h, y1 - wy * h, 2));
    }
    parts
}

/// 生成平行线（count 条，间距 spacing，沿法线方向排列）
pub fn parallel_lines(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    count: usize,
    spacing: f32,
) -> Vec<Vec<(f32, f32)>> {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-4 || count == 0 {
        return Vec::new();
    }
    let nx = -dy / len;
    let ny = dx / len;
    let half = (count as f32 - 1.0) * 0.5;
    (0..count)
        .map(|i| {
            let offset = (i as f32 - half) * spacing;
            line(x0 + nx * offset, y0 + ny * offset, x1 + nx * offset, y1 + ny * offset, 2)
        })
        .collect()
}

/// 生成矩形（两点为对角）
pub fn rectangle(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<(f32, f32)> {
    vec![
        (x0, y0),
        (x1, y0),
        (x1, y1),
        (x0, y1),
        (x0, y0),
    ]
}

/// 生成正圆（中心 cx,cy 半径 r）
pub fn circle(cx: f32, cy: f32, r: f32, segments: usize) -> Vec<(f32, f32)> {
    let n = segments.max(16);
    let mut pts = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let a = i as f32 * std::f32::consts::TAU / n as f32;
        pts.push((cx + r * a.cos(), cy + r * a.sin()));
    }
    pts
}

/// 生成椭圆（中心 cx,cy，横/纵半轴 rx,ry）
pub fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32, segments: usize) -> Vec<(f32, f32)> {
    let n = segments.max(16);
    let mut pts = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let a = i as f32 * std::f32::consts::TAU / n as f32;
        pts.push((cx + rx * a.cos(), cy + ry * a.sin()));
    }
    pts
}

/// 生成平面直角坐标系（原点 cx,cy，轴长 len，带箭头）
pub fn axis_2d(cx: f32, cy: f32, len: f32, head: f32) -> Vec<Vec<(f32, f32)>> {
    vec![
        line(cx - len, cy, cx + len, cy, 2),
        line(cx, cy + len, cx, cy - len, 2),
        vec![(cx + len, cy), (cx + len - head, cy - head * 0.4)],
        vec![(cx + len, cy), (cx + len - head, cy + head * 0.4)],
        vec![(cx, cy - len), (cx - head * 0.4, cy - len + head)],
        vec![(cx, cy - len), (cx + head * 0.4, cy - len + head)],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_endpoints() {
        let pts = line(0.0, 0.0, 10.0, 10.0, 2);
        assert_eq!(pts, vec![(0.0, 0.0), (10.0, 10.0)]);
    }

    #[test]
    fn dashed_line_produces_multiple_segments() {
        let dashes = dashed_line(0.0, 0.0, 100.0, 0.0, 10.0, 10.0, 2);
        assert!(dashes.len() >= 4);
        assert_eq!(dashes[0].len(), 2);
    }

    #[test]
    fn arrow_has_three_parts() {
        let parts = arrow(0.0, 0.0, 50.0, 0.0, 12.0);
        assert_eq!(parts.len(), 3);
    }

    #[test]
    fn parallel_lines_count() {
        let parts = parallel_lines(0.0, 0.0, 50.0, 0.0, 3, 10.0);
        assert_eq!(parts.len(), 3);
    }

    #[test]
    fn circle_closed() {
        let pts = circle(0.0, 0.0, 10.0, 32);
        let a = pts.first().unwrap();
        let b = pts.last().unwrap();
        let d = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
        assert!(d < 1e-3, "圆首尾应闭合，实际偏差 {}", d);
    }

    #[test]
    fn rectangle_five_points_closed() {
        let pts = rectangle(0.0, 0.0, 10.0, 20.0);
        assert_eq!(pts.len(), 5);
        assert_eq!(pts.first(), pts.last());
    }
}
