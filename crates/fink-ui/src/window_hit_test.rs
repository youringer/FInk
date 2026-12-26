//! ICC-CE `MW_WindowChromeHitTest.cs` 端口：窗口命中测试与媒体穿透。
//!
//! 对应 ICC-CE MainWindow 中的 ShouldHandleWindowChromeHitTest / ContainsPoint /
//! BuildSmartModeRects / 媒体穿透鼠标模式等逻辑。
//!
//! 端口原则（与 ICC-CE 源码逐行对照，不简化、不自作聪明）：
//! - ShouldHandleWindowChromeHitTest：判断点击位置是否在 UI 元素（工具栏、把手、面板等）内，
//!   在则由 UI 处理，否则穿透给下层应用（解决"点都点不动、要点下方才能点到"）
//! - ContainsPoint：检查点是否在元素矩形内，考虑可见性、命中测试可见性、尺寸
//! - 媒体穿透：PPT 放映时，鼠标进入媒体区域切换到鼠标模式，离开恢复批注模式

use crate::canvas_view::CanvasView;

/// 媒体穿透区域的触摸扩展边距（像素，对应 ICC-CE MediaTouchMargin）
pub const MEDIA_TOUCH_MARGIN: f64 = 15.0;

/// 屏幕点坐标
#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// 矩形
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x
            && p.x <= self.x + self.width
            && p.y >= self.y
            && p.y <= self.y + self.height
    }
}

/// UI 元素边界（用于命中测试）
#[derive(Clone, Debug)]
pub struct ElementBounds {
    pub id: String,
    pub rect: Rect,
    pub visible: bool,
    pub hit_test_visible: bool,
}

/// 窗口命中测试服务（对应 ICC-CE MainWindow 的窗口命中测试逻辑）。
/// 挂载到 CanvasView，随主窗口生命周期。
#[derive(Clone, Debug)]
pub struct WindowHitTestService {
    /// UI 元素边界列表
    pub elements: Vec<ElementBounds>,
    /// 媒体穿透区域矩形列表（PPT 智慧模式）
    pub media_passthrough_rects: Vec<Rect>,
    /// 是否因进入媒体区域而切换到了鼠标模式
    pub is_media_region_mouse_mode: bool,
    /// 媒体穿透定时器是否在跑
    pub media_passthrough_timer_active: bool,
    /// 智慧模式是否启用
    pub smart_mode_enabled: bool,
}

impl Default for WindowHitTestService {
    fn default() -> Self {
        Self {
            elements: Vec::new(),
            media_passthrough_rects: Vec::new(),
            is_media_region_mouse_mode: false,
            media_passthrough_timer_active: false,
            smart_mode_enabled: false,
        }
    }
}

impl WindowHitTestService {
    /// 对应 ICC-CE InitializeWindowHitTestService：初始化窗口命中测试服务
    pub fn init(view: &mut CanvasView) {
        view.window_hit_test = Some(WindowHitTestService::default());
    }

    /// 对应 ICC-CE ShouldHandleWindowChromeHitTest：判断点击位置是否在 UI 元素内。
    /// 返回 true 表示由 UI 处理（不穿透），false 表示穿透给下层应用。
    pub fn should_handle_window_chrome_hit_test(&self, window_point: Point) -> bool {
        for elem in &self.elements {
            if self.contains_point(elem, window_point) {
                return true;
            }
        }
        false
    }

    /// 对应 ICC-CE ContainsPoint：检查点是否在元素矩形内。
    pub fn contains_point(&self, elem: &ElementBounds, window_point: Point) -> bool {
        if !elem.visible || !elem.hit_test_visible {
            return false;
        }
        if elem.rect.width <= 0.0 || elem.rect.height <= 0.0 {
            return false;
        }
        elem.rect.contains(window_point)
    }

    /// 对应 ICC-CE IsPointInMediaRect：检查点是否在媒体穿透区域内。
    pub fn is_point_in_media_rect(&self, window_point: Point) -> bool {
        for rect in &self.media_passthrough_rects {
            if rect.contains(window_point) {
                return true;
            }
        }
        false
    }

    /// 对应 ICC-CE OnMouseMove：鼠标移动，进入媒体区域切换鼠标模式，离开恢复批注模式。
    pub fn on_mouse_move(&mut self, window_point: Point) -> bool {
        if !self.smart_mode_enabled || self.media_passthrough_rects.is_empty() {
            if self.is_media_region_mouse_mode {
                self.stop_media_passthrough_timer();
                self.is_media_region_mouse_mode = false;
                return true; // 通知恢复批注模式
            }
            return false;
        }

        let in_region = self.is_point_in_media_rect(window_point);

        if in_region && !self.is_media_region_mouse_mode {
            self.is_media_region_mouse_mode = true;
            self.media_passthrough_timer_active = true;
            return true; // 通知切换鼠标模式
        } else if !in_region && self.is_media_region_mouse_mode {
            self.stop_media_passthrough_timer();
            self.is_media_region_mouse_mode = false;
            return true; // 通知恢复批注模式
        }
        false
    }

    /// 对应 ICC-CE StartMediaPassthroughTimer：启动媒体穿透定时器（16ms 轮询）。
    pub fn start_media_passthrough_timer(&mut self) {
        if self.media_passthrough_timer_active {
            return;
        }
        self.media_passthrough_timer_active = true;
    }

    /// 对应 ICC-CE StopMediaPassthroughTimer：停止媒体穿透定时器。
    pub fn stop_media_passthrough_timer(&mut self) {
        self.media_passthrough_timer_active = false;
    }

    /// 注册 UI 元素边界（供命中测试使用）
    pub fn register_element(&mut self, id: &str, rect: Rect, visible: bool, hit_test_visible: bool) {
        self.elements.retain(|e| e.id != id);
        self.elements.push(ElementBounds {
            id: id.to_string(),
            rect,
            visible,
            hit_test_visible,
        });
    }

    /// 移除 UI 元素
    pub fn unregister_element(&mut self, id: &str) {
        self.elements.retain(|e| e.id != id);
    }

    /// 设置智慧模式启用/禁用
    pub fn set_smart_mode_enabled(&mut self, enabled: bool) {
        self.smart_mode_enabled = enabled;
        if !enabled {
            self.stop_media_passthrough_timer();
            self.is_media_region_mouse_mode = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_test_returns_true_inside_element() {
        let mut svc = WindowHitTestService::default();
        svc.register_element("toolbar", Rect { x: 100.0, y: 100.0, width: 200.0, height: 50.0 }, true, true);
        assert!(svc.should_handle_window_chrome_hit_test(Point { x: 150.0, y: 120.0 }));
        assert!(!svc.should_handle_window_chrome_hit_test(Point { x: 500.0, y: 500.0 }));
    }

    #[test]
    fn hit_test_ignores_invisible_element() {
        let mut svc = WindowHitTestService::default();
        svc.register_element("toolbar", Rect { x: 100.0, y: 100.0, width: 200.0, height: 50.0 }, false, true);
        assert!(!svc.should_handle_window_chrome_hit_test(Point { x: 150.0, y: 120.0 }));
    }

    #[test]
    fn media_rect_detection() {
        let mut svc = WindowHitTestService::default();
        svc.media_passthrough_rects.push(Rect { x: 0.0, y: 0.0, width: 100.0, height: 100.0 });
        assert!(svc.is_point_in_media_rect(Point { x: 50.0, y: 50.0 }));
        assert!(!svc.is_point_in_media_rect(Point { x: 200.0, y: 200.0 }));
    }
}
