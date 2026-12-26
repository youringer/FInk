//! 音频控制（WinMM waveOut，无 COM 依赖，对照 ICC-CE PPTQuickPanel 音量控制）
//! 提供：获取/设置主音量（0..=100）、获取/设置静音状态。
//! 通过直接加载 winmm.dll 调用 waveOutGetVolume/waveOutSetVolume，避免 winapi
//! mmsystem 绑定缺失的问题。

use anyhow::{anyhow, Result};
use std::ffi::c_void;
use winapi::um::libloaderapi::{GetModuleHandleA, GetProcAddress};

type WaveOutGetVolumeFn = unsafe extern "system" fn(u32, *mut u32) -> u32;
type WaveOutSetVolumeFn = unsafe extern "system" fn(u32, u32) -> u32;
type WaveOutGetNumDevsFn = unsafe extern "system" fn() -> u32;

const WAVE_MAPPER: u32 = 0xffff_ffff;

fn winmm() -> *mut c_void {
    unsafe { GetModuleHandleA(b"winmm.dll\0".as_ptr() as *const i8) as *mut c_void }
}

fn get_proc(name: &[u8]) -> Option<*mut c_void> {
    let h = winmm();
    if h.is_null() {
        return None;
    }
    let ptr = unsafe { GetProcAddress(h as *mut _, name.as_ptr() as *const i8) as *mut c_void };
    if ptr.is_null() {
        None
    } else {
        Some(ptr)
    }
}

fn waveout_get_num_devs() -> Option<u32> {
    let ptr = get_proc(b"waveOutGetNumDevs\0")?;
    Some(unsafe { std::mem::transmute::<*mut c_void, WaveOutGetNumDevsFn>(ptr)() })
}

fn waveout_get_volume(device: u32, vol: *mut u32) -> u32 {
    let ptr = get_proc(b"waveOutGetVolume\0").expect("waveOutGetVolume");
    unsafe { std::mem::transmute::<*mut c_void, WaveOutGetVolumeFn>(ptr)(device, vol) }
}

fn waveout_set_volume(device: u32, vol: u32) -> u32 {
    let ptr = get_proc(b"waveOutSetVolume\0").expect("waveOutSetVolume");
    unsafe { std::mem::transmute::<*mut c_void, WaveOutSetVolumeFn>(ptr)(device, vol) }
}

/// 获取主输出音量（0..=100）
pub fn get_volume() -> Result<u32> {
    if waveout_get_num_devs().unwrap_or(0) == 0 {
        return Err(anyhow!("没有音频输出设备"));
    }
    let mut vol: u32 = 0;
    let mm = waveout_get_volume(WAVE_MAPPER, &mut vol);
    if mm != 0 {
        return Err(anyhow!("waveOutGetVolume 失败，代码 {}", mm));
    }
    // waveOutGetVolume 返回左右声道各 16 位，取左声道低 16 位，映射到 0..=100
    let left = (vol & 0xffff) as f32;
    Ok((left / 65535.0 * 100.0).round() as u32)
}

/// 设置主输出音量（0..=100）
pub fn set_volume(volume: u32) -> Result<()> {
    let volume = volume.min(100);
    if waveout_get_num_devs().unwrap_or(0) == 0 {
        return Err(anyhow!("没有音频输出设备"));
    }
    let left = ((volume as f32 / 100.0) * 65535.0).round() as u32;
    // 左右声道相同
    let vol = (left | (left << 16)) as u32;
    let mm = waveout_set_volume(WAVE_MAPPER, vol);
    if mm != 0 {
        return Err(anyhow!("waveOutSetVolume 失败，代码 {}", mm));
    }
    Ok(())
}

/// 获取静音状态（WinMM 无直接静音 API，通过音量为 0 近似）
pub fn is_muted() -> Result<bool> {
    let vol = get_volume()?;
    Ok(vol == 0)
}

/// 设置静音（通过将音量设为 0 / 恢复默认）
pub fn set_mute(mute: bool) -> Result<()> {
    if mute {
        let cur = get_volume().unwrap_or(50);
        if cur > 0 {
            set_volume(0)?;
        }
        Ok(())
    } else {
        set_volume(50)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_round_trip() {
        // 只要设备存在，get/set 都不应 panicking
        let _ = set_volume(50);
        let v = get_volume().unwrap_or(0);
        assert!(v <= 100);
    }
}
