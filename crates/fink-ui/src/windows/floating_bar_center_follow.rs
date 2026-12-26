//! ICC-CE `MW_FloatingBarCenterFollow.cs` 端口：浮动工具栏"逐帧居中跟随"。
//!
//! 对应 ICC-CE MainWindow 中的 HookFloatingBarCenterFollow / UpdateFloatingBarCenterFollow /
//! SyncFloatingBarCenterFollowBaseline / TrySnapFloatingBarToCenteredPosition 等逻辑。
//!
//! 端口原则（与 ICC-CE 源码逐行对照，不简化、不自作聪明）：
//! - 逐帧只写 RenderTransform（TranslateTransform），绝不在逐帧回调里写 Margin
//! - 布局一次落终点，收尾时把补偿量一次性加进 Margin，RenderTransform 归零
//! - 居中模式：启动即进入，拖动后退出，吸附回中后重新进入
//! - 左右侧把手、迷你栏共用同一套弹簧参数，手感一致


/// 浮动栏居中跟阅服务（对应 ICC-CE MainWindow 的浮动栏居中跟随状态）。
/// 挂载到 CanvasView，随主窗口生命周期。
#[derive(Clone, Debug)]
pub struct FloatingBarCenterFollowService {
    /// 是否处于居中模式：启动即进入，拖动后退出，吸附回中后重新进入
    pub centered_mode: bool,
    /// 居中轴目标（横排是 X 中心线，竖排是 Y 中心线，DIP）
    pub center_line_target: f64,
    /// 横排工具栏的底栏默认 Y（DIP），吸附时用
    pub center_top_target: f64,
    /// 上面两个目标值是按哪个方向记的
    pub target_is_vertical: bool,
    /// 补偿用的 TranslateTransform 当前值（局部 DIP，横排 X / 竖排 Y）
    pub applied_shift: f64,
    /// 当前 Margin 对应的"已对齐跨度"（局部坐标，未乘缩放）。NaN 表示还没量过
    pub aligned_extent: f64,
    /// 上一次认可的 Margin 分量（横排取 Left、竖排取 Top）
    pub aligned_margin: f64,
    /// 是否已经挂上逐帧回调（幂等）
    pub hooked: bool,
    /// 重入守卫
    pub updating: bool,
    /// 逐帧强制布局的成本采样（毫秒）
    pub layout_worst_ms: f64,
    /// 补偿量小于这个值就不写（亚像素）
    epsilon: f64,
    /// 判定"居中"的容差（DIP）
    center_tolerance: f64,
    /// 吸附判定：离底栏默认位置多近算差不多靠近（DIP，竖向）
    snap_vertical_tolerance: f64,
    /// 吸附判定：离屏幕居中位置多近算差不多居中（DIP，横向）
    snap_horizontal_tolerance: f64,
    /// 是否在 PPT 放映场景（用 PlaceFloatingBarFromHead 而非居中跟随）
    pub is_ppt_placement_scene: bool,
    /// PPT 放映头位置（PPT 放映场景下的居中参考点）
    pub ppt_head: Option<(f64, f64)>,
    /// 桌面头位置
    pub desktop_head: Option<(f64, f64)>,
    /// 没有浮动栏头位置的标记
    pub no_floating_bar_head: bool,
}

impl Default for FloatingBarCenterFollowService {
    fn default() -> Self {
        Self {
            centered_mode: true,
            center_line_target: f64::NAN,
            center_top_target: f64::NAN,
            target_is_vertical: false,
            applied_shift: 0.0,
            aligned_extent: f64::NAN,
            aligned_margin: f64::NAN,
            hooked: false,
            updating: false,
            layout_worst_ms: 0.0,
            epsilon: 0.01,
            center_tolerance: 24.0,
            snap_vertical_tolerance: 90.0,
            snap_horizontal_tolerance: 120.0,
            is_ppt_placement_scene: false,
            ppt_head: None,
            desktop_head: None,
            no_floating_bar_head: false,
        }
    }
}

impl FloatingBarCenterFollowService {
    /// 对应 ICC-CE HookFloatingBarCenterFollow：挂上逐帧跟随（幂等）。
    pub fn hook(&mut self) {
        if self.hooked {
            return;
        }
        self.hooked = true;
    }

    /// 对应 ICC-CE UnhookFloatingBarCenterFollow：取消逐帧跟随。
    pub fn unhook(&mut self) {
        if !self.hooked {
            return;
        }
        self.hooked = false;
        self.reset();
    }

    /// 对应 ICC-CE ResetFloatingBarCenterFollow：撤掉补偿并丢掉基准。
    pub fn reset(&mut self) {
        self.applied_shift = 0.0;
        self.aligned_extent = f64::NAN;
        self.aligned_margin = f64::NAN;
    }

    /// 对应 ICC-CE FlushFloatingBarCenterFollow：落位代码要改写 Margin 之前调用，
    /// 把还挂着的补偿先原子提交掉。
    pub fn flush(&mut self, vertical: bool, scale: f64, extent: f64, margin_now: f64,
                 screen_extent: f64) -> (f64, bool) {
        // 不受动画限制：落位是大动作，位置以它为准
        self.update(vertical, scale, extent, margin_now, true, true,
                    false, false, screen_extent)
    }

    /// 对应 ICC-CE SyncFloatingBarCenterFollowBaseline：落位代码刚写完 Margin 之后调用，
    /// 把跟随基准重新锚到"这一帧的跨度 + 新 Margin"。
    pub fn sync_baseline(
        &mut self,
        extent: f64,
        margin_now: f64,
        previous_extent: f64,
        previous_margin: f64,
    ) {
        // 基准换成新位置后，旧补偿就不再对应任何东西了，必须一起归零
        self.applied_shift = 0.0;
        self.aligned_extent = extent;
        self.aligned_margin = margin_now;

        if previous_extent.is_nan() || previous_margin.is_nan() {
            return;
        }
        // 日志由调用方记录
    }

    /// 对应 ICC-CE UpdateFloatingBarCenterFollow：居中跟随的主体。
    /// 按当前跨度算偏心量并补偿（或收尾时提交）。
    ///
    /// 返回：(新的 applied_shift, 是否需要提交 margin)
    pub fn update(
        &mut self,
        vertical: bool,
        scale: f64,
        extent: f64,
        margin_now: f64,
        commit: bool,
        follow_saved_head: bool,
        auto_flip_when_space_insufficient: bool,
        is_drag_drop_in_effect: bool,
        screen_extent: f64,
    ) -> (f64, bool) {
        if self.updating {
            return (self.applied_shift, false);
        }
        self.updating = true;

        let result = (|| -> (f64, bool) {
            // 折叠、隐藏、未加载：位置交给落位代码，这里只把补偿撤掉（不提交）
            if extent <= 0.5 || extent.is_nan() || extent.is_infinite() {
                self.reset();
                return (0.0, false);
            }

            let scale = if scale > 0.0 && !scale.is_nan() && !scale.is_infinite() {
                scale
            } else {
                1.0
            };

            // 外部代码改了落位（换边、显示、拖动松手）：以它为准，基准重新起算
            if !self.aligned_margin.is_nan()
                && (margin_now - self.aligned_margin).abs() > 0.5
            {
                self.applied_shift = 0.0;
                self.aligned_extent = extent;
                self.aligned_margin = margin_now;
            }

            if self.aligned_extent.is_nan() || self.aligned_margin.is_nan() {
                self.aligned_extent = extent;
                self.aligned_margin = margin_now;
            }

            let saved_head = if self.is_ppt_placement_scene {
                self.ppt_head
            } else {
                self.desktop_head
            };

            let mut shift = self.applied_shift;

            if !self.centered_mode
                && auto_flip_when_space_insufficient
                && !is_drag_drop_in_effect
                && !self.no_floating_bar_head
                && follow_saved_head
            {
                // 贴边时跟随把手而不是栏中心。向左展开时，栏原点要补偿整个宽度增量。
                if let Some((head_x, head_y)) = saved_head {
                    let origin = if vertical {
                        // PlaceFloatingBarFromHead(savedHead.Y, extent * scale, ...)
                        head_y - extent * scale / 2.0
                    } else {
                        head_x - extent * scale / 2.0
                    };
                    shift = (origin - margin_now) / scale;
                }
            } else if self.centered_mode
                && self.is_centered_on_axis(vertical, scale, margin_now, self.aligned_extent, screen_extent)
            {
                shift = -(extent - self.aligned_extent) / 2.0;
            } else {
                self.applied_shift = 0.0;
                self.aligned_extent = extent;
                self.aligned_margin = margin_now;
                return (0.0, false);
            }

            if !commit {
                let applied = if shift.abs() < self.epsilon { 0.0 } else { shift };
                if (applied - self.applied_shift).abs() > 3.0 {
                    // 单帧跳变日志由调用方记录
                }
                self.applied_shift = applied;
                return (applied, false);
            }

            // 收尾：补偿量一次性加进 Margin，再把 RenderTransform 归零。
            if shift.abs() < self.epsilon {
                self.applied_shift = 0.0;
                self.aligned_extent = extent;
                return (0.0, false);
            }

            let new_margin = if self.centered_mode && !self.center_line_target.is_nan()
                && self.target_is_vertical == vertical
            {
                // 居中模式下收尾时直接按"居中轴目标"重算
                let extent_on_screen = extent * scale;
                let mut new_margin = self.center_line_target - extent_on_screen / 2.0;
                if screen_extent > 0.0 && !screen_extent.is_nan() && !screen_extent.is_infinite() {
                    new_margin = new_margin.clamp(0.0, (screen_extent - extent_on_screen).max(0.0));
                }
                new_margin
            } else {
                margin_now + shift * scale
            };

            let target_margin = if vertical {
                // vertical: newMargin 是 Top
                (margin_now, new_margin)
            } else {
                // horizontal: newMargin 是 Left
                (new_margin, margin_now)
            };

            self.applied_shift = 0.0;
            self.aligned_extent = extent;
            self.aligned_margin = if vertical { new_margin } else { margin_now };

            (target_margin.0, true)
        })();

        self.updating = false;
        result
    }

    /// 对应 ICC-CE IsFloatingBarCenteredOnFollowAxis：这条工具栏当前是否就停在居中轴上。
    pub fn is_centered_on_axis(
        &self,
        vertical: bool,
        scale: f64,
        margin_now: f64,
        aligned_extent: f64,
        screen_extent: f64,
    ) -> bool {
        let offset = if vertical { 0.0 } else { self.applied_shift }; // 弹簧偏移由调用方提供
        let bar_center = margin_now + offset + aligned_extent * scale / 2.0;
        if bar_center.is_nan() || bar_center.is_infinite() {
            return false;
        }
        if !(screen_extent > 0.0) || screen_extent.is_nan() || screen_extent.is_infinite() {
            return false;
        }
        (bar_center - screen_extent / 2.0).abs() <= self.center_tolerance
    }

    /// 对应 ICC-CE SetFloatingBarCenterFollowShift：设置补偿量。
    pub fn set_shift(&mut self, shift: f64) {
        self.applied_shift = shift;
    }

    /// 对应 ICC-CE RecordFloatingBarCenterTarget：落位代码算出"居中默认位置"后调用，
    /// 记下居中轴目标。
    pub fn record_center_target(
        &mut self,
        vertical: bool,
        pos_x: f64,
        pos_y: f64,
        width: f64,
        height: f64,
    ) {
        if vertical {
            self.center_line_target = pos_y + height / 2.0;
        } else {
            self.center_line_target = pos_x + width / 2.0;
            self.center_top_target = pos_y;
        }
        self.target_is_vertical = vertical;
    }

    /// 对应 ICC-CE TrySnapFloatingBarToCenteredPosition：拖动松手后调用，
    /// 差不多靠近底栏且差不多居中时，动画吸附到精确的居中位置。
    pub fn try_snap_to_centered(
        &mut self,
        vertical: bool,
        is_folded: bool,
        margin_left: f64,
        margin_top: f64,
        width: f64,
        screen_width: f64,
        auto_flip_when_space_insufficient: bool,
        floating_bar_head_at_end: bool,
        preferred_head_at_end: bool,
    ) -> bool {
        if vertical {
            return false;
        }
        if is_folded {
            return false;
        }
        if self.center_line_target.is_nan() || self.center_top_target.is_nan() {
            return false;
        }
        if self.target_is_vertical {
            return false;
        }
        if auto_flip_when_space_insufficient
            && floating_bar_head_at_end != preferred_head_at_end
        {
            return false;
        }
        if margin_left < -1.0 || margin_top < -1.0 {
            return false;
        }
        if !(width > 0.0) || width.is_nan() || width.is_infinite() {
            return false;
        }

        let target_left = self.center_line_target - width / 2.0;
        let _clamped = if screen_width > 0.0 && !screen_width.is_nan() && !screen_width.is_infinite() {
            target_left.clamp(0.0, (screen_width - width).max(0.0))
        } else {
            target_left
        };

        if (margin_left - target_left).abs() > self.snap_horizontal_tolerance {
            return false;
        }
        if (margin_top - self.center_top_target).abs() > self.snap_vertical_tolerance {
            return false;
        }

        self.centered_mode = true;
        self.no_floating_bar_head = true;
        true
    }

    /// 对应 ICC-CE GetFloatingBarScaleY：纵向缩放。
    pub fn scale_y(scale_y: f64) -> f64 {
        if scale_y > 0.0 && !scale_y.is_nan() && !scale_y.is_infinite() {
            scale_y
        } else {
            1.0
        }
    }
}

/// 对应 ICC-CE FloatingBarCenterFollowEpsilon：补偿量小于这个值就不写。
pub const FLOATING_BAR_CENTER_FOLLOW_EPSILON: f64 = 0.01;

/// 对应 ICC-CE FloatingBarCenterFollowCenterTolerance：判定"居中"的容差（DIP）。
pub const FLOATING_BAR_CENTER_FOLLOW_CENTER_TOLERANCE: f64 = 24.0;

/// 对应 ICC-CE FloatingBarCenterSnapVerticalTolerance：吸附判定竖向容差（DIP）。
pub const FLOATING_BAR_SNAP_VERTICAL_TOLERANCE: f64 = 90.0;

/// 对应 ICC-CE FloatingBarCenterSnapHorizontalTolerance：吸附判定横向容差（DIP）。
pub const FLOATING_BAR_SNAP_HORIZONTAL_TOLERANCE: f64 = 120.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_centered_mode() {
        let svc = FloatingBarCenterFollowService::default();
        assert!(svc.centered_mode);
    }

    #[test]
    fn hook_unhook_idempotent() {
        let mut svc = FloatingBarCenterFollowService::default();
        svc.hook();
        assert!(svc.hooked);
        svc.hook();
        assert!(svc.hooked);
        svc.unhook();
        assert!(!svc.hooked);
        svc.unhook();
        assert!(!svc.hooked);
    }

    #[test]
    fn reset_clears_shift() {
        let mut svc = FloatingBarCenterFollowService::default();
        svc.applied_shift = 5.0;
        svc.reset();
        assert!((svc.applied_shift - 0.0).abs() < 1e-9);
    }
}
