//! 统一指针事件模型
//! 屏蔽鼠标/触摸/手写笔差异，向上层输出带压感与设备类型的归一化事件。
//! 这是 FInk 绕开 GPUI 触摸缺口的关键抽象。

/// 指针设备类型
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerDevice {
    Mouse,
    Touch,
    Pen,
}

/// 指针动作
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
    Cancel,
}

/// 归一化指针事件
#[derive(Clone, Copy, Debug)]
pub struct PointerEvent {
    /// 指针 ID（多指时区分不同手指/笔）
    pub pointer_id: u32,
    pub device: PointerDevice,
    pub phase: PointerPhase,
    /// 客户区坐标（像素）
    pub x: f32,
    pub y: f32,
    /// 归一化压感 0..=1；无压感设备为 1.0
    pub pressure: f32,
    /// 笔倾斜（弧度），触摸/鼠标为 0
    pub tilt_x: f32,
    pub tilt_y: f32,
    /// 事件发生时间戳（毫秒，Win32 GetMessageTime 风格）
    pub timestamp_ms: f32,
    /// 是否为模拟压感（触摸/鼠标由速度推算）
    pub simulated_pressure: bool,
}

impl PointerEvent {
    pub fn is_down(&self) -> bool {
        self.phase == PointerPhase::Down
    }
    pub fn is_up(&self) -> bool {
        matches!(self.phase, PointerPhase::Up | PointerPhase::Cancel)
    }
}
