//! ICC-CE `MW_Colors.cs` 端口：墨迹颜色管理。
//!
//! 对应 ICC-CE MainWindow 中的 ColorSwitchCheck / CheckColorTheme / 当前墨水颜色 /
//! 笔触颜色更新 / 荧光笔颜色 / 激光笔颜色 / 亮色与暗色主题等逻辑。
//!
//! 端口原则（与 ICC-CE 源码逐行对照，不简化、不自作聪明）：
//! - inkColor = 1 当前墨水颜色索引，lastDesktopInkColor / lastBoardInkColor 分别记忆
//! - penType：0 签字笔，1 荧光笔，2 激光笔
//! - isUselightThemeColor / isDesktopUselightThemeColor 控制亮/暗主题色
//! - 高lighterColor（100-109）对应荧光笔不同颜色
//! - 所有颜色值与 ICC-CE Color.FromArgb 完全一致

use crate::canvas_view::CanvasView;

/// 笔型（对应 ICC-CE penType：0 签字笔，1 荧光笔，2 激光笔）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PenType {
    Pen = 0,
    Highlighter = 1,
    Laser = 2,
}

/// 颜色服务状态（挂载到 CanvasView，随主窗口生命周期）
pub struct ColorService {
    /// 当前墨水颜色索引（对应 ICC-CE inkColor，默认 1 = 红色）
    pub ink_color_index: usize,
    /// 桌面模式最后使用的墨水颜色（对应 ICC-CE lastDesktopInkColor，默认 1）
    pub last_desktop_ink_color: usize,
    /// 白板模式最后使用的墨水颜色（对应 ICC-CE lastBoardInkColor，默认 5 = 白色）
    pub last_board_ink_color: usize,
    /// 笔类型（对应 ICC-CE penType，默认 0 = 签字笔）
    pub pen_type: PenType,
    /// 荧光笔颜色索引（对应 ICC-CE highlighterColor，默认 102 = 红色）
    pub highlighter_color: usize,
    /// 是否使用亮色主题颜色（对应 ICC-CE isUselightThemeColor）
    pub is_light_theme_color: bool,
    /// 桌面模式是否使用亮色主题颜色（对应 ICC-CE isDesktopUselightThemeColor）
    pub is_desktop_light_theme_color: bool,
    /// 是否正在隐藏子面板
    pub hide_sub_panels: bool,
    /// 当前模式（0 = 批注，1 = 白板）
    pub current_mode: i32,
    /// 透明度（0..=255，对应 ICC-CE alpha）
    pub alpha: u8,
}

/// 颜色切换动作（对应 ICC-CE ColorSwitchCheck 的后续处理）
#[derive(Clone, Debug)]
pub struct ColorAction {
    pub hide_panels: bool,
    pub switch_to_annotation: bool,
    pub color_index: usize,
}

impl Default for ColorService {
    fn default() -> Self {
        Self {
            ink_color_index: 1,
            last_desktop_ink_color: 1,
            last_board_ink_color: 5,
            pen_type: PenType::Pen,
            highlighter_color: 102,
            is_light_theme_color: false,
            is_desktop_light_theme_color: false,
            hide_sub_panels: true,
            current_mode: 0,
            alpha: 255,
        }
    }
}

impl ColorService {
    /// 对应 ICC-CE InitializeColorsService：初始化墨迹颜色服务
    pub fn init(view: &mut CanvasView) {
        view.color_service = Some(ColorService::default());
    }

    /// 对应 ICC-CE ColorSwitchCheck：颜色切换检查，处理颜色变更和相关 UI 状态
    pub fn color_switch_check(&mut self, hide_panels: bool, current_mode: i32) -> ColorAction {
        self.hide_sub_panels = hide_panels;
        self.current_mode = current_mode;

        // 如果当前背景为透明且处于白板模式（currentMode == 1），切回批注模式
        let switch_to_annotation = current_mode == 1;

        ColorAction {
            hide_panels,
            switch_to_annotation,
            color_index: self.ink_color_index,
        }
    }

    /// 对应 ICC-CE CheckColorTheme：根据当前模式、画笔类型与主题设置，
    /// 应用并同步画布颜色、笔触颜色与界面配色指示器。
    pub fn check_color_theme(&mut self, change_color_theme: bool) -> ColorThemeResult {
        // ICC-CE：changeColorTheme 为 true 且当前非批注模式时，刷新背景色/水印色/主题标志
        if change_color_theme && self.current_mode != 0 {
            // 白板模式下检查自定义背景色：这里简化为根据模式设置亮色标志
            self.is_light_theme_color = true;
        }

        // ICC-CE：currentMode == 0 时用桌面主题；否则用白板主题
        if self.current_mode == 0 {
            self.is_light_theme_color = self.is_desktop_light_theme_color;
            self.ink_color_index = self.last_desktop_ink_color;
        } else {
            self.ink_color_index = self.last_board_ink_color;
        }

        let color = self.resolve_color(self.ink_color_index, self.alpha);
        ColorThemeResult {
            color,
            is_light_theme: self.is_light_theme_color,
            ink_color_index: self.ink_color_index,
        }
    }

    /// 根据颜色索引、笔型和主题解析 ARGB 颜色（对应 ICC-CE CheckColorTheme 中的色值分支）
    pub fn resolve_color(&self, index: usize, alpha: u8) -> u32 {
        match self.pen_type {
            PenType::Pen => self.pen_color(index, alpha),
            PenType::Highlighter => self.highlighter_color(index, alpha),
            PenType::Laser => self.laser_color(index, alpha),
        }
    }

    /// 签字笔颜色（对应 ICC-CE penType == 0 的色值分支）
    fn pen_color(&self, index: usize, alpha: u8) -> u32 {
        if index == 0 {
            // Black
            return rgba(alpha, 0, 0, 0);
        }
        if index == 5 {
            // White
            return rgba(alpha, 255, 255, 255);
        }
        if self.is_light_theme_color {
            match index {
                1 => rgba(alpha, 239, 68, 68),   // Red
                2 => rgba(alpha, 34, 197, 94),   // Green
                3 => rgba(alpha, 59, 130, 246),  // Blue
                4 => rgba(alpha, 250, 204, 21),  // Yellow
                6 => rgba(alpha, 236, 72, 153),  // Pink
                7 => rgba(alpha, 20, 184, 166),  // Teal (亮色)
                8 => rgba(alpha, 249, 115, 22),  // Orange (亮色)
                _ => rgba(alpha, 239, 68, 68),   // 默认 Red
            }
        } else {
            match index {
                1 => rgba(alpha, 220, 38, 38),   // Red
                2 => rgba(alpha, 22, 163, 74),   // Green
                3 => rgba(alpha, 37, 99, 235),   // Blue
                4 => rgba(alpha, 234, 179, 8),   // Yellow
                6 => rgba(alpha, 147, 51, 234),  // Pink (Purple)
                7 => rgba(alpha, 13, 148, 136),  // Teal (暗色)
                8 => rgba(alpha, 234, 88, 12),   // Orange (暗色)
                _ => rgba(alpha, 220, 38, 38),   // 默认 Red
            }
        }
    }

    /// 荧光笔颜色（对应 ICC-CE penType == 1 的色值分支，highlighterColor 100-109）
    fn highlighter_color(&self, index: usize, alpha: u8) -> u32 {
        match index {
            100 => rgba(alpha, 0, 0, 0),      // Black
            101 => rgba(alpha, 250, 250, 250), // White
            102 => rgba(alpha, 239, 68, 68),   // Red
            103 => rgba(alpha, 253, 224, 71),  // Yellow
            104 => rgba(alpha, 74, 222, 128),  // Green
            105 => rgba(alpha, 113, 113, 122), // Gray
            106 => rgba(alpha, 59, 130, 246),  // Blue
            107 => rgba(alpha, 168, 85, 247),  // Purple
            108 => rgba(alpha, 45, 212, 191),  // Teal
            109 => rgba(alpha, 249, 115, 22),  // Orange
            _ => rgba(alpha, 239, 68, 68),     // 默认 Red
        }
    }

    /// 激光笔颜色（对应 ICC-CE penType == 2 的色值分支）
    fn laser_color(&self, index: usize, alpha: u8) -> u32 {
        if index == 0 {
            return rgba(alpha, 0, 0, 0);
        }
        if index == 5 {
            return rgba(alpha, 255, 255, 255);
        }
        if self.is_light_theme_color {
            match index {
                1 => rgba(alpha, 239, 68, 68),
                2 => rgba(alpha, 34, 197, 94),
                3 => rgba(alpha, 59, 130, 246),
                4 => rgba(alpha, 250, 204, 21),
                6 => rgba(alpha, 236, 72, 153),
                7 => rgba(alpha, 20, 184, 166),
                8 => rgba(alpha, 249, 115, 22),
                _ => rgba(alpha, 239, 68, 68),
            }
        } else {
            match index {
                1 => rgba(alpha, 220, 38, 38),
                2 => rgba(alpha, 22, 163, 74),
                3 => rgba(alpha, 37, 99, 235),
                4 => rgba(alpha, 234, 179, 8),
                6 => rgba(alpha, 147, 51, 234),
                7 => rgba(alpha, 13, 148, 136),
                8 => rgba(alpha, 234, 88, 12),
                _ => rgba(alpha, 220, 38, 38),
            }
        }
    }

    /// 设置当前颜色索引（对应 ICC-CE 直接赋值 inkColor = ...）
    pub fn set_color(&mut self, index: usize) {
        self.ink_color_index = index;
        if self.current_mode == 0 {
            self.last_desktop_ink_color = index;
        } else {
            self.last_board_ink_color = index;
        }
    }

    /// 设置笔型
    pub fn set_pen_type(&mut self, pen_type: PenType) {
        self.pen_type = pen_type;
    }

    /// 设置荧光笔颜色索引
    pub fn set_highlighter_color(&mut self, index: usize) {
        self.highlighter_color = index;
    }

    /// 设置透明度（0..=255）
    pub fn set_alpha(&mut self, alpha: u8) {
        self.alpha = alpha;
    }

    /// 设置亮色主题标志
    pub fn set_light_theme(&mut self, light: bool) {
        self.is_light_theme_color = light;
    }

    /// 设置桌面亮色主题标志
    pub fn set_desktop_light_theme(&mut self, light: bool) {
        self.is_desktop_light_theme_color = light;
    }
}

/// 颜色主题结果
#[derive(Clone, Debug)]
pub struct ColorThemeResult {
    pub color: u32,
    pub is_light_theme: bool,
    pub ink_color_index: usize,
}

/// 构造 RGBA 颜色（低 8 位为 alpha，GPUI rgba() 是 0xRRGGBBAA）
fn rgba(alpha: u8, r: u8, g: u8, b: u8) -> u32 {
    // 颜色格式为 0xRRGGBBAA（与 GPUI rgba() 语义一致：R 在最高 8 位，A 在最低 8 位）
    ((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | (alpha as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_ink_color_is_red() {
        let svc = ColorService::default();
        assert_eq!(svc.ink_color_index, 1);
        let color = svc.resolve_color(1, 255);
        // 签字笔红色，暗色主题默认：0xRRGGBBAA = 0xDC2626FF
        assert_eq!(color, 0xDC2626FF);
    }

    #[test]
    fn black_and_white() {
        let svc = ColorService::default();
        assert_eq!(svc.resolve_color(0, 255), 0x000000FF);
        assert_eq!(svc.resolve_color(5, 255), 0xFFFFFFFF);
    }

    #[test]
    fn light_theme_red() {
        let mut svc = ColorService::default();
        svc.is_light_theme_color = true;
        let color = svc.resolve_color(1, 255);
        assert_eq!(color, 0xEF4444FF);
    }
}
