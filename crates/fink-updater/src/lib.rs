//! fink-updater —— 枫墨自更新系统
//!
//! 设计目标：加速源优先、多线路回退、校验完整、静默可控。
//! - 清单（manifest）描述版本/通道/下载地址/SHA-256
//! - 加速源池：自有 CDN > v4.gh-proxy.org > gh-proxy.org > GitHub 直连
//! - 下载后校验 SHA-256，避免加速源返回错误内容

pub mod manifest;
pub mod mirror;
pub mod updater;

pub use manifest::{UpdateChannel, UpdateManifest, UpdateRelease};
pub use mirror::{Mirror, MirrorPool};
pub use updater::{UpdateCheck, UpdateStatus, Updater, UpdaterConfig};
