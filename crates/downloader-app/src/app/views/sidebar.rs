//! 左侧分类导航栏渲染。

use downloader_core::domain::TaskState;
use eframe::egui::{self, CornerRadius, RichText};

use crate::theme::Palette;

use super::super::models::Category;
use super::super::DownloaderApp;

impl DownloaderApp {
    pub(crate) fn render_sidebar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.add_space(10.0);

        // 顶部：折叠按钮（右对齐的小箭头）
        ui.horizontal(|ui| {
            let collapse_icon = if self.sidebar_collapsed { "»" } else { "«" };
            if ui.small_button(collapse_icon).on_hover_text("折叠/展开侧边栏").clicked() {
                self.sidebar_collapsed = !self.sidebar_collapsed;
            }
        });
        ui.add_space(6.0);

        // 品牌
        ui.horizontal(|ui| {
            if self.sidebar_collapsed {
                ui.label(RichText::new("↓").size(26.0).color(p.accent));
            } else {
                ui.add_space(2.0);
                ui.label(RichText::new("↓").size(26.0).color(p.accent));
                ui.label(RichText::new("Downloader").size(15.0).strong().color(p.text));
            }
        });
        ui.add_space(16.0);

        self.render_category_nav(ui, p);

        // 底部版本信息
        ui.add_space(ui.available_height().max(0.0));
        if !self.sidebar_collapsed {
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(RichText::new("v0.2.0").size(10.0).color(p.text_faint));
            });
        }
    }

    fn render_category_nav(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let (total, active, completed, _, _) = self.stats();
        let trash_count = self.tasks.values().filter(|t| t.in_trash).count();
        let paused_count = self
            .tasks
            .values()
            .filter(|t| !t.in_trash && t.state == TaskState::Paused)
            .count();
        let failed_count = self
            .tasks
            .values()
            .filter(|t| !t.in_trash && matches!(t.state, TaskState::Failed | TaskState::Cancelled))
            .count();

        let categories: [(Category, usize); 6] = [
            (Category::All, total),
            (Category::Downloading, active),
            (Category::Completed, completed),
            (Category::Paused, paused_count),
            (Category::Failed, failed_count),
            (Category::Trash, trash_count),
        ];

        for (cat, count) in categories {
            let selected = self.category == cat;
            let label = if self.sidebar_collapsed {
                cat.icon().to_string()
            } else {
                format!("{}  {}   {}", cat.icon(), cat.label(), count)
            };
            let text_color = if selected {
                if self.dark_mode { egui::Color32::WHITE } else { p.accent }
            } else {
                p.text
            };
            let btn = egui::Button::new(RichText::new(label).size(12.5).color(text_color))
                .fill(if selected { p.accent_soft } else { egui::Color32::TRANSPARENT })
                .corner_radius(CornerRadius::same(8));
            if ui.add(btn).clicked() {
                self.category = cat;
                self.selected.clear();
            }
            ui.add_space(3.0);
        }
    }
}
