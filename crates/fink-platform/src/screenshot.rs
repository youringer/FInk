//! 屏幕截图（Win32 GDI，无第三方依赖）
//!
//! 抓取主屏客户区，输出 32bpp BGRA 像素；另提供 BMP 文件保存。
//! 教学工具"截图"按钮调用 capture_screen 后即可叠加/保存。

use anyhow::{anyhow, Result};
use std::fs::File;
use std::io::Write;
use std::path::Path;
use winapi::shared::windef::{HBITMAP, HDC, HWND};
use winapi::um::wingdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject,
    GetDIBits, SelectObject, CAPTUREBLT, DIB_RGB_COLORS, SRCCOPY,
};
use winapi::um::winuser::{
    GetDC, GetSystemMetrics, ReleaseDC, SM_CXSCREEN, SM_CYSCREEN,
};

use winapi::shared::minwindef::DWORD;
use winapi::um::wingdi::{BITMAPINFO, BITMAPINFOHEADER, BI_RGB};

/// 截图结果：宽、高、32bpp BGRA 像素（自下而上行序，与 DIB 一致）
pub struct CapturedImage {
    pub width: u32,
    pub height: u32,
    /// 每像素 4 字节，按 B,G,R,A 排列
    pub bgra: Vec<u8>,
}

/// 抓取主屏
pub fn capture_screen() -> Result<CapturedImage> {
    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    capture_region(0, 0, width as u32, height as u32)
}

/// 抓取指定屏幕矩形区域（Win32 GDI，无第三方依赖）
pub fn capture_region(x: i32, y: i32, width: u32, height: u32) -> Result<CapturedImage> {
    if width == 0 || height == 0 {
        return Err(anyhow!("区域尺寸非法"));
    }
    unsafe {
        let screen_dc: HDC = GetDC(std::ptr::null_mut() as HWND);
        if screen_dc.is_null() {
            return Err(anyhow!("GetDC 失败"));
        }
        let mem_dc: HDC = CreateCompatibleDC(screen_dc);
        let bitmap: HBITMAP = CreateCompatibleBitmap(screen_dc, width as i32, height as i32);
        if mem_dc.is_null() || bitmap.is_null() {
            if !mem_dc.is_null() { DeleteDC(mem_dc); }
            if !bitmap.is_null() { DeleteObject(bitmap as _); }
            ReleaseDC(std::ptr::null_mut() as HWND, screen_dc);
            return Err(anyhow!("创建兼容 DC/位图失败"));
        }
        let old = SelectObject(mem_dc, bitmap as _);
        let blt = BitBlt(mem_dc, 0, 0, width as i32, height as i32, screen_dc, x, y, SRCCOPY | CAPTUREBLT);

        let w = width as usize;
        let h = height as usize;
        let mut bgra = vec![0u8; w * h * 4];
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as DWORD,
            biWidth: width as i32,
            biHeight: height as i32,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        let got = GetDIBits(
            mem_dc,
            bitmap,
            0,
            height,
            bgra.as_mut_ptr() as *mut _,
            &mut bi,
            DIB_RGB_COLORS,
        );

        SelectObject(mem_dc, old);
        DeleteObject(bitmap as _);
        DeleteDC(mem_dc);
        ReleaseDC(std::ptr::null_mut() as HWND, screen_dc);

        if blt == 0 || got == 0 {
            return Err(anyhow!("截图 BitBlt/GetDIBits 失败"));
        }
        Ok(CapturedImage { width, height: h as u32, bgra })
    }
}

/// 把 BGRA 像素保存为 BMP 文件（32bpp，自下而上）
pub fn save_bmp(image: &CapturedImage, path: &Path) -> Result<()> {
    use winapi::um::wingdi::{BITMAPFILEHEADER, BITMAPINFOHEADER, BI_RGB};

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let row_bytes = (image.width as usize) * 4;
    let pixel_bytes = row_bytes * (image.height as usize);
    let info_size = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    let file_size = std::mem::size_of::<BITMAPFILEHEADER>() as u32 + info_size + pixel_bytes as u32;

    let mut file = File::create(path)?;
    // BITMAPFILEHEADER: 'BM' + size + reserved + offset
    let mut fh = [0u8; 14];
    fh[0] = b'B';
    fh[1] = b'M';
    fh[2..6].copy_from_slice(&file_size.to_le_bytes());
    fh[10..14].copy_from_slice(&(14u32 + info_size).to_le_bytes());
    file.write_all(&fh)?;

    let ih = BITMAPINFOHEADER {
        biSize: info_size,
        biWidth: image.width as i32,
        biHeight: image.height as i32,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        biSizeImage: pixel_bytes as u32,
        biXPelsPerMeter: 0,
        biYPelsPerMeter: 0,
        biClrUsed: 0,
        biClrImportant: 0,
    };
    let ih_bytes = unsafe {
        std::slice::from_raw_parts(&ih as *const BITMAPINFOHEADER as *const u8, info_size as usize)
    };
    file.write_all(ih_bytes)?;
    file.write_all(&image.bgra)?;
    Ok(())
}

/// 生成带时间戳的截图文件名（E 盘，避免占用 C 盘）
pub fn screenshot_path(dir: &str, prefix: &str) -> std::path::PathBuf {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Path::new(dir).join(format!("{}-{}.bmp", prefix, secs))
}
