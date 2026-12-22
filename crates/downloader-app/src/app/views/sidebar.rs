//! 左侧导航栏（M3 Navigation Drawer / Rail）：品牌区、分类条目、底部折叠与版本。

use downloader_core::domain::TaskState;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Sense};

use crate::i18n::Key;
use crate::theme::{self, text, Palette};

use super::super::models::Category;
use super::super::DownloaderApp;
use super::widgets::icon_button;

impl DownloaderApp {
    pub(crate) fn render_sidebar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.add_space(2.0);
        self.render_brand(ui, p);
        ui.add_space(20.0);
        self.render_category_nav(ui, p);

        // 底部：版本号 + 折叠按钮
        let remaining = ui.available_height() - 34.0;
        if remaining > 0.0 {
            ui.add_space(remaining);
        }
        if !self.sidebar_collapsed {
            ui.horizontal(|ui| {
                ui.label(theme::bold(
                    text::LABEL_SMALL,
                    format!("v{}", env!("CARGO_PKG_VERSION")),
                    p.on_surface_variant,
                ));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, p, "«", p.on_surface_variant)
                        .on_hover_text(self.t(Key::CollapseSidebar))
                        .clicked()
                    {
                        self.sidebar_collapsed = true;
                    }
                });
            });
        } else {
            ui.vertical_centered(|ui| {
                if icon_button(ui, p, "»", p.on_surface_variant)
                    .on_hover_text(self.t(Key::ExpandSidebar))
                    .clicked()
                {
                    self.sidebar_collapsed = false;
                }
            });
        }
    }

    /// 品牌区：渐变感品牌块 + 名称 + 副标题
    fn render_brand(&self, ui: &mut egui::Ui, p: &Palette) {
        if self.sidebar_collapsed {
            ui.vertical_centered(|ui| self.brand_tile(ui, p, 44.0));
            return;
        }
        ui.horizontal(|ui| {
            ui.add_space(2.0);
            self.brand_tile(ui, p, 40.0);
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.add_space(2.0);
                ui.label(theme::bold(17.0, "Downloader", p.on_surface));
                ui.label(theme::regular(
                    text::LABEL_SMALL,
                    self.t(Key::Tagline),
                    p.on_surface_variant,
                ));
            });
        });
    }

    /// 品牌图标块：与桌面图标同源的紫蓝渐变圆角方块 + 下载箭头
    pub(super) fn brand_tile(&self, ui: &mut egui::Ui, p: &Palette, size: f32) {
        let _ = p;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
        let painter = ui.painter();
        let radius = CornerRadius::same((size * 0.28) as u8);
        // 固定品牌色（与图标一致，深浅主题通用）
        let violet = Color32::from_rgb(101, 84, 246);
        let cyan = Color32::from_rgb(0, 190, 255);
        painter.rect_filled(rect, radius, violet);
        // 右下角青色叠加 + 左上高光，形成柔和渐变观感
        let lower =
            egui::Rect::from_min_max(egui::pos2(rect.left(), rect.top() + size * 0.42), rect.max);
        painter.rect_filled(
            lower,
            CornerRadius {
                nw: 0,
                ne: 0,
                sw: radius.sw,
                se: radius.se,
            },
            theme::with_alpha(cyan, 118),
        );
        painter.rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(size * 0.78, size * 0.36)),
            CornerRadius {
                nw: radius.nw,
                ne: radius.ne,
                sw: 0,
                se: 0,
            },
            theme::with_alpha(Color32::WHITE, 26),
        );
        // 白色下载箭头 + 托盘
        let cx = rect.center().x;
        painter.text(
            egui::pos2(cx, rect.center().y - size * 0.05),
            Align2::CENTER_CENTER,
            "↓",
            theme::bold_font(size * 0.50),
            Color32::WHITE,
        );
        let tray_w = size * 0.46;
        let tray_y = rect.center().y + size * 0.29;
        painter.line_segment(
            [
                egui::pos2(cx - tray_w * 0.5, tray_y),
                egui::pos2(cx + tray_w * 0.5, tray_y),
            ],
            egui::Stroke::new((size * 0.08).max(2.0), Color32::WHITE),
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

    /// 自绘导航条目：胶囊选中指示器（M3 Navigation Drawer 风格）
    fn render_nav_item(&self, ui: &mut egui::Ui, p: &Palette, cat: Category, count: usize) -> bool {
        let collapsed = self.sidebar_collapsed;
        let h = if collapsed { 52.0 } else { 48.0 };
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), h), Sense::click());
        let selected = self.category == cat;
        let hovered = response.hovered();
        let sel_t = ui
            .ctx()
            .animate_bool_with_time(response.id.with("sel"), selected, 0.22);
        let hover_t = ui
            .ctx()
            .animate_bool_with_time(response.id.with("hover"), hovered, 0.15);
        let painter = ui.painter();

        let pill = if collapsed {
            egui::Rect::from_center_size(rect.center(), egui::vec2(52.0, 34.0))
        } else {
            rect.shrink2(egui::vec2(0.0, 1.0))
        };
        let radius = CornerRadius::same(if collapsed { 17 } else { 24 });
        if hover_t > 0.01 && !selected {
            painter.rect_filled(
                pill,
                radius,
                theme::with_alpha(p.on_surface, (14.0 * hover_t) as u8),
            );
        }
        if sel_t > 0.01 {
            painter.rect_filled(
                pill,
                radius,
                theme::with_alpha(p.secondary_container, (255.0 * sel_t) as u8),
            );
        }

        let content_color = theme::mix(p.on_surface_variant, p.on_secondary_container, sel_t);
        let on_surface = theme::mix(p.on_surface_variant, p.on_surface, hover_t);
        let text_color = if selected { content_color } else { on_surface };

        if collapsed {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                cat.icon(),
                FontId::new(18.0, egui::FontFamily::Proportional),
                content_color,
            );
            if count > 0 {
                let badge_center = egui::pos2(rect.center().x + 16.0, rect.center().y - 12.0);
                painter.circle_filled(badge_center, 8.5, p.tertiary);
                painter.text(
                    badge_center,
                    Align2::CENTER_CENTER,
                    if count > 99 {
                        "99".to_string()
                    } else {
                        count.to_string()
                    },
                    theme::bold_font(9.0),
                    p.on_tertiary,
                );
            }
        } else {
            painter.text(
                egui::pos2(rect.left() + 20.0, rect.center().y),
                Align2::LEFT_CENTER,
                cat.icon(),
                FontId::new(17.0, egui::FontFamily::Proportional),
                content_color,
            );
            painter.text(
                egui::pos2(rect.left() + 50.0, rect.center().y),
                Align2::LEFT_CENTER,
                self.category_label(cat),
                if selected {
                    theme::bold_font(text::BODY)
                } else {
                    theme::font(text::BODY)
                },
                text_color,
            );
            let badge_w = if count >= 100 {
                34.0
            } else if count >= 10 {
                28.0
            } else {
                22.0
            };
            let badge_rect = egui::Rect::from_min_size(
                egui::pos2(rect.right() - badge_w - 8.0, rect.center().y - 11.0),
                egui::vec2(badge_w, 22.0),
            );
            let (badge_bg, badge_fg) = if selected {
                (p.primary, p.on_primary)
            } else {
                (p.surface_container_highest, p.on_surface_variant)
            };
            painter.rect_filled(badge_rect, CornerRadius::same(11), badge_bg);
            painter.text(
                badge_rect.center(),
                Align2::CENTER_CENTER,
                count.to_string(),
                theme::bold_font(text::LABEL_SMALL),
                badge_fg,
            );
        }

        response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    }
}
