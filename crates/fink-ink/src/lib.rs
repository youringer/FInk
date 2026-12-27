//! fink-ink —— 枫墨自研笔迹引擎内核
//!
//! 纯 Rust、无平台依赖。负责把原始采样点变成可渲染的墨迹几何，
//! 涵盖：压感、实时平滑、笔锋、墨迹预测、拉直、形状识别、橡皮擦。
//!
//! 设计原则：
//! - 输入层只负责采样，所有"手感"算法都在这里，可单测、可跨平台复用。
//! - 实时路径（writing）与最终路径（commit）分离：落笔时用轻量预测求流畅，
//!   抬笔后用高质量平滑重算最终几何。

pub mod stroke;
pub mod smoothing;
pub mod pressure;
pub mod geometry;
pub mod recognition;
pub mod eraser;
pub mod stroke_model;
pub mod shapes;
pub mod beautify;
pub mod snap;

pub use stroke::{Stroke, StrokePoint, StrokeStyle, PointId};
pub use smoothing::{smooth_stroke, SmoothConfig};
pub use pressure::{pressure_width, speed_pen_width, PenConfig};
pub use stroke_model::{StrokeModeler, ModelerConfig};
pub use eraser::{erase_by_line, erase_by_point, erase_by_stroke, EraseResult};
pub use shapes::ShapeTool;
pub use snap::{snap_point, SnapConfig, SnapResult};
