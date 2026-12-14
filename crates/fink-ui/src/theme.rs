//! 枫墨主题：中性墨色 + 单一朱砂强调色，无渐变无发光（反 AI 审美）
//! 深浅两套配色，由 dark 布尔切换。

use gpui::Rgba;

/// 工具栏/画布配色
pub struct Theme;

impl Theme {
    pub fn ink(dark: bool) -> Rgba {
        if dark { gpui::rgb(0xe8ecf2) } else { gpui::rgb(0x1f2430) }
    }
    pub fn muted(dark: bool) -> Rgba {
        if dark { gpui::rgb(0x9aa5b4) } else { gpui::rgb(0x6b7280) }
    }
    pub fn toolbar_bg(dark: bool) -> Rgba {
        // 注意：GPUI rgba() 期望 0xRRGGBBAA（不是 0xAARRGGBB）
        if dark { gpui::rgba(0x1c222bff) } else { gpui::rgba(0xf5f7faff) }
    }
    pub fn toolbar_border(dark: bool) -> Rgba {
        if dark { gpui::rgb(0x2c3542) } else { gpui::rgb(0xe3e7ed) }
    }
    pub fn accent(_dark: bool) -> Rgba {
        // 朱砂红，深浅主题共用
        gpui::rgb(0xc0392b)
    }
    pub fn canvas_bg(dark: bool) -> Rgba {
        if dark { gpui::rgb(0x14181f) } else { gpui::rgb(0xfafbfc) }
    }
    pub fn selected_tool_bg(dark: bool) -> Rgba {
        // 0xRRGGBBAA
        if dark { gpui::rgba(0xc0392b38) } else { gpui::rgba(0xc0392b26) }
    }
}

/// 默认调色板（ARGB）
pub const PALETTE: &[u32] = &[
    0xff1f2430, // 墨黑
    0xffc0392b, // 朱砂
    0xff2563eb, // 靛蓝
    0xff16a34a, // 青绿
    0xfff59e0b, // 赭黄
    0xff7c3aed, // 紫
];
