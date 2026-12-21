//! 主题：集中定义配色与样式，营造现代化的原生界面观感。
//!
//! 参考 IDM 的信息密度，但用更现代的视觉语言：柔和的深色/浅色、
//! 品牌蓝紫渐变、清晰的状态色、卡片式任务条目。

use eframe::egui::{self, Color32, CornerRadius, Stroke};

/// 主题色板（深色 + 浅色）
#[derive(Clone)]
pub struct Palette {
    pub bg: Color32,          // 主背景
    pub sidebar: Color32,     // 侧边栏背景
    pub panel: Color32,       // 面板/卡片背景
    pub panel_alt: Color32,   // 次面板/输入框背景
    pub border: Color32,      // 边框
    pub text: Color32,        // 主文字
    pub text_dim: Color32,    // 次文字
    pub text_faint: Color32,  // 更弱的文字
    pub accent: Color32,      // 品牌强调色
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
            bg: rgb(17, 19, 27),
            sidebar: rgb(22, 25, 35),
            panel: rgb(28, 31, 43),
            panel_alt: rgb(35, 39, 53),
            border: rgb(48, 53, 70),
            text: rgb(235, 238, 247),
            text_dim: rgb(152, 159, 180),
            text_faint: rgb(108, 115, 138),
            accent: rgb(99, 102, 241),
            accent_hover: rgb(124, 127, 255),
            accent_soft: rgb(46, 48, 96),
            success: rgb(46, 204, 113),
            warning: rgb(241, 196, 15),
            danger: rgb(231, 76, 60),
            info: rgb(52, 152, 219),
            progress_track: rgb(45, 50, 66),
            chart_grid: rgb(40, 44, 60),
        }
    }

    pub fn light() -> Self {
        Self {
            bg: rgb(245, 247, 252),
            sidebar: rgb(255, 255, 255),
            panel: rgb(255, 255, 255),
            panel_alt: rgb(240, 243, 250),
            border: rgb(219, 224, 238),
            text: rgb(28, 32, 48),
            text_dim: rgb(102, 110, 133),
            text_faint: rgb(150, 157, 176),
            accent: rgb(88, 86, 214),
            accent_hover: rgb(72, 70, 190),
            accent_soft: rgb(232, 232, 250),
            success: rgb(34, 167, 84),
            warning: rgb(202, 148, 6),
            danger: rgb(214, 54, 56),
            info: rgb(36, 132, 194),
            progress_track: rgb(226, 230, 240),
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

/// 全局样式配置
pub fn configure_style(ctx: &egui::Context, palette: &Palette, dark: bool) {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    // 覆盖 widgets 配色（egui 0.31 用结构体字段 corner_radius）
    visuals.widgets.inactive.bg_fill = palette.panel_alt;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.bg_fill = palette.accent_hover;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.bg_fill = palette.accent;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, palette.text_dim);

    visuals.selection.bg_fill = palette.accent;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

    visuals.extreme_bg_color = palette.panel_alt;
    visuals.faint_bg_color = palette.panel;
    visuals.window_fill = palette.panel;
    visuals.window_stroke = Stroke::new(1.0_f32, palette.border);
    visuals.panel_fill = palette.bg;

    ctx.set_visuals(visuals);

    // 全局字体尺寸微调
    let mut style = (*ctx.style()).clone();
    style.text_styles.get_mut(&egui::TextStyle::Body).unwrap().size = 13.0;
    style.text_styles.get_mut(&egui::TextStyle::Button).unwrap().size = 12.5;
    style.text_styles.get_mut(&egui::TextStyle::Small).unwrap().size = 10.5;
    style.text_styles.get_mut(&egui::TextStyle::Heading).unwrap().size = 18.0;
    ctx.set_style(style);
}

/// 卡片外框
pub fn card_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.panel)
        .corner_radius(CornerRadius::same(10))
        .stroke(Stroke::new(1.0_f32, p.border))
        .inner_margin(egui::Margin::symmetric(14, 12))
        .shadow(egui::epaint::Shadow {
            offset: [0, 2],
            blur: 6,
            spread: 0,
            color: Color32::from_black_alpha(18),
        })
}

/// 紧凑型面板外框
pub fn panel_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.panel)
        .corner_radius(CornerRadius::same(10))
        .stroke(Stroke::new(1.0_f32, p.border))
        .inner_margin(egui::Margin::symmetric(16, 14))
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

/// 人可读剩余时间
pub fn format_eta(remaining_bytes: u64, speed_bps: u64) -> String {
    if speed_bps == 0 {
        return "--".to_string();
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
