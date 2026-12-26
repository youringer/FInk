//! ICC-CE `MW_TrayIcon.cs` 端口：系统托盘图标与菜单。
//!
//! 对应 ICC-CE MainWindow 中的 ShowTrayContextMenu / ToggleMainWindowVisibility /
//! CloseApp / RestartApp / FoldFloatingBar / ResetFloatingBarPosition / 禁用快捷键
//! / 插件托盘菜单项注入等逻辑。

use crate::canvas_view::CanvasView;
use gpui::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// 托盘点击动作（对应 ICC-CE TrayClickAction）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayClickAction {
    ShowMenu,
    HideShowMainWindow,
    TempShowMainWindow,
    OpenSettings,
    DisableAllHotkeys,
    ForceFullScreen,
    ToggleFoldFloatingBar,
    ResetFloatingBarPosition,
    RestartApp,
    CloseApp,
    NoAction,
}

/// 托盘服务状态（挂载到 CanvasView，随主窗口生命周期）
pub struct TrayService {
    pub click_action: TrayClickAction,
    pub temporary_show_until_ms: Option<u64>,
    pub temporary_show_restore_hide: bool,
    pub app_exit_by_user: AtomicBool,
    pub all_hotkeys_disabled: AtomicBool,
    /// 插件托盘菜单项：id -> (文本, 回调标记)
    pub plugin_menu_items: Vec<(String, String)>,
}

/// 对应 ICC-CE InitializeTrayIcon：初始化托盘服务
pub fn init(view: &mut CanvasView) {
    view.tray_service = Some(TrayService::new());
}

impl TrayService {
    pub fn new() -> Self {
        Self {
            click_action: TrayClickAction::ShowMenu,
            temporary_show_until_ms: None,
            temporary_show_restore_hide: false,
            app_exit_by_user: AtomicBool::new(false),
            all_hotkeys_disabled: AtomicBool::new(false),
            plugin_menu_items: Vec::new(),
        }
    }

    /// 对应 ICC-CE ExecuteTrayClickAction：根据点击动作执行
    pub fn execute_action(&mut self, action: TrayClickAction) -> TrayActionResult {
        self.click_action = action;
        match action {
            TrayClickAction::ShowMenu => TrayActionResult::ShowContextMenu,
            TrayClickAction::HideShowMainWindow => TrayActionResult::ToggleMainWindow,
            TrayClickAction::TempShowMainWindow => {
                self.temporary_show_until_ms = Some(now_ms() + 2 * 60000); // 2 分钟
                TrayActionResult::TempShowMainWindow
            }
            TrayClickAction::OpenSettings => TrayActionResult::OpenSettings,
            TrayClickAction::DisableAllHotkeys => {
                let currently = self.all_hotkeys_disabled.load(Ordering::Relaxed);
                self.all_hotkeys_disabled.store(!currently, Ordering::Relaxed);
                if currently {
                    TrayActionResult::EnableHotkeys
                } else {
                    TrayActionResult::DisableHotkeys
                }
            }
            TrayClickAction::ForceFullScreen => TrayActionResult::ForceFullScreen,
            TrayClickAction::ToggleFoldFloatingBar => TrayActionResult::ToggleFoldFloatingBar,
            TrayClickAction::ResetFloatingBarPosition => TrayActionResult::ResetFloatingBarPosition,
            TrayClickAction::RestartApp => TrayActionResult::RestartApp,
            TrayClickAction::CloseApp => {
                self.app_exit_by_user.store(true, Ordering::Relaxed);
                TrayActionResult::CloseApp
            }
            TrayClickAction::NoAction => TrayActionResult::None,
        }
    }

    /// 对应 ICC-CE AddPluginTrayMenuItem：向托盘菜单注入插件项
    pub fn add_plugin_menu_item(&mut self, id: &str, text: &str) -> bool {
        if id.is_empty() || text.is_empty() {
            return false;
        }
        if self.plugin_menu_items.iter().any(|(i, _)| i == id) {
            return false;
        }
        self.plugin_menu_items.push((id.to_string(), text.to_string()));
        true
    }

    /// 对应 ICC-CE RemovePluginTrayMenuItem
    pub fn remove_plugin_menu_item(&mut self, id: &str) -> bool {
        let before = self.plugin_menu_items.len();
        self.plugin_menu_items.retain(|(i, _)| i != id);
        self.plugin_menu_items.len() < before
    }

    /// 对应 ICC-CE ShowPluginMainWindow / HidePluginMainWindow
    pub fn show_plugin_main_window(&mut self) -> bool {
        true
    }
    pub fn hide_plugin_main_window(&mut self) -> bool {
        true
    }
}

/// 托盘动作结果（供主循环处理）
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayActionResult {
    None,
    ShowContextMenu,
    ToggleMainWindow,
    TempShowMainWindow,
    OpenSettings,
    DisableHotkeys,
    EnableHotkeys,
    ForceFullScreen,
    ToggleFoldFloatingBar,
    ResetFloatingBarPosition,
    RestartApp,
    CloseApp,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
