//! 弹窗视图：新建下载任务、设置面板（自定义无边框标题栏 + 分组表单）。

use eframe::egui::{self, Align2, CornerRadius, FontId, RichText, Sense, Stroke};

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
                    "新建下载任务",
                    "粘贴链接即可开始多线程下载",
                    &mut close,
                );
                ui.add_space(14.0);
                self.new_task_form(ui, p, &mut submit, &mut close);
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
        submit: &mut bool,
        close: &mut bool,
    ) {
        ui.label(RichText::new("下载链接").size(11.5).color(p.text_dim));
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
                ui.label(RichText::new("文件名（可选）").size(11.5).color(p.text_dim));
                ui.add_space(4.0);
                text_input(
                    ui,
                    p,
                    &mut self.dialog.file_name,
                    "留空则根据链接自动识别",
                    file_w,
                );
            });
            ui.add_space(gap);
            ui.vertical(|ui| {
                ui.set_width(conn_w);
                ui.label(RichText::new("连接数").size(11.5).color(p.text_dim));
                ui.add_space(4.0);
                text_input(ui, p, &mut self.dialog.connections, "默认 8", conn_w);
            });
        });
        ui.add_space(12.0);

        // 定时下载
        ui.horizontal(|ui| {
            ui.checkbox(
                &mut self.dialog.schedule_enabled,
                RichText::new("定时下载").size(12.0),
            );
            ui.label(
                RichText::new("到达指定时间后自动开始")
                    .size(10.5)
                    .color(p.text_faint),
            );
        });
        if self.dialog.schedule_enabled {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(190.0);
                    ui.label(RichText::new("日期").size(11.0).color(p.text_dim));
                    ui.add_space(4.0);
                    text_input(ui, p, &mut self.dialog.schedule_date, "2026-12-25", 190.0);
                });
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.set_width(120.0);
                    ui.label(
                        RichText::new("时间（24 小时制）")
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
                RichText::new("Enter 快速提交 · Esc 关闭")
                    .size(10.5)
                    .color(p.text_faint),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, p, "开始下载", 34.0).clicked() {
                    *submit = true;
                }
                if neutral_button(ui, p, "取消", 34.0).clicked() {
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
                    "设置",
                    "修改后立即生效，并自动保存到本地",
                    &mut close,
                );
                ui.add_space(12.0);
                egui::ScrollArea::vertical()
                    .max_height(max_scroll_h)
                    .show(ui, |ui| settings_body(ui, p, &mut dialog));
                ui.add_space(10.0);
                settings_footer(ui, p, &mut close, &mut save, &mut reset);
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
                Ok(_) => {
                    self.status = "设置已保存并生效".to_string();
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
                .on_hover_text("关闭")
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

fn settings_body(ui: &mut egui::Ui, p: &Palette, dialog: &mut SettingsDialog) {
    let SettingsDialog {
        draft,
        connections,
        max_tasks,
        max_retries,
        retry_delay,
        limit_kb,
        error,
        ..
    } = dialog;

    group_frame(ui, p, |ui| {
        group_title(ui, p, "↓  下载");
        field_row(ui, p, "保存目录", |ui| {
            let w = ui.available_width();
            path_input(ui, p, &mut draft.save_dir, "下载文件保存位置", w);
        });
        field_row(ui, p, "连接数", |ui| {
            text_input(ui, p, connections, "8", 80.0);
            hint_text(ui, p, "1~32 个线程，越多越快");
        });
        field_row(ui, p, "同时下载任务数", |ui| {
            text_input(ui, p, max_tasks, "4", 80.0);
            hint_text(ui, p, "最多同时进行的任务");
        });
        field_row(ui, p, "全局限速", |ui| {
            text_input(ui, p, limit_kb, "0", 80.0);
            hint_text(ui, p, "KB/s，0 表示不限速");
        });
        ui.horizontal(|ui| {
            ui.add_space(148.0);
            ui.vertical(|ui| {
                ui.checkbox(
                    &mut draft.sound_on_complete,
                    RichText::new("下载完成后播放提示音").size(11.5),
                );
                ui.add_space(2.0);
                ui.checkbox(
                    &mut draft.auto_start,
                    RichText::new("开机时自动启动").size(11.5),
                );
                ui.label(
                    RichText::new("登录系统后自动运行，浏览器接管与定时任务保持可用")
                        .size(10.5)
                        .color(p.text_faint),
                );
            });
        });
    });

    ui.add_space(10.0);
    group_frame(ui, p, |ui| {
        group_title(ui, p, "▶  失败重试");
        field_row(ui, p, "自动重试次数", |ui| {
            text_input(ui, p, max_retries, "3", 80.0);
            hint_text(ui, p, "0 表示不重试");
        });
        field_row(ui, p, "重试间隔", |ui| {
            text_input(ui, p, retry_delay, "2", 80.0);
            hint_text(ui, p, "秒，重试时沿用断点");
        });
    });

    ui.add_space(10.0);
    group_frame(ui, p, |ui| {
        group_title(ui, p, "◆  网络");
        field_row(ui, p, "代理服务器", |ui| {
            let w = ui.available_width();
            text_input(
                ui,
                p,
                &mut draft.proxy,
                "http://host:port 或 socks5://host:port",
                w,
            );
        });
        field_row(ui, p, "User-Agent", |ui| {
            let w = ui.available_width();
            text_input(ui, p, &mut draft.user_agent, "留空使用默认 UA", w);
        });
        field_row(ui, p, "Referer", |ui| {
            let w = ui.available_width();
            text_input(ui, p, &mut draft.referer, "留空不发送 Referer", w);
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
    close: &mut bool,
    save: &mut bool,
    reset: &mut bool,
) {
    ui.separator();
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if neutral_button(ui, p, "恢复默认", 34.0)
            .on_hover_text("将表单恢复为默认设置")
            .clicked()
        {
            *reset = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if primary_button(ui, p, "保存", 34.0).clicked() {
                *save = true;
            }
            if neutral_button(ui, p, "取消", 34.0).clicked() {
                *close = true;
            }
        });
    });
}
