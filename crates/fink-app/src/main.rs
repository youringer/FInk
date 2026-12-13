#![cfg_attr(windows, windows_subsystem = "windows")]

//! 枫墨 FInk —— 融合 Inkeys 流畅笔迹与 ICC-CE 丰富功能的屏幕批注软件
//! Rust + GPUI，自研笔迹引擎，Win32 直采触屏/压感。

use std::time::Duration;

use anyhow::Result;
use gpui::{App, AppContext, AsyncApp, WindowOptions};
use gpui_platform::application;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use fink_platform as platform;
use fink_ui::CanvasView;

fn main() -> Result<()> {
    run_gui()
}

fn run_gui() -> Result<()> {
    // 建立 Win32 指针事件通道（触摸/笔/压感绕开 GPUI 缺口）
    let pointer_rx = platform::channel();

    let app = application();
    app.run(move |cx: &mut App| {
        cx.open_window(
            WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds::centered(
                    None,
                    gpui::size(gpui::px(1280.0), gpui::px(800.0)),
                    cx,
                ))),
                focus: true,
                show: true,
                ..Default::default()
            },
            {
                move |window, cx| {
                    // 拿到 HWND 后安装指针子类，采集触摸与手写笔输入
                    if let Ok(handle) = window.window_handle() {
                        if let RawWindowHandle::Win32(native) = handle.as_raw() {
                            let hwnd = native.hwnd.get() as *mut core::ffi::c_void;
                            if let Err(e) = platform::install(hwnd as _) {
                                tracing::warn!("安装 Win32 指针钩子失败: {}", e);
                            }
                        }
                    }

                    let view = cx.new(|cx| CanvasView::new(Some(pointer_rx)));
                    let view_for_poll = view.clone();

                    // 每 8ms 轮询一次触摸/笔事件（GPUI 主循环内，App::spawn 单参数闭包）
                    cx.spawn(async move |cx: &mut AsyncApp| {
                        loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(8))
                                .await;
                            cx.update_entity(&view_for_poll, |view, cx| {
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
