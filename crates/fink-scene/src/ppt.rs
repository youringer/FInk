//! PPT 联动抽象层
//!
//! 三种联动架构统一到 PptController trait：
//! - Com：Office Interop 风格 COM
//! - Rot：Running Object Table 连接（COM 注册损坏时仍可连接）
//! - Agent：独立进程代理
//!
//! 本模块先定义接口与状态机；具体 Win32/COM 实现在 fink-platform 后续补齐。

use anyhow::Result;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PptBackend {
    Com,
    Rot,
    Agent,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SlideInfo {
    pub index: usize,
    pub total: usize,
    /// 当前幻灯片唯一标识，用于墨迹跟随保存
    pub key: String,
}

/// PPT 控制器抽象。墨迹按 slide key 存盘，翻页自动切换。
pub trait PptController {
    fn backend(&self) -> PptBackend;
    /// 探测当前是否有正在放映的幻灯片
    fn detect(&self) -> Result<bool>;
    /// 当前幻灯片信息
    fn current_slide(&self) -> Result<SlideInfo>;
    /// 翻页（delta 为 +1/-1）
    fn navigate(&self, delta: i32) -> Result<()>;
}

/// 联动状态机：检测放映 → 绑定页 → 跟随墨迹
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkState {
    Idle,
    Detecting,
    Linked(SlideInfo),
    Lost,
}

pub struct PptLink<C: PptController> {
    controller: C,
    state: LinkState,
}

impl<C: PptController> PptLink<C> {
    pub fn new(controller: C) -> Self {
        Self { controller, state: LinkState::Idle }
    }

    pub fn state(&self) -> &LinkState {
        &self.state
    }

    /// 当前幻灯片索引（0-based，未连接时返回 0）
    pub fn current_index(&self) -> usize {
        match &self.state {
            LinkState::Linked(info) => info.index,
            _ => 0,
        }
    }

    /// 刷新一次联动状态，应在主循环低频调用
    pub fn poll(&mut self) -> Result<()> {
        match self.controller.detect() {
            Ok(true) => {
                let info = self.controller.current_slide()?;
                self.state = LinkState::Linked(info);
            }
            Ok(false) => {
                // 之前连过再断开记为 Lost，从未连上则保持 Idle
                let was_linked = matches!(self.state, LinkState::Linked(_));
                self.state = if was_linked { LinkState::Lost } else { LinkState::Idle };
            }
            Err(_) => self.state = LinkState::Lost,
        }
        Ok(())
    }

    pub fn next(&mut self) -> Result<()> {
        self.controller.navigate(1)
    }

    pub fn prev(&mut self) -> Result<()> {
        self.controller.navigate(-1)
    }

    /// 跳转到指定幻灯片（delta 为相对当前页的偏移量）
    pub fn navigate(&mut self, delta: i32) -> Result<()> {
        self.controller.navigate(delta)
    }
}

/// 空实现控制器：无 PPT 环境下占位，方便上层无条件编译
pub struct NullController;

impl PptController for NullController {
    fn backend(&self) -> PptBackend {
        PptBackend::Rot
    }
    fn detect(&self) -> Result<bool> {
        Ok(false)
    }
    fn current_slide(&self) -> Result<SlideInfo> {
        Ok(SlideInfo::default())
    }
    fn navigate(&self, _delta: i32) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn null_controller_stays_idle() {
        let mut link = PptLink::new(NullController);
        link.poll().unwrap();
        assert_eq!(link.state(), &LinkState::Idle);
    }
}
