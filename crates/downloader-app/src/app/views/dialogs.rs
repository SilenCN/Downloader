//! 弹窗视图：新建下载任务、设置面板（自定义无边框标题栏 + 分组表单）。

use eframe::egui::{self, Align2, CornerRadius, FontId, RichText, Sense, Stroke};

use crate::i18n::{self, Key, Language};
use crate::theme::{self, Palette};

use super::super::models::SettingsDialog;
use super::super::DownloaderApp;
use super::widgets::{icon_button, neutral_button, path_input, primary_button, text_input};

impl DownloaderApp {
    pub(crate) fn render_new_task_dialog(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.dialog.open {
            return;
        }
        let mut close = false;
        let mut submit = false;
        let lang = self.lang;
        egui::Window::new("new_task_dialog")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .order(egui::Order::Foreground)
            .frame(theme::dialog_frame(p))
            .show(ctx, |ui| {
                ui.set_width(520.0);
                dialog_header(
                    ui,
                    p,
                    "↓",
                    i18n::t(lang, Key::DialogNewTitle),
                    i18n::t(lang, Key::DialogNewSubtitle),
                    i18n::t(lang, Key::Close),
                    &mut close,
                );
                ui.add_space(14.0);
                self.new_task_form(ui, p, lang, &mut submit, &mut close);
            });

        if close {
            self.dialog.open = false;
            self.dialog.error.clear();
        }
        if submit {
            self.submit_new_task();
        }
    }

    fn new_task_form(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        lang: Language,
        submit: &mut bool,
        close: &mut bool,
    ) {
        let t = |key: Key| i18n::t(lang, key);
        ui.label(RichText::new(t(Key::LabelUrl)).size(11.5).color(p.text_dim));
        ui.add_space(4.0);
        let url_resp = text_input(
            ui,
            p,
            &mut self.dialog.url,
            "https://example.com/file.zip",
            520.0,
        );
        if self.dialog.focus_url {
            url_resp.request_focus();
            self.dialog.focus_url = false;
        }
        ui.add_space(12.0);

        // 文件名（弹性宽度）+ 连接数（固定宽度）
        ui.horizontal(|ui| {
            let total = ui.available_width();
            let conn_w = 104.0;
            let gap = 10.0;
            let file_w = (total - conn_w - gap).max(140.0);
            ui.vertical(|ui| {
                ui.set_width(file_w);
                ui.label(
                    RichText::new(t(Key::LabelFileName))
                        .size(11.5)
                        .color(p.text_dim),
                );
                ui.add_space(4.0);
                text_input(
                    ui,
                    p,
                    &mut self.dialog.file_name,
                    t(Key::HintFileName),
                    file_w,
                );
            });
            ui.add_space(gap);
            ui.vertical(|ui| {
                ui.set_width(conn_w);
                ui.label(
                    RichText::new(t(Key::LabelConnections))
                        .size(11.5)
                        .color(p.text_dim),
                );
                ui.add_space(4.0);
                text_input(
                    ui,
                    p,
                    &mut self.dialog.connections,
                    t(Key::HintConnections),
                    conn_w,
                );
            });
        });
        ui.add_space(12.0);

        // 定时下载
        ui.horizontal(|ui| {
            ui.checkbox(
                &mut self.dialog.schedule_enabled,
                RichText::new(t(Key::ScheduleEnabled)).size(12.0),
            );
            ui.label(
                RichText::new(t(Key::ScheduleHint))
                    .size(10.5)
                    .color(p.text_faint),
            );
        });
        if self.dialog.schedule_enabled {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(190.0);
                    ui.label(
                        RichText::new(t(Key::LabelDate))
                            .size(11.0)
                            .color(p.text_dim),
                    );
                    ui.add_space(4.0);
                    text_input(ui, p, &mut self.dialog.schedule_date, "2026-12-25", 190.0);
                });
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.set_width(120.0);
                    ui.label(
                        RichText::new(t(Key::LabelTime))
                            .size(11.0)
                            .color(p.text_dim),
                    );
                    ui.add_space(4.0);
                    text_input(ui, p, &mut self.dialog.schedule_time, "09:30", 120.0);
                });
            });
        }

        if !self.dialog.error.is_empty() {
            ui.add_space(10.0);
            error_box(ui, p, &self.dialog.error);
        }

        ui.add_space(14.0);
        ui.separator();
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(t(Key::DialogKeysHint))
                    .size(10.5)
                    .color(p.text_faint),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, p, t(Key::StartDownload), 34.0).clicked() {
                    *submit = true;
                }
                if neutral_button(ui, p, t(Key::Cancel), 34.0).clicked() {
                    *close = true;
                }
            });
        });

        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            *submit = true;
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            *close = true;
        }
    }

    pub(crate) fn render_settings_dialog(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(mut dialog) = self.settings_dialog.take() else {
            return;
        };
        if !dialog.open {
            return;
        }

        let mut close = false;
        let mut save = false;
        let mut reset = false;
        let lang = self.lang;
        let max_scroll_h = (ctx.screen_rect().height() - 200.0).clamp(220.0, 600.0);
        egui::Window::new("settings_dialog")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .order(egui::Order::Foreground)
            .frame(theme::dialog_frame(p))
            .show(ctx, |ui| {
                ui.set_width(560.0);
                dialog_header(
                    ui,
                    p,
                    "◆",
                    i18n::t(lang, Key::DialogSettingsTitle),
                    i18n::t(lang, Key::DialogSettingsSubtitle),
                    i18n::t(lang, Key::Close),
                    &mut close,
                );
                ui.add_space(12.0);
                egui::ScrollArea::vertical()
                    .max_height(max_scroll_h)
                    .show(ui, |ui| settings_body(ui, p, lang, &mut dialog));
                ui.add_space(10.0);
                settings_footer(ui, p, lang, &mut close, &mut save, &mut reset);
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close = true;
                }
            });

        if reset {
            let defaults = downloader_core::application::AppSettings::default();
            dialog = SettingsDialog::from_settings(&defaults);
        }
        if save {
            dialog.error.clear();
            dialog.sync();
            match self.facade.update_settings(dialog.draft.clone()) {
                Ok(updated) => {
                    let new_lang = Language::resolve(&updated.language);
                    self.apply_language(new_lang);
                    self.set_status(Key::StatusSettingsSaved, &[]);
                    dialog.open = false;
                }
                Err(e) => dialog.error = e.to_string(),
            }
        }
        if close {
            dialog.open = false;
        }
        if dialog.open {
            self.settings_dialog = Some(dialog);
        }
    }
}

// ============ 共享部件 ============

fn dialog_header(
    ui: &mut egui::Ui,
    p: &Palette,
    icon: &str,
    title: &str,
    subtitle: &str,
    close_tip: &str,
    close: &mut bool,
) {
    ui.horizontal(|ui| {
        let (tile, _) = ui.allocate_exact_size(egui::vec2(38.0, 38.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(tile, CornerRadius::same(11), p.accent_soft);
        painter.text(
            tile.center(),
            Align2::CENTER_CENTER,
            icon,
            FontId::new(18.0, egui::FontFamily::Proportional),
            p.accent,
        );
        ui.add_space(2.0);
        ui.vertical(|ui| {
            ui.add_space(2.0);
            ui.label(RichText::new(title).size(16.0).strong().color(p.text));
            ui.label(RichText::new(subtitle).size(11.0).color(p.text_dim));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(ui, p, "×", p.text_dim)
                .on_hover_text(close_tip)
                .clicked()
            {
                *close = true;
            }
        });
    });
}

fn error_box(ui: &mut egui::Ui, p: &Palette, message: &str) {
    egui::Frame::new()
        .fill(theme::with_alpha(p.danger, 24))
        .stroke(Stroke::new(1.0_f32, theme::with_alpha(p.danger, 90)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.label(RichText::new(message).size(11.5).color(p.danger));
        });
}

// ============ 设置表单 ============

fn settings_body(ui: &mut egui::Ui, p: &Palette, lang: Language, dialog: &mut SettingsDialog) {
    let SettingsDialog {
        draft,
        connections,
        max_tasks,
        max_retries,
        retry_delay,
        limit_kb,
        error,
        language_follow_system,
        language,
        ..
    } = dialog;
    let t = |key: Key| i18n::t(lang, key);

    group_frame(ui, p, |ui| {
        group_title(ui, p, t(Key::GroupDownload));
        field_row(ui, p, t(Key::FieldLanguage), |ui| {
            let current = if *language_follow_system {
                t(Key::LanguageSystem)
            } else {
                language.native_name()
            };
            egui::ComboBox::from_id_salt("settings_language")
                .selected_text(RichText::new(current).size(12.0))
                .width(240.0)
                .height(380.0)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(*language_follow_system, t(Key::LanguageSystem))
                        .clicked()
                    {
                        *language_follow_system = true;
                    }
                    for candidate in Language::ALL {
                        let selected = !*language_follow_system && *language == candidate;
                        if ui
                            .selectable_label(selected, candidate.native_name())
                            .clicked()
                        {
                            *language_follow_system = false;
                            *language = candidate;
                        }
                    }
                });
            hint_text(ui, p, t(Key::HintLanguage));
        });
        field_row(ui, p, t(Key::FieldSaveDir), |ui| {
            let w = ui.available_width();
            path_input(ui, p, &mut draft.save_dir, t(Key::HintSaveDir), w);
        });
        field_row(ui, p, t(Key::LabelConnections), |ui| {
            text_input(ui, p, connections, "8", 80.0);
            hint_text(ui, p, t(Key::HintConnectionsSetting));
        });
        field_row(ui, p, t(Key::FieldMaxTasks), |ui| {
            text_input(ui, p, max_tasks, "4", 80.0);
            hint_text(ui, p, t(Key::HintMaxTasks));
        });
        field_row(ui, p, t(Key::FieldSpeedLimit), |ui| {
            text_input(ui, p, limit_kb, "0", 80.0);
            hint_text(ui, p, t(Key::HintSpeedLimit));
        });
        ui.horizontal(|ui| {
            ui.add_space(148.0);
            ui.vertical(|ui| {
                ui.checkbox(
                    &mut draft.sound_on_complete,
                    RichText::new(t(Key::SoundOnComplete)).size(11.5),
                );
                ui.add_space(2.0);
                ui.checkbox(
                    &mut draft.auto_start,
                    RichText::new(t(Key::AutoStartSetting)).size(11.5),
                );
                ui.label(
                    RichText::new(t(Key::AutoStartHint))
                        .size(10.5)
                        .color(p.text_faint),
                );
            });
        });
    });

    ui.add_space(10.0);
    group_frame(ui, p, |ui| {
        group_title(ui, p, t(Key::GroupRetry));
        field_row(ui, p, t(Key::FieldMaxRetries), |ui| {
            text_input(ui, p, max_retries, "3", 80.0);
            hint_text(ui, p, t(Key::HintMaxRetries));
        });
        field_row(ui, p, t(Key::FieldRetryDelay), |ui| {
            text_input(ui, p, retry_delay, "2", 80.0);
            hint_text(ui, p, t(Key::HintRetryDelay));
        });
    });

    ui.add_space(10.0);
    group_frame(ui, p, |ui| {
        group_title(ui, p, t(Key::GroupNetwork));
        field_row(ui, p, t(Key::FieldProxy), |ui| {
            let w = ui.available_width();
            text_input(ui, p, &mut draft.proxy, t(Key::HintProxy), w);
        });
        field_row(ui, p, "User-Agent", |ui| {
            let w = ui.available_width();
            text_input(ui, p, &mut draft.user_agent, t(Key::HintUserAgent), w);
        });
        field_row(ui, p, "Referer", |ui| {
            let w = ui.available_width();
            text_input(ui, p, &mut draft.referer, t(Key::HintReferer), w);
        });
    });

    if !error.is_empty() {
        ui.add_space(10.0);
        error_box(ui, p, error);
    }
}

fn group_frame(ui: &mut egui::Ui, p: &Palette, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(p.panel_alt)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(14, 11))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn group_title(ui: &mut egui::Ui, p: &Palette, title: &str) {
    ui.label(RichText::new(title).size(12.0).strong().color(p.accent));
    ui.add_space(8.0);
}

fn field_row(ui: &mut egui::Ui, p: &Palette, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(140.0, 32.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(RichText::new(label).size(11.5).color(p.text_dim));
            },
        );
        add(ui);
    });
    ui.add_space(6.0);
}

fn hint_text(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(text).size(10.5).color(p.text_faint));
}

fn settings_footer(
    ui: &mut egui::Ui,
    p: &Palette,
    lang: Language,
    close: &mut bool,
    save: &mut bool,
    reset: &mut bool,
) {
    let t = |key: Key| i18n::t(lang, key);
    ui.separator();
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if neutral_button(ui, p, t(Key::RestoreDefaults), 34.0)
            .on_hover_text(t(Key::RestoreDefaultsTip))
            .clicked()
        {
            *reset = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if primary_button(ui, p, t(Key::Save), 34.0).clicked() {
                *save = true;
            }
            if neutral_button(ui, p, t(Key::Cancel), 34.0).clicked() {
                *close = true;
            }
        });
    });
}
