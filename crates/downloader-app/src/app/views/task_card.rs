//! 任务卡片视图：状态色条、文件图标块、进度条、元信息与操作按钮。

use chrono::{DateTime, Local};
use downloader_core::domain::{TaskSnapshot, TaskState};
use eframe::egui::{self, Align2, CornerRadius, FontId, RichText, Sense, Stroke};

use crate::i18n::Key;
use crate::theme::{self, Palette};

use super::super::DownloaderApp;
use super::widgets::{draw_progress_bar, icon_button, pill_button};

impl DownloaderApp {
    pub(crate) fn render_task_card(&mut self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        let selected = self.selected.contains(&task.id);
        let border = if selected { p.accent } else { p.border };
        let border_w = if selected { 1.5_f32 } else { 1.0_f32 };
        let frame = egui::Frame::new()
            .fill(p.panel)
            .corner_radius(CornerRadius::same(14))
            .stroke(Stroke::new(border_w, border))
            .inner_margin(egui::Margin::symmetric(16, 12))
            .shadow(egui::epaint::Shadow {
                offset: [0, 2],
                blur: 8,
                spread: 0,
                color: egui::Color32::from_black_alpha(16),
            });

        let inner = frame.show(ui, |ui| {
            self.card_header(ui, p, task);
            ui.add_space(9.0);
            draw_progress_bar(ui, task.progress as f32, p, task.state);
            ui.add_space(9.0);
            self.card_meta(ui, p, task);
            ui.add_space(9.0);
            self.card_actions(ui, p, task);
        });

        let rect = inner.response.rect;
        let state_color = p.state_color(task.state);
        // 左侧状态色条
        let rail = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 1.5, rect.top() + 14.0),
            egui::vec2(3.5, (rect.height() - 28.0).max(12.0)),
        );
        let painter = ui.painter();
        painter.rect_filled(rail, CornerRadius::same(2), state_color);
        // 悬停描边（选中态已有强调描边）
        if inner.response.hovered() && !selected {
            painter.rect_stroke(
                rect.shrink(0.5),
                CornerRadius::same(14),
                Stroke::new(1.0_f32, state_color.gamma_multiply(0.55)),
                egui::StrokeKind::Inside,
            );
        }
    }

    /// 第一行：选择框 + 文件图标块 + 文件名/来源 + 状态徽章 + 快捷移入回收站
    fn card_header(&mut self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        ui.horizontal(|ui| {
            if !task.in_trash {
                let mut check = self.selected.contains(&task.id);
                if ui.checkbox(&mut check, "").clicked() {
                    if check {
                        self.selected.insert(task.id.clone());
                    } else {
                        self.selected.remove(&task.id);
                    }
                }
            }

            // 文件类型图标块
            let icon_color = theme::file_icon_color(&task.file_name, p);
            let (tile, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(
                tile,
                CornerRadius::same(11),
                icon_color.gamma_multiply(0.14),
            );
            painter.text(
                tile.center(),
                Align2::CENTER_CENTER,
                theme::file_icon(&task.file_name),
                FontId::new(19.0, egui::FontFamily::Proportional),
                icon_color,
            );

            // 文件名与来源，限制宽度避免挤压右侧徽章
            let text_w = (ui.available_width() - 122.0).max(100.0);
            ui.allocate_ui_with_layout(
                egui::vec2(text_w, 40.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(theme::truncate_chars(&task.file_name, 52))
                            .size(14.0)
                            .strong()
                            .color(p.text),
                    );
                    ui.add_space(1.0);
                    ui.label(
                        RichText::new(theme::truncate_chars(&task.url, 78))
                            .size(10.5)
                            .color(p.text_faint),
                    );
                },
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.render_status_badge(ui, p, task);
                if !task.in_trash {
                    let id = task.id.clone();
                    if icon_button(ui, p, "×", p.text_dim)
                        .on_hover_text(self.t(Key::TrashTip))
                        .clicked()
                    {
                        self.trash(&id);
                    }
                }
            });
        });
    }

    /// 第二行：大小 / 速度 / 剩余时间 / 连接数 / 重试 / 定时 / 错误
    fn card_meta(&self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let downloaded = theme::format_bytes(task.downloaded);
            let total = task
                .total_size
                .map(theme::format_bytes)
                .unwrap_or_else(|| self.t(Key::Unknown).to_string());
            let pct = (task.progress * 100.0) as u32;
            ui.label(
                RichText::new(format!("{} / {}  ({}%)", downloaded, total, pct))
                    .size(11.0)
                    .color(p.text_dim),
            );

            match task.state {
                TaskState::Downloading => {
                    let speed = task.speed_bps;
                    meta_sep(ui, p);
                    ui.label(
                        RichText::new(theme::format_speed(speed))
                            .size(11.5)
                            .strong()
                            .color(p.accent),
                    );
                    if let Some(total_bytes) = task.total_size {
                        let remaining = total_bytes.saturating_sub(task.downloaded);
                        meta_sep(ui, p);
                        let eta = theme::format_eta(self.lang, remaining, speed);
                        let text = self.tf(Key::Remaining, &[&eta]);
                        ui.label(RichText::new(text).size(11.0).color(p.text_dim));
                    }
                    meta_sep(ui, p);
                    let conn = self.tf(Key::ConnectionsN, &[&task.connections.to_string()]);
                    ui.label(RichText::new(conn).size(11.0).color(p.text_faint));
                    if task.retry_count > 0 {
                        meta_sep(ui, p);
                        let retry = self.tf(Key::RetryN, &[&task.retry_count.to_string()]);
                        ui.label(RichText::new(retry).size(11.0).color(p.warning));
                    }
                }
                TaskState::Scheduled => {
                    if let Some(at) = task.scheduled_at {
                        let local: DateTime<Local> = at.with_timezone(&Local);
                        meta_sep(ui, p);
                        let at = self.tf(
                            Key::ScheduledAt,
                            &[&local.format("%m-%d %H:%M").to_string()],
                        );
                        ui.label(RichText::new(at).size(11.0).color(p.warning));
                    }
                }
                _ => {
                    if let Some(err) = &task.error {
                        meta_sep(ui, p);
                        ui.label(
                            RichText::new(theme::truncate_chars(err, 64))
                                .size(11.0)
                                .color(p.danger),
                        );
                    }
                }
            }
        });
    }

    /// 第三行：按状态展示操作按钮（左对齐，保持扫读一致）
    fn card_actions(&mut self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        ui.horizontal(|ui| {
            let id = task.id.clone();
            if task.in_trash {
                if pill_button(ui, p, self.t(Key::BtnRestore), p.success, false, 28.0).clicked() {
                    self.restore(&id);
                }
                if pill_button(
                    ui,
                    p,
                    self.t(Key::BtnDeletePermanent),
                    p.danger,
                    false,
                    28.0,
                )
                .clicked()
                {
                    self.delete_permanent(&id);
                }
                return;
            }
            match task.state {
                TaskState::Downloading | TaskState::Queued => {
                    if pill_button(ui, p, self.t(Key::BtnPause), p.warning, false, 28.0).clicked() {
                        self.pause(&id);
                    }
                    if pill_button(ui, p, self.t(Key::BtnCancel), p.danger, false, 28.0).clicked() {
                        self.cancel(&id);
                    }
                }
                TaskState::Scheduled => {
                    if pill_button(ui, p, self.t(Key::BtnStartNow), p.success, false, 28.0)
                        .clicked()
                    {
                        self.resume(&id);
                    }
                    if pill_button(ui, p, self.t(Key::BtnCancel), p.danger, false, 28.0).clicked() {
                        self.cancel(&id);
                    }
                }
                TaskState::Paused => {
                    if pill_button(ui, p, self.t(Key::BtnResume), p.success, false, 28.0).clicked()
                    {
                        self.resume(&id);
                    }
                    if pill_button(ui, p, self.t(Key::BtnCancel), p.danger, false, 28.0).clicked() {
                        self.cancel(&id);
                    }
                }
                TaskState::Completed => {
                    if pill_button(ui, p, self.t(Key::BtnOpenFolder), p.accent, false, 28.0)
                        .clicked()
                    {
                        self.open_folder(&task.save_path);
                    }
                }
                TaskState::Failed | TaskState::Cancelled => {
                    if pill_button(
                        ui,
                        p,
                        self.t(Key::BtnResumeBreakpoint),
                        p.accent,
                        false,
                        28.0,
                    )
                    .on_hover_text(self.t(Key::ResumeBreakpointTip))
                    .clicked()
                    {
                        self.resume(&id);
                    }
                }
            }
        });
    }
}

fn meta_sep(ui: &mut egui::Ui, p: &Palette) {
    ui.label(RichText::new("·").size(11.0).color(p.text_faint));
}
