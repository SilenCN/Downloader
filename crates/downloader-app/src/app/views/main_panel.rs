//! 主内容区：统计卡片、任务列表、空态提示。

use downloader_core::domain::TaskSnapshot;
use eframe::egui::{self, CornerRadius, FontId, RichText, Sense, Stroke};

use crate::theme::{self, Palette};

use super::super::DownloaderApp;

impl DownloaderApp {
    pub(crate) fn render_main(&mut self, ui: &mut egui::Ui, p: &Palette) {
        // 统计卡片区
        self.render_stats_cards(ui, p);
        ui.add_space(10.0);

        // 任务列表
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let filtered = self.filtered_tasks();
            if filtered.is_empty() {
                self.render_empty_state(ui, p);
                return;
            }

            self.render_select_all_row(ui, p, &filtered);
            ui.add_space(4.0);

            for task in filtered {
                self.render_task_card(ui, p, &task);
                ui.add_space(8.0);
            }
        });
    }

    /// 按当前分类与搜索词筛选任务，按创建时间倒序
    fn filtered_tasks(&self) -> Vec<TaskSnapshot> {
        let mut list: Vec<TaskSnapshot> = self.tasks.values().cloned().collect();
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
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

    fn render_select_all_row(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        filtered: &[TaskSnapshot],
    ) {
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
            ui.label(
                RichText::new(format!("{} 个任务", filtered.len()))
                    .size(11.0)
                    .color(p.text_dim),
            );
        });
    }

    fn render_stats_cards(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let (total, active, completed, total_bytes, speed) = self.stats();
        let cards = [
            ("▤", "总任务", total.to_string(), p.info),
            ("↓", "进行中", active.to_string(), p.accent),
            ("✓", "已完成", completed.to_string(), p.success),
            ("◆", "已下载", theme::format_bytes(total_bytes), p.warning),
            ("▲", "当前速度", theme::format_speed(speed), p.danger),
        ];

        let available = ui.available_width();
        let gap = 10.0_f32;
        let card_w = (available - gap * (cards.len() as f32 - 1.0)) / cards.len() as f32;

        ui.horizontal(|ui| {
            for (icon, title, value, color) in cards {
                self.render_stat_card(ui, p, card_w, icon, title, &value, color);
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn render_stat_card(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        card_w: f32,
        icon: &str,
        title: &str,
        value: &str,
        color: egui::Color32,
    ) {
        let frame = egui::Frame::new()
            .fill(p.panel)
            .corner_radius(CornerRadius::same(10))
            .stroke(Stroke::new(1.0_f32, p.border))
            .inner_margin(egui::Margin::symmetric(14, 10));
        frame.show(ui, |ui| {
            ui.set_width(card_w - 28.0);
            ui.vertical(|ui| {
                ui.set_min_height(62.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(icon).size(16.0));
                    ui.label(RichText::new(title).size(11.0).color(p.text_dim));
                });
                ui.add_space(2.0);
                ui.label(RichText::new(value).size(18.0).strong().color(color));
                // 迷你速度曲线（仅速度卡片）
                if title == "当前速度" {
                    self.draw_sparkline(ui, p);
                }
            });
        });
    }

    fn draw_sparkline(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().min(120.0), 18.0),
            Sense::hover(),
        );
        let painter = ui.painter();
        let max = self.speed_history.iter().cloned().fold(1.0_f64, f64::max);
        let n = self.speed_history.len();
        if n < 2 {
            return;
        }
        let points: Vec<egui::Pos2> = self
            .speed_history
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let x = rect.left() + (i as f32 / (n - 1) as f32) * rect.width();
                let y = rect.bottom() - (v as f32 / max as f32) * rect.height();
                egui::pos2(x, y)
            })
            .collect();
        painter.add(egui::Shape::line(points, Stroke::new(1.5_f32, p.accent)));
    }

    fn render_empty_state(&self, ui: &mut egui::Ui, p: &Palette) {
        let available = ui.available_height();
        ui.vertical_centered(|ui| {
            ui.add_space(available * 0.25);
            let (icon, title, hint) = if self.category == super::super::models::Category::Trash {
                ("×", "回收站是空的", "被删除的任务会暂时保存在这里")
            } else if !self.search.is_empty() {
                ("○", "没有匹配的任务", "试试其他关键词")
            } else {
                (
                    "↓",
                    "暂无下载任务",
                    "点击右上角「新建任务」开始下载，或安装 Chrome 插件自动接管",
                )
            };
            ui.label(RichText::new(icon).size(52.0));
            ui.add_space(10.0);
            ui.label(
                RichText::new(title)
                    .font(FontId::new(17.0, egui::FontFamily::Proportional))
                    .color(p.text),
            );
            ui.add_space(6.0);
            ui.label(RichText::new(hint).size(12.0).color(p.text_dim));
        });
    }
}
