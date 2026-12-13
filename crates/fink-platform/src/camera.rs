//! 展台输入源抽象
//!
//! 实物展台的可用输入：屏幕区域（已有 GDI 抓屏，可靠）、窗口画面。
//! 摄像头/高拍仪采集依赖额外 SDK 与设备驱动，本层定义统一接口与输入描述，
//! 上层展台状态机（fink-scene::exhibit）据此做缩放/定格/批注坐标映射。

use anyhow::Result;
use crate::screenshot::{capture_screen, CapturedImage};

/// 展台输入源描述
#[derive(Clone, Debug, PartialEq)]
pub enum ExhibitInput {
    /// 全屏画面
    Screen,
    /// 屏幕矩形区域（实物展台：把文档/摄像头窗口区域当画面源）
    ScreenRegion { x: i32, y: i32, w: i32, h: i32 },
    /// 摄像头设备（采集后端需在支持 VFW/MediaFoundation 的环境接入）
    Camera { index: u32, name: String },
}

impl ExhibitInput {
    pub fn label(&self) -> String {
        match self {
            ExhibitInput::Screen => "整个屏幕".into(),
            ExhibitInput::ScreenRegion { w, h, .. } => format!("屏幕区域 {}×{}", w, h),
            ExhibitInput::Camera { index, name } => format!("摄像头 {}: {}", index, name),
        }
    }

    pub fn is_available(&self) -> bool {
        !matches!(self, ExhibitInput::Camera { .. })
    }
}

/// 从输入源抓取一帧。屏幕/区域源直接可用；摄像头源返回提示错误
/// （避免在没有采集后端的环境里产生不可靠行为）。
pub fn grab_frame(input: &ExhibitInput) -> Result<CapturedImage> {
    match input {
        ExhibitInput::Screen => capture_screen(),
        ExhibitInput::ScreenRegion { x, y, w, h } => {
            let full = capture_screen()?;
            crop(&full, *x, *y, *w, *h)
        }
        ExhibitInput::Camera { .. } => {
            anyhow::bail!("摄像头采集需设备 SDK；请改用屏幕区域作为实物展台输入")
        }
    }
}

/// 从已抓取的画面中裁剪矩形区域（BGRA，自下而上 DIB 行序）
pub fn crop(image: &CapturedImage, x: i32, y: i32, w: i32, h: i32) -> Result<CapturedImage> {
    if w <= 0 || h <= 0 {
        anyhow::bail!("裁剪尺寸无效");
    }
    let x0 = x.max(0) as usize;
    let y0 = y.max(0) as usize;
    let x1 = (x + w).min(image.width as i32).max(0) as usize;
    let y1 = (y + h).min(image.height as i32).max(0) as usize;
    if x1 <= x0 || y1 <= y0 {
        anyhow::bail!("裁剪区域超出画面");
    }
    let cw = x1 - x0;
    let ch = y1 - y0;
    let mut bgra = Vec::with_capacity(cw * ch * 4);
    // DIB 自下而上，按目标行从底往上取
    for row in 0..ch {
        let src_y = image.height as usize - 1 - (y0 + ch - 1 - row);
        let start = (src_y * image.width as usize + x0) * 4;
        let end = start + cw * 4;
        bgra.extend_from_slice(&image.bgra[start..end]);
    }
    Ok(CapturedImage { width: cw as u32, height: ch as u32, bgra })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> CapturedImage {
        let mut bgra = Vec::new();
        for y in 0..4 {
            for x in 0..4 {
                bgra.extend_from_slice(&[x as u8, y as u8, 0, 255]);
            }
        }
        CapturedImage { width: 4, height: 4, bgra }
    }

    #[test]
    fn input_labels() {
        assert_eq!(ExhibitInput::Screen.label(), "整个屏幕");
        assert!(ExhibitInput::ScreenRegion { x: 0, y: 0, w: 100, h: 80 }.is_available());
        assert!(!ExhibitInput::Camera { index: 0, name: "cam".into() }.is_available());
    }

    #[test]
    fn crop_region() {
        let out = crop(&sample(), 1, 1, 2, 2).unwrap();
        assert_eq!((out.width, out.height), (2, 2));
        assert_eq!(out.bgra.len(), 2 * 2 * 4);
    }

    #[test]
    fn crop_out_of_range_fails() {
        assert!(crop(&sample(), 10, 10, 2, 2).is_err());
        assert!(crop(&sample(), 0, 0, 0, 2).is_err());
    }
}
