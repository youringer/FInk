//! 笔迹数据结构
//! 采样点带时间戳与压感/倾斜，支持高刷新率 coalesced 采样。

use serde::{Deserialize, Serialize};
use smallvec::SmallVec;

/// 采样点全局唯一序号（用于橡皮局部擦除的精确索引）
pub type PointId = u64;

/// 单个原始采样点
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StrokePoint {
    pub x: f32,
    pub y: f32,
    /// 归一化压感 0.0..=1.0；鼠标/触摸无压感时为 1.0 或由模拟压感填充
    pub pressure: f32,
    /// 笔倾斜角（弧度），无则 0
    pub tilt_x: f32,
    pub tilt_y: f32,
    /// 距落笔的毫秒数
    pub t: f32,
    /// 采样序号
    pub id: PointId,
}

impl StrokePoint {
    pub fn new(x: f32, y: f32, pressure: f32, t: f32, id: PointId) -> Self {
        Self { x, y, pressure: pressure.clamp(0.0, 1.0), tilt_x: 0.0, tilt_y: 0.0, t, id }
    }

    /// 带倾斜的采样点构造（供 Win32 WM_POINTER 笔倾斜数据接入）
    pub fn with_tilt(x: f32, y: f32, pressure: f32, tilt_x: f32, tilt_y: f32, t: f32, id: PointId) -> Self {
        Self { x, y, pressure: pressure.clamp(0.0, 1.0), tilt_x, tilt_y, t, id }
    }

    pub fn distance_to(&self, other: &StrokePoint) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        (dx * dx + dy * dy).sqrt()
    }
}

/// 笔型：融合两款软件的笔种
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StrokeStyle {
    /// 硬笔：等宽、清晰
    Pen,
    /// 软笔：有笔锋、压感明显
    Brush,
    /// 荧光笔：半透明叠加、颜色加深
    Highlighter,
    /// 激光笔：随写随隐（渲染层按时间淡出）
    Laser,
    /// 几何形状：拉直后的直线/图形
    Shape,
}

/// 一条完整笔迹
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stroke {
    pub id: u64,
    pub style: StrokeStyle,
    /// ARGB，低 8 位为 alpha
    pub color: u32,
    /// 基础宽度（像素）
    pub width: f32,
    /// 透明度 0.0..=1.0
    pub opacity: f32,
    pub points: SmallVec<[StrokePoint; 32]>,
}

impl Stroke {
    pub fn new(id: u64, style: StrokeStyle, color: u32, width: f32) -> Self {
        Self { id, style, color, width, opacity: 1.0, points: SmallVec::new() }
    }

    pub fn push(&mut self, p: StrokePoint) {
        self.points.push(p);
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    /// 笔迹长度（像素）
    pub fn length(&self) -> f32 {
        let mut sum = 0.0;
        for w in self.points.windows(2) {
            sum += w[0].distance_to(&w[1]);
        }
        sum
    }

    /// 包围盒 (min_x, min_y, max_x, max_y)
    pub fn bounds(&self) -> Option<(f32, f32, f32, f32)> {
        let first = self.points.first()?;
        let mut min_x = first.x;
        let mut min_y = first.y;
        let mut max_x = first.x;
        let mut max_y = first.y;
        for p in &self.points {
            min_x = min_x.min(p.x);
            min_y = min_y.min(p.y);
            max_x = max_x.max(p.x);
            max_y = max_y.max(p.y);
        }
        Some((min_x, min_y, max_x, max_y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stroke_length_and_bounds() {
        let mut s = Stroke::new(1, StrokeStyle::Pen, 0xff000000, 5.0);
        s.push(StrokePoint::new(0.0, 0.0, 1.0, 0.0, 1));
        s.push(StrokePoint::new(3.0, 4.0, 1.0, 10.0, 2));
        assert!((s.length() - 5.0).abs() < 1e-6);
        assert_eq!(s.bounds(), Some((0.0, 0.0, 3.0, 4.0)));
    }
}
