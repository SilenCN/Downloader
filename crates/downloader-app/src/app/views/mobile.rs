//! 手机 / 窄窗口紧凑布局：顶栏、分类胶囊、单列内容流、悬浮新建按钮与紧凑状态栏。
//!
//! 当窗口宽度小于 720pt 或高度小于 560pt（手机横屏）时启用，桌面窄窗口同样适用。
//! 触控尺寸统一按 Android 48dp 设计（主要控件 44–48pt）。

use downloader_core::domain::TaskState;
use eframe::egui::{self, Align2, Color32, CornerRadius, Sense, Stroke};

use crate::i18n::Key;
use crate::theme::{self, text, Palette};

use super::super::models::{Category, SettingsDialog};
use super::super::DownloaderApp;
use super::widgets::{filled_button, icon_button_sized, tone_button};

impl DownloaderApp {
    /// 紧凑主界面：固定顶栏 + 自动换行分类胶囊 + 可滚动内容流
    pub(crate) fn render_main_compact(&mut self, ui: &mut egui::Ui, p: &Palette) {
        self.render_mobile_top_bar(ui, p);
        ui.add_space(8.0);
        self.render_category_chips(ui, p);
        ui.add_space(8.0);

        egui::ScrollArea::vertical()
            .id_salt("mobile_main_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let width = ui.available_width();
                self.render_search_box(ui, p, width);
                if !self.selected.is_empty() {
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        self.render_batch_actions(ui, p);
                    });
                }
                ui.add_space(12.0);
                self.render_compact_bento(ui, p);
                ui.add_space(14.0);

                let filtered = self.filtered_tasks();
                if filtered.is_empty() {
                    self.render_empty_state(ui, p);
                } else {
                    if self.category == Category::Trash {
                        if tone_button(
                            ui,
                            p,
                            self.t(Key::EmptyTrash),
                            p.error_container,
                            p.on_error_container,
                            44.0,
                        )
                        .clicked()
                        {
                            let n = self.run_async(self.facade.service().empty_trash());
                            let n = n.unwrap_or(0).to_string();
                            self.set_status(Key::StatusTrashCleared, &[&n]);
                        }
                        ui.add_space(10.0);
                    } else {
                        self.render_select_all_row(ui, p, &filtered);
                        ui.add_space(4.0);
                    }
                    for task in filtered {
                        self.render_task_card(ui, p, &task);
                        ui.add_space(10.0);
                    }
                }
                // 给右下角悬浮按钮和底部状态栏留出空间
                ui.add_space(96.0);
            });
    }

    /// 紧凑顶栏：品牌图标 + 当前分类标题 + 主题 / 设置图标按钮
    fn render_mobile_top_bar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.set_min_height(48.0);
            ui.spacing_mut().item_spacing.x = 8.0;
            self.brand_tile(ui, p, 32.0);
            // 标题区域为右侧按钮预留宽度（窄屏两个 46pt 图标；宽屏另加顶栏「新建」按钮）
            let new_btn_w = if ui.ctx().screen_rect().width() >= 600.0 {
                ui.painter()
                    .layout_no_wrap(
                        self.t(Key::NewTask).to_string(),
                        theme::bold_font(text::LABEL),
                        p.primary,
                    )
                    .size()
                    .x
                    + 44.0
                    + 6.0
            } else {
                0.0
            };
            let title_w = (ui.available_width() - 100.0 - new_btn_w).max(56.0);
            ui.allocate_ui_with_layout(
                egui::vec2(title_w, 48.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.add(
                        egui::Label::new(theme::bold(
                            20.5,
                            self.category_label(self.category),
                            p.on_surface,
                        ))
                        .truncate(),
                    );
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                // 横屏 / 宽屏没有悬浮按钮，改为顶栏主操作按钮
                if ui.ctx().screen_rect().width() >= 600.0 {
                    if filled_button(ui, p, self.t(Key::NewTask), 44.0).clicked() {
                        self.open_new_task_dialog();
                    }
                    ui.add_space(6.0);
                }
                if self
                    .sliders_button(ui, p, 46.0)
                    .on_hover_text(self.t(Key::SettingsTip))
                    .clicked()
                {
                    self.settings_dialog =
                        Some(SettingsDialog::from_settings(&self.facade.get_settings()));
                }
                let theme_glyph = if self.dark_mode { "☀" } else { "◐" };
                if icon_button_sized(ui, p, theme_glyph, p.on_surface_variant, 46.0)
                    .on_hover_text(self.t(Key::ThemeTip))
                    .clicked()
                {
                    self.dark_mode = !self.dark_mode;
                }
            });
        });
    }

    /// 自绘设置图标按钮（三条带滑块的横线，避免使用生硬的几何符号）
    fn sliders_button(&self, ui: &mut egui::Ui, p: &Palette, size: f32) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), Sense::click());
        let hover_t =
            ui.ctx()
                .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.15);
        let press_t = ui.ctx().animate_bool_with_time(
            response.id.with("press"),
            response.is_pointer_button_down_on(),
            0.07,
        );
        let painter = ui.painter();
        if hover_t > 0.01 {
            painter.circle_filled(
                rect.center(),
                size * 0.46,
                theme::with_alpha(p.on_surface, (28.0 * hover_t + 12.0 * press_t) as u8),
            );
        }
        let col = if response.hovered() {
            p.on_surface
        } else {
            p.on_surface_variant
        };
        let c = rect.center();
        let half = 9.0;
        for (dy, knob_x) in [(-6.0_f32, -4.0_f32), (0.0, 4.0), (6.0, -1.0)] {
            let y = c.y + dy;
            painter.line_segment(
                [egui::pos2(c.x - half, y), egui::pos2(c.x + half, y)],
                Stroke::new(1.9_f32, col),
            );
            let knob = egui::pos2(c.x + knob_x, y);
            painter.circle_filled(knob, 2.8, p.surface);
            painter.circle_stroke(knob, 2.6, Stroke::new(1.9_f32, col));
        }
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    /// 分类筛选胶囊：自动换行显示全部 6 个分类，避免横向滚动裁切
    fn render_category_chips(&mut self, ui: &mut egui::Ui, p: &Palette) {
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

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
            for (cat, count) in categories {
                if self.render_category_chip(ui, p, cat, count) {
                    self.category = cat;
                    self.selected.clear();
                }
            }
        });
    }

    /// 自绘分类胶囊：图标 + 名称 + 数量（44pt 触控高度）
    fn render_category_chip(
        &self,
        ui: &mut egui::Ui,
        p: &Palette,
        cat: Category,
        count: usize,
    ) -> bool {
        let selected = self.category == cat;
        let label_font = if selected {
            theme::bold_font(13.0)
        } else {
            theme::font(13.0)
        };
        let white = Color32::WHITE;
        let icon_galley =
            ui.painter()
                .layout_no_wrap(cat.icon().to_string(), theme::font(13.5), white);
        let label_galley =
            ui.painter()
                .layout_no_wrap(self.category_label(cat).to_string(), label_font, white);
        let count_galley =
            ui.painter()
                .layout_no_wrap(count.to_string(), theme::bold_font(11.5), white);
        let h = 44.0;
        let pad = 13.0;
        let gap = 6.0;
        let w = pad
            + icon_galley.size().x
            + gap
            + label_galley.size().x
            + 6.0
            + count_galley.size().x
            + pad;
        let (rect, response) = ui.allocate_exact_size(egui::vec2(w, h), Sense::click());
        let hover_t = ui.ctx().animate_bool_with_time(
            response.id.with("hover"),
            response.hovered() && !selected,
            0.15,
        );
        let press_t = ui.ctx().animate_bool_with_time(
            response.id.with("press"),
            response.is_pointer_button_down_on(),
            0.07,
        );
        let painter = ui.painter();
        let bg = if selected {
            theme::mix(
                p.secondary_container,
                p.on_secondary_container,
                0.05 * press_t,
            )
        } else {
            theme::mix(
                p.surface_container_high,
                p.on_surface,
                0.06 * hover_t + 0.06 * press_t,
            )
        };
        let fg = if selected {
            p.on_secondary_container
        } else {
            p.on_surface_variant
        };
        painter.rect_filled(rect, CornerRadius::same(14), bg);
        let cy = rect.center().y;
        let mut x = rect.left() + pad;
        let icon_y = cy - icon_galley.size().y * 0.5;
        painter.galley(egui::pos2(x, icon_y), icon_galley.clone(), fg);
        x += icon_galley.size().x + gap;
        let label_y = cy - label_galley.size().y * 0.5;
        painter.galley(egui::pos2(x, label_y), label_galley.clone(), fg);
        x += label_galley.size().x + 6.0;
        let count_y = cy - count_galley.size().y * 0.5;
        painter.galley(
            egui::pos2(x, count_y),
            count_galley,
            theme::with_alpha(fg, if selected { 220 } else { 165 }),
        );
        response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    }

    /// 紧凑统计区：全宽速度卡 + 一行三张等宽统计瓦片（不再横向滚动裁切）
    fn render_compact_bento(&self, ui: &mut egui::Ui, p: &Palette) {
        // 手机横屏等矮屏优先展示任务列表，隐藏统计区（分类胶囊里已有数量）
        if ui.ctx().screen_rect().height() < 520.0 {
            return;
        }
        let (total, active, completed, total_bytes, speed) = self.stats();
        // 还没有任何任务时不展示全是 0 的统计区，让空态引导更突出
        if total == 0 && self.search.is_empty() {
            return;
        }
        let w = ui.available_width();
        self.render_compact_speed_card(ui, p, w, 86.0, speed, active, total);
        ui.add_space(8.0);

        let gap = 8.0;
        let tile_w = ((w - gap * 2.0) / 3.0).floor();
        let last_w = (w - tile_w * 2.0 - gap * 2.0).max(tile_w);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            self.render_stat_tile(
                ui,
                p,
                tile_w,
                70.0,
                self.t(Key::StatInProgress),
                &active.to_string(),
                p.secondary_container,
                p.on_secondary_container,
            );
            self.render_stat_tile(
                ui,
                p,
                tile_w,
                70.0,
                self.t(Key::StatCompleted),
                &completed.to_string(),
                p.tertiary_container,
                p.on_tertiary_container,
            );
            self.render_stat_tile(
                ui,
                p,
                last_w,
                70.0,
                self.t(Key::StatDownloaded),
                &theme::format_bytes(total_bytes),
                p.primary_container,
                p.on_primary_container,
            );
        });
    }

    /// 紧凑统计瓦片：标题 + 大号数值（无冗余副标题）
    #[allow(clippy::too_many_arguments)]
    fn render_stat_tile(
        &self,
        ui: &mut egui::Ui,
        p: &Palette,
        w: f32,
        h: f32,
        label: &str,
        value: &str,
        bg: Color32,
        fg: Color32,
    ) {
        let _ = p;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, CornerRadius::same(20), bg);
        let x0 = rect.left() + 12.0;
        let value_size = if w < 100.0 { 18.5 } else { 21.0 };
        painter.text(
            egui::pos2(x0, rect.top() + 10.0),
            Align2::LEFT_TOP,
            theme::truncate_chars(label, 12),
            theme::bold_font(10.5),
            theme::with_alpha(fg, 210),
        );
        painter.text(
            egui::pos2(x0, rect.bottom() - 10.0),
            Align2::LEFT_BOTTOM,
            theme::truncate_chars(value, 8),
            theme::bold_font(value_size),
            fg,
        );
    }

    /// 紧凑速度卡：左侧标题 / 速率 / 副标题，右侧迷你速度曲线
    #[allow(clippy::too_many_arguments)]
    fn render_compact_speed_card(
        &self,
        ui: &mut egui::Ui,
        p: &Palette,
        w: f32,
        h: f32,
        speed: u64,
        active: usize,
        total: usize,
    ) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
        let painter = ui.painter();
        let radius = CornerRadius::same(24);
        painter.rect_filled(rect, radius, p.primary);
        // 装饰圆
        painter.circle_filled(
            egui::pos2(rect.right() - 34.0, rect.top() + 26.0),
            30.0,
            theme::with_alpha(p.on_primary, 14),
        );
        painter.circle_filled(
            egui::pos2(rect.right() - 78.0, rect.bottom() - 16.0),
            9.0,
            theme::with_alpha(p.on_primary, 10),
        );

        let x0 = rect.left() + 18.0;
        painter.text(
            egui::pos2(x0, rect.top() + 11.0),
            Align2::LEFT_TOP,
            self.t(Key::SpeedTitle),
            theme::bold_font(11.5),
            theme::with_alpha(p.on_primary, 210),
        );
        painter.text(
            egui::pos2(x0, rect.top() + 27.0),
            Align2::LEFT_TOP,
            theme::format_speed(speed),
            theme::bold_font(27.0),
            p.on_primary,
        );
        painter.text(
            egui::pos2(x0, rect.bottom() - 10.0),
            Align2::LEFT_BOTTOM,
            self.tf(Key::SpeedSub, &[&active.to_string(), &total.to_string()]),
            theme::font(11.0),
            theme::with_alpha(p.on_primary, 200),
        );

        // 右侧速度曲线（限制在右半区域，避免与速率文字重叠）
        let chart = egui::Rect::from_min_max(
            egui::pos2(rect.left() + w * 0.58, rect.top() + 22.0),
            egui::pos2(rect.right() - 16.0, rect.bottom() - 24.0),
        );
        if chart.width() >= 44.0 && chart.height() >= 16.0 {
            self.paint_speed_chart(ui, chart, p.on_primary);
        }
    }

    /// 右下角悬浮新建按钮（M3 FAB）：弹窗打开时隐藏，避免盖在遮罩之上
    pub(crate) fn render_fab(&mut self, ctx: &egui::Context, p: &Palette) {
        let modal_open = self.dialog.open
            || self
                .settings_dialog
                .as_ref()
                .map(|d| d.open)
                .unwrap_or(false);
        let empty_home = self.category == Category::All
            && self.search.is_empty()
            && self.filtered_tasks().is_empty();
        if modal_open
            || empty_home
            || !self.selected.is_empty()
            || ctx.screen_rect().width() >= 600.0
        {
            return;
        }
        let resp = egui::Area::new(egui::Id::new("new_task_fab"))
            .order(egui::Order::Foreground)
            .anchor(Align2::RIGHT_BOTTOM, [-16.0, -52.0])
            .show(ctx, |ui| {
                let size = 58.0;
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(size, size), Sense::click());
                let pressed = response.is_pointer_button_down_on();
                let press_t =
                    ui.ctx()
                        .animate_bool_with_time(response.id.with("press"), pressed, 0.07);
                let r = egui::Rect::from_center_size(
                    rect.center(),
                    rect.size() * (1.0 - 0.05 * press_t),
                );
                let radius = CornerRadius::same(20);
                let painter = ui.painter();
                // 柔和投影
                painter.rect_filled(
                    r.translate(egui::vec2(0.0, 3.0)),
                    radius,
                    Color32::from_black_alpha(46),
                );
                painter.rect_filled(r, radius, p.primary);
                painter.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    "+",
                    theme::bold_font(30.0),
                    p.on_primary,
                );
                response.on_hover_cursor(egui::CursorIcon::PointingHand)
            })
            .inner;
        if resp.clicked() {
            self.open_new_task_dialog();
        }
    }

    /// 紧凑底部状态栏：状态点 + 当前提示（超长自动省略）
    pub(crate) fn render_compact_status_bar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let status_color = if self.status_is_error {
            p.error
        } else {
            p.success
        };
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (dot_rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
            ui.painter()
                .circle_filled(dot_rect.center(), 4.0, status_color);
            ui.add(
                egui::Label::new(theme::regular(12.0, &self.status, p.on_surface_variant))
                    .truncate(),
            );
        });
    }
}
