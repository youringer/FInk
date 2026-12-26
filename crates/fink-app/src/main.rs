#![cfg_attr(windows, windows_subsystem = "windows")]

//! 枫墨 FInk —— 自研笔迹引擎的屏幕批注软件
//! Rust + GPUI，自研笔迹引擎，Win32 直采触屏/压感。
//! 单窗口：全屏透明画布 + 底部精简图标工具栏，启动即可书写。

use std::time::Duration;

use anyhow::Result;
use gpui::{App, AppContext, AsyncApp, Bounds, WindowBackgroundAppearance, WindowBounds, WindowOptions, px};
use gpui_platform::application;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use fink_platform as platform;
use fink_ui::{self as fink_ui, CanvasView};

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

    // 窗口尺寸必须由 GPUI 从创建时就确定：若在 open_window 回调里再用 Win32
    // SetWindowPos 改尺寸，GPUI 内部的 logical_size 与真实 client 会不一致，
    // 命中测试坐标错位（表现为"要点按钮下方才能点到、有的点不上"）。
    let (sw, sh) = platform::screen_size();
    let bounds = Bounds { origin: gpui::point(px(0.0), px(0.0)), size: gpui::size(px(sw as f32), px(sh as f32)) };

    app.run(move |cx: &mut App| {
        let _ = cx.open_window(
            WindowOptions {
                window_background: WindowBackgroundAppearance::Transparent,
                focus: false,
                show: true,
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                // 不要任何标题栏/顶部条：ICC-CE 也是纯全屏画布，不占顶部空间。
                // titlebar 设为 None 彻底移除，避免 GPUI 保留标题栏空间导致
                // 命中坐标向下偏移（“要点按钮下方才能点到”）。
                titlebar: None,
                is_resizable: false,
                ..Default::default()
            },
            move |window, cx| {
                let mut hwnd_opt = None;
                if let Ok(handle) = window.window_handle() {
                    if let RawWindowHandle::Win32(native) = handle.as_raw() {
                        let hwnd = native.hwnd.get() as usize;
                        hwnd_opt = Some(hwnd);
                        // 指针钩子装在本窗口：写字链路的核心
                        if let Err(e) = platform::install(hwnd as _) {
                            tracing::warn!("安装 Win32 指针钩子失败: {}", e);
                        }
                        // 批注工具只在托盘显示，不占任务栏/Alt-Tab 图标
                        platform::hide_from_taskbar(hwnd as _);
                        // 置顶（不改样式/尺寸/穿透）。无边框已由 WindowOptions
                        // 的 appears_transparent 处理，避免 GPUI border_offset 失配。
                        platform::set_topmost_addr(hwnd, true);
                        // 启动默认进入批注态：解除穿透，让工具栏可点、画布可写
                        platform::set_annotation_active_addr(hwnd, true);
                        let mods = platform::MOD_CTRL | platform::MOD_SHIFT_KEY;
                        if !platform::register_hotkey_addr(hwnd, 1, mods, 0x20) {
                            tracing::warn!("注册批注热键失败");
                        }
                        if !platform::register_hotkey_addr(hwnd, 2, mods, 0x42) {
                            tracing::warn!("注册形态热键失败");
                        }
                    }
                }
                let mut view = CanvasView::new(Some(pointer_rx));
                if let Some(hwnd) = hwnd_opt {
                    view.set_hwnd(hwnd);
                }
                fink_ui::windows::notification::init_notification_service(&mut view);
                fink_ui::windows::timer::init_timer_service(&mut view);
                fink_ui::windows::tray_icon::init(&mut view);
                fink_ui::windows::screenshot::init(&mut view);
                fink_ui::windows::eraser::init(&mut view);
                fink_ui::windows::colors::ColorService::init(&mut view);
                fink_ui::windows::ppt::init(&mut view);
                fink_ui::windows::floating_bar_motion::init(&mut view);
                fink_ui::windows::settings::init(&mut view);
                fink_ui::windows::ink_freeze::InkFreezeService::init(&mut view);
                fink_ui::windows::toolbar_port::ToolbarService::init(&mut view);
                fink_ui::windows::floating_bar_placement::FloatingBarPlacementService::init(&mut view);
                fink_ui::windows::undo_long_press_clear::UndoLongPressClearService::init(&mut view);
                fink_ui::windows::window_hit_test::WindowHitTestService::init(&mut view);
                let view = cx.new(|_cx| view);
                let vp = view.clone();
                cx.spawn(async move |cx: &mut AsyncApp| {
                    loop {
                        cx.background_executor().timer(Duration::from_millis(8)).await;
                        let mut v = Vec::new();
                        loop { match hotkey_rx.try_recv() { Ok(id) => v.push(id), Err(_) => break } }
                        cx.update_entity(&vp, |view, cx| {
                            for id in v {
                                match id { 1 => view.toggle_annotation(cx), 2 => view.toggle_window_mode(cx), _ => {} }
                            }
                            view.poll_pointer(cx);
                        });
                    }
                })
                .detach();
                view
            },
        );
    });
    Ok(())
}
