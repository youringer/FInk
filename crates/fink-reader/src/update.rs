//! 枫阅桌面端：追更更新检查
//!
//! 调用本地 8091 端口 /api/update 接口，检查是否有新版本 IPA。

use std::time::SystemTime;

use serde::Deserialize;

/// 更新检查器
pub struct UpdateChecker {
    pub checked: bool,
    pub result: Option<UpdateResult>,
}

#[derive(Clone, Debug)]
pub struct UpdateResult {
    pub current: String,
    pub new_version: Option<String>,
    pub msg: String,
    pub ipa_url: String,
    pub has_update: bool,
}

#[derive(Deserialize)]
struct UpdateResp {
    current: String,
    new_version: Option<String>,
    msg: String,
    ipa_url: String,
}

impl UpdateChecker {
    pub fn new() -> Self {
        Self { checked: false, result: None }
    }

    /// 执行检查（同步阻塞，适合在后台线程调用）
    pub fn check(&mut self) -> UpdateResult {
        let url = "http://127.0.0.1:8091/api/update";
        let result = match ureq::get(url).call() {
            Ok(resp) => {
                let body = resp.into_string().unwrap_or_default();
                match serde_json::from_str::<UpdateResp>(&body) {
                    Ok(v) => {
                        let has_update = v.new_version.as_ref().map(|n| n != &v.current).unwrap_or(false);
                        UpdateResult {
                            current: v.current,
                            new_version: v.new_version,
                            msg: v.msg,
                            ipa_url: v.ipa_url,
                            has_update,
                        }
                    }
                    Err(e) => UpdateResult {
                        current: String::new(),
                        new_version: None,
                        msg: format!("解析失败：{}", e),
                        ipa_url: String::new(),
                        has_update: false,
                    },
                }
            }
            Err(e) => UpdateResult {
                current: String::new(),
                new_version: None,
                msg: format!("检查失败：{}", e),
                ipa_url: String::new(),
                has_update: false,
            },
        };
        self.checked = true;
        self.result = Some(result.clone());
        result
    }

    pub fn now_ms() -> u64 {
        SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
}

impl Default for UpdateChecker {
    fn default() -> Self {
        Self::new()
    }
}
