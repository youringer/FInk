//! 压感与笔锋
//! 支持真实硬件压感、触摸模拟压感、基于速度的笔锋（取两家之长）。

/// 笔锋与压感参数
#[derive(Clone, Copy, Debug)]
pub struct PenConfig {
    /// 基础宽度
    pub base_width: f32,
    /// 压感影响强度 0..=1（0=忽略压感）
    pub pressure_gain: f32,
    /// 速度笔锋强度 0..=1
    pub speed_gain: f32,
    /// 速度归一化参考值（px/ms），超过则最细
    pub speed_reference: f32,
    /// 最小宽度系数（防止笔锋过细断笔）
    pub min_width_ratio: f32,
}

impl Default for PenConfig {
    fn default() -> Self {
        Self {
            base_width: 5.0,
            pressure_gain: 1.0,
            speed_gain: 0.6,
            speed_reference: 2.0,
            min_width_ratio: 0.25,
        }
    }
}

/// 把归一化压感映射为有效宽度
pub fn pressure_width(pressure: f32, config: &PenConfig) -> f32 {
    let p = pressure.clamp(0.0, 1.0);
    let factor = 1.0 - config.pressure_gain + config.pressure_gain * p;
    (config.base_width * factor).max(config.base_width * config.min_width_ratio)
}

/// 计算两点间瞬时速度（px/ms）
pub fn instantaneous_speed(distance: f32, dt_ms: f32) -> f32 {
    if dt_ms <= 0.0 {
        0.0
    } else {
        distance / dt_ms
    }
}

/// 速度笔锋系数：速度越快越细，返回宽度倍率 (min_width_ratio..=1)
pub fn speed_pen_ratio(speed: f32, config: &PenConfig) -> f32 {
    if config.speed_reference <= 0.0 || config.speed_gain <= 0.0 {
        return 1.0;
    }
    let normalized = (speed / config.speed_reference).clamp(0.0, 1.0);
    let ratio = 1.0 - config.speed_gain * normalized;
    ratio.max(config.min_width_ratio)
}

/// 综合压感与速度得到最终宽度
pub fn speed_pen_width(pressure: f32, speed: f32, config: &PenConfig) -> f32 {
    pressure_width(pressure, config) * speed_pen_ratio(speed, config)
}

/// 触摸模拟压感：根据速度反推一个 0..=1 的"伪压感"
/// 慢写更粗、快写更细，用于无硬件压感的触摸屏/鼠标（ICC-CE 的模拟压感思路）
pub fn simulate_pressure_from_speed(speed: f32, speed_reference: f32) -> f32 {
    if speed_reference <= 0.0 {
        return 1.0;
    }
    let normalized = (speed / speed_reference).clamp(0.0, 1.0);
    1.0 - 0.6 * normalized
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressure_maps_to_width() {
        let c = PenConfig { base_width: 10.0, pressure_gain: 1.0, min_width_ratio: 0.25, ..Default::default() };
        assert_eq!(pressure_width(0.0, &c), 2.5);
        assert_eq!(pressure_width(1.0, &c), 10.0);
    }

    #[test]
    fn speed_makes_thinner() {
        let c = PenConfig::default();
        let slow = speed_pen_width(1.0, 0.0, &c);
        let fast = speed_pen_width(1.0, c.speed_reference * 2.0, &c);
        assert!(fast < slow);
    }

    #[test]
    fn simulate_pressure_slow_is_heavier() {
        assert!(simulate_pressure_from_speed(0.1, 2.0) > simulate_pressure_from_speed(2.0, 2.0));
    }
}
