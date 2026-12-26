//! PDF 嵌入视图（端口自 ICC-CE PdfEmbeddedView）
//! - 仅显示当前页（渲染为位图）
//! - 翻页前保存当前页墨迹，翻页后恢复目标页墨迹
//! - 页码标签 "当前 / 总数"
//! - 可翻页状态（CanGoPrevious / CanGoNext）
//! - 可选大图压缩（超过 1920x1080 时缩放）
//!
//! 注：GPUI 无原生 PDF 渲染，实际页图由宿主（fink-app）通过回调提供，
//! 本控件只负责 UI 布局与翻页状态回传。

use gpui::{
    div, prelude::*, px, rgba, Context, MouseButton,
};
use crate::theme::Theme;

/// PDF 嵌入视图状态
pub struct PdfEmbeddedViewState {
    pub pdf_path: Option<String>,
    pub page_count: u32,
    pub current_index: u32,
    pub compress_large_pictures: bool,
    pub is_paging_busy: bool,
    pub layout_size_committed: bool,
    pub page_image_size: Option<(f32, f32)>, // 宿主渲染后的图片尺寸
    pub dark: bool,
}

impl Default for PdfEmbeddedViewState {
    fn default() -> Self {
        Self {
            pdf_path: None,
            page_count: 0,
            current_index: 0,
            compress_large_pictures: true,
            is_paging_busy: false,
            layout_size_committed: false,
            page_image_size: None,
            dark: false,
        }
    }
}

impl PdfEmbeddedViewState {
    pub fn page_label_text(&self) -> String {
        if self.page_count == 0 {
            "".to_string()
        } else {
            format!("{} / {}", self.current_index + 1, self.page_count)
        }
    }

    pub fn can_go_previous(&self) -> bool {
        !self.is_paging_busy && self.page_count > 1 && self.current_index > 0
    }

    pub fn can_go_next(&self) -> bool {
        !self.is_paging_busy && self.page_count > 1 && self.current_index < self.page_count - 1
    }

    pub fn clamp_index(&mut self) {
        if self.page_count == 0 {
            self.current_index = 0;
        } else if self.current_index >= self.page_count {
            self.current_index = self.page_count - 1;
        }
    }
}

/// 翻页方向
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PdfPageDirection {
    Previous,
    Next,
}

/// 渲染 PDF 嵌入视图
pub fn render_pdf_embedded_view(
    state: &PdfEmbeddedViewState,
    cx: &mut Context<PdfEmbeddedViewState>,
) -> gpui::AnyElement {
    let dark = state.dark;
    let fg = Theme::ink(dark);
    let muted = Theme::muted(dark);
    let bg = if dark { rgba(0x14181f) } else { rgba(0xfafbfc) };
    let border = Theme::toolbar_border(dark);

    let page_label = state.page_label_text();

    // 页图占位（实际由宿主填充图片）
    let page_image = if let Some((w, h)) = state.page_image_size {
        div()
            .id("pdf-page-image")
            .w(px(w)).h(px(h))
            .bg(rgba(0x00000000))
            .border_1().border_color(border)
            .rounded(px(4.))
            .flex_none()
            .into_any_element()
    } else {
        div()
            .id("pdf-page-image")
            .w(px(400.)).h(px(500.))
            .bg(rgba(0x00000000))
            .border_1().border_color(border)
            .rounded(px(4.))
            .flex().items_center().justify_center()
            .text_size(px(14.))
            .text_color(muted)
            .child("无页面")
            .into_any_element()
    };

    // 上一页按钮
    let prev_btn = div()
        .id("pdf-prev")
        .w(px(40.)).h(px(40.))
        .flex().items_center().justify_center()
        .bg(if state.can_go_previous() { rgba(0x11_ffffff) } else { rgba(0x00_ffffff) })
        .border_1().border_color(border)
        .rounded(px(8.))
        .text_size(px(14.))
        .text_color(if state.can_go_previous() { fg } else { muted })
        .child("‹")
        .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| {
            if this.can_go_previous() {
                this.current_index -= 1;
                this.is_paging_busy = true;
                cx.notify();
            }
        }))
        .into_any_element();

    // 下一页按钮
    let next_btn = div()
        .id("pdf-next")
        .w(px(40.)).h(px(40.))
        .flex().items_center().justify_center()
        .bg(if state.can_go_next() { rgba(0x11_ffffff) } else { rgba(0x00_ffffff) })
        .border_1().border_color(border)
        .rounded(px(8.))
        .text_size(px(14.))
        .text_color(if state.can_go_next() { fg } else { muted })
        .child("›")
        .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| {
            if this.can_go_next() {
                this.current_index += 1;
                this.is_paging_busy = true;
                cx.notify();
            }
        }))
        .into_any_element();

    // 页码文本
    let page_text = div()
        .id("pdf-page-label")
        .flex().items_center()
        .text_size(px(13.))
        .text_color(fg)
        .child(page_label)
        .into_any_element();

    let panel = div()
        .id("pdf-embedded-view")
        .flex().flex_col().items_stretch().gap(px(10.))
        .p(px(16.))
        .bg(bg)
        .border_1().border_color(border)
        .rounded(px(10.))
        .shadow_lg()
        .child(page_image)
        .child(
            div().flex().items_center().justify_between().gap(px(10.))
                .child(prev_btn)
                .child(page_text)
                .child(next_btn)
        );

    panel.into_any_element()
}
