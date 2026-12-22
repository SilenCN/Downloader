//! 主内容区：M3 Large App Bar 标题区、搜索行与任务列表。

use downloader_core::domain::TaskSnapshot;
use eframe::egui::{self, Align2, Color32, CornerRadius, Sense, Stroke};

use crate::i18n::Key;
use crate::theme::{self, text, Palette};

use super::super::models::Category;
use super::super::DownloaderApp;
use super::widgets::{checkbox, checkbox_touch, filled_button};

impl DownloaderApp {
    pub(crate) fn render_main(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if self
            .settings_dialog
            .as_ref()
            .map(|d| d.open)
            .unwrap_or(false)
        {
            self.render_settings_page(ui, p);
            return;
        }
        self.render_header(ui, p);
        ui.add_space(16.0);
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

    // ============ 速度曲线（侧边栏 / 移动抽屉速度卡共用） ============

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
