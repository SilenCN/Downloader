//! Material 3 Expressive 设计系统：颜色角色、形状、字体层级与全局样式。
//!
//! 配色遵循 Material You 的语义化色彩角色（primary / secondary / tertiary /
//! surface container / outline 等），浅色与深色各有一套完整色调；
//! 界面组件只引用角色名，不直接写死十六进制颜色。

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, RichText, Stroke};

/// M3 Expressive 形状圆角刻度（dp）
#[allow(dead_code)]
pub mod shape {
    /// Extra small
    pub const XS: u8 = 6;
    /// Small
    pub const SM: u8 = 10;
    /// Medium
    pub const MD: u8 = 14;
    /// Large
    pub const LG: u8 = 20;
    /// Extra large（卡片 / 弹窗）
    pub const XL: u8 = 28;
    /// Full（按钮 / 胶囊 / 徽章）
    pub const FULL: u8 = 255;
}

/// M3 字体层级刻度（结合桌面密度微调）
pub mod text {
    /// Display：统计大数字
    pub const DISPLAY: f32 = 38.0;
    /// Headline：页面标题
    pub const HEADLINE: f32 = 30.0;
    /// Title Large：弹窗标题
    pub const TITLE_LARGE: f32 = 22.0;
    /// Title Medium：卡片 / 条目标题
    pub const TITLE: f32 = 16.0;
    /// Body Medium
    pub const BODY: f32 = 13.5;
    /// Body Small
    pub const BODY_SMALL: f32 = 11.5;
    /// Label Large：按钮
    pub const LABEL: f32 = 13.0;
    /// Label Medium
    pub const LABEL_MEDIUM: f32 = 11.5;
    /// Label Small
    pub const LABEL_SMALL: f32 = 10.5;
}

/// Material 3 语义色板（浅色 + 深色）
#[allow(dead_code)]
#[derive(Clone)]
pub struct Palette {
    pub dark: bool,

    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub on_primary_container: Color32,

    pub secondary: Color32,
    pub on_secondary: Color32,
    pub secondary_container: Color32,
    pub on_secondary_container: Color32,

    pub tertiary: Color32,
    pub on_tertiary: Color32,
    pub tertiary_container: Color32,
    pub on_tertiary_container: Color32,

    pub error: Color32,
    pub on_error: Color32,
    pub error_container: Color32,
    pub on_error_container: Color32,

    pub success: Color32,
    pub on_success: Color32,
    pub success_container: Color32,
    pub on_success_container: Color32,

    pub warning: Color32,
    pub on_warning: Color32,
    pub warning_container: Color32,
    pub on_warning_container: Color32,

    pub info: Color32,
    pub on_info: Color32,
    pub info_container: Color32,
    pub on_info_container: Color32,

    pub surface: Color32,
    pub on_surface: Color32,
    pub surface_variant: Color32,
    pub on_surface_variant: Color32,
    pub outline: Color32,
    pub outline_variant: Color32,

    pub surface_container_lowest: Color32,
    pub surface_container_low: Color32,
    pub surface_container: Color32,
    pub surface_container_high: Color32,
    pub surface_container_highest: Color32,

    pub inverse_surface: Color32,
    pub inverse_on_surface: Color32,
    pub inverse_primary: Color32,

    pub scrim: Color32,
}

impl Palette {
    pub fn light() -> Self {
        Self {
            dark: false,
            primary: rgb(92, 74, 224),
            on_primary: rgb(255, 255, 255),
            primary_container: rgb(231, 222, 255),
            on_primary_container: rgb(30, 10, 102),

            secondary: rgb(98, 91, 113),
            on_secondary: rgb(255, 255, 255),
            secondary_container: rgb(232, 222, 248),
            on_secondary_container: rgb(29, 25, 43),

            tertiary: rgb(181, 71, 107),
            on_tertiary: rgb(255, 255, 255),
            tertiary_container: rgb(255, 217, 226),
            on_tertiary_container: rgb(62, 0, 23),

            error: rgb(186, 26, 26),
            on_error: rgb(255, 255, 255),
            error_container: rgb(255, 218, 214),
            on_error_container: rgb(65, 0, 2),

            success: rgb(27, 110, 60),
            on_success: rgb(255, 255, 255),
            success_container: rgb(166, 244, 184),
            on_success_container: rgb(0, 33, 10),

            warning: rgb(122, 89, 0),
            on_warning: rgb(255, 255, 255),
            warning_container: rgb(255, 222, 168),
            on_warning_container: rgb(38, 25, 0),

            info: rgb(0, 99, 155),
            on_info: rgb(255, 255, 255),
            info_container: rgb(207, 229, 255),
            on_info_container: rgb(0, 29, 51),

            surface: rgb(253, 248, 255),
            on_surface: rgb(28, 27, 32),
            surface_variant: rgb(231, 224, 236),
            on_surface_variant: rgb(73, 69, 79),
            outline: rgb(121, 116, 126),
            outline_variant: rgb(202, 196, 208),

            surface_container_lowest: rgb(255, 255, 255),
            surface_container_low: rgb(247, 242, 250),
            surface_container: rgb(241, 236, 247),
            surface_container_high: rgb(235, 229, 240),
            surface_container_highest: rgb(229, 223, 234),

            inverse_surface: rgb(50, 47, 53),
            inverse_on_surface: rgb(245, 239, 247),
            inverse_primary: rgb(205, 192, 255),

            scrim: Color32::BLACK,
        }
    }

    pub fn dark() -> Self {
        Self {
            dark: true,
            primary: rgb(207, 192, 255),
            on_primary: rgb(56, 30, 114),
            primary_container: rgb(79, 55, 139),
            on_primary_container: rgb(234, 221, 255),

            secondary: rgb(204, 194, 220),
            on_secondary: rgb(51, 45, 65),
            secondary_container: rgb(74, 68, 88),
            on_secondary_container: rgb(232, 222, 248),

            tertiary: rgb(255, 177, 203),
            on_tertiary: rgb(94, 17, 51),
            tertiary_container: rgb(123, 41, 73),
            on_tertiary_container: rgb(255, 217, 226),

            error: rgb(255, 180, 171),
            on_error: rgb(105, 0, 5),
            error_container: rgb(147, 0, 10),
            on_error_container: rgb(255, 218, 214),

            success: rgb(131, 219, 160),
            on_success: rgb(0, 57, 27),
            success_container: rgb(27, 83, 53),
            on_success_container: rgb(166, 244, 184),

            warning: rgb(245, 191, 72),
            on_warning: rgb(63, 46, 0),
            warning_container: rgb(91, 67, 0),
            on_warning_container: rgb(255, 222, 168),

            info: rgb(158, 203, 255),
            on_info: rgb(0, 50, 88),
            info_container: rgb(0, 73, 122),
            on_info_container: rgb(207, 229, 255),

            surface: rgb(20, 18, 24),
            on_surface: rgb(230, 224, 233),
            surface_variant: rgb(73, 69, 79),
            on_surface_variant: rgb(202, 196, 208),
            outline: rgb(147, 143, 153),
            outline_variant: rgb(73, 69, 79),

            surface_container_lowest: rgb(15, 13, 19),
            surface_container_low: rgb(28, 26, 33),
            surface_container: rgb(33, 31, 38),
            surface_container_high: rgb(43, 41, 48),
            surface_container_highest: rgb(54, 52, 59),

            inverse_surface: rgb(230, 224, 233),
            inverse_on_surface: rgb(50, 47, 53),
            inverse_primary: rgb(92, 74, 224),

            scrim: Color32::BLACK,
        }
    }

    /// 状态对应主色（进度条、图标着色、状态点）
    pub fn state_color(&self, state: downloader_core::domain::TaskState) -> Color32 {
        use downloader_core::domain::TaskState::*;
        match state {
            Downloading => self.primary,
            Queued => self.info,
            Scheduled => self.warning,
            Paused => self.warning,
            Completed => self.success,
            Failed => self.error,
            Cancelled => self.on_surface_variant,
        }
    }

    /// 状态对应的色调容器配色 `(容器背景, 容器前景)`
    pub fn state_container(&self, state: downloader_core::domain::TaskState) -> (Color32, Color32) {
        use downloader_core::domain::TaskState::*;
        match state {
            Downloading => (self.primary_container, self.on_primary_container),
            Queued => (self.info_container, self.on_info_container),
            Scheduled | Paused => (self.warning_container, self.on_warning_container),
            Completed => (self.success_container, self.on_success_container),
            Failed => (self.error_container, self.on_error_container),
            Cancelled => (self.surface_container_highest, self.on_surface_variant),
        }
    }

    /// 进度条轨道颜色
    pub fn progress_track(&self) -> Color32 {
        self.secondary_container
    }
}

/// 线性混色（t ∈ [0, 1]）
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        lerp(a.r(), b.r()),
        lerp(a.g(), b.g()),
        lerp(a.b(), b.b()),
        lerp(a.a(), b.a()),
    )
}

#[inline]
fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// 给颜色设置指定透明度
pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// 常规字重字体
pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// 粗体字体（使用内置 Bold 字体族）
pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(crate::fonts::BOLD_FAMILY.into()))
}

/// 粗体富文本
pub fn bold(size: f32, text: impl Into<String>, color: Color32) -> RichText {
    RichText::new(text).font(bold_font(size)).color(color)
}

/// 常规富文本
pub fn regular(size: f32, text: impl Into<String>, color: Color32) -> RichText {
    RichText::new(text).font(font(size)).color(color)
}

/// 全局样式配置（对齐 M3 基础控件：复选框、下拉框、输入框、滚动条）
pub fn configure_style(ctx: &egui::Context, palette: &Palette) {
    let dark = palette.dark;
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    let hover_overlay = |base: Color32| mix(base, palette.on_surface, 0.08);

    visuals.widgets.inactive.bg_fill = palette.surface_container_highest;
    visuals.widgets.inactive.weak_bg_fill = palette.surface_container_highest;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, palette.outline_variant);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, palette.on_surface);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(shape::SM);

    visuals.widgets.hovered.bg_fill = hover_overlay(palette.surface_container_highest);
    visuals.widgets.hovered.weak_bg_fill = hover_overlay(palette.surface_container_highest);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, palette.outline);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, palette.on_surface);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(shape::SM);

    visuals.widgets.active.bg_fill = palette.primary_container;
    visuals.widgets.active.weak_bg_fill = palette.primary_container;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, palette.primary);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, palette.on_primary_container);
    visuals.widgets.active.corner_radius = CornerRadius::same(shape::SM);

    visuals.widgets.open.bg_fill = palette.surface_container_high;
    visuals.widgets.open.weak_bg_fill = palette.surface_container_high;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, palette.outline_variant);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, palette.on_surface);
    visuals.widgets.open.corner_radius = CornerRadius::same(shape::SM);

    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, palette.on_surface_variant);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, palette.outline_variant);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(shape::SM);

    visuals.selection.bg_fill = palette.primary;
    visuals.selection.stroke = Stroke::new(1.0_f32, palette.on_primary);

    visuals.extreme_bg_color = palette.surface_container_highest;
    visuals.faint_bg_color = palette.surface_container_low;
    visuals.window_fill = palette.surface_container_high;
    visuals.window_stroke = Stroke::new(1.0_f32, palette.outline_variant);
    visuals.window_corner_radius = CornerRadius::same(shape::XL);
    visuals.menu_corner_radius = CornerRadius::same(shape::MD);
    visuals.panel_fill = palette.surface;

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.animation_time = 0.18;
    style.text_styles.insert(
        egui::TextStyle::Body,
        FontId::new(text::BODY, FontFamily::Proportional),
    );
    style
        .text_styles
        .insert(egui::TextStyle::Button, bold_font(text::LABEL));
    style
        .text_styles
        .insert(egui::TextStyle::Small, font(text::LABEL_SMALL));
    style
        .text_styles
        .insert(egui::TextStyle::Heading, bold_font(text::TITLE_LARGE));
    style
        .text_styles
        .insert(egui::TextStyle::Monospace, FontId::monospace(12.5));
    style.spacing.button_padding = egui::vec2(16.0, 8.0);
    style.spacing.interact_size.y = 36.0;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.floating = true;
    ctx.set_style(style);
}

/// 弹窗外框：M3 Expressive 大圆角 + 柔和阴影
pub fn dialog_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.surface_container_high)
        .corner_radius(CornerRadius::same(shape::XL))
        .stroke(Stroke::NONE)
        .inner_margin(egui::Margin::symmetric(24, 22))
        .shadow(egui::epaint::Shadow {
            offset: [0, 16],
            blur: 48,
            spread: 0,
            color: Color32::from_black_alpha(if p.dark { 120 } else { 64 }),
        })
}

/// 根据文件扩展名返回图标符号（使用字体内置的几何符号，避免 emoji 方块）
pub fn file_icon(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "iso" | "img" | "dmg" => "◉",
        "zip" | "rar" | "7z" | "tar" | "gz" | "xz" | "bz2" => "◆",
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" => "▲",
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" => "○",
        "exe" | "msi" | "appimage" | "deb" | "rpm" => "■",
        "pdf" => "□",
        "doc" | "docx" | "txt" | "md" | "rtf" => "▤",
        "xls" | "xlsx" | "csv" => "▦",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" => "◇",
        "rs" | "py" | "js" | "ts" | "c" | "cpp" | "java" | "go" | "sh" => "★",
        "apk" => "●",
        _ => "▣",
    }
}

/// 文件类型对应的色调（返回 `(容器背景, 前景)`）
pub fn file_icon_tone(name: &str, p: &Palette) -> (Color32, Color32) {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "iso" | "img" | "dmg" => (p.warning_container, p.on_warning_container),
        "zip" | "rar" | "7z" | "tar" | "gz" | "xz" | "bz2" => {
            (p.info_container, p.on_info_container)
        }
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" => {
            (p.error_container, p.on_error_container)
        }
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" => {
            (p.success_container, p.on_success_container)
        }
        "exe" | "msi" | "appimage" | "deb" | "rpm" => (p.primary_container, p.on_primary_container),
        "rs" | "py" | "js" | "ts" | "c" | "cpp" | "java" | "go" | "sh" => {
            (p.primary_container, p.on_primary_container)
        }
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "doc" | "docx" | "txt" | "md"
        | "rtf" | "xls" | "xlsx" | "csv" => (p.tertiary_container, p.on_tertiary_container),
        _ => (p.secondary_container, p.on_secondary_container),
    }
}

/// 人可读字节数
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{} B", bytes);
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{:.1} {}", value, UNITS[unit])
}

/// 人可读速度
pub fn format_speed(bps: u64) -> String {
    if bps == 0 {
        return "0 B/s".to_string();
    }
    format!("{}/s", format_bytes(bps))
}

/// 人可读剩余时间（按语言本地化单位）
pub fn format_eta(lang: crate::i18n::Language, remaining_bytes: u64, speed_bps: u64) -> String {
    use crate::i18n::{self, Key};
    if speed_bps == 0 {
        return "--".to_string();
    }
    let secs = remaining_bytes / speed_bps;
    if secs < 60 {
        i18n::tf(lang, Key::EtaSeconds, &[&secs.to_string()])
    } else if secs < 3600 {
        let minutes = (secs / 60).to_string();
        let seconds = (secs % 60).to_string();
        i18n::tf(lang, Key::EtaMinutes, &[&minutes, &seconds])
    } else {
        let hours = (secs / 3600).to_string();
        let minutes = ((secs % 3600) / 60).to_string();
        i18n::tf(lang, Key::EtaHours, &[&hours, &minutes])
    }
}

/// 按字符数截断过长文本并追加省略号
pub fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}
