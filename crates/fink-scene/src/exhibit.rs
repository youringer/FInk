//! 视频展台 / 实物展台（画面逻辑层，纯计算，可单测）
//!
//! 摄像头采集由平台层提供帧，本模块负责：画面缩放/定格、坐标映射、
//! 批注叠加变换。真实采集接口在 ExhibitSource trait，可接摄像头/高拍仪/屏幕区域。

/// 画面源抽象：实现者provide一帧图像尺寸与取帧
pub trait ExhibitSource {
    fn name(&self) -> &str;
    fn frame_size(&self) -> (u32, u32);
}

/// 展台画面状态：缩放、平移、定格
#[derive(Clone, Debug, PartialEq)]
pub struct ExhibitView {
    /// 画面缩放（1.0 原始）
    pub zoom: f32,
    /// 画面在展示区的平移偏移（屏幕像素）
    pub offset_x: f32,
    pub offset_y: f32,
    /// 是否定格（定格后画面停止更新，可继续批注）
    pub frozen: bool,
}

impl Default for ExhibitView {
    fn default() -> Self {
        Self { zoom: 1.0, offset_x: 0.0, offset_y: 0.0, frozen: false }
    }
}

impl ExhibitView {
    pub fn new() -> Self { Self::default() }

    pub fn zoom_by(&mut self, factor: f32) {
        self.zoom = (self.zoom * factor).clamp(0.5, 8.0);
    }

    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.offset_x += dx;
        self.offset_y += dy;
    }

    pub fn toggle_freeze(&mut self) -> bool {
        self.frozen = !self.frozen;
        self.frozen
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// 画面像素坐标 → 屏幕展示坐标（含缩放与平移）
    pub fn frame_to_screen(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.zoom + self.offset_x, y * self.zoom + self.offset_y)
    }

    /// 屏幕展示坐标 → 画面像素坐标（批注落点反变换）
    pub fn screen_to_frame(&self, x: f32, y: f32) -> (f32, f32) {
        let z = if self.zoom.abs() < 1e-6 { 1e-6 } else { self.zoom };
        ((x - self.offset_x) / z, (y - self.offset_y) / z)
    }

    /// 计算画面在给定展示区内的贴合缩放（contain）
    pub fn fit_scale(frame: (u32, u32), area: (f32, f32)) -> f32 {
        if frame.0 == 0 || frame.1 == 0 || area.0 <= 0.0 || area.1 <= 0.0 {
            return 1.0;
        }
        (area.0 / frame.0 as f32).min(area.1 / frame.1 as f32)
    }
}

/// 展台状态机
#[derive(Clone, Debug, PartialEq)]
pub enum ExhibitState {
    Off,
    Live,
    Frozen,
}

/// 展台控制器：组合画面源与视图状态
pub struct ExhibitController<S: ExhibitSource> {
    source: S,
    pub view: ExhibitView,
    pub state: ExhibitState,
}

impl<S: ExhibitSource> ExhibitController<S> {
    pub fn new(source: S) -> Self {
        Self { source, view: ExhibitView::new(), state: ExhibitState::Off }
    }

    pub fn source_name(&self) -> &str { self.source.name() }

    pub fn start(&mut self) {
        self.state = ExhibitState::Live;
    }

    pub fn stop(&mut self) {
        self.state = ExhibitState::Off;
        self.view.reset();
    }

    pub fn freeze(&mut self) {
        if self.state == ExhibitState::Live {
            self.view.frozen = true;
            self.state = ExhibitState::Frozen;
        }
    }

    pub fn resume(&mut self) {
        if self.state == ExhibitState::Frozen {
            self.view.frozen = false;
            self.state = ExhibitState::Live;
        }
    }

    /// 当前是否应拉取新画面帧（定格/关闭时不拉取）
    pub fn should_pull_frame(&self) -> bool {
        self.state == ExhibitState::Live && !self.view.frozen
    }

    /// 画面贴合到展示区
    pub fn fit(&mut self, area: (f32, f32)) {
        let base = ExhibitView::fit_scale(self.source.frame_size(), area);
        self.view.zoom = base;
        self.view.offset_x = (area.0 - self.source.frame_size().0 as f32 * base) * 0.5;
        self.view.offset_y = (area.1 - self.source.frame_size().1 as f32 * base) * 0.5;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockSource;
    impl ExhibitSource for MockSource {
        fn name(&self) -> &str { "测试高拍仪" }
        fn frame_size(&self) -> (u32, u32) { (1920, 1080) }
    }

    #[test]
    fn view_roundtrip_coords() {
        let v = ExhibitView { zoom: 2.0, offset_x: 10.0, offset_y: -5.0, frozen: false };
        let (sx, sy) = v.frame_to_screen(100.0, 40.0);
        let (fx, fy) = v.screen_to_frame(sx, sy);
        assert!((fx - 100.0).abs() < 1e-4);
        assert!((fy - 40.0).abs() < 1e-4);
    }

    #[test]
    fn freeze_stops_frame_pull() {
        let mut c = ExhibitController::new(MockSource);
        assert!(!c.should_pull_frame());
        c.start();
        assert!(c.should_pull_frame());
        c.freeze();
        assert_eq!(c.state, ExhibitState::Frozen);
        assert!(!c.should_pull_frame());
        c.resume();
        assert!(c.should_pull_frame());
    }

    #[test]
    fn fit_scale_uses_contain() {
        let s = ExhibitView::fit_scale((1920, 1080), (800.0, 600.0));
        assert!((s - 800.0 / 1920.0).abs() < 1e-4);
    }

    #[test]
    fn fit_centers_frame() {
        let mut c = ExhibitController::new(MockSource);
        c.fit((800.0, 600.0));
        let scale = 800.0 / 1920.0;
        let (x, y) = c.view.frame_to_screen(0.0, 0.0);
        assert!((x - (800.0 - 1920.0 * scale) / 2.0).abs() < 1e-3);
        assert!(y >= 0.0);
    }
}
