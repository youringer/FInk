//! fink-ui —— 枫墨界面层
//! GPUI 做窗口与渲染外壳，自绘工具栏与画布，笔迹由 fink-render 提供。

pub mod theme;
pub mod canvas_view;
pub mod toolbar;
pub mod settings_view;
pub mod animation;
pub mod icons;
pub mod ppt_nav_bar;
pub mod ppt_quick_panel;
pub mod screenshot_selector;
pub mod mini_whiteboard;
pub mod settings_window;
pub mod controls;
pub mod popups;
pub mod side_panel_toggle;
pub mod windows;

pub use canvas_view::{CanvasView, Tool};
pub use ppt_nav_bar::{NavDirection, PptNavBarState, render_ppt_nav_bar, render_ppt_nav_bar_if_active};
pub use ppt_quick_panel::{PptQuickPanel, PptQuickPanelState, render_ppt_quick_panel};
pub use settings_window::{SettingsPageTag, SettingsWindowState, all_nav_items, render_settings_window};
pub use controls::{
    ButtonPosition, BoardToolbarButtonState, render_board_toolbar_button,
    CanvasMediaControlState, MediaPlaybackState, render_canvas_media_control,
    ColorPickerButtonState, render_color_picker_button,
    CopyButtonState, render_copy_button,
    DynamicNotificationControlState, NotificationLevel, NotificationType, render_dynamic_notification_control,
    GeometryButtonState, render_geometry_button,
    ImageResizeCorner, ImageSelectionOverlayState, ImageRotateDeltaEvent, ImageMoveDeltaEvent, ImageResizeDeltaEvent, SelectionOverlayMode, render_image_selection_overlay,
    LabeledSettingsCardState, render_labeled_settings_card,
    LabeledToggleSwitchState, render_labeled_toggle_switch,
    PenColorButtonState, render_pen_color_button,
    PdfEmbeddedViewState, PdfPageDirection, render_pdf_embedded_view,
    QuickPanelButtonState, render_quick_panel_button,
    ToolMenuButtonState, render_tool_menu_button,
    ToolbarImageButtonState, render_toolbar_image_button,
};
pub use popups::{
    BackgroundPalettePopupState, render_background_palette_popup,
    BoardRoamingPopupState, render_board_roaming_popup,
    BoothPopupState, render_booth_popup,
    EraserPopupState, render_eraser_popup,
    FloatingBarToolsPopupState, render_floating_bar_tools_popup,
    GesturePopupState, render_gesture_popup,
    ImageOptionsPopupState, render_image_options_popup,
    PenPalettePopupState, render_pen_palette_popup,
    ShapeDrawPopupState, render_shape_draw_popup,
    ToolsPopupContentState, render_tools_popup_content,
    WhiteboardModeSelectionPopupState, render_whiteboard_mode_selection_popup,
};
pub use side_panel_toggle::{SidePanelToggle, SidePanelToggleState, render_side_panel_toggle};
