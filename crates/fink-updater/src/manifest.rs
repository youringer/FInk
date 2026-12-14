//! 更新清单数据结构
//! 与 LumenView 的 updates/manifest.json 风格一致，便于复用发布流程。

use serde::{Deserialize, Serialize};

/// 更新通道
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateChannel {
    Stable,
    Preview,
    Beta,
    Nightly,
}

impl UpdateChannel {
    pub fn as_str(&self) -> &'static str {
        match self {
            UpdateChannel::Stable => "stable",
            UpdateChannel::Preview => "preview",
            UpdateChannel::Beta => "beta",
            UpdateChannel::Nightly => "nightly",
        }
    }
}

/// 一个可下载的版本发布
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateRelease {
    /// 版本号，如 "1.1.0"
    pub version: String,
    /// 通道
    pub channel: UpdateChannel,
    /// GitHub Release 的 tag（如 "v1.1.0"）。为空时回退为 version
    #[serde(default)]
    pub tag: String,
    /// 发布资源文件名（由 mirror + asset_base + tag 拼成完整地址）
    pub asset: String,
    /// 文件 SHA-256（小写十六进制）
    pub sha256: String,
    /// 字节大小
    pub size: u64,
    /// 更新说明
    #[serde(default)]
    pub notes: String,
    /// 发布日期
    #[serde(default)]
    pub published_at: String,
}

/// 更新清单：包含当前最新版本与各通道
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub latest: String,
    #[serde(default)]
    pub releases: Vec<UpdateRelease>,
}

impl UpdateManifest {
    /// 找出指定通道的最新发布
    pub fn release_for(&self, channel: UpdateChannel) -> Option<&UpdateRelease> {
        self.releases
            .iter()
            .filter(|r| r.channel == channel)
            .max_by(|a, b| semver::Version::parse(&a.version).ok()
                .cmp(&semver::Version::parse(&b.version).ok()))
    }

    pub fn parse(json: &str) -> anyhow::Result<Self> {
        Ok(serde_json::from_str(json)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> UpdateManifest {
        UpdateManifest {
            latest: "1.1.0".into(),
            releases: vec![
                UpdateRelease {
                    version: "1.1.0".into(),
                    tag: "v1.1.0".into(),
                    channel: UpdateChannel::Stable,
                    asset: "fink-1.1.0-x64.zip".into(),
                    sha256: "abc".into(),
                    size: 100,
                    notes: String::new(),
                    published_at: String::new(),
                },
                UpdateRelease {
                    version: "1.1.0".into(),
                    tag: "v1.1.0".into(),
                    channel: UpdateChannel::Stable,
                    asset: "fink-1.1.0-x64.zip".into(),
                    sha256: "def".into(),
                    size: 200,
                    notes: "新功能".into(),
                    published_at: "2026-12-13".into(),
                },
                UpdateRelease {
                    version: "1.1.0-beta".into(),
                    tag: "v1.1.0-beta".into(),
                    channel: UpdateChannel::Beta,
                    asset: "fink-1.1.0-beta.zip".into(),
                    sha256: "ghi".into(),
                    size: 300,
                    notes: String::new(),
                    published_at: String::new(),
                },
            ],
        }
    }

    #[test]
    fn picks_latest_stable() {
        let m = manifest();
        let r = m.release_for(UpdateChannel::Stable).unwrap();
        assert_eq!(r.version, "1.1.0");
    }

    #[test]
    fn channel_as_str() {
        assert_eq!(UpdateChannel::Beta.as_str(), "beta");
    }
}
