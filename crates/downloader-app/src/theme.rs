//! 主题：集中定义配色与样式，营造现代化的原生界面观感。

use eframe::egui::{self, Color32, CornerRadius, Stroke};

/// 主题色板（深色 + 品牌蓝紫）
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub panel_alt: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub progress_track: Color32,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            bg: Color32::from_rgb(18, 20, 28),
            panel: Color32::from_rgb(28, 31, 42),
            panel_alt: Color32::from_rgb(34, 38, 51),
            border: Color32::from_rgb(48, 53, 70),
            text: Color32::from_rgb(233, 236, 245),
            text_dim: Color32::from_rgb(150, 157, 178),
            accent: Color32::from_rgb(99, 102, 241),
            accent_hover: Color32::from_rgb(120, 123, 255),
            success: Color32::from_rgb(46, 204, 113),
            warning: Color32::from_rgb(241, 196, 15),
            danger: Color32::from_rgb(231, 76, 60),
            progress_track: Color32::from_rgb(45, 50, 66),
        }
    }

    pub fn light() -> Self {
        Self {
            bg: Color32::from_rgb(244, 246, 250),
            panel: Color32::from_rgb(255, 255, 255),
            panel_alt: Color32::from_rgb(238, 241, 247),
            border: Color32::from_rgb(214, 219, 230),
            text: Color32::from_rgb(28, 32, 45),
            text_dim: Color32::from_rgb(110, 118, 138),
            accent: Color32::from_rgb(79, 70, 229),
            accent_hover: Color32::from_rgb(99, 102, 241),
            success: Color32::from_rgb(22, 163, 74),
            warning: Color32::from_rgb(202, 138, 4),
            danger: Color32::from_rgb(220, 38, 38),
            progress_track: Color32::from_rgb(224, 228, 236),
        }
    }
}

/// 应用全局样式配置
pub fn configure_style(ctx: &egui::Context, palette: &Palette, dark: bool) {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.window_fill = palette.panel;
    visuals.panel_fill = palette.panel;
    visuals.extreme_bg_color = palette.panel_alt;
    visuals.faint_bg_color = palette.panel_alt;

    visuals.widgets.noninteractive.bg_fill = palette.panel_alt;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, palette.text_dim);
    visuals.widgets.inactive.bg_fill = palette.panel_alt;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.bg_fill = palette.accent_hover;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.bg_fill = palette.accent;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.selection.bg_fill = palette.accent;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

    ctx.set_visuals(visuals);

    // 全局字体尺寸
    let mut style = (*ctx.style()).clone();
    style.text_styles.insert(
        egui::TextStyle::Body,
        egui::FontId::new(14.0, egui::FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Heading,
        egui::FontId::new(20.0, egui::FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        egui::FontId::new(13.0, egui::FontFamily::Proportional),
    );
    ctx.set_style(style);
}

/// 带圆角和描边的卡片容器
pub fn card_frame(palette: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(palette.panel_alt)
        .corner_radius(CornerRadius::same(10))
        .stroke(Stroke::new(1.0_f32, palette.border))
        .inner_margin(egui::Margin::same(14))
}

/// 格式化字节数
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes == 0 {
        return "0 B".to_string();
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[unit])
    } else {
        format!("{:.1} {}", value, UNITS[unit])
    }
}

/// 格式化速度
pub fn format_speed(bps: u64) -> String {
    if bps == 0 {
        "—".to_string()
    } else {
        format!("{}/s", format_bytes(bps))
    }
}

/// 格式化剩余时间
pub fn format_eta(remaining_bytes: u64, speed_bps: u64) -> String {
    if speed_bps == 0 {
        return "—".to_string();
    }
    let secs = remaining_bytes / speed_bps;
    if secs < 60 {
        format!("{} 秒", secs)
    } else if secs < 3600 {
        format!("{} 分 {} 秒", secs / 60, secs % 60)
    } else {
        format!("{} 时 {} 分", secs / 3600, (secs % 3600) / 60)
    }
}

/// 从字节数推断图标文字（用 emoji 作为轻量图标）
pub fn file_icon(name: &str) -> &'static str {
    let lower = name.to_lowercase();
    if lower.ends_with(".zip") || lower.ends_with(".rar") || lower.ends_with(".7z") || lower.ends_with(".tar") || lower.ends_with(".gz") {
        "🗜️"
    } else if lower.ends_with(".mp4") || lower.ends_with(".mkv") || lower.ends_with(".avi") || lower.ends_with(".mov") {
        "🎬"
    } else if lower.ends_with(".mp3") || lower.ends_with(".flac") || lower.ends_with(".wav") || lower.ends_with(".m4a") {
        "🎵"
    } else if lower.ends_with(".pdf") {
        "📕"
    } else if lower.ends_with(".exe") || lower.ends_with(".msi") || lower.ends_with(".dmg") {
        "⚙️"
    } else if lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".jpeg") || lower.ends_with(".gif") || lower.ends_with(".webp") {
        "🖼️"
    } else if lower.ends_with(".iso") {
        "💿"
    } else {
        "📄"
    }
}
