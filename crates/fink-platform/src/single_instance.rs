//! 单实例防护：命名 Mutex，二次启动直接退出并提示
//!
//! Windows 命名内核对象加 "Global\" 前缀可跨会话；普通用户用 "Local\" 即可。

use anyhow::{anyhow, Result};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use winapi::um::winuser::{MessageBoxW, MB_ICONINFORMATION, MB_OK};

/// 单实例守护（持有命名 Mutex，drop 时自动释放）
pub struct SingleInstance {
    _handle: *mut core::ffi::c_void,
}

impl SingleInstance {
    /// 尝试获取单实例锁；若已有实例运行返回 Err
    pub fn acquire(name: &str) -> Result<Self> {
        let wide: Vec<u16> = OsStr::new(&format!("Local\\FInk_{}", name))
            .encode_wide().chain(Some(0)).collect();
        unsafe {
            let handle = winapi::um::synchapi::CreateMutexW(
                std::ptr::null_mut(), 1, wide.as_ptr(),
            );
            if handle.is_null() {
                return Err(anyhow!("创建单实例 Mutex 失败"));
            }
            let err = winapi::um::errhandlingapi::GetLastError();
            // ERROR_ALREADY_EXISTS = 183
            if err == 183 {
                winapi::um::handleapi::CloseHandle(handle);
                return Err(anyhow!("FInk 已经在运行"));
            }
            Ok(Self { _handle: handle })
        }
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        unsafe { winapi::um::handleapi::CloseHandle(self._handle); }
    }
}

/// 弹窗提示已在运行
pub fn notify_already_running() {
    let title: Vec<u16> = OsStr::new("枫墨 FInk").encode_wide().chain(Some(0)).collect();
    let msg: Vec<u16> = OsStr::new("FInk 已经在运行，请先关闭已有实例。")
        .encode_wide().chain(Some(0)).collect();
    unsafe {
        MessageBoxW(std::ptr::null_mut(), msg.as_ptr(), title.as_ptr(), MB_ICONINFORMATION | MB_OK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acquire_and_release() {
        let guard = SingleInstance::acquire("test_acquire").unwrap();
        drop(guard);
        // 释放后可再次获取
        let guard2 = SingleInstance::acquire("test_acquire").unwrap();
        drop(guard2);
    }

    #[test]
    fn second_acquire_fails() {
        let _guard = SingleInstance::acquire("test_second").unwrap();
        assert!(SingleInstance::acquire("test_second").is_err());
    }
}
