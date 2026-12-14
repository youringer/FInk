//! 设置面板（自绘，按钮式开关与数值步进，不依赖现成控件）

use gpui::{div, prelude::*, px, rgba, Context, Element, MouseButton};
use crate::canvas_view::CanvasView;
use crate::theme::Theme;

fn toggle_row(
    label: &str,
    value: bool,
    id: &'static str,
    view: &CanvasView,
    cx: &mut Context<CanvasView>,
    action: fn(&mut CanvasView, &mut Context<CanvasView>),
) -> impl Element {
    let dark = view.dark_mode;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_between()
        .py(px(7.))
        .px(px(4.))
        .border_b_1()
        .border_color(Theme::toolbar_border(dark))
        .child(div().text_size(px(13.)).text_color(Theme::ink(dark)).child(label.to_string()))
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
}

fn info_row(label: &str, value: String, dark: bool) -> impl Element {
    div()
        .flex()
        .items_center()
        .justify_between()
        .py(px(7.))
        .px(px(4.))
        .border_b_1()
        .border_color(Theme::toolbar_border(dark))
        .child(div().text_size(px(13.)).text_color(Theme::ink(dark)).child(label.to_string()))
        .child(div().text_size(px(12.)).text_color(Theme::muted(dark)).child(value))
}

/// 渲染设置面板（覆盖在画布上方）
pub fn render_settings(view: &CanvasView, cx: &mut Context<CanvasView>) -> impl Element {
    let dark = view.dark_mode;
    let s = view.settings.clone();

    div()
        .absolute()
        .top(px(48.))
        .right(px(16.))
        .w(px(360.))
        .max_h(px(560.))
        .overflow_hidden()
        .bg(Theme::toolbar_bg(dark))
        .border_1()
        .border_color(Theme::toolbar_border(dark))
        .rounded(px(10.))
        .p(px(14.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .mb(px(10.))
                .child(div().text_size(px(15.)).text_color(Theme::ink(dark)).child("设置"))
                .child(
                    div()
                        .id("settings-close")
                        .px(px(8.))
                        .text_size(px(13.))
                        .text_color(Theme::muted(dark))
                        .child("关闭")
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| this.toggle_settings(cx))),
                ),
        )
        .child(div().text_size(px(12.)).text_color(Theme::accent(dark)).mb(px(4.)).child("书写"))
        .child(info_row("笔宽", format!("{:.0} px", view.width), dark))
        .child(info_row("颜色", format!("{:06X}", view.color & 0xff_ffff), dark))
        .child(toggle_row("压感", s.pen.pressure_enabled, "set-pressure", view, cx, |v, cx| v.toggle_pressure(cx)))
        .child(toggle_row("墨迹预测", s.pen.prediction_enabled, "set-prediction", view, cx, |v, cx| v.toggle_prediction(cx)))
        .child(toggle_row("自动美化", s.pen.auto_beautify, "set-beautify", view, cx, |v, cx| v.toggle_beautify(cx)))
        .child(div().text_size(px(12.)).text_color(Theme::accent(dark)).mt(px(12.)).mb(px(4.)).child("画布"))
        .child(toggle_row("背景网格", s.canvas.show_grid, "set-grid", view, cx, |v, cx| v.toggle_grid(cx)))
        .child(toggle_row("深色主题", s.canvas.dark_mode, "set-dark", view, cx, |v, cx| v.toggle_theme(cx)))
        .child(toggle_row("仅笔书写", s.canvas.pen_only, "set-penonly", view, cx, |v, cx| v.toggle_pen_only(cx)))
        .child(toggle_row("端点吸附", s.canvas.snap_enabled, "set-snap", view, cx, |v, cx| v.toggle_snap(cx)))
        .child(div().text_size(px(12.)).text_color(Theme::accent(dark)).mt(px(12.)).mb(px(4.)).child("自动化"))
        .child(toggle_row("自动保存", s.automation.auto_save, "set-autosave", view, cx, |v, cx| v.toggle_autosave(cx)))
        .child(info_row("保存间隔", format!("{} 秒", s.automation.auto_save_interval_sec), dark))
        .child(toggle_row("启动恢复", s.automation.restore_on_start, "set-restore", view, cx, |v, cx| v.toggle_restore(cx)))
        .child(info_row("静默更新", format!("{:02}:00", s.automation.silent_update_hour), dark))
        .child(info_row("更新状态", view.update_status.clone(), dark))
        .child(
            div()
                .flex()
                .gap(px(8.))
                .mt(px(14.))
                .child(
                    div()
                        .id("settings-save")
                        .px(px(14.)).py(px(6.)).rounded(px(6.))
                        .bg(Theme::accent(dark)).text_size(px(12.)).text_color(gpui::rgb(0xffffff))
                        .child("保存设置")
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| this.save_settings(cx))),
                )
                .child(
                    div()
                        .id("settings-reset")
                        .px(px(14.)).py(px(6.)).rounded(px(6.))
                        .border_1().border_color(Theme::toolbar_border(dark))
                        .text_size(px(12.)).text_color(Theme::muted(dark))
                        .child("恢复默认")
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| this.reset_settings(cx))),
                ),
        )
        // 退出程序（仿 Inkeys 设置左下角红色"关闭软件"）
        .child(
            div()
                .id("settings-exit")
                .mt(px(14.)).py(px(8.)).px(px(4.))
                .border_t_1().border_color(Theme::toolbar_border(dark))
                .text_size(px(13.)).text_color(gpui::rgb(0xd1_3b2c))
                .child("退出程序")
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _ev, _w, cx| this.exit_app(cx))),
        )
}
