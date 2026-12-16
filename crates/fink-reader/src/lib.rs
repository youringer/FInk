//! 枫阅桌面端 —— 原生 Windows 小说阅读器
//!
//! Rust + GPUI，无 .NET，无 AI 设计感。Win7(Aero) + Win10(Fluent) 双主题。
//! 功能：书城/搜索/书架/我的/排行榜 五 Tab；原生分页阅读器；离线缓存；
//! UIA 超级置顶；任务栏小说文字小窗（摸鱼）；追更更新检查；Inno Setup 安装。

pub mod theme;
pub mod book;
pub mod reader;
pub mod settings;
pub mod taskbar;
pub mod update;

use gpui::{App, AppContext, Bounds, WindowBounds, WindowOptions, px};
use gpui_platform::application;

fn main() -> anyhow::Result<()> {
    let app = application();
    app.run(|cx: &mut App| {
        let (sw, sh) = fink_platform::screen_size();
        let bounds = Bounds {
            origin: gpui::point(px(0.0), px(0.0)),
            size: gpui::size(px(sw as f32), px(sh as f32)),
        };
        let _ = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                is_resizable: true,
                ..Default::default()
            },
            move |_window, cx| {
                let view = cx.new(|_cx| reader::ReaderView::new());
                view
            },
        );
    });
    Ok(())
}
