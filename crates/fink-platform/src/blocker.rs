//! 悬浮窗拦截 + 置顶投票
//!
//! 参考"桌面画板拦截"思路：当特定程序（白板/PPT/全屏应用）来到前台时，
//! 自动把批注层置顶并解除穿透，让笔迹浮在它上面；离开时恢复穿透不挡操作。
//! 规则部分是纯逻辑、可单测；Win32 部分只做前台窗口探测与标题读取。

use anyhow::Result;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use winapi::shared::windef::HWND;
use winapi::um::winuser::{
    GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, GetClassNameW,
};

/// 拦截规则：标题或类名包含关键词时触发
#[derive(Clone, Debug, PartialEq)]
pub struct BlockRule {
    pub name: String,
    /// 窗口标题包含的关键词（任一命中）
    pub title_contains: Vec<String>,
    /// 窗口类名包含的关键词（任一命中）
    pub class_contains: Vec<String>,
    /// 命中后动作
    pub action: BlockAction,
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockAction {
    /// 置顶并接收批注（解除穿透）
    AnnotateOnTop,
    /// 保持穿透，不拦截
    PassThrough,
}

impl BlockRule {
    /// 判断一个窗口（标题+类名）是否命中该规则
    pub fn matches(&self, title: &str, class: &str) -> bool {
        if !self.enabled { return false; }
        let t = self.title_contains.iter().any(|k| !k.is_empty() && title.contains(k));
        let c = self.class_contains.iter().any(|k| !k.is_empty() && class.contains(k));
        t || c
    }
}

/// 默认规则集：PPT、白板类程序在前台时浮上去批注
pub fn default_rules() -> Vec<BlockRule> {
    vec![
        BlockRule {
            name: "演示放映".into(),
            title_contains: vec!["幻灯片放映".into(), "Slide Show".into(), "演示者视图".into()],
            class_contains: vec![],
            action: BlockAction::AnnotateOnTop,
            enabled: true,
        },
        BlockRule {
            name: "PPT 窗口".into(),
            title_contains: vec!["PowerPoint".into(), "WPS 演示".into(), " - PowerPoint".into()],
            class_contains: vec![],
            action: BlockAction::AnnotateOnTop,
            enabled: true,
        },
        BlockRule {
            name: "白板/画板".into(),
            title_contains: vec!["Whiteboard".into(), "白板".into(), "画板".into()],
            class_contains: vec![],
            action: BlockAction::AnnotateOnTop,
            enabled: true,
        },
    ]
}

/// 对标题+类名求第一条命中规则的动作；无命中返回 None
pub fn resolve_action(rules: &[BlockRule], title: &str, class: &str) -> Option<BlockAction> {
    rules.iter().find(|r| r.matches(title, class)).map(|r| r.action)
}

/// 前台窗口信息
#[derive(Clone, Debug)]
pub struct ForegroundWindow {
    pub hwnd: HWND,
    pub title: String,
    pub class: String,
}

fn read_utf16(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    OsString::from_wide(&buf[..len]).to_string_lossy().into_owned()
}

/// 读取当前前台窗口的标题与类名
pub fn foreground_window() -> Result<ForegroundWindow> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            anyhow::bail!("无前台窗口");
        }
        let title_len = GetWindowTextLengthW(hwnd) as usize;
        let mut title_buf = vec![0u16; title_len.saturating_add(1).max(1)];
        GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
        let mut class_buf = [0u16; 256];
        GetClassNameW(hwnd, class_buf.as_mut_ptr(), class_buf.len() as i32);
        Ok(ForegroundWindow {
            hwnd,
            title: read_utf16(&title_buf),
            class: read_utf16(&class_buf),
        })
    }
}

/// 置顶投票：多个来源请求置顶时，任一请求置顶则置顶（简单或运算）
#[derive(Clone, Debug, Default)]
pub struct TopmostVote {
    votes: std::collections::HashMap<String, bool>,
}

impl TopmostVote {
    pub fn set(&mut self, source: &str, want_topmost: bool) {
        self.votes.insert(source.to_string(), want_topmost);
    }

    pub fn clear(&mut self, source: &str) {
        self.votes.remove(source);
    }

    pub fn should_be_topmost(&self) -> bool {
        self.votes.values().any(|&v| v)
    }

    pub fn sources(&self) -> usize {
        self.votes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_matches_title() {
        let r = BlockRule {
            name: "t".into(),
            title_contains: vec!["PowerPoint".into()],
            class_contains: vec![],
            action: BlockAction::AnnotateOnTop,
            enabled: true,
        };
        assert!(r.matches("报告 - PowerPoint", "OpusApp"));
        assert!(!r.matches("报告 - Word", "OpusApp"));
    }

    #[test]
    fn rule_matches_class_and_disabled() {
        let mut r = BlockRule {
            name: "t".into(),
            title_contains: vec![],
            class_contains: vec!["Whiteboard".into()],
            action: BlockAction::AnnotateOnTop,
            enabled: true,
        };
        assert!(r.matches("x", "WhiteboardClass"));
        r.enabled = false;
        assert!(!r.matches("x", "WhiteboardClass"));
    }

    #[test]
    fn resolve_first_match_wins() {
        let rules = default_rules();
        let action = resolve_action(&rules, "幻灯片放映", "some_class");
        assert_eq!(action, Some(BlockAction::AnnotateOnTop));
        assert_eq!(resolve_action(&rules, "记事本", "Notepad"), None);
    }

    #[test]
    fn topmost_vote_or_semantics() {
        let mut v = TopmostVote::default();
        assert!(!v.should_be_topmost());
        v.set("hotkey", true);
        v.set("blocker", false);
        assert!(v.should_be_topmost());
        v.clear("hotkey");
        assert!(!v.should_be_topmost());
        assert_eq!(v.sources(), 1);
    }
}
