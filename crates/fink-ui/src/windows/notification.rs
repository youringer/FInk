//! ICC-CE `MW_Notification.cs` 端口：系统通知与公告服务。
//!
//! 对应 ICC-CE MainWindow 中的 ShowNotification / ShowNewMessage / InitializeNotificationProviders
//! 等逻辑。在 FInk 中表现为 CanvasView 的通知队列与渲染。

use crate::canvas_view::CanvasView;
use gpui::prelude::*;

/// 通知等级（对应 ICC-CE NotificationMessageLevel）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationLevel {
    Normal,
    Warning,
    Error,
    Info,
}

/// 单条通知
#[derive(Clone, Debug)]
pub struct Notification {
    pub id: String,
    pub title: Option<String>,
    pub summary: String,
    pub level: NotificationLevel,
    pub display_seconds: u32,
    pub created_at_ms: f64,
}

/// 通知服务状态（挂载到 CanvasView，随主窗口生命周期）
pub struct NotificationService {
    pub queue: Vec<Notification>,
    pub last_notice_time_ms: f64,
    pub default_show_ms: u32,
    pub startup_unread_shown: bool,
}

impl NotificationService {
    pub fn new() -> Self {
        Self {
            queue: Vec::new(),
            last_notice_time_ms: 0.0,
            default_show_ms: 2500,
            startup_unread_shown: false,
        }
    }

    /// 对应 ICC-CE ShowNewMessage（静态入口，这里简化为实例方法）
    pub fn enqueue_text(&mut self, notice: &str, level: NotificationLevel, seconds: u32) {
        self.queue.push(Notification {
            id: format!("notice-{}", self.queue.len()),
            title: None,
            summary: notice.to_string(),
            level,
            display_seconds: seconds.max(1),
            created_at_ms: fink_platform::now_ms_u64() as f64,
        });
    }

    /// 对应 ICC-CE ShowNotification
    pub fn show_notification(&mut self, notice: &str) {
        self.enqueue_text(notice, NotificationLevel::Normal, self.default_show_ms / 1000);
    }

    /// 对应 ICC-CE ShowPPTModePromptNotification
    pub fn show_ppt_mode_prompt(&mut self) {
        self.enqueue_text(
            "PPT 联动模式已开启：批注墨迹将随当前幻灯片保存",
            NotificationLevel::Info,
            4,
        );
    }

    /// 清理过期通知（应在主循环中低频调用）
    pub fn sweep_expired(&mut self, now_ms: f64) {
        self.queue.retain(|n| {
            now_ms - n.created_at_ms < (n.display_seconds as f64) * 1000.0
        });
    }

    /// 当前应显示的通知（按时间倒序，最多一条）
    pub fn current(&self) -> Option<&Notification> {
        self.queue.last()
    }
}

/// 对应 ICC-CE InitializeNotificationProviders：初始化通知服务
pub fn init_notification_service(view: &mut CanvasView) {
    // 此处对应 ICC-CE 中对 DynamicNotification / AnnouncementService 的订阅
    // FInk 中先以内置队列实现，后续可接入公告中心
    view.notification_service = Some(NotificationService::new());
}

/// 对应 ICC-CE NotificationCenterService.NotificationRequested 订阅入口
pub fn on_notification_requested(view: &mut CanvasView, notice: &str) {
    if let Some(svc) = &mut view.notification_service {
        svc.show_notification(notice);
    }
}
