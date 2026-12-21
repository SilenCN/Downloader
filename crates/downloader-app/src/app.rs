//! 应用主体：egui App 实现，负责 UI 渲染与用户交互。
//!
//! UI 不持有业务逻辑，只通过 AppFacade 调用用例、通过事件通道更新状态。
//! 布局：左侧分类导航 + 顶部工具栏 + 统计区 + 任务列表 + 底部状态栏。

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use chrono::{DateTime, Local, TimeZone, Utc};
use downloader_core::application::{AppSettings, AppEvent};
use downloader_core::domain::{TaskSnapshot, TaskState};
use downloader_core::AppFacade;
use eframe::egui::{self, Align2, CornerRadius, FontId, RichText, Sense, Stroke};

use crate::bridge::UiEvent;
use crate::theme::{self, Palette};

/// 本地 HTTP 服务端口（Chrome 扩展连接此端口）
pub const SERVER_PORT: u16 = 16888;

/// 侧边栏分类
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Category {
    All,
    Downloading,
    Completed,
    Paused,
    Failed,
    Trash,
}

impl Category {
    fn label(self) -> &'static str {
        match self {
            Category::All => "全部任务",
            Category::Downloading => "下载中",
            Category::Completed => "已完成",
            Category::Paused => "已暂停",
            Category::Failed => "失败 / 取消",
            Category::Trash => "回收站",
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Category::All => "▤",
            Category::Downloading => "↓",
            Category::Completed => "✓",
            Category::Paused => "‖",
            Category::Failed => "!",
            Category::Trash => "×",
        }
    }
    fn matches(self, t: &TaskSnapshot) -> bool {
        match self {
            Category::All => !t.in_trash,
            Category::Downloading => !t.in_trash && matches!(t.state, TaskState::Downloading | TaskState::Queued | TaskState::Scheduled),
            Category::Completed => !t.in_trash && t.state == TaskState::Completed,
            Category::Paused => !t.in_trash && t.state == TaskState::Paused,
            Category::Failed => !t.in_trash && matches!(t.state, TaskState::Failed | TaskState::Cancelled),
            Category::Trash => t.in_trash,
        }
    }
}

/// 新建任务弹窗状态
#[derive(Default)]
struct NewTaskDialog {
    open: bool,
    url: String,
    file_name: String,
    connections: String,
    schedule_enabled: bool,
    schedule_date: String, // YYYY-MM-DD
    schedule_time: String, // HH:MM
    error: String,
}

/// 设置面板状态（数值字段用字符串缓存，避免 TextEdit 借用临时值）
struct SettingsDialog {
    open: bool,
    draft: AppSettings,
    connections: String,
    max_tasks: String,
    max_retries: String,
    retry_delay: String,
    limit_kb: String,
    error: String,
}

impl SettingsDialog {
    fn from_settings(s: &AppSettings) -> Self {
        Self {
            open: true,
            draft: s.clone(),
            connections: s.connections.to_string(),
            max_tasks: s.max_concurrent_tasks.to_string(),
            max_retries: s.max_retries.to_string(),
            retry_delay: s.retry_delay_secs.to_string(),
            limit_kb: (s.speed_limit_bps / 1024).to_string(),
            error: String::new(),
        }
    }

    /// 把字符串缓存同步回 draft
    fn sync(&mut self) {
        self.draft.connections = self.connections.parse().unwrap_or(8);
        self.draft.max_concurrent_tasks = self.max_tasks.parse().unwrap_or(4);
        self.draft.max_retries = self.max_retries.parse().unwrap_or(0);
        self.draft.retry_delay_secs = self.retry_delay.parse().unwrap_or(2);
        self.draft.speed_limit_bps = self.limit_kb.parse::<u64>().unwrap_or(0) * 1024;
    }
}

/// 下载管理器应用
pub struct DownloaderApp {
    facade: Arc<AppFacade>,
    rx: std::sync::mpsc::Receiver<UiEvent>,
    runtime: tokio::runtime::Handle,
    /// 任务快照表（由事件驱动更新）
    tasks: HashMap<String, TaskSnapshot>,
    /// 速度历史（用于绘制曲线），最多 60 个点
    speed_history: Vec<f64>,
    last_speed_sample: std::time::Instant,
    /// 当前累计下载量（用于统计）
    total_downloaded: u64,
    dark_mode: bool,
    category: Category,
    search: String,
    /// 批量选中的任务
    selected: HashSet<String>,
    dialog: NewTaskDialog,
    settings_dialog: Option<SettingsDialog>,
    status: String,
    server_status: String,
    /// 侧边栏是否折叠
    sidebar_collapsed: bool,
}

impl DownloaderApp {
    pub fn new(
        facade: Arc<AppFacade>,
        rx: std::sync::mpsc::Receiver<UiEvent>,
        runtime: tokio::runtime::Handle,
        dark_mode: bool,
    ) -> Self {
        // 同时载入回收站任务，保证「回收站」分类可见
        let mut all_tasks = facade.service().list_tasks();
        all_tasks.extend(facade.service().list_trash());
        let tasks: HashMap<String, TaskSnapshot> = all_tasks
            .into_iter()
            .map(|t| (t.id.clone(), t))
            .collect();
        let total_downloaded = tasks
            .values()
            .filter(|t| !t.in_trash && t.state == TaskState::Completed)
            .map(|t| t.downloaded)
            .sum();

        Self {
            facade,
            rx,
            runtime,
            tasks,
            speed_history: vec![0.0; 60],
            last_speed_sample: std::time::Instant::now(),
            total_downloaded,
            dark_mode,
            category: Category::All,
            search: String::new(),
            selected: HashSet::new(),
            dialog: NewTaskDialog::default(),
            settings_dialog: None,
            status: "就绪".to_string(),
            server_status: format!("Chrome 接管 · 127.0.0.1:{}", SERVER_PORT),
            sidebar_collapsed: false,
        }
    }

    fn run_async<F, T>(&self, future: F) -> T
    where
        F: std::future::Future<Output = T>,
    {
        self.runtime.block_on(future)
    }

    // ===== 用例调用 =====

    fn submit_new_task(&mut self) {
        let url = self.dialog.url.trim().to_string();
        if url.is_empty() {
            self.dialog.error = "请输入下载链接".to_string();
            return;
        }
        if !url.starts_with("http://") && !url.starts_with("https://") {
            self.dialog.error = "链接必须以 http:// 或 https:// 开头".to_string();
            return;
        }

        // 解析连接数
        let connections = self.dialog.connections.trim().parse::<usize>().ok();
        if self.dialog.connections.trim().is_empty() == false && connections.is_none() {
            self.dialog.error = "连接数必须是数字（1~32）".to_string();
            return;
        }

        // 解析定时
        let scheduled_at = if self.dialog.schedule_enabled {
            match parse_schedule(&self.dialog.schedule_date, &self.dialog.schedule_time) {
                Ok(dt) => Some(dt),
                Err(e) => {
                    self.dialog.error = e;
                    return;
                }
            }
        } else {
            None
        };

        let file_name = self.dialog.file_name.trim().to_string();
        let name_opt = if file_name.is_empty() { None } else { Some(file_name) };
        let service = self.facade.service();
        let result = self.run_async(service.add_task_with_options(
            url, name_opt, scheduled_at, connections,
        ));

        match result {
            Ok(_) => {
                self.dialog.open = false;
                self.dialog.url.clear();
                self.dialog.file_name.clear();
                self.dialog.connections.clear();
                self.dialog.schedule_enabled = false;
                self.dialog.error.clear();
                self.status = if scheduled_at.is_some() { "定时任务已创建" } else { "任务已创建，开始下载" }.to_string();
            }
            Err(err) => {
                self.dialog.error = err.to_string();
            }
        }
    }

    fn pause(&mut self, id: &str) {
        match self.facade.service().pause_task(&id.to_string()) {
            Ok(_) => self.status = "已暂停".to_string(),
            Err(e) => self.status = format!("暂停失败: {}", e),
        }
    }

    fn resume(&mut self, id: &str) {
        match self.facade.service().resume_task(&id.to_string()) {
            Ok(_) => self.status = "已继续".to_string(),
            Err(e) => self.status = format!("继续失败: {}", e),
        }
    }

    fn cancel(&mut self, id: &str) {
        let service = self.facade.service();
        let id = id.to_string();
        match self.run_async(service.cancel_task(&id)) {
            Ok(_) => self.status = "已取消".to_string(),
            Err(e) => self.status = format!("取消失败: {}", e),
        }
    }

    fn trash(&mut self, id: &str) {
        let service = self.facade.service();
        let id = id.to_string();
        match self.run_async(service.move_to_trash(&id)) {
            Ok(_) => self.status = "已移入回收站".to_string(),
            Err(e) => self.status = format!("操作失败: {}", e),
        }
        self.selected.remove(&id);
    }

    fn restore(&mut self, id: &str) {
        let service = self.facade.service();
        match service.restore_from_trash(&id.to_string()) {
            Ok(_) => self.status = "已恢复到全部任务".to_string(),
            Err(e) => self.status = format!("恢复失败: {}", e),
        }
    }

    fn delete_permanent(&mut self, id: &str) {
        let service = self.facade.service();
        let id = id.to_string();
        match self.run_async(service.remove_task(&id)) {
            Ok(_) => self.status = "已永久删除".to_string(),
            Err(e) => self.status = format!("删除失败: {}", e),
        }
        self.selected.remove(&id);
    }

    fn open_folder(&mut self, path: &str) {
        let folder = std::path::Path::new(path)
            .parent()
            .unwrap_or_else(|| std::path::Path::new(path));
        if let Err(e) = opener::open(folder) {
            self.status = format!("打开文件夹失败: {}", e);
        }
    }

    fn apply_settings(&mut self) {
        if let Some(dialog) = &mut self.settings_dialog {
            dialog.sync();
            match self.facade.update_settings(dialog.draft.clone()) {
                Ok(_) => {
                    self.status = "设置已保存并生效".to_string();
                    let mut d = self.settings_dialog.take().unwrap();
                    d.open = false;
                    self.settings_dialog = Some(d);
                }
                Err(e) => {
                    if let Some(d) = &mut self.settings_dialog {
                        d.error = e.to_string();
                    }
                }
            }
        }
    }

    // ===== 事件处理 =====

    fn drain_events(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                UiEvent::Snapshot(snapshot) => {
                    self.tasks.insert(snapshot.id.clone(), snapshot);
                }
                UiEvent::App(AppEvent::TaskRemoved { id }) => {
                    self.tasks.remove(&id);
                    self.selected.remove(&id);
                }
                UiEvent::App(_) => {}
            }
        }
        // 定时处理到点任务
        let n = self.run_async(self.facade.process_scheduled());
        if n > 0 {
            self.status = format!("已启动 {} 个定时任务", n);
        }
    }

    /// 采样总速度（每 500ms）
    fn sample_speed(&mut self) {
        if self.last_speed_sample.elapsed().as_millis() >= 500 {
            let speed: u64 = self.tasks.values()
                .filter(|t| t.state == TaskState::Downloading)
                .map(|t| t.speed_bps)
                .sum();
            self.speed_history.remove(0);
            self.speed_history.push(speed as f64);
            self.last_speed_sample = std::time::Instant::now();
        }
    }

    /// 统计：(总数, 进行中, 已完成, 总下载量, 当前速度)
    fn stats(&self) -> (usize, usize, usize, u64, u64) {
        let mut total = 0usize;
        let mut active = 0;
        let mut completed = 0;
        let mut total_bytes = 0u64;
        let mut speed = 0u64;
        for t in self.tasks.values() {
            if t.in_trash { continue; }
            total += 1;
            match t.state {
                TaskState::Downloading | TaskState::Queued | TaskState::Scheduled => active += 1,
                TaskState::Completed => {
                    completed += 1;
                    total_bytes += t.downloaded;
                }
                _ => {}
            }
            if t.state == TaskState::Downloading {
                speed += t.speed_bps;
            }
        }
        (total, active, completed, total_bytes.max(self.total_downloaded), speed)
    }
}

// ============ egui App 实现 ============

impl eframe::App for DownloaderApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_events();
        self.sample_speed();
        let palette = if self.dark_mode { Palette::dark() } else { Palette::light() };
        theme::configure_style(ctx, &palette, self.dark_mode);

        ctx.request_repaint_after(std::time::Duration::from_millis(250));

        // 左侧导航栏
        egui::SidePanel::left("sidebar")
            .exact_width(if self.sidebar_collapsed { 52.0 } else { 190.0 })
            .frame(egui::Frame::new().fill(palette.sidebar).stroke(Stroke::new(1.0_f32, palette.border)))
            .show(ctx, |ui| self.render_sidebar(ui, &palette));

        // 顶部工具栏
        egui::TopBottomPanel::top("topbar")
            .exact_height(58.0)
            .frame(egui::Frame::new().fill(palette.bg).inner_margin(egui::Margin::symmetric(16, 8)))
            .show(ctx, |ui| self.render_toolbar(ui, &palette));

        // 底部状态栏
        egui::TopBottomPanel::bottom("bottom")
            .exact_height(28.0)
            .frame(egui::Frame::new().fill(palette.sidebar).stroke(Stroke::new(1.0_f32, palette.border)))
            .show(ctx, |ui| self.render_status_bar(ui, &palette));

        // 主内容区
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(palette.bg))
            .show(ctx, |ui| self.render_main(ui, &palette));

        self.render_new_task_dialog(ctx, &palette);
        self.render_settings_dialog(ctx, &palette);
    }
}

// ============ 渲染函数 ============

impl DownloaderApp {
    fn render_sidebar(&mut self, ui: &mut egui::Ui, p: &Palette) {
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

        // 分类计数
        let (total, active, completed, _, _) = self.stats();
        let trash_count = self.tasks.values().filter(|t| t.in_trash).count();
        let paused_count = self.tasks.values().filter(|t| !t.in_trash && t.state == TaskState::Paused).count();
        let failed_count = self.tasks.values().filter(|t| !t.in_trash && matches!(t.state, TaskState::Failed | TaskState::Cancelled)).count();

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
            let btn = egui::Button::new(
                RichText::new(label).size(12.5).color(if selected {
                    if self.dark_mode { egui::Color32::WHITE } else { p.accent }
                } else { p.text })
            )
            .fill(if selected { p.accent_soft } else { egui::Color32::TRANSPARENT })
            .corner_radius(CornerRadius::same(8));
            let resp = ui.add(btn);
            if resp.clicked() {
                self.category = cat;
                self.selected.clear();
            }
            ui.add_space(3.0);
        }

        // 底部版本信息
        ui.add_space(ui.available_height().max(0.0));
        if !self.sidebar_collapsed {
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(RichText::new("v0.2.0").size(10.0).color(p.text_faint));
            });
        }
    }


    fn render_toolbar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            // 左侧：搜索框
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

            // 批量操作（有选中时才显示）
            if !self.selected.is_empty() {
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

            // 右侧按钮组：用右对齐布局，避免溢出
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let new_btn = egui::Button::new(RichText::new("＋ 新建任务").strong().color(egui::Color32::WHITE))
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
                    self.settings_dialog = Some(SettingsDialog::from_settings(&self.facade.get_settings()));
                }
                if self.category == Category::Trash {
                    if self.small_button(ui, p, "清空回收站", p.danger).clicked() {
                        let n = self.run_async(self.facade.service().empty_trash());
                        self.status = format!("已清空 {} 个任务", n.unwrap_or(0));
                    }
                }
            });
        });
    }

    fn render_status_bar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let (total, active, completed, _, _) = self.stats();
        ui.horizontal(|ui| {
            ui.label(RichText::new(&self.status).size(10.5).color(p.text_dim));
            ui.add_space(8.0);
            ui.label(RichText::new(format!("│ 任务 {} · 进行中 {} · 已完成 {}", total, active, completed)).size(10.5).color(p.text_dim));
            ui.add_space(8.0);
            ui.label(RichText::new("│").size(10.5).color(p.text_dim));
            ui.label(RichText::new(&self.server_status).size(10.5).color(p.success));
        });
    }

    fn render_main(&mut self, ui: &mut egui::Ui, p: &Palette) {
        // 统计卡片区
        self.render_stats_cards(ui, p);
        ui.add_space(10.0);

        // 任务列表
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let mut list: Vec<TaskSnapshot> = self.tasks.values().cloned().collect();
            list.sort_by(|a, b| b.created_at.cmp(&a.created_at));

            let query = self.search.trim().to_lowercase();
            let filtered: Vec<TaskSnapshot> = list.into_iter()
                .filter(|t| self.category.matches(t))
                .filter(|t| query.is_empty() || t.file_name.to_lowercase().contains(&query) || t.url.to_lowercase().contains(&query))
                .collect();

            if filtered.is_empty() {
                self.render_empty_state(ui, p);
                return;
            }

            // 全选行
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
                ui.label(RichText::new(format!("{} 个任务", filtered.len())).size(11.0).color(p.text_dim));
            });
            ui.add_space(4.0);

            for task in filtered {
                self.render_task_card(ui, p, &task);
                ui.add_space(8.0);
            }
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
        });
    }

    fn draw_sparkline(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().min(120.0), 18.0), Sense::hover());
        let painter = ui.painter();
        let max = self.speed_history.iter().cloned().fold(1.0_f64, f64::max);
        let n = self.speed_history.len();
        if n < 2 { return; }
        let points: Vec<egui::Pos2> = self.speed_history.iter().enumerate().map(|(i, &v)| {
            let x = rect.left() + (i as f32 / (n - 1) as f32) * rect.width();
            let y = rect.bottom() - (v as f32 / max as f32) * rect.height();
            egui::pos2(x, y)
        }).collect();
        painter.add(egui::Shape::line(points, Stroke::new(1.5_f32, p.accent)));
    }

    fn render_empty_state(&self, ui: &mut egui::Ui, p: &Palette) {
        let available = ui.available_height();
        ui.vertical_centered(|ui| {
            ui.add_space(available * 0.25);
            let (icon, title, hint) = if self.category == Category::Trash {
                ("×", "回收站是空的", "被删除的任务会暂时保存在这里")
            } else if !self.search.is_empty() {
                ("○", "没有匹配的任务", "试试其他关键词")
            } else {
                ("↓", "暂无下载任务", "点击右上角「新建任务」开始下载，或安装 Chrome 插件自动接管")
            };
            ui.label(RichText::new(icon).size(52.0));
            ui.add_space(10.0);
            ui.label(RichText::new(title).font(FontId::new(17.0, egui::FontFamily::Proportional)).color(p.text));
            ui.add_space(6.0);
            ui.label(RichText::new(hint).size(12.0).color(p.text_dim));
        });
    }
}

// ============ 任务卡片 ============

impl DownloaderApp {
    fn render_task_card(&mut self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        let frame = theme::card_frame(p);
        frame.show(ui, |ui| {
            // 第一行：选择框 + 图标 + 文件名 + 状态徽章
            ui.horizontal(|ui| {
                let mut check = self.selected.contains(&task.id);
                if ui.checkbox(&mut check, "").clicked() {
                    if check { self.selected.insert(task.id.clone()); }
                    else { self.selected.remove(&task.id); }
                }
                ui.add_space(2.0);
                ui.label(RichText::new(theme::file_icon(&task.file_name))
                    .size(22.0).color(theme::file_icon_color(&task.file_name, p)));
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(&task.file_name).strong().size(13.5).color(p.text));
                    ui.label(RichText::new(&task.url).size(10.0).color(p.text_faint));
                });

                ui.add_space(ui.available_width() - 90.0);
                self.render_status_badge(ui, p, task);
            });

            ui.add_space(7.0);

            // 进度条
            draw_progress_bar(ui, task.progress as f32, p, task.state);

            ui.add_space(5.0);

            // 第二行：大小 / 速度 / ETA / 连接数 / 重试
            ui.horizontal(|ui| {
                let downloaded = theme::format_bytes(task.downloaded);
                let total = task.total_size.map(theme::format_bytes).unwrap_or_else(|| "未知".to_string());
                let pct = (task.progress * 100.0) as u32;
                ui.label(RichText::new(format!("{} / {}  ({}%)", downloaded, total, pct)).size(11.0).color(p.text_dim));
                ui.add_space(10.0);

                match task.state {
                    TaskState::Downloading => {
                        let speed = task.speed_bps;
                        ui.label(RichText::new(theme::format_speed(speed)).size(11.0).color(p.accent).strong());
                        if let Some(total_bytes) = task.total_size {
                            let remaining = total_bytes.saturating_sub(task.downloaded);
                            ui.label(RichText::new(format!("· 剩余 {}", theme::format_eta(remaining, speed))).size(11.0).color(p.text_dim));
                        }
                        ui.add_space(6.0);
                        ui.label(RichText::new(format!("· {} 连接", task.connections)).size(10.0).color(p.text_faint));
                        if task.retry_count > 0 {
                            ui.label(RichText::new(format!("· 重试 {}", task.retry_count)).size(10.0).color(p.warning));
                        }
                    }
                    TaskState::Scheduled => {
                        if let Some(at) = task.scheduled_at {
                            let local: DateTime<Local> = at.with_timezone(&Local);
                            ui.label(RichText::new(format!("· 计划于 {}", local.format("%m-%d %H:%M"))).size(11.0).color(p.warning));
                        }
                    }
                    _ => {
                        if let Some(err) = &task.error {
                            ui.label(RichText::new(format!("· {}", err)).size(10.5).color(p.danger));
                        }
                    }
                }
            });

            ui.add_space(7.0);

            // 第三行：操作按钮
            ui.horizontal(|ui| {
                let id = task.id.clone();
                // 回收站中的任务只保留「恢复 / 删除」，不显示下载操作
                match task.state {
                    _ if task.in_trash => {}
                    TaskState::Downloading | TaskState::Queued | TaskState::Scheduled => {
                        if task.state == TaskState::Scheduled {
                            if self.small_button(ui, p, "▶ 立即开始", p.success).clicked() {
                                self.resume(&id);
                            }
                        } else {
                            if self.small_button(ui, p, "‖ 暂停", p.warning).clicked() {
                                self.pause(&id);
                            }
                        }
                        if self.small_button(ui, p, "× 取消", p.danger).clicked() {
                            self.cancel(&id);
                        }
                    }
                    TaskState::Paused => {
                        if self.small_button(ui, p, "▶ 继续", p.success).clicked() {
                            self.resume(&id);
                        }
                        if self.small_button(ui, p, "× 取消", p.danger).clicked() {
                            self.cancel(&id);
                        }
                    }
                    TaskState::Completed => {
                        if self.small_button(ui, p, "▤ 打开文件夹", p.accent).clicked() {
                            self.open_folder(&task.save_path);
                        }
                    }
                    TaskState::Failed | TaskState::Cancelled => {
                        if self.small_button(ui, p, "▶ 断点续传", p.accent)
                            .on_hover_text("从上次中断的位置继续下载").clicked()
                        {
                            self.resume(&id);
                        }
                    }
                }

                // 右侧操作按钮：右对齐布局，避免按钮溢出卡片
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if task.in_trash {
                        if self.small_button(ui, p, "× 删除", p.danger).clicked() {
                            self.delete_permanent(&id);
                        }
                        if self.small_button(ui, p, "▶ 恢复", p.success).clicked() {
                            self.restore(&id);
                        }
                    } else if self.small_button(ui, p, "×", p.text_dim).on_hover_text("移入回收站").clicked() {
                        self.trash(&id);
                    }
                });
            });
        });
    }

    fn small_button<'a>(&self, ui: &'a mut egui::Ui, p: &Palette, text: &str, color: egui::Color32) -> egui::Response {
        let btn = egui::Button::new(RichText::new(text).size(11.0).color(color))
            .fill(p.panel_alt)
            .corner_radius(CornerRadius::same(6));
        ui.add(btn)
    }

    fn render_status_badge(&self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        let text = task.state.label();
        let color = p.state_color(task.state);
        let (w, h) = (72.0, 22.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(11), color.gamma_multiply(0.18));
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            FontId::new(10.5, egui::FontFamily::Proportional),
            color,
        );
    }
}

/// 自绘圆角进度条
fn draw_progress_bar(ui: &mut egui::Ui, progress: f32, p: &Palette, state: TaskState) {
    let height = 7.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(4), p.progress_track);

    let progress = progress.clamp(0.0, 1.0);
    let fill_width = rect.width() * progress;
    if fill_width > 0.0 {
        let fill_rect = egui::Rect::from_min_size(rect.min, egui::vec2(fill_width, rect.height()));
        let color = p.state_color(state);
        painter.rect_filled(fill_rect, CornerRadius::same(4), color);
    }
}

/// 解析定时日期时间
fn parse_schedule(date: &str, time: &str) -> Result<DateTime<Utc>, String> {
    if date.trim().is_empty() || time.trim().is_empty() {
        return Err("请填写定时日期和时间".to_string());
    }
    let datetime_str = format!("{}T{}:00", date.trim(), time.trim());
    let local = chrono::NaiveDateTime::parse_from_str(&datetime_str, "%Y-%m-%dT%H:%M:%S")
        .map_err(|_| "日期时间格式应为 YYYY-MM-DD 和 HH:MM".to_string())?;
    let local_dt = Local.from_local_datetime(&local).single()
        .ok_or_else(|| "无效的本地时间".to_string())?;
    if local_dt <= Local::now() {
        return Err("定时时间必须晚于当前时间".to_string());
    }
    Ok(local_dt.with_timezone(&Utc))
}

// ============ 弹窗 ============

impl DownloaderApp {
    fn render_new_task_dialog(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.dialog.open { return; }
        let mut open = self.dialog.open;
        egui::Window::new("新建下载任务")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(480.0)
            .frame(theme::panel_frame(p))
            .open(&mut open)
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label(RichText::new("下载链接").size(12.0).color(p.text_dim));
                let url_response = ui.add(
                    egui::TextEdit::singleline(&mut self.dialog.url)
                        .hint_text("https://example.com/file.zip")
                        .desired_width(f32::INFINITY)
                        .font(FontId::new(13.5, egui::FontFamily::Proportional)),
                );
                url_response.request_focus();
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new("文件名（可选）").size(11.5).color(p.text_dim));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.dialog.file_name)
                                .hint_text("留空自动识别")
                                .desired_width(220.0),
                        );
                    });
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("连接数").size(11.5).color(p.text_dim));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.dialog.connections)
                                .hint_text("默认 8")
                                .desired_width(80.0),
                        );
                    });
                });
                ui.add_space(8.0);

                // 定时下载
                ui.checkbox(&mut self.dialog.schedule_enabled, RichText::new("◆ 定时下载").size(12.0));
                if self.dialog.schedule_enabled {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("日期").size(11.0).color(p.text_dim));
                        ui.add(egui::TextEdit::singleline(&mut self.dialog.schedule_date)
                            .hint_text("2026-12-25").desired_width(120.0));
                        ui.label(RichText::new("时间").size(11.0).color(p.text_dim));
                        ui.add(egui::TextEdit::singleline(&mut self.dialog.schedule_time)
                            .hint_text("09:30").desired_width(70.0));
                    });
                }
                ui.add_space(4.0);

                if !self.dialog.error.is_empty() {
                    ui.label(RichText::new(&self.dialog.error).size(11.0).color(p.danger));
                    ui.add_space(2.0);
                }

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(ui.available_width() - 190.0);
                    if ui.button("取消").clicked() {
                        self.dialog.open = false;
                        self.dialog.error.clear();
                    }
                    let ok = egui::Button::new(RichText::new("开始下载").color(egui::Color32::WHITE).strong())
                        .fill(p.accent).corner_radius(CornerRadius::same(8));
                    if ui.add(ok).clicked() {
                        self.submit_new_task();
                    }
                });
            });
        self.dialog.open = open;
    }

    fn render_settings_dialog(&mut self, ctx: &egui::Context, p: &Palette) {
        // 提取到局部变量，避免闭包借用 self 的同时调用 &mut self 方法
        if self.settings_dialog.as_ref().map(|d| !d.open).unwrap_or(true) {
            return;
        }
        let mut open = true;
        let mut draft = self.settings_dialog.as_ref().unwrap().draft.clone();
        let mut connections = self.settings_dialog.as_ref().unwrap().connections.clone();
        let mut max_tasks = self.settings_dialog.as_ref().unwrap().max_tasks.clone();
        let mut max_retries = self.settings_dialog.as_ref().unwrap().max_retries.clone();
        let mut retry_delay = self.settings_dialog.as_ref().unwrap().retry_delay.clone();
        let mut limit_kb = self.settings_dialog.as_ref().unwrap().limit_kb.clone();
        let error = self.settings_dialog.as_ref().unwrap().error.clone();
        let mut should_close = false;
        let mut should_save = false;

        // 固定标签列宽，让输入框整齐对齐
        let labeled = |ui: &mut egui::Ui, text: &str| {
            ui.allocate_ui_with_layout(
                egui::vec2(156.0, 22.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.label(RichText::new(text).size(11.5).color(p.text_dim));
                },
            );
        };

        egui::Window::new("设置")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(540.0)
            .frame(theme::panel_frame(p))
            .open(&mut open)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(500.0).show(ui, |ui| {
                    ui.label(RichText::new("下载").size(13.0).strong().color(p.accent));
                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        labeled(ui, "保存目录");
                        ui.add(egui::TextEdit::singleline(&mut draft.save_dir).desired_width(340.0));
                    });
                    ui.horizontal(|ui| {
                        labeled(ui, "连接数 (1~32)");
                        ui.add(egui::TextEdit::singleline(&mut connections).desired_width(60.0));
                    });
                    ui.horizontal(|ui| {
                        labeled(ui, "同时任务数");
                        ui.add(egui::TextEdit::singleline(&mut max_tasks).desired_width(60.0));
                    });
                    ui.horizontal(|ui| {
                        labeled(ui, "全局限速 (KB/s，0=不限)");
                        ui.add(egui::TextEdit::singleline(&mut limit_kb).desired_width(90.0));
                    });
                    ui.checkbox(&mut draft.sound_on_complete, RichText::new("下载完成后播放提示音").size(11.5));

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.label(RichText::new("重试").size(13.0).strong().color(p.accent));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        labeled(ui, "失败自动重试次数");
                        ui.add(egui::TextEdit::singleline(&mut max_retries).desired_width(60.0));
                    });
                    ui.horizontal(|ui| {
                        labeled(ui, "重试间隔 (秒)");
                        ui.add(egui::TextEdit::singleline(&mut retry_delay).desired_width(60.0));
                    });

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.label(RichText::new("网络").size(13.0).strong().color(p.accent));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        labeled(ui, "代理");
                        ui.add(egui::TextEdit::singleline(&mut draft.proxy)
                            .hint_text("http://host:port 或 socks5://host:port").desired_width(330.0));
                    });
                    ui.horizontal(|ui| {
                        labeled(ui, "User-Agent");
                        ui.add(egui::TextEdit::singleline(&mut draft.user_agent).desired_width(330.0));
                    });
                    ui.horizontal(|ui| {
                        labeled(ui, "Referer");
                        ui.add(egui::TextEdit::singleline(&mut draft.referer).desired_width(330.0));
                    });

                    if !error.is_empty() {
                        ui.add_space(6.0);
                        ui.label(RichText::new(&error).size(11.0).color(p.danger));
                    }
                    ui.add_space(10.0);
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(ui.available_width() - 190.0);
                    if ui.button("取消").clicked() { should_close = true; }
                    let save = egui::Button::new(RichText::new("保存").color(egui::Color32::WHITE).strong())
                        .fill(p.accent).corner_radius(CornerRadius::same(8));
                    if ui.add(save).clicked() { should_save = true; }
                });
            });

        // 写回缓存
        if let Some(dialog) = &mut self.settings_dialog {
            dialog.draft = draft;
            dialog.connections = connections;
            dialog.max_tasks = max_tasks;
            dialog.max_retries = max_retries;
            dialog.retry_delay = retry_delay;
            dialog.limit_kb = limit_kb;
            dialog.open = open;
            if should_close { dialog.open = false; }
        }
        if should_save {
            self.apply_settings();
        }
    }
}
