//! 动态通知面板（端口自 ICC-CE DynamicNotificationControl）
//! - 标题/摘要/内容
//! - 操作按钮（回调或 URL）
//! - 倒计时进度环（鼠标悬停暂停，离开恢复）
//! - 深浅主题颜色（紧急/重要/更新/提醒/普通）
//! - 显示/隐藏动画（淡入淡出 + 上下平移）
//!
//! 注：GPUI 无原生动画系统，实际显隐动画由宿主（fink-app）按需驱动，
//! 本控件只负责 UI 渲染与交互事件回传。

use gpui::{
    div, prelude::*, px, rgba, svg, Context, MouseButton,
};
use crate::theme::Theme;

/// 通知级别
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Default)]
pub enum NotificationLevel {
    #[default]
    Normal,
    High,
    Critical,
}

/// 通知类型
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum NotificationType {
    #[default]
    Info,
    Urgent,
    Important,
    Update,
    Reminder,
}

/// 通知消息
pub struct NotificationMessage {
    pub title: String,
    pub summary: Option<String>,
    pub content: String,
    pub action_text: Option<String>,
    pub action_url: Option<String>,
    pub level: NotificationLevel,
    pub r#type: NotificationType,
    pub force_popup: bool,
    pub display_seconds: f64,
    pub source: Option<String>,
    pub provider_id: Option<String>,
}

/// 通知控件状态
pub struct DynamicNotificationControlState {
    pub visible: bool,
    pub message: Option<NotificationMessage>,
    pub expanded: bool,
    pub is_dark: bool,
    pub countdown_remaining: f64, // 秒
    pub countdown_total: f64,     // 秒
    pub is_countdown_paused: bool,
    pub is_closing: bool,
    pub hovered_root: bool,
}

impl Default for DynamicNotificationControlState {
    fn default() -> Self {
        Self {
            visible: false,
            message: None,
            expanded: false,
            is_dark: false,
            countdown_remaining: 5.0,
            countdown_total: 5.0,
            is_countdown_paused: false,
            is_closing: false,
            hovered_root: false,
        }
    }
}

/// 获取通知主题颜色（ARGB 0xRRGGBBAA -> GPUI rgba）
fn notification_theme_colors(dark: bool, msg: &NotificationMessage) -> (u32, u32, u32, u32, u32) {
    // 返回 (background, border, foreground, secondary_foreground, icon_background)
    if dark {
        if msg.level >= NotificationLevel::Critical || msg.r#type == NotificationType::Urgent {
            (0xee5b1e21, 0xff6b6b, 0xffffffff, 0xe6ffffff, 0x26ffffff)
        } else if msg.level >= NotificationLevel::High || msg.r#type == NotificationType::Important {
            (0xee704812, 0xffb74d, 0xffffffff, 0xe6ffffff, 0x26ffffff)
        } else if msg.r#type == NotificationType::Update {
            (0xee144474, 0xff42a5f5, 0xffffffff, 0xe6ffffff, 0x26ffffff)
        } else if msg.r#type == NotificationType::Reminder {
            (0xee1f522f, 0xff66bb6a, 0xffffffff, 0xe6ffffff, 0x26ffffff)
        } else {
            (0xee1c202a, 0xff42a5f5, 0xffffffff, 0xe6ffffff, 0x26ffffff)
        }
    } else {
        if msg.level >= NotificationLevel::Critical || msg.r#type == NotificationType::Urgent {
            (0xf5fff1f2, 0xffdc5050, 0xff991b1b, 0xc8991b1b, 0x1edc5050)
        } else if msg.level >= NotificationLevel::High || msg.r#type == NotificationType::Important {
            (0xf5fffbfb, 0xffd9992b, 0xff92600e, 0xc892600e, 0x1ed9992b)
        } else if msg.r#type == NotificationType::Update {
            (0xf5ffebf5, 0xff3b82f6, 0xff1e40af, 0xc81e40af, 0x1e3b82f6)
        } else if msg.r#type == NotificationType::Reminder {
            (0xf5fff0fd, 0xff48a052, 0xff166534, 0xc8166534, 0x1e48a052)
        } else {
            (0xf5fff0f5, 0xff3b82f6, 0xff1e40af, 0xc81e40af, 0x1e3b82f6)
        }
    }
}

/// 根据消息类型获取图标 SVG
fn notification_icon(msg: &NotificationMessage) -> &'static str {
    if msg.level >= NotificationLevel::High {
        return "M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0Z"; // 警告三角
    }
    match msg.r#type {
        NotificationType::Urgent => "M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0Z",
        NotificationType::Important => "M9 12l2 2 4-4m6 2a9 9 0 11-18 0 9 9 0 0118 0Z", // 重要
        NotificationType::Update => "M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15", // 同步
        NotificationType::Reminder => "M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0Z", // 秒表
        _ => "M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0Z", // 信息（默认用警告样式，简化）
    }
}

/// 渲染动态通知面板
pub fn render_dynamic_notification_control(
    state: &DynamicNotificationControlState,
    cx: &mut Context<DynamicNotificationControlState>,
) -> gpui::AnyElement {
    if !state.visible {
        return div().into_any_element();
    }

    let msg = state.message.as_ref().unwrap();
    let dark = state.is_dark;
    let (bg, border, fg, secondary_fg, icon_bg) = notification_theme_colors(dark, msg);

    let progress = if state.countdown_total > 0.0 {
        (state.countdown_remaining / state.countdown_total).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let opacity = if state.is_closing { 0.0 } else { 1.0 };

    // 关闭按钮
    let close_btn = div()
        .id("notification-close")
        .w(px(24.)).h(px(24.))
        .flex().items_center().justify_center()
        .rounded(px(6.))
        .child(
            svg().data("M6 18L18 6M6 6l12 12".as_bytes())
                .w(px(14.)).h(px(14.))
                .text_color(rgba(secondary_fg))
                .flex_none()
        )
        .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| {
            this.is_closing = true;
            this.visible = false;
            cx.notify();
        }))
        .into_any_element();

    // 操作按钮
    let action_btn = if msg.action_text.is_some() || msg.action_url.is_some() {
        div()
            .id("notification-action")
            .flex().items_center().justify_center()
            .px(px(12.)).py(px(6.))
            .bg(if dark { rgba(0x22ffffff) } else { rgba(0x14000000) })
            .border_1().border_color(if dark { rgba(0x33ffffff) } else { rgba(0x22000000) })
            .rounded(px(6.))
            .text_size(px(12.))
            .text_color(rgba(fg))
            .child(msg.action_text.as_deref().unwrap_or("查看详情").to_string())
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| {
                this.is_closing = true;
                this.visible = false;
                cx.notify();
            }))
            .into_any_element()
    } else {
        div().into_any_element()
    };

    // 倒计时进度环
    let countdown_ring = div()
        .id("notification-countdown")
        .w(px(2.))
        .h(px(2.))
        .bg(rgba(border))
        .relative()
        .child(
            div()
                .absolute()
                .top(px(0.)).left(px(0.))
                .w(px(2.))
                .h(px((progress * 100.0) as f32))
                .bg(rgba(border))
        )
        .into_any_element();

    let panel = div()
        .id("dynamic-notification")
        .absolute()
        .top(px(20.)).right(px(20.))
        .w(px(360.))
        .flex().flex_col().items_stretch().gap(px(10.))
        .p(px(16.))
        .bg(rgba(bg))
        .border_1().border_color(rgba(border))
        .rounded(px(12.))
        .shadow_2xl()
        .opacity(opacity as f32)
        .child(
            div().flex().items_start().justify_between().gap(px(12.))
                .child(
                    div().flex().flex_col().items_start().gap(px(6.))
                        .child(
                            div()
                                .text_size(px(14.))
                                .text_color(rgba(fg))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .child(msg.title.clone())
                        )
                        .child(
                            if let Some(summary) = &msg.summary {
                                div()
                                .text_size(px(12.))
                                .text_color(rgba(secondary_fg))
                                .child(summary.clone())
                            } else {
                                div()
                            }
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(rgba(secondary_fg))
                                .child(msg.content.clone())
                        )
                )
                .child(
                    div()
                        .w(px(20.)).h(px(20.))
                        .bg(rgba(icon_bg))
                        .rounded(px(6.))
                        .flex().items_center().justify_center()
                        .child(
                            svg().data(notification_icon(msg).as_bytes())
                                .w(px(12.)).h(px(12.))
                                .text_color(rgba(fg))
                                .flex_none()
                        )
                )
        )
        .child(
            div().flex().items_center().justify_between().gap(px(10.))
                .child(action_btn)
                .child(close_btn)
        )
        .child(countdown_ring)
        .on_hover(cx.listener(|this, hovering, _w, cx| {
            this.is_countdown_paused = *hovering;
            cx.notify();
        }))
        .into_any_element();

    panel.into_any_element()
}
