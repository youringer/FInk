//! 墨迹存盘与回放
//! 格式：FInk 自有 JSON 结构，带时间戳，支持逐笔回放。

use anyhow::Result;
use fink_ink::Stroke;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// 一个场景页（白板页 / PPT 某一页）
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Page {
    pub index: usize,
    /// 若为 PPT 联动页，记录幻灯片标识
    pub slide_key: Option<String>,
    pub strokes: Vec<Stroke>,
}

impl Page {
    pub fn new(index: usize) -> Self {
        Self { index, slide_key: None, strokes: Vec::new() }
    }
}

/// 一份完整墨迹文档
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InkDocument {
    pub format: String,
    pub version: u32,
    pub pages: Vec<Page>,
}

impl InkDocument {
    pub const FORMAT: &'static str = "FInkInk";
    pub const VERSION: u32 = 1;

    pub fn new() -> Self {
        Self { format: Self::FORMAT.to_string(), version: Self::VERSION, pages: vec![Page::new(0)] }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json)?;
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Self> {
        let json = fs::read_to_string(path)?;
        let doc: Self = serde_json::from_str(&json)?;
        if doc.format != Self::FORMAT {
            anyhow::bail!("不是 FInk 墨迹文件");
        }
        Ok(doc)
    }

    /// 将文档序列化为字节（用于 WebDAV 上传）
    pub fn save_to_bytes(&self) -> Result<Vec<u8>> {
        let json = serde_json::to_string_pretty(self)?;
        Ok(json.into_bytes())
    }

    /// 从字节反序列化文档（用于 WebDAV 下载）
    pub fn load_from_bytes(bytes: &[u8]) -> Result<Self> {
        let json = std::str::from_utf8(bytes)?;
        let doc: Self = serde_json::from_str(json)?;
        if doc.format != Self::FORMAT {
            anyhow::bail!("不是 FInk 墨迹文件");
        }
        Ok(doc)
    }

    /// 生成回放帧：按笔迹顺序逐步累积，供"墨迹回放"功能使用
    pub fn playback_frames(&self, page_index: usize) -> Vec<Vec<Stroke>> {
        let page = self.pages.get(page_index);
        let mut frames = Vec::new();
        if let Some(page) = page {
            for i in 1..=page.strokes.len() {
                frames.push(page.strokes[..i].to_vec());
            }
        }
        frames
    }
}

impl Default for InkDocument {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fink_ink::{StrokePoint, StrokeStyle};

    fn sample_doc() -> InkDocument {
        let mut doc = InkDocument::new();
        let mut s = Stroke::new(1, StrokeStyle::Pen, 0xff000000, 5.0);
        s.push(StrokePoint::new(1.0, 2.0, 1.0, 0.0, 1));
        s.push(StrokePoint::new(3.0, 4.0, 1.0, 10.0, 2));
        doc.pages[0].strokes.push(s);
        doc
    }

    #[test]
    fn roundtrip_save_load() {
        let dir = std::env::temp_dir().join("fink_storage_test");
        let path = dir.join("test.fink.json");
        sample_doc().save(&path).unwrap();
        let loaded = InkDocument::load(&path).unwrap();
        assert_eq!(loaded.pages[0].strokes.len(), 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn playback_accumulates() {
        let frames = sample_doc().playback_frames(0);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].len(), 1);
    }
}
