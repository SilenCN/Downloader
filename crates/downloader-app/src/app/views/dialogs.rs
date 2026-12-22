//! 弹窗视图（M3 Expressive Dialog）：新建下载任务、设置面板。
//! 大圆角表面、色调图标块、填充 / 描边按钮与自定义复选框。

use eframe::egui::{self, Align2, CornerRadius, Sense};

use crate::i18n::{self, Key, Language};
use crate::theme::{self, shape, text, Palette};

use super::super::models::SettingsDialog;
use super::super::DownloaderApp;
use super::widgets::{
    checkbox, filled_button, icon_button, outlined_button, path_input, text_input, tonal_button,
};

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
                ui.add_space(18.0);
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
        field_label(ui, p, t(Key::LabelUrl));
        ui.add_space(6.0);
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
        ui.add_space(14.0);

        // 文件名（弹性宽度）+ 连接数（固定宽度）
        ui.horizontal(|ui| {
            let total = ui.available_width();
            let conn_w = 108.0;
            let gap = 12.0;
            let file_w = (total - conn_w - gap).max(140.0);
            ui.vertical(|ui| {
                ui.set_width(file_w);
                field_label(ui, p, t(Key::LabelFileName));
                ui.add_space(6.0);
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
                field_label(ui, p, t(Key::LabelConnections));
                ui.add_space(6.0);
                text_input(
                    ui,
                    p,
                    &mut self.dialog.connections,
                    t(Key::HintConnections),
                    conn_w,
                );
            });
        });
        ui.add_space(14.0);

        // 定时下载
        ui.horizontal(|ui| {
            checkbox(
                ui,
                p,
                &mut self.dialog.schedule_enabled,
                t(Key::ScheduleEnabled),
            );
            ui.label(theme::regular(
                text::LABEL_SMALL,
                t(Key::ScheduleHint),
                p.on_surface_variant,
            ));
        });
        if self.dialog.schedule_enabled {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(200.0);
                    field_label(ui, p, t(Key::LabelDate));
                    ui.add_space(6.0);
                    text_input(ui, p, &mut self.dialog.schedule_date, "2026-12-25", 200.0);
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.set_width(124.0);
                    field_label(ui, p, t(Key::LabelTime));
                    ui.add_space(6.0);
                    text_input(ui, p, &mut self.dialog.schedule_time, "09:30", 124.0);
                });
            });
        }

        if !self.dialog.error.is_empty() {
            ui.add_space(12.0);
            error_box(ui, p, &self.dialog.error);
        }

        ui.add_space(18.0);
        ui.separator();
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(theme::regular(
                text::LABEL_SMALL,
                t(Key::DialogKeysHint),
                p.on_surface_variant,
            ));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if filled_button(ui, p, t(Key::StartDownload), 44.0).clicked() {
                    *submit = true;
                }
                if outlined_button(ui, p, t(Key::Cancel), 44.0).clicked() {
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
        let max_scroll_h = (ctx.screen_rect().height() - 220.0).clamp(220.0, 600.0);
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
                ui.add_space(16.0);
                egui::ScrollArea::vertical()
                    .max_height(max_scroll_h)
                    .show(ui, |ui| settings_body(ui, p, lang, &mut dialog));
                ui.add_space(12.0);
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
        let (tile, _) = ui.allocate_exact_size(egui::vec2(48.0, 48.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(tile, CornerRadius::same(shape::LG), p.primary_container);
        painter.text(
            tile.center(),
            Align2::CENTER_CENTER,
            icon,
            theme::bold_font(22.0),
            p.on_primary_container,
        );
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.add_space(3.0);
            ui.label(theme::bold(text::TITLE_LARGE, title, p.on_surface));
            ui.add_space(1.0);
            ui.label(theme::regular(
                text::BODY_SMALL,
                subtitle,
                p.on_surface_variant,
            ));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(ui, p, "×", p.on_surface_variant)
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
        .fill(p.error_container)
        .corner_radius(CornerRadius::same(shape::MD))
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.label(theme::regular(
                text::BODY_SMALL,
                message,
                p.on_error_container,
            ));
        });
}

fn field_label(ui: &mut egui::Ui, p: &Palette, label: &str) {
    ui.label(theme::bold(text::LABEL_MEDIUM, label, p.on_surface_variant));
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
                .selected_text(theme::regular(text::BODY, current, p.on_surface))
                .width(250.0)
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
            text_input(ui, p, connections, "8", 84.0);
            hint_text(ui, p, t(Key::HintConnectionsSetting));
        });
        field_row(ui, p, t(Key::FieldMaxTasks), |ui| {
            text_input(ui, p, max_tasks, "4", 84.0);
            hint_text(ui, p, t(Key::HintMaxTasks));
        });
        field_row(ui, p, t(Key::FieldSpeedLimit), |ui| {
            text_input(ui, p, limit_kb, "0", 84.0);
            hint_text(ui, p, t(Key::HintSpeedLimit));
        });
        ui.horizontal(|ui| {
            ui.add_space(152.0);
            ui.vertical(|ui| {
                checkbox(ui, p, &mut draft.sound_on_complete, t(Key::SoundOnComplete));
                ui.add_space(2.0);
                checkbox(ui, p, &mut draft.auto_start, t(Key::AutoStartSetting));
                ui.label(theme::regular(
                    text::LABEL_SMALL,
                    t(Key::AutoStartHint),
                    p.on_surface_variant,
                ));
            });
        });
    });

    ui.add_space(12.0);
    group_frame(ui, p, |ui| {
        group_title(ui, p, t(Key::GroupRetry));
        field_row(ui, p, t(Key::FieldMaxRetries), |ui| {
            text_input(ui, p, max_retries, "3", 84.0);
            hint_text(ui, p, t(Key::HintMaxRetries));
        });
        field_row(ui, p, t(Key::FieldRetryDelay), |ui| {
            text_input(ui, p, retry_delay, "2", 84.0);
            hint_text(ui, p, t(Key::HintRetryDelay));
        });
    });

    ui.add_space(12.0);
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
        ui.add_space(12.0);
        error_box(ui, p, error);
    }
}

fn group_frame(ui: &mut egui::Ui, p: &Palette, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(p.surface_container_low)
        .corner_radius(CornerRadius::same(shape::LG))
        .inner_margin(egui::Margin::symmetric(18, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn group_title(ui: &mut egui::Ui, p: &Palette, title: &str) {
    ui.label(theme::bold(text::TITLE, title, p.primary));
    ui.add_space(10.0);
}

fn field_row(ui: &mut egui::Ui, p: &Palette, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(140.0, 32.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(theme::regular(text::BODY, label, p.on_surface_variant));
            },
        );
        ui.add_space(4.0);
        ui.vertical(|ui| {
            add(ui);
        });
    });
    ui.add_space(8.0);
}

fn hint_text(ui: &mut egui::Ui, p: &Palette, text_str: &str) {
    ui.add_space(4.0);
    ui.label(theme::regular(
        text::LABEL_SMALL,
        text_str,
        p.on_surface_variant,
    ));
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
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if tonal_button(ui, p, t(Key::RestoreDefaults), 44.0)
            .on_hover_text(t(Key::RestoreDefaultsTip))
            .clicked()
        {
            *reset = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if filled_button(ui, p, t(Key::Save), 44.0).clicked() {
                *save = true;
            }
            if outlined_button(ui, p, t(Key::Cancel), 44.0).clicked() {
                *close = true;
            }
        });
    });
}
