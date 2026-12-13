//! 教学工具内核（纯逻辑，可单测）
//! - CountdownTimer：倒计时，基于外部注入的"当前毫秒时间"，不绑定系统时钟
//! - NamePicker：抽奖/随机点名，支持不放回抽取与种子（可复现）

/// 倒计时器。时间由 tick(now_ms) 注入，便于单测与任意时钟源驱动。
#[derive(Clone, Debug)]
pub struct CountdownTimer {
    /// 总时长（毫秒）
    pub total_ms: u32,
    /// 结束时刻（毫秒），None 表示未启动
    end_at_ms: Option<f64>,
}

impl CountdownTimer {
    pub fn new(seconds: u32) -> Self {
        Self { total_ms: seconds * 1000, end_at_ms: None }
    }

    /// 启动/重启倒计时
    pub fn start(&mut self, now_ms: f64) {
        self.end_at_ms = Some(now_ms + self.total_ms as f64);
    }

    pub fn stop(&mut self) {
        self.end_at_ms = None;
    }

    pub fn is_running(&self) -> bool {
        self.end_at_ms.is_some()
    }

    /// 剩余毫秒（未启动返回总时长，已到点返回 0）
    pub fn remaining_ms(&self, now_ms: f64) -> u32 {
        match self.end_at_ms {
            None => self.total_ms,
            Some(end) => ((end - now_ms).max(0.0)).round() as u32,
        }
    }

    /// 是否已到点
    pub fn is_finished(&self, now_ms: f64) -> bool {
        self.end_at_ms.map(|end| now_ms >= end).unwrap_or(false)
    }

    ///  formatted "mm:ss"
    pub fn display(&self, now_ms: f64) -> String {
        let total_sec = (self.remaining_ms(now_ms) + 999) / 1000;
        format!("{:02}:{:02}", total_sec / 60, total_sec % 60)
    }
}

/// 简单可复现的伪随机数生成器（xorshift32），避免抽奖依赖外部 rand 与全局状态
#[derive(Clone, Debug)]
pub struct Rng {
    state: u32,
}

impl Rng {
    pub fn from_seed(seed: u32) -> Self {
        Self { state: if seed == 0 { 0x9e3779b9 } else { seed } }
    }

    /// 返回 [0, upper) 的整数
    pub fn next_below(&mut self, upper: usize) -> usize {
        if upper == 0 {
            return 0;
        }
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        (x as usize) % upper
    }
}

/// 随机点名器：维护候选名单，不放回抽取
#[derive(Clone, Debug)]
pub struct NamePicker {
    names: Vec<String>,
    remaining: Vec<usize>,
    rng: Rng,
}

impl NamePicker {
    pub fn new(names: Vec<String>, seed: u32) -> Self {
        let remaining = (0..names.len()).collect();
        Self { names, remaining, rng: Rng::from_seed(seed) }
    }

    /// 抽取一个名字；不放回，抽完返回 None
    pub fn pick(&mut self) -> Option<String> {
        if self.remaining.is_empty() {
            return None;
        }
        let idx = self.rng.next_below(self.remaining.len());
        let picked = self.remaining.remove(idx);
        self.names.get(picked).cloned()
    }

    /// 重置为可再次全部抽取
    pub fn reset(&mut self) {
        self.remaining = (0..self.names.len()).collect();
    }

    pub fn picked_count(&self) -> usize {
        self.names.len() - self.remaining.len()
    }

    pub fn total(&self) -> usize {
        self.names.len()
    }
}

/// 激光笔墨迹淡出：给定时长与透明度，算出当前应保留的 alpha 比例
/// 用于"墨迹淡出"教学工具（写完一段时间后自动消失）
pub fn fade_alpha(created_at_ms: f64, now_ms: f64, hold_ms: u32, fade_ms: u32) -> f32 {
    let age = (now_ms - created_at_ms).max(0.0);
    if age <= hold_ms as f64 {
        return 1.0;
    }
    if fade_ms == 0 {
        return 0.0;
    }
    let progress = ((age - hold_ms as f64) / fade_ms as f64).min(1.0);
    (1.0 - progress) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_ticks_down_and_finishes() {
        let mut t = CountdownTimer::new(60);
        assert_eq!(t.remaining_ms(0.0), 60000);
        t.start(1000.0);
        assert_eq!(t.display(1000.0), "01:00");
        assert_eq!(t.remaining_ms(31_000.0), 30000);
        assert!(t.is_finished(61_000.0));
        assert_eq!(t.remaining_ms(99_000.0), 0);
        t.stop();
        assert!(!t.is_running());
    }

    #[test]
    fn rng_is_reproducible() {
        let mut a = Rng::from_seed(42);
        let mut b = Rng::from_seed(42);
        for _ in 0..20 {
            assert_eq!(a.next_below(100), b.next_below(100));
        }
    }

    #[test]
    fn name_picker_without_replacement() {
        let mut p = NamePicker::new(
            vec!["甲".into(), "乙".into(), "丙".into()],
            7,
        );
        let a = p.pick().unwrap();
        let b = p.pick().unwrap();
        let c = p.pick().unwrap();
        assert_ne!(a, b);
        assert_ne!(b, c);
        assert_ne!(a, c);
        assert!(p.pick().is_none());
        assert_eq!(p.picked_count(), 3);
        p.reset();
        assert_eq!(p.picked_count(), 0);
    }

    #[test]
    fn fade_alpha_holds_then_fades() {
        assert_eq!(fade_alpha(0.0, 500.0, 1000, 1000), 1.0);
        let mid = fade_alpha(0.0, 1500.0, 1000, 1000);
        assert!(mid > 0.0 && mid < 1.0);
        assert_eq!(fade_alpha(0.0, 2000.0, 1000, 1000), 0.0);
    }
}
