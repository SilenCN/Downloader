//! 主题：集中定义配色与样式，营造现代化的原生界面观感。
//!
//! 参考 IDM 的信息密度，但用更现代的视觉语言：柔和的深色/浅色、
//! 品牌蓝紫强调色、清晰的状态色、卡片式任务条目。

use eframe::egui::{self, Color32, CornerRadius, Stroke};

/// 主题色板（深色 + 浅色）
#[derive(Clone)]
pub struct Palette {
    pub bg: Color32,         // 主背景
    pub sidebar: Color32,    // 侧边栏背景
    pub panel: Color32,      // 面板/卡片背景
    pub panel_alt: Color32,  // 次面板背景
    pub input_bg: Color32,   // 输入框背景
    pub border: Color32,     // 边框
    pub text: Color32,       // 主文字
    pub text_dim: Color32,   // 次文字
    pub text_faint: Color32, // 更弱的文字
    pub accent: Color32,     // 品牌强调色
    pub accent_hover: Color32,
    pub accent_soft: Color32, // 强调色淡化背景
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub info: Color32,
    pub progress_track: Color32,
    #[allow(dead_code)]
    pub chart_grid: Color32,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            bg: rgb(13, 15, 23),
            sidebar: rgb(17, 20, 30),
            panel: rgb(23, 27, 39),
            panel_alt: rgb(31, 36, 52),
            input_bg: rgb(16, 19, 29),
            border: rgb(46, 53, 74),
            text: rgb(236, 240, 250),
            text_dim: rgb(164, 173, 194),
            text_faint: rgb(126, 136, 160),
            accent: rgb(108, 124, 255),
            accent_hover: rgb(139, 152, 255),
            accent_soft: rgb(38, 44, 88),
            success: rgb(52, 211, 153),
            warning: rgb(245, 183, 66),
            danger: rgb(248, 113, 113),
            info: rgb(96, 165, 250),
            progress_track: rgb(42, 48, 68),
            chart_grid: rgb(40, 44, 60),
        }
    }

    pub fn light() -> Self {
        Self {
            bg: rgb(244, 246, 252),
            sidebar: rgb(255, 255, 255),
            panel: rgb(255, 255, 255),
            panel_alt: rgb(242, 245, 251),
            input_bg: rgb(255, 255, 255),
            border: rgb(221, 227, 240),
            text: rgb(24, 29, 48),
            text_dim: rgb(86, 96, 122),
            text_faint: rgb(130, 140, 164),
            accent: rgb(90, 86, 224),
            accent_hover: rgb(76, 72, 200),
            accent_soft: rgb(234, 234, 252),
            success: rgb(28, 160, 90),
            warning: rgb(190, 138, 0),
            danger: rgb(214, 58, 60),
            info: rgb(40, 130, 200),
            progress_track: rgb(228, 233, 244),
            chart_grid: rgb(232, 236, 245),
        }
    }

    /// 状态对应颜色
    pub fn state_color(&self, state: downloader_core::domain::TaskState) -> Color32 {
        use downloader_core::domain::TaskState::*;
        match state {
            Downloading => self.accent,
            Queued => self.info,
            Scheduled => self.warning,
            Paused => self.warning,
            Completed => self.success,
            Failed => self.danger,
            Cancelled => self.text_faint,
        }
    }
}

#[inline]
fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// 给颜色设置指定透明度
pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// 全局样式配置
pub fn configure_style(ctx: &egui::Context, palette: &Palette, dark: bool) {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    // 控件基础态：柔和底色 + 明确描边，保证输入框、按钮边界清晰
    visuals.widgets.inactive.bg_fill = palette.panel_alt;
    visuals.widgets.inactive.weak_bg_fill = palette.panel_alt;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, palette.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    // 悬停态：淡强调底色 + 强调描边，避免整块高饱和闪烁
    visuals.widgets.hovered.bg_fill = palette.accent_soft;
    visuals.widgets.hovered.weak_bg_fill = palette.accent_soft;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, palette.accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    // 按下态
    visuals.widgets.active.bg_fill = palette.accent;
    visuals.widgets.active.weak_bg_fill = palette.accent;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, palette.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.widgets.open.bg_fill = palette.panel_alt;
    visuals.widgets.open.weak_bg_fill = palette.panel_alt;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, palette.border);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, palette.text_dim);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, palette.border);

    visuals.selection.bg_fill = palette.accent;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

    visuals.extreme_bg_color = palette.panel_alt;
    visuals.faint_bg_color = palette.panel;
    visuals.window_fill = palette.panel;
    visuals.window_stroke = Stroke::new(1.0_f32, palette.border);
    visuals.panel_fill = palette.bg;

    ctx.set_visuals(visuals);

    // 全局字体尺寸与控件内边距微调
    let mut style = (*ctx.style()).clone();
    style
        .text_styles
        .get_mut(&egui::TextStyle::Body)
        .unwrap()
        .size = 13.0;
    style
        .text_styles
        .get_mut(&egui::TextStyle::Button)
        .unwrap()
        .size = 12.5;
    style
        .text_styles
        .get_mut(&egui::TextStyle::Small)
        .unwrap()
        .size = 11.0;
    style
        .text_styles
        .get_mut(&egui::TextStyle::Heading)
        .unwrap()
        .size = 18.0;
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.interact_size.y = 30.0;
    ctx.set_style(style);
}

/// 弹窗外框（更明显的阴影与内边距）
pub fn dialog_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.panel)
        .corner_radius(CornerRadius::same(14))
        .stroke(Stroke::new(1.0_f32, p.border))
        .inner_margin(egui::Margin::symmetric(20, 16))
        .shadow(egui::epaint::Shadow {
            offset: [0, 10],
            blur: 28,
            spread: 0,
            color: Color32::from_black_alpha(70),
        })
}

/// 根据文件扩展名返回图标符号（使用中文字体内置的几何符号，避免 emoji 方块）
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

/// 图标对应的强调色（按文件类型着色）
pub fn file_icon_color(name: &str, p: &Palette) -> eframe::egui::Color32 {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "iso" | "img" | "dmg" => p.warning,
        "zip" | "rar" | "7z" | "tar" | "gz" | "xz" | "bz2" => p.info,
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" => p.danger,
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" => p.success,
        "exe" | "msi" | "appimage" | "deb" | "rpm" => p.accent,
        "rs" | "py" | "js" | "ts" | "c" | "cpp" | "java" | "go" | "sh" => p.accent,
        _ => p.text_dim,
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
