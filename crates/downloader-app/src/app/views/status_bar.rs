//! 底部状态栏检查：运行状态、任务统计与本地服务状态。

use eframe::egui::{self, RichText};

use crate::theme::Palette;

use super::super::DownloaderApp;

impl DownloaderApp {
    pub(crate) fn render_status_bar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let (total, active, completed, _, _) = self.stats();
        let status_color = if self.status.contains("失败") {
            p.danger
        } else {
            p.success
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new("●").size(7.0).color(status_color));
            ui.label(RichText::new(&self.status).size(11.0).color(p.text_dim));
            ui.add_space(14.0);
            ui.label(
                RichText::new(format!(
                    "{} 个任务 · {} 个进行中 · {} 个已完成",
                    total, active, completed
                ))
                .size(11.0)
                .color(p.text_faint),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("● {}", self.server_status))
                        .size(10.5)
                        .color(p.success),
                );
            });
        });
    }
}
