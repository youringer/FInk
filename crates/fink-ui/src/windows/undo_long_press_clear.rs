//! ICC-CE `MW_UndoLongPressClear.cs` 端口：撤销按钮长按清屏。
//!
//! 对应 ICC-CE MainWindow 中的 UndoLongPressThresholdSeconds / _undoLongPressTimer /
//! OnUndoButtonPressed / CancelUndoLongPress / UndoLongPressTimer_Tick 等逻辑。
//!
//! 端口原则（与 ICC-CE 源码逐行对照，不简化、不自作聪明）：
//! - 长按阈值 0.8 秒
//! - 按住期间指针移出按钮即取消
//! - 长按触发清屏前显式提交可撤销历史，保证长按清屏后可撤销恢复
//! - 快速点击仍是普通撤销

use std::time::Instant;

use crate::canvas_view::CanvasView;

/// 撤销长按清屏服务（对应 ICC-CE MainWindow 的撤销长按状态机）。
/// 挂载到 CanvasView，随主窗口生命周期。
#[derive(Clone, Debug)]
pub struct UndoLongPressClearService {
    /// 长按触发清屏的阈值（秒）
    pub threshold_seconds: f64,
    /// 当前是否有一次有效的按住正在进行
    pub holding: bool,
    /// 本次按住已触发长按清屏（用于松开时吞掉普通撤销点击）
    pub clear_fired: bool,
    /// 抑制 StrokesChanged 事件路径的自动清屏历史提交
    pub suppress_clear_history_commit: bool,
    /// 长按计时器开始时刻（毫秒），None 表示未在计时
    pub timer_start_ms: Option<f64>,
    /// 功能是否启用
    pub enabled: bool,
}

impl Default for UndoLongPressClearService {
    fn default() -> Self {
        Self {
            threshold_seconds: 0.8,
            holding: false,
            clear_fired: false,
            suppress_clear_history_commit: false,
            timer_start_ms: None,
            enabled: true,
        }
    }
}

impl UndoLongPressClearService {
    /// 对应 ICC-CE InitializeUndoLongPressClearService：初始化撤销长按清屏服务
    pub fn init(view: &mut CanvasView) {
        view.undo_long_press_clear = Some(UndoLongPressClearService::default());
    }

    /// 对应 ICC-CE OnUndoButtonPressed：撤销按钮按下，启动长按计时。
    pub fn on_undo_button_pressed(&mut self, now_ms: f64) {
        if !self.enabled {
            return;
        }
        self.holding = true;
        self.clear_fired = false;
        self.timer_start_ms = Some(now_ms);
    }

    /// 对应 ICC-CE ConsumeUndoLongPressClick：撤销按钮点击（松开）前调用。
    /// 本次按住若已触发长按清屏则返回 false，调用方应吞掉这次普通撤销。
    pub fn consume_undo_long_press_click(&mut self) -> bool {
        let fired = self.clear_fired;
        self.cancel_undo_long_press();
        !fired
    }

    /// 对应 ICC-CE CancelUndoLongPress：取消本次长按。
    pub fn cancel_undo_long_press(&mut self) {
        self.timer_start_ms = None;
        self.holding = false;
        self.clear_fired = false;
    }

    /// 对应 ICC-CE UndoLongPressTimer_Tick：长按定时器触发。
    /// 返回 true 表示已执行长按清屏，调用方应执行清屏逻辑。
    pub fn check_long_press_tick(&mut self, now_ms: f64) -> bool {
        if self.timer_start_ms.is_none() {
            return false;
        }
        let start = self.timer_start_ms.unwrap();
        if now_ms - start < self.threshold_seconds * 1000.0 {
            return false;
        }
        // 定时器触发，停止计时
        self.timer_start_ms = None;
        if !self.holding {
            return false;
        }
        self.holding = false;

        // 长按触发清屏
        self.clear_fired = true;
        true
    }

    /// 设置功能启用/禁用
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_press_threshold() {
        let mut svc = UndoLongPressClearService::default();
        svc.on_undo_button_pressed(0.0);
        // 0.4 秒未到阈值
        assert!(!svc.check_long_press_tick(400.0));
        // 0.8 秒到达阈值
        assert!(svc.check_long_press_tick(800.0));
        assert!(svc.clear_fired);
        assert!(!svc.holding);
    }

    #[test]
    fn move_out_cancels() {
        let mut svc = UndoLongPressClearService::default();
        svc.on_undo_button_pressed(0.0);
        svc.cancel_undo_long_press();
        assert!(!svc.holding);
        assert!(!svc.clear_fired);
    }

    #[test]
    fn consume_click_after_clear() {
        let mut svc = UndoLongPressClearService::default();
        svc.clear_fired = true;
        let result = svc.consume_undo_long_press_click();
        assert!(!result); // 应吞掉普通撤销
        assert!(!svc.holding);
    }
}
