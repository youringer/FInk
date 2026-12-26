//! 媒体控制面板（端口自 ICC-CE CanvasMediaControl）
//! - 播放/暂停（箭头几何体切换）
//! - 进度条（拖拽定位 + 时间文本）
//! - 音量滑块 + 百分比
//! - 倍速下拉（0.5x/1.0x/1.5x/2.0x）
//! - 歌词逐字高亮（sung / active / pending 三段）
//! - 音频/视频两种模式，音频模式显示 LRC 歌词面板
//!
//! 注：GPUI 无原生 MediaElement，实际播放由宿主（fink-app）通过回调驱动，
//! 本控件只负责 UI 渲染与交互事件回传。

use gpui::{
    div, prelude::*, px, rgba, svg, Context, MouseButton,
};
use crate::theme::Theme;

/// 播放状态
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MediaPlaybackState {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// 媒体控件状态
pub struct CanvasMediaControlState {
    pub playback: MediaPlaybackState,
    pub current_seconds: f64,
    pub total_seconds: f64,
    pub volume: f64,
    pub speed_ratio: f64,
    pub is_audio_only: bool,
    pub is_dragging_progress: bool,
    pub is_dragging_volume: bool,
    pub is_hovered_play: bool,
    pub is_hovered_pause: bool,
    pub lyrics: Option<LyricState>,
    pub dark: bool,
}

/// 歌词行
pub struct LyricLine {
    pub time_seconds: f64,
    pub text: String,
    pub translation: Option<String>,
    pub chars: Vec<LyricChar>,
}

/// 歌词字符
pub struct LyricChar {
    pub text: String,
    pub start_offset: f64,   // 相对于行开始的秒数
    pub duration: Option<f64>,
}

/// 歌词当前状态
pub struct LyricState {
    pub current_line: Option<usize>,
    pub sung_prefix: String,
    pub active_char: Option<String>,
    pub pending_suffix: String,
    pub translation: Option<String>,
}

impl Default for CanvasMediaControlState {
    fn default() -> Self {
        Self {
            playback: MediaPlaybackState::Stopped,
            current_seconds: 0.0,
            total_seconds: 0.0,
            volume: 1.0,
            speed_ratio: 1.0,
            is_audio_only: false,
            is_dragging_progress: false,
            is_dragging_volume: false,
            is_hovered_play: false,
            is_hovered_pause: false,
            lyrics: None,
            dark: false,
        }
    }
}

/// 播放/暂停图标几何体（对照 ICC-CE PlayIconGeometry / PauseIconGeometry）
fn play_icon() -> String {
    // 简化为 24×24 视口的播放三角形
    "M6 4 L18 12 L6 20 Z".to_string()
}

fn pause_icon() -> String {
    // 两条竖条
    "M7 4 L10 4 L10 20 L7 20 Z M14 4 L17 4 L17 20 L14 20 Z".to_string()
}

fn format_time(seconds: f64) -> String {
    let total = seconds as i64;
    let mins = total / 60;
    let secs = total % 60;
    if mins >= 60 {
        let hours = mins / 60;
        let m = mins % 60;
        format!("{:02}:{:02}:{:02}", hours, m, secs)
    } else {
        format!("{:02}:{:02}", mins, secs)
    }
}

/// 渲染媒体控制面板
pub fn render_canvas_media_control(
    state: &CanvasMediaControlState,
    cx: &mut Context<CanvasMediaControlState>,
) -> gpui::AnyElement {
    let dark = state.dark;
    let fg = Theme::ink(dark);
    let muted = Theme::muted(dark);
    let bg = if dark { rgba(0x1c222bff) } else { rgba(0xf5f7faff) };
    let border = Theme::toolbar_border(dark);
    let accent = Theme::accent(dark);

    let play_pause_icon = match state.playback {
        MediaPlaybackState::Playing => pause_icon(),
        _ => play_icon(),
    };

    let time_text = format!("{} / {}", format_time(state.current_seconds), format_time(state.total_seconds));

    // 进度条
    let progress = if state.total_seconds > 0.0 {
        (state.current_seconds / state.total_seconds).clamp(0.0, 1.0)
    } else {
        0.0
    };

    // 歌词
    let lyrics_el = if let Some(lyrics) = &state.lyrics {
        if let Some(line_idx) = lyrics.current_line {
            // 简化：显示当前行文本 + 活跃字符高亮
            div()
                .flex().flex_col().items_start().gap(px(4.))
                .child(
                    div()
                        .text_size(px(14.))
                        .text_color(fg)
                        .font_weight(gpui::FontWeight::BOLD)
                        .child("歌词")
                )
                .child(
                    div()
                        .flex().items_center().gap(px(6.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(muted)
                                .child(lyrics.sung_prefix.clone())
                        )
                        .child(
                            if let Some(active) = &lyrics.active_char {
                                div()
                                    .text_size(px(12.))
                                    .text_color(accent)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child(active.clone())
                            } else {
                                div()
                            }
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(muted)
                                .child(lyrics.pending_suffix.clone())
                        )
                )
                .into_any_element()
        } else {
            div().into_any_element()
        }
    } else {
        div().into_any_element()
    };

    // 播放按钮
    let play_btn = div()
        .id("media-play-pause")
        .w(px(44.)).h(px(44.))
        .flex().items_center().justify_center()
        .bg(if state.is_hovered_play || state.is_hovered_pause { rgba(0x11_ffffff) } else { rgba(0x00_ffffff) })
        .rounded(px(10.))
        .child(
            svg().data(play_pause_icon.as_bytes())
                .w(px(20.)).h(px(20.))
                .text_color(fg)
                .flex_none()
        )
        .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| {
            this.playback = match this.playback {
                MediaPlaybackState::Playing => MediaPlaybackState::Paused,
                _ => MediaPlaybackState::Playing,
            };
            cx.notify();
        }))
        .into_any_element();

    // 倍速按钮
    let speed_btn = div()
        .id("media-speed")
        .w(px(44.)).h(px(44.))
        .flex().items_center().justify_center()
        .bg(rgba(0x00_ffffff))
        .rounded(px(10.))
        .child(
            div()
                .text_size(px(12.))
                .text_color(fg)
                .child(format!("{}x", state.speed_ratio))
        )
        .into_any_element();

    // 进度条
    let progress_track = div()
        .id("media-progress-track")
        .h(px(6.))
        .flex().items_center()
        .rounded(px(3.))
        .bg(rgba(0x22_ffffff))
        .child(
            div()
                .id("media-progress-fill")
                .w(px((progress * 200.0) as f32)) // 占位宽度，实际由宿主布局决定
                .h(px(6.))
                .rounded(px(3.))
                .bg(accent)
                .flex_none()
        )
        .into_any_element();

    // 音量滑块
    let volume_track = div()
        .id("media-volume-track")
        .w(px(80.))
        .h(px(6.))
        .flex().items_center()
        .rounded(px(3.))
        .bg(rgba(0x22_ffffff))
        .child(
            div()
                .id("media-volume-fill")
                .w(px((state.volume * 80.0) as f32))
                .h(px(6.))
                .rounded(px(3.))
                .bg(accent)
                .flex_none()
        )
        .into_any_element();

    let panel = div()
        .id("canvas-media-control")
        .flex().flex_col().items_stretch().gap(px(10.))
        .p(px(16.))
        .bg(bg)
        .border_1().border_color(border)
        .rounded(px(12.))
        .shadow_lg()
        .child(
            div().flex().items_center().justify_between().gap(px(12.))
                .child(play_btn)
                .child(
                    div().flex().flex_col().items_start().gap(px(6.))
                        .child(div().flex().items_center().gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(muted)
                                    .child("倍速")
                            )
                            .child(speed_btn)
                        )
                        .child(time_text_el())
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(muted)
                        .child("音量")
                )
        )
        .child(progress_track)
        .child(lyrics_el)
        .child(
            div().flex().items_center().justify_center().gap(px(10.))
                .child(volume_track)
        );

    panel.into_any_element()
}

fn time_text_el() -> gpui::AnyElement {
    div()
        .text_size(px(12.))
        .text_color(gpui::rgb(0x6b7280))
        .child("0:00 / 0:00")
        .into_any_element()
}
