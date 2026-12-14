//! 动画内核：复刻 Inkeys / ICC-CE 记载的浮动工具栏动效参数
//!
//! 规格（来自可行性研究，ICC-CE 从 Inkeys 移植的那套）：
//!   - 展开与收起共用一条 0→1 时间轴（展开 t:0→1，收起 t:1→0）
//!   - 基准时长 400ms
//!   - EaseOutBack 回弹，强度 c1 = 1.1
//!   - 可打断倒放：中途反向时从当前值继续，不跳变
//!   - 透明度走正弦曲线（sin(t·π/2)），与位移共用同一时间轴
//!
//! 纯逻辑、无 GPUI 依赖，可单测。UI 层按 value()/opacity() 驱动 transform/opacity。

/// 基准动画时长（毫秒）
pub const BASE_DURATION_MS: f64 = 400.0;
/// EaseOutBack 回弹强度
pub const BACK_C1: f64 = 1.1;

/// 缓动结果
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eased {
    /// 位移/缩放进度，可能超过 1（回弹过冲）
    pub value: f64,
    /// 透明度 0..=1，正弦曲线，不过冲
    pub opacity: f64,
}

/// EaseOutBack：1 + c3·(t-1)³ + c1·(t-1)²，c3 = c1 + 1
pub fn ease_out_back(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let c1 = BACK_C1;
    let c3 = c1 + 1.0;
    let u = t - 1.0;
    1.0 + c3 * u * u * u + c1 * u * u
}

/// 正弦透明度：sin(t·π/2)，单调 0→1，无过冲
pub fn sine_opacity(t: f64) -> f64 {
    (t.clamp(0.0, 1.0) * std::f64::consts::FRAC_PI_2).sin()
}

/// 可打断的 0→1 动画状态机。共用一条时间轴，反向时不跳变。
#[derive(Clone, Debug)]
pub struct Timeline {
    /// 当前时间轴位置 0..=1
    t: f64,
    /// 目标：1=展开，0=收起
    target: f64,
    /// 上次更新时刻（毫秒）
    last_ms: f64,
    /// 是否正在运动
    running: bool,
    /// 单次动画时长（毫秒），默认 400
    duration_ms: f64,
}

impl Default for Timeline {
    fn default() -> Self {
        Self::new(BASE_DURATION_MS)
    }
}

impl Timeline {
    pub fn new(duration_ms: f64) -> Self {
        Self {
            t: 0.0,
            target: 0.0,
            last_ms: 0.0,
            running: false,
            duration_ms: if duration_ms > 0.0 { duration_ms } else { BASE_DURATION_MS },
        }
    }

    /// 从展开状态开始（初始即显示）
    pub fn started_open(duration_ms: f64) -> Self {
        let mut s = Self::new(duration_ms);
        s.t = 1.0;
        s.target = 1.0;
        s
    }

    /// 请求展开（target=1）。若正在收起则就地倒放，不重置 t。
    pub fn expand(&mut self, now_ms: f64) {
        self.retarget(1.0, now_ms);
    }

    /// 请求收起（target=0）。若正在展开则就地倒放。
    pub fn collapse(&mut self, now_ms: f64) {
        self.retarget(0.0, now_ms);
    }

    /// 反向：从当前 t 改向目标，速度按剩余距离成比例（保持连续感）
    fn retarget(&mut self, target: f64, now_ms: f64) {
        if (target - self.target).abs() < 1e-9 {
            return;
        }
        self.target = target;
        self.last_ms = now_ms;
        self.running = (self.t - target).abs() > 1e-6;
    }

    /// 推进动画到 now_ms，返回当前缓动值
    pub fn advance(&mut self, now_ms: f64) -> Eased {
        if self.running {
            let dt = (now_ms - self.last_ms).max(0.0);
            self.last_ms = now_ms;
            // 沿时间轴匀速朝 target 前进，不越过目标（可倒放的关键）
            let distance = (self.target - self.t).abs();
            let step = if distance > 0.0 {
                (dt / self.duration_ms).min(distance)
            } else {
                0.0
            };
            if self.t < self.target {
                self.t = (self.t + step).min(self.target);
            } else {
                self.t = (self.t - step).max(self.target);
            }
            if (self.t - self.target).abs() < 1e-6 {
                self.t = self.target;
                self.running = false;
            }
        } else {
            self.last_ms = now_ms;
        }
        self.current()
    }

    /// 当前缓动值（不推进时间）
    pub fn current(&self) -> Eased {
        Eased {
            value: ease_out_back(self.t),
            opacity: sine_opacity(self.t),
        }
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn progress(&self) -> f64 {
        self.t
    }

    pub fn is_open(&self) -> bool {
        (self.t - 1.0).abs() < 1e-6
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_back_endpoints_and_overshoot() {
        assert!((ease_out_back(0.0) - 0.0).abs() < 1e-9);
        assert!((ease_out_back(1.0) - 1.0).abs() < 1e-9);
        // 中段应超过 1（回弹过冲）
        let mut mid = 0.0f64;
        let mut t = 0.6;
        while t < 0.95 {
            mid = mid.max(ease_out_back(t));
            t += 0.01;
        }
        assert!(mid > 1.0, "EaseOutBack 应有过冲, got {}", mid);
    }

    #[test]
    fn sine_opacity_monotonic() {
        let mut prev = -1.0;
        for i in 0..=20 {
            let v = sine_opacity(i as f64 / 20.0);
            assert!(v >= prev - 1e-9);
            assert!((-1.0..=1.0).contains(&v));
            prev = v;
        }
        assert!(sine_opacity(0.0).abs() < 1e-9);
        assert!((sine_opacity(1.0) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn full_expand_takes_base_duration() {
        let mut tl = Timeline::new(BASE_DURATION_MS);
        tl.expand(0.0);
        let _ = tl.advance(200.0);
        assert!(!tl.is_open());
        let _ = tl.advance(400.0);
        assert!(tl.is_open());
    }

    #[test]
    fn interrupt_reverses_without_jump() {
        let mut tl = Timeline::default();
        tl.expand(0.0);
        let _ = tl.advance(200.0);
        let mid = tl.progress();
        assert!(mid > 0.0 && mid < 1.0);
        // 中途倒放：位置不跳变
        tl.collapse(200.0);
        let after = tl.current();
        let before = ease_out_back(mid);
        assert!((after.value - before).abs() < 1e-9);
        let _ = tl.advance(400.0);
        assert!((tl.progress() - 0.0).abs() < 1e-6);
    }

    #[test]
    fn retarget_same_direction_is_noop() {
        let mut tl = Timeline::default();
        tl.expand(0.0);
        let _ = tl.advance(100.0);
        let p = tl.progress();
        tl.expand(100.0);
        assert!((tl.progress() - p).abs() < 1e-9);
    }

    #[test]
    fn started_open_is_static() {
        let tl = Timeline::started_open(BASE_DURATION_MS);
        assert!(tl.is_open());
        assert!(!tl.is_running());
    }
}
