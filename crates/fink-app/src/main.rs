#![cfg_attr(windows, windows_subsystem = "windows")]

//! 枫墨 FInk —— 自研笔迹引擎的屏幕批注软件
//! Rust + GPUI，自研笔迹引擎，Win32 直采触屏/压感。
//! 双窗口架构：批注层（全屏透明可穿透）+ 悬浮主栏（底部固定可点）。

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Result;
use gpui::{
    App, AppContext, AsyncApp, Bounds, WindowBackgroundAppearance, WindowBounds, WindowOptions,
};
use gpui_platform::application;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use fink_platform as platform;
use fink_ui::{CanvasView, FloatingBarView};

fn main() -> Result<()> {
    platform::install_panic_hook();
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
    let pointer_rx = platform::channel();
    let hotkey_rx = platform::hotkey_channel();
    let app = application();

    app.run(move |cx: &mut App| {
        // 画布实体先建，两个窗口共享同一个实体
        let canvas = cx.new(|_cx| CanvasView::new(Some(pointer_rx)));
        let canvas_for_bar = canvas.clone();
        let canvas_for_poll = canvas.clone();

        // ---- 窗口 1：批注层（全屏透明，默认穿透）----
        let canvas_for_window = canvas.clone();
        let _ = cx.open_window(
            WindowOptions {
                window_background: WindowBackgroundAppearance::Transparent,
                focus: false,
                show: true,
                ..Default::default()
            },
            move |window, cx| {
                if let Ok(handle) = window.window_handle() {
                    if let RawWindowHandle::Win32(native) = handle.as_raw() {
                        let hwnd = native.hwnd.get() as usize;
                        if let Err(e) = platform::install(hwnd as _) {
                            tracing::warn!("安装 Win32 指针钩子失败: {}", e);
                        }
                        // 启动即悬浮栏形态：批注层全透明穿透，用户只看到工具栏窗口
                        platform::set_mode_addr(hwnd, platform::WindowMode::FloatingBar);
                        canvas_for_window.update(cx, |view, _cx| view.set_hwnd(hwnd));
                        let mods = platform::MOD_CTRL | platform::MOD_SHIFT_KEY;
                        if !platform::register_hotkey_addr(hwnd, 1, mods, 0x20) {
                            tracing::warn!("注册批注热键失败");
                        }
                        if !platform::register_hotkey_addr(hwnd, 2, mods, 0x42) {
                            tracing::warn!("注册形态热键失败");
                        }
                    }
                }
                canvas_for_window.clone()
            },
        );

        // ---- 窗口 2：悬浮主栏（底部居中，永远可点）----
        let bar_slot: Arc<Mutex<Option<gpui::Entity<FloatingBarView>>>> = Arc::new(Mutex::new(None));
        let bar_slot_for_poll = bar_slot.clone();
        let _ = cx.open_window(
            WindowOptions {
                window_background: WindowBackgroundAppearance::Transparent,
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: gpui::point(gpui::px(260.), gpui::px(624.)),
                    size: gpui::size(gpui::px(760.), gpui::px(96.)),
                })),
                focus: false,
                show: true,
                ..Default::default()
            },
            move |window, cx| {
                let bar = cx.new(|_cx| FloatingBarView::new(canvas_for_bar.clone()));
                if let Ok(handle) = window.window_handle() {
                    if let RawWindowHandle::Win32(native) = handle.as_raw() {
                        let hwnd = native.hwnd.get() as usize;
                        platform::setup_toolbar_window(hwnd as _);
                        bar.update(cx, |bar, _cx| bar.set_hwnd(hwnd));
                    }
                }
                *bar_slot.lock().unwrap() = Some(bar.clone());
                bar
            },
        );

        // ---- 轮询：指针/热键 → 画布；画布状态 → 工具栏显示 ----
        cx.spawn(async move |cx: &mut AsyncApp| {
            loop {
                cx.background_executor().timer(Duration::from_millis(8)).await;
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
                cx.update_entity(&canvas_for_poll, |view, cx| {
                    for id in hotkeys {
                        match id {
                            1 => view.toggle_annotation(cx),
                            2 => view.toggle_window_mode(cx),
                            _ => {}
                        }
                    }
                    view.poll_pointer(cx);
                });
                // 画布状态 → 悬浮栏显示（选中态/深浅色/形态）
                let snapshot = {
                    let guard = bar_slot_for_poll.lock().unwrap();
                    guard.clone()
                };
                if let Some(bar) = snapshot {
                    let canvas_snapshot = cx.read_entity(&canvas_for_poll, |c, _| {
                        (c.tool, c.color, c.dark_mode, c.window_mode, c.show_settings, c.status.clone())
                    });
                    cx.update_entity(&bar, |bar, cx| {
                        let changed = bar.tool != canvas_snapshot.0
                            || bar.color != canvas_snapshot.1
                            || bar.dark_mode != canvas_snapshot.2
                            || bar.window_mode != canvas_snapshot.3
                            || bar.show_settings != canvas_snapshot.4
                            || bar.status != canvas_snapshot.5;
                        if changed {
                            bar.tool = canvas_snapshot.0;
                            bar.color = canvas_snapshot.1;
                            bar.dark_mode = canvas_snapshot.2;
                            bar.window_mode = canvas_snapshot.3;
                            bar.show_settings = canvas_snapshot.4;
                            bar.status = canvas_snapshot.5;
                            cx.notify();
                        }
                    });
                }
            }
        })
        .detach();
    });
    Ok(())
}
