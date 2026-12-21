//! 主内容区顶部：页面标题区（Hero Header）与搜索/批量操作行。

use eframe::egui::{self, CornerRadius, FontId, RichText, Sense, Stroke};

use crate::theme::Palette;

use super::super::models::{Category, SettingsDialog};
use super::super::DownloaderApp;
use super::widgets::{neutral_button, pill_button, primary_button};

impl DownloaderApp {
    /// 页面标题 + 副标题 + 右侧主操作
    pub(crate) fn render_header(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(self.category.label())
                        .size(24.0)
                        .strong()
                        .color(p.text),
                );
                ui.add_space(1.0);
                let subtitle = self.category_subtitle();
                ui.label(RichText::new(subtitle).size(12.0).color(p.text_dim));
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, p, "＋ 新建任务", 36.0).clicked() {
                    self.dialog.open = true;
                    self.dialog.focus_url = true;
                    self.dialog.error.clear();
                    if self.dialog.connections.is_empty() {
                        self.dialog.connections =
                            self.facade.get_settings().connections.to_string();
                    }
                }
                if neutral_button(ui, p, "◆ 设置", 36.0)
                    .on_hover_text("连接数、限速、重试、代理等")
                    .clicked()
                {
                    self.settings_dialog =
                        Some(SettingsDialog::from_settings(&self.facade.get_settings()));
                }
                let theme_label = if self.dark_mode {
                    "☀ 浅色"
                } else {
                    "○ 深色"
                };
                if neutral_button(ui, p, theme_label, 36.0)
                    .on_hover_text("切换深色 / 浅色主题")
                    .clicked()
                {
                    self.dark_mode = !self.dark_mode;
                }
                if self.category == Category::Trash
                    && pill_button(ui, p, "清空回收站", p.danger, false, 36.0).clicked()
                {
                    let n = self.run_async(self.facade.service().empty_trash());
                    self.status = format!("已清空 {} 个任务", n.unwrap_or(0));
                }
            });
        });
    }

    /// 按当前分类生成更贴合语境的副标题
    fn category_subtitle(&self) -> String {
        let (total, active, completed, _, _) = self.stats();
        match self.category {
            Category::All => format!(
                "共 {} 个任务 · {} 个进行中 · {} 个已完成",
                total, active, completed
            ),
            Category::Downloading => format!("{} 个任务正在下载或等待开始", active),
            Category::Completed => format!("{} 个任务已完成，可打开所在文件夹", completed),
            Category::Paused => {
                let n = self
                    .tasks
                    .values()
                    .filter(|t| {
                        !t.in_trash && t.state == downloader_core::domain::TaskState::Paused
                    })
                    .count();
                format!("{} 个任务已暂停，可随时继续下载", n)
            }
            Category::Failed => {
                let n = self
                    .tasks
                    .values()
                    .filter(|t| {
                        !t.in_trash
                            && matches!(
                                t.state,
                                downloader_core::domain::TaskState::Failed
                                    | downloader_core::domain::TaskState::Cancelled
                            )
                    })
                    .count();
                format!("{} 个任务失败或被取消，支持断点续传", n)
            }
            Category::Trash => {
                let trash = self.tasks.values().filter(|t| t.in_trash).count();
                format!("回收站中有 {} 个任务，可恢复或永久删除", trash)
            }
        }
    }

    /// 搜索框 + 批量操作 + 结果计数
    pub(crate) fn render_search_row(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            self.render_search_box(ui, p);
            self.render_batch_actions(ui, p);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let count = self.visible_count();
                ui.label(
                    RichText::new(format!("{} 个结果", count))
                        .size(11.0)
                        .color(p.text_faint),
                );
            });
        });
    }

    fn render_search_box(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let frame = egui::Frame::new()
            .fill(p.panel)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::symmetric(12, 7));
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("○").size(13.0).color(p.text_faint));
                ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text(
                            RichText::new("搜索文件名或链接…")
                                .size(12.0)
                                .color(p.text_faint),
                        )
                        .desired_width(210.0)
                        .frame(false)
                        .font(FontId::new(12.5, egui::FontFamily::Proportional)),
                );
                if !self.search.is_empty() {
                    let clear = ui
                        .add(
                            egui::Label::new(RichText::new("×").size(13.0).color(p.text_faint))
                                .sense(Sense::click()),
                        )
                        .on_hover_text("清空搜索");
                    if clear.clicked() {
                        self.search.clear();
                    }
                }
            });
        });
    }

    /// 批量操作（有选中时才显示）
    fn render_batch_actions(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if self.selected.is_empty() {
            return;
        }
        ui.add_space(6.0);
        let n = self.selected.len();
        ui.label(
            RichText::new(format!("已选 {} 项", n))
                .size(11.5)
                .strong()
                .color(p.accent),
        );
        if pill_button(ui, p, "‖ 暂停", p.warning, false, 28.0).clicked() {
            let ids: Vec<String> = self.selected.iter().cloned().collect();
            self.run_async(self.facade.service().batch_pause(&ids)).ok();
            self.status = format!("已批量暂停 {} 个任务", n);
        }
        if pill_button(ui, p, "▶ 继续", p.success, false, 28.0).clicked() {
            let ids: Vec<String> = self.selected.iter().cloned().collect();
            self.run_async(self.facade.service().batch_resume(&ids))
                .ok();
            self.status = format!("已批量继续 {} 个任务", n);
        }
        if pill_button(ui, p, "移入回收站", p.danger, false, 28.0).clicked() {
            let ids: Vec<String> = self.selected.iter().cloned().collect();
            self.run_async(self.facade.service().batch_trash(&ids)).ok();
            self.status = format!("已批量移入回收站 {} 个任务", n);
            self.selected.clear();
        }
        if neutral_button(ui, p, "取消选择", 28.0).clicked() {
            self.selected.clear();
        }
    }
}
