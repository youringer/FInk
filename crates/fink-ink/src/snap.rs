//! 端点吸附：落笔点靠近已有笔画的端点/顶点时自动吸附过去
//!
//! 这是报告里 ICC-CE 有、我们标"部分"的能力（此前只有几何工具锚定）。
//! 纯几何、无平台依赖，可单测。
//!
//! 规则：
//! - 只吸附"起点"（落笔第一点），避免整条笔迹被拉歪
//! - 候选点：每笔的首尾端点；可选是否包含中间顶点
//! - 距离在阈值内取最近者；超过阈值则原样返回

/// 吸附结果
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapResult {
    pub x: f32,
    pub y: f32,
    /// 是否发生了吸附
    pub snapped: bool,
    /// 吸附到哪条笔画的哪个端点（索引, 是否起点）
    pub target: Option<(usize, bool)>,
}

/// 吸附配置
#[derive(Clone, Copy, Debug)]
pub struct SnapConfig {
    /// 吸附半径（像素）
    pub radius: f32,
    /// 是否把中间顶点也作为候选
    pub include_vertices: bool,
}

impl Default for SnapConfig {
    fn default() -> Self {
        Self { radius: 12.0, include_vertices: false }
    }
}

fn dist2(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = ax - bx;
    let dy = ay - by;
    dx * dx + dy * dy
}

/// 把点 (x,y) 吸附到 strokes 中最近的端点。
/// strokes: 每条笔画的点集 (x,y)。
pub fn snap_point(
    x: f32,
    y: f32,
    strokes: &[Vec<(f32, f32)>],
    config: &SnapConfig,
) -> SnapResult {
    let radius2 = config.radius * config.radius;
    let mut best: Option<(f32, f32, f32, usize, bool)> = None; // x,y,d2,stroke_idx,is_start

    for (si, pts) in strokes.iter().enumerate() {
        if pts.is_empty() { continue; }
        // 首尾端点
        let candidates: Vec<((f32, f32), bool)> = {
            let mut v = vec![(pts[0], true)];
            if pts.len() > 1 {
                v.push((*pts.last().unwrap(), false));
            }
            if config.include_vertices {
                for &p in &pts[1..pts.len().saturating_sub(1)] {
                    v.push((p, false));
                }
            }
            v
        };
        for ((px, py), is_start) in candidates {
            let d = dist2(x, y, px, py);
            if d <= radius2 && best.map_or(true, |b| d < b.2) {
                best = Some((px, py, d, si, is_start));
            }
        }
    }

    match best {
        Some((px, py, _, si, is_start)) => SnapResult {
            x: px, y: py, snapped: true, target: Some((si, is_start)),
        },
        None => SnapResult { x, y, snapped: false, target: None },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snaps_to_near_endpoint() {
        let strokes = vec![vec![(10.0, 10.0), (50.0, 50.0)]];
        let r = snap_point(12.0, 11.0, &strokes, &SnapConfig::default());
        assert!(r.snapped);
        assert_eq!((r.x, r.y), (10.0, 10.0));
        assert_eq!(r.target, Some((0, true)));
    }

    #[test]
    fn snaps_to_end_when_closer() {
        let strokes = vec![vec![(10.0, 10.0), (50.0, 50.0)]];
        let r = snap_point(49.0, 49.0, &strokes, &SnapConfig::default());
        assert!(r.snapped);
        assert_eq!((r.x, r.y), (50.0, 50.0));
        assert_eq!(r.target, Some((0, false)));
    }

    #[test]
    fn no_snap_outside_radius() {
        let strokes = vec![vec![(10.0, 10.0), (50.0, 50.0)]];
        let r = snap_point(100.0, 100.0, &strokes, &SnapConfig::default());
        assert!(!r.snapped);
        assert_eq!((r.x, r.y), (100.0, 100.0));
    }

    #[test]
    fn vertex_snap_only_when_enabled() {
        let strokes = vec![vec![(0.0, 0.0), (10.0, 10.0), (20.0, 0.0)]];
        let near_mid = (11.0, 9.0);
        let off = snap_point(near_mid.0, near_mid.1, &strokes, &SnapConfig::default());
        assert!(!off.snapped);
        let cfg = SnapConfig { include_vertices: true, ..Default::default() };
        let on = snap_point(near_mid.0, near_mid.1, &strokes, &cfg);
        assert!(on.snapped);
        assert_eq!((on.x, on.y), (10.0, 10.0));
    }

    #[test]
    fn empty_strokes_no_snap() {
        let r = snap_point(5.0, 5.0, &[], &SnapConfig::default());
        assert!(!r.snapped);
    }
}
