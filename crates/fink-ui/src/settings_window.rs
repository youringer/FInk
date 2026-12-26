//! 完整设置面板系统（端口自 ICC-CE SettingsPageRegistry / SettingsWindow）
//!
//! 导航结构三级导航（NavigationView），对照 ICC-CE rules/settings_pages.md：
//!   应用设置
//!   ├── 首页 (HomePage)
//!   ├── ── ICC CE 设置 ──（分隔符）
//!   ├── 通用：基本(Startup) / 时钟(Clock) / 隐私(Privacy) / 安全(Security) / 高级(Advanced) / 性能(Performance)
//!   ├── 主界面：窗口(Window) / 个性化(Appearance) / 侧边栏(Sidebar) / 快捷键(Hotkey)
//!   ├── 画板：画布(Canvas) / 墨迹识别(InkRecognition)
//!   ├── PPT联动 (PowerPointPage)
//!   ├── 更新 (UpdatePage)
//!   ├── 通知：通知设置(Notification) / 公告中心(AnnouncementCenter)
//!   ├── 实验性 (ExperimentalPage)
//!   ├── 存储：存储管理(Storage) / 备份与还原(Backup) / 云存储(CloudStorage)
//!   ├── 工具栏：组件(Toolbar) / 外观(ToolbarAppearance) / 菜单(ToolbarMenu)
//!   ├── 白板：组件(BoardToolbar) / 外观(BoardAppearance) / 菜单(BoardMenu)
//!   ├── 自动化 (AutomationWorkflowPage)
//!   ├── 点名与计时器 (RandomDrawPage)
//!   ├── Debug
//!   ├── ── 浮动栏主题 ──：浮动栏主题 / 浮动栏主题市场
//!   ├── ── 插件设置 ──：插件 / 插件市场
//!   ├── 友情链接 (FriendlyLinksPage)
//!   └── 关于 (AboutPage)

use gpui::{
    div, prelude::*, px, rgba, Context, MouseButton,
};
use crate::canvas_view::CanvasView;
use crate::theme::Theme;

/// 设置页面标签
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsPageTag {
    Home,
    Startup,
    Clock,
    Privacy,
    Security,
    Advanced,
    Performance,
    Window,
    Appearance,
    Sidebar,
    Hotkey,
    Canvas,
    InkRecognition,
    PowerPoint,
    Update,
    Notification,
    AnnouncementCenter,
    Experimental,
    Storage,
    Backup,
    CloudStorage,
    Toolbar,
    ToolbarAppearance,
    ToolbarMenu,
    BoardToolbar,
    BoardAppearance,
    BoardMenu,
    AutomationWorkflow,
    RandomDraw,
    Debug,
    FloatingBarTheme,
    FloatingBarThemeMarket,
    Plugin,
    PluginMarketplace,
    FriendlyLinks,
    About,
}

impl SettingsPageTag {
    pub fn label(self) -> &'static str {
        match self {
            SettingsPageTag::Home => "首页",
            SettingsPageTag::Startup => "基本",
            SettingsPageTag::Clock => "时钟",
            SettingsPageTag::Privacy => "隐私",
            SettingsPageTag::Security => "安全",
            SettingsPageTag::Advanced => "高级",
            SettingsPageTag::Performance => "性能",
            SettingsPageTag::Window => "窗口",
            SettingsPageTag::Appearance => "个性化",
            SettingsPageTag::Sidebar => "侧边栏",
            SettingsPageTag::Hotkey => "快捷键",
            SettingsPageTag::Canvas => "画布",
            SettingsPageTag::InkRecognition => "墨迹识别",
            SettingsPageTag::PowerPoint => "PPT联动",
            SettingsPageTag::Update => "更新",
            SettingsPageTag::Notification => "通知设置",
            SettingsPageTag::AnnouncementCenter => "公告中心",
            SettingsPageTag::Experimental => "实验性",
            SettingsPageTag::Storage => "存储管理",
            SettingsPageTag::Backup => "备份与还原",
            SettingsPageTag::CloudStorage => "云存储",
            SettingsPageTag::Toolbar => "工具栏组件",
            SettingsPageTag::ToolbarAppearance => "工具栏外观",
            SettingsPageTag::ToolbarMenu => "工具栏菜单",
            SettingsPageTag::BoardToolbar => "白板工具栏",
            SettingsPageTag::BoardAppearance => "白板外观",
            SettingsPageTag::BoardMenu => "白板菜单",
            SettingsPageTag::AutomationWorkflow => "自动化",
            SettingsPageTag::RandomDraw => "点名与计时器",
            SettingsPageTag::Debug => "Debug",
            SettingsPageTag::FloatingBarTheme => "浮动栏主题",
            SettingsPageTag::FloatingBarThemeMarket => "浮动栏主题市场",
            SettingsPageTag::Plugin => "插件",
            SettingsPageTag::PluginMarketplace => "插件市场",
            SettingsPageTag::FriendlyLinks => "友情链接",
            SettingsPageTag::About => "关于枫墨 FInk",
        }
    }

    pub fn group(self) -> Option<&'static str> {
        match self {
            SettingsPageTag::Startup | SettingsPageTag::Clock | SettingsPageTag::Privacy
            | SettingsPageTag::Security | SettingsPageTag::Advanced | SettingsPageTag::Performance => Some("通用"),
            SettingsPageTag::Window | SettingsPageTag::Appearance | SettingsPageTag::Sidebar | SettingsPageTag::Hotkey => Some("主界面"),
            SettingsPageTag::Canvas | SettingsPageTag::InkRecognition => Some("画板"),
            SettingsPageTag::Notification | SettingsPageTag::AnnouncementCenter => Some("通知"),
            SettingsPageTag::Storage | SettingsPageTag::Backup | SettingsPageTag::CloudStorage => Some("存储"),
            SettingsPageTag::Toolbar | SettingsPageTag::ToolbarAppearance | SettingsPageTag::ToolbarMenu => Some("工具栏"),
            SettingsPageTag::BoardToolbar | SettingsPageTag::BoardAppearance | SettingsPageTag::BoardMenu => Some("白板"),
            SettingsPageTag::FloatingBarTheme | SettingsPageTag::FloatingBarThemeMarket => Some("浮动栏主题"),
            SettingsPageTag::Plugin | SettingsPageTag::PluginMarketplace => Some("插件设置"),
            _ => None,
        }
    }
}

/// 设置面板状态
pub struct SettingsWindowState {
    pub open: bool,
    pub selected: SettingsPageTag,
    pub scroll_offset: f32,
}

impl Default for SettingsWindowState {
    fn default() -> Self {
        Self {
            open: false,
            selected: SettingsPageTag::Home,
            scroll_offset: 0.0,
        }
    }
}

/// 导航项（分组或单页）
#[derive(Clone, Debug)]
pub enum NavItem {
    /// 分组标题（分隔符）
    Group { title: &'static str },
    /// 单个页面
    Page { tag: SettingsPageTag, label: &'static str },
}

/// 所有导航项（按 ICC-CE 顺序）
pub fn all_nav_items() -> Vec<NavItem> {
    vec![
        NavItem::Group { title: "应用设置" },
        NavItem::Page { tag: SettingsPageTag::Home, label: "首页" },
        NavItem::Group { title: "ICC CE 设置" },
        NavItem::Group { title: "通用" },
        NavItem::Page { tag: SettingsPageTag::Startup, label: "基本" },
        NavItem::Page { tag: SettingsPageTag::Clock, label: "时钟" },
        NavItem::Page { tag: SettingsPageTag::Privacy, label: "隐私" },
        NavItem::Page { tag: SettingsPageTag::Security, label: "安全" },
        NavItem::Page { tag: SettingsPageTag::Advanced, label: "高级" },
        NavItem::Page { tag: SettingsPageTag::Performance, label: "性能" },
        NavItem::Group { title: "主界面" },
        NavItem::Page { tag: SettingsPageTag::Window, label: "窗口" },
        NavItem::Page { tag: SettingsPageTag::Appearance, label: "个性化" },
        NavItem::Page { tag: SettingsPageTag::Sidebar, label: "侧边栏" },
        NavItem::Page { tag: SettingsPageTag::Hotkey, label: "快捷键" },
        NavItem::Group { title: "画板" },
        NavItem::Page { tag: SettingsPageTag::Canvas, label: "画布" },
        NavItem::Page { tag: SettingsPageTag::InkRecognition, label: "墨迹识别" },
        NavItem::Page { tag: SettingsPageTag::PowerPoint, label: "PPT联动" },
        NavItem::Page { tag: SettingsPageTag::Update, label: "更新" },
        NavItem::Group { title: "通知" },
        NavItem::Page { tag: SettingsPageTag::Notification, label: "通知设置" },
        NavItem::Page { tag: SettingsPageTag::AnnouncementCenter, label: "公告中心" },
        NavItem::Page { tag: SettingsPageTag::Experimental, label: "实验性" },
        NavItem::Group { title: "存储" },
        NavItem::Page { tag: SettingsPageTag::Storage, label: "存储管理" },
        NavItem::Page { tag: SettingsPageTag::Backup, label: "备份与还原" },
        NavItem::Page { tag: SettingsPageTag::CloudStorage, label: "云存储" },
        NavItem::Group { title: "工具栏" },
        NavItem::Page { tag: SettingsPageTag::Toolbar, label: "组件" },
        NavItem::Page { tag: SettingsPageTag::ToolbarAppearance, label: "外观" },
        NavItem::Page { tag: SettingsPageTag::ToolbarMenu, label: "菜单" },
        NavItem::Group { title: "白板" },
        NavItem::Page { tag: SettingsPageTag::BoardToolbar, label: "组件" },
        NavItem::Page { tag: SettingsPageTag::BoardAppearance, label: "外观" },
        NavItem::Page { tag: SettingsPageTag::BoardMenu, label: "菜单" },
        NavItem::Page { tag: SettingsPageTag::AutomationWorkflow, label: "自动化" },
        NavItem::Page { tag: SettingsPageTag::RandomDraw, label: "点名与计时器" },
        NavItem::Page { tag: SettingsPageTag::Debug, label: "Debug" },
        NavItem::Group { title: "浮动栏主题" },
        NavItem::Page { tag: SettingsPageTag::FloatingBarTheme, label: "浮动栏主题" },
        NavItem::Page { tag: SettingsPageTag::FloatingBarThemeMarket, label: "浮动栏主题市场" },
        NavItem::Group { title: "插件设置" },
        NavItem::Page { tag: SettingsPageTag::Plugin, label: "插件" },
        NavItem::Page { tag: SettingsPageTag::PluginMarketplace, label: "插件市场" },
        NavItem::Page { tag: SettingsPageTag::FriendlyLinks, label: "友情链接" },
        NavItem::Page { tag: SettingsPageTag::About, label: "关于枫墨 FInk" },
    ]
}

/// 渲染单个导航项
fn render_nav_item(
    item: &NavItem,
    selected: SettingsPageTag,
    dark: bool,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    match item {
        NavItem::Group { title } => {
            div()
                .px(px(10.))
                .py(px(6.))
                .text_size(px(11.))
                .text_color(Theme::muted(dark))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child(*title)
                .into_any_element()
        }
        NavItem::Page { tag, label } => {
            let tag = *tag;
            let is_selected = tag == selected;
            div()
                .id(format!("nav-{:?}", tag))
                .flex()
                .items_center()
                .px(px(10.))
                .py(px(8.))
                .rounded(px(6.))
                .bg(if is_selected { Theme::selected_tool_bg(dark) } else { rgba(0x00_000000) })
                .text_size(px(12.))
                .text_color(if is_selected { Theme::ink(dark) } else { Theme::muted(dark) })
                .child(*label)
                .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                    v.settings_selected = tag;
                    cx.notify();
                }))
                .into_any_element()
        }
    }
}

/// 渲染导航栏（左侧）
fn render_navbar(
    state: &SettingsWindowState,
    dark: bool,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    let items = all_nav_items();
    let mut nav_items = div().flex().flex_col().gap(px(1.));
    for item in &items {
        nav_items = nav_items.child(render_nav_item(item, state.selected, dark, cx));
    }

    div()
        .w(px(200.))
        .bg(Theme::toolbar_bg(dark))
        .border_r_1().border_color(Theme::toolbar_border(dark))
        .flex().flex_col()
        .child(
            div().p(px(12.))
                .text_size(px(15.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(Theme::ink(dark))
                .child("枫墨 FInk 设置")
        )
        .child(div().h(px(1.)).bg(Theme::toolbar_border(dark)))
        .child(
            div().flex_1().flex_auto().p(px(4.))
                .child(nav_items)
        )
        .into_any_element()
}

/// 设置项行：标签 + 值/开关
fn settings_row(
    label: impl Into<String>,
    value: impl Into<String>,
    dark: bool,
) -> gpui::AnyElement {
    let label = label.into();
    let value = value.into();
    div()
        .flex()
        .items_center()
        .justify_between()
        .py(px(7.))
        .px(px(4.))
        .border_b_1().border_color(Theme::toolbar_border(dark))
        .child(div().text_size(px(13.)).text_color(Theme::ink(dark)).child(label))
        .child(div().text_size(px(12.)).text_color(Theme::muted(dark)).child(value))
        .into_any_element()
}

/// 设置项行：标签 + 按钮
fn settings_button(
    label: &'static str,
    btn_label: &'static str,
    dark: bool,
    cx: &mut Context<CanvasView>,
    action: impl Fn(&mut CanvasView, &mut Context<CanvasView>) + 'static,
) -> gpui::AnyElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .py(px(7.))
        .px(px(4.))
        .border_b_1().border_color(Theme::toolbar_border(dark))
        .child(div().text_size(px(13.)).text_color(Theme::ink(dark)).child(label))
        .child(
            div()
                .px(px(10.))
                .py(px(4.))
                .rounded(px(4.))
                .bg(Theme::accent(dark))
                .text_size(px(12.))
                .text_color(gpui::rgb(0xffffff))
                .child(btn_label)
                .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| action(v, cx))),
        )
        .into_any_element()
}

/// 设置开关行（带值显示）
fn settings_toggle_value(
    label: &'static str,
    value: bool,
    id: &'static str,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
    action: impl Fn(&mut CanvasView, &mut Context<CanvasView>) + 'static,
) -> gpui::AnyElement {
    settings_toggle(label, value, id, view, cx, action)
}

/// 设置下拉框行
fn settings_combo_box(
    label: &'static str,
    current: &'static str,
    id: &'static str,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
    options: &'static [&'static str],
    action: impl Fn(&mut CanvasView, &mut Context<CanvasView>, usize) + 'static,
) -> gpui::AnyElement {
    let dark = view.dark_mode;
    let selected_idx = options.iter().position(|o| *o == current).unwrap_or(0);
    let options_copy = options;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_between()
        .py(px(7.))
        .px(px(4.))
        .border_b_1().border_color(Theme::toolbar_border(dark))
        .child(div().text_size(px(13.)).text_color(Theme::ink(dark)).child(label))
        .child(
            div()
                .px(px(10.))
                .py(px(4.))
                .rounded(px(4.))
                .bg(Theme::toolbar_bg(dark))
                .border_1().border_color(Theme::toolbar_border(dark))
                .text_size(px(12.))
                .text_color(Theme::ink(dark))
                .child(current)
                .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                    let next = (selected_idx + 1) % options_copy.len();
                    action(v, cx, next);
                })),
        )
        .into_any_element()
}

/// 设置滑块行
fn settings_slider(
    label: &'static str,
    value: f32,
    min: f32,
    max: f32,
    id: &'static str,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
    action: impl Fn(&mut CanvasView, &mut Context<CanvasView>, f32) + 'static,
) -> gpui::AnyElement {
    let dark = view.dark_mode;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_between()
        .py(px(7.))
        .px(px(4.))
        .border_b_1().border_color(Theme::toolbar_border(dark))
        .child(div().text_size(px(13.)).text_color(Theme::ink(dark)).child(label))
        .child(
            div()
                .w(px(200.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(div().text_size(px(12.)).text_color(Theme::muted(dark)).child(format!("{:.0}", value)))
                .on_mouse_down(MouseButton::Left, cx.listener(move |v, _e, _w, cx| {
                    // 简化：点击滑块条区域时按步进调整
                    let step = (max - min) / 10.0;
                    let new_val = (value + step).clamp(min, max);
                    if (new_val - value).abs() > f32::EPSILON {
                        action(v, cx, new_val);
                    }
                })),
        )
        .into_any_element()
}

/// 设置开关行
fn settings_toggle(
    label: &'static str,
    value: bool,
    id: &'static str,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
    action: impl Fn(&mut CanvasView, &mut Context<CanvasView>) + 'static,
) -> gpui::AnyElement {
    let dark = view.dark_mode;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_between()
        .py(px(7.))
        .px(px(4.))
        .border_b_1().border_color(Theme::toolbar_border(dark))
        .child(div().text_size(px(13.)).text_color(Theme::ink(dark)).child(label))
        .child(
            div()
                .px(px(10.))
                .py(px(3.))
                .rounded(px(5.))
                .bg(if value { Theme::accent(dark) } else { rgba(0x00_000000) })
                .text_size(px(12.))
                .text_color(if value { gpui::rgb(0xffffff) } else { Theme::muted(dark) })
                .child(if value { "开" } else { "关" })
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, _ev, _w, cx| action(this, cx))),
        )
        .into_any_element()
}

/// 节标题
fn settings_section(title: &'static str, dark: bool) -> gpui::AnyElement {
    div()
        .mt(px(12.))
        .mb(px(4.))
        .text_size(px(12.))
        .text_color(Theme::accent(dark))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .child(title)
        .into_any_element()
}

// ============================================================================
// 各设置页面内容
// ============================================================================

/// 首页
fn render_home(view: &CanvasView, _cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("首页"))
        .child(div().text_size(px(12.)).text_color(Theme::muted(dark)).child("枫墨 FInk —— 自研笔迹引擎的屏幕批注软件"))
        .child(settings_section("当前状态", dark))
        .child(settings_row("工具", view.tool.label(), dark))
        .child(settings_row("颜色", &format!("{:06X}", view.color & 0xff_ffff), dark))
        .child(settings_row("笔宽", format!("{:.0} px", view.width), dark))
        .child(settings_row("画布模式", match view.window_mode {
            fink_platform::WindowMode::Overlay => "覆盖层",
            fink_platform::WindowMode::Board => "白板",
            fink_platform::WindowMode::FloatingBar => "悬浮栏",
            fink_platform::WindowMode::PPT => "PPT联动",
        }, dark))
        .child(settings_row("PPT联动", if view.ppt_active { "已连接" } else { "未连接" }, dark))
        .into_any_element()
}

/// 基本设置（启动）—— 对照 ICC-CE StartupPage.xaml
fn render_startup(view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    let s = view.settings.clone();
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("基本"))
        .child(settings_section("启动行为", dark))

        // 开机自启
        .child(settings_toggle("开机自启", false, "set-run-at-startup", view, cx, |v, cx| v.toggle_run_at_startup(cx)))
        .child(settings_toggle("快速启动模式", false, "set-fold-at-startup", view, cx, |v, cx| v.toggle_fold_at_startup(cx)))
        .child(settings_combo_box(
            "启动模式",
            "默认",
            "set-startup-mode",
            view,
            cx,
            &["默认", "更快", "最快"],
            |v, cx, idx| v.set_startup_mode(cx, idx),
        ))

        // 仅PPT模式
        .child(settings_toggle("仅PPT模式", false, "set-ppt-only-mode", view, cx, |v, cx| v.toggle_ppt_only_mode(cx)))

        // 外部协议（SettingsExpander：开则展开）
        .child(settings_section("外部协议", dark))
        .child(settings_toggle("注册 Url 协议", false, "set-external-protocol", view, cx, |v, cx| v.toggle_external_protocol(cx)))
        .child(settings_button("创建快捷方式", "批注", dark, cx, |v, cx| v.create_shortcut(cx, "批注")))
        .child(settings_button("创建快捷方式", "展台", dark, cx, |v, cx| v.create_shortcut(cx, "展台")))
        .child(settings_button("创建快捷方式", "点名", dark, cx, |v, cx| v.create_shortcut(cx, "点名")))
        .child(settings_button("创建快捷方式", "设置", dark, cx, |v, cx| v.create_shortcut(cx, "设置")))
        .child(settings_button("创建快捷方式", "批注", dark, cx, |v, cx| v.create_shortcut(cx, "批注")))

        // 托盘图标（SettingsExpander：开则展开）
        .child(settings_section("托盘图标", dark))
        .child(settings_toggle("启用托盘图标", false, "set-tray-icon", view, cx, |v, cx| v.toggle_tray_icon(cx)))
        .child(settings_combo_box(
            "鼠标左键/触屏单击时",
            "显示菜单",
            "set-tray-left-click",
            view,
            cx,
            &["显示菜单", "隐藏/显示主窗口", "临时显示主窗口", "打开设置", "禁用全部热键", "强制全屏", "切换折叠浮动栏", "重置浮动栏位置", "重启程序", "关闭程序", "无操作"],
            |v, cx, idx| v.set_tray_left_click(cx, idx),
        ))
        .child(settings_combo_box(
            "鼠标右键/触屏长按时",
            "显示菜单",
            "set-tray-right-click",
            view,
            cx,
            &["显示菜单", "隐藏/显示主窗口", "临时显示主窗口", "打开设置", "禁用全部热键", "强制全屏", "切换折叠浮动栏", "重置浮动栏位置", "重启程序", "关闭程序", "无操作"],
            |v, cx, idx| v.set_tray_right_click(cx, idx),
        ))

        // 教学安全模式
        .child(settings_combo_box(
            "教学安全模式",
            "默认",
            "set-crash-action",
            view,
            cx,
            &["静默重启", "无操作", "显示崩溃窗口"],
            |v, cx, idx| v.set_crash_action(cx, idx),
        ))

        // 显示启动加载界面（SettingsExpander：开则展开）
        .child(settings_section("启动画面", dark))
        .child(settings_toggle("显示启动加载界面", true, "set-splash-screen", view, cx, |v, cx| v.toggle_splash_screen(cx)))
        .child(settings_combo_box(
            "启动画面风格",
            "季节",
            "set-splash-style",
            view,
            cx,
            &["随机", "季节", "春季", "夏季", "秋季", "冬季", "马", "自定义"],
            |v, cx, idx| v.set_splash_style(cx, idx),
        ))
        .child(settings_button("自定义图片", "浏览...", dark, cx, |v, cx| { v.status = "自定义图片：待实现".to_string(); cx.notify(); }))
        .child(settings_button("文字位置", "对齐方式", dark, cx, |v, cx| { v.status = "文字位置：待实现".to_string(); cx.notify(); }))
        .into_any_element()
}

/// PPT联动设置 —— 对照 ICC-CE PowerPointPage.xaml
fn render_powerpoint(view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("PPT联动"))
        .child(settings_section("PPT联动", dark))
        .child(settings_toggle("支持 PowerPoint", true, "set-ppt-support-ppt", view, cx, |v, cx| v.toggle_ppt_support(cx)))
        .child(settings_toggle("PPT增强", false, "set-ppt-enhance", view, cx, |v, cx| v.toggle_ppt_enhance(cx)))
        .child(settings_toggle("跳过动画", false, "set-ppt-skip-anim", view, cx, |v, cx| v.toggle_ppt_skip_anim(cx)))
        .child(settings_toggle("使用 Rot PPT 链接", true, "set-ppt-use-rot", view, cx, |v, cx| v.toggle_ppt_use_rot(cx)))
        .child(settings_toggle("支持 WPS", true, "set-ppt-support-wps", view, cx, |v, cx| v.toggle_ppt_support_wps(cx)))
        .child(settings_toggle("杀死 WPP 进程", false, "set-ppt-kill-wpp", view, cx, |v, cx| v.toggle_ppt_kill_wpp(cx)))
        .child(settings_section("翻页按钮", dark))
        .child(settings_toggle("显示翻页按钮", true, "set-ppt-show-nav", view, cx, |v, cx| v.toggle_ppt_show_nav(cx)))
        .child(settings_section("左侧按钮", dark))
        .child(settings_toggle("左侧按钮", true, "set-ppt-nav-left", view, cx, |v, cx| v.toggle_ppt_nav_left(cx)))
        .child(settings_slider("左侧偏移", 100.0, 0.0, 500.0, "set-ppt-nav-left-offset", view, cx, |v, cx, val| v.set_ppt_nav_left_offset(cx, val)))
        .child(settings_slider("左侧透明度", 100.0, 0.0, 100.0, "set-ppt-nav-left-opacity", view, cx, |v, cx, val| v.set_ppt_nav_left_opacity(cx, val)))
        .child(settings_section("右侧按钮", dark))
        .child(settings_toggle("右侧按钮", true, "set-ppt-nav-right", view, cx, |v, cx| v.toggle_ppt_nav_right(cx)))
        .child(settings_slider("右侧偏移", 100.0, 0.0, 500.0, "set-ppt-nav-right-offset", view, cx, |v, cx, val| v.set_ppt_nav_right_offset(cx, val)))
        .child(settings_slider("右侧透明度", 100.0, 0.0, 100.0, "set-ppt-nav-right-opacity", view, cx, |v, cx, val| v.set_ppt_nav_right_opacity(cx, val)))
        .child(settings_section("左下按钮", dark))
        .child(settings_toggle("左下按钮", true, "set-ppt-nav-left-bottom", view, cx, |v, cx| v.toggle_ppt_nav_left_bottom(cx)))
        .child(settings_slider("左下偏移", 100.0, 0.0, 500.0, "set-ppt-nav-left-bottom-offset", view, cx, |v, cx, val| v.set_ppt_nav_left_bottom_offset(cx, val)))
        .child(settings_slider("左下透明度", 100.0, 0.0, 100.0, "set-ppt-nav-left-bottom-opacity", view, cx, |v, cx, val| v.set_ppt_nav_left_bottom_opacity(cx, val)))
        .child(settings_section("右下按钮", dark))
        .child(settings_toggle("右下按钮", true, "set-ppt-nav-right-bottom", view, cx, |v, cx| v.toggle_ppt_nav_right_bottom(cx)))
        .child(settings_slider("右下偏移", 100.0, 0.0, 500.0, "set-ppt-nav-right-bottom-offset", view, cx, |v, cx, val| v.set_ppt_nav_right_bottom_offset(cx, val)))
        .child(settings_slider("右下透明度", 100.0, 0.0, 100.0, "set-ppt-nav-right-bottom-opacity", view, cx, |v, cx, val| v.set_ppt_nav_right_bottom_opacity(cx, val)))
        .child(settings_row("侧边组", "3个复选框", dark))
        .child(settings_row("底部组", "3个复选框", dark))
        .child(settings_toggle("页码按钮可点击", false, "set-ppt-page-clickable", view, cx, |v, cx| v.toggle_ppt_page_clickable(cx)))
        .child(settings_toggle("增强预览", false, "set-ppt-enhanced-preview", view, cx, |v, cx| v.toggle_ppt_enhanced_preview(cx)))
        .child(settings_toggle("长按翻页", false, "set-ppt-long-press", view, cx, |v, cx| v.toggle_ppt_long_press(cx)))
        .child(settings_section("进入放映时进入批注", dark))
        .child(settings_toggle("进入放映时进入批注", false, "set-ppt-annotate-on-show", view, cx, |v, cx| v.toggle_ppt_annotate_on_show(cx)))
        .child(settings_section("PPT设置", dark))
        .child(settings_toggle("双指手势", false, "set-ppt-double-finger", view, cx, |v, cx| v.toggle_ppt_double_finger(cx)))
        .child(settings_toggle("手势翻页", false, "set-ppt-gesture-nav", view, cx, |v, cx| v.toggle_ppt_gesture_nav(cx)))
        .child(settings_toggle("时间胶囊", false, "set-ppt-time-capsule", view, cx, |v, cx| v.toggle_ppt_time_capsule(cx)))
        .child(settings_combo_box(
            "时间胶囊位置",
            "右下",
            "set-ppt-time-capsule-pos",
            view,
            cx,
            &["左上", "右上", "左下", "右下"],
            |v, cx, idx| v.set_ppt_time_capsule_pos(cx, idx),
        ))
        .child(settings_slider("时间胶囊透明度", 100.0, 0.0, 100.0, "set-ppt-time-capsule-opacity", view, cx, |v, cx, val| v.set_ppt_time_capsule_opacity(cx, val)))
        .child(settings_slider("时间胶囊缩放", 100.0, 50.0, 200.0, "set-ppt-time-capsule-scale", view, cx, |v, cx, val| v.set_ppt_time_capsule_scale(cx, val)))
        .child(settings_button("时间胶囊重置位置", "重置", dark, cx, |v, cx| v.ppt_time_capsule_reset(cx)))
        .child(settings_toggle("放映时显示快捷面板", false, "set-ppt-show-quick-panel", view, cx, |v, cx| v.toggle_ppt_show_quick_panel(cx)))
        .child(settings_section("自动截图", dark))
        .child(settings_toggle("自动截图", false, "set-ppt-auto-screenshot", view, cx, |v, cx| v.toggle_ppt_auto_screenshot(cx)))
        .child(settings_toggle("自动保存墨迹", false, "set-ppt-auto-save-ink", view, cx, |v, cx| v.toggle_ppt_auto_save_ink(cx)))
        .child(settings_section("记住上次页面", dark))
        .child(settings_toggle("记住上次页面", true, "set-ppt-remember-page", view, cx, |v, cx| v.toggle_ppt_remember_page(cx)))
        .child(settings_toggle("重新进入时跳到第一页", false, "set-ppt-jump-first", view, cx, |v, cx| v.toggle_ppt_jump_first(cx)))
        .child(settings_toggle("通知隐藏页面", false, "set-ppt-notify-hidden", view, cx, |v, cx| v.toggle_ppt_notify_hidden(cx)))
        .child(settings_toggle("通知自动播放", false, "set-ppt-notify-autoplay", view, cx, |v, cx| v.toggle_ppt_notify_autoplay(cx)))
        .child(settings_section("状态", dark))
        .child(settings_row("PowerPoint/WPS", if view.ppt_active { "已连接" } else { "未连接" }, dark))
        .child(settings_row("当前页", &format!("{} / {}", view.ppt_current_slide + 1, view.ppt_total_slides), dark))
        .child(settings_section("操作", dark))
        .child(
            div()
                .px(px(10.)).py(px(6.)).rounded(px(6.))
                .bg(Theme::accent(dark)).text_size(px(12.)).text_color(gpui::rgb(0xffffff))
                .child("PPT 下一页")
                .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| {
                    v.ppt_next(cx);
                    cx.notify();
                }))
        )
        .child(
            div()
                .px(px(10.)).py(px(6.)).rounded(px(6.))
                .bg(Theme::accent(dark)).text_size(px(12.)).text_color(gpui::rgb(0xffffff))
                .child("PPT 上一页")
                .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| {
                    v.ppt_prev(cx);
                    cx.notify();
                }))
        )
        .into_any_element()
}

/// 更新设置 —— 对照 ICC-CE UpdatePage.xaml
fn render_update(view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    let s = view.settings.clone();
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("更新"))
        .child(div().text_size(px(12.)).text_color(Theme::muted(dark)).child(format!("当前版本：{}", env!("CARGO_PKG_VERSION"))))
        .child(settings_section("自动更新", dark))
        .child(settings_toggle("自动更新", true, "set-update-auto", view, cx, |v, cx| v.toggle_update_auto(cx)))
        .child(settings_toggle("静默更新", false, "set-update-silent", view, cx, |v, cx| v.toggle_update_silent(cx)))
        .child(settings_toggle("智能更新", false, "set-update-smart", view, cx, |v, cx| v.toggle_update_smart(cx)))
        .child(settings_section("静默更新时间范围", dark))
        .child(settings_combo_box(
            "时间范围设置",
            "02:00 - 04:00",
            "set-update-silent-range",
            view,
            cx,
            &["02:00 - 04:00", "03:00 - 05:00", "04:00 - 06:00"],
            |v, cx, idx| v.set_update_silent_range(cx, idx),
        ))
        .child(settings_row("时间段说明", "系统在该时段内静默下载并安装更新", dark))
        .child(settings_section("更新通道", dark))
        .child(settings_combo_box(
            "更新通道",
            "稳定版",
            "set-update-channel",
            view,
            cx,
            &["稳定版", "测试版", "预览版"],
            |v, cx, idx| v.set_update_channel(cx, idx),
        ))
        .child(settings_combo_box(
            "更新包架构",
            "x64",
            "set-update-arch",
            view,
            cx,
            &["x64", "x86", "arm64"],
            |v, cx, idx| v.set_update_arch(cx, idx),
        ))
        .child(settings_section("维护", dark))
        .child(settings_button("版本修复", "修复", dark, cx, |v, cx| v.version_repair(cx)))
        .child(settings_section("历史版本", dark))
        .child(settings_combo_box(
            "选择版本",
            "当前版本",
            "set-update-rollback-version",
            view,
            cx,
            &["当前版本", "1.3.7", "1.3.6", "1.3.5"],
            |v, cx, idx| v.update_rollback(cx, idx),
        ))
        .child(settings_button("回滚到此版本", "回滚", dark, cx, |v, cx| v.update_rollback(cx, 0)))
        .child(settings_row("更新状态", &view.update_status, dark))
        .child(
            div()
                .px(px(10.)).py(px(6.)).rounded(px(6.))
                .bg(Theme::accent(dark)).text_size(px(12.)).text_color(gpui::rgb(0xffffff))
                .child("检查更新")
                .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| {
                    v.check_update(cx);
                    cx.notify();
                }))
        )
        .into_any_element()
}

/// 工具栏设置
fn render_toolbar_page(view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("工具栏组件"))
        .child(settings_section("工具栏配置", dark))
        .child(settings_row("布局模式", "悬浮栏（底部居中）", dark))
        .child(settings_row("独立边框段", "折叠 / 手势 / 退出", dark))
        .child(settings_toggle("工具栏动画", true, "set-toolbar-anim", view, cx, |v, _cx| {
            v.status = "工具栏动画设置".to_string();
        }))
        .into_any_element()
}

/// 点名与计时器
fn render_random_draw(view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("点名与计时器"))
        .child(settings_section("点名", dark))
        .child(settings_row("当前名单", "张三、李四、王五、赵六、钱七、孙八、周九、吴十", dark))
        .child(settings_row("上次抽中", &view.last_picked.clone().unwrap_or_default(), dark))
        .child(
            div()
                .px(px(10.)).py(px(6.)).rounded(px(6.))
                .bg(Theme::accent(dark)).text_size(px(12.)).text_color(gpui::rgb(0xffffff))
                .child("开始点名")
                .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| {
                    v.pick_name(cx);
                    cx.notify();
                }))
        )
        .child(settings_section("倒计时", dark))
        .child(settings_row("倒计时时长", "60 秒", dark))
        .child(
            div()
                .px(px(10.)).py(px(6.)).rounded(px(6.))
                .bg(Theme::accent(dark)).text_size(px(12.)).text_color(gpui::rgb(0xffffff))
                .child("启动倒计时")
                .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| {
                    v.start_countdown(cx);
                    cx.notify();
                }))
        )
        .into_any_element()
}

/// 关于
fn render_about(_view: &CanvasView, _cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("关于枫墨 FInk"))
        .child(settings_row("版本", env!("CARGO_PKG_VERSION"), dark))
        .child(settings_row("许可证", "GPL-3.0-or-later", dark))
        .child(settings_row("仓库", "github.com/youringer/FInk", dark))
        .child(settings_row("官网", "fink.148368.xyz", dark))
        .child(settings_section("构建信息", dark))
        .child(settings_row("编译环境", "Rust + GPUI", dark))
        .child(settings_row("平台", "Windows", dark))
        .into_any_element()
}

/// 渲染指定页面的内容
pub fn render_settings_page(
    tag: SettingsPageTag,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    let dark = view.dark_mode;
    match tag {
        SettingsPageTag::Home => render_home(view, cx, dark),
        SettingsPageTag::Startup => render_startup(view, cx, dark),
        SettingsPageTag::Clock => render_clock(view, cx, dark),
        SettingsPageTag::Privacy => render_privacy(view, cx, dark),
        SettingsPageTag::Security => render_security(view, cx, dark),
        SettingsPageTag::Advanced => render_advanced(view, cx, dark),
        SettingsPageTag::Performance => render_performance(view, cx, dark),
        SettingsPageTag::Window => render_window(view, cx, dark),
        SettingsPageTag::Appearance => render_appearance(view, cx, dark),
        SettingsPageTag::Sidebar => render_sidebar(view, cx, dark),
        SettingsPageTag::Hotkey => render_hotkey(view, cx, dark),
        SettingsPageTag::Canvas => render_canvas(view, cx, dark),
        SettingsPageTag::InkRecognition => render_ink_recognition(view, cx, dark),
        SettingsPageTag::PowerPoint => render_powerpoint(view, cx, dark),
        SettingsPageTag::Update => render_update(view, cx, dark),
        SettingsPageTag::Notification => render_notification(view, cx, dark),
        SettingsPageTag::AnnouncementCenter => render_announcement_center(view, cx, dark),
        SettingsPageTag::Experimental => render_experimental(view, cx, dark),
        SettingsPageTag::Storage => render_storage(view, cx, dark),
        SettingsPageTag::Backup => render_backup(view, cx, dark),
        SettingsPageTag::CloudStorage => render_cloud_storage(view, cx, dark),
        SettingsPageTag::Toolbar => render_toolbar_page(view, cx, dark),
        SettingsPageTag::ToolbarAppearance => render_toolbar_appearance(view, cx, dark),
        SettingsPageTag::ToolbarMenu => render_toolbar_menu(view, cx, dark),
        SettingsPageTag::BoardToolbar => render_board_toolbar(view, cx, dark),
        SettingsPageTag::BoardAppearance => render_board_appearance(view, cx, dark),
        SettingsPageTag::BoardMenu => render_board_menu(view, cx, dark),
        SettingsPageTag::AutomationWorkflow => render_automation_workflow(view, cx, dark),
        SettingsPageTag::RandomDraw => render_random_draw(view, cx, dark),
        SettingsPageTag::Debug => render_debug(view, cx, dark),
        SettingsPageTag::FloatingBarTheme => render_floating_bar_theme(view, cx, dark),
        SettingsPageTag::FloatingBarThemeMarket => render_floating_bar_theme_market(view, cx, dark),
        SettingsPageTag::Plugin => render_plugin(view, cx, dark),
        SettingsPageTag::PluginMarketplace => render_plugin_marketplace(view, cx, dark),
        SettingsPageTag::FriendlyLinks => render_friendly_links(view, cx, dark),
        SettingsPageTag::About => render_about(view, cx, dark),
    }
}

// ============================================================================
// 缺失设置页面实现（按 ICC-CE rules/settings_pages.md 逐项对照）
// ============================================================================

/// 时钟 —— 对照 ICC-CE ClockPage.xaml
fn render_clock(_view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("时钟"))
        .child(settings_section("时钟", dark))
        .child(settings_combo_box(
            "使用 24 小时制显示时间",
            "开启",
            "set-clock-24h",
            _view,
            cx,
            &["开启", "关闭"],
            |v, cx, idx| v.toggle_clock_24h(cx, idx),
        ))
        .child(settings_section("显示", dark))
        .child(settings_toggle("画板模式显示时间", true, "set-clock-show", _view, cx, |v, cx| v.toggle_clock_show(cx)))
        .child(settings_toggle("显示鸡汤", false, "set-clock-chicken", _view, cx, |v, cx| v.toggle_clock_chicken(cx)))
        .child(settings_button("鸡汤来源", "选择...", dark, cx, |v, cx| v.clock_chicken_source(cx)))
        .into_any_element()
}

/// 隐私 —— 对照 ICC-CE PrivacyPage.xaml
fn render_privacy(_view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("隐私"))
        .child(settings_section("隐私与遥测", dark))
        .child(settings_toggle("隐私协议", true, "set-privacy-agree", _view, cx, |v, cx| v.toggle_privacy_agree(cx)))
        .child(settings_combo_box(
            "遥测级别",
            "基础",
            "set-privacy-telemetry",
            _view,
            cx,
            &["基础", "增强", "完全"],
            |v, cx, idx| v.set_privacy_telemetry(cx, idx),
        ))
        .into_any_element()
}

/// 安全 —— 对照 ICC-CE SecurityPage.xaml
fn render_security(_view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("安全"))
        .child(settings_section("安全密码", dark))
        .child(settings_toggle("启用密码保护", false, "set-security-pwd", _view, cx, |v, cx| v.toggle_security_pwd(cx)))
        .child(settings_button("密码管理", "设置...", dark, cx, |v, cx| v.security_pwd_manage(cx)))
        .child(settings_toggle("启用 TOTP", false, "set-security-totp", _view, cx, |v, cx| v.toggle_security_totp(cx)))
        .child(settings_button("TOTP 密钥", "输入...", dark, cx, |v, cx| v.security_totp_key(cx)))
        .child(settings_toggle("退出时要求密码", false, "set-security-exit-pwd", _view, cx, |v, cx| v.toggle_security_exit_pwd(cx)))
        .child(settings_toggle("进入设置时要求密码", false, "set-security-settings-pwd", _view, cx, |v, cx| v.toggle_security_settings_pwd(cx)))
        .child(settings_toggle("重置配置时要求密码", false, "set-security-reset-pwd", _view, cx, |v, cx| v.toggle_security_reset_pwd(cx)))
        .child(settings_toggle("修改/清空名单时要求密码", false, "set-security-list-pwd", _view, cx, |v, cx| v.toggle_security_list_pwd(cx)))
        .child(settings_section("U盘验证", dark))
        .child(settings_toggle("启用 U盘验证", false, "set-security-usb", _view, cx, |v, cx| v.toggle_security_usb(cx)))
        .child(settings_row("已授权 U盘序列号", "未设置", dark))
        .child(settings_button("检测并授权 U盘", "扫描...", dark, cx, |v, cx| v.security_usb_scan(cx)))
        .child(settings_section("进程保护", dark))
        .child(settings_toggle("进程保护", false, "set-security-proc", _view, cx, |v, cx| v.toggle_security_proc(cx)))
        .into_any_element()
}

/// 高级 —— 对照 ICC-CE AdvancedPage.xaml
fn render_advanced(_view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("高级"))
        .child(settings_section("高级", dark))
        .child(settings_toggle("特殊屏幕模式", false, "set-adv-special-screen", _view, cx, |v, cx| v.toggle_adv_special_screen(cx)))
        .child(settings_toggle("禁用硬件加速", false, "set-adv-disable-hwa", _view, cx, |v, cx| v.toggle_adv_disable_hwa(cx)))
        .child(settings_section("触控倍率", dark))
        .child(settings_slider("触控倍率", 1.0, 0.1, 5.0, "set-adv-touch-ratio", _view, cx, |v, cx, val| v.set_adv_touch_ratio(cx, val)))
        .child(settings_button("触控倍率校准", "校准...", dark, cx, |v, cx| v.adv_touch_calibrate(cx)))
        .child(settings_toggle("橡皮擦绑定触控倍率", false, "set-adv-erase-ratio", _view, cx, |v, cx| v.toggle_adv_erase_ratio(cx)))
        .child(settings_slider("笔尖模式边界宽度", 8.0, 1.0, 50.0, "set-adv-pen-tip-width", _view, cx, |v, cx, val| v.set_adv_pen_tip_width(cx, val)))
        .child(settings_slider("手指模式边界宽度", 8.0, 1.0, 50.0, "set-adv-finger-width", _view, cx, |v, cx, val| v.set_adv_finger_width(cx, val)))
        .child(settings_section("触摸与手掌擦校准", dark))
        .child(settings_row("校准状态", "未校准", dark))
        .child(settings_button("开始/重新校准", "打开校准页", dark, cx, |v, cx| v.adv_touch_calibrate_start(cx)))
        .child(settings_row("手绘面积模拟", "按触点数、时间窗口、空间范围判掌", dark))
        .child(settings_button("清除校准", "确认恢复", dark, cx, |v, cx| v.adv_touch_calibrate_clear(cx)))
        .child(settings_toggle("四点红外模式", false, "set-adv-ir4", _view, cx, |v, cx| v.toggle_adv_ir4(cx)))
        .child(settings_section("日志", dark))
        .child(settings_toggle("启用日志", true, "set-adv-log", _view, cx, |v, cx| v.toggle_adv_log(cx)))
        .child(settings_toggle("按日期保存日志", true, "set-adv-log-date", _view, cx, |v, cx| v.toggle_adv_log_date(cx)))
        .child(settings_toggle("退出时确认", false, "set-adv-confirm-exit", _view, cx, |v, cx| v.toggle_adv_confirm_exit(cx)))
        .child(settings_section("配置", dark))
        .child(settings_row("配置说明", "可保存/加载不同配置方案", dark))
        .child(settings_combo_box(
            "配置方案",
            "默认",
            "set-adv-config-profile",
            _view,
            cx,
            &["默认", "方案1", "方案2", "方案3"],
            |v, cx, idx| v.set_adv_config_profile(cx, idx),
        ))
        .child(settings_button("删除", "删除方案", dark, cx, |v, cx| v.adv_delete_profile(cx)))
        .child(settings_button("另存为", "保存方案", dark, cx, |v, cx| v.adv_save_profile(cx)))
        .into_any_element()
}

/// 性能 —— 对照 ICC-CE PerformancePage.xaml
fn render_performance(_view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("性能"))
        .child(settings_section("性能监测", dark))
        .child(settings_toggle("启用监测", true, "set-perf-monitor", _view, cx, |v, cx| v.toggle_perf_monitor(cx)))
        .child(settings_section("当前运行状态", dark))
        .child(settings_row("当前状态", "正常", dark))
        .child(settings_section("历史记录", dark))
        .child(settings_row("历史摘要", "无", dark))
        .child(settings_row("墨迹平滑历史", "无", dark))
        .child(settings_button("清除历史", "清除", dark, cx, |v, cx| v.perf_clear_history(cx)))
        .child(settings_section("设备性能评估", dark))
        .child(settings_row("设备评分", "待测试", dark))
        .child(settings_button("运行设备测试", "开始测试", dark, cx, |v, cx| v.perf_device_test(cx)))
        .child(settings_section("墨迹纠正耗时", dark))
        .child(settings_row("墨迹平滑统计", "无", dark))
        .into_any_element()
}

/// 窗口 —— 对照 ICC-CE WindowPage.xaml
fn render_window(view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("窗口"))
        .child(settings_section("窗口设置", dark))
        .child(settings_toggle("无焦点模式", false, "set-win-nofocus", view, cx, |v, cx| v.toggle_win_nofocus(cx)))
        .child(settings_toggle("无边框模式", true, "set-win-borderless", view, cx, |v, cx| v.toggle_win_borderless(cx)))
        .child(settings_toggle("窗口 Chrome 渲染", false, "set-win-chrome", view, cx, |v, cx| v.toggle_win_chrome(cx)))
        .child(settings_toggle("避免全屏辅助", false, "set-win-avoid-fullscreen", view, cx, |v, cx| v.toggle_win_avoid_fullscreen(cx)))
        .child(settings_toggle("多屏支持", true, "set-win-multi", view, cx, |v, cx| v.toggle_win_multi(cx)))
        .child(settings_toggle("跟随鼠标屏幕", false, "set-win-follow-mouse", view, cx, |v, cx| v.toggle_win_follow_mouse(cx)))
        .child(settings_section("窗口置顶", dark))
        .child(settings_toggle("窗口置顶", view.win_topmost, "set-win-topmost", view, cx, |v, cx| v.toggle_win_topmost(cx)))
        .child(settings_combo_box(
            "置顶模式",
            if view.topmost_mode == 0 { "始终置顶" } else { "活动置顶" },
            "set-win-topmost-mode",
            view,
            cx,
            &["始终置顶", "活动置顶"],
            |v, cx, idx| v.set_win_topmost_mode(cx, idx),
        ))
        .child(settings_section("多显示器", dark))
        .child(settings_combo_box(
            "显示器选择",
            MONITOR_LABELS[view.win_monitor.min(7)],
            "set-win-monitor",
            view,
            cx,
            MONITOR_LABELS,
            |v, cx, idx| v.set_win_monitor(cx, idx),
        ))
        .child(settings_button("移动到选中显示器", "移动窗口", dark, cx, |v, cx| v.move_to_selected_monitor(cx)))
        .child(settings_button("重启按钮", "重启", dark, cx, |v, cx| v.win_restart(cx)))
        .into_any_element()
}

/// 显示器选择下拉框的静态选项列表（最多 8 块屏，对应 ICC-CE 多显示器支持）
static MONITOR_LABELS: &[&str] = &[
    "显示器1（主显示器）",
    "显示器2",
    "显示器3",
    "显示器4",
    "显示器5",
    "显示器6",
    "显示器7",
    "显示器8",
];

/// 个性化 —— 对照 ICC-CE AppearancePage.xaml
fn render_appearance(view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    let s = view.settings.clone();
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("个性化"))
        .child(settings_section("主题", dark))
        .child(settings_combo_box(
            "主题",
            if s.canvas.dark_mode { "深色" } else { "浅色" },
            "set-theme",
            view,
            cx,
            &["浅色", "深色", "跟随系统"],
            |v, cx, idx| v.set_theme(cx, idx),
        ))
        .child(settings_combo_box(
            "窗口背景材质",
            "无",
            "set-window-backdrop",
            view,
            cx,
            &["无", "Mica", "Acrylic", "Tabbed", "Transient", "Acrylic10", "Acrylic11"],
            |v, cx, idx| v.set_window_backdrop(cx, idx),
        ))
        .child(settings_combo_box(
            "语言",
            "跟随系统",
            "set-language",
            view,
            cx,
            &["跟随系统", "简体中文", "英语", "中英混合"],
            |v, cx, idx| v.set_language(cx, idx),
        ))
        .child(settings_section("浮动栏图标", dark))
        .child(settings_combo_box(
            "浮动栏图标",
            "默认",
            "set-toolbar-icon",
            view,
            cx,
            &["默认", "自定义"],
            |v, cx, idx| v.set_toolbar_icon(cx, idx),
        ))
        .child(settings_button("上传自定义", "选择文件...", dark, cx, |v, cx| v.toolbar_icon_upload(cx)))
        .child(settings_button("管理自定义", "管理...", dark, cx, |v, cx| v.toolbar_icon_manage(cx)))
        .child(settings_slider("黑板缩放比例", 100.0, 50.0, 200.0, "set-blackboard-scale", view, cx, |v, cx, val| v.set_blackboard_scale(cx, val)))
        .child(settings_toggle("画板模式显示时间", true, "set-appear-show-time", view, cx, |v, cx| v.toggle_appear_show_time(cx)))
        .child(settings_toggle("使用24小时制", true, "set-appear-24h", view, cx, |v, cx| v.toggle_appear_24h(cx)))
        .child(settings_toggle("画板模式显示鸡汤", false, "set-appear-chicken", view, cx, |v, cx| v.toggle_appear_chicken(cx)))
        .child(settings_button("鸡汤来源", "选择...", dark, cx, |v, cx| v.appear_chicken_source(cx)))
        .child(settings_section("浮动栏按钮", dark))
        .child(settings_toggle("使用旧版浮动栏 UI", false, "set-appear-old-ui", view, cx, |v, cx| v.toggle_appear_old_ui(cx)))
        .child(settings_button("浮动栏按钮", "配置...", dark, cx, |v, cx| v.appear_toolbar_btn_config(cx)))
        .into_any_element()
}

/// 侧边栏 —— 对照 ICC-CE SidebarPage.xaml
fn render_sidebar(_view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("侧边栏"))
        .child(settings_section("快捷面板", dark))
        .child(settings_toggle("启用快捷面板", true, "set-sidebar-enable", _view, cx, |v, cx| v.toggle_sidebar_enable(cx)))
        .child(settings_slider("快捷面板底部偏移", -150.0, -600.0, 600.0, "set-sidebar-offset", _view, cx, |v, cx, val| v.set_sidebar_offset(cx, val)))
        .child(settings_toggle("允许拖动侧栏", true, "set-sidebar-drag", _view, cx, |v, cx| v.toggle_sidebar_drag(cx)))
        .child(settings_combo_box(
            "展开按钮图标",
            "默认箭头",
            "set-sidebar-unfold-icon",
            _view,
            cx,
            &["经典箭头", "经典笔", "条纹"],
            |v, cx, idx| v.set_sidebar_unfold_icon(cx, idx),
        ))
        .child(settings_slider("快捷面板透明度", 100.0, 10.0, 100.0, "set-sidebar-opacity", _view, cx, |v, cx, val| v.set_sidebar_opacity(cx, val)))
        .child(settings_section("自动折叠", dark))
        .child(settings_toggle("自动折叠快捷面板", true, "set-sidebar-autofold", _view, cx, |v, cx| v.toggle_sidebar_autofold(cx)))
        .child(settings_slider("自动折叠延迟", 3.0, 1.0, 10.0, "set-sidebar-fold-delay", _view, cx, |v, cx, val| v.set_sidebar_fold_delay(cx, val)))
        .into_any_element()
}

/// 快捷键 —— 对照 ICC-CE HotkeyPage.xaml
fn render_hotkey(_view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("快捷键"))
        .child(div().text_size(px(12.)).text_color(Theme::muted(dark)).child("快捷键说明：可在设置中修改各功能的快捷键组合。"))
        .child(settings_section("鼠标模式", dark))
        .child(settings_toggle("鼠标模式下启用快捷键", true, "set-hk-mouse", _view, cx, |v, cx| v.toggle_hk_mouse(cx)))
        .child(settings_toggle("绘制模式下滚轮穿透", true, "set-hk-wheel", _view, cx, |v, cx| v.toggle_hk_wheel(cx)))
        .child(settings_toggle("PPT 放映时接管 PageUp/PageDown", true, "set-hk-ppt", _view, cx, |v, cx| v.toggle_hk_ppt(cx)))
        .child(settings_section("基本操作", dark))
        .child(settings_row("撤销", "Ctrl+Z", dark))
        .child(settings_row("重做", "Ctrl+Y", dark))
        .child(settings_row("清除", "Ctrl+Delete", dark))
        .child(settings_row("粘贴", "Ctrl+V", dark))
        .child(settings_section("工具切换", dark))
        .child(settings_row("选择工具", "Alt+S", dark))
        .child(settings_row("画笔工具", "Alt+D", dark))
        .child(settings_row("橡皮擦工具", "Alt+E", dark))
        .child(settings_row("黑板工具", "Alt+B", dark))
        .child(settings_row("退出画笔工具", "Alt+Q", dark))
        .child(settings_section("画笔设置", dark))
        .child(settings_row("画笔 1", "Alt+1", dark))
        .child(settings_row("画笔 2", "Alt+2", dark))
        .child(settings_row("画笔 3", "Alt+3", dark))
        .child(settings_row("画笔 4", "Alt+4", dark))
        .child(settings_row("画笔 5", "Alt+5", dark))
        .child(settings_section("功能快捷键", dark))
        .child(settings_row("画直线", "Alt+L", dark))
        .child(settings_row("截图", "Alt+C", dark))
        .child(settings_row("快速画笔", "Alt+K", dark))
        .child(settings_row("隐藏", "Alt+V", dark))
        .child(settings_row("退出", "Esc", dark))
        .child(div().flex().gap(px(10.)).mt(px(12.))
            .child(div().px(px(10.)).py(px(4.)).rounded(px(4.))
                .bg(Theme::accent(dark)).text_size(px(12.)).text_color(gpui::rgb(0xffffff))
                .child("恢复默认")
                .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| { v.hk_restore_default(cx); cx.notify(); })))
            .child(div().px(px(10.)).py(px(4.)).rounded(px(4.))
                .bg(Theme::accent(dark)).text_size(px(12.)).text_color(gpui::rgb(0xffffff))
                .child("保存设置")
                .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| { v.hk_save(cx); cx.notify(); }))))
        .into_any_element()
}

/// 画布 —— 对照 ICC-CE CanvasPage.xaml
fn render_canvas(view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    let s = view.settings.clone();
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("画布"))
        .child(settings_section("画布", dark))
        .child(settings_toggle("显示笔光标", true, "set-canvas-pen-cursor", view, cx, |v, cx| v.toggle_canvas_pen_cursor(cx)))
        .child(settings_toggle("启用压感触控", s.pen.pressure_enabled, "set-canvas-pressure", view, cx, |v, cx| v.toggle_canvas_pressure(cx)))
        .child(settings_toggle("忽略压感", false, "set-canvas-ignore-pressure", view, cx, |v, cx| v.toggle_canvas_ignore_pressure(cx)))
        .child(settings_combo_box(
            "橡皮擦大小",
            "中",
            "set-canvas-eraser-size",
            view,
            cx,
            &["小", "中", "大"],
            |v, cx, idx| v.set_canvas_eraser_size(cx, idx),
        ))
        .child(settings_toggle("选择时隐藏墨迹", false, "set-canvas-hide-ink-select", view, cx, |v, cx| v.toggle_canvas_hide_ink_select(cx)))
        .child(settings_toggle("清除画布同时清除历史", false, "set-canvas-clear-history", view, cx, |v, cx| v.toggle_canvas_clear_history(cx)))
        .child(settings_toggle("清除画布同时清除图片", false, "set-canvas-clear-images", view, cx, |v, cx| v.toggle_canvas_clear_images(cx)))
        .child(settings_toggle("压缩上传图片", false, "set-canvas-compress-upload", view, cx, |v, cx| v.toggle_canvas_compress_upload(cx)))
        .child(settings_toggle("白板展台启动希沃视频展台", false, "set-canvas-exhibit", view, cx, |v, cx| v.toggle_canvas_exhibit(cx)))
        .child(settings_combo_box(
            "保留双曲线渐近线",
            "默认",
            "set-canvas-asymptote",
            view,
            cx,
            &["默认", "开启", "关闭"],
            |v, cx, idx| v.set_canvas_asymptote(cx, idx),
        ))
        .child(settings_toggle("显示圆心", false, "set-canvas-show-center", view, cx, |v, cx| v.toggle_canvas_show_center(cx)))
        .child(settings_toggle("显示坐标单位刻度", false, "set-canvas-show-scale", view, cx, |v, cx| v.toggle_canvas_show_scale(cx)))
        .child(settings_combo_box(
            "曲线平滑模式",
            "默认",
            "set-canvas-smooth-mode",
            view,
            cx,
            &["默认", "Chaikin", "Catmull-Rom"],
            |v, cx, idx| v.set_canvas_smooth_mode(cx, idx),
        ))
        .child(settings_section("画笔自动恢复", dark))
        .child(settings_toggle("画笔自动恢复", false, "set-canvas-auto-restore", view, cx, |v, cx| v.toggle_canvas_auto_restore(cx)))
        .child(settings_row("自动恢复时间点", "00:00", dark))
        .child(settings_combo_box(
            "恢复颜色",
            "当前",
            "set-canvas-restore-color",
            view,
            cx,
            &["当前", "红色", "蓝色", "绿色", "黑色"],
            |v, cx, idx| v.set_canvas_restore_color(cx, idx),
        ))
        .child(settings_slider("恢复宽度", 4.0, 1.0, 40.0, "set-canvas-restore-width", view, cx, |v, cx, val| v.set_canvas_restore_width(cx, val)))
        .child(settings_slider("恢复透明度", 100.0, 0.0, 100.0, "set-canvas-restore-opacity", view, cx, |v, cx, val| v.set_canvas_restore_opacity(cx, val)))
        .child(settings_section("橡皮擦后自动切回", dark))
        .child(settings_toggle("橡皮擦后自动切回", false, "set-canvas-eraser-switch-back", view, cx, |v, cx| v.toggle_canvas_eraser_switch_back(cx)))
        .child(settings_slider("切回延迟", 1.0, 0.1, 5.0, "set-canvas-eraser-delay", view, cx, |v, cx, val| v.set_canvas_eraser_delay(cx, val)))
        .child(settings_section("手势", dark))
        .child(settings_toggle("允许旋转缩放", true, "set-canvas-gesture-scale", view, cx, |v, cx| v.toggle_canvas_gesture_scale(cx)))
        .child(settings_section("手掌擦除", dark))
        .child(settings_toggle("手掌擦除", true, "set-canvas-palm-erase", view, cx, |v, cx| v.toggle_canvas_palm_erase(cx)))
        .child(settings_combo_box(
            "手掌擦除灵敏度",
            "中",
            "set-canvas-palm-sensitivity",
            view,
            cx,
            &["低", "中", "高"],
            |v, cx, idx| v.set_canvas_palm_sensitivity(cx, idx),
        ))
        .into_any_element()
}

/// 墨迹识别 —— 对照 ICC-CE InkRecognitionPage.xaml
fn render_ink_recognition(_view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("墨迹识别"))
        .child(settings_section("墨迹识别", dark))
        .child(settings_toggle("启用墨迹识别", true, "set-ink-recog-enable", _view, cx, |v, cx| v.toggle_ink_recog_enable(cx)))
        .child(settings_combo_box(
            "形状识别引擎",
            "内置",
            "set-ink-recog-engine",
            _view,
            cx,
            &["内置", "第三方"],
            |v, cx, idx| v.set_ink_recog_engine(cx, idx),
        ))
        .child(settings_toggle("手写美化", false, "set-ink-beautify", _view, cx, |v, cx| v.toggle_ink_beautify(cx)))
        .child(settings_combo_box(
            "手写美化字体",
            "楷体",
            "set-ink-beautify-font",
            _view,
            cx,
            &["楷体", "行书", "草书", "宋体"],
            |v, cx, idx| v.set_ink_beautify_font(cx, idx),
        ))
        .child(settings_toggle("矩形块假压感", false, "set-ink-rect-pressure", _view, cx, |v, cx| v.toggle_ink_rect_pressure(cx)))
        .child(settings_toggle("三角形块假压感", false, "set-ink-triangle-pressure", _view, cx, |v, cx| v.toggle_ink_triangle_pressure(cx)))
        .child(settings_section("形状修正", dark))
        .child(settings_toggle("修正三角形", false, "set-ink-fix-triangle", _view, cx, |v, cx| v.toggle_ink_fix_triangle(cx)))
        .child(settings_toggle("修正矩形", false, "set-ink-fix-rect", _view, cx, |v, cx| v.toggle_ink_fix_rect(cx)))
        .child(settings_toggle("修正椭圆", false, "set-ink-fix-ellipse", _view, cx, |v, cx| v.toggle_ink_fix_ellipse(cx)))
        .child(settings_section("自动直线", dark))
        .child(settings_toggle("自动直线", false, "set-ink-auto-line", _view, cx, |v, cx| v.toggle_ink_auto_line(cx)))
        .child(settings_slider("长度阈值", 80.0, 10.0, 500.0, "set-ink-line-threshold", _view, cx, |v, cx, val| v.set_ink_line_threshold(cx, val)))
        .child(settings_slider("灵敏度", 5.0, 1.0, 20.0, "set-ink-line-sensitivity", _view, cx, |v, cx, val| v.set_ink_line_sensitivity(cx, val)))
        .child(settings_toggle("高精度直线", false, "set-ink-line-high-prec", _view, cx, |v, cx| v.toggle_ink_line_high_prec(cx)))
        .child(settings_toggle("暂停直线", false, "set-ink-line-pause", _view, cx, |v, cx| v.toggle_ink_line_pause(cx)))
        .child(settings_slider("暂停延迟", 0.5, 0.1, 3.0, "set-ink-line-pause-delay", _view, cx, |v, cx, val| v.set_ink_line_pause_delay(cx, val)))
        .child(settings_section("线段端点吸附", dark))
        .child(settings_toggle("线段端点吸附", false, "set-ink-snap-endpoint", _view, cx, |v, cx| v.toggle_ink_snap_endpoint(cx)))
        .child(settings_slider("吸附距离", 14.0, 1.0, 100.0, "set-ink-snap-distance", _view, cx, |v, cx, val| v.set_ink_snap_distance(cx, val)))
        .into_any_element()
}

/// 通知设置 —— 对照 ICC-CE NotificationPage.xaml
fn render_notification(_view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("通知设置"))
        .child(settings_section("通知", dark))
        .child(settings_toggle("启用公告", true, "set-notify-announce", _view, cx, |v, cx| v.toggle_notify_announce(cx)))
        .child(settings_toggle("启用强制弹窗", false, "set-notify-force", _view, cx, |v, cx| v.toggle_notify_force(cx)))
        .child(settings_toggle("启用动态", true, "set-notify-dynamic", _view, cx, |v, cx| v.toggle_notify_dynamic(cx)))
        .child(settings_toggle("启用 Windows 通知", true, "set-notify-win", _view, cx, |v, cx| v.toggle_notify_win(cx)))
        .child(settings_section("听写免打扰", dark))
        .child(settings_toggle("听写免打扰", false, "set-notify-dictation", _view, cx, |v, cx| v.toggle_notify_dictation(cx)))
        .child(settings_toggle("PPT 模式免打扰", false, "set-notify-ppt", _view, cx, |v, cx| v.toggle_notify_ppt(cx)))
        .child(settings_toggle("白板模式免打扰", false, "set-notify-board", _view, cx, |v, cx| v.toggle_notify_board(cx)))
        .child(settings_section("通知提供商", dark))
        .child(settings_button("通知提供商管理", "管理...", dark, cx, |v, cx| v.notify_provider_manage(cx)))
        .child(settings_row("提供商列表", "动态加载", dark))
        .child(settings_section("行为", dark))
        .child(settings_combo_box(
            "通知位置",
            "右下角",
            "set-notify-position",
            _view,
            cx,
            &["右下角", "左下角", "右上角", "左上角"],
            |v, cx, idx| v.set_notify_position(cx, idx),
        ))
        .child(settings_combo_box(
            "动画模式",
            "淡入淡出",
            "set-notify-animation",
            _view,
            cx,
            &["淡入淡出", "滑入", "弹出"],
            |v, cx, idx| v.set_notify_animation(cx, idx),
        ))
        .child(settings_slider("更新通知持续时间", 5.0, 1.0, 30.0, "set-notify-duration-update", _view, cx, |v, cx, val| v.set_notify_duration_update(cx, val)))
        .child(settings_slider("紧急通知持续时间", 10.0, 1.0, 60.0, "set-notify-duration-urgent", _view, cx, |v, cx, val| v.set_notify_duration_urgent(cx, val)))
        .child(settings_slider("重要通知持续时间", 8.0, 1.0, 60.0, "set-notify-duration-important", _view, cx, |v, cx, val| v.set_notify_duration_important(cx, val)))
        .child(settings_slider("提醒通知持续时间", 6.0, 1.0, 60.0, "set-notify-duration-reminder", _view, cx, |v, cx, val| v.set_notify_duration_reminder(cx, val)))
        .child(settings_slider("其他通知持续时间", 4.0, 1.0, 60.0, "set-notify-duration-other", _view, cx, |v, cx, val| v.set_notify_duration_other(cx, val)))
        .child(settings_section("操作", dark))
        .child(
            div().px(px(10.)).py(px(6.)).rounded(px(6.))
                .bg(Theme::accent(dark)).text_size(px(12.)).text_color(gpui::rgb(0xffffff))
                .child("测试通知")
                .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| { v.notify_test(cx); cx.notify(); })),
        )
        .into_any_element()
}

/// 公告中心
fn render_announcement_center(_view: &CanvasView, _cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("公告中心"))
        .child(div().text_size(px(12.)).text_color(Theme::muted(dark)).child("暂无公告"))
        .into_any_element()
}

/// 开发者模式 —— 对照 ICC-CE ExperimentalPage.xaml / 开发者模式
fn render_experimental(view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("开发者模式"))
        .child(div().text_size(px(12.)).text_color(Theme::muted(dark)).child("ICC-CE 开发者模式：FPS 显示、控制台、日志级别、性能监控等。"))
        .child(settings_section("开发者模式", dark))
        .child(settings_toggle("开发者模式总开关", view.dev_mode, "set-dev-mode", view, cx, |v, cx| v.toggle_dev_mode(cx)))
        .child(settings_toggle("显示 FPS", view.dev_show_fps, "set-dev-show-fps", view, cx, |v, cx| v.toggle_dev_show_fps(cx)))
        .child(settings_toggle("显示控制台", view.dev_show_console, "set-dev-show-console", view, cx, |v, cx| v.toggle_dev_show_console(cx)))
        .child(settings_section("实验性功能", dark))
        .child(settings_toggle("全屏辅助", false, "set-exp-fullscreen", view, cx, |v, cx| v.toggle_exp_fullscreen(cx)))
        .child(settings_toggle("边缘手势工具", false, "set-exp-edge", view, cx, |v, cx| v.toggle_exp_edge(cx)))
        .child(settings_toggle("强制全屏", false, "set-exp-force-full", view, cx, |v, cx| v.toggle_exp_force_full(cx)))
        .child(settings_toggle("DPI 变更检测", true, "set-exp-dpi", view, cx, |v, cx| v.toggle_exp_dpi(cx)))
        .child(settings_toggle("分辨率变更检测", true, "set-exp-res", view, cx, |v, cx| v.toggle_exp_res(cx)))
        .into_any_element()
}

/// 存储管理 —— 对照 ICC-CE StoragePage.xaml
fn render_storage(_view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("存储管理"))
        .child(settings_section("概览", dark))
        .child(settings_row("总用量", "1.2 GB", dark))
        .child(div().flex().gap(px(8.)).mt(px(8.))
            .child(div().id("storage-refresh").px(px(10.)).py(px(4.)).rounded(px(4.))
                .bg(Theme::accent(dark)).text_size(px(12.)).text_color(gpui::rgb(0xffffff))
                .child("刷新")
                .on_mouse_down(MouseButton::Left, cx.listener(|_, _e, _w, cx| { cx.notify(); })))
            .child(div().id("storage-open").px(px(10.)).py(px(4.)).rounded(px(4.))
                .border_1().border_color(Theme::toolbar_border(dark))
                .text_size(px(12.)).text_color(Theme::muted(dark))
                .child("打开应用文件夹")
                .on_mouse_down(MouseButton::Left, cx.listener(|_, _e, _w, cx| { cx.notify(); }))))
        .child(settings_section("分类详情", dark))
        .child(settings_section("核心文件", dark))
        .child(settings_row("不可清理", "系统核心文件，不支持清理", dark))
        .child(settings_section("日志", dark))
        .child(settings_row("清理", "240 MB", dark))
        .child(settings_button("清理日志", "执行清理", dark, cx, |v, cx| v.storage_clean_logs(cx)))
        .child(settings_section("墨迹", dark))
        .child(settings_row("清理", "380 MB", dark))
        .child(settings_button("清理墨迹", "执行清理", dark, cx, |v, cx| v.storage_clean_ink(cx)))
        .child(settings_section("备份", dark))
        .child(settings_row("清理", "560 MB", dark))
        .child(settings_button("清理备份", "执行清理", dark, cx, |v, cx| v.storage_clean_backup(cx)))
        .child(settings_section("自定义文件", dark))
        .child(settings_row("自定义文件说明", "用户自定义的图片、字体、主题等文件", dark))
        .child(settings_section("插件", dark))
        .child(settings_row("插件说明", "已安装插件占用空间", dark))
        .child(settings_section("自动更新", dark))
        .child(settings_row("清理", "待定", dark))
        .child(settings_button("清理更新缓存", "执行清理", dark, cx, |v, cx| v.storage_clean_update_cache(cx)))
        .child(settings_section("其他", dark))
        .child(settings_row("其他", "临时文件、缓存等", dark))
        .into_any_element()
}

/// 备份与还原 —— 对照 ICC-CE BackupPage.xaml
fn render_backup(_view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("备份与还原"))
        .child(settings_section("备份与还原", dark))
        .child(settings_toggle("更新前自动备份", true, "set-backup-auto", _view, cx, |v, cx| v.toggle_backup_auto(cx)))
        .child(settings_section("定期自动备份", dark))
        .child(settings_toggle("定期自动备份", false, "set-backup-sched", _view, cx, |v, cx| v.toggle_backup_sched(cx)))
        .child(settings_combo_box(
            "备份间隔",
            "7 天",
            "set-backup-interval",
            _view,
            cx,
            &["1 天", "3 天", "7 天", "15 天", "30 天"],
            |v, cx, idx| v.set_backup_interval(cx, idx),
        ))
        .child(settings_section("手动操作", dark))
        .child(div().flex().gap(px(8.)).mt(px(8.))
            .child(div().id("backup-manual").px(px(10.)).py(px(4.)).rounded(px(4.))
                .bg(Theme::accent(dark)).text_size(px(12.)).text_color(gpui::rgb(0xffffff))
                .child("手动备份")
                .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| { v.backup_manual(cx); cx.notify(); })))
            .child(div().id("backup-restore").px(px(10.)).py(px(4.)).rounded(px(4.))
                .border_1().border_color(Theme::toolbar_border(dark))
                .text_size(px(12.)).text_color(Theme::muted(dark))
                .child("还原备份")
                .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| { v.backup_restore(cx); cx.notify(); }))))
        .into_any_element()
}

/// 云存储 —— 对照 ICC-CE CloudStoragePage.xaml
fn render_cloud_storage(view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("云存储管理"))
        .child(settings_section("云存储管理", dark))
        .child(settings_row("上传延迟", "500 ms", dark))
        .child(settings_section("上传提供商", dark))
        .child(settings_row("提供商列表", "动态加载", dark))
        .child(settings_section("Dlass", dark))
        .child(settings_section("用户令牌", dark))
        .child(settings_combo_box(
            "已保存令牌",
            "无",
            "set-cloud-token",
            view,
            cx,
            &["无", "令牌1", "令牌2"],
            |v, cx, idx| v.set_cloud_token(cx, idx),
        ))
        .child(settings_row("新令牌", "待输入", dark))
        .child(settings_button("令牌操作", "添加/删除/刷新", dark, cx, |v, cx| v.cloud_token_op(cx)))
        .child(settings_row("连接状态", "未连接", dark))
        .child(settings_combo_box(
            "班级选择",
            "无",
            "set-cloud-class",
            view,
            cx,
            &["无", "班级A", "班级B", "班级C"],
            |v, cx, idx| v.set_cloud_class(cx, idx),
        ))
        .child(settings_toggle("自动上传笔记", false, "set-cloud-auto-upload", view, cx, |v, cx| v.toggle_cloud_auto_upload(cx)))
        .child(settings_section("WebDAV", dark))
        .child(settings_section("WebDAV 设置", dark))
        .child(settings_row("WebDAV URL", &view.webdav_url, dark))
        .child(settings_row("用户名", &view.webdav_user, dark))
        .child(settings_row("密码", if view.webdav_password.is_empty() { "●●●●●●" } else { "已设置" }, dark))
        .child(settings_row("根目录", &view.webdav_root, dark))
        .child(settings_button("操作", "连接/断开", dark, cx, |v, cx| v.cloud_webdav_connect(cx)))
        .child(settings_button("上传文档", "上传到云端", dark, cx, |v, cx| v.cloud_webdav_upload_document(cx)))
        .child(settings_button("下载文档", "从云端下载", dark, cx, |v, cx| v.cloud_webdav_download_document(cx)))
        .child(if view.webdav_connected {
            div().text_size(px(12.)).text_color(Theme::ink(dark)).child("状态：已连接").into_any_element()
        } else {
            div().text_size(px(12.)).text_color(Theme::muted(dark)).child("状态：未连接").into_any_element()
        })
        .into_any_element()
}

/// 工具栏外观
fn render_toolbar_appearance(_view: &CanvasView, _cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("工具栏外观"))
        .child(settings_section("基本", dark))
        .child(settings_row("浮动栏缩放", "100%", dark))
        .child(settings_section("浮动栏透明度", dark))
        .child(settings_row("浮动栏透明度", "100%", dark))
        .child(settings_row("PPT 中浮动栏透明度", "100%", dark))
        .into_any_element()
}

/// 工具栏菜单
fn render_toolbar_menu(_view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("工具栏菜单"))
        .child(settings_section("已添加的菜单项", dark))
        .child(settings_row("菜单项", "3×3 布局，最多 9 个", dark))
        .child(settings_section("可添加的菜单项", dark))
        .child(settings_row("可用菜单项库", "可选", dark))
        .child(
            div().px(px(10.)).py(px(4.)).rounded(px(4.))
                .border_1().border_color(Theme::toolbar_border(dark))
                .text_size(px(12.)).text_color(Theme::muted(dark))
                .child("恢复默认布局")
                .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| { v.toolbar_menu_reset(cx); cx.notify(); })),
        )
        .into_any_element()
}

/// 白板工具栏
fn render_board_toolbar(_view: &CanvasView, _cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("白板工具栏"))
        .child(settings_section("配置方案", dark))
        .child(settings_row("配置方案", "默认", dark))
        .child(settings_section("区域选择", dark))
        .child(settings_row("区域", "中央", dark))
        .into_any_element()
}

/// 白板外观 —— 对照 ICC-CE BoardAppearancePage.xaml（白板/黑板/深色/自定义RGB背景切换）
fn render_board_appearance(view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("白板外观"))
        .child(div().text_size(px(12.)).text_color(Theme::muted(dark)).child("ICC-CE 白板背景切换：白板、黑板、深色、自定义RGB。"))
        .child(settings_section("背景模式", dark))
        .child(settings_combo_box(
            "白板背景",
            match view.board_bg_mode { 0=>"白板", 1=>"黑板", 2=>"深色", _=>"自定义RGB" },
            "set-board-bg-mode",
            view,
            cx,
            &["白板", "黑板", "深色", "自定义RGB"],
            |v, cx, idx| v.set_board_bg_mode(cx, idx),
        ))
        .child(if view.board_bg_mode == 3 {
            div().flex().flex_col().gap(px(8.))
                .child(settings_section("自定义RGB", dark))
                .child(settings_row("R", view.board_bg_r.to_string(), dark))
                .child(settings_row("G", view.board_bg_g.to_string(), dark))
                .child(settings_row("B", view.board_bg_b.to_string(), dark))
                .child(settings_button("应用颜色", "应用自定义背景色", dark, cx, |v, cx| {
                    v.set_board_bg_rgb(cx, (v.board_bg_r, v.board_bg_g, v.board_bg_b));
                    cx.notify();
                }))
                .into_any_element()
        } else {
            div().into_any_element()
        })
        .into_any_element()
}

/// 白板菜单
fn render_board_menu(_view: &CanvasView, _cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("白板菜单"))
        .child(settings_section("已添加的菜单项", dark))
        .child(settings_row("菜单项", "3×3 布局，最多 9 个", dark))
        .child(settings_section("可添加的菜单项", dark))
        .child(settings_row("可用菜单项库", "可选", dark))
        .into_any_element()
}

/// 自动化
fn render_automation_workflow(_view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("自动化"))
        .child(settings_section("预设自动化", dark))
        .child(settings_row("希沃白板 5", "关", dark))
        .child(settings_row("鸿合白板", "关", dark))
        .child(settings_row("文香白板", "关", dark))
        .child(settings_section("自动结束", dark))
        .child(settings_row("PPT 工具", "关", dark))
        .child(settings_section("自动保存", dark))
        .child(settings_toggle("自动保存墨迹", true, "set-auto-save-ink", _view, cx, |v, cx| v.toggle_auto_save_ink(cx)))
        .child(settings_section("浮动栏拦截", dark))
        .child(settings_row("希沃系列", "未配置", dark))
        .into_any_element()
}

/// Debug
fn render_debug(_view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("Debug"))
        .child(settings_section("Debug", dark))
        .child(settings_toggle("显示控制台", false, "set-debug-console", _view, cx, |v, cx| v.toggle_debug_console(cx)))
        .child(settings_section("图标设置", dark))
        .child(settings_row("Customization", "可用", dark))
        .into_any_element()
}

/// 浮动栏主题
fn render_floating_bar_theme(_view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("浮动栏主题"))
        .child(
            div().px(px(10.)).py(px(4.)).rounded(px(4.))
                .bg(Theme::accent(dark)).text_size(px(12.)).text_color(gpui::rgb(0xffffff))
                .child("打开主题文件夹")
                .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| { v.floating_theme_folder(cx); cx.notify(); })),
        )
        .child(settings_section("主题列表", dark))
        .child(settings_row("主题", "默认主题（内置）", dark))
        .into_any_element()
}

/// 浮动栏主题市场
fn render_floating_bar_theme_market(_view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("浮动栏主题市场"))
        .child(
            div().flex().gap(px(8.)).mt(px(8.))
                .child(div().id("theme-refresh").px(px(10.)).py(px(4.)).rounded(px(4.))
                    .bg(Theme::accent(dark)).text_size(px(12.)).text_color(gpui::rgb(0xffffff))
                    .child("刷新")
                    .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| { v.floating_theme_folder(cx); cx.notify(); })))
                .child(div().id("theme-folder").px(px(10.)).py(px(4.)).rounded(px(4.))
                    .border_1().border_color(Theme::toolbar_border(dark))
                    .text_size(px(12.)).text_color(Theme::muted(dark))
                    .child("打开主题文件夹")
                    .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| { v.floating_theme_folder(cx); cx.notify(); }))),
        )
        .child(settings_section("市场主题列表", dark))
        .child(settings_row("主题", "暂无", dark))
        .into_any_element()
}

/// 插件
fn render_plugin(_view: &CanvasView, _cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("插件"))
        .child(settings_section("无", dark))
        .child(settings_row("插件数量", "0", dark))
        .into_any_element()
}

/// 插件市场
fn render_plugin_marketplace(_view: &CanvasView, cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("插件市场"))
        .child(
            div().flex().gap(px(8.)).mt(px(8.))
                .child(div().id("plugin-refresh").px(px(10.)).py(px(4.)).rounded(px(4.))
                    .bg(Theme::accent(dark)).text_size(px(12.)).text_color(gpui::rgb(0xffffff))
                    .child("刷新")
                    .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| { v.plugin_refresh(cx); cx.notify(); })))
                .child(div().id("plugin-folder").px(px(10.)).py(px(4.)).rounded(px(4.))
                    .border_1().border_color(Theme::toolbar_border(dark))
                    .text_size(px(12.)).text_color(Theme::muted(dark))
                    .child("打开插件文件夹")
                    .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| { v.plugin_folder(cx); cx.notify(); }))),
        )
        .child(settings_section("插件列表", dark))
        .child(settings_row("插件", "暂无", dark))
        .into_any_element()
}

/// 友情链接
fn render_friendly_links(_view: &CanvasView, _cx: &mut Context<CanvasView>, dark: bool) -> gpui::AnyElement {
    div()
        .flex().flex_col().gap(px(10.))
        .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("友情链接"))
        .child(div().text_size(px(12.)).text_color(Theme::muted(dark)).child("（动态内容）"))
        .into_any_element()
}

/// 渲染完整设置窗口（导航栏 + 内容区）
pub fn render_settings_window(
    state: &SettingsWindowState,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
) -> gpui::AnyElement {
    let dark = view.dark_mode;

    div()
        .absolute()
        .top(px(40.))
        .left(px(40.))
        .w(px(900.))
        .h(px(600.))
        .bg(Theme::toolbar_bg(dark))
        .border_1().border_color(Theme::toolbar_border(dark))
        .rounded(px(12.))
        .shadow_2xl()
        .flex()
        .child(render_navbar(state, dark, cx))
        .child(
            div().flex_1().flex_auto().p(px(16.))
                .child(render_settings_page(state.selected, view, cx))
        )
        .child(
            div().absolute().top(px(12.)).right(px(12.))
                .px(px(8.)).py(px(4.)).rounded(px(6.))
                .bg(rgba(0xc0_392b_ff)).text_size(px(12.)).text_color(gpui::rgb(0xffffff))
                .child("关闭")
                .on_mouse_down(MouseButton::Left, cx.listener(|v, _e, _w, cx| {
                    v.show_settings = false;
                    cx.notify();
                }))
        )
        .into_any_element()
}
