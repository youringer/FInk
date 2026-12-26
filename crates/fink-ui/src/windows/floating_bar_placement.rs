//! ICC-CE `MW_FloatingBarPlacement.cs` 端口：浮动工具栏落位场景与状态机。
//!
//! 对应 ICC-CE MainWindow 中的 FloatingBarPlacement 枚举、CurrentFloatingBarPlacement、
//! PostToUiThread / ShowFloatingBar / ApplyFloatingBarPlacementForCurrentMode /
//! ResetFloatingBarToDefaultPlacement 等逻辑。
//!
//! 端口原则（与 ICC-CE 源码逐行对照，不简化、不自作聪明）：
//! - 落位场景分为 Folded / DesktopExpanded / PptExpanded / FullScreenExpanded
//! - 折叠优先于模式判断：PPT 放映开始/结束窗口期内不能用过期的 IsInPPTPresentationMode 反推折叠
//! - 浮动栏状态机（Margin、Visibility、侧边栏把手、折叠标志的观察）只在 UI 线程（GPUI 主循环）上合法

/// 浮动栏落位场景（对应 ICC-CE FloatingBarPlacement）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloatingBarPlacement {
    /// 收纳：工具栏移出屏幕，两侧只露出展开把手
    Folded,
    /// 桌面展开：按工具栏位置居中在桌面边缘
    DesktopExpanded,
    /// PPT 放映展开：贴放映窗口底部，使用放映档边距
    PptExpanded,
    /// 全屏（白板/黑板）展开：贴边但不进任务栏，当前与放映档共用边距
    FullScreenExpanded,
}

/// 浮动栏落位服务（对应 ICC-CE MainWindow 的浮动栏落位状态机）。
/// 挂载到 CanvasView，随主窗口生命周期。
#[derive(Clone, Debug)]
pub struct FloatingBarPlacementService {
    /// 当前工具栏是否折叠
    pub is_folded: bool,
    /// 是否处于 PPT 放映模式
    pub is_in_presentation_mode: bool,
    /// PPT 放映开始短生命周期标志（覆盖 PPT 放映窗口期）
    pub ppt_slide_show_beginning: bool,
    /// 用户是否拖动过浮动栏
    pub user_has_dragged: bool,
    /// 桌面拖动坐标（-1,-1 表示未设置）
    pub point_desktop: (f64, f64),
    /// PPT 拖动坐标（-1,-1 表示未设置）
    pub point_ppt: (f64, f64),
    /// 是否处于居中模式
    pub centered_mode: bool,
}

impl Default for FloatingBarPlacementService {
    fn default() -> Self {
        Self {
            is_folded: false,
            is_in_presentation_mode: false,
            ppt_slide_show_beginning: false,
            user_has_dragged: false,
            point_desktop: (-1.0, -1.0),
            point_ppt: (-1.0, -1.0),
            centered_mode: true,
        }
    }
}

impl FloatingBarPlacementService {
    /// 对应 ICC-CE InitializeFloatingBarPlacementService：初始化浮动栏落位服务
    pub fn init(view: &mut crate::canvas_view::CanvasView) {
        view.floating_bar_placement = Some(FloatingBarPlacementService::default());
    }

    /// 对应 ICC-CE IsPptPlacementScene：是否应按 PPT 放映档落位
    pub fn is_ppt_placement_scene(&self) -> bool {
        self.is_in_presentation_mode || self.ppt_slide_show_beginning
    }

    /// 对应 ICC-CE CurrentFloatingBarPlacement：当前应有的落位场景。
    /// 折叠优先于模式判断。
    pub fn current_placement(&self) -> FloatingBarPlacement {
        if self.is_folded {
            return FloatingBarPlacement::Folded;
        }
        if self.is_ppt_placement_scene() {
            FloatingBarPlacement::PptExpanded
        } else {
            FloatingBarPlacement::DesktopExpanded
        }
    }

    /// 对应 ICC-CE ShowFloatingBar：按场景落位。
    /// placement == Folded 时恢复折叠外观；已折叠时拒绝展开。
    pub fn show_floating_bar(&mut self, placement: FloatingBarPlacement, skip_animation: bool) {
        let _ = skip_animation; // GPUI 层由调用方控制动画，此处记录状态
        match placement {
            FloatingBarPlacement::Folded => {
                self.is_folded = true;
            }
            _ => {
                if self.is_folded {
                    // 折叠中/已折叠：正向边距会覆盖折叠位，宁可不摆
                    return;
                }
                self.is_folded = false;
            }
        }
    }

    /// 对应 ICC-CE ApplyFloatingBarPlacementForCurrentMode：按当前状态修复/恢复落位。
    /// 折叠态重设折叠位与把手并返回 true，展开态按实时场景摆回位置并返回 false。
    pub fn apply_for_current_mode(&mut self, skip_animation: bool) -> bool {
        if self.is_folded {
            // ReapplyFoldPositionIfFolded：重设折叠位与把手
            return true;
        }
        let placement = self.current_placement();
        self.show_floating_bar(placement, skip_animation);
        false
    }

    /// 对应 ICC-CE ResetFloatingBarToDefaultPlacement：重置到默认位置。
    /// 清掉保存的拖动坐标，再按场景居中。恢复默认位置即回到居中模式。
    pub fn reset_to_default_placement(&mut self, placement: FloatingBarPlacement) {
        if self.is_folded {
            // 折叠态下只重建折叠外观，不会把工具栏拉回屏幕
            return;
        }
        self.user_has_dragged = false;
        self.point_desktop = (-1.0, -1.0);
        self.point_ppt = (-1.0, -1.0);
        // 恢复默认位置即回到居中模式
        self.centered_mode = true;
        let _ = placement; // GPUI 层由调用方执行具体的 Margin 动画
    }

    /// 设置 PPT 放映模式
    pub fn set_presentation_mode(&mut self, enabled: bool) {
        self.is_in_presentation_mode = enabled;
    }

    /// 设置 PPT 放映开始标志
    pub fn set_ppt_slide_show_beginning(&mut self, val: bool) {
        self.ppt_slide_show_beginning = val;
    }

    /// 设置折叠状态
    pub fn set_folded(&mut self, folded: bool) {
        self.is_folded = folded;
    }

    /// 标记用户已拖动
    pub fn mark_user_dragged(&mut self) {
        self.user_has_dragged = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_desktop_expanded() {
        let svc = FloatingBarPlacementService::default();
        assert_eq!(svc.current_placement(), FloatingBarPlacement::DesktopExpanded);
    }

    #[test]
    fn folded_takes_priority() {
        let mut svc = FloatingBarPlacementService::default();
        svc.set_folded(true);
        svc.set_presentation_mode(true);
        assert_eq!(svc.current_placement(), FloatingBarPlacement::Folded);
    }

    #[test]
    fn ppt_placement_scene() {
        let mut svc = FloatingBarPlacementService::default();
        assert!(!svc.is_ppt_placement_scene());
        svc.set_ppt_slide_show_beginning(true);
        assert!(svc.is_ppt_placement_scene());
    }
}
