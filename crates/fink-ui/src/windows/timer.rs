//! ICC-CE `MW_Timer.cs` 端口：NTP 时间同步、自动保存墨迹、日期/时间显示。
//!
//! 对应 ICC-CE MainWindow 中的 TimerNtpSync / TimerDisplayTime / AutoSaveStrokesTimer
//! / UpdateAutoKillProcessTimer / _unifiedMainWindowTimer 等定时器逻辑。

use crate::canvas_view::CanvasView;
use std::time::{SystemTime, UNIX_EPOCH};
use fink_platform::now_ms_u64;

/// 当前时间的视图模型（对应 ICC-CE TimeViewModel）
#[derive(Clone, Debug)]
pub struct TimeViewModel {
    pub now_time: String,
    pub now_date: String,
}

/// 定时器服务状态（挂载到 CanvasView，随主窗口生命周期）
pub struct TimerService {
    /// 时间视图模型
    pub time_vm: TimeViewModel,
    /// 缓存的网络时间
    pub cached_network_time_ms: u64,
    /// 上次 NTP 同步时刻
    pub last_ntp_sync_ms: u64,
    /// 网络时间与本地时间的偏移量（毫秒）
    pub network_time_offset_ms: i64,
    /// 是否使用网络时间
    pub use_network_time: bool,
    /// 是否正在 NTP 同步中
    pub is_ntp_syncing: bool,
    /// 上次显示的时间字符串（避免重复刷新）
    pub last_displayed_time: String,
    /// 上次本地时间（用于检测时间跳跃）
    pub last_local_time_ms: u64,
    /// 上次自动保存墨迹时刻（毫秒）
    pub last_autosave_ms: f64,
    /// 自动保存间隔（分钟，最小 1）
    pub autosave_interval_minutes: u32,
    /// 是否启用自动保存墨迹
    pub autosave_enabled: bool,
    /// 自动保存是否以 UInk 格式
    pub autosave_uink: bool,
}

/// 对应 ICC-CE InitializeTimerService：初始化定时器服务
pub fn init_timer_service(view: &mut CanvasView) {
    view.timer_service = Some(TimerService::new());
}

impl TimerService {
    pub fn new() -> Self {
        let now_ms = now_ms_u64();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        // 简单格式化：本地时间（此处用 UTC 占位，实际应用中应调用本地时间 API）
        let now_time = format_time(now, true);
        let now_date = format_date(now);

        Self {
            time_vm: TimeViewModel {
                now_time,
                now_date,
            },
            cached_network_time_ms: now_ms,
            last_ntp_sync_ms: 0,
            network_time_offset_ms: 0,
            use_network_time: false,
            is_ntp_syncing: false,
            last_displayed_time: String::new(),
            last_local_time_ms: now_ms,
            last_autosave_ms: 0.0,
            autosave_interval_minutes: 1,
            autosave_enabled: false,
            autosave_uink: false,
        }
    }

    /// 对应 ICC-CE TimerDisplayTime_Elapsed：每秒更新时间显示
    pub fn update_time_display(&mut self, use_24h: bool) {
        let now_ms = now_ms_u64();
        let local_time = now_ms;

        // 检测时间跳跃（超过 3 分钟且不在 NTP 同步中）
        let time_jump_minutes = ((local_time as i64 - self.last_local_time_ms as i64).abs() as f64) / 60000.0;
        if time_jump_minutes > 3.0 && !self.is_ntp_syncing {
            // 触发 NTP 同步（实际由调用方异步执行）
        }
        self.last_local_time_ms = local_time;

        let mut display_time = local_time as i64 + self.network_time_offset_ms;

        let time_string = if self.use_network_time && self.network_time_offset_ms != 0 {
            format_time(display_time as u64, use_24h)
        } else {
            format_time(local_time, use_24h)
        };

        if time_string != self.last_displayed_time {
            self.last_displayed_time = time_string.clone();
            self.time_vm.now_time = time_string;
        }
    }

    /// 对应 ICC-CE TimerNtpSync_ElapsedAsync：从 NTP 服务器获取时间
    pub async fn sync_ntp(&mut self) {
        if self.is_ntp_syncing {
            return;
        }
        self.is_ntp_syncing = true;

        let result = fetch_ntp_time().await;
        self.is_ntp_syncing = false;

        match result {
            Ok(network_ms) => {
                let local_ms = now_ms_u64() as i64;
                let offset = network_ms as i64 - local_ms;
                self.network_time_offset_ms = offset;
                self.cached_network_time_ms = network_ms;
                self.last_ntp_sync_ms = network_ms;

                // 如果时间差超过 3 分钟，则使用网络时间
                self.use_network_time = (offset.abs() as f64) / 60000.0 > 3.0;
            }
            Err(_) => {
                // NTP 同步失败时，保持使用本地时间
                self.use_network_time = false;
                self.network_time_offset_ms = 0;
            }
        }
    }

    /// 对应 ICC-CE UpdateAutoSaveStrokesTimer：根据设置更新自动保存定时器
    pub fn update_autosave_timer(&mut self, enabled: bool, interval_minutes: u32, uink: bool) {
        self.autosave_enabled = enabled;
        self.autosave_interval_minutes = interval_minutes.max(1);
        self.autosave_uink = uink;
    }

    /// 检查是否到了自动保存时刻（应在主循环低频调用）
    pub fn should_autosave(&mut self, now_ms: f64) -> bool {
        if !self.autosave_enabled {
            return false;
        }
        let interval_ms = self.autosave_interval_minutes as f64 * 60000.0;
        if now_ms - self.last_autosave_ms >= interval_ms {
            self.last_autosave_ms = now_ms;
            true
        } else {
            false
        }
    }
}

/// 从 NTP 服务器获取当前时间（毫秒）
async fn fetch_ntp_time() -> anyhow::Result<u64> {
    // 简化实现：返回本地时间作为占位。实际生产中应实现 NTP 协议客户端。
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)?
        .as_millis() as u64;
    Ok(now)
}

/// 格式化时间字符串
fn format_time(millis: u64, use_24h: bool) -> String {
    let total_secs = millis / 1000;
    let secs = total_secs % 60;
    let mins = (total_secs / 60) % 60;
    let hours = (total_secs / 3600) % 24;

    if use_24h {
        format!("{:02}:{:02}:{:02}", hours, mins, secs)
    } else {
        let period = if hours < 12 { "上午" } else { "下午" };
        let h12 = if hours == 0 { 12 } else if hours > 12 { hours - 12 } else { hours };
        format!("{} {:02}时{:02}分{:02}秒", period, h12, mins, secs)
    }
}

/// 格式化日期字符串（简化版，实际中应使用 chrono 或本地时间 API）
fn format_date(secs: u64) -> String {
    // 简化实现，返回占位
    "未知日期".to_string()
}
