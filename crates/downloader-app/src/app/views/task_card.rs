//! 任务卡片视图：信息行、进度条、状态相关操作按钮。

use chrono::{DateTime, Local};
use downloader_core::domain::{TaskSnapshot, TaskState};
use eframe::egui::{self, RichText};

use crate::theme::{self, Palette};

use super::super::DownloaderApp;
use super::widgets::draw_progress_bar;

impl DownloaderApp {
    pub(crate) fn render_task_card(&mut self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        let frame = theme::card_frame(p);
        frame.show(ui, |ui| {
            self.render_card_header(ui, p, task);
            ui.add_space(7.0);
            draw_progress_bar(ui, task.progress as f32, p, task.state);
            ui.add_space(5.0);
            self.render_card_meta(ui, p, task);
            ui.add_space(7.0);
            self.render_card_actions(ui, p, task);
        });
    }

    /// 第一行：选择框 + 文件图标 + 文件名/来源 + 状态徽章
    fn render_card_header(&mut self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        ui.horizontal(|ui| {
            let mut check = self.selected.contains(&task.id);
            if ui.checkbox(&mut check, "").clicked() {
                if check {
                    self.selected.insert(task.id.clone());
                } else {
                    self.selected.remove(&task.id);
                }
            }
            ui.add_space(2.0);
            ui.label(
                RichText::new(theme::file_icon(&task.file_name))
                    .size(22.0)
                    .color(theme::file_icon_color(&task.file_name, p)),
            );
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(&task.file_name).strong().size(13.5).color(p.text));
                ui.label(RichText::new(&task.url).size(10.0).color(p.text_faint));
            });

            ui.add_space(ui.available_width() - 90.0);
            self.render_status_badge(ui, p, task);
        });
    }

    /// 第二行：大小 / 速度 / ETA / 连接数 / 重试 / 定时 / 错误
    fn render_card_meta(&self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        ui.horizontal(|ui| {
            let downloaded = theme::format_bytes(task.downloaded);
            let total = task
                .total_size
                .map(theme::format_bytes)
                .unwrap_or_else(|| "未知".to_string());
            let pct = (task.progress * 100.0) as u32;
            ui.label(
                RichText::new(format!("{} / {}  ({}%)", downloaded, total, pct))
                    .size(11.0)
                    .color(p.text_dim),
            );
            ui.add_space(10.0);

            match task.state {
                TaskState::Downloading => {
                    let speed = task.speed_bps;
                    ui.label(
                        RichText::new(theme::format_speed(speed))
                            .size(11.0)
                            .color(p.accent)
                            .strong(),
                    );
                    if let Some(total_bytes) = task.total_size {
                        let remaining = total_bytes.saturating_sub(task.downloaded);
                        ui.label(
                            RichText::new(format!("· 剩余 {}", theme::format_eta(remaining, speed)))
                                .size(11.0)
                                .color(p.text_dim),
                        );
                    }
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!("· {} 连接", task.connections))
                            .size(10.0)
                            .color(p.text_faint),
                    );
                    if task.retry_count > 0 {
                        ui.label(
                            RichText::new(format!("· 重试 {}", task.retry_count))
                                .size(10.0)
                                .color(p.warning),
                        );
                    }
                }
                TaskState::Scheduled => {
                    if let Some(at) = task.scheduled_at {
                        let local: DateTime<Local> = at.with_timezone(&Local);
                        ui.label(
                            RichText::new(format!("· 计划于 {}", local.format("%m-%d %H:%M")))
                                .size(11.0)
                                .color(p.warning),
                        );
                    }
                }
                _ => {
                    if let Some(err) = &task.error {
                        ui.label(RichText::new(format!("· {}", err)).size(10.5).color(p.danger));
                    }
                }
            }
        });
    }

    /// 第三行：按状态展示操作按钮，右侧为回收站操作
    fn render_card_actions(&mut self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        ui.horizontal(|ui| {
            let id = task.id.clone();
            // 回收站中的任务只保留「恢复 / 删除」，不显示下载操作
            if !task.in_trash {
                self.render_state_actions(ui, p, task, &id);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.render_aux_actions(ui, p, task, &id);
            });
        });
    }

    fn render_state_actions(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        task: &TaskSnapshot,
        id: &str,
    ) {
        match task.state {
            TaskState::Downloading | TaskState::Queued | TaskState::Scheduled => {
                if task.state == TaskState::Scheduled {
                    if self.small_button(ui, p, "▶ 立即开始", p.success).clicked() {
                        self.resume(id);
                    }
                } else if self.small_button(ui, p, "‖ 暂停", p.warning).clicked() {
                    self.pause(id);
                }
                if self.small_button(ui, p, "× 取消", p.danger).clicked() {
                    self.cancel(id);
                }
            }
            TaskState::Paused => {
                if self.small_button(ui, p, "▶ 继续", p.success).clicked() {
                    self.resume(id);
                }
                if self.small_button(ui, p, "× 取消", p.danger).clicked() {
                    self.cancel(id);
                }
            }
            TaskState::Completed => {
                if self.small_button(ui, p, "▤ 打开文件夹", p.accent).clicked() {
                    self.open_folder(&task.save_path);
                }
            }
            TaskState::Failed | TaskState::Cancelled => {
                if self
                    .small_button(ui, p, "▶ 断点续传", p.accent)
                    .on_hover_text("从上次中断的位置继续下载")
                    .clicked()
                {
                    self.resume(id);
                }
            }
        }
    }

    fn render_aux_actions(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        task: &TaskSnapshot,
        id: &str,
    ) {
        if task.in_trash {
            if self.small_button(ui, p, "× 删除", p.danger).clicked() {
                self.delete_permanent(id);
            }
            if self.small_button(ui, p, "▶ 恢复", p.success).clicked() {
                self.restore(id);
            }
        } else if self
            .small_button(ui, p, "×", p.text_dim)
            .on_hover_text("移入回收站")
            .clicked()
        {
            self.trash(id);
        }
    }
}
