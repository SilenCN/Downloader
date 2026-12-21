//! 可复用的自绘小组件：胶囊按钮、主按钮、输入框、状态徽章、进度条。

use downloader_core::domain::{TaskSnapshot, TaskState};
use eframe::egui::{self, Align2, CornerRadius, FontId, RichText, Sense, Stroke};

use crate::theme::Palette;

use super::super::DownloaderApp;

impl DownloaderApp {
    pub(crate) fn render_status_badge(&self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        let text = self.state_label(task.state);
        let color = p.state_color(task.state);
        let (w, h) = (76.0, 24.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(12), color.gamma_multiply(0.16));
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::new(11.0, egui::FontFamily::Proportional),
            color,
        );
    }
}

/// 胶囊按钮：中性（灰底描边）或按语义着色的浅色按钮，带悬停/按下反馈。
pub(super) fn pill_button(
    ui: &mut egui::Ui,
    p: &Palette,
    text: &str,
    color: egui::Color32,
    neutral: bool,
    height: f32,
) -> egui::Response {
    let font = FontId::new(11.5, egui::FontFamily::Proportional);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), color);
    let pad_x = if height >= 32.0 { 14.0 } else { 10.0 };
    let w = (galley.size().x + pad_x * 2.0).max(height);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(w, height), Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();

    let (bg, stroke, fg) = if neutral {
        if pressed {
            (p.accent_soft, p.accent, p.accent_hover)
        } else if hovered {
            (p.accent_soft, p.accent, p.text)
        } else {
            (p.panel_alt, p.border, p.text)
        }
    } else if pressed {
        (color.gamma_multiply(0.34), color, color)
    } else if hovered {
        (color.gamma_multiply(0.28), color.gamma_multiply(0.7), color)
    } else {
        (
            color.gamma_multiply(0.14),
            color.gamma_multiply(0.35),
            color,
        )
    };

    let radius = CornerRadius::same((height * 0.3) as u8);
    let painter = ui.painter();
    if height >= 34.0 {
        painter.rect_filled(
            rect.expand(2.0),
            radius,
            crate::theme::with_alpha(p.accent, 40),
        );
    }
    painter.rect_filled(rect, radius, bg);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0_f32, stroke),
        egui::StrokeKind::Inside,
    );
    painter.text(rect.center(), Align2::CENTER_CENTER, text, font, fg);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// 中性胶囊按钮
pub(super) fn neutral_button(
    ui: &mut egui::Ui,
    p: &Palette,
    text: &str,
    height: f32,
) -> egui::Response {
    pill_button(ui, p, text, p.text, true, height)
}

/// 主操作按钮（品牌强调色填充、白色文字）
pub(super) fn primary_button(
    ui: &mut egui::Ui,
    p: &Palette,
    text: &str,
    height: f32,
) -> egui::Response {
    let font = FontId::new(12.5, egui::FontFamily::Proportional);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), egui::Color32::WHITE);
    let w = (galley.size().x + 34.0).max(height * 2.6);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(w, height), Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let bg = if pressed {
        p.accent_hover.gamma_multiply(0.85)
    } else if hovered {
        p.accent_hover
    } else {
        p.accent
    };
    let radius = CornerRadius::same((height * 0.3) as u8);
    let painter = ui.painter();
    if height >= 34.0 {
        painter.rect_filled(
            rect.expand(2.0),
            radius,
            crate::theme::with_alpha(p.accent, 40),
        );
    }
    painter.rect_filled(rect, radius, bg);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        font,
        egui::Color32::WHITE,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// 小尺寸图标按钮（正方形）
pub(super) fn icon_button(
    ui: &mut egui::Ui,
    p: &Palette,
    glyph: &str,
    color: egui::Color32,
) -> egui::Response {
    let size = 26.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();
    if hovered {
        painter.rect_filled(rect, CornerRadius::same(7), color.gamma_multiply(0.18));
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        FontId::new(13.0, egui::FontFamily::Proportional),
        if hovered { color } else { p.text_faint },
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// 带边框的输入框（外层自绘底框，内层无边框 TextEdit）
pub(super) fn text_input(
    ui: &mut egui::Ui,
    p: &Palette,
    value: &mut String,
    hint: &str,
    outer_width: f32,
) -> egui::Response {
    text_input_with(ui, p, value, hint, outer_width, true)
}

/// 路径类输入框：初始光标位于开头，避免长路径只显示末尾
pub(super) fn path_input(
    ui: &mut egui::Ui,
    p: &Palette,
    value: &mut String,
    hint: &str,
    outer_width: f32,
) -> egui::Response {
    text_input_with(ui, p, value, hint, outer_width, false)
}

fn text_input_with(
    ui: &mut egui::Ui,
    p: &Palette,
    value: &mut String,
    hint: &str,
    outer_width: f32,
    cursor_at_end: bool,
) -> egui::Response {
    let frame = egui::Frame::new()
        .fill(p.input_bg)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(10, 6));
    let inner_w = (outer_width - 20.0).max(24.0);
    frame
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.add(
                egui::TextEdit::singleline(value)
                    .hint_text(RichText::new(hint).size(12.0).color(p.text_faint))
                    .desired_width(f32::INFINITY)
                    .frame(false)
                    .cursor_at_end(cursor_at_end)
                    .font(FontId::new(12.5, egui::FontFamily::Proportional)),
            )
        })
        .inner
}

/// 自绘圆角进度条
pub(super) fn draw_progress_bar(ui: &mut egui::Ui, progress: f32, p: &Palette, state: TaskState) {
    let height = 8.0;
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), height), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(4), p.progress_track);

    let progress = progress.clamp(0.0, 1.0);
    let fill_width = rect.width() * progress;
    if fill_width > 0.0 {
        let fill_rect = egui::Rect::from_min_size(rect.min, egui::vec2(fill_width, rect.height()));
        let color = p.state_color(state);
        painter.rect_filled(fill_rect, CornerRadius::same(4), color);
    }
}
