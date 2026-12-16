//! 枫阅桌面端：书籍模型与网络（复用枫阅网页 API）

use serde::{Deserialize, Serialize};

/// 书籍摘要（搜索/推荐/书架列表项）
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Book {
    pub book_id: String,
    pub book_name: String,
    pub author: String,
    pub word_number: String,
    pub cover: Option<String>,
    pub score: Option<String>,
    pub category: Option<String>,
    pub status: Option<String>,
}

/// 章节
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Chapter {
    pub item_id: String,
    pub title: String,
    pub content: String,
}

/// 阅读进度（持久化到本地 JSON）
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Progress {
    pub book_id: String,
    pub item_id: String,
    pub title: String,
    pub updated_at: u64,
}

/// 阅读设置（持久化）
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReaderSettings {
    pub font_size: f32,
    pub line_spacing: f32,
    pub theme_os: String,   // "win7" | "win10"
    pub theme_mode: String, // "normal" | "night" | "powersave"
    pub osc: bool,          // 任务栏小窗开启
    pub osc_text: String,   // 任务栏显示的小说文字
    pub topmost: bool,      // UIA 置顶
}

impl Default for ReaderSettings {
    fn default() -> Self {
        Self {
            font_size: 17.0,
            line_spacing: 2.0,
            theme_os: "win10".into(),
            theme_mode: "normal".into(),
            osc: false,
            osc_text: String::new(),
            topmost: true,
        }
    }
}

/// 网络请求结果
#[derive(Debug)]
pub enum NetResult<T> {
    Ok(T),
    Err(String),
}

/// 简单 HTTP GET，返回 JSON 反序列化
pub fn http_get_json<T: serde::de::DeserializeOwned>(url: &str) -> NetResult<T> {
    let req = ureq::get(url);
    match req.call() {
        Ok(resp) => {
            let body: String = match resp.into_string() {
                Ok(s) => s,
                Err(e) => return NetResult::Err(format!("读取响应失败: {}", e)),
            };
            match serde_json::from_str(&body) {
                Ok(v) => NetResult::Ok(v),
                Err(e) => NetResult::Err(format!("解析 JSON 失败: {}", e)),
            }
        }
        Err(ureq::Error::Status(code, resp)) => {
            let body = resp.into_string().unwrap_or_default();
            NetResult::Err(format!("HTTP {}\n{}", code, body))
        }
        Err(e) => NetResult::Err(format!("请求失败: {}", e)),
    }
}

/// 搜索小说
pub fn search_books(keyword: &str) -> NetResult<Vec<Book>> {
    let url = format!(
        "http://127.0.0.1:8091/api/v1/search?query={}&offset=0&tab_type=3&count=20",
        urlencoding::encode(keyword)
    );
    #[derive(Deserialize)]
    struct SearchResp {
        data: Vec<serde_json::Value>,
    }
    match http_get_json::<SearchResp>(&url) {
        NetResult::Ok(s) => {
            let mut out = Vec::new();
            for item in s.data {
                let b = item.get("book_data").and_then(|v| v.get(0)).cloned().unwrap_or(item);
                out.push(Book {
                    book_id: b.get("book_id").and_then(|v| v.as_str()).unwrap_or("").into(),
                    book_name: b.get("book_name").and_then(|v| v.as_str()).unwrap_or("未知").into(),
                    author: b.get("author").and_then(|v| v.as_str()).unwrap_or("").into(),
                    word_number: b.get("word_number").and_then(|v| v.as_str()).unwrap_or("").into(),
                    cover: b.get("cover").and_then(|v| v.as_str()).map(|s| s.into()),
                    score: b.get("score").and_then(|v| v.as_str()).map(|s| s.into()),
                    category: b.get("category").and_then(|v| v.as_str()).map(|s| s.into()),
                    status: b.get("status").and_then(|v| v.as_str()).map(|s| s.into()),
                });
            }
            NetResult::Ok(out)
        }
        NetResult::Err(e) => NetResult::Err(e),
    }
}

/// 获取书籍目录
pub fn get_directory(book_id: &str) -> NetResult<Vec<Chapter>> {
    let url = format!("http://127.0.0.1:8091/api/v1/books/{}/directory", book_id);
    #[derive(Deserialize)]
    struct DirResp {
        item_data_list: Vec<serde_json::Value>,
    }
    match http_get_json::<DirResp>(&url) {
        NetResult::Ok(d) => {
            let mut out = Vec::new();
            for it in d.item_data_list {
                out.push(Chapter {
                    item_id: it.get("item_id").and_then(|v| v.as_str()).unwrap_or("").into(),
                    title: it.get("title").and_then(|v| v.as_str()).unwrap_or("未命名").into(),
                    content: String::new(),
                });
            }
            NetResult::Ok(out)
        }
        NetResult::Err(e) => NetResult::Err(e),
    }
}

/// 获取章节正文
pub fn get_chapter(book_id: &str, item_id: &str) -> NetResult<Chapter> {
    let url = format!(
        "http://127.0.0.1:8091/api/v1/chapters/full?book_id={}&item_ids={}",
        urlencoding::encode(book_id),
        urlencoding::encode(item_id)
    );
    #[derive(Deserialize)]
    struct ChapResp {
        item_infos: serde_json::Map<String, serde_json::Value>,
    }
    match http_get_json::<ChapResp>(&url) {
        NetResult::Ok(d) => {
            let info = d.item_infos.get(item_id).cloned().unwrap_or(serde_json::Value::Null);
            NetResult::Ok(Chapter {
                item_id: item_id.into(),
                title: info.get("title").and_then(|v| v.as_str()).unwrap_or("正文").into(),
                content: info.get("content").and_then(|v| v.as_str()).unwrap_or("").into(),
            })
        }
        NetResult::Err(e) => NetResult::Err(e),
    }
}

/// 检查更新（追更）
pub fn check_update() -> NetResult<UpdateInfo> {
    let url = "http://127.0.0.1:8091/api/update";
    match http_get_json::<serde_json::Value>(url) {
        NetResult::Ok(v) => {
            let current = v.get("current").and_then(|x| x.as_str()).unwrap_or("").into();
            let new_version = v.get("new_version").and_then(|x| x.as_str()).map(|s| s.into());
            let msg = v.get("msg").and_then(|x| x.as_str()).unwrap_or("").into();
            let ipa_url = v.get("ipa_url").and_then(|x| x.as_str()).unwrap_or("").into();
            NetResult::Ok(UpdateInfo { current, new_version, msg, ipa_url })
        }
        NetResult::Err(e) => NetResult::Err(e),
    }
}

/// 更新信息
#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub current: String,
    pub new_version: Option<String>,
    pub msg: String,
    pub ipa_url: String,
}
