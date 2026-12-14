//! 系统托盘图标（Win32 Shell_NotifyIcon）
//!
//! 托盘图标本身用 NOTIFYICONDATAW 创建/删除。托盘消息（点击/双击）
//! 需要窗口过程处理 WM_APP + 图标 id；本模块暴露消息常量供上层窗口处理。

use anyhow::{anyhow, Result};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use winapi::shared::windef::HWND;
use winapi::um::shellapi::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use winapi::um::winuser::LoadIconW;

/// 托盘回调消息（上层窗口过程收到 WM_TRAY + id 时处理）
pub const WM_TRAY: u32 = winapi::um::winuser::WM_APP + 100;
pub const TRAY_ID: u32 = 1;

/// 托盘图标守卫（drop 时自动移除图标）
pub struct TrayIcon {
    hwnd: HWND,
}

impl TrayIcon {
    /// 添加托盘图标（hwnd 为接收托盘消息的窗口）
    pub fn add(hwnd: HWND, tip: &str) -> Result<Self> {
        let tip_wide: Vec<u16> = OsStr::new(tip).encode_wide().collect();
        let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = hwnd;
        data.uID = TRAY_ID;
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = WM_TRAY;
        // 用系统默认应用图标（IDI_APPLICATION=32512）
        data.hIcon = unsafe { LoadIconW(std::ptr::null_mut(), 32512 as *const u16) };
        let copy = tip_wide.len().min(data.szTip.len() - 1);
        data.szTip[..copy].copy_from_slice(&tip_wide[..copy]);
        let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &mut data) };
        if ok == 0 {
            return Err(anyhow!("添加托盘图标失败"));
        }
        Ok(Self { hwnd })
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = self.hwnd;
        data.uID = TRAY_ID;
        unsafe { Shell_NotifyIconW(NIM_DELETE, &mut data) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_message_constant_is_in_wm_app_range() {
        assert!(WM_TRAY >= winapi::um::winuser::WM_APP);
        assert_eq!(TRAY_ID, 1);
    }
}
