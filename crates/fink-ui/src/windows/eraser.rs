//! ICC-CE `MW_Eraser.cs` 端口：橡皮擦系统。
//!
//! 对应 ICC-CE MainWindow 中的橡皮擦覆盖层、几何橡皮擦、笔画橡皮擦、
//! 手掌擦、擦除反馈等逻辑。

/// 橡皮擦模式
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EraserMode {
    /// 点擦（局部打断笔画）
    Point,
    /// 笔画擦（整条删除）
    Stroke,
}

/// 橡皮擦形状
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EraserShape {
    Circle,
    Rectangle,
}

use crate::canvas_view::CanvasView;

/// 对应 ICC-CE InitializeEraserService：初始化橡皮擦服务
pub fn init(view: &mut CanvasView) {
    view.eraser_service = Some(EraserService::new());
}

/// 橡皮擦服务状态（挂载到 CanvasView，随主窗口生命周期）
pub struct EraserService {
    /// 是否使用几何橡皮擦（正在擦除中）
    pub is_using_geometry_eraser: bool,
    /// 是否使用笔画橡皮擦
    pub is_using_strokes_eraser: bool,
    /// 橡皮擦宽度（逻辑像素）
    pub eraser_width: f32,
    /// 是否为圆形橡皮擦
    pub is_circle_shape: bool,
    /// 是否激活手掌擦（多指并拢贴屏）
    pub is_palm_eraser_active: bool,
    /// 手掌擦高度
    pub palm_height: f32,
    /// 橡皮擦缩放矩阵（对应 ICC-CE scaleMatrix）
    pub scale_matrix: [f32; 6],
    /// 上次擦除位置（用于反馈图标定位）
    pub last_pos: Option<(f32, f32)>,
}

impl EraserService {
    pub fn new() -> Self {
        Self {
            is_using_geometry_eraser: false,
            is_using_strokes_eraser: false,
            eraser_width: 64.0,
            is_circle_shape: false,
            is_palm_eraser_active: false,
            palm_height: 64.0,
            scale_matrix: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            last_pos: None,
        }
    }

    /// 对应 ICC-CE CreateGeometryEraserShape：计算橡皮擦形状尺寸
    pub fn eraser_shape_size(&self) -> (f32, f32) {
        if self.is_palm_eraser_active {
            (self.eraser_width, self.palm_height)
        } else if self.is_circle_shape {
            (self.eraser_width, self.eraser_width)
        } else {
            let height = self.eraser_width * 56.0 / 38.0;
            (self.eraser_width, height)
        }
    }

    /// 对应 ICC-CE EraserOverlay_PointerDown：橡皮擦按下
    pub fn pointer_down(&mut self) -> bool {
        if self.is_using_geometry_eraser {
            return false;
        }
        self.is_using_geometry_eraser = true;
        true
    }

    /// 对应 ICC-CE EraserOverlay_PointerUp：橡皮擦抬起
    pub fn pointer_up(&mut self) {
        self.is_using_geometry_eraser = false;
        self.last_pos = None;
    }

    /// 对应 ICC-CE EraserOverlay_PointerMove：橡皮擦移动
    pub fn pointer_move(&mut self, x: f32, y: f32) {
        self.last_pos = Some((x, y));
    }

    /// 计算橡皮擦碰撞区域（对应 ICC-CE EraseSecAgentSceneElementsAt 的边界计算）
    pub fn eraser_bounds(&self, x: f32, y: f32) -> (f32, f32, f32, f32) {
        let half_w = (5.0_f32).max(self.eraser_width / 2.0);
        let half_h = if self.is_circle_shape {
            half_w
        } else {
            (5.0_f32).max(self.eraser_width * 56.0 / 38.0 / 2.0)
        };
        (x - half_w, y - half_h, half_w * 2.0, half_h * 2.0)
    }
}
