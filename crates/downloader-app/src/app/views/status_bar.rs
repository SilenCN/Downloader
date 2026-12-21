//! 底部状态栏检查：运行状态、任务统计与本地服务状态。

use eframe::egui::{self, RichText};

use crate::i18n::Key;
use crate::theme::Palette;

use super::super::DownloaderApp;

impl DownloaderApp {
    pub(crate) fn render_status_bar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let (total, active, completed, _, _) = self.stats();
        let status_color = if self.status_is_error {
            p.danger
        } else {
            p.success
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new("●").size(7.0).color(status_color));
            ui.label(RichText::new(&self.status).size(11.0).color(p.text_dim));
            ui.add_space(14.0);
            let summary = self.tf(
                Key::StatusTasks,
                &[
                    &total.to_string(),
                    &active.to_string(),
                    &completed.to_string(),
                ],
            );
            ui.label(RichText::new(summary).size(11.0).color(p.text_faint));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let server = format!("● {}", self.server_status);
                ui.label(RichText::new(server).size(10.5).color(p.success));
                ui.add_space(4.0);
                ui.label(RichText::new("·").size(11.0).color(p.text_faint));
                ui.add_space(4.0);
                self.render_auto_start_chip(ui, p);
            });
        });
    }

    /// 状态栏中的开机启动开关：圆点表示是否开启，点击即可切换
    fn render_auto_start_chip(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let enabled = self.facade.auto_start_enabled();
        let (text, color, tip) = if enabled {
            (
                self.t(Key::AutoStartOn),
                p.success,
                self.t(Key::AutoStartOnTip),
            )
        } else {
            (
                self.t(Key::AutoStartOff),
                p.text_faint,
                self.t(Key::AutoStartOffTip),
            )
        };
        let resp = ui
            .add(
                egui::Label::new(RichText::new(text).size(10.5).color(color))
                    .sense(egui::Sense::click()),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(tip);
        if resp.clicked() {
            self.toggle_auto_start();
        }
    }
}
