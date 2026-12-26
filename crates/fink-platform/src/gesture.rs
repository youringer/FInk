//! 多指手势识别器（纯逻辑，可单测）
//!
//! 基于归一化 PointerEvent 序列维护活跃指针表，识别：
//! - 双指变换：平移 / 缩放 / 旋转（三者可同时发生，一次给出全部增量）
//! - 双指点击撤销、三指点击重做
//! - 掌压屏蔽：触摸点数超过阈值时忽略其书写事件
//! - 仅笔书写：可配置为忽略触摸/鼠标，只接受手写笔

use std::collections::HashMap;

use crate::pointer::{PointerDevice, PointerEvent, PointerPhase};

/// 识别出的手势动作
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    /// 无手势（单指书写等，交给上层正常处理）
    None,
    /// 双指变换：中点位移 + 缩放系数 + 旋转增量，附手势中心屏幕坐标
    Transform {
        dx: f32,
        dy: f32,
        zoom: f32,
        rotate: f32,
        cx: f32,
        cy: f32,
    },
    /// 双指点击 → 撤销
    Undo,
    /// 三指点击 → 重做
    Redo,
}

/// 手势配置
#[derive(Clone, Copy, Debug)]
pub struct GestureConfig {
    /// 双指点击判定的最大位移（像素）
    pub tap_move_tolerance: f32,
    /// 双指点击判定的最大时长（毫秒）
    pub tap_duration_ms: f32,
    /// 点击手势后的冷却时间（毫秒），避免多指依次抬起重复触发
    pub tap_cooldown_ms: f32,
    /// 仅笔书写：忽略触摸与鼠标
    pub pen_only: bool,
    /// 掌压屏蔽：同时触摸指针数达到该值时忽略书写（0 表示关闭）
    pub palm_max_touches: u32,
}

impl Default for GestureConfig {
    fn default() -> Self {
        Self {
            tap_move_tolerance: 26.0,
            tap_duration_ms: 320.0,
            tap_cooldown_ms: 360.0,
            pen_only: false,
            palm_max_touches: 5,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Finger {
    x: f32,
    y: f32,
    /// 上一帧位置（计算变换增量）
    prev_x: f32,
    prev_y: f32,
    /// 落指位置与时间（点击判定）
    start_x: f32,
    start_y: f32,
    start_t: f32,
    device: PointerDevice,
}

/// 多指手势识别器
#[derive(Default)]
pub struct GestureRecognizer {
    cfg: GestureConfig,
    fingers: HashMap<u32, Finger>,
    last_tap_t: f32,
}

impl GestureRecognizer {
    pub fn new(cfg: GestureConfig) -> Self {
        Self { cfg, fingers: HashMap::new(), last_tap_t: -1e9 }
    }

    pub fn config(&self) -> &GestureConfig {
        &self.cfg
    }

    pub fn set_pen_only(&mut self, v: bool) {
        self.cfg.pen_only = v;
    }

    /// 当前活跃指针数
    pub fn active_count(&self) -> usize {
        self.fingers.len()
    }

    /// 手掌擦质心（ICC-CE：手指并拢贴屏 = 大橡皮，按区域擦除）。
    /// 当同时按下的触摸点数达到 `palm_max_touches` 阈值时，返回所有触摸点的
    /// 质心屏幕坐标；上层据此沿掌压轨迹做大半径范围擦除。未达阈值返回 None。
    pub fn palm_center(&self) -> Option<(f32, f32)> {
        if self.cfg.palm_max_touches == 0 {
            return None;
        }
        let touches: Vec<&Finger> = self
            .fingers
            .values()
            .filter(|f| f.device == PointerDevice::Touch)
            .collect();
        if touches.len() < self.cfg.palm_max_touches as usize {
            return None;
        }
        let n = touches.len() as f32;
        let cx = touches.iter().map(|f| f.x).sum::<f32>() / n;
        let cy = touches.iter().map(|f| f.y).sum::<f32>() / n;
        Some((cx, cy))
    }

    /// 是否应屏蔽该事件（仅笔书写 / 掌压）
    fn suppressed(&self, ev: &PointerEvent) -> bool {
        if self.cfg.pen_only && ev.device != PointerDevice::Pen {
            return true;
        }
        if ev.device == PointerDevice::Touch && self.cfg.palm_max_touches > 0 {
            let touches = self
                .fingers
                .values()
                .filter(|f| f.device == PointerDevice::Touch)
                .count() as u32;
            if touches >= self.cfg.palm_max_touches {
                return true;
            }
        }
        false
    }

    /// 喂入一个指针事件，返回识别出的手势
    pub fn feed(&mut self, ev: &PointerEvent) -> Gesture {
        if self.suppressed(ev) && ev.phase != PointerPhase::Up {
            return Gesture::None;
        }
        match ev.phase {
            PointerPhase::Down => {
                self.fingers.insert(
                    ev.pointer_id,
                    Finger {
                        x: ev.x,
                        y: ev.y,
                        prev_x: ev.x,
                        prev_y: ev.y,
                        start_x: ev.x,
                        start_y: ev.y,
                        start_t: ev.timestamp_ms,
                        device: ev.device,
                    },
                );
                Gesture::None
            }
            PointerPhase::Move => {
                let Some(f) = self.fingers.get_mut(&ev.pointer_id) else {
                    return Gesture::None;
                };
                f.prev_x = f.x;
                f.prev_y = f.y;
                f.x = ev.x;
                f.y = ev.y;
                if self.fingers.len() != 2 {
                    return Gesture::None;
                }
                self.two_finger_transform()
            }
            PointerPhase::Up | PointerPhase::Cancel => {
                let Some(f) = self.fingers.remove(&ev.pointer_id) else {
                    return Gesture::None;
                };
                if ev.phase == PointerPhase::Cancel {
                    return Gesture::None;
                }
                self.resolve_tap(&f, ev.timestamp_ms)
            }
        }
    }

    /// 两指变换：旧位置(prev) → 新位置(x)，取中点位移、距离比、角度差
    fn two_finger_transform(&self) -> Gesture {
        let v: Vec<&Finger> = self.fingers.values().collect();
        let (a, b) = (v[0], v[1]);

        let old_mx = (a.prev_x + b.prev_x) * 0.5;
        let old_my = (a.prev_y + b.prev_y) * 0.5;
        let new_mx = (a.x + b.x) * 0.5;
        let new_my = (a.y + b.y) * 0.5;

        let old_d = ((a.prev_x - b.prev_x).powi(2) + (a.prev_y - b.prev_y).powi(2)).sqrt();
        let new_d = ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt();
        let zoom = if old_d > 1e-3 { new_d / old_d } else { 1.0 };

        let old_ang = (a.prev_y - b.prev_y).atan2(a.prev_x - b.prev_x);
        let new_ang = (a.y - b.y).atan2(a.x - b.x);
        let mut rotate = new_ang - old_ang;
        // 角度环绕修正到 (-PI, PI]
        while rotate > std::f32::consts::PI {
            rotate -= std::f32::consts::TAU;
        }
        while rotate <= -std::f32::consts::PI {
            rotate += std::f32::consts::TAU;
        }

        Gesture::Transform {
            dx: new_mx - old_mx,
            dy: new_my - old_my,
            zoom,
            rotate,
            cx: new_mx,
            cy: new_my,
        }
    }

    /// 抬起一指时，统计本次"快速轻点"的指数，2 指撤销 / 3 指重做
    fn resolve_tap(&mut self, lifted: &Finger, now: f32) -> Gesture {
        if now - self.last_tap_t < self.cfg.tap_cooldown_ms {
            return Gesture::None;
        }
        let is_tap = |f: &Finger| -> bool {
            let moved = ((f.x - f.start_x).powi(2) + (f.y - f.start_y).powi(2)).sqrt();
            moved <= self.cfg.tap_move_tolerance
                && now - f.start_t <= self.cfg.tap_duration_ms
        };
        if !is_tap(lifted) {
            return Gesture::None;
        }
        let mut count = 1usize;
        for f in self.fingers.values() {
            if is_tap(f) {
                count += 1;
            }
        }
        match count {
            2 => {
                self.last_tap_t = now;
                self.fingers.clear();
                Gesture::Undo
            }
            3 => {
                self.last_tap_t = now;
                self.fingers.clear();
                Gesture::Redo
            }
            _ => Gesture::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(id: u32, phase: PointerPhase, x: f32, y: f32, t: f32) -> PointerEvent {
        PointerEvent {
            pointer_id: id,
            device: PointerDevice::Touch,
            phase,
            x,
            y,
            pressure: 1.0,
            tilt_x: 0.0,
            tilt_y: 0.0,
            timestamp_ms: t,
            simulated_pressure: true,
        }
    }

    #[test]
    fn single_finger_produces_no_gesture() {
        let mut g = GestureRecognizer::new(GestureConfig::default());
        g.feed(&ev(1, PointerPhase::Down, 10.0, 10.0, 0.0));
        assert_eq!(g.feed(&ev(1, PointerPhase::Move, 20.0, 10.0, 10.0)), Gesture::None);
    }

    #[test]
    fn two_finger_pinch_out_zooms_in() {
        let mut g = GestureRecognizer::new(GestureConfig::default());
        g.feed(&ev(1, PointerPhase::Down, 100.0, 100.0, 0.0));
        g.feed(&ev(2, PointerPhase::Down, 200.0, 100.0, 0.0));
        // 两指各自向外移动 25，距离 100 → 150
        g.feed(&ev(1, PointerPhase::Move, 75.0, 100.0, 10.0));
        match g.feed(&ev(2, PointerPhase::Move, 225.0, 100.0, 10.0)) {
            Gesture::Transform { zoom, .. } => assert!((zoom - 1.5).abs() < 1e-3),
            other => panic!("expected transform, got {:?}", other),
        }
    }

    #[test]
    fn two_finger_pan_moves_midpoint() {
        let mut g = GestureRecognizer::new(GestureConfig::default());
        g.feed(&ev(1, PointerPhase::Down, 100.0, 100.0, 0.0));
        g.feed(&ev(2, PointerPhase::Down, 200.0, 100.0, 0.0));
        g.feed(&ev(1, PointerPhase::Move, 110.0, 110.0, 10.0));
        match g.feed(&ev(2, PointerPhase::Move, 210.0, 110.0, 10.0)) {
            Gesture::Transform { dx, dy, zoom, .. } => {
                assert!((dx - 10.0).abs() < 1e-3);
                assert!((dy - 10.0).abs() < 1e-3);
                assert!((zoom - 1.0).abs() < 1e-3);
            }
            other => panic!("expected transform, got {:?}", other),
        }
    }

    #[test]
    fn two_finger_tap_undoes() {
        let mut g = GestureRecognizer::new(GestureConfig::default());
        g.feed(&ev(1, PointerPhase::Down, 100.0, 100.0, 0.0));
        g.feed(&ev(2, PointerPhase::Down, 200.0, 100.0, 5.0));
        assert_eq!(g.feed(&ev(1, PointerPhase::Up, 101.0, 100.0, 50.0)), Gesture::Undo);
    }

    #[test]
    fn three_finger_tap_redoes() {
        let mut g = GestureRecognizer::new(GestureConfig::default());
        g.feed(&ev(1, PointerPhase::Down, 100.0, 100.0, 0.0));
        g.feed(&ev(2, PointerPhase::Down, 200.0, 100.0, 2.0));
        g.feed(&ev(3, PointerPhase::Down, 150.0, 200.0, 4.0));
        assert_eq!(g.feed(&ev(1, PointerPhase::Up, 101.0, 100.0, 50.0)), Gesture::Redo);
    }

    #[test]
    fn palm_center_requires_enough_touches() {
        // 默认 palm_max_touches=5：不足 5 指不产生掌压质心
        let cfg = GestureConfig { palm_max_touches: 3, ..GestureConfig::default() };
        let mut g = GestureRecognizer::new(cfg);
        assert!(g.palm_center().is_none());
        g.feed(&ev(1, PointerPhase::Down, 10.0, 10.0, 0.0));
        g.feed(&ev(2, PointerPhase::Down, 20.0, 20.0, 0.0));
        assert!(g.palm_center().is_none());
        g.feed(&ev(3, PointerPhase::Down, 30.0, 30.0, 0.0));
        let center = g.palm_center().unwrap();
        assert!((center.0 - 20.0).abs() < 1e-3);
        assert!((center.1 - 20.0).abs() < 1e-3);
    }

    #[test]
    fn pen_only_ignores_touch() {
        let cfg = GestureConfig { pen_only: true, ..GestureConfig::default() };
        let mut g = GestureRecognizer::new(cfg);
        g.feed(&ev(1, PointerPhase::Down, 10.0, 10.0, 0.0));
        assert_eq!(g.active_count(), 0);
    }
}
