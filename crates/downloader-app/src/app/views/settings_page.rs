//! 设置页面：独立页面（非弹窗），左侧/顶部分类导航 + 分类设置表单。
//! 分类为下载、界面、失败重试、网络；适配宽屏与窄屏紧凑布局。

use eframe::egui::{self, CornerRadius};

use crate::i18n::{self, Key, Language};
use crate::theme::{self, shape, text, Palette};

use super::super::models::{SettingsDialog, SettingsSection};
use super::super::DownloaderApp;
use super::dialogs::{error_box, save_dir_editor};
use super::widgets::{
    checkbox, checkbox_touch, filled_button, icon_button_sized, outlined_button, text_input,
    tonal_button, tone_button,
};

impl DownloaderApp {
    /// 在中央主内容区渲染设置页面（替代任务列表）
    pub(crate) fn render_settings_page(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let Some(mut dialog) = self.settings_dialog.take() else {
            return;
        };
        let mut close = false;
        let mut save = false;
        let mut reset = false;
        let lang = self.lang;
        let compact = self.compact;
        let t = |key: Key| i18n::t(lang, key);

        // 顶部：返回按钮 + 标题
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            if icon_button_sized(
                ui,
                p,
                "←",
                p.on_surface_variant,
                if compact { 44.0 } else { 38.0 },
            )
            .on_hover_text(t(Key::Back))
            .clicked()
            {
                close = true;
            }
            ui.vertical(|ui| {
                ui.label(theme::bold(
                    text::HEADLINE,
                    t(Key::DialogSettingsTitle),
                    p.on_surface,
                ));
                ui.add_space(1.0);
                ui.label(theme::regular(
                    text::BODY_SMALL,
                    t(Key::DialogSettingsSubtitle),
                    p.on_surface_variant,
                ));
            });
        });
        ui.add_space(14.0);

        // 分类导航胶囊
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.spacing_mut().item_spacing.y = 8.0;
            for section in SettingsSection::ALL {
                let selected = dialog.section == section;
                let bg = if selected {
                    p.secondary_container
                } else {
                    p.surface_container_low
                };
                let fg = if selected {
                    p.on_secondary_container
                } else {
                    p.on_surface_variant
                };
                let resp = tone_button(ui, p, t(section.label()), bg, fg, 44.0);
                if resp.clicked() {
                    dialog.section = section;
                }
            }
        });
        ui.add_space(14.0);

        // 分类内容区（为底部操作栏预留高度，避免被挤出可视区域）
        let footer_reserve = if compact { 112.0 } else { 68.0 };
        let body_h = (ui.available_height() - footer_reserve).max(120.0);
        egui::ScrollArea::vertical()
            .id_salt("settings_page_scroll")
            .max_height(body_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let max_w = if compact {
                    ui.available_width()
                } else {
                    ui.available_width().min(720.0)
                };
                ui.set_width(max_w);
                settings_body(ui, p, lang, &mut dialog, compact, &mut self.dark_mode);
            });

        ui.add_space(12.0);
        settings_footer(ui, p, lang, &mut close, &mut save, &mut reset, compact);
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }

        if reset {
            let defaults = downloader_core::application::AppSettings::default();
            dialog = SettingsDialog::from_settings(&defaults);
            dialog.section = SettingsSection::Download;
        }
        if save {
            dialog.error.clear();
            dialog.sync();
            match self.facade.update_settings(dialog.draft.clone()) {
                Ok(updated) => {
                    let new_lang = Language::resolve(&updated.language);
                    self.apply_language(new_lang);
                    self.set_status(Key::StatusSettingsSaved, &[]);
                    close = true;
                }
                Err(e) => dialog.error = e.to_string(),
            }
        }
        if close {
            self.settings_dialog = None;
        } else {
            self.settings_dialog = Some(dialog);
        }
    }
}

fn settings_body(
    ui: &mut egui::Ui,
    p: &Palette,
    lang: Language,
    dialog: &mut SettingsDialog,
    compact: bool,
    dark_mode: &mut bool,
) {
    let SettingsDialog {
        section,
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
    let num_w = if compact { 120.0 } else { 84.0 };

    group_frame(ui, p, |ui| {
        group_title(ui, p, t(section.label()));
        match section {
            SettingsSection::Download => {
                field_row(ui, p, t(Key::FieldSaveDir), compact, |ui| {
                    let w = ui.available_width();
                    save_dir_editor(ui, p, &mut draft.save_dir, t(Key::HintSaveDir), w, lang);
                });
                field_row(ui, p, t(Key::LabelConnections), compact, |ui| {
                    text_input(ui, p, connections, "8", num_w);
                    hint_text(ui, p, t(Key::HintConnectionsSetting));
                });
                field_row(ui, p, t(Key::FieldMaxTasks), compact, |ui| {
                    text_input(ui, p, max_tasks, "4", num_w);
                    hint_text(ui, p, t(Key::HintMaxTasks));
                });
                field_row(ui, p, t(Key::FieldSpeedLimit), compact, |ui| {
                    text_input(ui, p, limit_kb, "0", num_w);
                    hint_text(ui, p, t(Key::HintSpeedLimit));
                });
                let cb = if compact { checkbox_touch } else { checkbox };
                if compact {
                    cb(ui, p, &mut draft.sound_on_complete, t(Key::SoundOnComplete));
                } else {
                    ui.horizontal(|ui| {
                        ui.add_space(144.0);
                        cb(ui, p, &mut draft.sound_on_complete, t(Key::SoundOnComplete));
                    });
                }
            }
            SettingsSection::Interface => {
                field_row(ui, p, t(Key::FieldLanguage), compact, |ui| {
                    let current = if *language_follow_system {
                        t(Key::LanguageSystem)
                    } else {
                        language.native_name()
                    };
                    let combo_w = if compact {
                        ui.available_width().clamp(160.0, 280.0)
                    } else {
                        250.0
                    };
                    egui::ComboBox::from_id_salt("settings_language")
                        .selected_text(theme::regular(text::BODY, current, p.on_surface))
                        .width(combo_w)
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
                let cb = if compact { checkbox_touch } else { checkbox };
                let mut switches = |ui: &mut egui::Ui| {
                    cb(ui, p, dark_mode, t(Key::DarkThemeSetting));
                    ui.add_space(2.0);
                    cb(ui, p, &mut draft.auto_start, t(Key::AutoStartSetting));
                    ui.label(theme::regular(
                        text::LABEL_SMALL,
                        t(Key::AutoStartHint),
                        p.on_surface_variant,
                    ));
                };
                if compact {
                    switches(ui);
                } else {
                    ui.horizontal(|ui| {
                        ui.add_space(144.0);
                        ui.vertical(|ui| switches(ui));
                    });
                }
            }
            SettingsSection::Retry => {
                field_row(ui, p, t(Key::FieldMaxRetries), compact, |ui| {
                    text_input(ui, p, max_retries, "3", num_w);
                    hint_text(ui, p, t(Key::HintMaxRetries));
                });
                field_row(ui, p, t(Key::FieldRetryDelay), compact, |ui| {
                    text_input(ui, p, retry_delay, "2", num_w);
                    hint_text(ui, p, t(Key::HintRetryDelay));
                });
            }
            SettingsSection::Network => {
                field_row(ui, p, t(Key::FieldProxy), compact, |ui| {
                    let w = ui.available_width();
                    text_input(ui, p, &mut draft.proxy, t(Key::HintProxy), w);
                });
                field_row(ui, p, "User-Agent", compact, |ui| {
                    let w = ui.available_width();
                    text_input(ui, p, &mut draft.user_agent, t(Key::HintUserAgent), w);
                });
                field_row(ui, p, "Referer", compact, |ui| {
                    let w = ui.available_width();
                    text_input(ui, p, &mut draft.referer, t(Key::HintReferer), w);
                });
            }
        }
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

fn field_row(
    ui: &mut egui::Ui,
    p: &Palette,
    label: &str,
    compact: bool,
    add: impl FnOnce(&mut egui::Ui),
) {
    if compact {
        ui.label(theme::regular(text::BODY, label, p.on_surface_variant));
        ui.add_space(5.0);
        ui.vertical(|ui| add(ui));
        ui.add_space(10.0);
        return;
    }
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
    compact: bool,
) {
    let t = |key: Key| i18n::t(lang, key);
    ui.separator();
    ui.add_space(12.0);
    if compact {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.spacing_mut().item_spacing.y = 8.0;
            if filled_button(ui, p, t(Key::Save), 44.0).clicked() {
                *save = true;
            }
            if outlined_button(ui, p, t(Key::Back), 44.0).clicked() {
                *close = true;
            }
            if tonal_button(ui, p, t(Key::RestoreDefaults), 44.0)
                .on_hover_text(t(Key::RestoreDefaultsTip))
                .clicked()
            {
                *reset = true;
            }
        });
        return;
    }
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
            if outlined_button(ui, p, t(Key::Back), 44.0).clicked() {
                *close = true;
            }
        });
    });
}
