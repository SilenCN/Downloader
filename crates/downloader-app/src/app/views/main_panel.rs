//! 主内容区：标题区、Bento 统计区、搜索行与任务列表。

use downloader_core::domain::TaskSnapshot;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, RichText, Sense, Stroke};

use crate::i18n::Key;
use crate::theme::{self, Palette};

use super::super::models::Category;
use super::super::DownloaderApp;
use super::widgets::primary_button;

/// 给颜色设置指定透明度
fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

impl DownloaderApp {
    pub(crate) fn render_main(&mut self, ui: &mut egui::Ui, p: &Palette) {
        self.render_header(ui, p);
        ui.add_space(14.0);
        self.render_bento(ui, p);
        ui.add_space(12.0);
        self.render_search_row(ui, p);
        ui.add_space(8.0);

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let filtered = self.filtered_tasks();
                if filtered.is_empty() {
                    self.render_empty_state(ui, p);
                    return;
                }

                if self.category != Category::Trash {
                    self.render_select_all_row(ui, p, &filtered);
                    ui.add_space(6.0);
                }

                for task in filtered {
                    self.render_task_card(ui, p, &task);
                    ui.add_space(10.0);
                }
            });
    }

    /// 按当前分类与搜索词筛选任务，按创建时间倒序
    fn filtered_tasks(&self) -> Vec<TaskSnapshot> {
        let mut list: Vec<TaskSnapshot> = self.tasks.values().cloned().collect();
        list.sort_by_key(|t| std::cmp::Reverse(t.created_at));
        let query = self.search.trim().to_lowercase();
        list.into_iter()
            .filter(|t| self.category.matches(t))
            .filter(|t| {
                query.is_empty()
                    || t.file_name.to_lowercase().contains(&query)
                    || t.url.to_lowercase().contains(&query)
            })
            .collect()
    }

    fn render_select_all_row(&mut self, ui: &mut egui::Ui, p: &Palette, filtered: &[TaskSnapshot]) {
        ui.horizontal(|ui| {
            let all_selected = self.selected.len() == filtered.len() && !filtered.is_empty();
            let mut check = all_selected;
            if ui.checkbox(&mut check, "").clicked() {
                if all_selected {
                    self.selected.clear();
                } else {
                    self.selected = filtered.iter().map(|t| t.id.clone()).collect();
                }
            }
            let label = self.tf(Key::SelectAll, &[&filtered.len().to_string()]);
            ui.label(RichText::new(label).size(11.0).color(p.text_dim));
        });
    }

    // ============ Bento 统计区 ============

    fn render_bento(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let (total, active, completed, total_bytes, speed) = self.stats();
        let avail = ui.available_width();
        let gap = 12.0_f32;
        let big_w = (avail * 0.34).max(230.0);
        let mini_w = ((avail - big_w - gap * 3.0) / 3.0).max(60.0);
        let h = 106.0;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            self.render_speed_card(ui, p, big_w, h, speed, active, total);
            self.render_mini_stat(
                ui,
                p,
                mini_w,
                h,
                self.t(Key::StatInProgress),
                &active.to_string(),
                self.t(Key::StatActiveTasks),
                p.info,
            );
            self.render_mini_stat(
                ui,
                p,
                mini_w,
                h,
                self.t(Key::StatCompleted),
                &completed.to_string(),
                self.t(Key::StatAllDone),
                p.success,
            );
            self.render_mini_stat(
                ui,
                p,
                mini_w,
                h,
                self.t(Key::StatDownloaded),
                &theme::format_bytes(total_bytes),
                self.t(Key::StatCumulative),
                p.warning,
            );
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn render_speed_card(
        &self,
        ui: &mut egui::Ui,
        p: &Palette,
        w: f32,
        h: f32,
        speed: u64,
        active: usize,
        total: usize,
    ) {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(14), p.panel);
        painter.rect_stroke(
            rect,
            CornerRadius::same(14),
            Stroke::new(1.0_f32, p.border),
            egui::StrokeKind::Inside,
        );

        let x0 = rect.left() + 18.0;
        painter.text(
            egui::pos2(x0, rect.top() + 17.0),
            Align2::LEFT_TOP,
            self.t(Key::SpeedTitle),
            FontId::new(11.0, egui::FontFamily::Proportional),
            p.text_dim,
        );
        painter.text(
            egui::pos2(x0, rect.top() + 36.0),
            Align2::LEFT_TOP,
            theme::format_speed(speed),
            FontId::new(28.0, egui::FontFamily::Proportional),
            p.text,
        );
        painter.text(
            egui::pos2(x0, rect.bottom() - 16.0),
            Align2::LEFT_BOTTOM,
            self.tf(Key::SpeedSub, &[&active.to_string(), &total.to_string()]),
            FontId::new(10.5, egui::FontFamily::Proportional),
            p.text_faint,
        );

        // 右侧速度曲线
        let chart = egui::Rect::from_min_max(
            egui::pos2(rect.left() + w * 0.50, rect.top() + 28.0),
            egui::pos2(rect.right() - 16.0, rect.bottom() - 24.0),
        );
        if w >= 300.0 && charts_width_ok(chart) {
            self.paint_speed_chart(ui, chart, p);
        }

        if response.hovered() {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(14),
                Stroke::new(1.0_f32, with_alpha(p.accent, 110)),
                egui::StrokeKind::Inside,
            );
        }
    }

    fn paint_speed_chart(&self, ui: &egui::Ui, rect: egui::Rect, p: &Palette) {
        let history = &self.speed_history;
        if history.len() < 2 {
            return;
        }
        let max = history.iter().cloned().fold(1.0_f64, f64::max).max(1.0);
        let n = history.len();
        let points: Vec<egui::Pos2> = history
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let x = rect.left() + (i as f32 / (n - 1) as f32) * rect.width();
                let ratio = (v / max).clamp(0.0, 1.0) as f32;
                let y = rect.bottom() - ratio * rect.height();
                egui::pos2(x, y)
            })
            .collect();

        // 面积填充：顶部淡出到底部透明
        let mut mesh = egui::Mesh::default();
        let top_color = with_alpha(p.accent, 80);
        let bottom_color = with_alpha(p.accent, 0);
        for pt in &points {
            mesh.colored_vertex(*pt, top_color);
            mesh.colored_vertex(egui::pos2(pt.x, rect.bottom()), bottom_color);
        }
        for i in 0..points.len() - 1 {
            let b = (i * 2) as u32;
            mesh.add_triangle(b, b + 2, b + 1);
            mesh.add_triangle(b + 1, b + 2, b + 3);
        }
        let painter = ui.painter();
        painter.add(egui::Shape::mesh(mesh));
        painter.add(egui::Shape::line(
            points.clone(),
            Stroke::new(2.0_f32, p.accent),
        ));
        if let Some(last) = points.last() {
            painter.circle_filled(*last, 4.5, with_alpha(p.accent, 60));
            painter.circle_filled(*last, 2.4, p.accent_hover);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_mini_stat(
        &self,
        ui: &mut egui::Ui,
        p: &Palette,
        w: f32,
        h: f32,
        title: &str,
        value: &str,
        sub: &str,
        color: egui::Color32,
    ) {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(14), p.panel);
        painter.rect_stroke(
            rect,
            CornerRadius::same(14),
            Stroke::new(1.0_f32, p.border),
            egui::StrokeKind::Inside,
        );
        let x0 = rect.left() + 16.0;
        painter.circle_filled(egui::pos2(x0 + 3.0, rect.top() + 20.0), 3.2, color);
        painter.text(
            egui::pos2(x0 + 12.0, rect.top() + 20.0),
            Align2::LEFT_CENTER,
            title,
            FontId::new(11.0, egui::FontFamily::Proportional),
            p.text_dim,
        );
        painter.text(
            egui::pos2(x0, rect.top() + 38.0),
            Align2::LEFT_TOP,
            theme::truncate_chars(value, 10),
            FontId::new(21.0, egui::FontFamily::Proportional),
            p.text,
        );
        painter.text(
            egui::pos2(x0, rect.bottom() - 15.0),
            Align2::LEFT_BOTTOM,
            sub,
            FontId::new(10.0, egui::FontFamily::Proportional),
            p.text_faint,
        );
        if response.hovered() {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(14),
                Stroke::new(1.0_f32, with_alpha(color, 120)),
                egui::StrokeKind::Inside,
            );
        }
    }

    // ============ 空态 ============

    fn render_empty_state(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let available = ui.available_height();
        let is_trash = self.category == Category::Trash;
        let has_search = !self.search.is_empty();
        ui.vertical_centered(|ui| {
            ui.add_space((available * 0.18).max(20.0));
            let (icon, title, hint) = if is_trash {
                (
                    "×",
                    self.t(Key::EmptyTrashTitle),
                    self.t(Key::EmptyTrashHint),
                )
            } else if has_search {
                (
                    "○",
                    self.t(Key::EmptySearchTitle),
                    self.t(Key::EmptySearchHint),
                )
            } else {
                ("↓", self.t(Key::EmptyTitle), self.t(Key::EmptyHint))
            };
            let (rect, _) = ui.allocate_exact_size(egui::vec2(76.0, 76.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(22), p.accent_soft);
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                icon,
                FontId::new(34.0, egui::FontFamily::Proportional),
                p.accent,
            );
            ui.add_space(14.0);
            ui.label(RichText::new(title).size(18.0).strong().color(p.text));
            ui.add_space(4.0);
            ui.label(RichText::new(hint).size(12.0).color(p.text_dim));
            if !is_trash && !has_search {
                ui.add_space(18.0);
                if primary_button(ui, p, self.t(Key::NewFirstTask), 36.0).clicked() {
                    self.dialog.open = true;
                    self.dialog.focus_url = true;
                    self.dialog.error.clear();
                    if self.dialog.connections.is_empty() {
                        self.dialog.connections =
                            self.facade.get_settings().connections.to_string();
                    }
                }
            }
        });
    }
}

fn charts_width_ok(rect: egui::Rect) -> bool {
    rect.width() >= 48.0 && rect.height() >= 18.0
}
