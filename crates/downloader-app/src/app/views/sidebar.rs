//! 左侧导航栏（M3 Navigation Drawer / Rail）：品牌区、分类条目、统计信息、底部折叠与版本。
//! 移动端复用同一套分类导航，以覆盖式抽屉（Modal Navigation Drawer）呈现。

use downloader_core::domain::TaskState;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, Sense};

use crate::i18n::Key;
use crate::theme::{self, text, Palette};

use super::super::models::Category;
use super::super::{px, DownloaderApp};
use super::widgets::icon_button;

impl DownloaderApp {
    pub(crate) fn render_sidebar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.add_space(2.0);
        self.render_brand(ui, p);
        ui.add_space(18.0);

        // 中间区域（分类 + 统计）可滚动：窗口较矮时避免挤压底部
        let body_h = (ui.available_height() - 34.0).max(80.0);
        egui::ScrollArea::vertical()
            .id_salt("sidebar_scroll")
            .max_height(body_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let _ = self.render_category_nav(ui, p);
                if !self.sidebar_collapsed {
                    ui.add_space(10.0);
                    self.render_sidebar_stats(ui, p);
                }
                ui.add_space(4.0);
            });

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

    /// 移动端覆盖式导航抽屉：半透明遮罩 + 从左滑入的面板，复用桌面侧边栏的分类导航
    pub(crate) fn render_mobile_drawer(&mut self, ctx: &egui::Context, p: &Palette) {
        let modal_open = self.dialog.open
            || self
                .settings_dialog
                .as_ref()
                .map(|d| d.open)
                .unwrap_or(false);
        if modal_open {
            self.drawer_open = false;
            return;
        }
        let slide = ctx.animate_bool_with_time(
            egui::Id::new("mobile_drawer_slide"),
            self.drawer_open,
            0.18,
        );
        if !self.drawer_open && slide <= 0.01 {
            return;
        }
        let screen = ctx.screen_rect();
        let width = (screen.width() * 0.80).clamp(264.0, 300.0);

        // 遮罩：点击关闭抽屉
        let scrim = egui::Area::new(egui::Id::new("mobile_drawer_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                let base = if self.dark_mode { 150.0 } else { 80.0 };
                ui.painter().rect_filled(
                    rect,
                    0.0,
                    Color32::from_black_alpha((base * slide) as u8),
                );
                resp
            })
            .inner;
        if scrim.clicked() {
            self.drawer_open = false;
        }

        let (st, sb, sl) = (self.safe_top, self.safe_bottom, self.safe_left);
        let left = screen.left() - (1.0 - slide) * width;
        let margin = Margin {
            left: px(12.0 + sl),
            right: 12,
            top: px(14.0 + st),
            bottom: px(14.0 + sb),
        };
        let content_w = (width - margin.left as f32 - margin.right as f32).max(160.0);
        let content_h = (screen.height() - st - sb - 28.0).max(120.0);
        egui::Area::new(egui::Id::new("mobile_drawer"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(left, screen.top()))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.surface_container_low)
                    .corner_radius(CornerRadius {
                        nw: 0,
                        ne: 16,
                        sw: 0,
                        se: 16,
                    })
                    .inner_margin(margin)
                    .show(ui, |ui| {
                        ui.set_width(content_w);
                        ui.set_min_height(content_h);
                        self.render_brand(ui, p);
                        ui.add_space(16.0);
                        let body_h = (ui.available_height() - 26.0).max(80.0);
                        egui::ScrollArea::vertical()
                            .id_salt("mobile_drawer_scroll")
                            .max_height(body_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                if self.render_category_nav(ui, p) {
                                    self.drawer_open = false;
                                }
                                ui.add_space(10.0);
                                self.render_sidebar_stats(ui, p);
                                ui.add_space(4.0);
                            });
                        let remaining = ui.available_height() - 26.0;
                        if remaining > 0.0 {
                            ui.add_space(remaining);
                        }
                        ui.label(theme::bold(
                            text::LABEL_SMALL,
                            format!("v{}", env!("CARGO_PKG_VERSION")),
                            p.on_surface_variant,
                        ));
                    });
            });
    }

    /// 侧边栏 / 窄屏抽屉统计区：速度卡 + 三行统计（适配窄宽度，长文案自动省略）
    pub(super) fn render_sidebar_stats(&self, ui: &mut egui::Ui, p: &Palette) {
        if self.tasks.is_empty() {
            return;
        }
        let (total, active, completed, total_bytes, speed) = self.stats();
        let w = ui.available_width();
        self.render_compact_speed_card(ui, p, w, 84.0, speed, active, total);
        ui.add_space(8.0);
        self.render_stat_row(
            ui,
            p,
            self.t(Key::StatInProgress),
            &active.to_string(),
            p.secondary_container,
            p.on_secondary_container,
        );
        ui.add_space(6.0);
        self.render_stat_row(
            ui,
            p,
            self.t(Key::StatCompleted),
            &completed.to_string(),
            p.tertiary_container,
            p.on_tertiary_container,
        );
        ui.add_space(6.0);
        self.render_stat_row(
            ui,
            p,
            self.t(Key::StatDownloaded),
            &theme::format_bytes(total_bytes),
            p.primary_container,
            p.on_primary_container,
        );
    }

    /// 单行统计条：左侧标签 + 右侧数值（标签过长自动截断）
    fn render_stat_row(
        &self,
        ui: &mut egui::Ui,
        _p: &Palette,
        label: &str,
        value: &str,
        bg: Color32,
        fg: Color32,
    ) {
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 40.0), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, CornerRadius::same(16), bg);
        let label_color = theme::with_alpha(fg, 215);
        let value_galley = painter.layout_no_wrap(value.to_string(), theme::bold_font(15.0), fg);
        let value_w = value_galley.size().x;
        let label_max = (rect.width() - 24.0 - value_w - 10.0).max(24.0);
        let mut label_text = label.to_string();
        let mut label_galley =
            painter.layout_no_wrap(label_text.clone(), theme::bold_font(11.0), label_color);
        if label_galley.size().x > label_max {
            let ratio = label_max / label_galley.size().x;
            let keep = ((label.chars().count() as f32) * ratio).floor().max(1.0) as usize;
            label_text = theme::truncate_chars(label, keep);
            label_galley = painter.layout_no_wrap(label_text, theme::bold_font(11.0), label_color);
        }
        let label_h = label_galley.size().y;
        let value_h = value_galley.size().y;
        let cy = rect.center().y;
        painter.galley(
            egui::pos2(rect.left() + 12.0, cy - label_h * 0.5),
            label_galley,
            label_color,
        );
        painter.galley(
            egui::pos2(rect.right() - 12.0 - value_w, cy - value_h * 0.5),
            value_galley,
            fg,
        );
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

    /// 绘制分类导航；返回本次是否切换了分类
    fn render_category_nav(&mut self, ui: &mut egui::Ui, p: &Palette) -> bool {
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

        let mut changed = false;
        for (cat, count) in categories {
            if self.render_nav_item(ui, p, cat, count) {
                changed |= self.category != cat;
                self.category = cat;
                self.selected.clear();
            }
            ui.add_space(4.0);
        }
        changed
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
