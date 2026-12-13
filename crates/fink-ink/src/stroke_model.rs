//! 墨迹预测（Wet Ink Prediction）
//! 落笔时根据最近采样点外推一小段"预测笔尖"，让笔迹跟手、
//! 抵消系统输入延迟。抬笔后丢弃预测段，用真实几何重算。

use crate::stroke::{Stroke, StrokePoint};
use crate::smoothing::SmoothConfig;

/// 预测器配置
#[derive(Clone, Copy, Debug)]
pub struct ModelerConfig {
    /// 预测时长（毫秒），越大越跟手但可能过冲
    pub prediction_ms: f32,
    /// 速度平滑窗口（最近 N 个采样）
    pub velocity_window: usize,
    /// 是否启用（低延迟设备可关）
    pub enabled: bool,
}

impl Default for ModelerConfig {
    fn default() -> Self {
        Self { prediction_ms: 12.0, velocity_window: 4, enabled: true }
    }
}

/// 增量式笔迹建模器：每来一个采样点调用一次
#[derive(Clone, Debug)]
pub struct StrokeModeler {
    config: ModelerConfig,
    raw: Vec<StrokePoint>,
    /// 当前对外呈现的点（真实 + 预测）
    rendered: Vec<StrokePoint>,
}

impl StrokeModeler {
    pub fn new(config: ModelerConfig) -> Self {
        Self { config, raw: Vec::new(), rendered: Vec::new() }
    }

    /// 开始一条新笔迹
    pub fn begin(&mut self) {
        self.raw.clear();
        self.rendered.clear();
    }

    /// 加入一个真实采样点
    pub fn push(&mut self, p: StrokePoint) {
        self.raw.push(p);
        self.recompute();
    }

    /// 返回当前应渲染的点（末尾含预测点）
    pub fn rendered(&self) -> &[StrokePoint] {
        &self.rendered
    }

    /// 抬笔：返回不含预测的最终几何，并清空建模器
    pub fn finish(&mut self, config: SmoothConfig) -> Vec<StrokePoint> {
        let stroke = Stroke {
            id: 0,
            style: crate::stroke::StrokeStyle::Pen,
            color: 0,
            width: 1.0,
            opacity: 1.0,
            points: self.raw.iter().copied().collect(),
        };
        let final_pts = crate::smoothing::smooth_stroke(&stroke, config);
        self.raw.clear();
        self.rendered.clear();
        final_pts
    }

    fn recompute(&mut self) {
        self.rendered = self.raw.clone();
        if !self.config.enabled || self.raw.len() < 2 {
            return;
        }
        let n = self.raw.len();
        let w = self.config.velocity_window.min(n);
        let mut vx = 0.0f32;
        let mut vy = 0.0f32;
        let mut count = 0usize;
        for i in (n - w)..n.saturating_sub(1) {
            let a = &self.raw[i];
            let b = &self.raw[i + 1];
            let dt = (b.t - a.t).max(0.1);
            vx += (b.x - a.x) / dt;
            vy += (b.y - a.y) / dt;
            count += 1;
        }
        if count == 0 {
            return;
        }
        vx /= count as f32;
        vy /= count as f32;
        let last = *self.raw.last().unwrap();
        let dt = self.config.prediction_ms.max(0.0);
        let mut predicted = last;
        predicted.x = last.x + vx * dt;
        predicted.y = last.y + vy * dt;
        predicted.id = last.id + 1;
        predicted.t = last.t + dt;
        self.rendered.push(predicted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stroke::PointId;

    #[test]
    fn prediction_appends_one_point() {
        let mut m = StrokeModeler::new(ModelerConfig::default());
        m.begin();
        for i in 0..4 {
            m.push(StrokePoint::new(i as f32 * 5.0, 0.0, 1.0, i as f32 * 10.0, i as PointId));
        }
        assert_eq!(m.rendered().len(), m.raw.len() + 1);
    }

    #[test]
    fn disabled_prediction_no_extra_point() {
        let mut m = StrokeModeler::new(ModelerConfig { enabled: false, ..Default::default() });
        m.begin();
        for i in 0..3 {
            m.push(StrokePoint::new(i as f32 * 5.0, 0.0, 1.0, i as f32 * 10.0, i as PointId));
        }
        assert_eq!(m.rendered().len(), m.raw.len());
    }
}
