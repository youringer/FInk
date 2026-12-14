//! 加速源池
//! 同一份发布资源通过多个线路获取，自动选最快、失败自动回退。

use std::time::Instant;

use anyhow::{anyhow, Result};
use tracing::{debug, warn};

/// 一个下载线路。url_template 中的 {URL} 会被替换为原始资源地址。
#[derive(Clone, Debug)]
pub struct Mirror {
    pub name: &'static str,
    pub url_template: &'static str,
    /// 是否可用于探测（自有 CDN 通常最快，直连可能不可用）
    pub probe: bool,
}

impl Mirror {
    /// 把原始 URL 套进加速模板
    pub fn wrap(&self, raw_url: &str) -> String {
        if self.url_template.is_empty() {
            raw_url.to_string()
        } else {
            self.url_template.replace("{URL}", raw_url)
        }
    }
}

/// 默认加速源顺序：优先自有 CDN，再 gh-proxy 系列，最后直连
pub fn default_mirrors() -> Vec<Mirror> {
    vec![
        Mirror {
            name: "fink-cdn",
            url_template: "https://fink.148368.xyz/mirror/{URL}",
            probe: true,
        },
        Mirror {
            name: "v4-gh-proxy",
            url_template: "https://v4.gh-proxy.org/{URL}",
            probe: true,
        },
        Mirror {
            name: "gh-proxy",
            url_template: "https://gh-proxy.org/{URL}",
            probe: true,
        },
        Mirror {
            name: "direct",
            url_template: "",
            probe: false, // 直连在国内常不可用，默认不探测，仅作最后回退
        },
    ]
}

/// 加速源池：探测延迟并排序，下载时逐个尝试
#[derive(Clone, Debug)]
pub struct MirrorPool {
    mirrors: Vec<Mirror>,
    timeout: std::time::Duration,
}

impl MirrorPool {
    pub fn new(mirrors: Vec<Mirror>) -> Self {
        Self {
            mirrors,
            timeout: std::time::Duration::from_secs(8),
        }
    }

    pub fn default_pool() -> Self {
        Self::new(default_mirrors())
    }

    /// 探测各可用线路的连通延迟，按从快到慢排序。
    /// 探测失败（不可达）的线路排到后面但保留，仍可作下载回退。
    pub fn probe_and_sort(&mut self, probe_url: &str) {
        let mut measured: Vec<(Mirror, Option<u128>)> = self
            .mirrors
            .iter()
            .map(|m| {
                if !m.probe {
                    return (m.clone(), None);
                }
                let url = m.wrap(probe_url);
                let start = Instant::now();
                let ok = match ureq::get(&url)
                    .timeout(self.timeout)
                    .call()
                {
                    Ok(resp) => {
                        // 只读头部即放弃，避免下载正文
                        let _ = resp.into_string();
                        true
                    }
                    Err(e) => {
                        debug!("镜像 {} 探测失败: {}", m.name, e);
                        false
                    }
                };
                (m.clone(), if ok { Some(start.elapsed().as_millis()) } else { None })
            })
            .collect();

        measured.sort_by(|a, b| match (a.1, b.1) {
            (Some(x), Some(y)) => x.cmp(&y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        });

        self.mirrors = measured.into_iter().map(|(m, _)| m).collect();
        debug!(
            "加速源排序: {:?}",
            self.mirrors.iter().map(|m| m.name).collect::<Vec<_>>()
        );
    }

    /// 下载原始 URL 对应的资源，逐个线路尝试，返回（实际线路名, 字节）。
    pub fn download(&self, raw_url: &str) -> Result<(&'static str, Vec<u8>)> {
        let mut last_err = None;
        for mirror in &self.mirrors {
            let url = mirror.wrap(raw_url);
            debug!("尝试下载: {} -> {}", mirror.name, url);
            match ureq::get(&url).timeout(self.timeout).call() {
                Ok(resp) => {
                    let mut bytes = Vec::new();
                    match resp.into_reader().read_to_end(&mut bytes) {
                        Ok(_) => {
                            if bytes.is_empty() {
                                warn!("镜像 {} 返回空内容", mirror.name);
                                last_err = Some(anyhow!("镜像 {} 返回空内容", mirror.name));
                                continue;
                            }
                            tracing::info!("下载成功: {} ({} 字节)", mirror.name, bytes.len());
                            return Ok((mirror.name, bytes));
                        }
                        Err(e) => {
                            last_err = Some(anyhow!("读取失败 {}: {}", mirror.name, e));
                        }
                    }
                }
                Err(e) => {
                    warn!("镜像 {} 下载失败: {}", mirror.name, e);
                    last_err = Some(anyhow!("镜像 {}: {}", mirror.name, e));
                }
            }
        }
        Err(last_err.unwrap_or_else(|| anyhow!("无可用加速源")))
    }

    pub fn names(&self) -> Vec<&'static str> {
        self.mirrors.iter().map(|m| m.name).collect()
    }
}

use std::io::Read;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_proxy_url() {
        let m = Mirror {
            name: "v4",
            url_template: "https://v4.gh-proxy.org/{URL}",
            probe: true,
        };
        assert_eq!(
            m.wrap("https://github.com/youringer/FInk/releases/download/v1.0.0/f.zip"),
            "https://v4.gh-proxy.org/https://github.com/youringer/FInk/releases/download/v1.0.0/f.zip"
        );
    }

    #[test]
    fn direct_mirror_no_wrap() {
        let m = Mirror { name: "direct", url_template: "", probe: false };
        assert_eq!(m.wrap("https://example.com/a"), "https://example.com/a");
    }

    #[test]
    fn default_pool_order() {
        let pool = MirrorPool::default_pool();
        let names = pool.names();
        assert_eq!(names[0], "fink-cdn");
        assert!(names.contains(&"v4-gh-proxy"));
        assert!(names.contains(&"direct"));
    }
}
