//! 时间胶囊：墨迹回放帧 → GIF 动画导出（自研最小 GIF89a 编码器，无第三方依赖）
//! MP4/H.264 编码体积与依赖较大，本模块导出 PNG 帧序列 + GIF，
//! MP4 可由外部编码器（ffmpeg）从帧序列合成。

use std::io::{Cursor, Write};

/// 一帧调色板索引图（每字节一个索引，0..=255）
#[derive(Clone, Debug)]
pub struct IndexedFrame {
    pub width: u16,
    pub height: u16,
    /// 长度 = width * height
    pub indices: Vec<u8>,
    /// 帧延迟（1/100 秒）
    pub delay_cs: u16,
}

impl IndexedFrame {
    pub fn new(width: u16, height: u16, indices: Vec<u8>, delay_cs: u16) -> Self {
        Self { width, height, indices, delay_cs }
    }
}

/// LZW 压缩（GIF 变体：最小码长由 min_code_size 决定，含 clear/end 码）
fn lzw_encode(data: &[u8], min_code_size: u8) -> Vec<u8> {
    let clear = 1u16 << min_code_size;
    let end = clear + 1;
    let mut code_size = min_code_size + 1;
    let mut next_code = end + 1;
    let mut dict: std::collections::HashMap<(u16, u8), u16> = std::collections::HashMap::new();

    let mut bitbuf: u32 = 0;
    let mut bitcnt: u32 = 0;
    let mut out: Vec<u8> = Vec::new();

    fn emit(out: &mut Vec<u8>, bitbuf: &mut u32, bitcnt: &mut u32, code: u16, size: u8) {
        *bitbuf |= (code as u32) << *bitcnt;
        *bitcnt += size as u32;
        while *bitcnt >= 8 {
            out.push((*bitbuf & 0xff) as u8);
            *bitbuf >>= 8;
            *bitcnt -= 8;
        }
    }

    emit(&mut out, &mut bitbuf, &mut bitcnt, clear, code_size);
    if data.is_empty() {
        emit(&mut out, &mut bitbuf, &mut bitcnt, end, code_size);
    } else {
        let mut prefix = data[0] as u16;
        for &b in &data[1..] {
            if let Some(&code) = dict.get(&(prefix, b)) {
                prefix = code;
            } else {
                emit(&mut out, &mut bitbuf, &mut bitcnt, prefix, code_size);
                if next_code < 4096 {
                    dict.insert((prefix, b), next_code);
                    next_code += 1;
                    if next_code > (1u16 << code_size) && code_size < 12 {
                        code_size += 1;
                    }
                } else {
                    emit(&mut out, &mut bitbuf, &mut bitcnt, clear, code_size);
                    dict.clear();
                    code_size = min_code_size + 1;
                    next_code = end + 1;
                }
                prefix = b as u16;
            }
        }
        emit(&mut out, &mut bitbuf, &mut bitcnt, prefix, code_size);
        emit(&mut out, &mut bitbuf, &mut bitcnt, end, code_size);
    }
    if bitcnt > 0 {
        out.push((bitbuf & 0xff) as u8);
    }
    out
}

/// 把数据按 255 字节分块，写成 GIF 子块
fn write_subblocks(out: &mut Cursor<Vec<u8>>, data: &[u8]) {
    for chunk in data.chunks(255) {
        out.write_all(&[chunk.len() as u8]).unwrap();
        out.write_all(chunk).unwrap();
    }
    out.write_all(&[0]).unwrap(); // 块终止符
}

/// 导出 GIF89a 动画。palette 为全局调色板（RGB，最多 256 色）。
pub fn encode_gif(frames: &[IndexedFrame], palette: &[(u8, u8, u8)]) -> Result<Vec<u8>, String> {
    if frames.is_empty() {
        return Err("没有帧".into());
    }
    if palette.is_empty() || palette.len() > 256 {
        return Err("调色板须为 1..=256 色".into());
    }
    let w = frames[0].width;
    let h = frames[0].height;
    if w == 0 || h == 0 {
        return Err("帧尺寸无效".into());
    }
    for f in frames {
        if f.width != w || f.height != h {
            return Err("所有帧尺寸须一致".into());
        }
        if f.indices.len() != (w as usize) * (h as usize) {
            return Err("帧索引数据长度不符".into());
        }
        if f.indices.iter().any(|&i| i as usize >= palette.len()) {
            return Err("帧索引超出调色板范围".into());
        }
    }

    let mut out = Cursor::new(Vec::new());
    out.write_all(b"GIF89a").unwrap();

    // 逻辑屏幕描述符
    out.write_all(&w.to_le_bytes()).unwrap();
    out.write_all(&h.to_le_bytes()).unwrap();
    let palette_bits = (palette.len() as f32).log2().ceil() as u8;
    let packed = 0x80 | ((palette_bits - 1) << 4) | (palette_bits - 1);
    out.write_all(&[packed, 0, 0]).unwrap();

    // 全局调色板（补齐到 2^N）
    let table_size = 1usize << palette_bits;
    for i in 0..table_size {
        let (r, g, b) = palette.get(i).copied().unwrap_or((0, 0, 0));
        out.write_all(&[r, g, b]).unwrap();
    }

    // NETSCAPE 循环扩展
    out.write_all(&[0x21, 0xFF, 0x0B]).unwrap();
    out.write_all(b"NETSCAPE2.0").unwrap();
    out.write_all(&[0x03, 0x01, 0x00, 0x00, 0x00]).unwrap();

    for frame in frames {
        // 图形控制扩展（透明 + 延迟）
        out.write_all(&[0x21, 0xF9, 0x04, 0x04]).unwrap();
        out.write_all(&frame.delay_cs.to_le_bytes()).unwrap();
        out.write_all(&[0x00, 0x00]).unwrap();

        // 图像描述符
        out.write_all(&[0x2C]).unwrap();
        out.write_all(&0u16.to_le_bytes()).unwrap(); // left
        out.write_all(&0u16.to_le_bytes()).unwrap(); // top
        out.write_all(&w.to_le_bytes()).unwrap();
        out.write_all(&h.to_le_bytes()).unwrap();
        out.write_all(&[0x00]).unwrap(); // 无局部调色板、非交错

        // LZW 最小码长至少为 2
        let min_code_size = palette_bits.max(2);
        out.write_all(&[min_code_size]).unwrap();
        let compressed = lzw_encode(&frame.indices, min_code_size);
        write_subblocks(&mut out, &compressed);
    }

    out.write_all(&[0x3B]).unwrap(); // trailer
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gif_header_and_structure() {
        let frame = IndexedFrame::new(4, 4, vec![0; 16], 10);
        let gif = encode_gif(&[frame], &[(255, 0, 0), (0, 0, 255)]).unwrap();
        assert_eq!(&gif[0..6], b"GIF89a");
        assert_eq!(*gif.last().unwrap(), 0x3B);
        assert!(gif.windows(11).any(|w| w == b"NETSCAPE2.0"));
    }

    #[test]
    fn multiframe_gif() {
        let a = IndexedFrame::new(2, 2, vec![0, 1, 0, 1], 5);
        let b = IndexedFrame::new(2, 2, vec![1, 0, 1, 0], 5);
        let gif = encode_gif(&[a, b], &[(0, 0, 0), (255, 255, 255)]).unwrap();
        assert!(gif.len() > 40);
        let descriptors = gif.windows(1).filter(|&b| b[0] == 0x2C).count();
        assert_eq!(descriptors, 2);
    }

    #[test]
    fn rejects_mismatched_frames() {
        let a = IndexedFrame::new(2, 2, vec![0; 4], 5);
        let b = IndexedFrame::new(3, 3, vec![0; 9], 5);
        assert!(encode_gif(&[a, b], &[(0, 0, 0)]).is_err());
    }

    #[test]
    fn rejects_out_of_range_palette() {
        let f = IndexedFrame::new(2, 2, vec![0, 1, 2, 3], 5);
        assert!(encode_gif(&[f], &[(0, 0, 0), (255, 255, 255)]).is_err());
    }
}
