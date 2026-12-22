//! 弹窗视图（M3 Expressive Dialog）：新建下载任务、设置面板。
//! 大圆角表面、色调图标块、填充 / 描边按钮与自定义复选框。

use eframe::egui::{self, Align2, CornerRadius, Sense};

use crate::i18n::{self, Key, Language};
use crate::theme::{self, shape, text, Palette};

use super::super::models::SettingsDialog;
use super::super::DownloaderApp;
use super::widgets::{
    checkbox, checkbox_touch, filled_button, icon_button_sized, outlined_button, path_input,
    text_input, tonal_button,
};

impl DownloaderApp {
    pub(crate) fn render_new_task_dialog(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.dialog.open {
            return;
        }
        let mut close = false;
        let mut submit = false;
        let lang = self.lang;
        let compact = self.compact;
        let dialog_w = if compact {
            (ctx.screen_rect().width() - 76.0).clamp(240.0, 520.0)
        } else {
            520.0
        };
        let max_form_h = (ctx.screen_rect().height() - 280.0).max(180.0);
        egui::Window::new("new_task_dialog")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .order(egui::Order::Foreground)
            .frame(theme::dialog_frame(p))
            .show(ctx, |ui| {
                ui.set_width(dialog_w);
                dialog_header(
                    ui,
                    p,
                    HeaderText {
                        icon: "↓",
                        title: i18n::t(lang, Key::DialogNewTitle),
                        subtitle: i18n::t(lang, Key::DialogNewSubtitle),
                        close_tip: i18n::t(lang, Key::Close),
                    },
                    &mut close,
                    compact,
                );
                ui.add_space(if compact { 12.0 } else { 18.0 });
                if compact {
                    egui::ScrollArea::vertical()
                        .id_salt("new_task_scroll")
                        .max_height(max_form_h)
                        .show(ui, |ui| {
                            self.new_task_fields(ui, p, lang, true);
                        });
                    self.new_task_footer(ui, p, lang, &mut submit, &mut close, true);
                } else {
                    self.new_task_fields(ui, p, lang, false);
                    self.new_task_footer(ui, p, lang, &mut submit, &mut close, false);
                }
            });

        if close {
            self.dialog.open = false;
            self.dialog.error.clear();
        }
        if submit {
            self.submit_new_task();
        }
    }

    fn new_task_fields(&mut self, ui: &mut egui::Ui, p: &Palette, lang: Language, compact: bool) {
        let t = |key: Key| i18n::t(lang, key);
        let form_w = ui.available_width();
        let url_w = if compact { form_w } else { 520.0 };
        field_label(ui, p, t(Key::LabelUrl));
        ui.add_space(6.0);
        let url_resp = text_input(
            ui,
            p,
            &mut self.dialog.url,
            "https://example.com/file.zip",
            url_w,
        );
        if self.dialog.focus_url {
            url_resp.request_focus();
            self.dialog.focus_url = false;
        }
        ui.add_space(14.0);

        if compact {
            // 紧凑布局：文件名与连接数上下堆叠，输入框占满宽度
            field_label(ui, p, t(Key::LabelFileName));
            ui.add_space(6.0);
            text_input(
                ui,
                p,
                &mut self.dialog.file_name,
                t(Key::HintFileName),
                form_w,
            );
            ui.add_space(12.0);
            field_label(ui, p, t(Key::LabelConnections));
            ui.add_space(6.0);
            text_input(
                ui,
                p,
                &mut self.dialog.connections,
                t(Key::HintConnections),
                form_w,
            );
        } else {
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
        }
        ui.add_space(14.0);

        // 保存目录（可选，留空使用默认目录）
        field_label(ui, p, t(Key::FieldSaveDir));
        ui.add_space(6.0);
        let save_w = if compact { form_w } else { 520.0 };
        save_dir_editor(
            ui,
            p,
            &mut self.dialog.save_dir,
            t(Key::HintTaskSaveDir),
            save_w,
            lang,
        );
        ui.add_space(14.0);

        // 定时下载
        if compact {
            checkbox_touch(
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
        } else {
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
        }
        if self.dialog.schedule_enabled {
            ui.add_space(10.0);
            let time_w = if compact { 96.0 } else { 124.0 };
            ui.horizontal(|ui| {
                let date_w = if compact {
                    (ui.available_width() - time_w - 12.0).max(120.0)
                } else {
                    200.0
                };
                ui.vertical(|ui| {
                    ui.set_width(date_w);
                    field_label(ui, p, t(Key::LabelDate));
                    ui.add_space(6.0);
                    text_input(ui, p, &mut self.dialog.schedule_date, "2026-12-25", date_w);
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.set_width(time_w);
                    field_label(ui, p, t(Key::LabelTime));
                    ui.add_space(6.0);
                    text_input(ui, p, &mut self.dialog.schedule_time, "09:30", time_w);
                });
            });
        }

        if !self.dialog.error.is_empty() {
            ui.add_space(12.0);
            error_box(ui, p, &self.dialog.error);
        }
    }

    fn new_task_footer(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        lang: Language,
        submit: &mut bool,
        close: &mut bool,
        compact: bool,
    ) {
        let t = |key: Key| i18n::t(lang, key);
        ui.add_space(if compact { 12.0 } else { 18.0 });
        ui.separator();
        ui.add_space(12.0);
        if compact {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.spacing_mut().item_spacing.y = 8.0;
                if filled_button(ui, p, t(Key::StartDownload), 44.0).clicked() {
                    *submit = true;
                }
                if outlined_button(ui, p, t(Key::Cancel), 44.0).clicked() {
                    *close = true;
                }
            });
        } else {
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
        }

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
        let compact = self.compact;
        let dialog_w = if compact {
            (ctx.screen_rect().width() - 76.0).clamp(240.0, 560.0)
        } else {
            560.0
        };
        let max_scroll_h = if compact {
            (ctx.screen_rect().height() - 310.0).max(180.0)
        } else {
            (ctx.screen_rect().height() - 220.0).clamp(220.0, 600.0)
        };
        egui::Window::new("settings_dialog")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .order(egui::Order::Foreground)
            .frame(theme::dialog_frame(p))
            .show(ctx, |ui| {
                ui.set_width(dialog_w);
                dialog_header(
                    ui,
                    p,
                    HeaderText {
                        icon: "◆",
                        title: i18n::t(lang, Key::DialogSettingsTitle),
                        subtitle: i18n::t(lang, Key::DialogSettingsSubtitle),
                        close_tip: i18n::t(lang, Key::Close),
                    },
                    &mut close,
                    compact,
                );
                ui.add_space(if compact { 10.0 } else { 16.0 });
                if compact {
                    // 非悬浮滚动条作为「下方还有内容」的可见提示
                    let scroll = &mut ui.style_mut().spacing.scroll;
                    scroll.floating = false;
                    scroll.bar_width = 5.0;
                    scroll.bar_inner_margin = 2.0;
                    scroll.bar_outer_margin = 2.0;
                }
                egui::ScrollArea::vertical()
                    .id_salt("settings_scroll")
                    .max_height(max_scroll_h)
                    .scroll_bar_visibility(if compact {
                        egui::scroll_area::ScrollBarVisibility::AlwaysVisible
                    } else {
                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded
                    })
                    .show(ui, |ui| settings_body(ui, p, lang, &mut dialog, compact));
                ui.add_space(12.0);
                settings_footer(ui, p, lang, &mut close, &mut save, &mut reset, compact);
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

struct HeaderText<'a> {
    icon: &'a str,
    title: &'a str,
    subtitle: &'a str,
    close_tip: &'a str,
}

fn dialog_header(
    ui: &mut egui::Ui,
    p: &Palette,
    h: HeaderText<'_>,
    close: &mut bool,
    compact: bool,
) {
    let HeaderText {
        icon,
        title,
        subtitle,
        close_tip,
    } = h;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let (tile, _) = ui.allocate_exact_size(egui::vec2(48.0, 48.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(tile, CornerRadius::same(shape::LG), p.primary_container);
        if icon == "◆" {
            // 设置图标：三条带旋钮的滑杆（与移动端顶栏设置按钮同款）
            let c = tile.center();
            let half = 9.0;
            for (dy, knob_x) in [(-6.0_f32, -4.0_f32), (0.0, 4.0), (6.0, -1.0)] {
                let y = c.y + dy;
                painter.line_segment(
                    [egui::pos2(c.x - half, y), egui::pos2(c.x + half, y)],
                    egui::Stroke::new(1.9_f32, p.on_primary_container),
                );
                let knob = egui::pos2(c.x + knob_x, y);
                painter.circle_filled(knob, 2.9, p.primary_container);
                painter.circle_stroke(
                    knob,
                    2.7,
                    egui::Stroke::new(1.9_f32, p.on_primary_container),
                );
            }
        } else {
            painter.text(
                tile.center(),
                Align2::CENTER_CENTER,
                icon,
                theme::bold_font(22.0),
                p.on_primary_container,
            );
        }

        // 先为右侧关闭按钮预留固定宽度，避免长译文撑宽弹窗
        let close_w = if compact { 44.0 } else { 36.0 };
        let avail = ui.available_width();
        let text_w = (avail - close_w - 4.0).max(80.0);
        ui.allocate_ui_with_layout(
            egui::vec2(text_w, 0.0),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.set_width(text_w);
                ui.add_space(3.0);
                ui.add(
                    egui::Label::new(theme::bold(text::TITLE_LARGE, title, p.on_surface)).wrap(),
                );
                ui.add_space(1.0);
                ui.add(
                    egui::Label::new(theme::regular(
                        text::BODY_SMALL,
                        subtitle,
                        p.on_surface_variant,
                    ))
                    .wrap(),
                );
            },
        );
        let resp = icon_button_sized(ui, p, "×", p.on_surface_variant, close_w);
        if resp.on_hover_text(close_tip).clicked() {
            *close = true;
        }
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

fn settings_body(
    ui: &mut egui::Ui,
    p: &Palette,
    lang: Language,
    dialog: &mut SettingsDialog,
    compact: bool,
) {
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
    let num_w = if compact { 120.0 } else { 84.0 };

    group_frame(ui, p, |ui| {
        group_title(ui, p, t(Key::GroupDownload));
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
        let mut checkboxes = |ui: &mut egui::Ui| {
            cb(ui, p, &mut draft.sound_on_complete, t(Key::SoundOnComplete));
            ui.add_space(2.0);
            cb(ui, p, &mut draft.auto_start, t(Key::AutoStartSetting));
            ui.label(theme::regular(
                text::LABEL_SMALL,
                t(Key::AutoStartHint),
                p.on_surface_variant,
            ));
        };
        if compact {
            checkboxes(ui);
        } else {
            ui.horizontal(|ui| {
                ui.add_space(152.0);
                ui.vertical(|ui| checkboxes(ui));
            });
        }
    });

    ui.add_space(12.0);
    group_frame(ui, p, |ui| {
        group_title(ui, p, t(Key::GroupRetry));
        field_row(ui, p, t(Key::FieldMaxRetries), compact, |ui| {
            text_input(ui, p, max_retries, "3", num_w);
            hint_text(ui, p, t(Key::HintMaxRetries));
        });
        field_row(ui, p, t(Key::FieldRetryDelay), compact, |ui| {
            text_input(ui, p, retry_delay, "2", num_w);
            hint_text(ui, p, t(Key::HintRetryDelay));
        });
    });

    ui.add_space(12.0);
    group_frame(ui, p, |ui| {
        group_title(ui, p, t(Key::GroupNetwork));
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
            if outlined_button(ui, p, t(Key::Cancel), 44.0).clicked() {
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
            if outlined_button(ui, p, t(Key::Cancel), 44.0).clicked() {
                *close = true;
            }
        });
    });
}

/// 保存目录输入框 + 文件夹选择按钮
fn save_dir_editor(
    ui: &mut egui::Ui,
    p: &Palette,
    value: &mut String,
    hint: &str,
    width: f32,
    lang: Language,
) {
    let btn_w = 46.0;
    let gap = 8.0;
    let input_w = (width - btn_w - gap).max(120.0);
    ui.horizontal(|ui| {
        path_input(ui, p, value, hint, input_w);
        ui.add_space(gap);
        let resp = outlined_button(ui, p, "…", 42.0);
        if resp
            .on_hover_text(i18n::t(lang, Key::FieldSaveDir))
            .clicked()
        {
            if let Some(dir) = pick_folder(value) {
                *value = dir;
            }
        }
    });
}

/// 调用系统文件夹选择器，返回所选目录路径
fn pick_folder(current: &str) -> Option<String> {
    let mut dialog = rfd::FileDialog::new();
    let trimmed = current.trim();
    if !trimmed.is_empty() {
        let path = super::super::actions::expand_tilde(trimmed);
        let dir = if path.is_dir() {
            path
        } else {
            path.parent().map(|p| p.to_path_buf()).unwrap_or_default()
        };
        if dir.is_dir() {
            dialog = dialog.set_directory(dir);
        }
    }
    dialog
        .pick_folder()
        .map(|p| p.to_string_lossy().into_owned())
}
