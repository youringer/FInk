//! ICC-CE Popups 端口模块
//! 按 Ink Canvas/Controls/Popups 逐控件端口到 Rust/GPUI。

pub mod background_palette_popup;
pub mod board_roaming_popup;
pub mod booth_popup;
pub mod eraser_popup;
pub mod floating_bar_tools_popup;
pub mod gesture_popup;
pub mod image_options_popup;
pub mod pen_palette_popup;
pub mod shape_draw_popup;
pub mod tools_popup_content;
pub mod whiteboard_mode_selection_popup;

pub use background_palette_popup::{BackgroundPalettePopupState, render_background_palette_popup};
pub use board_roaming_popup::{BoardRoamingPopupState, render_board_roaming_popup};
pub use booth_popup::{BoothPopupState, render_booth_popup};
pub use eraser_popup::{EraserPopupState, render_eraser_popup};
pub use floating_bar_tools_popup::{FloatingBarToolsPopupState, render_floating_bar_tools_popup};
pub use gesture_popup::{GesturePopupState, render_gesture_popup};
pub use image_options_popup::{ImageOptionsPopupState, render_image_options_popup};
pub use pen_palette_popup::{PenPalettePopupState, render_pen_palette_popup};
pub use shape_draw_popup::{ShapeDrawPopupState, render_shape_draw_popup};
pub use tools_popup_content::{ToolsPopupContentState, render_tools_popup_content};
pub use whiteboard_mode_selection_popup::{WhiteboardModeSelectionPopupState, render_whiteboard_mode_selection_popup};
