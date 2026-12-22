//! 任务卡片（M3 Expressive Filled Card）：文件图标色调块、标题、状态胶囊、
//! 线性进度条、元信息与语义色调操作按钮。

use chrono::{DateTime, Local};
use downloader_core::domain::{TaskSnapshot, TaskState};
use eframe::egui::{self, Align2, CornerRadius, Sense, Stroke};

use crate::i18n::Key;
use crate::theme::{self, shape, text, Palette};

use super::super::DownloaderApp;
use super::widgets::{
    checkbox, checkbox_touch, draw_progress_bar, icon_button, tone_button, trash_button,
};

impl DownloaderApp {
    pub(crate) fn render_task_card(&mut self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        let selected = self.selected.contains(&task.id);
        let card_bg = if p.dark {
            p.surface_container
        } else {
            p.surface_container_lowest
        };
        let fill = if selected {
            theme::mix(card_bg, p.primary_container, 0.6)
        } else {
            card_bg
        };
        let compact = self.compact;
        let radius = CornerRadius::same(if compact { 24 } else { shape::XL });
        let frame = egui::Frame::new()
            .fill(fill)
            .corner_radius(radius)
            .stroke(Stroke::new(
                if selected { 2.0_f32 } else { 0.0_f32 },
                if selected {
                    p.primary
                } else {
                    egui::Color32::TRANSPARENT
                },
            ))
            .inner_margin(if compact {
                egui::Margin::symmetric(14, 14)
            } else {
                egui::Margin::symmetric(20, 16)
            })
            .shadow(egui::epaint::Shadow {
                offset: [0, 3],
                blur: 10,
                spread: 0,
                color: egui::Color32::from_black_alpha(if p.dark { 56 } else { 14 }),
            });

        let inner = frame.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.spacing_mut().interact_size.y = if compact { 44.0 } else { 16.0 };
            if compact {
                self.card_header_compact(ui, p, task);
                ui.add_space(8.0);
                self.card_progress_compact(ui, p, task);
            } else {
                self.card_header(ui, p, task);
                ui.add_space(10.0);
                self.card_progress(ui, p, task);
            }
            ui.add_space(8.0);
            self.card_meta(ui, p, task);
            ui.add_space(10.0);
            self.card_actions(ui, p, task);
        });

        let rect = inner.response.rect;
        if inner.response.hovered() && !selected {
            ui.painter().rect_stroke(
                rect.shrink(0.5),
                radius,
                Stroke::new(1.5_f32, theme::with_alpha(p.outline, 150)),
                egui::StrokeKind::Inside,
            );
        }
    }

    /// 第一行：选择框 + 文件图标色调块 + 文件名/来源 + 状态胶囊 + 移入回收站
    fn card_header(&mut self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        ui.horizontal(|ui| {
            if !task.in_trash {
                let mut check = self.selected.contains(&task.id);
                if checkbox(ui, p, &mut check, "").clicked() {
                    if check {
                        self.selected.insert(task.id.clone());
                    } else {
                        self.selected.remove(&task.id);
                    }
                }
                ui.add_space(2.0);
            }

            // 文件类型图标块（色调容器）
            let (icon_bg, icon_fg) = theme::file_icon_tone(&task.file_name, p);
            let (tile, _) = ui.allocate_exact_size(egui::vec2(48.0, 48.0), Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(tile, CornerRadius::same(shape::LG), icon_bg);
            painter.text(
                tile.center(),
                Align2::CENTER_CENTER,
                theme::file_icon(&task.file_name),
                theme::bold_font(21.0),
                icon_fg,
            );

            // 文件名与来源，限制宽度避免挤压右侧徽章
            let text_w = (ui.available_width() - 150.0).max(100.0);
            ui.allocate_ui_with_layout(
                egui::vec2(text_w, 48.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.add_space(3.0);
                    ui.label(theme::bold(
                        text::TITLE,
                        theme::truncate_chars(&task.file_name, 52),
                        p.on_surface,
                    ));
                    ui.add_space(2.0);
                    ui.label(theme::regular(
                        text::BODY_SMALL,
                        theme::truncate_chars(&task.url, 78),
                        p.on_surface_variant,
                    ));
                },
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.render_status_badge(ui, p, task);
                if !task.in_trash {
                    let id = task.id.clone();
                    if icon_button(ui, p, "×", p.on_surface_variant)
                        .on_hover_text(self.t(Key::TrashTip))
                        .clicked()
                    {
                        self.trash(&id);
                    }
                }
            });
        });
    }

    /// 紧凑卡片头：选择框 + 文件图标 + 文件名/来源 + 回收站按钮
    fn card_header_compact(&mut self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if !task.in_trash {
                let mut check = self.selected.contains(&task.id);
                if checkbox_touch(ui, p, &mut check, "").clicked() {
                    if check {
                        self.selected.insert(task.id.clone());
                    } else {
                        self.selected.remove(&task.id);
                    }
                }
            }

            let (icon_bg, icon_fg) = theme::file_icon_tone(&task.file_name, p);
            let (tile, _) = ui.allocate_exact_size(egui::vec2(42.0, 42.0), Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(tile, CornerRadius::same(16), icon_bg);
            painter.text(
                tile.center(),
                Align2::CENTER_CENTER,
                theme::file_icon(&task.file_name),
                theme::bold_font(19.0),
                icon_fg,
            );

            // 右侧回收站按钮保留 44 宽 + 4 间距，其余全部给文件名与来源
            let reserved = if task.in_trash { 0.0 } else { 48.0 };
            let text_w = (ui.available_width() - reserved).max(72.0);
            ui.allocate_ui_with_layout(
                egui::vec2(text_w, 44.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(theme::bold(15.5, &task.file_name, p.on_surface))
                            .truncate(),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(theme::regular(
                            text::BODY_SMALL,
                            &task.url,
                            p.on_surface_variant,
                        ))
                        .truncate(),
                    );
                },
            );

            if !task.in_trash {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let id = task.id.clone();
                    if trash_button(ui, p, 44.0)
                        .on_hover_text(self.t(Key::TrashTip))
                        .clicked()
                    {
                        self.trash(&id);
                    }
                });
            }
        });
    }

    /// 紧凑进度区：状态胶囊 + 百分比，下方全宽进度条
    fn card_progress_compact(&self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        ui.horizontal(|ui| {
            self.render_status_badge(ui, p, task);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(theme::bold(
                    text::LABEL,
                    format!("{}%", (task.progress * 100.0) as u32),
                    p.state_color(task.state),
                ));
            });
        });
        ui.add_space(8.0);
        let width = ui.available_width();
        draw_progress_bar(ui, task.progress as f32, p, task.state, width);
    }

    /// 第二行：线性进度条 + 大号百分比
    fn card_progress(&self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let pct_text = format!("{}%", (task.progress * 100.0) as u32);
            let pct_font = theme::bold_font(text::LABEL);
            let galley = ui
                .painter()
                .layout_no_wrap(pct_text, pct_font, p.state_color(task.state));
            let label_w = galley.size().x.max(42.0);
            let bar_w = (ui.available_width() - label_w - 12.0).max(40.0);
            draw_progress_bar(ui, task.progress as f32, p, task.state, bar_w);
            ui.label(theme::bold(
                text::LABEL,
                format!("{}%", (task.progress * 100.0) as u32),
                p.state_color(task.state),
            ));
        });
    }

    /// 第三行：大小 / 速度 / 剩余时间 / 连接数 / 重试 / 定时 / 错误
    fn card_meta(&self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let downloaded = theme::format_bytes(task.downloaded);
            let total = task
                .total_size
                .map(theme::format_bytes)
                .unwrap_or_else(|| self.t(Key::Unknown).to_string());
            ui.label(theme::regular(
                text::BODY_SMALL,
                format!("{} / {}", downloaded, total),
                p.on_surface_variant,
            ));

            match task.state {
                TaskState::Downloading => {
                    let speed = task.speed_bps;
                    meta_sep(ui, p);
                    ui.label(theme::bold(
                        text::BODY_SMALL,
                        theme::format_speed(speed),
                        p.primary,
                    ));
                    if let Some(total_bytes) = task.total_size {
                        let remaining = total_bytes.saturating_sub(task.downloaded);
                        meta_sep(ui, p);
                        let eta = theme::format_eta(self.lang, remaining, speed);
                        let text = self.tf(Key::Remaining, &[&eta]);
                        ui.label(theme::regular(text::BODY_SMALL, text, p.on_surface_variant));
                    }
                    meta_sep(ui, p);
                    let conn = self.tf(Key::ConnectionsN, &[&task.connections.to_string()]);
                    ui.label(theme::regular(text::BODY_SMALL, conn, p.on_surface_variant));
                    if task.retry_count > 0 {
                        meta_sep(ui, p);
                        let retry = self.tf(Key::RetryN, &[&task.retry_count.to_string()]);
                        ui.label(theme::bold(text::BODY_SMALL, retry, p.warning));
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
                        ui.label(theme::bold(text::BODY_SMALL, at, p.warning));
                    }
                }
                _ => {
                    if let Some(err) = &task.error {
                        meta_sep(ui, p);
                        ui.label(theme::regular(
                            text::BODY_SMALL,
                            theme::truncate_chars(err, 64),
                            p.error,
                        ));
                    }
                }
            }
        });
    }

    /// 第四行：按状态展示语义色调操作按钮
    fn card_actions(&mut self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        let btn_h = if self.compact { 44.0 } else { 34.0 };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.spacing_mut().item_spacing.y = 8.0;
            let id = task.id.clone();
            if task.in_trash {
                if tone_button(
                    ui,
                    p,
                    self.t(Key::BtnRestore),
                    p.success_container,
                    p.on_success_container,
                    btn_h,
                )
                .clicked()
                {
                    self.restore(&id);
                }
                if tone_button(
                    ui,
                    p,
                    self.t(Key::BtnDeletePermanent),
                    p.error_container,
                    p.on_error_container,
                    btn_h,
                )
                .clicked()
                {
                    self.delete_permanent(&id);
                }
                return;
            }
            match task.state {
                TaskState::Downloading | TaskState::Queued => {
                    if tone_button(
                        ui,
                        p,
                        self.t(Key::BtnPause),
                        p.warning_container,
                        p.on_warning_container,
                        btn_h,
                    )
                    .clicked()
                    {
                        self.pause(&id);
                    }
                    if tone_button(
                        ui,
                        p,
                        self.t(Key::BtnCancel),
                        p.error_container,
                        p.on_error_container,
                        btn_h,
                    )
                    .clicked()
                    {
                        self.cancel(&id);
                    }
                }
                TaskState::Scheduled => {
                    if tone_button(
                        ui,
                        p,
                        self.t(Key::BtnStartNow),
                        p.success_container,
                        p.on_success_container,
                        btn_h,
                    )
                    .clicked()
                    {
                        self.resume(&id);
                    }
                    if tone_button(
                        ui,
                        p,
                        self.t(Key::BtnCancel),
                        p.error_container,
                        p.on_error_container,
                        btn_h,
                    )
                    .clicked()
                    {
                        self.cancel(&id);
                    }
                }
                TaskState::Paused => {
                    if tone_button(
                        ui,
                        p,
                        self.t(Key::BtnResume),
                        p.success_container,
                        p.on_success_container,
                        btn_h,
                    )
                    .clicked()
                    {
                        self.resume(&id);
                    }
                    if tone_button(
                        ui,
                        p,
                        self.t(Key::BtnCancel),
                        p.error_container,
                        p.on_error_container,
                        btn_h,
                    )
                    .clicked()
                    {
                        self.cancel(&id);
                    }
                }
                TaskState::Completed => {
                    if tone_button(
                        ui,
                        p,
                        self.t(Key::BtnOpenFolder),
                        p.primary_container,
                        p.on_primary_container,
                        btn_h,
                    )
                    .clicked()
                    {
                        self.open_folder(&task.save_path);
                    }
                }
                TaskState::Failed | TaskState::Cancelled => {
                    if tone_button(
                        ui,
                        p,
                        self.t(Key::BtnResumeBreakpoint),
                        p.primary_container,
                        p.on_primary_container,
                        btn_h,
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
    ui.label(theme::regular(text::BODY_SMALL, "·", p.outline));
}
