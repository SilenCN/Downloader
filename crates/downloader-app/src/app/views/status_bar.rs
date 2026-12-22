//! 底部状态栏（M3 Bottom App Bar 风格）：运行状态、任务统计、本地服务与开机启动胶囊。

use eframe::egui::{self, Color32, CornerRadius, Sense};

use crate::i18n::Key;
use crate::theme::{self, text, Palette};

use super::super::DownloaderApp;
use super::widgets::tone_button;

impl DownloaderApp {
    pub(crate) fn render_status_bar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let (total, active, completed, _, _) = self.stats();
        let status_color = if self.status_is_error {
            p.error
        } else {
            p.success
        };
        ui.horizontal_centered(|ui| {
            // 状态指示点 + 当前提示
            let (dot_rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), Sense::hover());
            ui.painter()
                .circle_filled(dot_rect.center(), 4.0, status_color);
            ui.label(theme::regular(
                text::BODY_SMALL,
                &self.status,
                p.on_surface_variant,
            ));
            ui.add_space(12.0);
            let summary = self.tf(
                Key::StatusTasks,
                &[
                    &total.to_string(),
                    &active.to_string(),
                    &completed.to_string(),
                ],
            );
            ui.label(theme::regular(
                text::BODY_SMALL,
                summary,
                p.on_surface_variant,
            ));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                #[cfg(not(target_os = "android"))]
                {
                    self.render_auto_start_chip(ui, p);
                    ui.add_space(4.0);
                }
                let server_text = self.server_status.clone();
                let chip = chip(
                    ui,
                    p,
                    &server_text,
                    p.success_container,
                    p.on_success_container,
                );
                let _ = chip;
            });
        });
    }

    /// 状态栏中的开机启动开关：色调胶囊，点击即可切换
    #[cfg_attr(target_os = "android", allow(dead_code))]
    fn render_auto_start_chip(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let enabled = self.facade.auto_start_enabled();
        let (text_str, bg, fg, tip) = if enabled {
            (
                self.t(Key::AutoStartOn),
                p.success_container,
                p.on_success_container,
                self.t(Key::AutoStartOnTip),
            )
        } else {
            (
                self.t(Key::AutoStartOff),
                p.surface_container_highest,
                p.on_surface_variant,
                self.t(Key::AutoStartOffTip),
            )
        };
        if tone_button(ui, p, text_str, bg, fg, 28.0)
            .on_hover_text(tip)
            .clicked()
        {
            self.toggle_auto_start();
        }
    }
}

/// 非交互胶囊标签（状态栏信息）
fn chip(ui: &mut egui::Ui, p: &Palette, label: &str, bg: Color32, fg: Color32) -> egui::Response {
    let _ = p;
    let font = theme::bold_font(text::LABEL_SMALL);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), fg);
    let h = 28.0;
    let w = galley.size().x + 24.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same((h * 0.5) as u8), bg);
    painter.circle_filled(egui::pos2(rect.left() + 11.0, rect.center().y), 3.0, fg);
    painter.galley(
        egui::pos2(rect.left() + 18.0, rect.center().y - galley.size().y * 0.5),
        galley,
        fg,
    );
    response
}
