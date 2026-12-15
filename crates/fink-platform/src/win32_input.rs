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
    GetMessageTime, GetPointerInfo, GetPointerPenInfo, ScreenToClient, GetClientRect, PostMessageW,
    WM_POINTERDOWN, WM_POINTERUPDATE, WM_POINTERUP, WM_POINTERCAPTURECHANGED, WM_HOTKEY,
    WM_LBUTTONDOWN, WM_LBUTTONUP, MK_LBUTTON,
    POINTER_INFO, POINTER_PEN_INFO, POINTER_FLAG_INCONTACT,
    PT_TOUCH, PT_PEN,
};
use std::sync::atomic::{AtomicBool, Ordering};

/// 当前是否处于“选择/光标”模式：为 true 时触摸/笔在书写区不再产生墨迹，
/// 让用户可操作下层（不误写）。工具栏区仍合成鼠标给 GPUI 按钮。
static SELECT_MODE: AtomicBool = AtomicBool::new(false);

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

/// 设置“选择/光标”模式：为 true 时触摸/笔在书写区不再产生墨迹，
/// 让用户可操作下层（不误写）。工具栏区仍合成鼠标给 GPUI 按钮。
pub fn set_select_mode(select: bool) {
    SELECT_MODE.store(select, Ordering::SeqCst);
}

/// 设置“选择/光标”模式（hwnd 地址版，供上层调用）
pub fn set_select_mode_addr(hwnd_addr: usize, select: bool) {
    set_select_mode(select);
    let _ = hwnd_addr;
}

/// 当前是否处于“选择/光标”模式
pub fn is_select_mode() -> bool {
    SELECT_MODE.load(Ordering::SeqCst)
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
                    let is_touch_or_pen = event.device != PointerDevice::Mouse;
                    let in_toolbar = is_in_toolbar_band(hwnd, event.y);

                    if is_touch_or_pen && in_toolbar {
                        // 触摸/笔点工具栏按钮：GPUI 不把 WM_POINTER 分发到元素，
                        // 所以合成鼠标消息走 GPUI 的按钮命中路径。原消息吞掉，
                        // 避免被二次解释成滚动/书写。
                        let xy = ((event.y as i32) << 16) | (event.x as i32 & 0xffff);
                        match event.phase {
                            PointerPhase::Down => {
                                PostMessageW(hwnd, WM_LBUTTONDOWN, MK_LBUTTON as WPARAM, xy as LPARAM);
                            }
                            PointerPhase::Up | PointerPhase::Cancel => {
                                PostMessageW(hwnd, WM_LBUTTONUP, 0, xy as LPARAM);
                            }
                            _ => {}
                        }
                        return 0;
                    }

                    // 触摸/笔在书写区：选择模式下不产生墨迹（可操作下层），否则走 TX 通道书写。
                    // 鼠标不走 TX（它会走 GPUI on_mouse_down 写字），否则两条路径重复
                    // begin_stroke 导致笔迹错乱/写不出。
                    if is_touch_or_pen {
                        if SELECT_MODE.load(Ordering::SeqCst) && !in_toolbar {
                            // 选择模式：吞掉，不写墨迹，下层可被点选
                            return 0;
                        }
                        TX.with(|cell| {
                            if let Some(tx) = cell.borrow().as_ref() { let _ = tx.send(event); }
                        });
                        return 0;
                    }
                    // 鼠标：转发给 GPUI（canvas 写字 + 按钮命中）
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
