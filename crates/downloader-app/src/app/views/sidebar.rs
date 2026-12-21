//! 左侧分类导航栏渲染：品牌区、自定义导航条目、底部折叠与版本信息。

use downloader_core::domain::TaskState;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, RichText, Sense};

use crate::i18n::Key;
use crate::theme::Palette;

use super::super::models::Category;
use super::super::DownloaderApp;
use super::widgets::icon_button;

impl DownloaderApp {
    pub(crate) fn render_sidebar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.add_space(4.0);
        self.render_brand(ui, p);
        ui.add_space(18.0);
        self.render_category_nav(ui, p);

        // 底部：版本号 + 折叠按钮
        let remaining = ui.available_height() - 30.0;
        if remaining > 0.0 {
            ui.add_space(remaining);
        }
        ui.horizontal(|ui| {
            if !self.sidebar_collapsed {
                ui.label(
                    RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                        .size(10.0)
                        .color(p.text_faint),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, p, "«", p.text_dim)
                        .on_hover_text(self.t(Key::CollapseSidebar))
                        .clicked()
                    {
                        self.sidebar_collapsed = true;
                    }
                });
            } else {
                ui.vertical_centered(|ui| {
                    if icon_button(ui, p, "»", p.text_dim)
                        .on_hover_text(self.t(Key::ExpandSidebar))
                        .clicked()
                    {
                        self.sidebar_collapsed = false;
                    }
                });
            }
        });
    }

    /// 品牌区：渐变感图标方块 + 名称 + 副标题
    fn render_brand(&self, ui: &mut egui::Ui, p: &Palette) {
        if self.sidebar_collapsed {
            ui.vertical_centered(|ui| self.brand_tile(ui, p, 36.0));
            return;
        }
        ui.horizontal(|ui| {
            ui.add_space(2.0);
            self.brand_tile(ui, p, 34.0);
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.add_space(3.0);
                ui.label(
                    RichText::new("Downloader")
                        .size(14.5)
                        .strong()
                        .color(p.text),
                );
                ui.label(
                    RichText::new(self.t(Key::Tagline))
                        .size(10.0)
                        .color(p.text_faint),
                );
            });
        });
    }

    fn brand_tile(&self, ui: &mut egui::Ui, p: &Palette, size: f32) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(
            rect.expand(2.5),
            CornerRadius::same(12),
            crate::theme::with_alpha(p.accent, 45),
        );
        painter.rect_filled(rect, CornerRadius::same(10), p.accent);
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "↓",
            FontId::new(size * 0.56, egui::FontFamily::Proportional),
            Color32::WHITE,
        );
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
            if self.render_nav_item(ui, p, cat, count) {
                self.category = cat;
                self.selected.clear();
            }
            ui.add_space(4.0);
        }
    }

    /// 自绘导航条目：选中指示条 + 图标 + 标题 + 数量徽标，返回是否被点击
    fn render_nav_item(&self, ui: &mut egui::Ui, p: &Palette, cat: Category, count: usize) -> bool {
        let collapsed = self.sidebar_collapsed;
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 36.0), Sense::click());
        let selected = self.category == cat;
        let hovered = response.hovered();
        let painter = ui.painter();

        if selected {
            painter.rect_filled(rect, CornerRadius::same(8), p.accent_soft);
            let bar = egui::Rect::from_min_size(
                egui::pos2(rect.left(), rect.center().y - 9.0),
                egui::vec2(3.0, 18.0),
            );
            painter.rect_filled(bar, CornerRadius::same(2), p.accent);
        } else if hovered {
            painter.rect_filled(rect, CornerRadius::same(8), p.panel_alt);
        }

        let selected_text = if self.dark_mode {
            Color32::WHITE
        } else {
            p.accent
        };
        let text_color = if selected {
            selected_text
        } else if hovered {
            p.text
        } else {
            p.text_dim
        };

        if collapsed {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                cat.icon(),
                FontId::new(15.0, egui::FontFamily::Proportional),
                if selected { p.accent } else { text_color },
            );
        } else {
            painter.text(
                egui::pos2(rect.left() + 16.0, rect.center().y),
                Align2::LEFT_CENTER,
                cat.icon(),
                FontId::new(14.0, egui::FontFamily::Proportional),
                if selected { p.accent } else { p.text_faint },
            );
            painter.text(
                egui::pos2(rect.left() + 36.0, rect.center().y),
                Align2::LEFT_CENTER,
                self.category_label(cat),
                FontId::new(12.5, egui::FontFamily::Proportional),
                text_color,
            );
            let badge_w = if count >= 100 {
                32.0
            } else if count >= 10 {
                27.0
            } else {
                22.0
            };
            let badge_rect = egui::Rect::from_min_size(
                egui::pos2(rect.right() - badge_w - 8.0, rect.center().y - 9.0),
                egui::vec2(badge_w, 18.0),
            );
            let badge_bg = if selected { p.accent } else { p.panel_alt };
            painter.rect_filled(badge_rect, CornerRadius::same(9), badge_bg);
            painter.text(
                badge_rect.center(),
                Align2::CENTER_CENTER,
                count.to_string(),
                FontId::new(10.0, egui::FontFamily::Proportional),
                if selected { Color32::WHITE } else { p.text_dim },
            );
        }

        response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    }
}
