//! 主内容区：M3 Large App Bar 标题区、Expressive 统计卡片、搜索行与任务列表。

use downloader_core::domain::TaskSnapshot;
use eframe::egui::{self, Align2, Color32, CornerRadius, Sense, Stroke};

use crate::i18n::Key;
use crate::theme::{self, shape, text, Palette};

use super::super::models::Category;
use super::super::DownloaderApp;
use super::widgets::{checkbox, checkbox_touch, filled_button};

impl DownloaderApp {
    pub(crate) fn render_main(&mut self, ui: &mut egui::Ui, p: &Palette) {
        self.render_header(ui, p);
        ui.add_space(18.0);
        self.render_bento(ui, p);
        ui.add_space(14.0);
        self.render_search_row(ui, p);
        ui.add_space(6.0);

        egui::ScrollArea::vertical()
            .id_salt("task_list_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let filtered = self.filtered_tasks();
                if filtered.is_empty() {
                    self.render_empty_state(ui, p);
                    return;
                }

                if self.category != Category::Trash {
                    self.render_select_all_row(ui, p, &filtered);
                    ui.add_space(4.0);
                }

                for task in filtered {
                    self.render_task_card(ui, p, &task);
                    ui.add_space(12.0);
                }
            });
    }

    /// 按当前分类与搜索词筛选任务，按创建时间倒序
    pub(super) fn filtered_tasks(&self) -> Vec<TaskSnapshot> {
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

    pub(super) fn render_select_all_row(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        filtered: &[TaskSnapshot],
    ) {
        let compact = self.compact;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let all_selected = self.selected.len() == filtered.len() && !filtered.is_empty();
            let mut check = all_selected;
            let clicked = if compact {
                checkbox_touch(ui, p, &mut check, "").clicked()
            } else {
                checkbox(ui, p, &mut check, "").clicked()
            };
            if clicked {
                if all_selected {
                    self.selected.clear();
                } else {
                    self.selected = filtered.iter().map(|t| t.id.clone()).collect();
                }
            }
            let label = self.tf(Key::SelectAll, &[&filtered.len().to_string()]);
            ui.label(theme::regular(
                if compact {
                    text::BODY
                } else {
                    text::LABEL_MEDIUM
                },
                label,
                p.on_surface_variant,
            ));
        });
    }

    // ============ Expressive 统计区 ============

    fn render_bento(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let (total, active, completed, total_bytes, speed) = self.stats();
        let avail = ui.available_width();
        let gap = 14.0_f32;
        let h = 124.0;

        // 自适应布局：宽屏一行 4 卡；窄屏分两行（速度卡满宽 + 三张统计卡）
        if avail < 760.0 {
            self.render_speed_card(ui, p, avail, h, speed, active, total);
            ui.add_space(12.0);
            let mini_w = ((avail - gap * 2.0) / 3.0).max(80.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                self.render_three_minis(ui, p, mini_w, h, active, completed, total_bytes);
            });
            return;
        }

        let big_w = (avail * 0.34).max(240.0);
        let mini_w = ((avail - big_w - gap * 3.0) / 3.0).max(70.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            self.render_speed_card(ui, p, big_w, h, speed, active, total);
            self.render_three_minis(ui, p, mini_w, h, active, completed, total_bytes);
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn render_three_minis(
        &self,
        ui: &mut egui::Ui,
        p: &Palette,
        w: f32,
        h: f32,
        active: usize,
        completed: usize,
        total_bytes: u64,
    ) {
        self.render_mini_stat(
            ui,
            p,
            w,
            h,
            self.t(Key::StatInProgress),
            &active.to_string(),
            self.t(Key::StatActiveTasks),
            p.secondary_container,
            p.on_secondary_container,
            false,
        );
        self.render_mini_stat(
            ui,
            p,
            w,
            h,
            self.t(Key::StatCompleted),
            &completed.to_string(),
            self.t(Key::StatAllDone),
            p.tertiary_container,
            p.on_tertiary_container,
            false,
        );
        self.render_mini_stat(
            ui,
            p,
            w,
            h,
            self.t(Key::StatDownloaded),
            &theme::format_bytes(total_bytes),
            self.t(Key::StatCumulative),
            p.primary_container,
            p.on_primary_container,
            false,
        );
    }

    /// 卡片通用装饰：右上角大圆形色块 + 左上角小圆点，营造 M3 Expressive 的活泼感
    fn paint_card_decor(painter: &egui::Painter, rect: egui::Rect, fg: Color32) {
        // 全部限制在卡片内部，避免圆形溢出卡片边界
        painter.circle_filled(
            egui::pos2(rect.right() - 38.0, rect.top() + 38.0),
            36.0,
            theme::with_alpha(fg, 14),
        );
        painter.circle_filled(
            egui::pos2(rect.right() - 86.0, rect.bottom() - 24.0),
            11.0,
            theme::with_alpha(fg, 10),
        );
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
        let hover_t =
            ui.ctx()
                .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.16);
        let painter = ui.painter();
        let radius = CornerRadius::same(shape::XL);
        painter.rect_filled(rect, radius, p.primary);
        Self::paint_card_decor(painter, rect, p.on_primary);

        let x0 = rect.left() + 22.0;
        painter.text(
            egui::pos2(x0, rect.top() + 18.0),
            Align2::LEFT_TOP,
            self.t(Key::SpeedTitle),
            theme::bold_font(text::LABEL_MEDIUM),
            theme::with_alpha(p.on_primary, 210),
        );
        painter.text(
            egui::pos2(x0, rect.top() + 38.0),
            Align2::LEFT_TOP,
            theme::format_speed(speed),
            theme::bold_font(text::DISPLAY),
            p.on_primary,
        );
        let sub_text = self.tf(Key::SpeedSub, &[&active.to_string(), &total.to_string()]);
        let sub_galley = painter.layout_no_wrap(
            sub_text.clone(),
            theme::font(text::LABEL_SMALL),
            theme::with_alpha(p.on_primary, 200),
        );
        let sub_w = sub_galley.size().x;
        painter.galley(
            egui::pos2(x0, rect.bottom() - 18.0 - sub_galley.size().y),
            sub_galley,
            theme::with_alpha(p.on_primary, 200),
        );

        // 右侧速度曲线：避开副标题文字，避免长语言文案与曲线重叠
        let chart_left = (rect.left() + w * 0.52).max(x0 + sub_w + 14.0);
        let chart = egui::Rect::from_min_max(
            egui::pos2(chart_left, rect.top() + 32.0),
            egui::pos2(rect.right() - 20.0, rect.bottom() - 36.0),
        );
        if charts_width_ok(chart) {
            self.paint_speed_chart(ui, chart, p.on_primary);
        }

        if hover_t > 0.01 {
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(
                    1.5_f32,
                    theme::with_alpha(p.on_primary, (90.0 * hover_t) as u8),
                ),
                egui::StrokeKind::Inside,
            );
        }
    }

    pub(super) fn paint_speed_chart(&self, ui: &egui::Ui, rect: egui::Rect, color: Color32) {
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

        // 面积填充：顶部半透明到底部透明
        let mut mesh = egui::Mesh::default();
        let top_color = theme::with_alpha(color, 70);
        let bottom_color = theme::with_alpha(color, 0);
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
            Stroke::new(2.5_f32, color),
        ));
        if let Some(last) = points.last() {
            painter.circle_filled(*last, 5.0, theme::with_alpha(color, 70));
            painter.circle_filled(*last, 2.6, color);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_mini_stat(
        &self,
        ui: &mut egui::Ui,
        p: &Palette,
        w: f32,
        h: f32,
        title: &str,
        value: &str,
        sub: &str,
        bg: Color32,
        fg: Color32,
        compact: bool,
    ) {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
        let hover_t =
            ui.ctx()
                .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.16);
        let painter = ui.painter();
        let radius = CornerRadius::same(shape::XL);
        painter.rect_filled(rect, radius, bg);
        Self::paint_card_decor(painter, rect, fg);

        let x0 = rect.left() + if compact { 14.0 } else { 20.0 };
        if compact {
            painter.text(
                egui::pos2(x0, rect.top() + 14.0),
                Align2::LEFT_TOP,
                theme::truncate_chars(title, 18),
                theme::bold_font(text::LABEL_SMALL),
                theme::with_alpha(fg, 210),
            );
            painter.text(
                egui::pos2(x0, rect.top() + 32.0),
                Align2::LEFT_TOP,
                theme::truncate_chars(value, 9),
                theme::bold_font(24.0),
                fg,
            );
            painter.text(
                egui::pos2(x0, rect.bottom() - 12.0),
                Align2::LEFT_BOTTOM,
                theme::truncate_chars(sub, 18),
                theme::font(10.5),
                theme::with_alpha(fg, 190),
            );
        } else {
            painter.text(
                egui::pos2(x0, rect.top() + 20.0),
                Align2::LEFT_TOP,
                title,
                theme::bold_font(text::LABEL_MEDIUM),
                theme::with_alpha(fg, 210),
            );
            painter.text(
                egui::pos2(x0, rect.top() + 42.0),
                Align2::LEFT_TOP,
                theme::truncate_chars(value, 10),
                theme::bold_font(28.0),
                fg,
            );
            painter.text(
                egui::pos2(x0, rect.bottom() - 18.0),
                Align2::LEFT_BOTTOM,
                sub,
                theme::font(text::LABEL_SMALL),
                theme::with_alpha(fg, 190),
            );
        }
        if hover_t > 0.01 {
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(1.5_f32, theme::with_alpha(fg, (80.0 * hover_t) as u8)),
                egui::StrokeKind::Inside,
            );
        }
        let _ = p;
    }

    // ============ 空态 ============

    pub(super) fn render_empty_state(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let compact = self.compact;
        let available = ui.available_height();
        let is_trash = self.category == Category::Trash;
        let has_search = !self.search.is_empty();
        let (icon, title, hint, show_cta): (&str, String, String, bool) = if is_trash {
            (
                "×",
                self.t(Key::EmptyTrashTitle).to_string(),
                self.t(Key::EmptyTrashHint).to_string(),
                false,
            )
        } else if has_search {
            (
                "○",
                self.t(Key::EmptySearchTitle).to_string(),
                self.t(Key::EmptySearchHint).to_string(),
                false,
            )
        } else if self.category == Category::All {
            (
                "↓",
                self.t(Key::EmptyTitle).to_string(),
                self.t(Key::EmptyHint).to_string(),
                true,
            )
        } else {
            (
                self.category.icon(),
                self.category_label(self.category).to_string(),
                self.category_subtitle(),
                false,
            )
        };
        ui.vertical_centered(|ui| {
            ui.add_space(if compact {
                (available * 0.16).max(20.0)
            } else {
                (available * 0.14).max(20.0)
            });
            // Expressive 图形：大色调方块 + 两个漂浮圆点
            let size = if compact { 84.0 } else { 104.0 };
            let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
            let painter = ui.painter();
            let radius = CornerRadius::same(if compact { 28 } else { 34 });
            painter.circle_filled(
                egui::pos2(rect.right() - 6.0, rect.top() + 10.0),
                if compact { 16.0 } else { 20.0 },
                p.tertiary_container,
            );
            painter.circle_filled(
                egui::pos2(rect.left() + 2.0, rect.bottom() - 12.0),
                if compact { 10.0 } else { 12.0 },
                p.secondary_container,
            );
            painter.rect_filled(rect, radius, p.primary_container);
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                icon,
                theme::bold_font(if compact { 32.0 } else { 40.0 }),
                p.on_primary_container,
            );
            ui.add_space(if compact { 14.0 } else { 18.0 });
            ui.label(theme::bold(
                if compact { 20.0 } else { text::TITLE_LARGE },
                title,
                p.on_surface,
            ));
            ui.add_space(4.0);
            if compact {
                let w = (ui.available_width() - 48.0).max(180.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(w, 0.0),
                    egui::Layout::top_down(egui::Align::Center),
                    |ui| {
                        ui.add(
                            egui::Label::new(theme::regular(
                                text::BODY,
                                hint,
                                p.on_surface_variant,
                            ))
                            .wrap(),
                        );
                    },
                );
            } else {
                ui.label(theme::regular(text::BODY, hint, p.on_surface_variant));
            }
            if show_cta {
                ui.add_space(if compact { 16.0 } else { 20.0 });
                if filled_button(
                    ui,
                    p,
                    self.t(Key::NewFirstTask),
                    if compact { 48.0 } else { 44.0 },
                )
                .clicked()
                {
                    self.open_new_task_dialog();
                }
            }
        });
    }
}

fn charts_width_ok(rect: egui::Rect) -> bool {
    rect.width() >= 48.0 && rect.height() >= 18.0
}
