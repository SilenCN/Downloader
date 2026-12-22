//! 弹窗视图（M3 Expressive Dialog）：新建下载任务；设置已独立为设置页面。
//! 大圆角表面、色调图标块、填充 / 描边按钮与自定义复选框。

use eframe::egui::{self, Align2, CornerRadius, Sense};

use crate::i18n::{self, Key, Language};
use crate::theme::{self, shape, text, Palette};

use super::super::DownloaderApp;
use super::widgets::{
    checkbox, checkbox_touch, filled_button, icon_button_sized, outlined_button, path_input,
    text_input,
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

pub(super) fn error_box(ui: &mut egui::Ui, p: &Palette, message: &str) {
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

/// 保存目录输入框 + 文件夹选择按钮
pub(super) fn save_dir_editor(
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
