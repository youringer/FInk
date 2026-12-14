#![cfg_attr(windows, windows_subsystem = "windows")]

//! 枫墨 FInk —— 自研笔迹引擎的屏幕批注软件
//! Rust + GPUI，自研笔迹引擎，Win32 直采触屏/压感。

use std::time::Duration;

use anyhow::Result;
use gpui::{App, AppContext, AsyncApp, WindowBackgroundAppearance, WindowOptions};
use gpui_platform::application;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use fink_platform as platform;
use fink_ui::CanvasView;

fn main() -> Result<()> {
    // 崩溃时写 E:/FInk/logs/crash.log，不占用 C 盘
    platform::install_panic_hook();
    // 单实例防护：二次启动提示并退出
    let _guard = match platform::SingleInstance::acquire("main") {
        Ok(g) => g,
        Err(_) => {
            platform::notify_already_running();
            return Ok(());
        }
    };
    run_gui()
}

fn run_gui() -> Result<()> {
    // 建立 Win32 指针事件通道（触摸/笔/压感绕开 GPUI 缺口）
    let pointer_rx = platform::channel();
    let hotkey_rx = platform::hotkey_channel();

    let app = application();
    app.run(move |cx: &mut App| {
        let _ = cx.open_window(
            WindowOptions {
                // 悬浮批注形态：全屏透明背景，置顶但默认鼠标穿透
                window_background: WindowBackgroundAppearance::Transparent,
                focus: false,
                show: true,
                ..Default::default()
            },
            {
                move |window, cx| {
                    // 拿到 HWND 后安装指针子类，采集触摸与手写笔输入
                    let mut hwnd_opt = None;
                    if let Ok(handle) = window.window_handle() {
                        if let RawWindowHandle::Win32(native) = handle.as_raw() {
                            let hwnd = native.hwnd.get() as *mut core::ffi::c_void;
                            hwnd_opt = Some(hwnd);
                            if let Err(e) = platform::install(hwnd as _) {
                                tracing::warn!("安装 Win32 指针钩子失败: {}", e);
                            }
                            // 默认普通白板窗口（可见工具栏）；点"悬浮批注"切到透明覆盖层
                            // 覆盖层默认穿透不挡下层，用 Ctrl+Shift+Space 唤醒批注
                            platform::set_mode_addr(hwnd as usize, platform::WindowMode::FloatingBar);
                            // 全局热键：Ctrl+Shift+Space 切批注模式；Ctrl+Shift+B 切悬浮/白板
                            let mods = platform::MOD_CTRL | platform::MOD_SHIFT_KEY;
                            if !platform::register_hotkey_addr(hwnd as usize, 1, mods, 0x20) {
                                tracing::warn!("注册批注热键失败（可能被占用）");
                            }
                            if !platform::register_hotkey_addr(hwnd as usize, 2, mods, 0x42) {
                                tracing::warn!("注册形态热键失败（可能被占用）");
                            }
                        }
                    }

                    let mut view = CanvasView::new(Some(pointer_rx));
                    if let Some(hwnd) = hwnd_opt {
                        view.set_hwnd(hwnd as usize);
                    }
                    let view = cx.new(|_cx| view);
                    let view_for_poll = view.clone();

                    // 每 8ms 轮询触摸/笔事件与全局热键（GPUI 主循环内）
                    cx.spawn(async move |cx: &mut AsyncApp| {
                        loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(8))
                                .await;
                            let hotkeys: Vec<i32> = {
                                let mut v = Vec::new();
                                loop {
                                    match hotkey_rx.try_recv() {
                                        Ok(id) => v.push(id),
                                        Err(_) => break,
                                    }
                                }
                                v
                            };
                            cx.update_entity(&view_for_poll, |view, cx| {
                                for id in hotkeys {
                                    match id {
                                        1 => view.toggle_annotation(cx),
                                        2 => view.toggle_window_mode(cx),
                                        _ => {}
                                    }
                                }
                                view.poll_pointer(cx);
                            });
                        }
                    })
                    .detach();

                    view
                }
            },
        )
        .map(|_| ())
        .map_err(|e| anyhow::anyhow!("无法创建窗口: {:?}", e));
    });
    Ok(())
}
