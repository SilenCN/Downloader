//! 主内容区顶部：大标题区（M3 Large App Bar 风格）与搜索 / 批量操作行。

use eframe::egui::{self, CornerRadius, Sense, Stroke};

use crate::i18n::Key;
use crate::theme::{self, text, Palette};

use super::super::models::{Category, SettingsDialog};
use super::super::DownloaderApp;
use super::widgets::{filled_button, outlined_button, tonal_button, tone_button};

impl DownloaderApp {
    /// 页面标题 + 副标题 + 右侧主操作
    pub(crate) fn render_header(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(theme::bold(
                    text::HEADLINE,
                    self.category_label(self.category),
                    p.on_surface,
                ));
                ui.add_space(1.0);
                let subtitle = self.category_subtitle();
                ui.label(theme::regular(text::BODY, subtitle, p.on_surface_variant));
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if filled_button(ui, p, self.t(Key::NewTask), 44.0).clicked() {
                    self.dialog.open = true;
                    self.dialog.focus_url = true;
                    self.dialog.error.clear();
                    if self.dialog.connections.is_empty() {
                        self.dialog.connections =
                            self.facade.get_settings().connections.to_string();
                    }
                }
                if tonal_button(ui, p, self.t(Key::Settings), 44.0)
                    .on_hover_text(self.t(Key::SettingsTip))
                    .clicked()
                {
                    self.settings_dialog =
                        Some(SettingsDialog::from_settings(&self.facade.get_settings()));
                }
                let theme_label = if self.dark_mode {
                    self.t(Key::ThemeLight)
                } else {
                    self.t(Key::ThemeDark)
                };
                if tonal_button(ui, p, theme_label, 44.0)
                    .on_hover_text(self.t(Key::ThemeTip))
                    .clicked()
                {
                    self.dark_mode = !self.dark_mode;
                }
                if self.category == Category::Trash
                    && tone_button(
                        ui,
                        p,
                        self.t(Key::EmptyTrash),
                        p.error_container,
                        p.on_error_container,
                        44.0,
                    )
                    .clicked()
                {
                    let n = self.run_async(self.facade.service().empty_trash());
                    let n = n.unwrap_or(0).to_string();
                    self.set_status(Key::StatusTrashCleared, &[&n]);
                }
            });
        });
    }

    /// 按当前分类生成更贴合语境的副标题
    fn category_subtitle(&self) -> String {
        let (total, active, completed, _, _) = self.stats();
        match self.category {
            Category::All => self.tf(
                Key::SubAll,
                &[
                    &total.to_string(),
                    &active.to_string(),
                    &completed.to_string(),
                ],
            ),
            Category::Downloading => self.tf(Key::SubDownloading, &[&active.to_string()]),
            Category::Completed => self.tf(Key::SubCompleted, &[&completed.to_string()]),
            Category::Paused => {
                let n = self
                    .tasks
                    .values()
                    .filter(|t| {
                        !t.in_trash && t.state == downloader_core::domain::TaskState::Paused
                    })
                    .count();
                self.tf(Key::SubPaused, &[&n.to_string()])
            }
            Category::Failed => {
                let n = self
                    .tasks
                    .values()
                    .filter(|t| {
                        !t.in_trash
                            && matches!(
                                t.state,
                                downloader_core::domain::TaskState::Failed
                                    | downloader_core::domain::TaskState::Cancelled
                            )
                    })
                    .count();
                self.tf(Key::SubFailed, &[&n.to_string()])
            }
            Category::Trash => {
                let trash = self.tasks.values().filter(|t| t.in_trash).count();
                self.tf(Key::SubTrash, &[&trash.to_string()])
            }
        }
    }

    /// 搜索栏 + 批量操作 + 结果计数
    pub(crate) fn render_search_row(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            self.render_search_box(ui, p);
            self.render_batch_actions(ui, p);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let count = self.visible_count();
                let text = self.tf(Key::Results, &[&count.to_string()]);
                ui.label(theme::regular(
                    text::LABEL_MEDIUM,
                    text,
                    p.on_surface_variant,
                ));
            });
        });
    }

    fn render_search_box(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let height = 48.0;
        let width = 340.0_f32.min(ui.available_width() - 20.0);
        let radius = CornerRadius::same((height * 0.5) as u8);
        let hint = self.t(Key::SearchHint);
        let out = egui::Frame::new()
            .fill(p.surface_container_high)
            .corner_radius(radius)
            .inner_margin(egui::Margin::symmetric(16, 0))
            .show(ui, |ui| {
                ui.set_width(width - 32.0);
                ui.set_height(height);
                ui.horizontal_centered(|ui| {
                    // 手绘搜索放大镜
                    let (icon_rect, _) =
                        ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::hover());
                    let painter = ui.painter();
                    let c = icon_rect.center() - egui::vec2(1.5, 1.5);
                    painter.circle_stroke(c, 5.2, Stroke::new(1.6_f32, p.on_surface_variant));
                    painter.line_segment(
                        [c + egui::vec2(3.8, 3.8), c + egui::vec2(7.0, 7.0)],
                        Stroke::new(1.8_f32, p.on_surface_variant),
                    );
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.search)
                            .hint_text(theme::regular(text::BODY, hint, p.on_surface_variant))
                            .desired_width(f32::INFINITY)
                            .frame(false)
                            .font(theme::font(text::BODY))
                            .text_color(p.on_surface),
                    );
                    if !self.search.is_empty() {
                        let clear = ui
                            .add(
                                egui::Label::new(theme::bold(14.0, "×", p.on_surface_variant))
                                    .sense(Sense::click()),
                            )
                            .on_hover_text(self.t(Key::ClearSearch))
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if clear.clicked() {
                            self.search.clear();
                        }
                    }
                    resp
                })
                .inner
            });
        if out.inner.has_focus() {
            ui.painter().rect_stroke(
                out.response.rect,
                radius,
                Stroke::new(2.0_f32, p.primary),
                egui::StrokeKind::Inside,
            );
        }
    }

    /// 批量操作（有选中时才显示）
    fn render_batch_actions(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if self.selected.is_empty() {
            return;
        }
        ui.add_space(6.0);
        let n = self.selected.len();
        let selected_text = self.tf(Key::SelectedCount, &[&n.to_string()]);
        ui.label(theme::bold(text::LABEL_MEDIUM, selected_text, p.primary));
        if tone_button(
            ui,
            p,
            self.t(Key::BtnPause),
            p.warning_container,
            p.on_warning_container,
            36.0,
        )
        .clicked()
        {
            let ids: Vec<String> = self.selected.iter().cloned().collect();
            self.run_async(self.facade.service().batch_pause(&ids)).ok();
            let n = n.to_string();
            self.set_status(Key::StatusBatchPause, &[&n]);
        }
        if tone_button(
            ui,
            p,
            self.t(Key::BtnResume),
            p.success_container,
            p.on_success_container,
            36.0,
        )
        .clicked()
        {
            let ids: Vec<String> = self.selected.iter().cloned().collect();
            self.run_async(self.facade.service().batch_resume(&ids))
                .ok();
            let n = n.to_string();
            self.set_status(Key::StatusBatchResume, &[&n]);
        }
        if tone_button(
            ui,
            p,
            self.t(Key::BatchTrash),
            p.error_container,
            p.on_error_container,
            36.0,
        )
        .clicked()
        {
            let ids: Vec<String> = self.selected.iter().cloned().collect();
            self.run_async(self.facade.service().batch_trash(&ids)).ok();
            let n = n.to_string();
            self.set_status(Key::StatusBatchTrash, &[&n]);
            self.selected.clear();
        }
        if outlined_button(ui, p, self.t(Key::CancelSelection), 36.0).clicked() {
            self.selected.clear();
        }
    }
}
