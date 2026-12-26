//! ICC-CE `MW_InkFreeze.cs` 端口：墨迹冻结系统。
//!
//! 对应 ICC-CE MainWindow 中的延迟冻结、页面冻结状态、冻结笔迹标记、
//! 冻结时工具强制切回光标、延迟冻结定时器等逻辑。
//!
//! 端口原则（与 ICC-CE 源码逐行对照，不简化、不自作聪明）：
//! - 每页独立冻结状态（最多 101 页）
//! - 延迟 3 分钟自动冻结（可重置）
//! - 冻结页禁止书写/擦除/选择，工具自动切回光标
//! - 冻结笔迹通过属性 guid 标记，渲染时可区分

use std::collections::HashSet;

use crate::canvas_view::CanvasView;
use fink_ink::Stroke;

/// 冻结笔迹属性 GUID（对应 ICC-CE FrozenStrokePropertyGuid）
pub const FROZEN_STROKE_PROPERTY_GUID: &str = "12345678-1234-1234-1234-123456789ABC";

/// 延迟冻结延迟时间（3 分钟，对应 ICC-CE DelayedFreezeDelay）
pub const DELAYED_FREEZE_DELAY_MINUTES: u32 = 3;

/// 冻结服务状态（挂载到 CanvasView，随主窗口生命周期）
#[derive(Clone, Debug)]
pub struct InkFreezeService {
    /// 每页是否冻结（索引 = 页码，最多 101 页）
    pub frozen_pages: [bool; 101],
    /// 每页最后一次用户墨迹变更时刻（毫秒）
    pub page_last_user_ink_mutation_ms: [f64; 101],
    /// 延迟冻结定时器是否在跑
    pub delayed_freeze_timer_active: bool,
    /// 延迟冻结目标页码
    pub delayed_freeze_page_index: Option<usize>,
    /// 延迟冻结参考时刻（毫秒）
    pub delayed_freeze_reference_ms: f64,
    /// 冻结课程记录页码
    pub freeze_course_recorded_page_index: Option<usize>,
    /// 冻结课程记录时刻（毫秒）
    pub freeze_course_recorded_ms: f64,
    /// 上次冻结阻塞通知时刻（毫秒）
    pub last_freeze_block_notification_ms: f64,
    /// 当前模式（0 = 批注，1 = 白板）
    pub current_mode: i32,
    /// 当前白板索引
    pub current_whiteboard_index: usize,
    /// 是否正在绘制形状
    pub drawing_shape_mode: i32,
}

impl Default for InkFreezeService {
    fn default() -> Self {
        Self {
            frozen_pages: [false; 101],
            page_last_user_ink_mutation_ms: [0.0; 101],
            delayed_freeze_timer_active: false,
            delayed_freeze_page_index: None,
            delayed_freeze_reference_ms: 0.0,
            freeze_course_recorded_page_index: None,
            freeze_course_recorded_ms: 0.0,
            last_freeze_block_notification_ms: 0.0,
            current_mode: 0,
            current_whiteboard_index: 0,
            drawing_shape_mode: 0,
        }
    }
}

impl InkFreezeService {
    /// 对应 ICC-CE InitializeInkFreezeService：初始化墨迹冻结服务
    pub fn init(view: &mut CanvasView) {
        view.ink_freeze_service = Some(InkFreezeService::default());
    }

    /// 获取当前冻结页索引（对应 ICC-CE GetCurrentFreezePageIndex）
    pub fn get_current_freeze_page_index(&self) -> usize {
        if self.current_mode == 0 {
            0
        } else {
            self.current_whiteboard_index
        }
    }

    /// 页码是否有效（对应 ICC-CE IsValidFreezePageIndex）
    pub fn is_valid_freeze_page_index(page_index: usize) -> bool {
        page_index <= 100
    }

    /// 页是否已冻结（对应 ICC-CE IsPageFrozen）
    pub fn is_page_frozen(&self, page_index: usize) -> bool {
        Self::is_valid_freeze_page_index(page_index) && self.frozen_pages[page_index]
    }

    /// 当前页是否已冻结（对应 ICC-CE IsCurrentPageFrozen）
    pub fn is_current_page_frozen(&self) -> bool {
        let idx = self.get_current_freeze_page_index();
        self.is_page_frozen(idx)
    }

    /// 编辑模式是否为冻结变更模式（对应 ICC-CE IsFreezeMutatingMode）
    pub fn is_freeze_mutating_mode(&self, tool: crate::canvas_view::Tool) -> bool {
        matches!(
            tool,
            crate::canvas_view::Tool::Pen
                | crate::canvas_view::Tool::Brush
                | crate::canvas_view::Tool::Highlighter
                | crate::canvas_view::Tool::Eraser
                | crate::canvas_view::Tool::Select
                | crate::canvas_view::Tool::Line
                | crate::canvas_view::Tool::Arrow
                | crate::canvas_view::Tool::Dashed
                | crate::canvas_view::Tool::Parallel
                | crate::canvas_view::Tool::Rectangle
                | crate::canvas_view::Tool::Circle
                | crate::canvas_view::Tool::Ellipse
                | crate::canvas_view::Tool::Axis2D
        )
    }

    /// 工具模式名称是否为冻结编辑模式（对应 ICC-CE IsFreezeEditingToolModeName）
    pub fn is_freeze_editing_tool_mode_name(mode: &str) -> bool {
        matches!(
            mode,
            "pen" | "color" | "eraser" | "eraserByStrokes" | "select" | "shape"
        )
    }

    /// 标准化工具模式用于冻结（对应 ICC-CE NormalizeToolModeForFreeze）
    pub fn normalize_tool_mode_for_freeze(&self, mode: &str) -> String {
        if mode.is_empty() {
            return mode.to_string();
        }
        if self.is_current_page_frozen() && Self::is_freeze_editing_tool_mode_name(mode) {
            "cursor".to_string()
        } else {
            mode.to_string()
        }
    }

    /// 标记当前页墨迹已变更（对应 ICC-CE MarkCurrentPageInkChanged）
    pub fn mark_current_page_ink_changed(&mut self, now_ms: f64) {
        let idx = self.get_current_freeze_page_index();
        self.mark_page_ink_changed(idx, now_ms);
    }

    /// 标记页墨迹已变更（对应 ICC-CE MarkPageInkChanged）
    pub fn mark_page_ink_changed(&mut self, page_index: usize, now_ms: f64) {
        if !Self::is_valid_freeze_page_index(page_index) {
            return;
        }
        self.page_last_user_ink_mutation_ms[page_index] = now_ms;
    }

    /// 应用冻结状态到当前笔迹（对应 ICC-CE ApplyFreezeStateToCurrentStrokes）。
    /// 冻结笔迹 ID 通过调用方维护的集合跟踪（Stroke 结构体无 frozen 字段）。
    pub fn apply_freeze_state_to_current_strokes(
        &self,
        stroke_ids: &mut HashSet<u64>,
        strokes: &[fink_ink::Stroke],
    ) {
        let is_frozen = self.is_current_page_frozen();
        if is_frozen {
            for stroke in strokes {
                stroke_ids.insert(stroke.id);
            }
        } else {
            for stroke in strokes {
                stroke_ids.remove(&stroke.id);
            }
        }
    }

    /// 延迟冻结：检查是否到了自动冻结时刻（应在主循环低频调用）
    pub fn check_delayed_freeze(&mut self, now_ms: f64) -> Option<usize> {
        if !self.delayed_freeze_timer_active {
            return None;
        }
        let page_idx = self.delayed_freeze_page_index?;
        let reference = self.delayed_freeze_reference_ms;
        let interval_ms = DELAYED_FREEZE_DELAY_MINUTES as f64 * 60000.0;
        if now_ms - reference >= interval_ms {
            self.delayed_freeze_timer_active = false;
            self.delayed_freeze_page_index = None;
            Some(page_idx)
        } else {
            None
        }
    }

    /// 设置延迟冻结（对应 ICC-CE 启动延迟冻结定时器）
    pub fn set_delayed_freeze(&mut self, page_index: usize, now_ms: f64) {
        self.delayed_freeze_timer_active = true;
        self.delayed_freeze_page_index = Some(page_index);
        self.delayed_freeze_reference_ms = now_ms;
    }

    /// 取消延迟冻结
    pub fn cancel_delayed_freeze(&mut self) {
        self.delayed_freeze_timer_active = false;
        self.delayed_freeze_page_index = None;
    }
}

/// 笔迹冻结标记（对应 ICC-CE Stroke.ContainsPropertyData(FrozenStrokePropertyGuid)）
#[derive(Clone, Debug, Default)]
pub struct FrozenStrokeMarker {
    pub frozen: bool,
}
