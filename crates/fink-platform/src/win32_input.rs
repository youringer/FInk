//! Win32 指针输入捕获
//!
//! GPUI 上游的触摸事件不分发到元素，因此 FInk 直接接收窗口的
//! WM_POINTER* 消息，用 GetPointerPenInfo / GetPointerInfo 取压感与坐标，
//! 再归一化成 PointerEvent 交给笔迹引擎。
//!
//! 使用方式：GPUI 窗口拿到 HWND 后调用 `install(hwnd, callback)`，
//! 通过 SetWindowSubclass 挂子类过程，拦截指针消息后转发给回调。

use crate::pointer::{PointerDevice, PointerEvent, PointerPhase};
use std::cell::RefCell;
use std::sync::mpsc::{self, Receiver, Sender};

use winapi::shared::minwindef::{LPARAM, LRESULT, UINT, WPARAM};
use winapi::shared::windef::{HWND, POINT};
use winapi::um::commctrl::{SetWindowSubclass, RemoveWindowSubclass, DefSubclassProc};
use winapi::um::winuser::{
    GetMessageTime, GetPointerInfo, GetPointerPenInfo, ScreenToClient, GetClientRect,
    WM_POINTERDOWN, WM_POINTERUPDATE, WM_POINTERUP, WM_POINTERCAPTURECHANGED, WM_HOTKEY,
    POINTER_INFO, POINTER_PEN_INFO, POINTER_FLAG_INCONTACT,
    PT_TOUCH, PT_PEN,
};

/// 从窗口 subclasses 发到应用侧的事件通道
pub type PointerSender = Sender<PointerEvent>;
pub type PointerReceiver = Receiver<PointerEvent>;

thread_local! {
    static TX: RefCell<Option<PointerSender>> = const { RefCell::new(None) };
    static HTX: RefCell<Option<HotkeySender>> = const { RefCell::new(None) };
}

/// 全局热键信号通道（发送热键 id）
pub type HotkeySender = Sender<i32>;
pub type HotkeyReceiver = Receiver<i32>;

/// 创建热键通道
pub fn hotkey_channel() -> HotkeyReceiver {
    let (tx, rx) = mpsc::channel();
    HTX.with(|cell| *cell.borrow_mut() = Some(tx));
    rx
}

/// 创建事件通道，返回接收端。发送端交给 install。
pub fn channel() -> PointerReceiver {
    let (tx, rx) = mpsc::channel();
    TX.with(|cell| *cell.borrow_mut() = Some(tx));
    rx
}

/// 在指定 HWND 上安装指针子类。重复安装会返回错误。
pub fn install(hwnd: HWND) -> anyhow::Result<()> {
    // SUBCLASS_ID 用子类过程的地址做标识，保证唯一
    let ok = unsafe {
        SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, 0)
    };
    if ok == 0 {
        anyhow::bail!("SetWindowSubclass 失败")
    }
    Ok(())
}

/// 卸载指针子类
pub fn uninstall(hwnd: HWND) {
    unsafe {
        RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID);
    }
}

const SUBCLASS_ID: usize = 0x46494E4B; // "FINK"

/// 指针客户区 y 是否落在底部工具栏带内（工具栏约 96px 高，留 24px 余量）。
/// 落在带内的触摸/笔让给 GPUI 处理按钮点击，区外仍由书写通道独占。
unsafe fn is_in_toolbar_band(hwnd: HWND, client_y: f32) -> bool {
    let mut rc: winapi::shared::windef::RECT = std::mem::zeroed();
    if GetClientRect(hwnd, &mut rc) == 0 { return false; }
    let h = (rc.bottom - rc.top) as f32;
    client_y >= h - 120.0
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            let id = wparam as i32;
            HTX.with(|cell| {
                if let Some(tx) = cell.borrow().as_ref() { let _ = tx.send(id); }
            });
            0
        }
        WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP | WM_POINTERCAPTURECHANGED => {
            match translate(msg, wparam, hwnd) {
                Some(event) => {
                    // 触摸/笔落在底部工具栏区域时，不吞消息——交给 GPUI 让按钮可点。
                    // 否则触屏上点工具栏按钮永远无效（"点都点不动"）。
                    let in_toolbar = is_in_toolbar_band(hwnd, event.y);
                    let consumed = event.device != PointerDevice::Mouse && !in_toolbar;
                    TX.with(|cell| {
                        if let Some(tx) = cell.borrow().as_ref() {
                            let _ = tx.send(event);
                        }
                    });
                    if consumed {
                        // 触摸/笔由本通道独占处理：必须吞掉，否则 GPUI 会把它
                        // 二次解释成滚动，导致单指滑动触发缩放/旋转而非书写。
                        return 0;
                    }
                }
                None => {}
            }
            DefSubclassProc(hwnd, msg, wparam, lparam)
        }
        _ => DefSubclassProc(hwnd, msg, wparam, lparam),
    }
}

/// 把 Win32 指针消息翻译成归一化事件。坐标从屏幕转成窗口客户区（画布坐标基准）。
unsafe fn translate(msg: UINT, wparam: WPARAM, hwnd: HWND) -> Option<PointerEvent> {
    let pointer_id = (wparam & 0xffff) as u32;
    let phase = match msg {
        WM_POINTERDOWN => PointerPhase::Down,
        WM_POINTERUPDATE => PointerPhase::Move,
        WM_POINTERUP => PointerPhase::Up,
        WM_POINTERCAPTURECHANGED => PointerPhase::Cancel,
        _ => return None,
    };

    let mut info: POINTER_INFO = std::mem::zeroed();
    if GetPointerInfo(pointer_id, &mut info) == 0 {
        return None;
    }

    // 触摸抬起时不再 in contact，但坐标仍有效，继续处理
    let device = match info.pointerType {
        PT_TOUCH => PointerDevice::Touch,
        PT_PEN => PointerDevice::Pen,
        _ => PointerDevice::Mouse,
    };

    let mut pressure = if (info.pointerFlags & POINTER_FLAG_INCONTACT) != 0 { 1.0 } else { 0.0 };
    let mut tilt_x = 0.0f32;
    let mut tilt_y = 0.0f32;

    if device == PointerDevice::Pen {
        let mut pen: POINTER_PEN_INFO = std::mem::zeroed();
        if GetPointerPenInfo(pointer_id, &mut pen) != 0 {
            // penInfo.pressure 为 0..65536
            pressure = pen.pressure as f32 / 65535.0;
            tilt_x = pen.tiltX as f32;
            tilt_y = pen.tiltY as f32;
        }
    }

    // ptPixelLocation 是屏幕坐标，必须转成客户区坐标才能当画布坐标用；
    // 否则触摸落点整体偏移，看起来像"写不出来"。
    let mut pt: POINT = info.ptPixelLocation;
    ScreenToClient(hwnd, &mut pt);

    Some(PointerEvent {
        pointer_id,
        device,
        phase,
        x: pt.x as f32,
        y: pt.y as f32,
        pressure: pressure.clamp(0.0, 1.0),
        tilt_x,
        tilt_y,
        timestamp_ms: GetMessageTime() as f32,
        simulated_pressure: device != PointerDevice::Pen,
    })
}
