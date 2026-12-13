//! 枫墨主题：中性墨色 + 单一朱砂强调色，无渐变无发光（反 AI 审美）

use gpui::Rgba;

/// 工具栏/画布配色（浅色）
pub struct Theme;

impl Theme {
    pub fn ink() -> Rgba {
        gpui::rgb(0x1f2430)
    }
    pub fn muted() -> Rgba {
        gpui::rgb(0x6b7280)
    }
    pub fn toolbar_bg() -> Rgba {
        gpui::rgba(0xf5_ffffff)
    }
    pub fn toolbar_border() -> Rgba {
        gpui::rgb(0xe3e7ed)
    }
    pub fn accent() -> Rgba {
        // 朱砂红，批注场景的经典强调色
        gpui::rgb(0xc0392b)
    }
    pub fn canvas_bg() -> Rgba {
        gpui::rgb(0xfafbfc)
    }
    pub fn selected_tool_bg() -> Rgba {
        gpui::rgba(0x26c0392b)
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
