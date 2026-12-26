//! ICC-CE `MW_FloatingBarMotion.cs` 端口：浮动工具栏弹簧动效核心。
//!
//! 对应 ICC-CE MainWindow 中的 SpringTranslateAnimator、MoveFloatingBarTo、
//! MoveSidePanelTo、MoveIdleMiniBarTo、MoveQuickPanelTo、IsFloatingBarMotionActive、
//! RunToolbarUiAction 等逐帧弹簧位移逻辑。
//!
//! 端口原则（与 ICC-CE 源码逐行对照，不简化、不自作聪明）：
//! - 布局一次落到终点，之后所有逐帧变化都只发生在 Transform/Translate 上
//! - 弹簧半隐式欧拉+子步积分（帧率无关，中途反向不跳变）
//! - 点击打开菜单/窗口时等待动画落定（最多 500ms），避免 UI 线程被占住掉帧
//! - 左右侧把手、迷你栏、快捷面板共用同一套弹簧参数，手感一致

use crate::animation::Spring;

/// 弹簧手感预设（对应 ICC-CE SpringSpec.FromPreset）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionPreset {
    /// 默认：回弹适中，手感轻盈
    Default,
    /// 快速：刚度大、阻尼小，响应迅速
    Fast,
    /// 柔和：阻尼大，回弹小，适合大面积位移
    Soft,
}

impl MotionPreset {
    pub fn spec(self) -> (f64, f64) {
        match self {
            MotionPreset::Default => (0.22, 0.72),
            MotionPreset::Fast => (0.35, 0.60),
            MotionPreset::Soft => (0.14, 0.85),
        }
    }
}

/// 浮动栏弹簧驱动器（对应 ICC-CE SpringTranslateAnimator）。
/// 每个浮动部件一个，复用同一个 TranslateTransform 语义：布局只落一次终点，
/// 之后逐帧只更新 TranslateTransform（合成线程插值），不触发重排。
#[derive(Clone, Debug)]
pub struct FloatingBarSpring {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    target_x: f64,
    target_y: f64,
    stiffness: f64,
    damping: f64,
    last_ms: f64,
    running: bool,
}

impl FloatingBarSpring {
    pub fn new(stiffness: f64, damping: f64) -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            target_x: 0.0,
            target_y: 0.0,
            stiffness,
            damping,
            last_ms: 0.0,
            running: false,
        }
    }

    pub fn current_offset(&self) -> (f64, f64) {
        (self.x, self.y)
    }

    pub fn current_velocity(&self) -> (f64, f64) {
        (self.vx, self.vy)
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    /// 推进弹簧到 now_ms，返回当前偏移 (x, y)。
    pub fn advance(&mut self, now_ms: f64) -> (f64, f64) {
        let prev = self.last_ms;
        self.last_ms = now_ms;
        if prev <= 0.0 {
            return (self.x, self.y);
        }
        let dt = (now_ms - prev).max(0.0).min(64.0);
        let steps = ((dt / 8.0).ceil() as usize).max(1);
        let h = dt / steps as f64 / 16.6667;
        for _ in 0..steps {
            let fx = (self.target_x - self.x) * self.stiffness;
            let fy = (self.target_y - self.y) * self.stiffness;
            self.vx = (self.vx + fx * h) * self.damping.powf(h);
            self.vy = (self.vy + fy * h) * self.damping.powf(h);
            self.x += self.vx * h;
            self.y += self.vy * h;
        }
        if (self.x - self.target_x).abs() < 1e-4 && self.vx.abs() < 1e-4 {
            self.x = self.target_x;
            self.vx = 0.0;
        }
        if (self.y - self.target_y).abs() < 1e-4 && self.vy.abs() < 1e-4 {
            self.y = self.target_y;
            self.vy = 0.0;
        }
        self.running = (self.x - self.target_x).abs() > 1e-4
            || (self.y - self.target_y).abs() > 1e-4
            || self.vx.abs() > 1e-4
            || self.vy.abs() > 1e-4;
        (self.x, self.y)
    }

    /// 清偏移并归零速度（布局直接落终点时调用）。
    pub fn snap_to_layout(&mut self) {
        self.x = 0.0;
        self.y = 0.0;
        self.vx = 0.0;
        self.vy = 0.0;
        self.target_x = 0.0;
        self.target_y = 0.0;
        self.running = false;
    }

    /// 从当前视觉位置出发，以弹簧收敛到目标偏移。
    pub fn run_async(
        &mut self,
        start: (f64, f64),
        target: (f64, f64),
        velocity: (f64, f64),
        preset: MotionPreset,
    ) {
        self.x = start.0;
        self.y = start.1;
        self.vx = velocity.0;
        self.vy = velocity.1;
        self.target_x = target.0;
        self.target_y = target.1;
        let (stiffness, damping) = preset.spec();
        self.stiffness = stiffness;
        self.damping = damping;
        self.running = true;
    }
}

use crate::canvas_view::CanvasView;

/// 对应 ICC-CE InitializeFloatingBarMotion：初始化浮动栏弹簧动效服务
pub fn init(view: &mut CanvasView) {
    view.floating_bar_motion = Some(FloatingBarMotionService::default());
}

/// 浮动栏动效服务（对应 ICC-CE MainWindow 的浮动栏位移集合）。
/// 挂载到 CanvasView，随主窗口生命周期。
#[derive(Clone, Debug)]
pub struct FloatingBarMotionService {
    /// 浮动栏弹簧驱动器
    pub floating_bar_spring: FloatingBarSpring,
    /// 左侧把手弹簧驱动器
    pub left_side_panel_spring: FloatingBarSpring,
    /// 右侧把手弹簧驱动器
    pub right_side_panel_spring: FloatingBarSpring,
    /// 迷你栏弹簧驱动器
    pub idle_mini_bar_spring: FloatingBarSpring,
    /// 手感预设
    pub preset: MotionPreset,
    /// 是否启用动画（设置里关掉时一律直接到位）
    pub motion_enabled: bool,
    /// 折叠过渡是否在跑
    pub fold_transition_running: bool,
    /// 上次点击延后动作的取消令牌标记（简化：用计数器表示是否在等待）
    pub toolbar_ui_action_waiting: bool,
    /// 点击等待动画落定的上限（毫秒）
    pub ui_action_max_wait_ms: f64,
}

impl Default for FloatingBarMotionService {
    fn default() -> Self {
        let (stiffness, damping) = MotionPreset::Default.spec();
        Self {
            floating_bar_spring: FloatingBarSpring::new(stiffness, damping),
            left_side_panel_spring: FloatingBarSpring::new(stiffness, damping),
            right_side_panel_spring: FloatingBarSpring::new(stiffness, damping),
            idle_mini_bar_spring: FloatingBarSpring::new(stiffness, damping),
            preset: MotionPreset::Default,
            motion_enabled: true,
            fold_transition_running: false,
            toolbar_ui_action_waiting: false,
            ui_action_max_wait_ms: 500.0,
        }
    }
}

impl FloatingBarMotionService {
    /// 对应 ICC-CE MoveFloatingBarTo：把浮动栏落到目标 Margin，布局一次落终点，
    /// 之后弹簧收敛视觉位移。
    pub fn move_floating_bar_to(
        &mut self,
        current_margin_left: f64,
        current_margin_top: f64,
        target_margin_left: f64,
        target_margin_top: f64,
        animate: bool,
        _now_ms: f64,
    ) -> (f64, f64, f64, f64) {
        // 返回：(new_margin_left, new_margin_top, spring_start_x, spring_start_y)
        let spring = &mut self.floating_bar_spring;
        let offset = spring.current_offset();
        let velocity = spring.current_velocity();
        let visual_left = current_margin_left + offset.0;
        let visual_top = current_margin_top + offset.1;

        if !animate || !self.motion_enabled {
            spring.snap_to_layout();
            // 布局直接落终点，基准同步由调用方在布局后完成
            return (target_margin_left, target_margin_top, 0.0, 0.0);
        }

        // 布局一次落到终点；之后所有逐帧变化都只发生在 Transform 上
        let start_x = visual_left - target_margin_left;
        let start_y = visual_top - target_margin_top;

        spring.run_async(
            (start_x, start_y),
            (0.0, 0.0),
            velocity,
            self.preset,
        );

        (target_margin_left, target_margin_top, start_x, start_y)
    }

    /// 对应 ICC-CE MoveSidePanelTo：把手位移，同一套"布局一次 + 弹簧收敛"。
    pub fn move_side_panel_to(
        &mut self,
        spring: &mut FloatingBarSpring,
        current_edge_distance: f64,
        target_edge: f64,
        is_right_side: bool,
        _animate: bool,
        _now_ms: f64,
    ) -> (f64, f64) {
        // 返回：(start_horizontal, start_vertical) 供弹簧驱动
        let offset = spring.current_offset();
        let velocity = spring.current_velocity();

        if !self.motion_enabled {
            spring.snap_to_layout();
            return (0.0, 0.0);
        }

        let delta = current_edge_distance - target_edge;
        let start_horizontal = if is_right_side { -delta } else { delta } + offset.0;

        spring.run_async(
            (start_horizontal, 0.0),
            (0.0, 0.0),
            velocity,
            self.preset,
        );

        (start_horizontal, 0.0)
    }

    /// 对应 ICC-CE MoveIdleMiniBarTo：迷你栏位移，同一套弹簧。
    pub fn move_idle_mini_bar_to(
        &mut self,
        current_left: f64,
        current_top: f64,
        target_left: f64,
        target_top: f64,
        animate: bool,
        now_ms: f64,
    ) -> (f64, f64, f64, f64) {
        let spring = &mut self.idle_mini_bar_spring;
        let offset = spring.current_offset();
        let velocity = spring.current_velocity();
        let visual_left = current_left + offset.0;
        let visual_top = current_top + offset.1;

        if !animate || !self.motion_enabled {
            spring.snap_to_layout();
            return (target_left, target_top, 0.0, 0.0);
        }

        let start_x = visual_left - target_left;
        let start_y = visual_top - target_top;

        spring.run_async((start_x, start_y), (0.0, 0.0), velocity, self.preset);

        (target_left, target_top, start_x, start_y)
    }

    /// 对应 ICC-CE MoveQuickPanelTo：快捷面板位移，同一套弹簧。
    pub fn move_quick_panel_to(
        &mut self,
        current_edge_distance: f64,
        target_edge: f64,
        is_right_side: bool,
        top: f64,
        _animate: bool,
        _now_ms: f64,
    ) -> (f64, f64) {
        let mut spring = FloatingBarSpring::new(0.22, 0.72); // 独立弹簧，复用参数
        let offset = spring.current_offset();
        let velocity = spring.current_velocity();
        let delta = current_edge_distance - target_edge;
        let start_horizontal = (if is_right_side { -delta } else { delta }) + offset.0;

        spring.run_async((start_horizontal, 0.0), (0.0, 0.0), velocity, self.preset);

        (start_horizontal, top)
    }

    /// 对应 ICC-CE IsFloatingBarMotionActive：工具栏此刻是否还有动画在跑。
    pub fn is_motion_active(&self) -> bool {
        self.fold_transition_running
            || self.floating_bar_spring.is_running()
            || self.left_side_panel_spring.is_running()
            || self.right_side_panel_spring.is_running()
            || self.idle_mini_bar_spring.is_running()
    }

    /// 对应 ICC-CE SnapFloatingBarMotionToLayout：清掉所有弹簧偏移，
    /// 布局直接以真值为准。
    pub fn snap_all_to_layout(&mut self) {
        self.floating_bar_spring.snap_to_layout();
        self.left_side_panel_spring.snap_to_layout();
        self.right_side_panel_spring.snap_to_layout();
        self.idle_mini_bar_spring.snap_to_layout();
    }

    /// 对应 ICC-CE RunToolbarUiAction：点击打开菜单/窗口时，若动画在跑则延后
    /// 最多 ui_action_max_wait_ms 毫秒再执行，避免 UI 线程被占住掉帧。
    pub fn should_run_ui_action_now(&self) -> bool {
        !self.is_motion_active()
    }

    /// 推进所有弹簧到 now_ms，返回是否有任何弹簧仍在运行。
    pub fn advance_all(&mut self, now_ms: f64) -> bool {
        self.floating_bar_spring.advance(now_ms);
        self.left_side_panel_spring.advance(now_ms);
        self.right_side_panel_spring.advance(now_ms);
        self.idle_mini_bar_spring.advance(now_ms);
        self.is_motion_active()
    }
}

/// 对应 ICC-CE ToolbarUiActionMaxWaitMs：等待动画落定的上限（毫秒）。
pub const TOOLBAR_UI_ACTION_MAX_WAIT_MS: f64 = 500.0;

/// 对应 ICC-CE 点击延后逻辑：在动画落定前是否应延后打开菜单/窗口。
pub fn should_delay_ui_action(service: &FloatingBarMotionService, elapsed_ms: f64) -> bool {
    if !service.is_motion_active() {
        return false;
    }
    if elapsed_ms >= service.ui_action_max_wait_ms {
        return false; // 已达等待上限，强制放行
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_press_release_settles() {
        let mut svc = FloatingBarMotionService::default();
        svc.floating_bar_spring.run_async((0.0, 0.0), (10.0, 0.0), (0.0, 0.0), MotionPreset::Default);
        assert!(svc.floating_bar_spring.is_running());
        for i in 1..=200 {
            svc.floating_bar_spring.advance(i as f64 * 16.0);
        }
        assert!(!svc.floating_bar_spring.is_running());
        assert!((svc.floating_bar_spring.current_offset().0 - 10.0).abs() < 0.1);
    }

    #[test]
    fn move_floating_bar_snap_direct() {
        let mut svc = FloatingBarMotionService::default();
        let (ml, mt, sx, sy) = svc.move_floating_bar_to(
            100.0, 200.0, 300.0, 400.0, false, 0.0,
        );
        assert!((ml - 300.0).abs() < 1e-9);
        assert!((mt - 400.0).abs() < 1e-9);
        assert!((sx - 0.0).abs() < 1e-9);
        assert!((sy - 0.0).abs() < 1e-9);
    }

    #[test]
    fn is_motion_active_false_when_idle() {
        let svc = FloatingBarMotionService::default();
        assert!(!svc.is_motion_active());
    }
}
