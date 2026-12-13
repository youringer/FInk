//! fink-render —— 枫墨墨迹渲染辅助
//! 把 fink-ink 的笔迹几何转换成 GPUI 可绘制的 Path。

use fink_ink::{pressure, Stroke, StrokeStyle};
use gpui::{Path, PathBuilder, Pixels, Point};

/// 把 ARGB(u32) 拆成 rgba 分量（0..=1）
pub fn unpack_color(color: u32) -> (f32, f32, f32, f32) {
    let a = ((color >> 24) & 0xff) as f32 / 255.0;
    let r = ((color >> 16) & 0xff) as f32 / 255.0;
    let g = ((color >> 8) & 0xff) as f32 / 255.0;
    let b = (color & 0xff) as f32 / 255.0;
    (r, g, b, a)
}

/// 计算某点在笔迹中的有效线宽（结合压感/笔型）
fn width_at(stroke: &Stroke, index: usize, cfg: &pressure::PenConfig) -> f32 {
    let p = &stroke.points[index];
    match stroke.style {
        StrokeStyle::Pen | StrokeStyle::Shape => stroke.width,
        StrokeStyle::Brush | StrokeStyle::Highlighter => pressure::pressure_width(p.pressure, cfg),
        StrokeStyle::Laser => stroke.width,
    }
}

/// 把一条笔迹构建为 GPUI 描边 Path 片段。
/// 每两个相邻采样点一段，线宽取两点平均压感宽度，以表现笔锋粗细变化。
pub fn stroke_to_paths(
    stroke: &Stroke,
    cfg: &pressure::PenConfig,
) -> Vec<(Path<Pixels>, (f32, f32, f32, f32))> {
    let mut out = Vec::new();
    if stroke.points.len() < 2 {
        return out;
    }
    let (r, g, b, a0) = unpack_color(stroke.color);
    let a = a0 * stroke.opacity;

    for i in 0..stroke.points.len() - 1 {
        let p0 = &stroke.points[i];
        let p1 = &stroke.points[i + 1];
        let w0 = width_at(stroke, i, cfg);
        let w1 = width_at(stroke, i + 1, cfg);
        let w = ((w0 + w1) * 0.5).max(0.5);

        let mut builder = PathBuilder::stroke(gpui::px(w));
        builder.move_to(Point { x: gpui::px(p0.x), y: gpui::px(p0.y) });
        builder.line_to(Point { x: gpui::px(p1.x), y: gpui::px(p1.y) });
        if let Ok(path) = builder.build() {
            out.push((path, (r, g, b, a)));
        }
    }
    out
}

/// 荧光笔/激光笔的透明度修正
pub fn style_opacity(style: StrokeStyle) -> f32 {
    match style {
        StrokeStyle::Highlighter => 0.35,
        StrokeStyle::Laser => 0.5,
        _ => 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fink_ink::{StrokePoint, StrokeStyle};

    #[test]
    fn unpack_argb() {
        let (r, g, b, a) = unpack_color(0x80ff8040);
        assert!((r - 1.0).abs() < 0.01);
        assert!((g - 128.0 / 255.0).abs() < 0.01);
        assert!((b - 64.0 / 255.0).abs() < 0.01);
        assert!((a - 128.0 / 255.0).abs() < 0.01);
    }

    #[test]
    fn stroke_with_two_points_produces_one_segment() {
        let mut s = Stroke::new(1, StrokeStyle::Pen, 0xff000000, 5.0);
        s.push(StrokePoint::new(0.0, 0.0, 1.0, 0.0, 1));
        s.push(StrokePoint::new(10.0, 10.0, 1.0, 10.0, 2));
        let cfg = pressure::PenConfig::default();
        assert_eq!(stroke_to_paths(&s, &cfg).len(), 1);
    }
}
