//! 橡皮擦：点擦（局部打断笔迹）与笔画擦除
//! 支持点擦/笔画擦/范围擦，以及按笔速自动调整橡皮粗细。

use crate::geometry::point_to_segment;
use crate::stroke::Stroke;

#[derive(Clone, Debug)]
pub enum EraseResult {
    /// 笔迹完全未触碰
    Untouched,
    /// 笔迹被整体移除
    Removed,
    /// 笔迹被局部切割，返回新的分段
    Split(Vec<Stroke>),
}

/// 单点/单段擦除：把每条笔迹中靠近橡皮线段的点剔除，断成多段。
/// radius 为橡皮半径（像素）。保留长度 >= 2 点的分段。
pub fn erase_by_point(
    strokes: &[Stroke],
    ex: f32,
    ey: f32,
    radius: f32,
    min_segment_len: usize,
) -> Vec<(usize, EraseResult)> {
    strokes
        .iter()
        .enumerate()
        .filter_map(|(idx, stroke)| {
            let mut segments: Vec<Stroke> = Vec::new();
            let mut current = stroke.clone();
            current.points.clear();
            let mut touched = false;
            for p in &stroke.points {
                let dx = p.x - ex;
                let dy = p.y - ey;
                if dx * dx + dy * dy <= radius * radius {
                    touched = true;
                    if current.len() >= min_segment_len {
                        segments.push(current.clone());
                    }
                    current.points.clear();
                } else {
                    current.push(*p);
                }
            }
            if current.len() >= min_segment_len {
                segments.push(current);
            }
            if !touched {
                Some((idx, EraseResult::Untouched))
            } else if segments.is_empty() {
                Some((idx, EraseResult::Removed))
            } else {
                Some((idx, EraseResult::Split(segments)))
            }
        })
        .collect()
}

/// 笔画擦除：命中任意点即整条删除
pub fn erase_by_stroke(strokes: &[Stroke], ex: f32, ey: f32, radius: f32) -> Vec<usize> {
    strokes
        .iter()
        .enumerate()
        .filter(|(_, stroke)| {
            stroke.points.iter().any(|p| {
                let dx = p.x - ex;
                let dy = p.y - ey;
                dx * dx + dy * dy <= radius * radius
            })
        })
        .map(|(idx, _)| idx)
        .collect()
}

/// 笔速橡皮半径：笔越快橡皮越细
pub fn speed_eraser_radius(base: f32, speed: f32, reference: f32) -> f32 {
    if reference <= 0.0 {
        return base;
    }
    let factor = 1.0 - 0.6 * (speed / reference).clamp(0.0, 1.0);
    (base * factor).max(1.0)
}

/// 线擦：以给定线段为轴，把每条笔迹中靠近线段的点剔除，断成多段。
/// radius 为橡皮半径（像素）。保留长度 >= 2 点的分段。
pub fn erase_by_line(
    strokes: &[Stroke],
    ax: f32,
    ay: f32,
    bx: f32,
    by: f32,
    radius: f32,
    min_segment_len: usize,
) -> Vec<(usize, EraseResult)> {
    strokes
        .iter()
        .enumerate()
        .filter_map(|(idx, stroke)| {
            let mut segments: Vec<Stroke> = Vec::new();
            let mut current = stroke.clone();
            current.points.clear();
            let mut touched = false;
            for p in &stroke.points {
                let (d, _) = point_to_segment(p.x, p.y, ax, ay, bx, by);
                if d <= radius {
                    touched = true;
                    if current.len() >= min_segment_len {
                        segments.push(current.clone());
                    }
                    current.points.clear();
                } else {
                    current.push(*p);
                }
            }
            if current.len() >= min_segment_len {
                segments.push(current);
            }
            if !touched {
                Some((idx, EraseResult::Untouched))
            } else if segments.is_empty() {
                Some((idx, EraseResult::Removed))
            } else {
                Some((idx, EraseResult::Split(segments)))
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stroke::{StrokePoint, StrokeStyle, PointId};

    fn stroke_at(ys: &[f32]) -> Stroke {
        let mut s = Stroke::new(1, StrokeStyle::Pen, 0, 5.0);
        for (i, &y) in ys.iter().enumerate() {
            s.push(StrokePoint::new(0.0, y, 1.0, i as f32, i as PointId));
        }
        s
    }

    #[test]
    fn point_erase_splits_stroke() {
        let s = stroke_at(&[0.0, 10.0, 20.0, 50.0, 60.0, 70.0]);
        let results = erase_by_point(&[s], 0.0, 20.0, 2.0, 2);
        match &results[0].1 {
            EraseResult::Split(segs) => assert_eq!(segs.len(), 2),
            other => panic!("expected split, got {:?}", other),
        }
    }

    #[test]
    fn stroke_erase_marks_hit() {
        let s = stroke_at(&[0.0, 10.0, 20.0]);
        let hits = erase_by_stroke(&[s], 0.0, 10.0, 2.0);
        assert_eq!(hits, vec![0]);
    }

    #[test]
    fn speed_eraser_thins_when_fast() {
        assert!(speed_eraser_radius(20.0, 5.0, 5.0) < speed_eraser_radius(20.0, 0.0, 5.0));
    }
}
