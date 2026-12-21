//! 主内容区顶部：页面标题区（Hero Header）与搜索/批量操作行。

use eframe::egui::{self, CornerRadius, FontId, RichText, Sense, Stroke};

use crate::i18n::Key;
use crate::theme::Palette;

use super::super::models::{Category, SettingsDialog};
use super::super::DownloaderApp;
use super::widgets::{neutral_button, pill_button, primary_button};

impl DownloaderApp {
    /// 页面标题 + 副标题 + 右侧主操作
    pub(crate) fn render_header(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(self.category_label(self.category))
                        .size(24.0)
                        .strong()
                        .color(p.text),
                );
                ui.add_space(1.0);
                let subtitle = self.category_subtitle();
                ui.label(RichText::new(subtitle).size(12.0).color(p.text_dim));
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, p, self.t(Key::NewTask), 36.0).clicked() {
                    self.dialog.open = true;
                    self.dialog.focus_url = true;
                    self.dialog.error.clear();
                    if self.dialog.connections.is_empty() {
                        self.dialog.connections =
                            self.facade.get_settings().connections.to_string();
                    }
                }
                if neutral_button(ui, p, self.t(Key::Settings), 36.0)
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
                if neutral_button(ui, p, theme_label, 36.0)
                    .on_hover_text(self.t(Key::ThemeTip))
                    .clicked()
                {
                    self.dark_mode = !self.dark_mode;
                }
                if self.category == Category::Trash
                    && pill_button(ui, p, self.t(Key::EmptyTrash), p.danger, false, 36.0).clicked()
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

    /// 搜索框 + 批量操作 + 结果计数
    pub(crate) fn render_search_row(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            self.render_search_box(ui, p);
            self.render_batch_actions(ui, p);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let count = self.visible_count();
                let text = self.tf(Key::Results, &[&count.to_string()]);
                ui.label(RichText::new(text).size(11.0).color(p.text_faint));
            });
        });
    }

    fn render_search_box(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let frame = egui::Frame::new()
            .fill(p.panel)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::symmetric(12, 7));
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("○").size(13.0).color(p.text_faint));
                let hint = self.t(Key::SearchHint);
                ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text(RichText::new(hint).size(12.0).color(p.text_faint))
                        .desired_width(210.0)
                        .frame(false)
                        .font(FontId::new(12.5, egui::FontFamily::Proportional)),
                );
                if !self.search.is_empty() {
                    let clear = ui
                        .add(
                            egui::Label::new(RichText::new("×").size(13.0).color(p.text_faint))
                                .sense(Sense::click()),
                        )
                        .on_hover_text(self.t(Key::ClearSearch));
                    if clear.clicked() {
                        self.search.clear();
                    }
                }
            });
        });
    }

    /// 批量操作（有选中时才显示）
    fn render_batch_actions(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if self.selected.is_empty() {
            return;
        }
        ui.add_space(6.0);
        let n = self.selected.len();
        let selected_text = self.tf(Key::SelectedCount, &[&n.to_string()]);
        ui.label(
            RichText::new(selected_text)
                .size(11.5)
                .strong()
                .color(p.accent),
        );
        if pill_button(ui, p, self.t(Key::BtnPause), p.warning, false, 28.0).clicked() {
            let ids: Vec<String> = self.selected.iter().cloned().collect();
            self.run_async(self.facade.service().batch_pause(&ids)).ok();
            let n = n.to_string();
            self.set_status(Key::StatusBatchPause, &[&n]);
        }
        if pill_button(ui, p, self.t(Key::BtnResume), p.success, false, 28.0).clicked() {
            let ids: Vec<String> = self.selected.iter().cloned().collect();
            self.run_async(self.facade.service().batch_resume(&ids))
                .ok();
            let n = n.to_string();
            self.set_status(Key::StatusBatchResume, &[&n]);
        }
        if pill_button(ui, p, self.t(Key::BatchTrash), p.danger, false, 28.0).clicked() {
            let ids: Vec<String> = self.selected.iter().cloned().collect();
            self.run_async(self.facade.service().batch_trash(&ids)).ok();
            let n = n.to_string();
            self.set_status(Key::StatusBatchTrash, &[&n]);
            self.selected.clear();
        }
        if neutral_button(ui, p, self.t(Key::CancelSelection), 28.0).clicked() {
            self.selected.clear();
        }
    }
}
