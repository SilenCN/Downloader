//! 弹窗视图：新建下载任务、设置面板。

use eframe::egui::{self, Align2, CornerRadius, FontId, RichText};

use crate::theme::{self, Palette};

use super::super::DownloaderApp;

impl DownloaderApp {
    pub(crate) fn render_new_task_dialog(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.dialog.open {
            return;
        }
        let mut open = self.dialog.open;
        egui::Window::new("新建下载任务")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(480.0)
            .frame(theme::panel_frame(p))
            .open(&mut open)
            .show(ctx, |ui| {
                ui.add_space(4.0);
                self.new_task_form(ui, p);
            });
        self.dialog.open = open;
    }

    fn new_task_form(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.label(RichText::new("下载链接").size(12.0).color(p.text_dim));
        let url_response = ui.add(
            egui::TextEdit::singleline(&mut self.dialog.url)
                .hint_text("https://example.com/file.zip")
                .desired_width(f32::INFINITY)
                .font(FontId::new(13.5, egui::FontFamily::Proportional)),
        );
        url_response.request_focus();
        ui.add_space(8.0);

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("文件名（可选）").size(11.5).color(p.text_dim));
                ui.add(
                    egui::TextEdit::singleline(&mut self.dialog.file_name)
                        .hint_text("留空自动识别")
                        .desired_width(220.0),
                );
            });
            ui.add_space(10.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("连接数").size(11.5).color(p.text_dim));
                ui.add(
                    egui::TextEdit::singleline(&mut self.dialog.connections)
                        .hint_text("默认 8")
                        .desired_width(80.0),
                );
            });
        });
        ui.add_space(8.0);

        // 定时下载
        ui.checkbox(
            &mut self.dialog.schedule_enabled,
            RichText::new("◆ 定时下载").size(12.0),
        );
        if self.dialog.schedule_enabled {
            ui.horizontal(|ui| {
                ui.label(RichText::new("日期").size(11.0).color(p.text_dim));
                ui.add(
                    egui::TextEdit::singleline(&mut self.dialog.schedule_date)
                        .hint_text("2026-12-25")
                        .desired_width(120.0),
                );
                ui.label(RichText::new("时间").size(11.0).color(p.text_dim));
                ui.add(
                    egui::TextEdit::singleline(&mut self.dialog.schedule_time)
                        .hint_text("09:30")
                        .desired_width(70.0),
                );
            });
        }
        ui.add_space(4.0);

        if !self.dialog.error.is_empty() {
            ui.label(RichText::new(&self.dialog.error).size(11.0).color(p.danger));
            ui.add_space(2.0);
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(ui.available_width() - 190.0);
            if ui.button("取消").clicked() {
                self.dialog.open = false;
                self.dialog.error.clear();
            }
            let ok = egui::Button::new(
                RichText::new("开始下载").color(egui::Color32::WHITE).strong(),
            )
            .fill(p.accent)
            .corner_radius(CornerRadius::same(8));
            if ui.add(ok).clicked() {
                self.submit_new_task();
            }
        });
    }

    pub(crate) fn render_settings_dialog(&mut self, ctx: &egui::Context, p: &Palette) {
        // 提取到局部变量，避免闭包借用 self 的同时调用 &mut self 方法
        let Some(snapshot) = self.settings_dialog.as_ref().filter(|d| d.open) else {
            return;
        };
        let mut open = true;
        let mut draft = snapshot.draft.clone();
        let mut connections = snapshot.connections.clone();
        let mut max_tasks = snapshot.max_tasks.clone();
        let mut max_retries = snapshot.max_retries.clone();
        let mut retry_delay = snapshot.retry_delay.clone();
        let mut limit_kb = snapshot.limit_kb.clone();
        let error = snapshot.error.clone();
        let mut should_close = false;
        let mut should_save = false;

        egui::Window::new("设置")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(540.0)
            .frame(theme::panel_frame(p))
            .open(&mut open)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(500.0).show(ui, |ui| {
                    settings_form(
                        ui,
                        p,
                        &mut draft,
                        &mut connections,
                        &mut max_tasks,
                        &mut limit_kb,
                        &mut max_retries,
                        &mut retry_delay,
                        &error,
                    );
                    ui.add_space(10.0);
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(ui.available_width() - 190.0);
                    if ui.button("取消").clicked() {
                        should_close = true;
                    }
                    let save =
                        egui::Button::new(RichText::new("保存").color(egui::Color32::WHITE).strong())
                            .fill(p.accent)
                            .corner_radius(CornerRadius::same(8));
                    if ui.add(save).clicked() {
                        should_save = true;
                    }
                });
            });

        // 写回缓存
        if let Some(dialog) = &mut self.settings_dialog {
            dialog.draft = draft;
            dialog.connections = connections;
            dialog.max_tasks = max_tasks;
            dialog.max_retries = max_retries;
            dialog.retry_delay = retry_delay;
            dialog.limit_kb = limit_kb;
            dialog.open = open;
            if should_close {
                dialog.open = false;
            }
        }
        if should_save {
            self.apply_settings();
        }
    }
}

/// 固定标签列宽，让输入框整齐对齐
fn labeled_row(ui: &mut egui::Ui, p: &Palette, text: &str, add_field: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(156.0, 22.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(RichText::new(text).size(11.5).color(p.text_dim));
            },
        );
        add_field(ui);
    });
}

fn section_title(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.label(RichText::new(text).size(13.0).strong().color(p.accent));
    ui.add_space(4.0);
}

#[allow(clippy::too_many_arguments)]
fn settings_form(
    ui: &mut egui::Ui,
    p: &Palette,
    draft: &mut downloader_core::application::AppSettings,
    connections: &mut String,
    max_tasks: &mut String,
    limit_kb: &mut String,
    max_retries: &mut String,
    retry_delay: &mut String,
    error: &str,
) {
    section_title(ui, p, "下载");
    labeled_row(ui, p, "保存目录", |ui| {
        ui.add(egui::TextEdit::singleline(&mut draft.save_dir).desired_width(340.0));
    });
    labeled_row(ui, p, "连接数 (1~32)", |ui| {
        ui.add(egui::TextEdit::singleline(connections).desired_width(60.0));
    });
    labeled_row(ui, p, "同时任务数", |ui| {
        ui.add(egui::TextEdit::singleline(max_tasks).desired_width(60.0));
    });
    labeled_row(ui, p, "全局限速 (KB/s，0=不限)", |ui| {
        ui.add(egui::TextEdit::singleline(limit_kb).desired_width(90.0));
    });
    ui.checkbox(
        &mut draft.sound_on_complete,
        RichText::new("下载完成后播放提示音").size(11.5),
    );

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(8.0);
    section_title(ui, p, "重试");
    labeled_row(ui, p, "失败自动重试次数", |ui| {
        ui.add(egui::TextEdit::singleline(max_retries).desired_width(60.0));
    });
    labeled_row(ui, p, "重试间隔 (秒)", |ui| {
        ui.add(egui::TextEdit::singleline(retry_delay).desired_width(60.0));
    });

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(8.0);
    section_title(ui, p, "网络");
    labeled_row(ui, p, "代理", |ui| {
        ui.add(
            egui::TextEdit::singleline(&mut draft.proxy)
                .hint_text("http://host:port 或 socks5://host:port")
                .desired_width(330.0),
        );
    });
    labeled_row(ui, p, "User-Agent", |ui| {
        ui.add(egui::TextEdit::singleline(&mut draft.user_agent).desired_width(330.0));
    });
    labeled_row(ui, p, "Referer", |ui| {
        ui.add(egui::TextEdit::singleline(&mut draft.referer).desired_width(330.0));
    });

    if !error.is_empty() {
        ui.add_space(6.0);
        ui.label(RichText::new(error).size(11.0).color(p.danger));
    }
}
