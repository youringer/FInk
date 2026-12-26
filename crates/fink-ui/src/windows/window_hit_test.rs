//! ICC-CE `MW_WindowChromeHitTest.cs` 端口：窗口命中测试与媒体穿透（解决"点都点不动"）。
//!
//! 对应 ICC-CE MainWindow 中的 WindowChromeHitTest 逻辑：判断鼠标点击是否落在媒体区域内，
//! 若在媒体区域则穿透点击到下层窗口（如 PPT 幻灯片），否则由本程序处理。

use crate::canvas_view::CanvasView;

#[derive(Clone, Copy, Debug, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

#[derive(Clone, Debug)]
pub struct ElementBounds {
    pub id: String,
    pub bounds: Rect,
    pub is_media: bool,
}

const MEDIA_TOUCH_MARGIN: f64 = 15.0;

/// 窗口命中测试服务
pub struct WindowHitTestService {
    elements: Vec<ElementBounds>,
    smart_mode_enabled: bool,
    media_passthrough_timer_ms: u64,
    last_media_touch_ms: u64,
}

impl WindowHitTestService {
    pub fn new() -> Self {
        Self {
            elements: Vec::new(),
            smart_mode_enabled: true,
            media_passthrough_timer_ms: 0,
            last_media_touch_ms: 0,
        }
    }

    pub fn init(view: &mut CanvasView) {
        view.window_hit_test = Some(Self::new());
    }

    pub fn should_handle_window_chrome_hit_test(&self, _point: Point) -> bool {
        // 默认由 GPUI 处理窗口边框命中测试，智能模式下由本服务判断媒体穿透
        self.smart_mode_enabled
    }

    pub fn contains_point(&self, rect: Rect, point: Point) -> bool {
        point.x >= rect.left - MEDIA_TOUCH_MARGIN
            && point.x <= rect.right + MEDIA_TOUCH_MARGIN
            && point.y >= rect.top - MEDIA_TOUCH_MARGIN
            && point.y <= rect.bottom + MEDIA_TOUCH_MARGIN
    }

    pub fn is_point_in_media_rect(&self, point: Point) -> Option<String> {
        for elem in &self.elements {
            if elem.is_media && self.contains_point(elem.bounds, point) {
                return Some(elem.id.clone());
            }
        }
        None
    }

    pub fn on_mouse_move(&mut self, _point: Point) {
        // 预留：媒体穿透悬停检测
    }

    pub fn start_media_passthrough_timer(&mut self, now_ms: u64) {
        self.media_passthrough_timer_ms = now_ms;
    }

    pub fn stop_media_passthrough_timer(&mut self) {
        self.media_passthrough_timer_ms = 0;
    }

    pub fn register_element(&mut self, id: String, bounds: Rect, is_media: bool) {
        self.elements.retain(|e| e.id != id);
        self.elements.push(ElementBounds { id, bounds, is_media });
    }

    pub fn unregister_element(&mut self, id: &str) {
        self.elements.retain(|e| e.id != id);
    }

    pub fn set_smart_mode_enabled(&mut self, enabled: bool) {
        self.smart_mode_enabled = enabled;
    }
}

impl Default for WindowHitTestService {
    fn default() -> Self {
        Self::new()
    }
}
