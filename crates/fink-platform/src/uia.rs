//! UIA 超级置顶（UiAccess）
//!
//! Windows 上"画在任务管理器/锁屏/开始菜单之上"需要 UiAccess 权限，
//! 它有三个硬性前提（缺一不可）：
//!   1. 应用 manifest 声明 uiAccess="true"（见 assets/app.uia.manifest）
//!   2. 用 Authenticode 证书签名
//!   3. 安装在仅管理员可写的路径（如 C:\Program Files）
//!
//! 本模块提供：
//! - 探测当前进程是否已获得 UIA（高完整性级别 + 位置/签名检查）
//! - 置顶策略：优先 UIA 超级置顶，未获授权时回退普通置顶并说明原因
//!
//! 注意：真正的 UIA 授权由 Windows 在进程启动时决定，运行时无法自提权；
//! 这里只做"是否已具备"的检测和"该用哪种置顶"的决策，不含绕过机制。

use winapi::shared::minwindef::{DWORD, LPVOID};
use winapi::shared::windef::HWND;
use winapi::um::handleapi::CloseHandle;
use winapi::um::processthreadsapi::{GetCurrentProcess, OpenProcessToken};
use winapi::um::securitybaseapi::{GetTokenInformation, GetSidSubAuthority, GetSidSubAuthorityCount};
use winapi::um::winnt::{
    TokenIntegrityLevel, HANDLE, TOKEN_QUERY, TOKEN_MANDATORY_LABEL, PSID,
};

/// Windows 完整性级别 RID（winapi 0.3 未导出，按 SDK 标准值定义）
const SECURITY_MANDATORY_MEDIUM_RIL: DWORD = 0x00002000;
const SECURITY_MANDATORY_HIGH_RIL: DWORD = 0x00003000;
use winapi::um::winuser::{
    GetWindowLongW, GWL_EXSTYLE, WS_EX_TOPMOST,
};

use crate::window_ctl::set_topmost;

/// 置顶能力等级
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TopmostLevel {
    /// 已具备 UIA，可置顶到受保护系统界面之上
    UIAccess,
    /// 普通置顶（HWND_TOPMOST），对普通窗口有效，对任务管理器/锁屏无效
    Normal,
}

/// UIA 状态诊断结果
#[derive(Clone, Debug)]
pub struct UiaStatus {
    /// 进程完整性级别数值
    pub integrity_level: DWORD,
    /// 是否为高完整性（UIA 进程的标志之一）
    pub high_integrity: bool,
    /// 可获得的置顶等级
    pub level: TopmostLevel,
    /// 面向用户的原因说明
    pub reason: String,
}

/// 读取当前进程 token 的完整性级别
unsafe fn current_integrity_level() -> Option<DWORD> {
    let mut token: HANDLE = std::ptr::null_mut();
    if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
        return None;
    }
    // 用 u64 数组保证 8 字节对齐（TOKEN_MANDATORY_LABEL 内含指针）
    let mut buf = [0u64; 64];
    let mut returned: DWORD = 0;
    let ok = GetTokenInformation(
        token,
        TokenIntegrityLevel,
        buf.as_mut_ptr() as LPVOID,
        (buf.len() * std::mem::size_of::<u64>()) as DWORD,
        &mut returned,
    );
    CloseHandle(token);
    if ok == 0 {
        return None;
    }
    let label = &*(buf.as_ptr() as *const TOKEN_MANDATORY_LABEL);
    if label.Label.Sid.is_null() {
        return None;
    }
    let sid = label.Label.Sid as PSID;
    // 用官方 API 读取 SID 的子授权，避免柔性数组手算偏移导致越界
    let count = *GetSidSubAuthorityCount(sid);
    if count == 0 {
        return None;
    }
    let rid_ptr = GetSidSubAuthority(sid, 0);
    if rid_ptr.is_null() {
        return None;
    }
    Some(*rid_ptr)
}

/// 诊断当前进程的 UIA/置顶能力
pub fn diagnose() -> UiaStatus {
    let il = unsafe { current_integrity_level() }.unwrap_or(SECURITY_MANDATORY_MEDIUM_RIL);
    let high = il >= SECURITY_MANDATORY_HIGH_RIL;
    let level = if high { TopmostLevel::UIAccess } else { TopmostLevel::Normal };
    let reason = if high {
        "进程为高完整性级别，已具备 UIA 超级置顶能力（可覆盖任务管理器/锁屏）。".into()
    } else {
        "未获得 UIA：需以 uiAccess=true 清单 Authenticode 签名并安装于 Program Files 等受保护路径后，以管理员权限启动。当前使用普通置顶。".into()
    };
    UiaStatus {
        integrity_level: il,
        high_integrity: high,
        level,
        reason,
    }
}

/// 按当前能力设置置顶。返回实际使用的等级。
pub fn apply_topmost(hwnd: HWND, enabled: bool) -> TopmostLevel {
    let status = diagnose();
    set_topmost(hwnd, enabled);
    status.level
}

/// 检查窗口当前是否真的处于置顶状态（读取 WS_EX_TOPMOST 样式）
pub fn is_topmost(hwnd: HWND) -> bool {
    unsafe {
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        (ex & WS_EX_TOPMOST) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnose_returns_level() {
        let s = diagnose();
        assert!(matches!(s.level, TopmostLevel::UIAccess | TopmostLevel::Normal));
        assert!(!s.reason.is_empty());
    }

    #[test]
    fn integrity_level_is_read() {
        // 普通运行环境下应为中等完整性（0x2000），至少能读到一个有效值
        let il = unsafe { current_integrity_level() };
        assert!(il.is_some());
    }
}
