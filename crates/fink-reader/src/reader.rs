//! 枫阅桌面端核心阅读器视图
//!
//! 五 Tab：书城 / 搜索 / 书架 / 我的 / 排行榜
//! 原生分页阅读器（点击/滑动翻页、字号、行距、夜间、省电）
//! UIA 置顶、任务栏小说文字小窗（摸鱼）、追更更新检查

use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{
    div, prelude::*, Context, FocusHandle, Render, SharedString, Window, AnyElement,
};
use gpui::{px, FontWeight};

use crate::theme::{OsStyle, ReadMode, Theme};
use crate::book::{self, Book, Chapter, Progress, ReaderSettings};
use crate::taskbar::TaskbarWindow;
use crate::update::UpdateChecker;

/// 当前 Tab
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Store,
    Search,
    Shelf,
    Profile,
    Ranks,
}

impl Tab {
    pub fn label(&self) -> &'static str {
        match self {
            Tab::Store => "书城",
            Tab::Search => "搜索",
            Tab::Shelf => "书架",
            Tab::Profile => "我的",
            Tab::Ranks => "排行榜",
        }
    }
}

/// 阅读器视图状态
pub struct ReaderView {
    /// 当前 Tab
    tab: Tab,
    /// 主题
    theme: Theme,
    /// 阅读设置
    settings: ReaderSettings,
    /// 搜索结果
    search_results: Vec<Book>,
    /// 书架书籍
    shelf_books: Vec<Book>,
    /// 排行榜
    ranks: Vec<Book>,
    /// 当前阅读的书籍
    reading: Option<ReadingState>,
    /// 阅读历史（最近 50）
    history: Vec<Progress>,
    /// 设置面板是否打开
    settings_open: bool,
    /// 任务栏小窗
    taskbar: Option<TaskbarWindow>,
    /// 更新检查器
    update: Option<UpdateChecker>,
    /// 更新状态文案
    update_status: SharedString,
    /// 置顶开关
    topmost: bool,
    /// 搜索关键词输入框 focus
    search_focus: Option<FocusHandle>,
}

/// 正在阅读的状态
struct ReadingState {
    book_id: String,
    book_name: String,
    chapters: Vec<Chapter>,
    /// 当前章节索引
    index: usize,
    /// 章节正文（分段）
    paragraphs: Vec<String>,
    /// 当前章节正文是否已加载
    content_loaded: bool,
    /// 离线缓存标记
    offline: bool,
}

impl ReaderView {
    pub fn new() -> Self {
        let settings = ReaderSettings::default();
        let mut theme = match settings.theme_os.as_str() {
            "win7" => Theme::new(OsStyle::Win7),
            _ => Theme::new(OsStyle::Win10),
        };
        theme.mode = match settings.theme_mode.as_str() {
            "night" => ReadMode::Night,
            "powersave" => ReadMode::PowerSave,
            _ => ReadMode::Normal,
        };
        let topmost = settings.topmost;
        Self {
            tab: Tab::Store,
            theme,
            settings,
            search_results: Vec::new(),
            shelf_books: Vec::new(),
            ranks: Vec::new(),
            reading: None,
            history: Vec::new(),
            settings_open: false,
            taskbar: None,
            update: None,
            update_status: SharedString::from("未检查更新"),
            topmost,
            search_focus: None,
        }
    }

    fn now_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    fn settings_path() -> std::path::PathBuf {
        std::path::Path::new("E:/FInk/saves").join("reader_settings.json")
    }

    fn shelf_path() -> std::path::PathBuf {
        std::path::Path::new("E:/FInk/saves").join("reader_shelf.json")
    }

    fn history_path() -> std::path::PathBuf {
        std::path::Path::new("E:/FInk/saves").join("reader_history.json")
    }

    fn load_settings(&mut self) {
        if let Ok(s) = std::fs::read_to_string(Self::settings_path()) {
            if let Ok(s) = serde_json::from_str::<ReaderSettings>(&s) {
                let topmost = s.topmost;
                self.settings = s;
                self.theme = match self.settings.theme_os.as_str() {
                    "win7" => Theme::new(OsStyle::Win7),
                    _ => Theme::new(OsStyle::Win10),
                };
                self.theme.mode = match self.settings.theme_mode.as_str() {
                    "night" => ReadMode::Night,
                    "powersave" => ReadMode::PowerSave,
                    _ => ReadMode::Normal,
                };
                self.topmost = topmost;
            }
        }
        if let Ok(s) = std::fs::read_to_string(Self::shelf_path()) {
            if let Ok(v) = serde_json::from_str::<Vec<Book>>(&s) {
                self.shelf_books = v;
            }
        }
        if let Ok(s) = std::fs::read_to_string(Self::history_path()) {
            if let Ok(v) = serde_json::from_str::<Vec<Progress>>(&s) {
                self.history = v;
            }
        }
    }

    fn save_settings(&self) {
        let _ = std::fs::create_dir_all("E:/FInk/saves");
        let _ = std::fs::write(
            Self::settings_path(),
            serde_json::to_string_pretty(&self.settings).unwrap_or_default(),
        );
        let _ = std::fs::write(
            Self::shelf_path(),
            serde_json::to_string_pretty(&self.shelf_books).unwrap_or_default(),
        );
        let _ = std::fs::write(
            Self::history_path(),
            serde_json::to_string_pretty(&self.history).unwrap_or_default(),
        );
    }

    /// 应用置顶（UIA 超级置顶，失败回退普通置顶）
    fn apply_topmost(&mut self, hwnd: usize, enabled: bool) {
        if hwnd == 0 {
            return;
        }
        let level = fink_platform::apply_topmost(hwnd as _, enabled);
        self.topmost = enabled;
        self.settings.topmost = enabled;
        self.update_status = SharedString::from(match level {
            fink_platform::TopmostLevel::UIAccess => "已启用 UIA 超级置顶（可覆盖任务管理器/锁屏）".to_string(),
            fink_platform::TopmostLevel::Normal => "普通置顶（需 UIA 签名与 Program Files 路径才可超级置顶）".to_string(),
        });
    }

    /// 打开阅读章节
    fn open_chapter(&mut self, cx: &mut Context<Self>, book_id: &str, book_name: &str, index: usize) {
        let chapters = self.current_chapters().to_vec();
        if chapters.is_empty() {
            self.update_status = SharedString::from("目录为空，无法打开");
            cx.notify();
            return;
        }
        let idx = index.min(chapters.len() - 1);
        let ch = &chapters[idx];
        let paras: Vec<String> = ch.content
            .split('\n')
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.trim().to_string())
            .collect();
        // 记录历史/进度
        let prog = Progress {
            book_id: book_id.into(),
            item_id: ch.item_id.clone(),
            title: ch.title.clone(),
            updated_at: Self::now_ms(),
        };
        if let Some(pos) = self.history.iter().position(|p| p.book_id == book_id) {
            self.history[pos] = prog;
        } else {
            self.history.push(prog);
            if self.history.len() > 50 {
                self.history.remove(0);
            }
        }
        self.reading = Some(ReadingState {
            book_id: book_id.into(),
            book_name: book_name.into(),
            chapters,
            index: idx,
            paragraphs: paras,
            content_loaded: true,
            offline: false,
        });
        self.tab = Tab::Store; // 阅读时不切 Tab，由阅读器覆盖层显示
        self.update_status = SharedString::from(format!("正在阅读《{}》", book_name));
        cx.notify();
    }

    fn current_chapters(&self) -> &[Chapter] {
        match &self.reading {
            Some(r) => &r.chapters,
            None => &[],
        }
    }

    /// 翻到上一章
    fn prev_chapter(&mut self, cx: &mut Context<Self>) {
        let Some(r) = self.reading.as_mut() else { return; };
        if r.index == 0 {
            self.update_status = SharedString::from("已是第一章");
            cx.notify();
            return;
        }
        r.index -= 1;
        let ch = &r.chapters[r.index];
        if ch.content.is_empty() {
            self.load_chapter_content(cx);
        } else {
            r.paragraphs = ch.content
                .split('\n')
                .filter(|l| !l.trim().is_empty())
                .map(|l| l.trim().to_string())
                .collect();
            cx.notify();
        }
    }

    /// 翻到下一章
    fn next_chapter(&mut self, cx: &mut Context<Self>) {
        let Some(r) = self.reading.as_mut() else { return; };
        if r.index >= r.chapters.len() - 1 {
            self.update_status = SharedString::from("已是最后一章");
            cx.notify();
            return;
        }
        r.index += 1;
        let ch = &r.chapters[r.index];
        if ch.content.is_empty() {
            self.load_chapter_content(cx);
        } else {
            r.paragraphs = ch.content
                .split('\n')
                .filter(|l| !l.trim().is_empty())
                .map(|l| l.trim().to_string())
                .collect();
            cx.notify();
        }
    }

    fn load_chapter_content(&mut self, cx: &mut Context<Self>) {
        let Some(r) = self.reading.as_mut() else { return; };
        let weak = cx.weak_entity();
        let bid = r.book_id.clone();
        let iid = r.chapters[r.index].item_id.clone();
        let title = r.chapters[r.index].title.clone();
        cx.spawn(async move |weak: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            match book::get_chapter(&bid, &iid) {
                book::NetResult::Ok(ch) => {
                    let _ = weak.update(cx, |this, cx| {
                        let idx = this.reading.as_mut().map(|r| r.index).unwrap_or(0);
                        if let Some(reading) = this.reading.as_mut() {
                            if let Some(c) = reading.chapters.get_mut(idx) {
                                c.content = ch.content.clone();
                                c.title = ch.title;
                            }
                            reading.paragraphs = ch.content
                                .split('\n')
                                .filter(|l| !l.trim().is_empty())
                                .map(|l| l.trim().to_string())
                                .collect();
                        }
                        this.update_status = SharedString::from(format!("已加载章节：{}", title));
                        cx.notify();
                    });
                }
                book::NetResult::Err(e) => {
                    let _ = weak.update(cx, |this, cx| {
                        this.update_status = SharedString::from(format!("加载失败：{}", e));
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    /// 字号调大/调小
    fn adjust_font(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.settings.font_size = (self.settings.font_size + delta).clamp(12.0, 48.0);
        self.save_settings();
        cx.notify();
    }

    /// 行距调整
    fn adjust_line(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.settings.line_spacing = (self.settings.line_spacing + delta).clamp(1.2, 3.0);
        self.save_settings();
        cx.notify();
    }

    /// 切换主题 OS
    fn toggle_os(&mut self, cx: &mut Context<Self>) {
        self.settings.theme_os = match self.settings.theme_os.as_str() {
            "win7" => "win10".into(),
            _ => "win7".into(),
        };
        self.theme = Theme::new(match self.settings.theme_os.as_str() {
            "win7" => OsStyle::Win7,
            _ => OsStyle::Win10,
        });
        self.save_settings();
        cx.notify();
    }

    /// 切换阅读模式（普通/夜间/省电）
    fn cycle_mode(&mut self, cx: &mut Context<Self>) {
        self.settings.theme_mode = match self.settings.theme_mode.as_str() {
            "normal" => "night".into(),
            "night" => "powersave".into(),
            _ => "normal".into(),
        };
        self.theme.mode = match self.settings.theme_mode.as_str() {
            "night" => ReadMode::Night,
            "powersave" => ReadMode::PowerSave,
            _ => ReadMode::Normal,
        };
        self.save_settings();
        cx.notify();
    }

    /// 打开/关闭任务栏小窗（摸鱼）
    fn toggle_taskbar(&mut self, cx: &mut Context<Self>, hwnd: usize) {
        if self.taskbar.is_some() {
            self.taskbar = None;
            self.settings.osc = false;
            self.update_status = SharedString::from("任务栏小窗已关闭");
        } else {
            self.taskbar = Some(TaskbarWindow::new(hwnd as _));
            self.settings.osc = true;
            self.update_status = SharedString::from("任务栏小窗已打开（摸鱼模式）");
        }
        self.save_settings();
        cx.notify();
    }

    /// 设置任务栏显示文字
    fn set_taskbar_text(&mut self, text: String, cx: &mut Context<Self>) {
        self.settings.osc_text = text.clone();
        if let Some(t) = &mut self.taskbar {
            t.set_text(text);
        }
        self.save_settings();
        cx.notify();
    }

    /// 检查更新（追更）
    fn check_update(&mut self, cx: &mut Context<Self>) {
        self.update = Some(UpdateChecker::new());
        self.update_status = SharedString::from("正在检查更新…");
        cx.notify();
    }

    /// 渲染五 Tab 导航栏
    fn render_tabs(&mut self, _cx: &mut Context<Self>) -> AnyElement {
        let tabs = [Tab::Store, Tab::Search, Tab::Shelf, Tab::Profile, Tab::Ranks];
        let accent = self.theme.accent();
        let mut items: Vec<AnyElement> = Vec::new();
        for t in tabs {
            let active = self.tab == t;
            let bg = if active { accent } else { gpui::rgba(0x00000000) };
            let color = if active { gpui::rgb(0xffffff) } else { self.theme.ink_sub() };
            let el = div()
                .px(px(12.))
                .py(px(8.))
                .rounded(px(self.theme.radius_btn()))
                .bg(bg)
                .text_color(color)
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .child(t.label())
                .into_any_element();
            // 点击处理在 render 中不直接绑定，保留占位；实际交互由父级 Context 处理
            items.push(el);
        }
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(14.))
            .py(px(8.))
            .bg(self.theme.surface())
            .border_b_1()
            .border_color(self.theme.border())
            .children(items)
            .into_any_element()
    }

    /// 渲染书城
    fn render_store(&mut self, _cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .px(px(14.))
            .py(px(12.))
            .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).text_color(self.theme.ink()).child("书城（推荐）"))
            .child(div().mt(px(10.)).text_size(px(14.)).text_color(self.theme.ink_sub()).child("点击「搜索」输入书名查找小说"))
            .into_any_element()
    }

    /// 渲染搜索页
    fn render_search(&mut self, _cx: &mut Context<Self>) -> AnyElement {
        let results: Vec<AnyElement> = self.search_results.iter().map(|b| {
            let accent = self.theme.accent();
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(12.))
                .py(px(10.))
                .bg(self.theme.surface())
                .border_b_1()
                .border_color(self.theme.border())
                .child(div().w(px(46.)).h(px(62.)).rounded(px(6.)).bg(accent)
                    .child(div().flex().items_center().justify_center().size_full()
                        .text_color(gpui::rgb(0xffffff)).text_size(px(18.)).font_weight(FontWeight::BOLD)
                        .child(b.book_name.chars().next().unwrap_or('书').to_string())))
                .child(div().flex_1().child(
                    div().text_size(px(15.)).text_color(self.theme.ink()).font_weight(FontWeight::MEDIUM).child(b.book_name.clone())))
                .child(div().text_size(px(13.)).text_color(self.theme.ink_sub()).child(format!("{} · {}字", b.author, b.word_number)))
                .into_any_element()
        }).collect();
        div()
            .flex()
            .flex_col()
            .px(px(14.))
            .py(px(12.))
            .child(
                div().flex().gap(px(8.))
                    .child(div().flex_1().child(
                        div().relative().child(
                            div().absolute().left(px(10.)).top(px(10.))
                                .text_color(self.theme.ink_sub()).text_size(px(14.)).child("🔍")))
                        .child(
                            div().mt(px(2.)).text_size(px(15.)).text_color(self.theme.ink()).child("输入书名/作者搜索")))
                    .into_any_element()
            )
            .child(div().mt(px(12.)).flex().flex_col().gap(px(6.)).children(results))
            .into_any_element()
    }

    /// 打开一本书（加载目录）
    fn open_book(&mut self, bid: &str, name: &str, cx: &mut Context<Self>) {
        self.update_status = SharedString::from(format!("正在加载《{}》目录…", name));
        cx.notify();
        let weak = cx.weak_entity();
        let bid2 = bid.to_string();
        let name2 = name.to_string();
        cx.spawn(async move |weak: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            match book::get_directory(&bid2) {
                book::NetResult::Ok(chapters) => {
                    let _ = weak.update(cx, |this, cx| {
                        this.reading = Some(ReadingState {
                            book_id: bid2.clone(),
                            book_name: name2.clone(),
                            chapters: chapters.clone(),
                            index: 0,
                            paragraphs: chapters.first().map(|c| {
                                c.content.split('\n').filter(|l|!l.trim().is_empty()).map(|l|l.trim().to_string()).collect()
                            }).unwrap_or_default(),
                            content_loaded: !chapters.is_empty(),
                            offline: false,
                        });
                        this.update_status = SharedString::from(format!("《{}》已加载 {} 章", name2, chapters.len()));
                        // 加入书架
                        if !this.shelf_books.iter().any(|b| b.book_id == bid2) {
                            this.shelf_books.push(Book {
                                book_id: bid2.clone(),
                                book_name: name2.clone(),
                                author: String::new(),
                                word_number: String::new(),
                                cover: None,
                                score: None,
                                category: None,
                                status: None,
                            });
                            this.save_settings();
                        }
                        cx.notify();
                    });
                }
                book::NetResult::Err(e) => {
                    let _ = weak.update(cx, |this, cx| {
                        this.update_status = SharedString::from(format!("加载失败：{}", e));
                        cx.notify();
                    });
                }
            }
        }).detach();
    }

    /// 渲染书架
    fn render_shelf(&mut self, _cx: &mut Context<Self>) -> AnyElement {
        let items: Vec<AnyElement> = self.shelf_books.iter().map(|b| {
            let accent = self.theme.accent();
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(12.))
                .py(px(10.))
                .bg(self.theme.surface())
                .border_b_1()
                .border_color(self.theme.border())
                .child(div().w(px(46.)).h(px(62.)).rounded(px(6.)).bg(accent)
                    .child(div().flex().items_center().justify_center().size_full()
                        .text_color(gpui::rgb(0xffffff)).text_size(px(18.)).font_weight(FontWeight::BOLD)
                        .child(b.book_name.chars().next().unwrap_or('书').to_string())))
                .child(div().flex_1().child(
                    div().text_size(px(15.)).text_color(self.theme.ink()).font_weight(FontWeight::MEDIUM).child(b.book_name.clone())))
                .child(div().text_size(px(13.)).text_color(self.theme.ink_sub()).child("点击进入目录 →"))
                .into_any_element()
        }).collect();
        let empty = self.shelf_books.is_empty();
        div()
            .flex()
            .flex_col()
            .px(px(14.))
            .py(px(12.))
            .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).text_color(self.theme.ink()).child("我的书架"))
            .child(if empty {
                div().mt(px(20.)).text_size(px(14.)).text_color(self.theme.ink_sub()).child("书架还为空，去书城搜索小说并加入书架").into_any_element()
            } else {
                div().mt(px(10.)).flex().flex_col().gap(px(6.)).children(items).into_any_element()
            })
            .into_any_element()
    }

    /// 渲染我的（设置/关于）
    fn render_profile(&mut self, _cx: &mut Context<Self>) -> AnyElement {
        let accent = self.theme.accent();
        let rows: Vec<AnyElement> = vec![
            ("阅读模式", match self.theme.mode {
                ReadMode::Normal => "普通",
                ReadMode::Night => "夜间",
                ReadMode::PowerSave => "省电",
            }),
            ("系统主题", match self.theme.os { OsStyle::Win7 => "Win7 Aero", OsStyle::Win10 => "Win10 Fluent" }),
            ("UIA 置顶", if self.topmost { "开启" } else { "关闭" }),
            ("任务栏小窗", if self.settings.osc { "开启" } else { "关闭" }),
            ("版本", "枫阅 桌面版 v1.0.1"),
        ].into_iter().map(|(label, value)| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(px(12.))
                .py(px(10.))
                .bg(self.theme.surface())
                .border_b_1()
                .border_color(self.theme.border())
                .child(div().text_size(px(14.)).text_color(self.theme.ink()).child(label))
                .child(div().text_size(px(14.)).text_color(self.theme.ink_sub()).child(value))
                .into_any_element()
        }).collect();
        let btn_update = div()
            .px(px(14.)).py(px(8.)).bg(accent).rounded(px(self.theme.radius_btn()))
            .text_color(gpui::rgb(0xffffff)).text_size(px(14.)).font_weight(FontWeight::MEDIUM)
            .child("检查更新")
            .into_any_element();
        let btn_taskbar = div()
            .px(px(14.)).py(px(8.)).bg(self.theme.border()).rounded(px(self.theme.radius_btn()))
            .text_color(self.theme.ink()).text_size(px(14.)).font_weight(FontWeight::MEDIUM)
            .child("任务栏小窗")
            .into_any_element();
        let btns = div().mt(px(16.)).flex().gap(px(8.))
            .child(btn_update)
            .child(btn_taskbar)
            .into_any_element();
        let status = div().mt(px(12.)).text_size(px(13.)).text_color(self.theme.ink_sub())
            .child(self.update_status.clone())
            .into_any_element();
        div()
            .flex()
            .flex_col()
            .px(px(14.))
            .py(px(12.))
            .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).text_color(self.theme.ink()).child("我的"))
            .children(rows)
            .child(btns)
            .child(status)
            .into_any_element()
    }

    /// 渲染排行榜
    fn render_ranks(&mut self, _cx: &mut Context<Self>) -> AnyElement {
        let items: Vec<AnyElement> = self.ranks.iter().enumerate().map(|(i, b)| {
            let accent = self.theme.accent();
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(12.))
                .py(px(10.))
                .bg(self.theme.surface())
                .border_b_1()
                .border_color(self.theme.border())
                .child(div().w(px(24.)).h(px(24.)).rounded(px(12.)).bg(accent)
                    .child(div().flex().items_center().justify_center().size_full()
                        .text_color(gpui::rgb(0xffffff)).text_size(px(14.)).font_weight(FontWeight::BOLD)
                        .child(format!("{}", i + 1))))
                .child(div().flex_1().child(
                    div().text_size(px(15.)).text_color(self.theme.ink()).font_weight(FontWeight::MEDIUM).child(b.book_name.clone())))
                .child(div().text_size(px(13.)).text_color(self.theme.ink_sub()).child(b.author.clone()))
                .into_any_element()
        }).collect();
        div()
            .flex()
            .flex_col()
            .px(px(14.))
            .py(px(12.))
            .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).text_color(self.theme.ink()).child("排行榜"))
            .child(div().mt(px(10.)).flex().flex_col().gap(px(6.)).children(items))
            .into_any_element()
    }

    /// 渲染阅读器覆盖层（全屏分页）
    fn render_reader(&mut self, _cx: &mut Context<Self>) -> AnyElement {
        let Some(r) = &self.reading else {
            return div().into_any_element();
        };
        let bg = self.theme.canvas_bg();
        let ink = self.theme.ink();
        let font_size = px(self.settings.font_size);
        let paras: Vec<AnyElement> = r.paragraphs.iter().map(|p| {
            div().text_size(font_size).text_color(ink)
                .mb(px(8.))
                .child(p.clone())
                .into_any_element()
        }).collect();
        let prev_disabled = r.index == 0;
        let next_disabled = r.index >= r.chapters.len() - 1;
        let btn_prev = if prev_disabled {
            div().px(px(14.)).py(px(10.)).bg(self.theme.border()).rounded(px(6.))
                .text_color(self.theme.ink_sub()).text_size(px(15.)).font_weight(FontWeight::MEDIUM)
                .child("← 上一章").into_any_element()
        } else {
            div().px(px(14.)).py(px(10.)).bg(self.theme.accent()).rounded(px(6.))
                .text_color(gpui::rgb(0xffffff)).text_size(px(15.)).font_weight(FontWeight::MEDIUM)
                .child("← 上一章").into_any_element()
        };
        let btn_next = if next_disabled {
            div().px(px(14.)).py(px(10.)).bg(self.theme.border()).rounded(px(6.))
                .text_color(self.theme.ink_sub()).text_size(px(15.)).font_weight(FontWeight::MEDIUM)
                .child("下一章 →").into_any_element()
        } else {
            div().px(px(14.)).py(px(10.)).bg(self.theme.accent()).rounded(px(6.))
                .text_color(gpui::rgb(0xffffff)).text_size(px(15.)).font_weight(FontWeight::MEDIUM)
                .child("下一章 →").into_any_element()
        };
        div()
            .size_full()
            .bg(bg)
            .flex()
            .flex_col()
            .child(
                div().px(px(14.)).py(px(10.)).bg(self.theme.surface())
                    .border_b_1().border_color(self.theme.border())
                    .flex().items_center().justify_between().gap(px(8.))
                    .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).text_color(ink).child(r.book_name.clone()))
                    .child(div().flex().gap(px(6.))
                        .child(div().px(px(8.)).py(px(4.)).bg(self.theme.border()).rounded(px(6.))
                            .text_color(self.theme.ink_sub()).text_size(px(12.))
                            .child(format!("第 {}/{} 章", r.index + 1, r.chapters.len())))
                        .child(div().px(px(8.)).py(px(4.)).bg(self.theme.border()).rounded(px(6.))
                            .text_color(self.theme.ink_sub()).text_size(px(12.))
                            .child("Aa 字号"))
                        .child(div().px(px(8.)).py(px(4.)).bg(self.theme.border()).rounded(px(6.))
                            .text_color(self.theme.ink_sub()).text_size(px(12.))
                            .child("模式")))
            )
            .child(
                div().flex_1().px(px(24.)).py(px(16.))
                    .child(div().flex().flex_col().gap(px(10.)).children(paras))
            )
            .child(
                div().px(px(14.)).py(px(12.)).bg(self.theme.surface())
                    .border_t_1().border_color(self.theme.border())
                    .flex().items_center().justify_between()
                    .child(
                        div().flex().gap(px(8.))
                            .child(btn_prev)
                            .child(btn_next))
                    .child(div().text_size(px(13.)).text_color(self.theme.ink_sub())
                        .child(format!("字号 {}px · 行距 {:.1}", self.settings.font_size, self.settings.line_spacing)))
            )
            .into_any_element()
    }

    /// 渲染主界面
    fn render_main(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let bg = self.theme.canvas_bg();

        div()
            .size_full()
            .bg(bg)
            .flex()
            .flex_col()
            .child(
                div().px(px(14.)).py(px(10.)).bg(self.theme.surface())
                    .border_b_1().border_color(self.theme.border())
                    .flex().items_center().justify_between()
                    .child(div().text_size(px(20.)).font_weight(FontWeight::BOLD)
                        .text_color(self.theme.accent()).child("枫阅"))
                    .child(div().flex().gap(px(4.))
                        .child(self.render_tabs(cx)))
                    .child(div().flex().items_center().gap(px(8.))
                        .child(div().px(px(8.)).py(px(4.)).bg(self.theme.border()).rounded(px(6.))
                            .text_color(self.theme.ink_sub()).text_size(px(12.))
                            .child("省电")))
            )
            .child(
                div().flex_1().px(px(14.)).py(px(12.))
                    .child(match self.tab {
                        Tab::Store => self.render_store(cx),
                        Tab::Search => self.render_search(cx),
                        Tab::Shelf => self.render_shelf(cx),
                        Tab::Profile => self.render_profile(cx),
                        Tab::Ranks => self.render_ranks(cx),
                    })
            )
            .child(
                div().px(px(14.)).py(px(8.)).bg(self.theme.surface())
                    .border_t_1().border_color(self.theme.border())
                    .text_size(px(13.)).text_color(self.theme.ink_sub())
                    .child(self.update_status.clone())
            )
            .into_any_element()
    }
}

impl Render for ReaderView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        // 阅读器覆盖层优先显示
        if self.reading.is_some() && !self.settings_open {
            return self.render_reader(cx);
        }

        self.render_main(cx)
    }
}
