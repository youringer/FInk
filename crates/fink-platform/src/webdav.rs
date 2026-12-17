//! WebDAV 网络收发客户端（ICC-CE 云存储/WebDAV 对应）
//! 支持：PROPFIND 探测连接、PUT 上传文件、GET 下载文件、MKCOL 创建目录

use anyhow::{bail, Context, Result};
use tracing::{info, warn};
use ureq::Agent;

/// WebDAV 配置
#[derive(Clone, Debug, Default)]
pub struct WebDavConfig {
    pub url: String,           // 例如 https://dav.example.com/remote.php/dav/files/user/
    pub user: String,
    pub password: String,
    pub root: String,          // 根目录，默认 "/"
}

/// WebDAV 客户端
pub struct WebDavClient {
    config: WebDavConfig,
    agent: Agent,
    connected: bool,
}

impl WebDavClient {
    pub fn new(config: WebDavConfig) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(std::time::Duration::from_secs(10))
            .timeout_read(std::time::Duration::from_secs(30))
            .build();
        Self { config, agent, connected: false }
    }

    /// 是否已连接
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// 连接测试：用 PROPFIND 探测根目录
    pub fn connect(&mut self) -> Result<()> {
        let url = normalize_url(&self.config.url);
        let auth = basic_auth_header(&self.config.user, &self.config.password);
        let req = self.agent.request("PROPFIND", &url)
            .set("Depth", "0")
            .set("Content-Type", "application/xml; charset=utf-8")
            .set("Authorization", &auth);

        let res = req.call()
            .with_context(|| format!("WebDAV PROPFIND 失败: {}", url))?;

        let status = res.status();
        if (200..300).contains(&status) || status == 401 {
            // 401 也算"能联通但鉴权失败"，视为连通（上层可提示）
            if status == 401 {
                bail!("WebDAV 鉴权失败：用户名或密码错误");
            }
        } else if status >= 400 {
            bail!("WebDAV 连接失败：HTTP {}", status);
        }

        self.connected = true;
        info!("WebDAV 已连接：{}", url);
        Ok(())
    }

    /// 断开连接（WebDAV 无状态，仅重置标记）
    pub fn disconnect(&mut self) {
        self.connected = false;
        info!("WebDAV 已断开");
    }

    /// 构建完整的 WebDAV 资源 URL
    fn resource_url(&self, path: &str) -> String {
        let base = normalize_url(&self.config.url);
        let p = if path.starts_with('/') { path.to_string() } else { format!("/{}", path) };
        format!("{}{}", base, p)
    }

    /// 上传文件（PUT）
    pub fn upload(&mut self, remote_path: &str, data: &[u8]) -> Result<()> {
        if !self.connected {
            bail!("WebDAV 未连接，请先连接");
        }
        let url = self.resource_url(remote_path);
        let auth = basic_auth_header(&self.config.user, &self.config.password);
        let res = self.agent.put(&url)
            .set("Content-Type", "application/octet-stream")
            .set("Authorization", &auth)
            .send_bytes(data)
            .with_context(|| format!("WebDAV PUT 失败: {}", url))?;

        let status = res.status();
        if (200..300).contains(&status) || status == 201 || status == 204 {
            info!("WebDAV 上传成功：{} -> {} ({} bytes)", remote_path, url, data.len());
            Ok(())
        } else {
            bail!("WebDAV 上传失败：HTTP {} {}", status, url);
        }
    }

    /// 下载文件（GET）
    pub fn download(&mut self, remote_path: &str) -> Result<Vec<u8>> {
        if !self.connected {
            bail!("WebDAV 未连接，请先连接");
        }
        let url = self.resource_url(remote_path);
        let auth = basic_auth_header(&self.config.user, &self.config.password);
        let res = self.agent.get(&url)
            .set("Content-Type", "application/octet-stream")
            .set("Authorization", &auth)
            .call()
            .with_context(|| format!("WebDAV GET 失败: {}", url))?;

        let status = res.status();
        if (200..300).contains(&status) {
            let mut body = res.into_reader();
            let mut buf = Vec::new();
            let mut tmp = [0u8; 8192];
            let mut total: u64 = 0;
            loop {
                let n = std::io::Read::read(&mut body, &mut tmp)
                    .with_context(|| format!("WebDAV 读取响应体失败: {}", url))?;
                if n == 0 {
                    break;
                }
                total += n as u64;
                if total > 50 * 1024 * 1024 {
                    bail!("WebDAV 文件过大：超过 50MB");
                }
                buf.extend_from_slice(&tmp[..n]);
            }
            info!("WebDAV 下载成功：{} ({} bytes)", remote_path, buf.len());
            Ok(buf)
        } else if status == 404 {
            bail!("WebDAV 文件不存在：{}", remote_path);
        } else {
            bail!("WebDAV 下载失败：HTTP {} {}", status, url);
        }
    }

    /// 创建目录（MKCOL）
    pub fn mkdir(&mut self, remote_path: &str) -> Result<()> {
        if !self.connected {
            bail!("WebDAV 未连接，请先连接");
        }
        let url = self.resource_url(remote_path);
        let auth = basic_auth_header(&self.config.user, &self.config.password);
        let res = self.agent.request("MKCOL", &url)
            .set("Content-Type", "application/xml; charset=utf-8")
            .set("Authorization", &auth)
            .call()
            .with_context(|| format!("WebDAV MKCOL 失败: {}", url))?;

        let status = res.status();
        if (200..300).contains(&status) || status == 201 || status == 405 {
            // 405 可能表示目录已存在，视为成功
            info!("WebDAV 目录就绪：{}", remote_path);
            Ok(())
        } else {
            bail!("WebDAV 创建目录失败：HTTP {} {}", status, url);
        }
    }
}

/// 规范化 WebDAV URL，确保以 / 结尾
fn normalize_url(url: &str) -> String {
    let trimmed = url.trim_end_matches('/');
    if trimmed.is_empty() {
        String::new()
    } else {
        format!("{}/", trimmed)
    }
}

/// 构造 Basic 认证 header 值（手动 base64，避免引入额外依赖）
fn basic_auth_header(user: &str, password: &str) -> String {
    let creds = format!("{}:{}", user, password);
    let encoded = base64_encode(creds.as_bytes());
    format!("Basic {}", encoded)
}

/// 简易 base64 编码（RFC 4648，无换行）
fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);
        let triple = (b0 as u32) << 16 | (b1 as u32) << 8 | (b2 as u32);
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_url() {
        assert_eq!(normalize_url("https://dav.example.com/"), "https://dav.example.com/");
        assert_eq!(normalize_url("https://dav.example.com"), "https://dav.example.com/");
        assert_eq!(normalize_url("https://dav.example.com/path/"), "https://dav.example.com/path/");
    }
}
