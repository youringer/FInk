//! fink-ui —— 枫墨界面层
//! GPUI 做窗口与渲染外壳，自绘工具栏与画布，笔迹由 fink-render 提供。

pub mod theme;
pub mod canvas_view;
pub mod toolbar;
pub mod floating_bar;
pub mod settings_view;
pub mod animation;
pub mod icons;

pub use canvas_view::{CanvasView, Tool};
pub use floating_bar::FloatingBarView;
