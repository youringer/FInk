//! ICC-CE `MW_Screenshot.cs` 端口：屏幕截图与墨迹伴随保存。
//!
//! 对应 ICC-CE MainWindow 中的 CaptureAndEnqueueScreenshotSave / CaptureScreenshotToBitmap /
//! SaveScreenShotToDesktop / SaveAreaScreenShotToDesktop / CaptureScreenshotCompanion 等。

use crate::canvas_view::CanvasView;
use std::path::PathBuf;
use fink_platform::screenshot::{capture_screen, capture_region, CapturedImage, save_bmp};

/// 截图保存模式
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenshotSaveFormat {
    /// UInk 格式（整文档）
    UInk,
    /// ISF 格式（单页墨迹）
    ISF,
}

/// 截图服务状态（挂载到 CanvasView，随主窗口生命周期）
pub struct ScreenshotService {
    /// 是否保存截图到日期文件夹
    pub save_in_date_folders: bool,
    /// 自定义保存位置
    pub custom_location: Option<PathBuf>,
    /// 自动保存截图时顺带保存墨迹
    pub auto_save_strokes: bool,
    /// 截图保存格式
    pub save_format: ScreenshotSaveFormat,
    /// 是否使用自定义文件名
    pub use_custom_filename: bool,
    /// 自定义文件名模板
    pub custom_filename_template: Option<String>,
    /// 是否复制截图到剪贴板
    pub copy_to_clipboard: bool,
    /// 截图保存默认目录
    pub default_folder: PathBuf,
}

/// 对应 ICC-CE InitializeScreenshotService：初始化截图服务
pub fn init(view: &mut CanvasView) {
    view.screenshot_service = Some(ScreenshotService::default());
}

impl Default for ScreenshotService {
    fn default() -> Self {
        Self {
            save_in_date_folders: false,
            custom_location: None,
            auto_save_strokes: false,
            save_format: ScreenshotSaveFormat::ISF,
            use_custom_filename: false,
            custom_filename_template: None,
            copy_to_clipboard: false,
            default_folder: PathBuf::from("."),
        }
    }
}

impl ScreenshotService {
    /// 对应 ICC-CE GetScreenshotSaveDirectory：获取截图保存目录
    pub fn save_directory(&self) -> PathBuf {
        if let Some(loc) = &self.custom_location {
            if !loc.as_os_str().is_empty() {
                return loc.clone();
            }
        }
        self.default_folder.clone()
    }

    /// 对应 ICC-CE CaptureAndEnqueueScreenshotSave：捕获并保存截图
    pub fn capture_and_save(&mut self, file_name: Option<&str>, hide_notification: bool) -> Option<PathBuf> {
        let save_path = self.save_directory();
        let file_stem: String = file_name.map(|s| s.to_string()).unwrap_or_else(|| {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            format!("screenshot_{}", now)
        });

        let path = save_path.join(format!("{}.bmp", file_stem));

        // 捕获全屏
        match capture_screen() {
            Ok(img) => {
                if let Err(e) = save_bmp(&img, &path) {
                    tracing::error!("保存截图失败: {}", e);
                    return None;
                }
                if !hide_notification {
                    tracing::info!("截图已保存: {}", path.display());
                }
                Some(path)
            }
            Err(e) => {
                tracing::error!("捕获截图失败: {}", e);
                None
            }
        }
    }

    /// 对应 ICC-CE CaptureScreenshotCompanion：截图伴随保存当前墨迹
    pub fn capture_strokes_companion(&self, stroke_count: usize, page_index: usize) -> Option<PathBuf> {
        if !self.auto_save_strokes || stroke_count == 0 {
            return None;
        }

        let base_path = self.default_folder.join("Auto Saved - BlackBoard Strokes");
        let stem = format!("{:04}-{:02}-{:02} Page-{} StrokesCount-{}",
            2026, 1, 1, page_index, stroke_count);

        let ext = match self.save_format {
            ScreenshotSaveFormat::UInk => ".uink",
            ScreenshotSaveFormat::ISF => ".icstk",
        };

        Some(base_path.join(format!("{}{}", stem, ext)))
    }

    /// 对应 ICC-CE SaveScreenShotToDesktop：保存截图到桌面
    pub fn save_to_desktop(&mut self) -> Option<PathBuf> {
        self.capture_and_save(None, false)
    }

    /// 对应 ICC-CE SaveAreaScreenShotToDesktop：区域截图
    pub fn save_area(&mut self, x: i32, y: i32, width: u32, height: u32) -> Option<PathBuf> {
        match capture_region(x, y, width, height) {
            Ok(img) => {
                let path = self.save_directory().join("area_screenshot.bmp");
                save_bmp(&img, &path).ok().map(|_| path)
            }
            Err(e) => {
                tracing::error!("区域截图失败: {}", e);
                None
            }
        }
    }
}
