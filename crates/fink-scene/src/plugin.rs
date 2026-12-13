//! 插件 SDK 与联动框架（纯逻辑，可单测）
//!
//! 定义 FInk 自有插件接口：插件通过 manifest 声明能力，宿主按权限派发事件。
//! 联动适配器统一到 LinkAction 枚举，覆盖 ClassIsland / NamePicker / WebDAV / PPT Agent。

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 插件能力声明
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Capability {
    /// 接收笔迹事件
    InkEvents,
    /// 提供点名数据
    NameList,
    /// 读写文档同步
    StorageSync,
    /// 控制幻灯片
    SlideControl,
    /// 自定义工具按钮
    ToolButton,
}

/// 插件清单
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub capabilities: Vec<Capability>,
}

/// 插件宿主事件（派发给插件）
#[derive(Clone, Debug)]
pub enum HostEvent {
    InkCommitted { stroke_id: u64 },
    PageChanged { page: usize },
    SlideChanged { key: String },
    TimerFinished,
    Shutdown,
}

/// 插件接口。第三方实现此 trait 并注册到 PluginHost。
pub trait Plugin: Send {
    fn manifest(&self) -> &PluginManifest;
    /// 宿主派发事件，插件返回要执行的联动动作
    fn on_event(&mut self, event: &HostEvent) -> Vec<LinkAction>;
}

/// 联动动作：把外部生态对接统一到这里
#[derive(Clone, Debug, PartialEq)]
pub enum LinkAction {
    /// ClassIsland：组件排序 / 自动化 / classisland:// 点名
    ClassIsland { scheme: String },
    /// NamePicker 点名
    NamePicker { names: Vec<String> },
    /// WebDAV 同步（方法 + 路径 + 可选内容）
    WebDav { method: String, path: String, body: Option<String> },
    /// PPT Agent / VSTO 互通
    PptAgent { command: String },
    /// 无动作
    None,
}

/// 插件注册表：按 id 索引，派发事件并汇总联动动作
#[derive(Default)]
pub struct PluginHost {
    plugins: Vec<Box<dyn Plugin>>,
}

impl PluginHost {
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册插件；同 id 已存在则替换，返回是否发生替换
    pub fn register(&mut self, plugin: Box<dyn Plugin>) -> bool {
        let id = plugin.manifest().id.clone();
        if let Some(pos) = self.plugins.iter().position(|p| p.manifest().id == id) {
            self.plugins[pos] = plugin;
            true
        } else {
            self.plugins.push(plugin);
            false
        }
    }

    pub fn unregister(&mut self, id: &str) -> bool {
        if let Some(pos) = self.plugins.iter().position(|p| p.manifest().id == id) {
            self.plugins.remove(pos);
            true
        } else {
            false
        }
    }

    pub fn len(&self) -> usize {
        self.plugins.len()
    }

    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }

    pub fn ids(&self) -> Vec<String> {
        self.plugins.iter().map(|p| p.manifest().id.clone()).collect()
    }

    /// 派发事件，汇总所有插件返回的联动动作
    pub fn dispatch(&mut self, event: &HostEvent) -> Vec<LinkAction> {
        let mut actions = Vec::new();
        for p in self.plugins.iter_mut() {
            actions.extend(p.on_event(event));
        }
        actions
    }
}

/// 内置示例插件：点名联动。收到 TimerFinished 时给出一份名单。
pub struct NameListPlugin {
    manifest: PluginManifest,
    names: Vec<String>,
}

impl NameListPlugin {
    pub fn new(names: Vec<String>) -> Self {
        Self {
            manifest: PluginManifest {
                id: "builtin.name-list".into(),
                name: "名单联动".into(),
                version: "1.0.0".into(),
                author: "FInk".into(),
                capabilities: vec![Capability::NameList],
            },
            names,
        }
    }
}

impl Plugin for NameListPlugin {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    fn on_event(&mut self, event: &HostEvent) -> Vec<LinkAction> {
        match event {
            HostEvent::TimerFinished => vec![LinkAction::NamePicker { names: self.names.clone() }],
            _ => Vec::new(),
        }
    }
}

/// 联动动作 → classisland:// URL 编码（供外部程序调用）
pub fn encode_classisland_url(action: &str, params: &[(&str, &str)]) -> String {
    let mut s = format!("classisland://{}", action);
    if !params.is_empty() {
        s.push('?');
        let encoded: Vec<String> = params.iter().map(|(k, v)| {
            format!("{}={}", k, url_encode(v))
        }).collect();
        s.push_str(&encoded.join("&"));
    }
    s
}

/// 极简 URL 编码（仅处理常见保留字符，联动参数够用）
fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// WebDAV 请求构造（纯字符串，不发起网络）
pub fn webdav_request(method: &str, base: &str, path: &str, body: Option<&str>) -> (String, HashMap<String, String>) {
    let url = format!("{}/{}", base.trim_end_matches('/'), path.trim_start_matches('/'));
    let mut headers = HashMap::new();
    headers.insert("User-Agent".into(), "FInk/0.1".into());
    headers.insert("X-FInk-Method".into(), method.to_string());
    if body.is_some() {
        headers.insert("Content-Type".into(), "application/json".into());
    }
    (url, headers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_registers_and_dispatches() {
        let mut host = PluginHost::new();
        assert!(!host.register(Box::new(NameListPlugin::new(vec!["甲".into(), "乙".into()]))));
        assert_eq!(host.len(), 1);
        assert_eq!(host.ids(), vec!["builtin.name-list"]);
        let actions = host.dispatch(&HostEvent::TimerFinished);
        assert_eq!(actions.len(), 1);
        match &actions[0] {
            LinkAction::NamePicker { names } => assert_eq!(names.len(), 2),
            other => panic!("expected name picker, got {:?}", other),
        }
        assert!(host.dispatch(&HostEvent::InkCommitted { stroke_id: 1 }).is_empty());
        assert!(host.unregister("builtin.name-list"));
        assert!(host.is_empty());
    }

    #[test]
    fn replace_plugin_same_id() {
        let mut host = PluginHost::new();
        host.register(Box::new(NameListPlugin::new(vec!["甲".into()])));
        let replaced = host.register(Box::new(NameListPlugin::new(vec!["乙".into()])));
        assert!(replaced);
        assert_eq!(host.len(), 1);
    }

    #[test]
    fn classisland_url_encoding() {
        let url = encode_classisland_url("rollcall", &[("class", "三年二班")]);
        assert!(url.starts_with("classisland://rollcall?class="));
        assert!(url.contains("%E4%B8%89"));
    }

    #[test]
    fn webdav_request_builds_url_and_headers() {
        let (url, headers) = webdav_request("PUT", "https://dav.example.com/", "/fink/doc.json", Some("{}"));
        assert_eq!(url, "https://dav.example.com/fink/doc.json");
        assert_eq!(headers.get("Content-Type").unwrap(), "application/json");
    }
}
