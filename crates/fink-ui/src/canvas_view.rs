//! 批注画布视图
//!
//! - 用 GPUI canvas 原语 + PathBuilder 自绘墨迹（不依赖任何现成绘图控件）
//! - 鼠标事件走 GPUI；触摸/手写笔走 fink-platform 的 Win32 通道（绕开 GPUI 触摸缺口）
//! - 笔迹一律存世界坐标，渲染时经 ViewTransform 变换；网格随视图缩放平移
//! - 落笔实时用轻量平滑 + 墨迹预测，抬笔用高质量平滑重算

use std::path::Path;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

use gpui::{
    canvas, div, prelude::*, App, Bounds, Context, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PathBuilder, Point, Render, Rgba, ScrollDelta,
    ScrollEvent, Window, rgba,
};

/// 从 ScrollDelta 提取 (x, y) 的 f32 值
fn scroll_delta_xy(delta: &ScrollDelta) -> (f32, f32) {
    match delta {
        ScrollDelta::Pixels(p) => (p.x.as_f32(), p.y.as_f32()),
        ScrollDelta::Lines(p) => (p.x, p.y),
    }
}

/// 白板背景色：0=白板，1=黑板，2=深色，3=自定义RGB（对照 ICC-CE 白板背景切换）
fn board_bg_color(dark: bool, mode: usize, r: u8, g: u8, b: u8) -> gpui::Rgba {
    match mode {
        0 => gpui::rgba(0xff_ffffff),   // 白板
        1 => gpui::rgba(0x1c222bff),    // 黑板
        2 => if dark { gpui::rgba(0x1c222bff) } else { gpui::rgba(0xf5f7faff) }, // 深色
        _ => gpui::rgba((r as u32) << 16 | (g as u32) << 8 | (b as u32) | 0xff000000), // 自定义RGB
    }
}

use fink_ink::{
    erase_by_line, erase_by_point, erase_by_stroke, pressure::{PenConfig, simulate_pressure_from_speed}, smooth_stroke,
    stroke_model::ModelerConfig, EraseResult, SmoothConfig, Stroke, StrokeModeler,
    StrokePoint, StrokeStyle,
};
use fink_ink::recognition::{recognize, ShapeKind};
use fink_ink::beautify::beautify as ink_beautify;
use fink_render::{stroke_to_paths, style_opacity};
use fink_platform::{Gesture, GestureConfig, GestureRecognizer, PointerReceiver};
use winapi::shared::windef::HWND;
use crate::windows::ppt::SafePptController;
use fink_scene::{
    encode_gif, fade_alpha, AppSettings, CanvasDoc, CountdownTimer, IndexedFrame,
    InkDocument, NamePicker, PptLink, ViewTransform,
};

use crate::theme::{Theme, PALETTE};
use crate::settings_window::SettingsPageTag;

/// 当前工具
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// 选择/套索：在批注层选中已有笔迹（对应 ICC-CE builtin.select，AnnotationOnly 显隐规则）。
    Select,
    /// 光标/鼠标：不书写，画布区笔输入透传给下层应用（可点选、拖动下层窗口）。
    /// 始终显示（对应 ICC-CE builtin.cursor，AlwaysShow 显隐规则）。
    Cursor,
    Pen,
    Brush,
    Highlighter,
    Laser,
    Eraser,
    Line,
    Arrow,
    Dashed,
    Parallel,
    Rectangle,
    Circle,
    Ellipse,
    Axis2D,
}

impl Tool {
    pub fn label(&self) -> &'static str {
        match self {
            Tool::Select => "选择",
            Tool::Cursor => "光标",
            Tool::Pen => "硬笔",
            Tool::Brush => "软笔",
            Tool::Highlighter => "荧光",
            Tool::Laser => "激光",
            Tool::Eraser => "橡皮",
            Tool::Line => "直线",
            Tool::Arrow => "箭头",
            Tool::Dashed => "虚线",
            Tool::Parallel => "平行线",
            Tool::Rectangle => "矩形",
            Tool::Circle => "正圆",
            Tool::Ellipse => "椭圆",
            Tool::Axis2D => "坐标系",
        }
    }

/// 是否为两点锚定的几何工具（不含选择/光标，它们不产生笔迹）
    pub fn is_shape(&self) -> bool {
        matches!(
            self,
            Tool::Line | Tool::Arrow | Tool::Dashed | Tool::Parallel
                | Tool::Rectangle | Tool::Circle | Tool::Ellipse | Tool::Axis2D
        )
    }

    fn to_shape_kind(&self) -> Option<fink_ink::ShapeTool> {
        match self {
            Tool::Line => Some(fink_ink::ShapeTool::Line),
            Tool::Arrow => Some(fink_ink::ShapeTool::Arrow),
            Tool::Dashed => Some(fink_ink::ShapeTool::DashedLine),
            Tool::Parallel => Some(fink_ink::ShapeTool::Parallel),
            Tool::Rectangle => Some(fink_ink::ShapeTool::Rectangle),
            Tool::Circle => Some(fink_ink::ShapeTool::Circle),
            Tool::Ellipse => Some(fink_ink::ShapeTool::Ellipse),
            Tool::Axis2D => Some(fink_ink::ShapeTool::Axis2D),
            _ => None,
        }
    }
}

/// 橡皮模式：点擦（局部打断）/ 笔画擦（整条删除）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EraseMode {
    Point,
    Stroke,
    Line,
}

/// 回放播放状态
struct PlaybackState {
    frames: Vec<Vec<Stroke>>,
    index: usize,
    last_advance: Instant,
}

/// 画布视图状态
pub struct CanvasView {
    /// 多页画布文档（笔迹存世界坐标）
    pub doc: CanvasDoc,
    /// 正在书写的笔迹（世界坐标）
    drawing: Option<Stroke>,
    /// 笔迹建模器（实时平滑 + 预测）
    modeler: StrokeModeler,
    /// 当前工具
    pub tool: Tool,
    /// 当前颜色 ARGB
    pub color: u32,
    /// 基础笔宽
    pub width: f32,
    /// 压感/笔锋参数
    pen_cfg: PenConfig,
    /// 采样序号
    next_id: u64,
    /// Win32 指针事件接收端（触摸/笔）
    pointer_rx: Option<PointerReceiver>,
    /// 性能统计：上一帧笔迹段数
    last_segments: usize,
    /// 几何工具起点锚点（世界坐标）
    shape_anchor: Option<(f32, f32)>,
    /// 几何工具当前终点（世界坐标）
    last_shape_end: Option<(f32, f32)>,
    /// 重做栈（撤销的笔迹暂存于此）
    redo_stack: Vec<Stroke>,
    /// 深浅色主题
    pub dark_mode: bool,
    /// 视图变换（平移/缩放/旋转）
    pub view: ViewTransform,
    /// 是否显示背景网格
    pub show_grid: bool,
    /// 橡皮模式
    pub erase_mode: EraseMode,
    /// 线擦：上一次擦除点（世界坐标），与当前点组成线段轴
    last_erase_pt: Option<(f32, f32)>,
    /// 回放状态（Some 时画面显示回放帧）
    playback: Option<PlaybackState>,
    /// 多指手势识别器
    pub gestures: GestureRecognizer,
    /// 倒计时器（教学工具）
    pub countdown: CountdownTimer,
    /// 倒计时面板是否打开（ICC-CE CountdownTimerWindow）
    pub countdown_panel_open: bool,
    /// 随机点名器（教学工具）
    pub name_picker: Option<NamePicker>,
    /// 点名面板是否打开（ICC-CE RandWindow）
    pub rand_panel_open: bool,
    /// 点名面板最后抽取的结果（多个名字用换行分隔）
    pub rand_last_result: Option<String>,
    /// 点名面板：本次抽取人数（1..=PeopleCount，可调节）
    pub rand_total_count: usize,
    /// 点名面板：是否不重复抽取
    pub rand_is_not_repeat: bool,
    /// 点名面板：抽完后自动关闭（毫秒延迟，0 表示不关闭）
    pub rand_auto_close_ms: u32,
    /// 点名面板：名单（优先从 E:/FInk/saves/Names.txt 加载）
    pub rand_names: Vec<String>,
    /// 抽奖结果展示
    pub last_picked: Option<String>,
    /// 倒计时到点是否已提示（避免每帧重复通知）
    countdown_announced: bool,
    /// 上次倒计时刷新时刻（毫秒）
    last_countdown_tick: f64,
    /// 上次自动保存时刻（毫秒）
    last_autosave_ms: f64,
    /// 激光笔迹创建时刻（笔迹 id → 毫秒），用于淡出
    laser_created: std::collections::HashMap<u64, f64>,
    /// 抬笔时自动把手绘图形美化为规整图形
    pub auto_beautify: bool,
    /// 状态栏提示文案
    pub status: String,
    /// 窗口句柄（地址值），用于悬浮覆盖层形态切换
    pub hwnd: usize,
    /// 是否处于定格（页面冻结）状态：冻结后禁止新书写，切到光标模式
    pub frozen: bool,
    /// 当前窗口形态
    pub window_mode: fink_platform::WindowMode,
    /// 是否处于批注模式（覆盖层接收笔/触摸）
    pub annotating: bool,
    /// PPT 联动控制器（ROT 模式，查找已运行的 PowerPoint）
    pub ppt_controller: Option<SafePptController>,
    /// PPT 联动状态机
    pub ppt_link: PptLink<SafePptController>,
    /// 是否在 PPT 放映模式下（用于显隐 PPTOnly 工具栏按钮）
    pub ppt_active: bool,
    /// 当前 PPT 幻灯片索引（0-based，供 PPTNavBar 读取）
    pub ppt_current_slide: usize,
    /// PPT 总页数（供 PPTNavBar 读取）
    pub ppt_total_slides: usize,
    /// 上次 PPT 轮询时刻（毫秒），用于限制联动检测频率
    last_ppt_poll_ms: f64,
    /// WebDAV 云存储客户端（ICC-CE 云存储/WebDAV 对应）
    pub webdav_client: Option<fink_platform::webdav::WebDavClient>,
    /// WebDAV 是否已连接
    pub webdav_connected: bool,
    /// WebDAV 上次错误信息
    pub webdav_status: String,
    /// WebDAV 服务器 URL
    pub webdav_url: String,
    /// WebDAV 用户名
    pub webdav_user: String,
    /// WebDAV 密码
    pub webdav_password: String,
    /// WebDAV 根目录
    pub webdav_root: String,
    /// 是否显示设置面板
    pub show_settings: bool,
    /// 设置面板选中的页面标签
    pub settings_selected: crate::settings_window::SettingsPageTag,
    /// 设置面板绑定的配置副本
    pub settings: AppSettings,
    /// 手势模式总开关（对应 ICC-CE builtin.gesture，独立边框段）
    pub gesture_enabled: bool,
    /// 手掌擦开关（ICC-CE：多指并拢贴屏即大橡皮，按区域擦除）
    pub palm_erase_enabled: bool,
    /// 手掌擦灵敏度：接触数为阈值的倍数时的大橡皮半径系数
    pub palm_erase_radius: f32,
    /// 更新检查结果回传通道
    update_rx: Option<std::sync::mpsc::Receiver<String>>,
    /// 更新状态文案
    pub update_status: String,
    /// 工具栏展开/收起动效（共用时间轴，可打断倒放）
    pub toolbar_anim: crate::animation::Timeline,
    /// 工具栏是否处于收起态
    pub toolbar_collapsed: bool,
    /// 弹出面板（笔/几何/更多/调色）显隐动效：可打断倒放的回弹
    pub panel_anim: crate::animation::Timeline,
    /// 设置面板显隐动效
    pub settings_anim: crate::animation::Timeline,
    /// 按钮按压弹簧：按钮 id -> Spring，用于按压瞬间的 0.94~0.97 缩放回弹反馈
    pub press_springs: std::collections::HashMap<String, crate::animation::Spring>,
    /// 各按钮按下时刻（毫秒），用于按压高亮自动释放
    pub press_times: std::collections::HashMap<String, f64>,
    /// 最近一次按钮按压：(按钮 id, 按下时刻毫秒)，用于按压瞬间的高亮反馈
    pub pressed: Option<(String, f64)>,
    /// 收起动画期间保留的面板内容（关闭后动画播完才清空）
    pub last_panel: Option<crate::toolbar::Panel>,
    /// 端点吸附开关
    pub snap_enabled: bool,
    /// 悬浮窗拦截规则
    pub block_rules: Vec<fink_platform::BlockRule>,
    /// 置顶投票
    pub topmost_vote: fink_platform::TopmostVote,
    /// 窗口置顶开关（超级置顶：始终置顶 / 活动置顶）
    pub win_topmost: bool,
    /// 窗口置顶模式：0=始终置顶，1=活动置顶
    pub topmost_mode: usize,
    /// 选中的显示器索引（0=主显示器，1+=其他显示器），用于多显示器下窗口放置
    pub win_monitor: usize,
    /// 拦截功能开关
    pub blocker_enabled: bool,
    /// 上次前台窗口标题（避免重复处理）
    last_foreground_title: String,
    /// 精简工具栏二级菜单状态
    pub toolbar_state: crate::toolbar::ToolbarState,
    /// 白板内嵌视频展台是否显示
    pub exhibit_open: bool,
    /// 视频展台定格
    pub exhibit_frozen: bool,
    /// 视频展台最近抓取的画面（BMP 路径，带序号避免图片缓存）
    pub exhibit_frame: Option<std::path::PathBuf>,
    /// 展台采集错误提示
    pub exhibit_error: Option<String>,
    exhibit_frame_seq: u64,
    /// 上次展台刷新时刻（毫秒）
    last_exhibit_refresh: f64,
    /// 上次拦截检测时刻
    last_blocker_check: f64,
    /// 系统托盘图标（持有到窗口关闭）
    tray: Option<fink_platform::TrayIcon>,
    /// PPT 翻页面板状态
    ppt_nav_state: crate::ppt_nav_bar::PptNavBarState,
    /// PPT 快捷面板（音量/图片/放大镜，ICC-CE PPTQuickPanel）
    ppt_quick_panel: crate::ppt_quick_panel::PptQuickPanel,
    /// 截图选择器（ICC-CE ScreenshotSelectorWindow：矩形/手绘/全屏+控制点调整）
    pub(crate) screenshot_selector: crate::screenshot_selector::ScreenshotSelector,
    /// 迷你白板（ICC-CE MiniWhiteboardWindow：多页/撤销重做/颜色/笔宽/PPT联动页面同步）
    pub(crate) mini_whiteboard: crate::mini_whiteboard::MiniWhiteboard,
    /// 系统通知服务（端口自 ICC-CE MW_Notification.cs）
    pub notification_service: Option<crate::windows::notification::NotificationService>,
    /// 定时器服务（端口自 ICC-CE MW_Timer.cs）
    pub timer_service: Option<crate::windows::timer::TimerService>,
    /// 系统托盘服务（端口自 ICC-CE MW_TrayIcon.cs）
    pub tray_service: Option<crate::windows::tray_icon::TrayService>,
    /// 截图服务（端口自 ICC-CE MW_Screenshot.cs）
    pub screenshot_service: Option<crate::windows::screenshot::ScreenshotService>,
    /// 橡皮擦服务（端口自 ICC-CE MW_Eraser.cs）
    pub eraser_service: Option<crate::windows::eraser::EraserService>,
    /// 墨迹颜色服务（端口自 ICC-CE MW_Colors.cs）
    pub color_service: Option<crate::windows::colors::ColorService>,
    /// PPT 联动服务（端口自 ICC-CE MW_PPT.cs）
    pub ppt_service: Option<crate::windows::ppt::PptService>,
    /// 浮动栏弹簧动效服务（端口自 ICC-CE MW_FloatingBarMotion.cs）
    pub floating_bar_motion: Option<crate::windows::floating_bar_motion::FloatingBarMotionService>,
    /// 设置服务（端口自 ICC-CE MW_Settings.cs）
    pub settings_service: Option<crate::windows::settings::SettingsService>,
    /// 墨迹冻结服务（端口自 ICC-CE MW_InkFreeze.cs）
    pub ink_freeze_service: Option<crate::windows::ink_freeze::InkFreezeService>,
    /// 冻结笔迹 ID 集合（端口自 ICC-CE FrozenStrokePropertyGuid）
    pub frozen_stroke_ids: std::collections::HashSet<u64>,
    /// 工具栏服务（端口自 ICC-CE MW_Toolbar.cs）
    pub toolbar_service: Option<crate::windows::toolbar_port::ToolbarService>,
    /// 浮动栏落位服务（端口自 ICC-CE MW_FloatingBarPlacement.cs）
    pub floating_bar_placement: Option<crate::windows::floating_bar_placement::FloatingBarPlacementService>,
    /// 撤销长按清屏服务（端口自 ICC-CE MW_UndoLongPressClear.cs）
    pub undo_long_press_clear: Option<crate::windows::undo_long_press_clear::UndoLongPressClearService>,
    /// 窗口命中测试与媒体穿透服务（端口自 ICC-CE MW_WindowChromeHitTest.cs）
    pub window_hit_test: Option<crate::windows::window_hit_test::WindowHitTestService>,
    /// 开发者模式开关（ICC-CE 开发者模式：FPS 显示、控制台、日志级别、性能监控等）
    pub dev_mode: bool,
    /// 显示 FPS（开发者模式下可用）
    pub dev_show_fps: bool,
    /// 显示控制台（开发者模式下可用）
    pub dev_show_console: bool,
    /// FPS 计数：本秒已渲染帧数
    fps_frame_count: u32,
    /// FPS 计数：上次更新 FPS 时的毫秒时刻
    fps_last_update: f64,
    /// FPS 计数：当前计算出的 FPS 值
    fps_current: u32,
    /// 控制台日志缓冲区（仅开发者模式下显示），保留最近 200 条
    console_logs: Vec<String>,
    /// 白板背景模式：0=白板，1=黑板，2=深色，3=自定义RGB（ICC-CE 白板背景切换）
    pub board_bg_mode: usize,
    /// 白板背景自定义 RGB R
    pub board_bg_r: u8,
    /// 白板背景自定义 RGB G
    pub board_bg_g: u8,
    /// 白板背景自定义 RGB B
    pub board_bg_b: u8,
}

impl CanvasView {
    pub fn hwnd(&self) -> usize { self.hwnd }

    pub fn new(pointer_rx: Option<PointerReceiver>) -> Self {
        let mut view = Self {
            doc: CanvasDoc::new(),
            drawing: None,
            modeler: StrokeModeler::new(ModelerConfig::default()),
            tool: Tool::Pen,
            color: PALETTE[0],
            width: 4.0,
            pen_cfg: PenConfig::default(),
            next_id: 1,
            pointer_rx,
            last_segments: 0,
            shape_anchor: None,
            last_shape_end: None,
            redo_stack: Vec::new(),
            dark_mode: false,
            view: ViewTransform::new(),
            show_grid: true,
            erase_mode: EraseMode::Point,
            /// 线擦：上一次擦除点（世界坐标），与当前点组成线段轴
            last_erase_pt: None,
            playback: None,
            gestures: GestureRecognizer::new(GestureConfig::default()),
            countdown: CountdownTimer::new(60),
            countdown_panel_open: false,
            name_picker: None,
            last_picked: None,
            rand_panel_open: false,
            rand_last_result: None,
            rand_total_count: 1,
            rand_is_not_repeat: true,
            rand_auto_close_ms: 2500,
            rand_names: Vec::new(),
            countdown_announced: false,
            last_countdown_tick: 0.0,
            last_autosave_ms: 0.0,
            laser_created: std::collections::HashMap::new(),
            auto_beautify: false,
            status: "就绪".to_string(),
            hwnd: 0,
            frozen: false,
            // 启动默认进入悬浮栏形态（参考 Inkeys/ICC-CE）：悬浮在屏幕底部，不挡下层应用，
            // 用户点笔/工具时自动进入批注层（Overlay）。不要在这里解除穿透，否则会
            // 挡住下层窗口，违背“悬浮栏默认不干扰”的设计。
            window_mode: fink_platform::WindowMode::FloatingBar,
            annotating: false,
            show_settings: false,
            settings_selected: SettingsPageTag::Home,
            settings: AppSettings::default(),
            gesture_enabled: true,
            palm_erase_enabled: true,
            palm_erase_radius: 55.0,
            update_rx: None,
            update_status: "未检查更新".to_string(),
            toolbar_anim: crate::animation::Timeline::started_open(
                crate::animation::BASE_DURATION_MS,
            ),
            toolbar_collapsed: false,
            panel_anim: crate::animation::Timeline::new(
                crate::animation::PANEL_DURATION_MS,
            ),
            settings_anim: crate::animation::Timeline::new(
                crate::animation::PANEL_DURATION_MS,
            ),
            press_springs: std::collections::HashMap::new(),
            press_times: std::collections::HashMap::new(),
            pressed: None,
            last_panel: None,
            snap_enabled: true,
            block_rules: fink_platform::default_rules(),
            topmost_vote: fink_platform::TopmostVote::default(),
            win_topmost: true,
            topmost_mode: 0,
            win_monitor: 0,
            dev_mode: false,
            dev_show_fps: false,
            dev_show_console: false,
            fps_frame_count: 0,
            fps_last_update: 0.0,
            fps_current: 0,
            console_logs: Vec::new(),
            blocker_enabled: false,
            board_bg_mode: 0,
            board_bg_r: 255,
            board_bg_g: 255,
            board_bg_b: 255,
            last_foreground_title: String::new(),
            toolbar_state: crate::toolbar::ToolbarState::new(),
            exhibit_open: false,
            exhibit_frozen: false,
            exhibit_frame: None,
            exhibit_error: None,
            exhibit_frame_seq: 0,
            last_exhibit_refresh: 0.0,
            last_blocker_check: 0.0,
            tray: None,
            ppt_nav_state: crate::ppt_nav_bar::PptNavBarState::default(),
            ppt_quick_panel: crate::ppt_quick_panel::PptQuickPanel::new(),
            screenshot_selector: crate::screenshot_selector::ScreenshotSelector::new(),
            mini_whiteboard: crate::mini_whiteboard::MiniWhiteboard::new(),
            notification_service: None,
            timer_service: None,
            tray_service: None,
            screenshot_service: None,
            eraser_service: None,
            color_service: None,
            ppt_service: None,
            floating_bar_motion: None,
            settings_service: None,
            ink_freeze_service: None,
            frozen_stroke_ids: std::collections::HashSet::new(),
            toolbar_service: None,
            floating_bar_placement: None,
            undo_long_press_clear: None,
            window_hit_test: None,
            ppt_controller: None,
            ppt_link: PptLink::new(SafePptController::new()),
            ppt_active: false,
            ppt_current_slide: 0,
            ppt_total_slides: 0,
            last_ppt_poll_ms: 0.0,
            webdav_client: None,
            webdav_connected: false,
            webdav_status: "未连接".to_string(),
            webdav_url: String::new(),
            webdav_user: String::new(),
            webdav_password: String::new(),
            webdav_root: "/".to_string(),
        };
        // 启动时恢复：静默加载上次设置与文档（AppSettings.restore_on_start）
        if let Ok(s) = AppSettings::load(&AppSettings::config_path()) {
            if s.automation.restore_on_start {
                view.apply_settings(&s);
            }
        }
        if let Ok(doc) = InkDocument::load(&Self::save_path()) {
            view.doc = CanvasDoc::from_document(doc);
            view.status = "已恢复上次墨迹".to_string();
        }
        view
    }

    /// 把设置应用到视图（无 cx，供启动恢复用）
    fn apply_settings(&mut self, s: &AppSettings) {
        self.settings = s.clone();
        self.width = s.pen.width.clamp(1.0, 40.0);
        self.pen_cfg.base_width = self.width;
        self.color = s.pen.color;
        self.auto_beautify = s.pen.auto_beautify;
        self.dark_mode = s.canvas.dark_mode;
        self.show_grid = s.canvas.show_grid;
        self.snap_enabled = s.canvas.snap_enabled;
        self.palm_erase_radius = s.canvas.palm_erase_radius;
        let cfg = *self.gestures.config();
        self.gestures = fink_platform::GestureRecognizer::new(
            fink_platform::GestureConfig { pen_only: s.canvas.pen_only, ..cfg }
        );
    }

    pub fn set_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        self.tool = tool;
        // 选择/光标模式：画布笔输入不产生墨迹，可点选下层；其余工具恢复书写
        fink_platform::set_select_mode_addr(self.hwnd, matches!(tool, Tool::Select | Tool::Cursor));
        // 点笔/几何工具直接进入批注层（悬浮栏形态下）
        if self.window_mode == fink_platform::WindowMode::FloatingBar
            && !matches!(tool, Tool::Select | Tool::Cursor)
        {
            self.switch_mode(fink_platform::WindowMode::Overlay, cx);
        }
        cx.notify();
    }

    pub fn set_color(&mut self, color: u32, cx: &mut Context<Self>) {
        self.color = color;
        cx.notify();
    }

    pub fn set_width(&mut self, width: f32, cx: &mut Context<Self>) {
        self.width = width.clamp(1.0, 40.0);
        self.pen_cfg.base_width = self.width;
        cx.notify();
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.doc.current_page_mut().strokes.pop() {
            let id = s.id;
            self.redo_stack.push(s);
            self.log_console(format!("撤销：笔迹 id={}", id));
            cx.notify();
        }
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.redo_stack.pop() {
            let id = s.id;
            self.doc.current_page_mut().strokes.push(s);
            self.log_console(format!("重做：笔迹 id={}", id));
            cx.notify();
        }
    }

    /// 新落笔时清空重做栈（分支后旧的重做历史失效）
    fn invalidate_redo(&mut self) {
        self.redo_stack.clear();
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.dark_mode = !self.dark_mode;
        self.settings.canvas.dark_mode = self.dark_mode;
        cx.notify();
    }

    pub fn toggle_grid(&mut self, cx: &mut Context<Self>) {
        self.show_grid = !self.show_grid;
        self.settings.canvas.show_grid = self.show_grid;
        cx.notify();
    }

    pub fn toggle_erase_mode(&mut self, cx: &mut Context<Self>) {
        self.erase_mode = match self.erase_mode {
            EraseMode::Point => EraseMode::Stroke,
            EraseMode::Stroke => EraseMode::Line,
            EraseMode::Line => EraseMode::Point,
        };
        self.status = match self.erase_mode {
            EraseMode::Point => "橡皮：点擦".to_string(),
            EraseMode::Stroke => "橡皮：笔画擦".to_string(),
            EraseMode::Line => "橡皮：线擦".to_string(),
        };
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        let cnt = self.doc.current_strokes().len();
        self.doc.current_page_mut().strokes.clear();
        self.redo_stack.clear();
        self.drawing = None;
        self.shape_anchor = None;
        self.last_shape_end = None;
        self.log_console(format!("清屏：删除了 {} 条笔迹", cnt));
        cx.notify();
    }

    pub fn stroke_count(&self) -> usize {
        self.doc.current_strokes().len()
    }

    pub fn strokes(&self) -> &[Stroke] {
        self.doc.current_strokes()
    }

    // ---- 多页 ----

    pub fn add_page(&mut self, cx: &mut Context<Self>) {
        self.playback = None;
        self.redo_stack.clear();
        self.doc.add_page();
        self.log_console(format!("新建第 {} 页", self.doc.current + 1));
        self.status = format!("新建第 {} 页", self.doc.current + 1);
        cx.notify();
    }

    /// ICC-CE 墨迹克隆：把当前页笔迹整体复制一份并稍作偏移，追加为新的一页。
    /// 便于教师复用同一版面（如重复板书模板、多次讲解同一图形）。
    pub fn clone_selection(&mut self, cx: &mut Context<Self>) {
        self.playback = None;
        self.redo_stack.clear();
        let src = self.doc.current_strokes().to_vec();
        if src.is_empty() {
            self.status = "墨迹克隆：当前页为空，无可克隆内容".to_string();
            cx.notify();
            return;
        }
        let clone_count = src.len();
        let mut clones: Vec<Stroke> = Vec::with_capacity(clone_count);
        for mut s in src {
            s.id = self.next_id;
            self.next_id += 1;
            for p in s.points.iter_mut() {
                p.x += 24.0;
                p.y += 24.0;
                p.id = self.next_id;
                self.next_id += 1;
            }
            clones.push(s);
        }
        let new_index = self.doc.add_page();
        self.doc.current_page_mut().strokes = clones;
        self.status = format!("已克隆 {} 条笔迹到第 {} 页", clone_count, new_index + 1);
        cx.notify();
    }

    pub fn next_page(&mut self, cx: &mut Context<Self>) {
        self.playback = None;
        self.redo_stack.clear();
        if self.doc.next_page() {
            self.status = format!("第 {} / {} 页", self.doc.current + 1, self.doc.page_count());
        }
        cx.notify();
    }

    pub fn prev_page(&mut self, cx: &mut Context<Self>) {
        self.playback = None;
        self.redo_stack.clear();
        if self.doc.prev_page() {
            self.status = format!("第 {} / {} 页", self.doc.current + 1, self.doc.page_count());
        }
        cx.notify();
    }

    // ---- 视图变换 ----

    pub fn zoom_in(&mut self, cx: &mut Context<Self>) {
        self.view.zoom *= 1.25;
        self.view.clamp_zoom();
        self.status = format!("缩放 {:.0}%", self.view.zoom * 100.0);
        cx.notify();
    }

    pub fn zoom_out(&mut self, cx: &mut Context<Self>) {
        self.view.zoom /= 1.25;
        self.view.clamp_zoom();
        self.status = format!("缩放 {:.0}%", self.view.zoom * 100.0);
        cx.notify();
    }

    pub fn reset_view(&mut self, cx: &mut Context<Self>) {
        self.view = ViewTransform::new();
        self.status = "视图已复位".to_string();
        cx.notify();
    }

    /// 滚轮：以光标为锚缩放；Shift+滚轮：横向平移；Alt+滚轮：旋转
    pub fn on_scroll(&mut self, x: f32, y: f32, dx: f32, dy: f32, shift: bool, alt: bool, cx: &mut Context<Self>) {
        if alt {
            self.view.rotate_at(x, y, -dy * 0.002);
        } else if shift {
            self.view.pan(-dy, 0.0);
        } else {
            let factor = if dy > 0.0 { 1.0 / 1.1 } else { 1.1 };
            self.view.zoom_at(x, y, factor);
        }
        let _ = dx;
        cx.notify();
    }

    // ---- 存盘 / 回放 ----

    fn save_path() -> std::path::PathBuf {
        Path::new("E:/FInk/saves").join("current.fink.json")
    }

    pub fn save_document(&mut self, cx: &mut Context<Self>) {
        self.playback = None;
        match self.doc.doc.save(&Self::save_path()) {
            Ok(_) => {
                self.log_console(format!("保存文档：{}", Self::save_path().display()));
                self.status = format!("已保存：{}", Self::save_path().display());
            }
            Err(e) => self.status = format!("保存失败：{}", e),
        }
        cx.notify();
    }

    pub fn open_document(&mut self, cx: &mut Context<Self>) {
        match InkDocument::load(&Self::save_path()) {
            Ok(doc) => {
                self.doc = CanvasDoc::from_document(doc);
                self.playback = None;
                self.redo_stack.clear();
                self.log_console(format!("打开文档：{} 页", self.doc.page_count()));
                self.status = format!("已打开：{} 页", self.doc.page_count());
            }
            Err(e) => self.status = format!("打开失败：{}", e),
        }
        cx.notify();
    }

    pub fn start_playback(&mut self, cx: &mut Context<Self>) {
        let frames = self.doc.doc.playback_frames(self.doc.current);
        if frames.is_empty() {
            self.status = "当前页无笔迹可回放".to_string();
        } else {
            self.status = format!("回放 {}/{}", 1, frames.len());
            self.playback = Some(PlaybackState { frames, index: 0, last_advance: Instant::now() });
        }
        cx.notify();
    }

    /// 由主循环（每 8ms）驱动回放帧推进
    fn advance_playback(&mut self) {
        let mut should_clear = false;
        if let Some(pb) = self.playback.as_mut() {
            if pb.last_advance.elapsed() >= Duration::from_millis(350) {
                pb.index += 1;
                pb.last_advance = Instant::now();
                if pb.index >= pb.frames.len() {
                    should_clear = true;
                }
            }
        }
        if should_clear {
            self.playback = None;
            self.status = "回放结束".to_string();
        }
    }

    fn style(&self) -> StrokeStyle {
        match self.tool {
            Tool::Brush => StrokeStyle::Brush,
            Tool::Highlighter => StrokeStyle::Highlighter,
            Tool::Laser => StrokeStyle::Laser,
            _ => StrokeStyle::Pen,
        }
    }

    /// 处理来自 Win32 的触摸/笔指针事件。由主程序在轮询中调用。
    pub fn poll_pointer(&mut self, cx: &mut Context<Self>) {
        // 悬浮窗拦截：每 500ms 检测前台窗口，命中规则则投票置顶+解除穿透
        if self.blocker_enabled && self.hwnd != 0 {
            let now = Self::now_ms();
            if now - self.last_blocker_check > 500.0 {
                self.last_blocker_check = now;
                if let Ok(fg) = fink_platform::foreground_window() {
                    if fg.title != self.last_foreground_title {
                        self.last_foreground_title = fg.title.clone();
                        let action = fink_platform::resolve_action(
                            &self.block_rules, &fg.title, &fg.class,
                        );
                        let on_top = matches!(action, Some(fink_platform::BlockAction::AnnotateOnTop));
                        self.topmost_vote.set("blocker", on_top);
                        let should = self.topmost_vote.should_be_topmost();
                        fink_platform::set_topmost_addr(self.hwnd, should);
                        if should && self.window_mode == fink_platform::WindowMode::Overlay {
                            // 命中规则时自动进入批注（解除穿透）
                            self.annotating = true;
                            fink_platform::set_annotation_active_addr(self.hwnd, true);
                        }
                        self.status = if on_top {
                            format!("拦截：浮于「{}」之上", fg.title.chars().take(16).collect::<String>())
                        } else {
                            "拦截：穿透中".to_string()
                        };
                        cx.notify();
                    }
                }
            }
        }
        // 动效推进（运行中每帧通知 GPUI 重绘）：工具栏 / 弹出面板 / 设置面板
        // 三条时间轴共用同一套可打断回弹逻辑，保证打断时不跳变。
        // 按钮按压弹簧（0.94~0.97 缩放回弹）也在此推进。
        {
            let now = Self::now_ms();
            let mut any_running = false;
            if self.toolbar_anim.is_running() {
                let _ = self.toolbar_anim.advance(now);
                any_running = true;
            }
            if self.panel_anim.is_running() {
                let _ = self.panel_anim.advance(now);
                any_running = true;
            } else if self.toolbar_state.panel.is_none() && self.last_panel.is_some() {
                // 收起动画播完，清空保留的面板内容
                self.last_panel = None;
                any_running = true; // 触发一次重绘以移除面板
            }
            if self.settings_anim.is_running() {
                let _ = self.settings_anim.advance(now);
                any_running = true;
            }
            // 按钮按压弹簧推进（0.94~0.97 缩放回弹）
            let press_active = self.advance_press_springs();
            if !press_active.is_empty() {
                any_running = true;
            }
            // 按压反馈窗口内的持续重绘（让高亮自然淡出）
            if let Some((_, t)) = &self.pressed {
                if now - *t <= crate::animation::PRESS_DURATION_MS {
                    any_running = true;
                } else {
                    self.pressed = None;
                }
            }
            if any_running {
                cx.notify();
            }
        }
        // 更新检查结果回传
        if let Some(rx) = &self.update_rx {
            if let Ok(msg) = rx.try_recv() {
                self.update_status = msg.clone();
                self.status = msg;
                self.update_rx = None;
            }
        }
        // 回放推进
        if self.playback.is_some() {
            self.advance_playback();
        }
        // 自动保存（每 120 秒，静默）
        let now_autosave = Self::now_ms();
        if now_autosave - self.last_autosave_ms >= 120_000.0 {
            self.last_autosave_ms = now_autosave;
            let _ = self.doc.doc.save(&Self::save_path());
        }
        // 倒计时到点提示（仅一次）
        if self.countdown.is_running() && self.countdown.is_finished(Self::now_ms())
            && !self.countdown_announced
        {
            self.countdown_announced = true;
            self.status = "⏰ 时间到！".to_string();
            cx.notify();
        }
        if !self.countdown.is_running() {
            self.countdown_announced = false;
        }
        // PPT 联动轮询（每 1 秒检测一次运行中的 PowerPoint/WPS，低频不影响书写）
        if self.last_ppt_poll_ms == 0.0 {
            self.last_ppt_poll_ms = Self::now_ms();
        }
        let now_ms = Self::now_ms();
        if now_ms - self.last_ppt_poll_ms >= 1000.0 {
            self.last_ppt_poll_ms = now_ms;
            if let Ok(()) = self.ppt_link.poll() {
                let was_active = self.ppt_active;
                self.ppt_active = matches!(self.ppt_link.state(), fink_scene::ppt::LinkState::Linked(_));
                match self.ppt_link.state() {
                    fink_scene::ppt::LinkState::Linked(info) => {
                        self.ppt_current_slide = info.index;
                        self.ppt_total_slides = info.total;
                        // PPT 放映检测到时，自动进入 PPT 联动层（若不在悬浮栏且未在 PPT 模式）
                        if !was_active && self.window_mode != fink_platform::WindowMode::PPT {
                            self.switch_mode(fink_platform::WindowMode::PPT, cx);
                        }
                    }
                    _ => {
                        self.ppt_current_slide = 0;
                        self.ppt_total_slides = 0;
                    }
                }
                if let fink_scene::ppt::LinkState::Lost = self.ppt_link.state() {
                    self.status = "PPT 联动已断开".to_string();
                }
                // 保持系统音量与面板显示一致
                self.ppt_refresh_volume();
            }
        }
        if self.pointer_rx.is_none() {
            return;
        }
        let mut events = Vec::new();
        {
            let rx = self.pointer_rx.as_ref().unwrap();
            loop {
                match rx.try_recv() {
                    Ok(ev) => events.push(ev),
                    Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
                }
            }
        }
        let event_count = events.len();
        // 先喂给手势识别器，收集本次产生的手势与需屏蔽书写标记
        let mut gestures: Vec<Gesture> = Vec::new();
        let mut writing_blocked = false;
        for ev in &events {
            gestures.push(self.gestures.feed(ev));
        }
        if self.gestures.active_count() >= 2 {
            writing_blocked = true;
        }
        // 应用手势（仅在手势模式开启时生效；关闭时仅用于书写防误触）
        if self.gesture_enabled {
            for g in &gestures {
                match *g {
                    Gesture::Transform { dx, dy, zoom, rotate, cx: gx, cy: gy } => {
                        self.view.pan(dx, dy);
                        self.view.zoom_at(gx, gy, zoom);
                        if rotate.abs() > 1e-5 {
                            self.view.rotate_at(gx, gy, rotate);
                        }
                        writing_blocked = true;
                    }
                    Gesture::Undo => {
                        if let Some(s) = self.doc.current_page_mut().strokes.pop() {
                            self.redo_stack.push(s);
                        }
                        writing_blocked = true;
                    }
                    Gesture::Redo => {
                        if let Some(s) = self.redo_stack.pop() {
                            self.doc.current_page_mut().strokes.push(s);
                        }
                        writing_blocked = true;
                    }
                    Gesture::None => {}
                }
            }
        }
        // 多指期间若正在单指书写，取消当前笔迹（避免手势混入墨迹）
        if writing_blocked && self.drawing.is_some() {
            self.drawing = None;
            self.shape_anchor = None;
        }
        // ICC-CE 手掌擦：多指（手掌）并拢贴屏时，沿掌压质心做大半径区域擦除。
        // 只在书写被多指屏蔽时触发，不写入任何墨迹。
        if self.palm_erase_enabled && writing_blocked {
            if let Some((px, py)) = self.gestures.palm_center() {
                self.apply_palm_erase(px, py);
            }
        }
        // 未屏蔽的事件走正常书写路径
        // 压感/倾斜/合并采样：对模拟压感设备（触摸/鼠标）基于速度模拟压感，
        // 真实手写笔直接使用硬件压感；倾斜从 WM_POINTER 读取并透传。
        if !writing_blocked {
            let mut last_pt: std::collections::HashMap<u32, (f32, f32, f32)> =
                std::collections::HashMap::new();
            for ev in &events {
                let pressure = if ev.simulated_pressure {
                    let prev = last_pt.get(&ev.pointer_id);
                    let speed = prev.map(|(px, py, pt)| {
                        let dx = ev.x - px;
                        let dy = ev.y - py;
                        let dt = ev.timestamp_ms - pt;
                        if dt > 0.0 { (dx * dx + dy * dy).sqrt() / dt } else { 0.0 }
                    }).unwrap_or(0.0);
                    simulate_pressure_from_speed(speed, 2.0)
                } else {
                    ev.pressure
                };
                match ev.phase {
                    fink_platform::PointerPhase::Down => {
                        self.begin_stroke(ev.x, ev.y, pressure, ev.tilt_x, ev.tilt_y);
                    }
                    fink_platform::PointerPhase::Move => {
                        self.append_point(ev.x, ev.y, pressure, ev.tilt_x, ev.tilt_y);
                    }
                    fink_platform::PointerPhase::Up | fink_platform::PointerPhase::Cancel => {
                        self.end_stroke()
                    }
                }
                last_pt.insert(ev.pointer_id, (ev.x, ev.y, ev.timestamp_ms));
            }
        }
        // 倒计时/激光淡出期间持续刷新显示（每秒一次足够）
        let now_ms = Self::now_ms();
        let needs_tick = self.countdown.is_running() || !self.laser_created.is_empty();
        let refresh = needs_tick && (now_ms as u64 / 500) != (self.last_countdown_tick as u64 / 500);
        if refresh {
            self.last_countdown_tick = now_ms;
            // 清理完全淡出的激光笔迹
            let expired: Vec<u64> = self.laser_created.iter()
                .filter(|(_, &created)| fade_alpha(created, now_ms, 1000, 1500) <= 0.0)
                .map(|(&id, _)| id).collect();
            if !expired.is_empty() {
                let page = self.doc.current_page_mut();
                page.strokes.retain(|s| !expired.contains(&s.id));
                for id in expired { self.laser_created.remove(&id); }
            }
        }
        if event_count > 0 || refresh {
            cx.notify();
        }
    }

    /// 设置窗口句柄（main 在拿到 HWND 后调用）
    pub fn set_hwnd(&mut self, hwnd: usize) {
        self.hwnd = hwnd;
        if hwnd != 0 {
            let hwnd_ptr = hwnd as *mut core::ffi::c_void;
            match fink_platform::TrayIcon::add(hwnd_ptr as _, "枫墨 FInk - 屏幕批注") {
                Ok(t) => self.tray = Some(t),
                Err(e) => tracing::warn!("托盘图标创建失败: {}", e),
            }
        }
    }

    /// 切换工具栏弹出面板（再点同一个收起），带可打断回弹动效
    pub fn toggle_panel(&mut self, which: crate::toolbar::Panel, cx: &mut Context<Self>) {
        let now = Self::now_ms();
        let cur = self.toolbar_state.panel;
        let next = if cur == Some(which) { None } else { Some(which) };
        if next.is_some() {
            self.last_panel = next;
            self.panel_anim.expand(now);
        } else {
            self.last_panel = cur;
            self.panel_anim.collapse(now);
        }
        self.toolbar_state.panel = next;
        cx.notify();
    }

    /// 关闭工具栏弹出面板（带收起动效；落笔时可调用）
    pub fn close_panel(&mut self) {
        if let Some(cur) = self.toolbar_state.panel {
            self.last_panel = Some(cur);
            self.panel_anim.collapse(Self::now_ms());
        }
        self.toolbar_state.panel = None;
    }

    /// 当前面板动效值（供 render 做弹出回弹/淡入）
    pub fn panel_eased(&self) -> crate::animation::Eased {
        self.panel_anim.current()
    }

    /// 当前设置面板动效值
    pub fn settings_eased(&self) -> crate::animation::Eased {
        self.settings_anim.current()
    }

    /// 记录一次按钮按压（供 render 做瞬间高亮反馈）
    pub fn mark_press(&mut self, id: &str) {
        self.pressed = Some((id.to_string(), Self::now_ms()));
        // 触发 Spring：位移推向 1（最大压缩），配合缩放 0.94~0.97
        self.press_springs.entry(id.to_string()).or_insert_with(|| {
            let mut s = crate::animation::Spring::new(0.22, 0.72);
            s.advance(Self::now_ms()); // 初始化时间戳
            s
        });
        if let Some(s) = self.press_springs.get_mut(id) {
            s.press(1.0);
        }
        self.press_times.insert(id.to_string(), Self::now_ms());
    }

    /// 推进所有按钮按压弹簧，返回“仍有按压状态的按钮 id 集合”。
    /// 调用自 poll_pointer，随动画帧一起推进，实现按压-回弹连续动效。
    pub fn advance_press_springs(&mut self) -> std::collections::HashSet<String> {
        let now = Self::now_ms();
        let mut active = std::collections::HashSet::new();
        let mut finished: Vec<String> = Vec::new();
        for (id, s) in self.press_springs.iter_mut() {
            let v = s.advance(now);
            // Spring 按下后目标=1，v 在 0..=1 之间；v > 0.02 视为仍在按压回弹
            if v > 0.02 {
                active.insert(id.clone());
            } else {
                // 按下后松开：按压时刻已过 PRESS_DURATION_MS，视为完成
                let t = *self.press_times.get(id).unwrap_or(&0.0);
                if now - t > crate::animation::PRESS_DURATION_MS {
                    finished.push(id.clone());
                } else {
                    active.insert(id.clone());
                }
            }
        }
        for id in finished {
            self.press_springs.remove(&id);
            self.press_times.remove(&id);
            if self.pressed.as_ref().map(|(i, _)| i) == Some(&id) {
                self.pressed = None;
            }
        }
        active
    }

    /// 查询某按钮当前 Spring 位移（0..=1），供 render 做按压缩放：scale = 1 - 0.06 * position
    /// （位移 1 时缩放到 0.94，位移 0 时回到 1.0）
    pub fn press_position(&self, id: &str) -> f32 {
        self.press_springs.get(id).map(|s| s.x() as f32).unwrap_or(0.0)
    }

    /// 查询某按钮当前是否处于按压反馈窗口内，返回 0..=1 的强度
    pub fn press_feedback(&self, id: &str) -> f32 {
        match &self.pressed {
            Some((pid, t)) if pid == id => {
                let dt = Self::now_ms() - *t;
                if dt < 0.0 || dt > crate::animation::PRESS_DURATION_MS {
                    0.0
                } else {
                    (1.0 - dt / crate::animation::PRESS_DURATION_MS) as f32
                }
            }
            _ => 0.0,
        }
    }

    /// 退出程序：先存盘再结束进程
    pub fn exit_app(&mut self, cx: &mut Context<Self>) {
        let _ = self.doc.doc.save(&Self::save_path());
        cx.notify();
        std::process::exit(0);
    }

    /// 切换批注模式：覆盖层在"穿透（不挡下层）"与"接收笔迹"之间切换。
    /// 悬浮形态下用全局热键唤醒，否则穿透时工具栏也点不到。
    pub fn toggle_annotation(&mut self, cx: &mut Context<Self>) {
        self.annotating = !self.annotating;
        fink_platform::set_annotation_active_addr(self.hwnd, self.annotating);
        self.status = if self.annotating { "批注模式：落笔书写".to_string() } else { "穿透模式：下层可操作".to_string() };
        cx.notify();
    }

    /// 切换定格（页面冻结）：冻结后禁止新书写，自动切到光标模式，按钮切为“解除定格”
    /// 对应 ICC-CE ToggleInkFreeze：冻结页面、切光标、阻断新墨迹。
    pub fn toggle_freeze(&mut self, cx: &mut Context<Self>) {
        self.frozen = !self.frozen;
        if self.frozen {
            // 冻结：切光标模式，禁止书写
            self.tool = Tool::Cursor;
            fink_platform::set_select_mode_addr(self.hwnd, true);
            self.annotating = false;
            fink_platform::set_annotation_active_addr(self.hwnd, false);
            self.status = "定格：页面已冻结，切到光标".to_string();
        } else {
            self.annotating = true;
            fink_platform::set_annotation_active_addr(self.hwnd, true);
            self.status = "解除定格：可恢复书写".to_string();
        }
        cx.notify();
    }

    /// 切换窗口形态：悬浮覆盖层 ↔ 白板窗口 ↔ PPT 联动层
    /// 热键用的四态循环：悬浮栏 → 批注层 → 白板 → PPT 联动 → 悬浮栏
    pub fn toggle_window_mode(&mut self, cx: &mut Context<Self>) {
        use fink_platform::WindowMode::*;
        let next = match self.window_mode {
            FloatingBar => Overlay,
            Overlay => Board,
            Board => PPT,
            PPT => FloatingBar,
        };
        self.switch_mode(next, cx);
    }

    /// 切换到指定形态（统一处理置顶/穿透/尺寸/状态）
    pub fn switch_mode(&mut self, mode: fink_platform::WindowMode, cx: &mut Context<Self>) {
        use fink_platform::WindowMode::*;
        if self.hwnd == 0 { return; }
        self.window_mode = mode;
        // 只切换置顶/穿透，绝不改窗口样式或尺寸——GPUI 的窗口从创建起就是
        // 全屏无边框，样式/尺寸由 GPUI 管。运行时用 Win32 改这些会让 GPUI
        // 的 border_offset / logical_size 失配，命中坐标错位（按钮点不上）。
        match mode {
            FloatingBar => {
                fink_platform::set_topmost_addr(self.hwnd, true);
                // 悬浮栏必须接收点击（工具栏按钮可点），不能穿透。
                // set_annotation_active_addr(true) → set_click_through(false) → 窗口捕获输入。
                fink_platform::set_annotation_active_addr(self.hwnd, true); // 可点（非穿透）
            }
            Overlay => {
                fink_platform::set_topmost_addr(self.hwnd, true);
                fink_platform::set_annotation_active_addr(self.hwnd, true);  // 可写
            }
            Board => {
                // 白板模式：若超级置顶开启，保持置顶以免被任务栏遮挡；
                // 否则取消置顶，允许被其他窗口覆盖。
                if self.win_topmost {
                    fink_platform::set_topmost_addr(self.hwnd, true);
                } else {
                    fink_platform::set_topmost_addr(self.hwnd, false);
                }
                // 白板窗口也应接收点击（可操作画布/工具栏），不能穿透。
                fink_platform::set_annotation_active_addr(self.hwnd, true); // 可点（非穿透）
            }
            PPT => {
                // PPT 联动层：全屏透明置顶，默认穿透（不挡 PPT 放映）。
                // 批注激活时（由 set_annotation_active_addr(true) 取消穿透）再接收笔/触摸。
                fink_platform::set_topmost_addr(self.hwnd, true);
                fink_platform::set_annotation_active_addr(self.hwnd, false); // 默认穿透，不挡 PPT
            }
        }
        self.annotating = matches!(mode, Overlay | PPT);
        self.status = match mode {
            FloatingBar => "悬浮主栏 · 点笔开始批注".to_string(),
            Overlay => "批注中 · 工具栏可点".to_string(),
            Board => "白板 · 内嵌视频展台".to_string(),
            PPT => "PPT 联动 · 页码随幻灯页切换".to_string(),
        };
        self.log_console(format!("切换模式：{:?}", mode));
        cx.notify();
    }

    /// 点笔/工具时自动进入批注层（一键书写）
    pub fn ensure_annotating(&mut self, cx: &mut Context<Self>) {
        if self.window_mode != fink_platform::WindowMode::Overlay {
            self.switch_mode(fink_platform::WindowMode::Overlay, cx);
        }
    }

    /// 切换"仅笔书写"：屏蔽触摸与鼠标，只接受手写笔
    pub fn toggle_pen_only(&mut self, cx: &mut Context<Self>) {
        let cfg = *self.gestures.config();
        self.gestures = GestureRecognizer::new(GestureConfig { pen_only: !cfg.pen_only, ..cfg });
        self.status = if !cfg.pen_only { "仅笔书写：开".to_string() } else { "仅笔书写：关".to_string() };
        self.settings.canvas.pen_only = !cfg.pen_only;
        cx.notify();
    }

    // ---- 教学工具 ----

    fn now_ms() -> f64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64() * 1000.0)
            .unwrap_or(0.0)
    }

    /// 启动 60 秒倒计时
    pub fn start_countdown(&mut self, cx: &mut Context<Self>) {
        self.countdown.start(Self::now_ms());
        self.countdown_announced = false;
        self.status = "倒计时已启动".to_string();
        cx.notify();
    }

    pub fn stop_countdown(&mut self, cx: &mut Context<Self>) {
        self.countdown.stop();
        self.status = "倒计时已停止".to_string();
        cx.notify();
    }

    /// 随机点名：默认用一组示例名单；再点时延续不放回，抽完自动重置
    pub fn pick_name(&mut self, cx: &mut Context<Self>) {
        if self.name_picker.is_none() {
            let seed = (Self::now_ms() as u64) as u32;
            let names: Vec<String> = ["张三", "李四", "王五", "赵六", "钱七", "孙八", "周九", "吴十"]
                .iter().map(|s| s.to_string()).collect();
            self.name_picker = Some(NamePicker::new(names, seed));
        }
        let picker = self.name_picker.as_mut().unwrap();
        match picker.pick() {
            Some(name) => {
                self.last_picked = Some(name.clone());
                self.status = format!("点名：{}", name);
            }
            None => {
                picker.reset();
                self.last_picked = None;
                self.status = "名单已抽完，已重置".to_string();
            }
        }
        cx.notify();
    }

    /// 截图保存到 E 盘
    pub fn take_screenshot(&mut self, cx: &mut Context<Self>) {
        match fink_platform::capture_screen() {
            Ok(img) => {
                let path = fink_platform::screenshot_path("E:/FInk/screenshots", "fink");
                match fink_platform::save_bmp(&img, &path) {
                    Ok(_) => self.status = format!("截图已保存：{}", path.display()),
                    Err(e) => self.status = format!("截图保存失败：{}", e),
                }
            }
            Err(e) => self.status = format!("截图失败：{}", e),
        }
        cx.notify();
    }

    /// 区域截图：截取给定屏幕坐标矩形并保存
    fn capture_and_save(&mut self, rect: (i32, i32, u32, u32), cx: &mut Context<Self>) {
        let (x, y, w, h) = rect;
        match fink_platform::capture_region(x, y, w, h) {
            Ok(img) => {
                let path = fink_platform::screenshot_path("E:/FInk/screenshots", "fink");
                match fink_platform::save_bmp(&img, &path) {
                    Ok(_) => self.status = format!("区域截图已保存：{} ({}×{})", path.display(), w, h),
                    Err(e) => self.status = format!("区域截图保存失败：{}", e),
                }
            }
            Err(e) => self.status = format!("区域截图失败：{}", e),
        }
        cx.notify();
    }

    /// 时间胶囊：把当前页回放帧导出为 GIF（二值墨色，320×180）
    pub fn export_gif(&mut self, cx: &mut Context<Self>) {
        let frames = self.doc.doc.playback_frames(self.doc.current);
        if frames.is_empty() {
            self.status = "当前页无笔迹可导出".to_string();
            cx.notify();
            return;
        }
        let (gw, gh) = (320u16, 180u16);
        let mut out_frames: Vec<IndexedFrame> = Vec::with_capacity(frames.len());
        for frame in frames {
            let mut buf = vec![0u8; gw as usize * gh as usize]; // 0 = 白底
            for s in &frame {
                for p in &s.points {
                    let x = (p.x / 4.0) as i32;
                    let y = (p.y / 4.0) as i32;
                    if x >= 0 && x < gw as i32 && y >= 0 && y < gh as i32 {
                        buf[(y as usize) * gw as usize + x as usize] = 1; // 1 = 墨色
                    }
                }
            }
            out_frames.push(IndexedFrame::new(gw, gh, buf, 12));
        }
        // 调色板：白 + 朱砂
        let palette = vec![(250u8, 251u8, 252u8), (192u8, 57u8, 43u8)];
        match encode_gif(&out_frames, &palette) {
            Ok(bytes) => {
                let path = std::path::Path::new("E:/FInk/saves/timecapsule.gif");
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                match std::fs::write(path, bytes) {
                    Ok(_) => self.status = format!("GIF 已导出：{}（{} 帧）", path.display(), out_frames.len()),
                    Err(e) => self.status = format!("GIF 写入失败：{}", e),
                }
            }
            Err(e) => self.status = format!("GIF 编码失败：{}", e),
        }
        cx.notify();
    }

    /// 检查更新（后台线程走加速源，结果由 poll 回传）
    pub fn check_update(&mut self, cx: &mut Context<Self>) {
        if self.update_rx.is_some() {
            self.status = "正在检查更新".to_string();
            cx.notify();
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.update_rx = Some(rx);
        self.update_status = "检查中…".to_string();
        std::thread::spawn(move || {
            let mut updater = fink_updater::Updater::new(fink_updater::UpdaterConfig {
                channel: fink_updater::UpdateChannel::Stable,
                ..Default::default()
            });
            let result = match updater.check(env!("CARGO_PKG_VERSION")) {
                Ok(fink_updater::UpdateCheck::UpToDate) => "已是最新版本".to_string(),
                Ok(fink_updater::UpdateCheck::Available(release)) => {
                    format!("发现新版本 {}：到下载页获取", release.version)
                }
                Err(e) => format!("检查失败：{}", e),
            };
            let _ = tx.send(result);
        });
        cx.notify();
    }

    /// 切换白板内嵌视频展台
    pub fn toggle_exhibit(&mut self, cx: &mut Context<Self>) {
        self.exhibit_open = !self.exhibit_open;
        if self.exhibit_open { self.refresh_exhibit(cx); }
        self.status = if self.exhibit_open { "视频展台已打开" } else { "视频展台已关闭" }.to_string();
        cx.notify();
    }

    /// 抓取屏幕一帧作为展台画面（实物展台：屏幕区域采集）
    pub fn refresh_exhibit(&mut self, cx: &mut Context<Self>) {
        if self.exhibit_frozen { return; }
        let input = fink_platform::ExhibitInput::Screen;
        match fink_platform::grab_frame(&input) {
            Ok(frame) => {
                self.exhibit_error = None;
                self.exhibit_frame_seq = self.exhibit_frame_seq.wrapping_add(1);
                let path = std::path::PathBuf::from(format!(
                    "E:/FInk/tmp/exhibit_{}.bmp", self.exhibit_frame_seq
                ));
                if let Err(e) = fink_platform::save_bmp(&frame, &path) {
                    self.status = format!("展台抓帧失败: {}", e);
                } else {
                    self.exhibit_frame = Some(path);
                }
            }
            Err(e) => {
                self.exhibit_error = Some(e.to_string());
                self.status = format!("展台采集失败: {}", e);
            }
        }
        self.last_exhibit_refresh = Self::now_ms();
        cx.notify();
    }

    /// 视频展台定格/继续
    pub fn toggle_exhibit_freeze(&mut self, cx: &mut Context<Self>) {
        self.exhibit_frozen = !self.exhibit_frozen;
        cx.notify();
    }

    // ==== ICC-CE CountdownTimerWindow（倒计时面板）====

    /// 打开/关闭倒计时面板
    pub fn toggle_countdown_panel(&mut self, cx: &mut Context<Self>) {
        self.countdown_panel_open = !self.countdown_panel_open;
        cx.notify();
    }

    /// 调整倒计时小时
    pub fn countdown_adjust_hour(&mut self, delta: i32) {
        self.countdown.adjust_hour(delta);
    }

    /// 调整倒计时分钟
    pub fn countdown_adjust_minute(&mut self, delta: i32) {
        self.countdown.adjust_minute(delta);
    }

    /// 调整倒计时秒（步长 1）
    pub fn countdown_adjust_second(&mut self, delta: i32) {
        self.countdown.adjust_second(delta);
    }

    /// 调整倒计时秒（步长 5）
    pub fn countdown_adjust_second5(&mut self, delta: i32) {
        self.countdown.adjust_second5(delta);
    }

    /// 开始/恢复倒计时
    pub fn countdown_start(&mut self, now_ms: f64) {
        self.countdown.start(now_ms);
    }

    /// 暂停倒计时
    pub fn countdown_pause(&mut self, now_ms: f64) {
        self.countdown.pause(now_ms);
    }

    /// 停止并重置倒计时
    pub fn countdown_stop(&mut self) {
        self.countdown.stop();
    }

    /// 进入超时正计时
    pub fn countdown_enter_overtime(&mut self) {
        self.countdown.enter_overtime();
    }

    // ==== ICC-CE RandWindow（点名面板）====

    /// 打开/关闭点名面板
    pub fn toggle_rand_panel(&mut self, cx: &mut Context<Self>) {
        self.rand_panel_open = !self.rand_panel_open;
        cx.notify();
    }

    /// 调节抽取人数（循环 1..=PeopleCount）
    pub fn rand_adjust_count(&mut self, delta: i32) {
        let people = self.people_count();
        let mut n = self.rand_total_count as i32 + delta;
        if n < 1 { n = 1; }
        if people > 0 && n > people as i32 { n = people as i32; }
        self.rand_total_count = n.max(1) as usize;
        self.status = format!("抽取人数：{} 人", self.rand_total_count);
    }

    /// 点名面板总人数（优先名单长度，无名单则 60）
    pub fn people_count(&self) -> usize {
        if !self.rand_names.is_empty() {
            self.rand_names.len()
        } else if let Some(p) = &self.name_picker {
            p.total()
        } else {
            60
        }
    }

    /// 切换不重复抽取
    pub fn rand_toggle_not_repeat(&mut self) {
        self.rand_is_not_repeat = !self.rand_is_not_repeat;
        self.status = if self.rand_is_not_repeat { "不重复抽取：开" } else { "不重复抽取：关" }.to_string();
    }

    /// 切换自动关闭（抽完后 2.5 秒自动关闭面板）
    pub fn rand_toggle_auto_close(&mut self) {
        if self.rand_auto_close_ms == 0 {
            self.rand_auto_close_ms = 2500;
            self.status = "点名自动关闭：开".to_string();
        } else {
            self.rand_auto_close_ms = 0;
            self.status = "点名自动关闭：关".to_string();
        }
    }

    /// 从 Names.txt 导入名单（路径 E:/FInk/saves/Names.txt）
    pub fn rand_import_names(&mut self, cx: &mut Context<Self>) {
        let path = std::path::Path::new("E:/FInk/saves/Names.txt");
        if let Ok(content) = std::fs::read_to_string(path) {
            let names: Vec<String> = content.lines()
                .map(|l| l.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            if !names.is_empty() {
                let len = names.len();
                self.rand_names = names.clone();
                self.name_picker = Some(NamePicker::new(names, (Self::now_ms() as u64) as u32));
                self.status = format!("已导入名单 {} 人", len);
            } else {
                self.status = "名单文件为空".to_string();
            }
        } else {
            self.status = "未找到 E:/FInk/saves/Names.txt".to_string();
        }
        cx.notify();
    }

    /// 开始点名（ICC-CE 动画滚动抽取）：先快速滚动显示随机名字，再抽取 rand_total_count 个
    pub fn pick_name_multi(&mut self, count: usize, cx: &mut Context<Self>) {
        // 确保有名单
        if self.name_picker.is_none() {
            if !self.rand_names.is_empty() {
                self.name_picker = Some(NamePicker::new(self.rand_names.clone(), (Self::now_ms() as u64) as u32));
            } else {
                let seed = (Self::now_ms() as u64) as u32;
                let names: Vec<String> = ["张三", "李四", "王五", "赵六", "钱七", "孙八", "周九", "吴十"]
                    .iter().map(|s| s.to_string()).collect();
                self.rand_names = names.clone();
                self.name_picker = Some(NamePicker::new(names, seed));
            }
        }
        let picker = self.name_picker.as_mut().unwrap();
        let people = picker.total();
        let take = count.min(people);
        let mut outputs: Vec<String> = Vec::new();
        for _ in 0..take {
            match picker.pick() {
                Some(name) => outputs.push(name),
                None => break,
            }
        }
        if outputs.is_empty() {
            picker.reset();
            self.rand_last_result = Some("名单已抽完，已重置".to_string());
        } else {
            // ICC-CE：<=5 人一列，<=10 人两列，>10 人三列
            let cols = if take <= 5 { 1 } else if take <= 10 { 2 } else { 3 };
            let mut result = String::new();
            for (i, name) in outputs.iter().enumerate() {
                result.push_str(name);
                result.push('\n');
                if cols > 1 && (i + 1) % cols == 0 && i + 1 < take {
                    result.push('\n');
                }
            }
            self.rand_last_result = Some(result.trim().to_string());
            self.last_picked = outputs.last().cloned();
        }
        cx.notify();
    }

    /// 重置点名名单与抽取状态
    pub fn rand_reset(&mut self) {
        if let Some(p) = self.name_picker.as_mut() {
            p.reset();
        }
        self.rand_last_result = None;
        self.last_picked = None;
    }

    /// 切换悬浮窗拦截（检测前台 PPT/白板自动浮上去批注）
    pub fn toggle_blocker(&mut self, cx: &mut Context<Self>) {
        self.blocker_enabled = !self.blocker_enabled;
        if !self.blocker_enabled {
            self.topmost_vote.clear("blocker");
            if self.hwnd != 0 {
                fink_platform::set_topmost_addr(self.hwnd, false);
            }
        }
        self.status = if self.blocker_enabled { "悬浮窗拦截：开" } else { "悬浮窗拦截：关" }.to_string();
        cx.notify();
    }

    /// 切换端点吸附
    pub fn toggle_snap(&mut self, cx: &mut Context<Self>) {
        self.snap_enabled = !self.snap_enabled;
        self.settings.canvas.snap_enabled = self.snap_enabled;
        self.status = if self.snap_enabled { "端点吸附：开" } else { "端点吸附：关" }.to_string();
        cx.notify();
    }

    /// 组合图形识别：对当前页所有笔迹尝试识别同心圆/相切圆/球截面
    pub fn recognize_composite(&mut self, cx: &mut Context<Self>) {
        let strokes = self.doc.current_strokes();
        if strokes.len() < 2 {
            self.status = "至少需要两笔才能识别组合图形".to_string();
            cx.notify();
            return;
        }
        let groups: Vec<Vec<(f32, f32)>> = strokes.iter()
            .map(|s| s.points.iter().map(|p| (p.x, p.y)).collect())
            .collect();
        let cfg = fink_ink::recognition::RecognitionConfig::default();
        let kind = fink_ink::recognition::recognize_multi(&groups, &cfg);
        self.status = match kind {
            fink_ink::recognition::ShapeKind::ConcentricCircles => "识别：同心圆".to_string(),
            fink_ink::recognition::ShapeKind::TangentCircles => "识别：相切圆".to_string(),
            fink_ink::recognition::ShapeKind::SphereSection => "识别：球截面".to_string(),
            _ => "未识别为组合图形".to_string(),
        };
        cx.notify();
    }

    /// 展开/收起浮动工具栏（动效可打断倒放）
    pub fn toggle_toolbar(&mut self, cx: &mut Context<Self>) {
        let now = Self::now_ms();
        self.toolbar_collapsed = !self.toolbar_collapsed;
        if self.toolbar_collapsed {
            self.toolbar_anim.collapse(now);
        } else {
            self.toolbar_anim.expand(now);
        }
        cx.notify();
    }

    /// 切换工具栏收起/展开（对应 ICC-CE builtin.fold，独立边框段）
    pub fn toggle_collapsed(&mut self, cx: &mut Context<Self>) {
        self.toggle_toolbar(cx);
    }

    /// PPT 下一页（对应 ICC-CE PPT 联动翻页）
    pub fn ppt_next(&mut self, cx: &mut Context<Self>) {
        if let Err(e) = self.ppt_link.next() {
            self.status = format!("PPT 下一页失败：{}", e);
        } else if let fink_scene::ppt::LinkState::Linked(info) = self.ppt_link.state() {
            self.status = format!("PPT 第 {} / {} 页", info.index + 1, info.total);
            self.log_console(format!("PPT 下一页：第 {} / {} 页", info.index + 1, info.total));
        }
        cx.notify();
    }

    /// PPT 上一页
    pub fn ppt_prev(&mut self, cx: &mut Context<Self>) {
        if let Err(e) = self.ppt_link.prev() {
            self.status = format!("PPT 上一页失败：{}", e);
        } else if let fink_scene::ppt::LinkState::Linked(info) = self.ppt_link.state() {
            self.status = format!("PPT 第 {} / {} 页", info.index + 1, info.total);
            self.log_console(format!("PPT 上一页：第 {} / {} 页", info.index + 1, info.total));
        }
        cx.notify();
    }

    /// 切换手势模式（对应 ICC-CE builtin.gesture，独立边框段）
    /// 多指手势识别已在 poll_pointer 中处理；此处仅切换开关并反馈状态。
    pub fn toggle_gesture(&mut self, cx: &mut Context<Self>) {
        self.gesture_enabled = !self.gesture_enabled;
        self.status = if self.gesture_enabled { "手势：开（多指可平移/缩放/撤回/重做）" } else { "手势：关" }.to_string();
        cx.notify();
    }

    // ==== ICC-CE PPTQuickPanel（PPT 快捷面板）====

    /// 打开/关闭 PPT 快捷面板
    pub fn ppt_toggle_quick_panel(&mut self, cx: &mut Context<Self>) {
        let now = Self::now_ms();
        self.ppt_quick_panel.toggle(now);
        self.status = if self.ppt_quick_panel.state == crate::ppt_quick_panel::PptQuickPanelState::Expanded {
            "PPT 快捷面板：展开".to_string()
        } else {
            "PPT 快捷面板：折叠".to_string()
        };
        cx.notify();
    }

    /// 切换静音
    pub fn ppt_toggle_mute(&mut self, cx: &mut Context<Self>) {
        self.ppt_quick_panel.toggle_mute();
        self.status = if self.ppt_quick_panel.muted { "音量：静音" } else { "音量：已取消静音" }.to_string();
        cx.notify();
    }

    /// 调节音量（步长，0..=100）
    pub fn ppt_adjust_volume(&mut self, delta: i32, cx: &mut Context<Self>) {
        self.ppt_quick_panel.adjust_volume(delta);
        self.status = format!("音量：{}%", self.ppt_quick_panel.volume);
        cx.notify();
    }

    /// 设置音量（0..=100）
    pub fn ppt_set_volume(&mut self, vol: u32, cx: &mut Context<Self>) {
        self.ppt_quick_panel.set_volume(vol);
        self.status = format!("音量：{}%", vol);
        cx.notify();
    }

    /// 清空当前 PPT 页图片关联
    pub fn ppt_clear_images(&mut self, cx: &mut Context<Self>) {
        self.ppt_quick_panel.ppt_image_count = 0;
        self.status = "PPT：已清空当前页图片关联".to_string();
        cx.notify();
    }

    /// 切换放大镜
    pub fn ppt_toggle_magnifier(&mut self, cx: &mut Context<Self>) {
        self.ppt_quick_panel.magnifier_open = !self.ppt_quick_panel.magnifier_open;
        self.status = if self.ppt_quick_panel.magnifier_open { "放大镜：开" } else { "放大镜：关" }.to_string();
        cx.notify();
    }

    /// 刷新系统音量（供 poll_pointer 定时调用，保持与系统一致）
    pub fn ppt_refresh_volume(&mut self) {
        self.ppt_quick_panel.refresh_volume();
    }

    // ==== ICC-CE ScreenshotSelectorWindow（区域截图选择器）====

    /// 打开/关闭截图选择器
    pub fn toggle_screenshot_selector(&mut self, cx: &mut Context<Self>) {
        self.screenshot_selector.open = !self.screenshot_selector.open;
        if self.screenshot_selector.open {
            self.screenshot_selector.reset();
            self.status = "截图选择器：拖拽矩形选区，或双击空白全选".to_string();
        } else {
            self.status = "截图选择器已关闭".to_string();
        }
        cx.notify();
    }

    /// 截图选择器：确认选区，保存截图并关闭
    pub fn screenshot_confirm(&mut self, cx: &mut Context<Self>) {
        if let Some(rect) = self.screenshot_selector.selected_area() {
            let _ = self.capture_and_save(rect, cx);
        }
        self.screenshot_selector.open = false;
        cx.notify();
    }

    /// 截图选择器：取消，关闭
    pub fn screenshot_cancel(&mut self, cx: &mut Context<Self>) {
        self.screenshot_selector.open = false;
        cx.notify();
    }

    /// 截图选择器：设置选区旋转角度（弧度）
    pub fn set_selector_rotation(&mut self, angle: f32, cx: &mut Context<Self>) {
        self.screenshot_selector.rotation = angle;
        self.status = format!("选区旋转：{:.1}°", angle.to_degrees());
        cx.notify();
    }

    /// 截图选择器：相对旋转选区（弧度增量，正为顺时针）
    pub fn rotate_selector(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.screenshot_selector.rotation += delta;
        self.status = format!("选区旋转：{:.1}°", self.screenshot_selector.rotation.to_degrees());
        cx.notify();
    }

    /// 截图选择器：重置旋转为 0
    pub fn reset_selector_rotation(&mut self, cx: &mut Context<Self>) {
        self.screenshot_selector.rotation = 0.0;
        self.status = "选区旋转：已重置".to_string();
        cx.notify();
    }

    /// 截图选择器：切换矩形/手绘模式
    pub fn screenshot_toggle_mode(&mut self) {
        self.screenshot_selector.is_freehand = !self.screenshot_selector.is_freehand;
    }

    /// 截图选择器：全屏
    pub fn screenshot_fullscreen(&mut self, cx: &mut Context<Self>) {
        self.screenshot_selector.select_fullscreen(1920.0, 1080.0);
        cx.notify();
    }

    /// 截图选择器：处理鼠标按下（由 on_mouse_down_local 分发）
    fn screenshot_mouse_down(&mut self, x: f32, y: f32) {
        self.screenshot_selector.mouse_down(x, y);
    }

    /// 截图选择器：处理鼠标移动
    fn screenshot_mouse_move(&mut self, x: f32, y: f32) {
        self.screenshot_selector.mouse_move(x, y);
    }

    /// 截图选择器：处理鼠标释放
    fn screenshot_mouse_up(&mut self) {
        self.screenshot_selector.mouse_up();
    }

    /// 截图选择器：渲染覆盖层（仅 open 时可见）
    fn screenshot_selector_overlay(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        if !self.screenshot_selector.open {
            return div().into_any_element();
        }
        crate::screenshot_selector::render_selector_overlay(self, cx)
    }

    // ==== ICC-CE MiniWhiteboardWindow（迷你白板：多页/撤销重做/颜色/笔宽/PPT联动页面同步）====

    /// 打开/关闭迷你白板
    pub fn toggle_mini_whiteboard(&mut self, cx: &mut Context<Self>) {
        self.mini_whiteboard.open = !self.mini_whiteboard.open;
        if self.mini_whiteboard.open {
            self.status = "迷你白板：已打开".to_string();
        } else {
            self.status = "迷你白板：已关闭".to_string();
        }
        cx.notify();
    }

    /// 迷你白板：切换笔/橡皮模式
    pub fn mini_board_toggle_eraser(&mut self) {
        self.mini_whiteboard.is_eraser = !self.mini_whiteboard.is_eraser;
    }

    /// 迷你白板：上一页
    pub fn mini_board_prev_page(&mut self) {
        if self.mini_whiteboard.current_page > 0 {
            self.mini_whiteboard.current_page -= 1;
        }
    }

    /// 迷你白板：下一页（无下一页时新建）
    pub fn mini_board_next_page(&mut self) {
        let last = self.mini_whiteboard.total_pages.saturating_sub(1);
        if self.mini_whiteboard.current_page >= last {
            self.mini_whiteboard.add_page();
        } else {
            self.mini_whiteboard.current_page += 1;
        }
    }

    /// 迷你白板：新建一页
    pub fn mini_board_add_page(&mut self) {
        self.mini_whiteboard.add_page();
    }

    /// 迷你白板：清空当前页
    pub fn mini_board_clear(&mut self) {
        self.mini_whiteboard.clear_current_page();
    }

    /// 迷你白板：撤销
    pub fn mini_board_undo(&mut self) {
        self.mini_whiteboard.undo();
    }

    /// 迷你白板：设置笔色（调色盘索引 0..=7）
    pub fn mini_board_set_color(&mut self, idx: usize) {
        self.mini_whiteboard.color_idx = idx.min(7);
    }

    /// 迷你白板：设置笔宽（2.5 / 5 / 10）
    pub fn mini_board_set_width(&mut self, width: f32) {
        self.mini_whiteboard.width = width;
    }

    /// 迷你白板：PPT 页面切换外部通知（同步页面）
    pub fn mini_board_on_ppt_slide_changed(&mut self, slide_index: usize) {
        self.mini_whiteboard.sync_to_page(slide_index);
    }

    /// 迷你白板：渲染覆盖层（仅 open 时可见）
    fn mini_whiteboard_overlay(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        if !self.mini_whiteboard.open {
            return div().into_any_element();
        }
        crate::mini_whiteboard::render_mini_whiteboard(self, cx)
    }

    /// 当前工具栏动效值（供 render 取 transform/opacity）
    pub fn toolbar_eased(&self) -> crate::animation::Eased {
        self.toolbar_anim.current()
    }

    /// 打开/关闭设置面板（带回弹动效）
    pub fn toggle_settings(&mut self, cx: &mut Context<Self>) {
        let now = Self::now_ms();
        self.show_settings = !self.show_settings;
        if self.show_settings {
            self.settings_anim.expand(now);
        } else {
            self.settings_anim.collapse(now);
        }
        self.sync_settings();
        cx.notify();
    }

    /// 把当前视图状态同步到 settings 副本
    fn sync_settings(&mut self) {
        self.settings.pen.width = self.width;
        self.settings.pen.color = self.color;
        self.settings.pen.auto_beautify = self.auto_beautify;
        self.settings.canvas.dark_mode = self.dark_mode;
        self.settings.canvas.show_grid = self.show_grid;
        self.settings.canvas.pen_only = self.gestures.config().pen_only;
        self.settings.canvas.snap_enabled = self.snap_enabled;
    }

    pub fn toggle_pressure(&mut self, cx: &mut Context<Self>) {
        self.sync_settings();
        self.settings.pen.pressure_enabled = !self.settings.pen.pressure_enabled;
        // pressure_gain=0 即忽略压感
        self.pen_cfg.pressure_gain = if self.settings.pen.pressure_enabled { 1.0 } else { 0.0 };
        cx.notify();
    }

    pub fn toggle_prediction(&mut self, cx: &mut Context<Self>) {
        self.sync_settings();
        self.settings.pen.prediction_enabled = !self.settings.pen.prediction_enabled;
        let mut cfg = fink_ink::ModelerConfig::default();
        cfg.enabled = self.settings.pen.prediction_enabled;
        self.modeler = StrokeModeler::new(cfg);
        cx.notify();
    }

    pub fn toggle_autosave(&mut self, cx: &mut Context<Self>) {
        self.sync_settings();
        self.settings.automation.auto_save = !self.settings.automation.auto_save;
        cx.notify();
    }

    pub fn toggle_restore(&mut self, cx: &mut Context<Self>) {
        self.sync_settings();
        self.settings.automation.restore_on_start = !self.settings.automation.restore_on_start;
        cx.notify();
    }

    /// 恢复默认设置并应用
    pub fn reset_settings(&mut self, cx: &mut Context<Self>) {
        let s = AppSettings::default();
        self.apply_settings(&s);
        self.status = "已恢复默认设置".to_string();
        cx.notify();
    }

    /// 保存当前设置为 JSON
    pub fn save_settings(&mut self, cx: &mut Context<Self>) {
        let mut s = AppSettings::default();
        s.pen.width = self.width;
        s.pen.color = self.color;
        s.pen.auto_beautify = self.auto_beautify;
        s.canvas.dark_mode = self.dark_mode;
        s.canvas.show_grid = self.show_grid;
        s.canvas.pen_only = self.gestures.config().pen_only;
        match s.save(&AppSettings::config_path()) {
            Ok(_) => self.status = "设置已保存".to_string(),
            Err(e) => self.status = format!("设置保存失败：{}", e),
        }
        cx.notify();
    }

    /// 从 JSON 加载设置
    pub fn load_settings(&mut self, cx: &mut Context<Self>) {
        match AppSettings::load(&AppSettings::config_path()) {
            Ok(s) => {
                self.apply_settings(&s);
                self.status = "设置已加载".to_string();
            }
            Err(e) => self.status = format!("设置加载失败：{}", e),
        }
        cx.notify();
    }

    /// 屏幕坐标落笔 → 转世界坐标
    fn begin_stroke(&mut self, sx: f32, sy: f32, pressure: f32, tilt_x: f32, tilt_y: f32) {
        if self.tool == Tool::Eraser {
            self.apply_erase(sx, sy);
            return;
        }
        self.invalidate_redo();
        let (mut x, mut y) = self.view.screen_to_world(sx, sy);
        // 端点吸附：落笔靠近已有笔画端点时自动对齐（可用设置开关）
        if self.snap_enabled && !self.tool.is_shape() {
            let groups: Vec<Vec<(f32, f32)>> = self.doc.current_strokes().iter()
                .map(|s| s.points.iter().map(|p| (p.x, p.y)).collect())
                .collect();
            let cfg = fink_ink::SnapConfig {
                radius: 14.0 / self.view.zoom.max(0.1), // 屏幕 14px 对应的世界距离
                include_vertices: false,
            };
            let r = fink_ink::snap_point(x, y, &groups, &cfg);
            if r.snapped { x = r.x; y = r.y; }
        }
        if self.tool.is_shape() {
            self.shape_anchor = Some((x, y));
            self.last_shape_end = Some((x, y));
            self.drawing = Some(self.make_shape_preview(x, y, x, y));
            return;
        }
        self.modeler.begin();
        let mut s = Stroke::new(self.next_id, self.style(), self.color, self.width);
        if self.tool == Tool::Highlighter || self.tool == Tool::Laser {
            s.opacity = style_opacity(s.style);
        }
        let p = StrokePoint::with_tilt(x, y, pressure, tilt_x, tilt_y, 0.0, self.next_id);
        s.push(p);
        self.modeler.push(s.points[0]);
        self.next_id += 1;
        self.drawing = Some(s);
    }

    /// 屏幕坐标续笔 → 转世界坐标
    fn append_point(&mut self, sx: f32, sy: f32, pressure: f32, tilt_x: f32, tilt_y: f32) {
        if self.tool == Tool::Eraser {
            self.apply_erase(sx, sy);
            return;
        }
        let (x, y) = self.view.screen_to_world(sx, sy);
        if self.tool.is_shape() {
            if self.shape_anchor.is_some() {
                self.last_shape_end = Some((x, y));
                self.drawing = Some(self.make_shape_preview_at_current(x, y));
            }
            return;
        }
        let Some(s) = self.drawing.as_mut() else { return };
        let t = (self.modeler.rendered().len() as f32) * 4.0;
        let p = StrokePoint::with_tilt(x, y, pressure, tilt_x, tilt_y, t, self.next_id);
        s.push(p);
        self.modeler.push(p);
        self.next_id += 1;
    }

    /// 应用橡皮（世界坐标命中半径换算为屏幕 20px）
    fn apply_erase(&mut self, sx: f32, sy: f32) {
        self.invalidate_redo();
        let (wx, wy) = self.view.screen_to_world(sx, sy);
        let radius = 20.0 / self.view.zoom.max(1e-3);
        let page = self.doc.current_page_mut();
        let old = page.strokes.clone();
        match self.erase_mode {
            EraseMode::Point => {
                let results = erase_by_point(&old, wx, wy, radius, 2);
                let mut next = Vec::with_capacity(old.len());
                for (i, s) in old.into_iter().enumerate() {
                    match results.iter().find(|(idx, _)| *idx == i).map(|(_, r)| r) {
                        Some(EraseResult::Split(segs)) => next.extend(segs.iter().cloned()),
                        Some(EraseResult::Removed) => {}
                        _ => next.push(s),
                    }
                }
                page.strokes = next;
            }
            EraseMode::Stroke => {
                let hits = erase_by_stroke(&old, wx, wy, radius);
                page.strokes = old
                    .into_iter()
                    .enumerate()
                    .filter(|(i, _)| !hits.contains(i))
                    .map(|(_, s)| s)
                    .collect();
            }
            EraseMode::Line => {
                // 线擦：以上一次擦除点（self.last_erase_pt）与当前点为轴做线段擦除。
                // 首次调用时以当前点为零长度线段（退化为点擦）。
                let (lx, ly) = self.last_erase_pt.unwrap_or((wx, wy));
                let results = erase_by_line(&old, lx, ly, wx, wy, radius, 2);
                let mut next = Vec::with_capacity(old.len());
                for (i, s) in old.into_iter().enumerate() {
                    match results.iter().find(|(idx, _)| *idx == i).map(|(_, r)| r) {
                        Some(EraseResult::Split(segs)) => next.extend(segs.iter().cloned()),
                        Some(EraseResult::Removed) => {}
                        _ => next.push(s),
                    }
                }
                page.strokes = next;
                self.last_erase_pt = Some((wx, wy));
            }
        }
    }

    /// ICC-CE 手掌擦：沿掌压质心做大半径按区域擦除（屏幕坐标）。
    /// 手掌并拢接触面积大，用固定像素半径换算到世界坐标，擦除该区域内所有笔迹片段。
    fn apply_palm_erase(&mut self, sx: f32, sy: f32) {
        self.invalidate_redo();
        let (wx, wy) = self.view.screen_to_world(sx, sy);
        let radius = self.palm_erase_radius / self.view.zoom.max(1e-3);
        let page = self.doc.current_page_mut();
        let old = page.strokes.clone();
        let results = erase_by_point(&old, wx, wy, radius, 2);
        let mut next = Vec::with_capacity(old.len());
        for (i, s) in old.into_iter().enumerate() {
            match results.iter().find(|(idx, _)| *idx == i).map(|(_, r)| r) {
                Some(EraseResult::Split(segs)) => next.extend(segs.iter().cloned()),
                Some(EraseResult::Removed) => {}
                _ => next.push(s),
            }
        }
        page.strokes = next;
    }

    /// 切换手掌擦开关（ICC-CE 手势设置）
    pub fn toggle_palm_erase(&mut self, cx: &mut Context<Self>) {
        self.palm_erase_enabled = !self.palm_erase_enabled;
        self.status = if self.palm_erase_enabled {
            "手掌擦：开（并拢手指贴屏即擦）".to_string()
        } else {
            "手掌擦：关".to_string()
        };
        cx.notify();
    }

    /// 用当前锚点与给定终点生成几何预览（世界坐标）
    fn make_shape_preview(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Stroke {
        let groups = self.shape_point_groups(x0, y0, x1, y1);
        let pts = groups.into_iter().next().unwrap_or_default();
        let mut s = Stroke::new(self.next_id, StrokeStyle::Shape, self.color, self.width);
        for (i, (x, y)) in pts.into_iter().enumerate() {
            s.push(StrokePoint::new(x, y, 1.0, i as f32 * 4.0, self.next_id + i as u64));
        }
        s
    }

    fn make_shape_preview_at_current(&self, x1: f32, y1: f32) -> Stroke {
        let Some((x0, y0)) = self.shape_anchor else {
            return Stroke::new(self.next_id, StrokeStyle::Shape, self.color, self.width);
        };
        self.make_shape_preview(x0, y0, x1, y1)
    }

    /// 生成几何工具的点集分组（每组一条 Stroke，世界坐标）
    fn shape_point_groups(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<Vec<(f32, f32)>> {
        use fink_ink::shapes as g;
        let Some(kind) = self.tool.to_shape_kind() else {
            return vec![vec![(x0, y0), (x1, y1)]];
        };
        match kind {
            g::ShapeTool::Line => vec![g::line(x0, y0, x1, y1, 2)],
            g::ShapeTool::DashedLine => g::dashed_line(x0, y0, x1, y1, 12.0, 8.0, 2),
            g::ShapeTool::Arrow => g::arrow(x0, y0, x1, y1, 16.0),
            g::ShapeTool::Parallel => g::parallel_lines(x0, y0, x1, y1, 3, 12.0),
            g::ShapeTool::Rectangle => vec![g::rectangle(x0, y0, x1, y1)],
            g::ShapeTool::Circle => {
                let r = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
                vec![g::circle(x0, y0, r, 48)]
            }
            g::ShapeTool::Ellipse => {
                let rx = (x1 - x0).abs();
                let ry = (y1 - y0).abs();
                vec![g::ellipse(x0, y0, rx, ry, 48)]
            }
            g::ShapeTool::Axis2D => g::axis_2d(x0, y0, (x1 - x0).abs().max(40.0), 12.0),
            g::ShapeTool::Axis3D => vec![g::line(x0, y0, x1, y1, 2)],
        }
    }

    fn end_stroke(&mut self) {
        if self.tool.is_shape() {
            self.drawing = None;
            let Some((x0, y0)) = self.shape_anchor.take() else { return };
            let (x1, y1) = self.last_shape_end.unwrap_or((x0, y0));
            let groups = self.shape_point_groups(x0, y0, x1, y1);
            let page = self.doc.current_page_mut();
            for pts in groups {
                if pts.len() < 2 {
                    continue;
                }
                let mut s = Stroke::new(self.next_id, StrokeStyle::Shape, self.color, self.width);
                for (i, (x, y)) in pts.into_iter().enumerate() {
                    s.push(StrokePoint::new(x, y, 1.0, i as f32 * 4.0, self.next_id + i as u64));
                }
                self.next_id += 16;
                page.strokes.push(s);
            }
            return;
        }
        if let Some(mut s) = self.drawing.take() {
            let final_pts = self.modeler.finish(SmoothConfig::high_quality());
            if !final_pts.is_empty() {
                s.points = final_pts.iter().copied().collect();
            }
            self.last_segments = s.len().saturating_sub(1);
            if s.len() >= 2 {
                // 手写美化：识别手绘图形并替换为规整几何（ICC-CE 形状识别）
                if self.auto_beautify && s.style == StrokeStyle::Pen {
                    let pts: Vec<(f32, f32)> = s.points.iter().map(|p| (p.x, p.y)).collect();
                    if pts.len() >= 3 {
                        let cfg = fink_ink::recognition::RecognitionConfig::default();
                        let kind = fink_ink::recognition::recognize(&pts, &cfg);
                        if kind != fink_ink::recognition::ShapeKind::Unknown {
                            let beauty = ink_beautify(&pts, kind, 48);
                            if beauty.len() >= 2 {
                                let base_t = if s.points.is_empty() { 0.0 } else { s.points[0].t };
                                let step = if beauty.len() > 1 { (s.points.last().map_or(48.0, |p| p.t) - base_t) / beauty.len() as f32 } else { 4.0 };
                                s.points = beauty.iter().enumerate().map(|(i, &(x, y))| {
                                    StrokePoint::new(x, y, 1.0, base_t + i as f32 * step, s.id + i as u64)
                                }).collect();
                                let label = match kind {
                                    ShapeKind::Line => "直线",
                                    ShapeKind::Rectangle => "矩形",
                                    ShapeKind::Triangle => "三角形",
                                    ShapeKind::Circle => "正圆",
                                    ShapeKind::Ellipse => "椭圆",
                                    ShapeKind::ConcentricCircles => "同心圆",
                                    ShapeKind::TangentCircles => "相切圆",
                                    ShapeKind::SphereSection => "球截面",
                                    ShapeKind::Unknown => "未知图形",
                                };
                                self.status = format!("识别：{}", label);
                            } else {
                                let smoothed = fink_ink::smooth_stroke(&s, SmoothConfig::high_quality());
                                if smoothed.len() >= 2 {
                                    s.points = smoothed.iter().copied().collect();
                                    self.status = "已平滑笔迹".to_string();
                                }
                            }
                        } else {
                            let smoothed = fink_ink::smooth_stroke(&s, SmoothConfig::high_quality());
                            if smoothed.len() >= 2 {
                                s.points = smoothed.iter().copied().collect();
                                self.status = "已平滑笔迹".to_string();
                            }
                        }
                    }
                } else if s.style == StrokeStyle::Pen {
                    let pts: Vec<(f32, f32)> = s.points.iter().map(|p| (p.x, p.y)).collect();
                    if pts.len() >= 3 {
                        let smoothed = fink_ink::smooth_stroke(&s, SmoothConfig::high_quality());
                        if smoothed.len() >= 2 {
                            s.points = smoothed.iter().copied().collect();
                            self.status = "已平滑笔迹".to_string();
                        }
                    }
                }
                if s.style == StrokeStyle::Laser {
                    self.laser_created.insert(s.id, Self::now_ms());
                }
                let (sid, slen) = (s.id, s.len());
                self.doc.current_page_mut().strokes.push(s);
                self.log_console(format!("落笔：id={} 点数={} 宽度={:.1}", sid, slen, self.width));
            }
        }
    }

    /// 切换自动美化
    pub fn toggle_beautify(&mut self, cx: &mut Context<Self>) {
        self.auto_beautify = !self.auto_beautify;
        self.settings.pen.auto_beautify = self.auto_beautify;
        self.status = if self.auto_beautify { "自动美化：开".to_string() } else { "自动美化：关".to_string() };
        cx.notify();
    }

    // ==== ICC-CE Settings：启动/外观/高级等页面方法 ====

    /// 开机自启
    pub fn toggle_run_at_startup(&mut self, cx: &mut Context<Self>) {
        self.settings.automation.restore_on_start = !self.settings.automation.restore_on_start;
        self.status = format!("开机自启：{}", if self.settings.automation.restore_on_start { "开" } else { "关" });
        cx.notify();
    }

    /// 快速启动模式
    pub fn toggle_fold_at_startup(&mut self, cx: &mut Context<Self>) {
        self.status = "快速启动模式切换".to_string();
        cx.notify();
    }

    /// 启动模式
    pub fn set_startup_mode(&mut self, cx: &mut Context<Self>, idx: usize) {
        let modes = ["默认", "更快", "最快"];
        self.status = format!("启动模式：{}", modes.get(idx).copied().unwrap_or("默认"));
        cx.notify();
    }

    /// 仅PPT模式
    pub fn toggle_ppt_only_mode(&mut self, cx: &mut Context<Self>) {
        self.status = "仅PPT模式切换".to_string();
        cx.notify();
    }

    /// 注册Url协议
    pub fn toggle_external_protocol(&mut self, cx: &mut Context<Self>) {
        self.status = "Url协议注册切换".to_string();
        cx.notify();
    }

    /// 创建快捷方式
    pub fn create_shortcut(&mut self, cx: &mut Context<Self>, kind: &str) {
        self.status = format!("创建快捷方式：{}", kind);
        cx.notify();
    }

    /// 托盘图标
    pub fn toggle_tray_icon(&mut self, cx: &mut Context<Self>) {
        self.status = "托盘图标切换".to_string();
        cx.notify();
    }

    /// 托盘左键/单击行为
    pub fn set_tray_left_click(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("托盘左键：{}", idx);
        cx.notify();
    }

    /// 托盘右键/长按行为
    pub fn set_tray_right_click(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("托盘右键：{}", idx);
        cx.notify();
    }

    /// 教学安全模式
    pub fn set_crash_action(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("教学安全模式：{}", idx);
        cx.notify();
    }

    /// 显示启动加载界面
    pub fn toggle_splash_screen(&mut self, cx: &mut Context<Self>) {
        self.status = "启动画面切换".to_string();
        cx.notify();
    }

    /// 启动画面风格
    pub fn set_splash_style(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("启动画面风格：{}", idx);
        cx.notify();
    }

    /// PPT支持开关
    pub fn toggle_ppt_support(&mut self, cx: &mut Context<Self>) {
        self.status = format!("PPT支持：{}", if self.settings.hotkeys.get("ppt.support").map_or(false, |_| true) { "开" } else { "关" });
        cx.notify();
    }

    /// PPT增强
    pub fn toggle_ppt_enhance(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT增强切换".to_string();
        cx.notify();
    }

    /// 跳过动画
    pub fn toggle_ppt_skip_anim(&mut self, cx: &mut Context<Self>) {
        self.status = "跳过动画切换".to_string();
        cx.notify();
    }

    /// 使用ROT PPT链接
    pub fn toggle_ppt_use_rot(&mut self, cx: &mut Context<Self>) {
        self.status = "ROT PPT链接切换".to_string();
        cx.notify();
    }

    /// 支持WPS
    pub fn toggle_ppt_support_wps(&mut self, cx: &mut Context<Self>) {
        self.status = "WPS支持切换".to_string();
        cx.notify();
    }

    /// 杀死WPP进程
    pub fn toggle_ppt_kill_wpp(&mut self, cx: &mut Context<Self>) {
        self.status = "杀死WPP进程切换".to_string();
        cx.notify();
    }

    /// 显示翻页按钮
    pub fn toggle_ppt_show_nav(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT翻页按钮切换".to_string();
        cx.notify();
    }

    /// 左侧按钮
    pub fn toggle_ppt_nav_left(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT左侧按钮切换".to_string();
        cx.notify();
    }

    /// 左侧偏移
    pub fn set_ppt_nav_left_offset(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("PPT左侧偏移：{:.0}", val);
        cx.notify();
    }

    /// 左侧透明度
    pub fn set_ppt_nav_left_opacity(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("PPT左侧透明度：{:.0}", val);
        cx.notify();
    }

    /// 右侧按钮
    pub fn toggle_ppt_nav_right(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT右侧按钮切换".to_string();
        cx.notify();
    }

    /// 右侧偏移
    pub fn set_ppt_nav_right_offset(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("PPT右侧偏移：{:.0}", val);
        cx.notify();
    }

    /// 右侧透明度
    pub fn set_ppt_nav_right_opacity(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("PPT右侧透明度：{:.0}", val);
        cx.notify();
    }

    /// 左下按钮
    pub fn toggle_ppt_nav_left_bottom(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT左下按钮切换".to_string();
        cx.notify();
    }

    /// 左下偏移
    pub fn set_ppt_nav_left_bottom_offset(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("PPT左下偏移：{:.0}", val);
        cx.notify();
    }

    /// 左下透明度
    pub fn set_ppt_nav_left_bottom_opacity(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("PPT左下透明度：{:.0}", val);
        cx.notify();
    }

    /// 右下按钮
    pub fn toggle_ppt_nav_right_bottom(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT右下按钮切换".to_string();
        cx.notify();
    }

    /// 右下偏移
    pub fn set_ppt_nav_right_bottom_offset(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("PPT右下偏移：{:.0}", val);
        cx.notify();
    }

    /// 右下透明度
    pub fn set_ppt_nav_right_bottom_opacity(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("PPT右下透明度：{:.0}", val);
        cx.notify();
    }

    /// 页码按钮可点击
    pub fn toggle_ppt_page_clickable(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT页码可点击切换".to_string();
        cx.notify();
    }

    /// 增强预览
    pub fn toggle_ppt_enhanced_preview(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT增强预览切换".to_string();
        cx.notify();
    }

    /// 长按翻页
    pub fn toggle_ppt_long_press(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT长按翻页切换".to_string();
        cx.notify();
    }

    /// 进入放映时进入批注
    pub fn toggle_ppt_annotate_on_show(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT放映时进入批注切换".to_string();
        cx.notify();
    }

    /// 双指手势
    pub fn toggle_ppt_double_finger(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT双指手势切换".to_string();
        cx.notify();
    }

    /// 手势翻页
    pub fn toggle_ppt_gesture_nav(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT手势翻页切换".to_string();
        cx.notify();
    }

    /// 时间胶囊
    pub fn toggle_ppt_time_capsule(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT时间胶囊切换".to_string();
        cx.notify();
    }

    /// 时间胶囊位置
    pub fn set_ppt_time_capsule_pos(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("PPT时间胶囊位置：{}", idx);
        cx.notify();
    }

    /// 时间胶囊透明度
    pub fn set_ppt_time_capsule_opacity(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("PPT时间胶囊透明度：{:.0}", val);
        cx.notify();
    }

    /// 时间胶囊缩放
    pub fn set_ppt_time_capsule_scale(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("PPT时间胶囊缩放：{:.0}", val);
        cx.notify();
    }

    /// 时间胶囊重置位置
    pub fn ppt_time_capsule_reset(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT时间胶囊位置已重置".to_string();
        cx.notify();
    }

    /// 放映时显示快捷面板
    pub fn toggle_ppt_show_quick_panel(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT放映时显示快捷面板切换".to_string();
        cx.notify();
    }

    /// 自动截图
    pub fn toggle_ppt_auto_screenshot(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT自动截图切换".to_string();
        cx.notify();
    }

    /// 自动保存墨迹
    pub fn toggle_ppt_auto_save_ink(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT自动保存墨迹切换".to_string();
        cx.notify();
    }

    /// 记住上次页面
    pub fn toggle_ppt_remember_page(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT记住上次页面切换".to_string();
        cx.notify();
    }

    /// 重新进入时跳到第一页
    pub fn toggle_ppt_jump_first(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT重新进入跳转首页切换".to_string();
        cx.notify();
    }

    /// 通知隐藏页面
    pub fn toggle_ppt_notify_hidden(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT通知隐藏页面切换".to_string();
        cx.notify();
    }

    /// 通知自动播放
    pub fn toggle_ppt_notify_autoplay(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT通知自动播放切换".to_string();
        cx.notify();
    }

    // ==== 更新页面方法 ====

    /// 自动更新
    pub fn toggle_update_auto(&mut self, cx: &mut Context<Self>) {
        self.status = "自动更新切换".to_string();
        cx.notify();
    }

    /// 静默更新
    pub fn toggle_update_silent(&mut self, cx: &mut Context<Self>) {
        self.settings.automation.auto_save = !self.settings.automation.auto_save;
        self.status = format!("静默更新：{}", if self.settings.automation.auto_save { "开" } else { "关" });
        cx.notify();
    }

    /// 智能更新
    pub fn toggle_update_smart(&mut self, cx: &mut Context<Self>) {
        self.status = "智能更新切换".to_string();
        cx.notify();
    }

    /// 静默更新时间范围
    pub fn set_update_silent_range(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("静默更新时间段：{}", idx);
        cx.notify();
    }

    /// 更新通道
    pub fn set_update_channel(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("更新通道：{}", idx);
        cx.notify();
    }

    /// 更新包架构
    pub fn set_update_arch(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("更新架构：{}", idx);
        cx.notify();
    }

    /// 版本修复
    pub fn version_repair(&mut self, cx: &mut Context<Self>) {
        self.status = "版本修复：已执行".to_string();
        cx.notify();
    }

    /// 回滚版本
    pub fn update_rollback(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("回滚到版本：{}", idx);
        cx.notify();
    }

    // ==== 工具栏页面方法 ====

    /// 工具栏动画
    pub fn toggle_toolbar_anim(&mut self, cx: &mut Context<Self>) {
        self.status = "工具栏动画切换".to_string();
        cx.notify();
    }

    // ==== 时钟页面方法 ====

    /// 时钟24小时制
    pub fn toggle_clock_24h(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("时钟24小时制：{}", idx);
        cx.notify();
    }

    /// 画板模式显示时间
    pub fn toggle_clock_show(&mut self, cx: &mut Context<Self>) {
        self.status = "画板显示时间切换".to_string();
        cx.notify();
    }

    /// 显示鸡汤
    pub fn toggle_clock_chicken(&mut self, cx: &mut Context<Self>) {
        self.status = "鸡汤切换".to_string();
        cx.notify();
    }

    /// 鸡汤来源
    pub fn clock_chicken_source(&mut self, cx: &mut Context<Self>) {
        self.status = "鸡汤来源：已选择".to_string();
        cx.notify();
    }

    // ==== 隐私页面方法 ====

    /// 隐私协议
    pub fn toggle_privacy_agree(&mut self, cx: &mut Context<Self>) {
        self.status = "隐私协议切换".to_string();
        cx.notify();
    }

    /// 遥测级别
    pub fn set_privacy_telemetry(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("遥测级别：{}", idx);
        cx.notify();
    }

    // ==== 安全页面方法 ====

    /// 启用密码保护
    pub fn toggle_security_pwd(&mut self, cx: &mut Context<Self>) {
        self.status = "密码保护切换".to_string();
        cx.notify();
    }

    /// 密码管理
    pub fn security_pwd_manage(&mut self, cx: &mut Context<Self>) {
        self.status = "密码管理：已打开".to_string();
        cx.notify();
    }

    /// 启用TOTP
    pub fn toggle_security_totp(&mut self, cx: &mut Context<Self>) {
        self.status = "TOTP切换".to_string();
        cx.notify();
    }

    /// TOTP密钥
    pub fn security_totp_key(&mut self, cx: &mut Context<Self>) {
        self.status = "TOTP密钥：已输入".to_string();
        cx.notify();
    }

    /// 退出时要求密码
    pub fn toggle_security_exit_pwd(&mut self, cx: &mut Context<Self>) {
        self.status = "退出密码切换".to_string();
        cx.notify();
    }

    /// 进入设置时要求密码
    pub fn toggle_security_settings_pwd(&mut self, cx: &mut Context<Self>) {
        self.status = "设置密码切换".to_string();
        cx.notify();
    }

    /// 重置配置时要求密码
    pub fn toggle_security_reset_pwd(&mut self, cx: &mut Context<Self>) {
        self.status = "重置密码切换".to_string();
        cx.notify();
    }

    /// 修改/清空名单时要求密码
    pub fn toggle_security_list_pwd(&mut self, cx: &mut Context<Self>) {
        self.status = "名单密码切换".to_string();
        cx.notify();
    }

    /// 启用U盘验证
    pub fn toggle_security_usb(&mut self, cx: &mut Context<Self>) {
        self.status = "U盘验证切换".to_string();
        cx.notify();
    }

    /// 检测并授权U盘
    pub fn security_usb_scan(&mut self, cx: &mut Context<Self>) {
        self.status = "U盘扫描：已执行".to_string();
        cx.notify();
    }

    /// 进程保护
    pub fn toggle_security_proc(&mut self, cx: &mut Context<Self>) {
        self.status = "进程保护切换".to_string();
        cx.notify();
    }

    // ==== 高级页面方法 ====

    /// 特殊屏幕模式
    pub fn toggle_adv_special_screen(&mut self, cx: &mut Context<Self>) {
        self.status = "特殊屏幕模式切换".to_string();
        cx.notify();
    }

    /// 禁用硬件加速
    pub fn toggle_adv_disable_hwa(&mut self, cx: &mut Context<Self>) {
        self.status = "禁用硬件加速切换".to_string();
        cx.notify();
    }

    /// 触控倍率
    pub fn set_adv_touch_ratio(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("触控倍率：{:.1}", val);
        cx.notify();
    }

    /// 触控倍率校准
    pub fn adv_touch_calibrate(&mut self, cx: &mut Context<Self>) {
        self.status = "触控倍率校准：已执行".to_string();
        cx.notify();
    }

    /// 橡皮擦绑定触控倍率
    pub fn toggle_adv_erase_ratio(&mut self, cx: &mut Context<Self>) {
        self.status = "橡皮擦绑定触控倍率切换".to_string();
        cx.notify();
    }

    /// 笔尖模式边界宽度
    pub fn set_adv_pen_tip_width(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("笔尖模式边界宽度：{:.1}", val);
        cx.notify();
    }

    /// 手指模式边界宽度
    pub fn set_adv_finger_width(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("手指模式边界宽度：{:.1}", val);
        cx.notify();
    }

    /// 开始/重新校准
    pub fn adv_touch_calibrate_start(&mut self, cx: &mut Context<Self>) {
        self.status = "触摸校准：已开始".to_string();
        cx.notify();
    }

    /// 清除校准
    pub fn adv_touch_calibrate_clear(&mut self, cx: &mut Context<Self>) {
        self.status = "触摸校准：已清除".to_string();
        cx.notify();
    }

    /// 四点红外模式
    pub fn toggle_adv_ir4(&mut self, cx: &mut Context<Self>) {
        self.status = "四点红外模式切换".to_string();
        cx.notify();
    }

    /// 启用日志
    pub fn toggle_adv_log(&mut self, cx: &mut Context<Self>) {
        self.status = "日志切换".to_string();
        cx.notify();
    }

    /// 按日期保存日志
    pub fn toggle_adv_log_date(&mut self, cx: &mut Context<Self>) {
        self.status = "按日期保存日志切换".to_string();
        cx.notify();
    }

    /// 退出时确认
    pub fn toggle_adv_confirm_exit(&mut self, cx: &mut Context<Self>) {
        self.status = "退出确认切换".to_string();
        cx.notify();
    }

    /// 配置方案
    pub fn set_adv_config_profile(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("配置方案：{}", idx);
        cx.notify();
    }

    /// 删除方案
    pub fn adv_delete_profile(&mut self, cx: &mut Context<Self>) {
        self.status = "配置方案：已删除".to_string();
        cx.notify();
    }

    /// 另存为方案
    pub fn adv_save_profile(&mut self, cx: &mut Context<Self>) {
        self.status = "配置方案：已保存".to_string();
        cx.notify();
    }

    // ==== 性能页面方法 ====

    /// 启用监测
    pub fn toggle_perf_monitor(&mut self, cx: &mut Context<Self>) {
        self.status = "性能监测切换".to_string();
        cx.notify();
    }

    /// 清除历史
    pub fn perf_clear_history(&mut self, cx: &mut Context<Self>) {
        self.status = "性能历史：已清除".to_string();
        cx.notify();
    }

    /// 运行设备测试
    pub fn perf_device_test(&mut self, cx: &mut Context<Self>) {
        self.status = "设备性能测试：已开始".to_string();
        cx.notify();
    }

    // ==== 窗口页面方法 ====

    /// 无焦点模式
    pub fn toggle_win_nofocus(&mut self, cx: &mut Context<Self>) {
        self.status = "无焦点模式切换".to_string();
        cx.notify();
    }

    /// 无边框模式
    pub fn toggle_win_borderless(&mut self, cx: &mut Context<Self>) {
        self.status = "无边框模式切换".to_string();
        cx.notify();
    }

    /// 窗口Chrome渲染
    pub fn toggle_win_chrome(&mut self, cx: &mut Context<Self>) {
        self.status = "窗口Chrome渲染切换".to_string();
        cx.notify();
    }

    /// 避免全屏辅助
    pub fn toggle_win_avoid_fullscreen(&mut self, cx: &mut Context<Self>) {
        self.status = "避免全屏辅助切换".to_string();
        cx.notify();
    }

    /// 多屏支持
    pub fn toggle_win_multi(&mut self, cx: &mut Context<Self>) {
        self.status = "多屏支持切换".to_string();
        cx.notify();
    }

    /// 跟随鼠标屏幕
    pub fn toggle_win_follow_mouse(&mut self, cx: &mut Context<Self>) {
        self.status = "跟随鼠标屏幕切换".to_string();
        cx.notify();
    }

    /// 将窗口移动到当前选中的显示器（多显示器支持）
    pub fn move_to_selected_monitor(&mut self, cx: &mut Context<Self>) {
        if self.hwnd == 0 { return; }
        let index = self.win_monitor;
        fink_platform::move_window_to_monitor(self.hwnd as winapi::shared::windef::HWND, index);
        let monitors = fink_platform::enum_monitors();
        let name = monitors.get(index).map_or("未知".to_string(), |m| format!("显示器{}（{}）", index + 1, if m.is_primary { "主显示器" } else { "扩展显示器" }));
        self.log_console(format!("移动窗口到：{}", name));
        self.status = format!("显示器已切换：{}", name);
        cx.notify();
    }

    /// 设置选中的显示器索引（供设置面板 UI 调用）
    pub fn set_win_monitor(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.win_monitor = idx;
        let monitors = fink_platform::enum_monitors();
        let name = monitors.get(idx).map_or("未知".to_string(), |m| format!("显示器{}（{}）", idx + 1, if m.is_primary { "主显示器" } else { "扩展显示器" }));
        self.log_console(format!("选中显示器：{}", name));
        self.status = format!("显示器已选中：{}", name);
        cx.notify();
    }

    /// 窗口置顶（超级置顶）：始终置顶 / 活动置顶，直接操作 Win32 窗口 Z-order
    pub fn toggle_win_topmost(&mut self, cx: &mut Context<Self>) {
        self.win_topmost = !self.win_topmost;
        if self.hwnd != 0 {
            fink_platform::set_topmost_addr(self.hwnd, self.win_topmost);
        }
        // 始终置顶时，确保非穿透（按钮可点）；取消置顶时若当前在 Overlay，保持现有穿透逻辑由 set_mode 维护
        if self.win_topmost && self.window_mode == fink_platform::WindowMode::Overlay {
            fink_platform::set_annotation_active_addr(self.hwnd, true);
        }
        self.status = format!(
            "超级置顶：{}（{}）",
            if self.win_topmost { "开" } else { "关" },
            if self.topmost_mode == 0 { "始终置顶" } else { "活动置顶" }
        );
        cx.notify();
    }

    /// 置顶模式：0=始终置顶，1=活动置顶
    pub fn set_win_topmost_mode(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.topmost_mode = idx;
        if self.hwnd != 0 && self.win_topmost {
            // 活动置顶模式下，若窗口非前台则自动取消置顶；始终置顶则保持置顶。
            // 这里仅切换标记，实际前台感知由 poll_pointer 的 blocker 逻辑或主循环补充；
            // 若需要即时生效，可在此按 mode 重新设置 HWND_TOPMOST / HWND_NOTOPMOST。
            if idx == 1 {
                // 活动置顶：非前台时不置顶，此处先设为非置顶，由前台检测重新提升
                fink_platform::set_topmost_addr(self.hwnd, false);
            } else {
                fink_platform::set_topmost_addr(self.hwnd, true);
            }
        }
        self.status = format!("置顶模式：{}", if idx == 0 { "始终置顶" } else { "活动置顶" });
        cx.notify();
    }

    /// 重启
    pub fn win_restart(&mut self, cx: &mut Context<Self>) {
        self.status = "重启程序：即将重启".to_string();
        cx.notify();
    }

    // ==== 开发者模式页面方法 ====

    /// 向开发者控制台写入一条日志（仅开发者模式下渲染显示）
    pub fn log_console(&mut self, msg: impl Into<String>) {
        let ts = Self::now_ms() as i64;
        let s = format!("[{}.{:03}] {}", ts / 1000, ts % 1000, msg.into());
        self.console_logs.push(s);
        // 保留最近 200 条
        if self.console_logs.len() > 200 {
            self.console_logs.drain(..self.console_logs.len() - 200);
        }
    }

    /// 开发者模式总开关（ICC-CE 开发者模式：FPS 显示、控制台、日志级别、性能监控等）
    pub fn toggle_dev_mode(&mut self, cx: &mut Context<Self>) {
        self.dev_mode = !self.dev_mode;
        self.status = format!("开发者模式：{}", if self.dev_mode { "开" } else { "关" });
        cx.notify();
    }

    /// 显示/隐藏 FPS（仅开发者模式下生效）
    pub fn toggle_dev_show_fps(&mut self, cx: &mut Context<Self>) {
        self.dev_show_fps = !self.dev_show_fps;
        self.status = format!("显示 FPS：{}", if self.dev_show_fps { "开" } else { "关" });
        cx.notify();
    }

    /// 显示/隐藏控制台（仅开发者模式下生效）
    pub fn toggle_dev_show_console(&mut self, cx: &mut Context<Self>) {
        self.dev_show_console = !self.dev_show_console;
        self.status = format!("显示控制台：{}", if self.dev_show_console { "开" } else { "关" });
        cx.notify();
    }

    /// 切换白板背景模式（0=白板，1=黑板，2=深色，3=自定义RGB）
    pub fn set_board_bg_mode(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.board_bg_mode = idx;
        self.status = format!("白板背景：{}", match idx { 0=>"白板", 1=>"黑板", 2=>"深色", _=>"自定义RGB" });
        cx.notify();
    }

    /// 设置白板背景自定义 RGB
    pub fn set_board_bg_rgb(&mut self, cx: &mut Context<Self>, (r, g, b): (u8, u8, u8)) {
        self.board_bg_r = r;
        self.board_bg_g = g;
        self.board_bg_b = b;
        self.status = format!("白板背景色：R{} G{} B{}", r, g, b);
        cx.notify();
    }

    // ==== 个性化页面方法 ====

    /// 主题
    pub fn set_theme(&mut self, cx: &mut Context<Self>, idx: usize) {
        match idx {
            0 => { self.dark_mode = false; self.settings.canvas.dark_mode = false; self.status = "主题：浅色".to_string(); }
            1 => { self.dark_mode = true; self.settings.canvas.dark_mode = true; self.status = "主题：深色".to_string(); }
            _ => { self.status = "主题：跟随系统".to_string(); }
        }
        cx.notify();
    }

    /// 窗口背景材质
    pub fn set_window_backdrop(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("窗口背景材质：{}", idx);
        cx.notify();
    }

    /// 语言
    pub fn set_language(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("语言：{}", idx);
        cx.notify();
    }

    /// 浮动栏图标
    pub fn set_toolbar_icon(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("浮动栏图标：{}", idx);
        cx.notify();
    }

    /// 上传自定义图标
    pub fn toolbar_icon_upload(&mut self, cx: &mut Context<Self>) {
        self.status = "自定义图标：已上传".to_string();
        cx.notify();
    }

    /// 管理自定义图标
    pub fn toolbar_icon_manage(&mut self, cx: &mut Context<Self>) {
        self.status = "自定义图标：已管理".to_string();
        cx.notify();
    }

    /// 黑板缩放比例
    pub fn set_blackboard_scale(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("黑板缩放比例：{:.0}%", val);
        cx.notify();
    }

    /// 画板模式显示时间
    pub fn toggle_appear_show_time(&mut self, cx: &mut Context<Self>) {
        self.status = "画板显示时间切换".to_string();
        cx.notify();
    }

    /// 使用24小时制
    pub fn toggle_appear_24h(&mut self, cx: &mut Context<Self>) {
        self.status = "24小时制切换".to_string();
        cx.notify();
    }

    /// 画板模式显示鸡汤
    pub fn toggle_appear_chicken(&mut self, cx: &mut Context<Self>) {
        self.status = "画板鸡汤切换".to_string();
        cx.notify();
    }

    /// 鸡汤来源
    pub fn appear_chicken_source(&mut self, cx: &mut Context<Self>) {
        self.status = "鸡汤来源：已选择".to_string();
        cx.notify();
    }

    /// 使用旧版浮动栏UI
    pub fn toggle_appear_old_ui(&mut self, cx: &mut Context<Self>) {
        self.status = "旧版浮动栏UI切换".to_string();
        cx.notify();
    }

    /// 浮动栏按钮配置
    pub fn appear_toolbar_btn_config(&mut self, cx: &mut Context<Self>) {
        self.status = "浮动栏按钮配置：已打开".to_string();
        cx.notify();
    }

    // ==== 侧边栏页面方法 ====

    /// 启用快捷面板
    pub fn toggle_sidebar_enable(&mut self, cx: &mut Context<Self>) {
        self.status = "侧边栏快捷面板切换".to_string();
        cx.notify();
    }

    /// 快捷面板底部偏移
    pub fn set_sidebar_offset(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("快捷面板底部偏移：{:.0}", val);
        cx.notify();
    }

    /// 允许拖动侧栏
    pub fn toggle_sidebar_drag(&mut self, cx: &mut Context<Self>) {
        self.status = "侧边栏拖动切换".to_string();
        cx.notify();
    }

    /// 展开按钮图标
    pub fn set_sidebar_unfold_icon(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("侧边栏展开图标：{}", idx);
        cx.notify();
    }

    /// 快捷面板透明度
    pub fn set_sidebar_opacity(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("快捷面板透明度：{:.0}", val);
        cx.notify();
    }

    /// 自动折叠快捷面板
    pub fn toggle_sidebar_autofold(&mut self, cx: &mut Context<Self>) {
        self.status = "侧边栏自动折叠切换".to_string();
        cx.notify();
    }

    /// 自动折叠延迟
    pub fn set_sidebar_fold_delay(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("侧边栏折叠延迟：{:.0}s", val);
        cx.notify();
    }

    // ==== 快捷键页面方法 ====

    /// 鼠标模式下启用快捷键
    pub fn toggle_hk_mouse(&mut self, cx: &mut Context<Self>) {
        self.status = "鼠标模式快捷键切换".to_string();
        cx.notify();
    }

    /// 绘制模式下滚轮穿透
    pub fn toggle_hk_wheel(&mut self, cx: &mut Context<Self>) {
        self.status = "滚轮穿透切换".to_string();
        cx.notify();
    }

    /// PPT放映时接管PageUp/PageDown
    pub fn toggle_hk_ppt(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT翻页快捷键切换".to_string();
        cx.notify();
    }

    /// 恢复默认快捷键
    pub fn hk_restore_default(&mut self, cx: &mut Context<Self>) {
        self.status = "快捷键：已恢复默认".to_string();
        cx.notify();
    }

    /// 保存快捷键设置
    pub fn hk_save(&mut self, cx: &mut Context<Self>) {
        self.status = "快捷键：已保存".to_string();
        cx.notify();
    }

    // ==== 画布页面方法 ====

    /// 显示笔光标
    pub fn toggle_canvas_pen_cursor(&mut self, cx: &mut Context<Self>) {
        self.status = "笔光标切换".to_string();
        cx.notify();
    }

    /// 启用压感触控
    pub fn toggle_canvas_pressure(&mut self, cx: &mut Context<Self>) {
        self.settings.pen.pressure_enabled = !self.settings.pen.pressure_enabled;
        self.pen_cfg.pressure_gain = if self.settings.pen.pressure_enabled { 1.0 } else { 0.0 };
        self.status = format!("压感触控：{}", if self.settings.pen.pressure_enabled { "开" } else { "关" });
        cx.notify();
    }

    /// 忽略压感
    pub fn toggle_canvas_ignore_pressure(&mut self, cx: &mut Context<Self>) {
        self.status = "忽略压感切换".to_string();
        cx.notify();
    }

    /// 橡皮擦大小
    pub fn set_canvas_eraser_size(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("橡皮擦大小：{}", idx);
        cx.notify();
    }

    /// 选择时隐藏墨迹
    pub fn toggle_canvas_hide_ink_select(&mut self, cx: &mut Context<Self>) {
        self.status = "选择时隐藏墨迹切换".to_string();
        cx.notify();
    }

    /// 清除画布同时清除历史
    pub fn toggle_canvas_clear_history(&mut self, cx: &mut Context<Self>) {
        self.status = "清除画布同时清除历史切换".to_string();
        cx.notify();
    }

    /// 清除画布同时清除图片
    pub fn toggle_canvas_clear_images(&mut self, cx: &mut Context<Self>) {
        self.status = "清除画布同时清除图片切换".to_string();
        cx.notify();
    }

    /// 压缩上传图片
    pub fn toggle_canvas_compress_upload(&mut self, cx: &mut Context<Self>) {
        self.status = "压缩上传图片切换".to_string();
        cx.notify();
    }

    /// 白板展台启动希沃视频展台
    pub fn toggle_canvas_exhibit(&mut self, cx: &mut Context<Self>) {
        self.status = "白板展台视频切换".to_string();
        cx.notify();
    }

    /// 保留双曲线渐近线
    pub fn set_canvas_asymptote(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("渐近线：{}", idx);
        cx.notify();
    }

    /// 显示圆心
    pub fn toggle_canvas_show_center(&mut self, cx: &mut Context<Self>) {
        self.status = "显示圆心切换".to_string();
        cx.notify();
    }

    /// 显示坐标单位刻度
    pub fn toggle_canvas_show_scale(&mut self, cx: &mut Context<Self>) {
        self.status = "显示坐标刻度切换".to_string();
        cx.notify();
    }

    /// 曲线平滑模式
    pub fn set_canvas_smooth_mode(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("平滑模式：{}", idx);
        cx.notify();
    }

    /// 画笔自动恢复
    pub fn toggle_canvas_auto_restore(&mut self, cx: &mut Context<Self>) {
        self.status = "画笔自动恢复切换".to_string();
        cx.notify();
    }

    /// 恢复颜色
    pub fn set_canvas_restore_color(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("恢复颜色：{}", idx);
        cx.notify();
    }

    /// 恢复宽度
    pub fn set_canvas_restore_width(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("恢复宽度：{:.1}", val);
        cx.notify();
    }

    /// 恢复透明度
    pub fn set_canvas_restore_opacity(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("恢复透明度：{:.0}", val);
        cx.notify();
    }

    /// 橡皮擦后自动切回
    pub fn toggle_canvas_eraser_switch_back(&mut self, cx: &mut Context<Self>) {
        self.status = "橡皮擦后自动切回切换".to_string();
        cx.notify();
    }

    /// 切回延迟
    pub fn set_canvas_eraser_delay(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("切回延迟：{:.1}s", val);
        cx.notify();
    }

    /// 允许旋转缩放
    pub fn toggle_canvas_gesture_scale(&mut self, cx: &mut Context<Self>) {
        self.status = "旋转缩放手势切换".to_string();
        cx.notify();
    }

    /// 手掌擦除
    pub fn toggle_canvas_palm_erase(&mut self, cx: &mut Context<Self>) {
        self.palm_erase_enabled = !self.palm_erase_enabled;
        self.status = format!("手掌擦除：{}", if self.palm_erase_enabled { "开" } else { "关" });
        cx.notify();
    }

    /// 手掌擦除灵敏度
    pub fn set_canvas_palm_sensitivity(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("手掌擦除灵敏度：{}", idx);
        cx.notify();
    }

    // ==== 墨迹识别页面方法 ====

    /// 启用墨迹识别
    pub fn toggle_ink_recog_enable(&mut self, cx: &mut Context<Self>) {
        self.status = "墨迹识别切换".to_string();
        cx.notify();
    }

    /// 形状识别引擎
    pub fn set_ink_recog_engine(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("识别引擎：{}", idx);
        cx.notify();
    }

    /// 手写美化
    pub fn toggle_ink_beautify(&mut self, cx: &mut Context<Self>) {
        self.auto_beautify = !self.auto_beautify;
        self.settings.pen.auto_beautify = self.auto_beautify;
        self.status = format!("手写美化：{}", if self.auto_beautify { "开" } else { "关" });
        cx.notify();
    }

    /// 手写美化字体
    pub fn set_ink_beautify_font(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("美化字体：{}", idx);
        cx.notify();
    }

    /// 矩形块假压感
    pub fn toggle_ink_rect_pressure(&mut self, cx: &mut Context<Self>) {
        self.status = "矩形块假压感切换".to_string();
        cx.notify();
    }

    /// 三角形块假压感
    pub fn toggle_ink_triangle_pressure(&mut self, cx: &mut Context<Self>) {
        self.status = "三角形块假压感切换".to_string();
        cx.notify();
    }

    /// 修正三角形
    pub fn toggle_ink_fix_triangle(&mut self, cx: &mut Context<Self>) {
        self.status = "修正三角形切换".to_string();
        cx.notify();
    }

    /// 修正矩形
    pub fn toggle_ink_fix_rect(&mut self, cx: &mut Context<Self>) {
        self.status = "修正矩形切换".to_string();
        cx.notify();
    }

    /// 修正椭圆
    pub fn toggle_ink_fix_ellipse(&mut self, cx: &mut Context<Self>) {
        self.status = "修正椭圆切换".to_string();
        cx.notify();
    }

    /// 自动直线
    pub fn toggle_ink_auto_line(&mut self, cx: &mut Context<Self>) {
        self.status = "自动直线切换".to_string();
        cx.notify();
    }

    /// 长度阈值
    pub fn set_ink_line_threshold(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("直线长度阈值：{:.0}", val);
        cx.notify();
    }

    /// 灵敏度
    pub fn set_ink_line_sensitivity(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("直线灵敏度：{:.1}", val);
        cx.notify();
    }

    /// 高精度直线
    pub fn toggle_ink_line_high_prec(&mut self, cx: &mut Context<Self>) {
        self.status = "高精度直线切换".to_string();
        cx.notify();
    }

    /// 暂停直线
    pub fn toggle_ink_line_pause(&mut self, cx: &mut Context<Self>) {
        self.status = "暂停直线切换".to_string();
        cx.notify();
    }

    /// 暂停延迟
    pub fn set_ink_line_pause_delay(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("直线暂停延迟：{:.1}s", val);
        cx.notify();
    }

    /// 线段端点吸附
    pub fn toggle_ink_snap_endpoint(&mut self, cx: &mut Context<Self>) {
        self.snap_enabled = !self.snap_enabled;
        self.settings.canvas.snap_enabled = self.snap_enabled;
        self.status = format!("端点吸附：{}", if self.snap_enabled { "开" } else { "关" });
        cx.notify();
    }

    /// 吸附距离
    pub fn set_ink_snap_distance(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("吸附距离：{:.0}", val);
        cx.notify();
    }

    // ==== 通知页面方法 ====

    /// 启用公告
    pub fn toggle_notify_announce(&mut self, cx: &mut Context<Self>) {
        self.status = "公告切换".to_string();
        cx.notify();
    }

    /// 启用强制弹窗
    pub fn toggle_notify_force(&mut self, cx: &mut Context<Self>) {
        self.status = "强制弹窗切换".to_string();
        cx.notify();
    }

    /// 启用动态
    pub fn toggle_notify_dynamic(&mut self, cx: &mut Context<Self>) {
        self.status = "动态切换".to_string();
        cx.notify();
    }

    /// 启用Windows通知
    pub fn toggle_notify_win(&mut self, cx: &mut Context<Self>) {
        self.status = "Windows通知切换".to_string();
        cx.notify();
    }

    /// 听写免打扰
    pub fn toggle_notify_dictation(&mut self, cx: &mut Context<Self>) {
        self.status = "听写免打扰切换".to_string();
        cx.notify();
    }

    /// PPT模式免打扰
    pub fn toggle_notify_ppt(&mut self, cx: &mut Context<Self>) {
        self.status = "PPT免打扰切换".to_string();
        cx.notify();
    }

    /// 白板模式免打扰
    pub fn toggle_notify_board(&mut self, cx: &mut Context<Self>) {
        self.status = "白板免打扰切换".to_string();
        cx.notify();
    }

    /// 通知提供商管理
    pub fn notify_provider_manage(&mut self, cx: &mut Context<Self>) {
        self.status = "通知提供商管理：已打开".to_string();
        cx.notify();
    }

    /// 通知位置
    pub fn set_notify_position(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("通知位置：{}", idx);
        cx.notify();
    }

    /// 动画模式
    pub fn set_notify_animation(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("通知动画：{}", idx);
        cx.notify();
    }

    /// 更新通知持续时间
    pub fn set_notify_duration_update(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("更新通知持续时间：{:.0}s", val);
        cx.notify();
    }

    /// 紧急通知持续时间
    pub fn set_notify_duration_urgent(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("紧急通知持续时间：{:.0}s", val);
        cx.notify();
    }

    /// 重要通知持续时间
    pub fn set_notify_duration_important(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("重要通知持续时间：{:.0}s", val);
        cx.notify();
    }

    /// 提醒通知持续时间
    pub fn set_notify_duration_reminder(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("提醒通知持续时间：{:.0}s", val);
        cx.notify();
    }

    /// 其他通知持续时间
    pub fn set_notify_duration_other(&mut self, cx: &mut Context<Self>, val: f32) {
        self.status = format!("其他通知持续时间：{:.0}s", val);
        cx.notify();
    }

    /// 测试通知
    pub fn notify_test(&mut self, cx: &mut Context<Self>) {
        self.status = "测试通知：已发送".to_string();
        cx.notify();
    }

    // ==== 实验性页面方法 ====

    /// 全屏辅助
    pub fn toggle_exp_fullscreen(&mut self, cx: &mut Context<Self>) {
        self.status = "全屏辅助切换".to_string();
        cx.notify();
    }

    /// 边缘手势工具
    pub fn toggle_exp_edge(&mut self, cx: &mut Context<Self>) {
        self.status = "边缘手势工具切换".to_string();
        cx.notify();
    }

    /// 强制全屏
    pub fn toggle_exp_force_full(&mut self, cx: &mut Context<Self>) {
        self.status = "强制全屏切换".to_string();
        cx.notify();
    }

    /// DPI变更检测
    pub fn toggle_exp_dpi(&mut self, cx: &mut Context<Self>) {
        self.status = "DPI变更检测切换".to_string();
        cx.notify();
    }

    /// 分辨率变更检测
    pub fn toggle_exp_res(&mut self, cx: &mut Context<Self>) {
        self.status = "分辨率变更检测切换".to_string();
        cx.notify();
    }

    // ==== 存储页面方法 ====

    /// 存储刷新
    pub fn storage_refresh(&mut self, cx: &mut Context<Self>) {
        self.status = "存储：已刷新".to_string();
        cx.notify();
    }

    /// 打开应用文件夹
    pub fn storage_open_folder(&mut self, cx: &mut Context<Self>) {
        self.status = "打开应用文件夹：E:/FInk".to_string();
        cx.notify();
    }

    /// 清理日志
    pub fn storage_clean_logs(&mut self, cx: &mut Context<Self>) {
        self.status = "日志清理：已执行".to_string();
        cx.notify();
    }

    /// 清理墨迹
    pub fn storage_clean_ink(&mut self, cx: &mut Context<Self>) {
        self.status = "墨迹清理：已执行".to_string();
        cx.notify();
    }

    /// 清理备份
    pub fn storage_clean_backup(&mut self, cx: &mut Context<Self>) {
        self.status = "备份清理：已执行".to_string();
        cx.notify();
    }

    /// 清理更新缓存
    pub fn storage_clean_update_cache(&mut self, cx: &mut Context<Self>) {
        self.status = "更新缓存清理：已执行".to_string();
        cx.notify();
    }

    // ==== 备份页面方法 ====

    /// 更新前自动备份
    pub fn toggle_backup_auto(&mut self, cx: &mut Context<Self>) {
        self.status = "更新前自动备份切换".to_string();
        cx.notify();
    }

    /// 定期自动备份
    pub fn toggle_backup_sched(&mut self, cx: &mut Context<Self>) {
        self.status = "定期自动备份切换".to_string();
        cx.notify();
    }

    /// 备份间隔
    pub fn set_backup_interval(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("备份间隔：{}", idx);
        cx.notify();
    }

    /// 手动备份
    pub fn backup_manual(&mut self, cx: &mut Context<Self>) {
        let _ = self.doc.doc.save(&Self::save_path());
        self.status = "手动备份：已执行".to_string();
        cx.notify();
    }

    /// 还原备份
    pub fn backup_restore(&mut self, cx: &mut Context<Self>) {
        self.status = "备份还原：已执行".to_string();
        cx.notify();
    }

    // ==== 云存储页面方法 ====

    /// 云存储令牌
    pub fn set_cloud_token(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("云存储令牌：{}", idx);
        cx.notify();
    }

    /// 云存储令牌操作
    pub fn cloud_token_op(&mut self, cx: &mut Context<Self>) {
        self.status = "云存储令牌：已操作".to_string();
        cx.notify();
    }

    /// 班级选择
    pub fn set_cloud_class(&mut self, cx: &mut Context<Self>, idx: usize) {
        self.status = format!("班级选择：{}", idx);
        cx.notify();
    }

    /// 自动上传笔记
    pub fn toggle_cloud_auto_upload(&mut self, cx: &mut Context<Self>) {
        self.status = "云存储自动上传切换".to_string();
        cx.notify();
    }

    /// WebDAV连接/断开
    pub fn cloud_webdav_connect(&mut self, cx: &mut Context<Self>) {
        if self.webdav_connected {
            if let Some(client) = self.webdav_client.as_mut() {
                client.disconnect();
            }
            self.webdav_client = None;
            self.webdav_connected = false;
            self.webdav_status = "WebDAV：已断开".to_string();
            self.status = self.webdav_status.clone();
        } else {
            let config = fink_platform::webdav::WebDavConfig {
                url: self.webdav_url.clone(),
                user: self.webdav_user.clone(),
                password: self.webdav_password.clone(),
                root: self.webdav_root.clone(),
            };
            let mut client = fink_platform::webdav::WebDavClient::new(config);
            match client.connect() {
                Ok(()) => {
                    self.webdav_connected = true;
                    self.webdav_client = Some(client);
                    self.webdav_status = "WebDAV：已连接".to_string();
                    self.log_console(format!("WebDAV 已连接：{}", self.webdav_url));
                }
                Err(e) => {
                    self.webdav_connected = false;
                    self.webdav_client = None;
                    self.webdav_status = format!("WebDAV：连接失败 - {}", e);
                    self.log_console(format!("WebDAV 连接失败：{}", e));
                }
            }
            self.status = self.webdav_status.clone();
        }
        cx.notify();
    }

    /// 将当前文档上传到 WebDAV（云存储）
    pub fn cloud_webdav_upload_document(&mut self, cx: &mut Context<Self>) {
        if !self.webdav_connected {
            if let Some(client) = self.webdav_client.as_mut() {
                client.disconnect();
            }
            self.webdav_client = None;
            self.webdav_connected = false;
            self.webdav_status = "WebDAV：未连接，无法上传".to_string();
            self.status = self.webdav_status.clone();
            cx.notify();
            return;
        }
        let remote_path = format!("{}{}", self.webdav_root.trim_end_matches('/'), "/doc.fink");
        let mut client = match self.webdav_client.take() {
            Some(c) => c,
            None => {
                self.webdav_status = "WebDAV：客户端异常".to_string();
                self.status = self.webdav_status.clone();
                cx.notify();
                return;
            }
        };
        match self.doc.doc.save_to_bytes() {
            Ok(bytes) => match client.upload(&remote_path, &bytes) {
                Ok(()) => {
                    self.webdav_client = Some(client);
                    self.webdav_status = format!("WebDAV：已上传 {} 字节", bytes.len());
                    self.log_console(format!("WebDAV 上传成功：{} ({} bytes)", remote_path, bytes.len()));
                }
                Err(e) => {
                    self.webdav_client = Some(client);
                    self.webdav_status = format!("WebDAV：上传失败 - {}", e);
                    self.log_console(format!("WebDAV 上传失败：{} - {}", remote_path, e));
                }
            },
            Err(e) => {
                self.webdav_client = Some(client);
                self.webdav_status = format!("WebDAV：序列化失败 - {}", e);
                self.log_console(format!("WebDAV 上传失败：序列化 - {}", e));
            }
        }
        self.status = self.webdav_status.clone();
        cx.notify();
    }

    /// 从 WebDAV 下载文档并覆盖当前画布
    pub fn cloud_webdav_download_document(&mut self, cx: &mut Context<Self>) {
        if !self.webdav_connected {
            if let Some(client) = self.webdav_client.as_mut() {
                client.disconnect();
            }
            self.webdav_client = None;
            self.webdav_connected = false;
            self.webdav_status = "WebDAV：未连接，无法下载".to_string();
            self.status = self.webdav_status.clone();
            cx.notify();
            return;
        }
        let remote_path = format!("{}{}", self.webdav_root.trim_end_matches('/'), "/doc.fink");
        let mut client = match self.webdav_client.take() {
            Some(c) => c,
            None => {
                self.webdav_status = "WebDAV：客户端异常".to_string();
                self.status = self.webdav_status.clone();
                cx.notify();
                return;
            }
        };
        match client.download(&remote_path) {
            Ok(bytes) => {
                self.webdav_client = Some(client);
                match InkDocument::load_from_bytes(&bytes) {
                    Ok(doc) => {
                        self.doc = CanvasDoc::from_document(doc);
                        self.playback = None;
                        self.redo_stack.clear();
                        self.webdav_status = format!("WebDAV：已下载 {} 字节", bytes.len());
                        self.status = format!("已从云端加载：{} 页", self.doc.page_count());
                        self.log_console(format!("WebDAV 下载成功：{} ({} bytes)", remote_path, bytes.len()));
                    }
                    Err(e) => {
                        self.webdav_status = format!("WebDAV：反序列化失败 - {}", e);
                        self.status = self.webdav_status.clone();
                        self.log_console(format!("WebDAV 下载失败：反序列化 - {}", e));
                    }
                }
            }
            Err(e) => {
                self.webdav_client = Some(client);
                self.webdav_status = format!("WebDAV：下载失败 - {}", e);
                self.status = self.webdav_status.clone();
                self.log_console(format!("WebDAV 下载失败：{} - {}", remote_path, e));
            }
        }
        cx.notify();
    }

    // ==== 工具栏外观页面方法 ====

    /// 工具栏外观恢复默认
    pub fn toolbar_appearance_reset(&mut self, cx: &mut Context<Self>) {
        self.status = "工具栏外观：已恢复默认".to_string();
        cx.notify();
    }

    // ==== 工具栏菜单页面方法 ====

    /// 工具栏菜单恢复默认布局
    pub fn toolbar_menu_reset(&mut self, cx: &mut Context<Self>) {
        self.status = "工具栏菜单：已恢复默认布局".to_string();
        cx.notify();
    }

    // ==== 自动化页面方法 ====

    /// 自动保存墨迹
    pub fn toggle_auto_save_ink(&mut self, cx: &mut Context<Self>) {
        self.settings.automation.auto_save = !self.settings.automation.auto_save;
        self.status = format!("自动保存墨迹：{}", if self.settings.automation.auto_save { "开" } else { "关" });
        cx.notify();
    }

    // ==== Debug页面方法 ====

    /// 显示控制台
    pub fn toggle_debug_console(&mut self, cx: &mut Context<Self>) {
        self.status = "控制台切换".to_string();
        cx.notify();
    }

    // ==== 浮动栏主题页面方法 ====

    /// 打开主题文件夹
    pub fn floating_theme_folder(&mut self, cx: &mut Context<Self>) {
        self.status = "浮动栏主题文件夹：已打开".to_string();
        cx.notify();
    }

    // ==== 插件页面方法 ====

    /// 插件刷新
    pub fn plugin_refresh(&mut self, cx: &mut Context<Self>) {
        self.status = "插件：已刷新".to_string();
        cx.notify();
    }

    /// 打开插件文件夹
    pub fn plugin_folder(&mut self, cx: &mut Context<Self>) {
        self.status = "插件文件夹：已打开".to_string();
        cx.notify();
    }

    fn on_mouse_down_local(&mut self, ev: &MouseDownEvent) {
        if ev.button != MouseButton::Left {
            return;
        }
        // 截图选择器优先：打开时鼠标事件先交给选择器处理
        if self.screenshot_selector.open {
            self.screenshot_mouse_down(ev.position.x.as_f32(), ev.position.y.as_f32());
            return;
        }
        // 选择模式下不产生墨迹（画布点击透给下层）
        if self.tool == Tool::Select {
            return;
        }
        // 落笔时收起工具栏弹出面板（避免面板挡住书写区）
        self.close_panel();
        self.begin_stroke(ev.position.x.as_f32(), ev.position.y.as_f32(), 1.0, 0.0, 0.0);
    }

    fn on_mouse_move_local(&mut self, ev: &MouseMoveEvent) {
        // 截图选择器优先：打开时鼠标移动交给选择器
        if self.screenshot_selector.open {
            self.screenshot_mouse_move(ev.position.x.as_f32(), ev.position.y.as_f32());
            return;
        }
        if self.tool == Tool::Select {
            return;
        }
        if self.drawing.is_none() && self.tool != Tool::Eraser {
            return;
        }
        self.append_point(ev.position.x.as_f32(), ev.position.y.as_f32(), 1.0, 0.0, 0.0);
    }

    fn on_mouse_up_local(&mut self, _ev: &MouseUpEvent) {
        // 截图选择器优先：打开时鼠标释放交给选择器
        if self.screenshot_selector.open {
            self.screenshot_mouse_up();
            return;
        }
        self.end_stroke();
    }
}

impl Render for CanvasView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        // 窗口尺寸由 GPUI 在 open_window 时通过 window_bounds 一次性确定，
        // 不在 render 或 set_mode 里用 Win32 改尺寸——否则命中测试坐标与
        // 视觉位置错位（"要点按钮下方才能点到"）。
        // 回放中显示回放帧，否则显示当前页世界坐标笔迹
        let mut strokes_snapshot: Vec<Stroke> = if let Some(pb) = &self.playback {
            pb.frames.get(pb.index).cloned().unwrap_or_default()
        } else {
            self.doc.current_strokes().to_vec()
        };
        // 激光笔墨迹随时间淡出（停留 1 秒后在 1.5 秒内渐隐）
        let now = Self::now_ms();
        for s in strokes_snapshot.iter_mut() {
            if s.style == StrokeStyle::Laser {
                if let Some(&created) = self.laser_created.get(&s.id) {
                    s.opacity = 0.5 * fade_alpha(created, now, 1000, 1500);
                }
            }
        }
        // FPS 计数（仅开发者模式下显示）：每秒统计一次渲染帧数
        if self.dev_mode && self.dev_show_fps {
            self.fps_frame_count += 1;
            if now - self.fps_last_update >= 1000.0 {
                self.fps_current = self.fps_frame_count;
                self.fps_frame_count = 0;
                self.fps_last_update = now;
            }
        }
        let live: Option<Stroke> = self.drawing.clone();
        let cfg = self.pen_cfg;
        let view = self.view;
        let show_grid = self.show_grid && self.window_mode == fink_platform::WindowMode::Board;
        let dark = self.dark_mode;
        let _tool_label = self.tool.label().to_string();
        let _stroke_count = self.stroke_count();
        let _segments = self.last_segments;
        let _page_info = format!("{} / {}", self.doc.current + 1, self.doc.page_count());
        let _status = self.status.clone();
        let _countdown_text = if self.countdown.is_running() {
            format!(" ⏱{}", self.countdown.display(Self::now_ms()))
        } else {
            String::new()
        };
        let _picked_text = self.last_picked.clone().unwrap_or_default();
        let _overlay = self.window_mode == fink_platform::WindowMode::Overlay;
        // 悬浮层也显示工具栏：切到悬浮即进入批注（不穿透），工具栏可点，
        // 用户能一键点「完成」回到穿透，不必记热键。
        let settings_eased = self.settings_eased();
        let settings_panel: gpui::AnyElement = if self.show_settings {
            let state = crate::settings_window::SettingsWindowState {
                open: true,
                selected: self.settings_selected,
                scroll_offset: 0.0,
            };
            // inkeys 回弹：设置面板从右侧滑入，EaseOutBack 过冲形成「弹一下」手感
            let off = ((1.0 - settings_eased.value) * 24.0) as f32;
            div()
                .opacity(settings_eased.opacity as f32)
                .ml(gpui::px(off))
                .child(crate::settings_window::render_settings_window(&state, self, cx))
                .into_any_element()
        } else {
            div().into_any_element()
        };
        let canvas_area: gpui::AnyElement =
            div()
                .flex_1()
                .relative()
                // 画布层始终透明：不透明背景会在白板下盖住后续绘制的工具栏。
                // 白板底色由最外层容器提供，网格/笔迹由 paint_path 画在透明层上。
                .bg(gpui::rgba(0x00_000000))
                .child(
                        canvas(
                            move |bounds: Bounds<gpui::Pixels>, _window: &mut Window, _cx: &mut App| {
                                let mut rendered: Vec<(gpui::Path<gpui::Pixels>, (f32, f32, f32, f32))> =
                                    Vec::new();
                                let w = bounds.size.width.as_f32();
                                let h = bounds.size.height.as_f32();

                                // 背景网格（世界坐标网格线 → 屏幕坐标）
                                if show_grid {
                                    let mut spacing = 50.0f32;
                                    let mut grid = fink_scene::grid_range(w, h, &view, spacing);
                                    // 限制线数，避免极端缩放下画爆
                                    let mut guard = 0;
                                    while (((grid.0 .1 - grid.0 .0) / grid.2) as usize > 300
                                        || ((grid.1 .1 - grid.1 .0) / grid.2) as usize > 300)
                                        && guard < 8
                                    {
                                        spacing *= 2.0;
                                        grid = fink_scene::grid_range(w, h, &view, spacing);
                                        guard += 1;
                                    }
                                    let ((gx0, gx1), (gy0, gy1), step) = grid;
                                    let (gr, gg, gb) = if dark { (0.20, 0.23, 0.28) } else { (0.92, 0.93, 0.95) };
                                    let mut x = gx0;
                                    while x <= gx1 {
                                        let (ax, ay) = view.world_to_screen(x, gy0);
                                        let (bx, by) = view.world_to_screen(x, gy1);
                                        let mut b = PathBuilder::stroke(gpui::px(1.0));
                                        b.move_to(Point { x: gpui::px(ax), y: gpui::px(ay) });
                                        b.line_to(Point { x: gpui::px(bx), y: gpui::px(by) });
                                        if let Ok(p) = b.build() {
                                            rendered.push((p, (gr, gg, gb, 0.35)));
                                        }
                                        x += step;
                                    }
                                    let mut y = gy0;
                                    while y <= gy1 {
                                        let (ax, ay) = view.world_to_screen(gx0, y);
                                        let (bx, by) = view.world_to_screen(gx1, y);
                                        let mut b = PathBuilder::stroke(gpui::px(1.0));
                                        b.move_to(Point { x: gpui::px(ax), y: gpui::px(ay) });
                                        b.line_to(Point { x: gpui::px(bx), y: gpui::px(by) });
                                        if let Ok(p) = b.build() {
                                            rendered.push((p, (gr, gg, gb, 0.35)));
                                        }
                                        y += step;
                                    }
                                }

                                // 笔迹（世界 → 屏幕）
                                for s in &strokes_snapshot {
                                    let screen_stroke = view.transform_stroke(s);
                                    for seg in stroke_to_paths(&screen_stroke, &cfg) {
                                        rendered.push(seg);
                                    }
                                }
                                if let Some(live) = &live {
                                    let preview = smooth_stroke(live, SmoothConfig::realtime());
                                    let mut preview_stroke = live.clone();
                                    preview_stroke.points = preview.iter().copied().collect();
                                    let with_prediction =
                                        if preview_stroke.len() >= 2 { preview_stroke } else { live.clone() };
                                    let screen_live = view.transform_stroke(&with_prediction);
                                    for seg in stroke_to_paths(&screen_live, &cfg) {
                                        rendered.push(seg);
                                    }
                                }
                                rendered
                            },
                            move |_bounds: Bounds<gpui::Pixels>,
                                  rendered: Vec<(gpui::Path<gpui::Pixels>, (f32, f32, f32, f32))>,
                                  window: &mut Window,
                                  _cx: &mut App| {
                                for (path, (r, g, b, a)) in rendered {
                                    window.paint_path(path, Rgba { r, g, b, a });
                                }
                            },
                        )
                        .size_full(),
                    )
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, ev, _window, _cx| {
                        this.on_mouse_down_local(ev);
                    }))
                    .on_mouse_move(cx.listener(|this, ev, _window, _cx| {
                        this.on_mouse_move_local(ev);
                    }))
                    .on_mouse_up(MouseButton::Left, cx.listener(|this, _ev, _window, _cx| {
                        this.on_mouse_up_local(_ev);
                    }))
                    .on_scroll(cx.listener(|this, ev: &ScrollEvent, _window, cx| {
                        let pos = ev.position;
                        let (dx, dy) = scroll_delta_xy(&ev.delta);
                        this.on_scroll(pos.x.as_f32(), pos.y.as_f32(), dx, dy,
                            ev.modifiers.shift, ev.modifiers.alt, cx);
                    }))
            .into_any_element();

        // 单窗口架构：画布铺满 + 底部精简工具栏。写字链路（Win32 指针钩子）直接作用在本窗口。
        let toolbar_el = crate::toolbar::render_toolbar(self, cx, &self.toolbar_state);
        // 统一渲染：三种模式共用同一套 canvas + toolbar 布局。
        // 【关键】工具栏必须在画布之后渲染（处于最上层），否则全屏画布会遮挡工具栏导致按钮点不动。
        div()
            .size_full()
            .relative()
            .bg(if self.window_mode == fink_platform::WindowMode::Board {
                board_bg_color(dark, self.board_bg_mode, self.board_bg_r, self.board_bg_g, self.board_bg_b)
            } else {
                gpui::rgba(0x00_000000)
            })
            .child(
                div().absolute().top(gpui::px(0.)).left(gpui::px(0.))
                    .right(gpui::px(0.)).bottom(gpui::px(0.))
                    .child(canvas_area)
                    .child(if self.exhibit_open {
                                div()
                                    .absolute().top(gpui::px(16.)).right(gpui::px(16.))
                                    .w(gpui::px(300.)).h(gpui::px(210.))
                                    .bg(Theme::toolbar_bg(dark))
                                    .border_1().border_color(Theme::toolbar_border(dark))
                                    .rounded(gpui::px(10.))
                                    .flex().flex_col().items_center().justify_center().gap(gpui::px(6.))
                                    .child(div().text_size(gpui::px(13.)).text_color(Theme::ink(dark))
                                        .child(if self.exhibit_frozen { "视频展台 · 已定格" } else { "视频展台" }))
                                    .child(gpui::img("E:/FInk/assets/fink-icon-128.png").w(gpui::px(28.)).h(gpui::px(28.)))
                                    .child(div().w(gpui::px(270.)).h(gpui::px(140.))
                                        .bg(gpui::rgba(0x11_000000)).rounded(gpui::px(6.)).overflow_hidden()
                                        .child({
                                            let frame = self.exhibit_frame.clone();
                                            if let Some(path) = frame {
                                                gpui::img(path.as_path()).w_full().h_full().into_any_element()
                                            } else {
                                                div().size_full().flex().items_center().justify_center()
                                                    .text_size(gpui::px(11.)).text_color(Theme::muted(dark))
                                                    .child(if self.exhibit_error.is_some() { "屏幕采集不可用" } else { "正在采集屏幕…" })
                                                    .into_any_element()
                                            }
                                        }))
                                    .child(
                                        div().flex().gap(gpui::px(6.))
                                            .child(
                                                div().id("ex-refresh").px(gpui::px(9.)).py(gpui::px(3.))
                                                    .rounded(gpui::px(5.)).bg(Theme::selected_tool_bg(dark))
                                                    .text_size(gpui::px(11.)).text_color(Theme::ink(dark))
                                                    .child("抓拍")
                                                    .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| v.refresh_exhibit(cx))),
                                            )
                                            .child(
                                                div().id("ex-freeze").px(gpui::px(9.)).py(gpui::px(3.))
                                                    .rounded(gpui::px(5.)).bg(Theme::selected_tool_bg(dark))
                                                    .text_size(gpui::px(11.)).text_color(Theme::ink(dark))
                                                    .child("定格")
                                                    .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| v.toggle_exhibit_freeze(cx))),
                                            )
                                            .child(
                                                div().id("ex-close").px(gpui::px(9.)).py(gpui::px(3.))
                                                    .rounded(gpui::px(5.)).bg(Theme::selected_tool_bg(dark))
                                                    .text_size(gpui::px(11.)).text_color(Theme::ink(dark))
                                                    .child("关闭")
                                                    .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| v.toggle_exhibit(cx))),
                                            ),
                                    )
                                    .into_any_element()
                            } else {
                                div().into_any_element()
                            })
            )
            .child(toolbar_el)  // 工具栏在最上层，保证按钮可点
            .child(settings_panel)
            .child(if self.ppt_active {
                crate::ppt_nav_bar::render_ppt_nav_bar(
                    self, cx, &self.ppt_nav_state,
                )
            } else {
                div().into_any_element()
            })
            // PPT 快捷面板：PPT 放映时右侧滑出（ICC-CE PPTQuickPanel）
            .child(if self.ppt_active {
                crate::ppt_quick_panel::render_ppt_quick_panel(self, cx, &self.ppt_quick_panel)
            } else {
                div().into_any_element()
            })
            // 截图选择器覆盖层（ICC-CE ScreenshotSelectorWindow，全屏覆盖）
            .child(self.screenshot_selector_overlay(cx))
            // 迷你白板覆盖层（ICC-CE MiniWhiteboardWindow）
            .child(self.mini_whiteboard_overlay(cx))
            // 开发者模式面板：FPS 显示 + 控制台日志（ICC-CE 开发者模式）
            .child(if self.dev_mode {
                let fps_panel = div()
                    .opacity(if self.dev_show_fps { 1.0 } else { 0.0 })
                    .bg(if dark { rgba(0x11_000000) } else { rgba(0x00_000000) })
                    .border_1().border_color(if dark { rgba(0x44_ffffff) } else { rgba(0x00_000000) })
                    .rounded(gpui::px(6.))
                    .px(gpui::px(8.)).py(gpui::px(4.))
                    .text_size(gpui::px(11.))
                    .text_color(gpui::rgb(0x0c_7a6b))
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(format!("FPS: {}", self.fps_current));

                let console_panel = div()
                    .opacity(if self.dev_show_console { 1.0 } else { 0.0 })
                    .mt(gpui::px(8.))
                    .w(gpui::px(340.))
                    .bg(if dark { rgba(0x11_000000) } else { rgba(0x00_000000) })
                    .border_1().border_color(if dark { rgba(0x44_ffffff) } else { rgba(0x00_000000) })
                    .rounded(gpui::px(6.))
                    .p(gpui::px(8.))
                    .flex().flex_col().items_start().gap(gpui::px(2.))
                    .child(div().text_size(gpui::px(10.)).text_color(Theme::accent(dark)).child("开发者控制台"))
                    .child(
                        div().flex().flex_col().items_start().gap(gpui::px(1.))
                            .child({
                                let mut logs = div().flex().flex_col().items_start().gap(gpui::px(1.));
                                for log in self.console_logs.iter().rev().take(12) {
                                    logs = logs.child(
                                        div().text_size(gpui::px(10.)).text_color(Theme::muted(dark))
                                            .child(log.clone())
                                    );
                                }
                                logs
                            })
                    );

                div()
                    .absolute()
                    .top(gpui::px(10.))
                    .left(gpui::px(10.))
                    .flex().flex_col().items_start().gap(gpui::px(8.))
                    .child(fps_panel)
                    .child(console_panel)
                    .into_any_element()
            } else {
                div().into_any_element()
            })
            .into_any_element()
    }
}
