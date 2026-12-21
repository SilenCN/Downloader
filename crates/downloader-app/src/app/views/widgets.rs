//! 可复用的自绘小组件：小按钮、状态徽章、进度条。

use downloader_core::domain::{TaskSnapshot, TaskState};
use eframe::egui::{self, CornerRadius, FontId, RichText, Sense};

use crate::theme::Palette;

use super::super::DownloaderApp;

impl DownloaderApp {
    pub(crate) fn small_button(
        &self,
        ui: &mut egui::Ui,
        p: &Palette,
        text: &str,
        color: egui::Color32,
    ) -> egui::Response {
        let btn = egui::Button::new(RichText::new(text).size(11.0).color(color))
            .fill(p.panel_alt)
            .corner_radius(CornerRadius::same(6));
        ui.add(btn)
    }

    pub(crate) fn render_status_badge(
        &self,
        ui: &mut egui::Ui,
        p: &Palette,
        task: &TaskSnapshot,
    ) {
        let text = task.state.label();
        let color = p.state_color(task.state);
        let (w, h) = (72.0, 22.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(11), color.gamma_multiply(0.18));
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            FontId::new(10.5, egui::FontFamily::Proportional),
            color,
        );
    }
}

/// 自绘圆角进度条
pub(super) fn draw_progress_bar(ui: &mut egui::Ui, progress: f32, p: &Palette, state: TaskState) {
    let height = 7.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), Sense::hover());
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
