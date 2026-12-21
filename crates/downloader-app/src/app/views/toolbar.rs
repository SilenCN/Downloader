//! 顶部工具栏与底部状态栏渲染。

use eframe::egui::{self, CornerRadius, FontId, RichText};

use crate::theme::Palette;

use super::super::models::{Category, SettingsDialog};
use super::super::DownloaderApp;

impl DownloaderApp {
    pub(crate) fn render_toolbar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            self.render_search_box(ui, p);
            self.render_batch_actions(ui, p);

            // 右侧按钮组：用右对齐布局，避免溢出
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.render_primary_actions(ui, p);
            });
        });
    }

    fn render_search_box(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.add_space(2.0);
        let search_box = egui::Frame::new()
            .fill(p.panel_alt)
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(10, 6));
        search_box.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("○").size(13.0).color(p.text_dim));
                ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text("搜索文件名或链接…")
                        .desired_width(200.0)
                        .frame(false)
                        .font(FontId::new(12.5, egui::FontFamily::Proportional)),
                );
            });
        });
    }

    /// 批量操作（有选中时才显示）
    fn render_batch_actions(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if self.selected.is_empty() {
            return;
        }
        ui.add_space(8.0);
        let n = self.selected.len();
        ui.label(RichText::new(format!("已选 {}", n)).size(11.5).color(p.accent));
        if self.small_button(ui, p, "全部暂停", p.warning).clicked() {
            let ids: Vec<String> = self.selected.iter().cloned().collect();
            self.run_async(self.facade.service().batch_pause(&ids)).ok();
            self.status = "已批量暂停".to_string();
        }
        if self.small_button(ui, p, "全部继续", p.success).clicked() {
            let ids: Vec<String> = self.selected.iter().cloned().collect();
            self.run_async(self.facade.service().batch_resume(&ids)).ok();
            self.status = "已批量继续".to_string();
        }
        if self.small_button(ui, p, "移入回收站", p.danger).clicked() {
            let ids: Vec<String> = self.selected.iter().cloned().collect();
            self.run_async(self.facade.service().batch_trash(&ids)).ok();
            self.status = "已批量移入回收站".to_string();
            self.selected.clear();
        }
    }

    /// 右侧主操作：新建任务、主题切换、设置、清空回收站
    fn render_primary_actions(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let new_btn = egui::Button::new(
            RichText::new("＋ 新建任务").strong().color(egui::Color32::WHITE),
        )
        .fill(p.accent)
        .corner_radius(CornerRadius::same(8))
        .min_size(egui::vec2(112.0, 34.0));
        if ui.add(new_btn).clicked() {
            self.dialog.open = true;
            self.dialog.error.clear();
            if self.dialog.connections.is_empty() {
                self.dialog.connections = self.facade.get_settings().connections.to_string();
            }
        }
        let theme_icon = if self.dark_mode { "☀" } else { "○" };
        if ui.button(theme_icon).on_hover_text("切换主题").clicked() {
            self.dark_mode = !self.dark_mode;
        }
        if ui.button("◆").on_hover_text("设置").clicked() {
            self.settings_dialog =
                Some(SettingsDialog::from_settings(&self.facade.get_settings()));
        }
        if self.category == Category::Trash
            && self.small_button(ui, p, "清空回收站", p.danger).clicked()
        {
            let n = self.run_async(self.facade.service().empty_trash());
            self.status = format!("已清空 {} 个任务", n.unwrap_or(0));
        }
    }

    pub(crate) fn render_status_bar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let (total, active, completed, _, _) = self.stats();
        ui.horizontal(|ui| {
            ui.label(RichText::new(&self.status).size(10.5).color(p.text_dim));
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("│ 任务 {} · 进行中 {} · 已完成 {}", total, active, completed))
                    .size(10.5)
                    .color(p.text_dim),
            );
            ui.add_space(8.0);
            ui.label(RichText::new("│").size(10.5).color(p.text_dim));
            ui.label(RichText::new(&self.server_status).size(10.5).color(p.success));
        });
    }
}
