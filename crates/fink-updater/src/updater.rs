//! 更新器主逻辑：检查 → 选源 → 下载 → 校验 → 返回安装包

use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};
use sha2::{Digest, Sha256};
use tracing::info;

use crate::manifest::{UpdateChannel, UpdateManifest, UpdateRelease};
use crate::mirror::MirrorPool;

/// 更新检查结果
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateCheck {
    /// 已是最新
    UpToDate,
    /// 有新版本
    Available(UpdateRelease),
}

/// 更新流程状态（供 UI 展示进度）
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    Downloading { mirror: String, percent: u8 },
    Verifying,
    Ready { path: PathBuf, version: String },
    Failed(String),
}

/// 更新器配置
#[derive(Clone, Debug)]
pub struct UpdaterConfig {
    /// 清单文件原始 URL（会被各加速源包装）
    pub manifest_url: String,
    /// 各资源的基础 URL 前缀（拼 asset 得到原始下载地址）
    pub asset_base: String,
    /// 当前通道
    pub channel: UpdateChannel,
    /// 下载缓存目录
    pub cache_dir: PathBuf,
}

impl Default for UpdaterConfig {
    fn default() -> Self {
        Self {
            manifest_url: "https://raw.githubusercontent.com/youringer/FInk/main/updates/manifest.json".into(),
            asset_base: "https://github.com/youringer/FInk/releases/download".into(),
            channel: UpdateChannel::Stable,
            cache_dir: PathBuf::from("E:/FInk/updates/cache"),
        }
    }
}

pub struct Updater {
    config: UpdaterConfig,
    pool: MirrorPool,
    status: UpdateStatus,
    /// 上一次成功下载实际使用的加速源
    last_mirror: Option<String>,
}

impl Updater {
    pub fn new(config: UpdaterConfig) -> Self {
        Self {
            config,
            pool: MirrorPool::default_pool(),
            status: UpdateStatus::Idle,
            last_mirror: None,
        }
    }

    pub fn with_pool(config: UpdaterConfig, pool: MirrorPool) -> Self {
        Self { config, pool, status: UpdateStatus::Idle, last_mirror: None }
    }

    pub fn status(&self) -> &UpdateStatus {
        &self.status
    }

    pub fn last_mirror(&self) -> Option<&str> {
        self.last_mirror.as_deref()
    }

    /// 探测加速源，按延迟排序
    pub fn probe_mirrors(&mut self) {
        self.pool.probe_and_sort(&self.config.manifest_url);
    }

    /// 拉取并解析更新清单
    pub fn fetch_manifest(&self) -> Result<UpdateManifest> {
        let (_, bytes) = self.pool.download(&self.config.manifest_url)?;
        let json = String::from_utf8(bytes)?;
        UpdateManifest::parse(&json)
    }

    /// 检查是否有新版本（对比本地版本与该通道最新版本）
    pub fn check(&mut self, local_version: &str) -> Result<UpdateCheck> {
        self.status = UpdateStatus::Checking;
        let manifest = self.fetch_manifest()?;
        let Some(release) = manifest.release_for(self.config.channel) else {
            self.status = UpdateStatus::Idle;
            return Ok(UpdateCheck::UpToDate);
        };

        let local = semver::Version::parse(local_version).unwrap_or(semver::Version::new(0, 0, 0));
        let remote = semver::Version::parse(&release.version)
            .unwrap_or(semver::Version::new(0, 0, 0));

        if remote > local {
            self.status = UpdateStatus::Idle;
            Ok(UpdateCheck::Available(release.clone()))
        } else {
            self.status = UpdateStatus::Idle;
            Ok(UpdateCheck::UpToDate)
        }
    }

    /// 下载指定发布并返回本地缓存路径（校验 SHA-256）
    pub fn download(&mut self, release: &UpdateRelease) -> Result<PathBuf> {
        // tag 缺省时回退为版本号；asset 为发布资源文件名
        let tag = if release.tag.is_empty() { &release.version } else { &release.tag };
        let raw_url = format!(
            "{}/{}/{}",
            self.config.asset_base.trim_end_matches('/'),
            tag,
            release.asset
        );

        self.status = UpdateStatus::Downloading {
            mirror: "selecting".into(),
            percent: 0,
        };
        let (mirror_name, bytes) = self.pool.download(&raw_url)?;
        self.last_mirror = Some(mirror_name.to_string());
        tracing::info!("更新包来自加速源: {}", mirror_name);

        self.status = UpdateStatus::Verifying;
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let actual = hex::encode(hasher.finalize());
        if !release.sha256.is_empty() && actual != release.sha256.to_lowercase() {
            self.status = UpdateStatus::Failed("SHA-256 校验失败".into());
            return Err(anyhow!(
                "SHA-256 校验失败: 期望 {}，实际 {}",
                release.sha256,
                actual
            ));
        }
        info!("更新包校验通过: {}", release.version);

        std::fs::create_dir_all(&self.config.cache_dir)?;
        let path = self.config.cache_dir.join(&release.asset);
        std::fs::write(&path, &bytes)?;
        self.status = UpdateStatus::Ready {
            path: path.clone(),
            version: release.version.clone(),
        };
        Ok(path)
    }

    /// 校验任意文件的 SHA-256（供测试与外部调用）
    pub fn verify_file(path: &Path, expected: &str) -> Result<bool> {
        let bytes = std::fs::read(path)?;
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        Ok(hex::encode(hasher.finalize()) == expected.to_lowercase())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_initial_idle() {
        let u = Updater::new(UpdaterConfig::default());
        assert_eq!(u.status(), &UpdateStatus::Idle);
    }

    #[test]
    fn verify_file_matches() {
        let dir = std::env::temp_dir().join("fink_updater_test");
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.bin");
        std::fs::write(&f, b"hello").unwrap();
        // sha256("hello") = 2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824
        assert!(Updater::verify_file(
            &f,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        )
        .unwrap());
        let _ = std::fs::remove_dir_all(dir);
    }
}
