//! 应用主体：egui App 实现，负责 UI 渲染与用户交互。
//!
//! UI 不持有业务逻辑，只通过 AppFacade 调用用例、通过事件通道更新状态。

use std::collections::HashMap;
use std::sync::Arc;

use downloader_core::application::AppEvent;
use downloader_core::domain::{TaskSnapshot, TaskState};
use downloader_core::AppFacade;
use eframe::egui::{self, Align2, CornerRadius, FontId, RichText, Sense};

use crate::bridge::UiEvent;
use crate::theme::{self, Palette};

/// 本地 HTTP 服务端口（Chrome 扩展连接此端口）
pub const SERVER_PORT: u16 = 16888;

/// 新建任务弹窗状态
#[derive(Default)]
struct NewTaskDialog {
    open: bool,
    url: String,
    file_name: String,
    error: String,
}

/// 下载管理器应用
pub struct DownloaderApp {
    facade: Arc<AppFacade>,
    rx: std::sync::mpsc::Receiver<UiEvent>,
    /// 持久 tokio 运行时句柄（驱动后台下载任务）
    runtime: tokio::runtime::Handle,
    /// 任务快照表（由事件驱动更新）
    tasks: HashMap<String, TaskSnapshot>,
    /// 速度表
    speeds: HashMap<String, u64>,
    dark_mode: bool,
    filter: Filter,
    dialog: NewTaskDialog,
    status: String,
    server_status: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Active,
    Completed,
}

impl DownloaderApp {
    pub fn new(
        facade: Arc<AppFacade>,
        rx: std::sync::mpsc::Receiver<UiEvent>,
        runtime: tokio::runtime::Handle,
        dark_mode: bool,
    ) -> Self {
        let tasks: HashMap<String, TaskSnapshot> = facade
            .service()
            .list_tasks()
            .into_iter()
            .map(|t| (t.id.clone(), t))
            .collect();

        Self {
            facade,
            rx,
            runtime,
            tasks,
            speeds: HashMap::new(),
            dark_mode,
            filter: Filter::All,
            dialog: NewTaskDialog::default(),
            status: "就绪".to_string(),
            server_status: format!("Chrome 接管服务运行中 · 127.0.0.1:{}", SERVER_PORT),
        }
    }

    /// 在持久运行时上执行异步用例
    fn run_async<F, T>(&self, future: F) -> T
    where
        F: std::future::Future<Output = T>,
    {
        self.runtime.block_on(future)
    }

    /// 处理新建任务提交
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

        let file_name = self.dialog.file_name.trim().to_string();
        let name_opt = if file_name.is_empty() { None } else { Some(file_name) };
        let service = self.facade.service();
        let result = self.run_async(service.add_task(url, name_opt));

        match result {
            Ok(_) => {
                self.dialog.open = false;
                self.dialog.url.clear();
                self.dialog.file_name.clear();
                self.dialog.error.clear();
                self.status = "任务已创建，开始下载".to_string();
            }
            Err(err) => {
                self.dialog.error = err.to_string();
            }
        }
    }

    /// 暂停任务（同步用例）
    fn pause(&mut self, id: &str) {
        match self.facade.service().pause_task(&id.to_string()) {
            Ok(_) => self.status = "已暂停".to_string(),
            Err(e) => self.status = format!("暂停失败: {}", e),
        }
    }

    /// 继续任务（同步用例）
    fn resume(&mut self, id: &str) {
        match self.facade.service().resume_task(&id.to_string()) {
            Ok(_) => self.status = "已继续".to_string(),
            Err(e) => self.status = format!("继续失败: {}", e),
        }
    }

    /// 取消任务（异步用例）
    fn cancel(&mut self, id: &str) {
        let service = self.facade.service();
        let id = id.to_string();
        let result = self.run_async(service.cancel_task(&id));
        match result {
            Ok(_) => self.status = "已取消".to_string(),
            Err(e) => self.status = format!("取消失败: {}", e),
        }
    }

    /// 移除任务（异步用例）
    fn remove(&mut self, id: &str) {
        let service = self.facade.service();
        let id = id.to_string();
        let result = self.run_async(service.remove_task(&id));
        match result {
            Ok(_) => self.status = "已移除任务".to_string(),
            Err(e) => self.status = format!("移除失败: {}", e),
        }
    }

    /// 打开文件所在文件夹
    fn open_folder(&mut self, path: &str) {
        let folder = std::path::Path::new(path)
            .parent()
            .unwrap_or_else(|| std::path::Path::new(path));
        if let Err(e) = opener::open(folder) {
            self.status = format!("打开文件夹失败: {}", e);
        }
    }

    /// 消费事件队列
    fn drain_events(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                UiEvent::Snapshot(snapshot) => {
                    self.speeds.insert(snapshot.id.clone(), snapshot.speed_bps);
                    self.tasks.insert(snapshot.id.clone(), snapshot);
                }
                UiEvent::App(AppEvent::TaskRemoved { id }) => {
                    self.tasks.remove(&id);
                    self.speeds.remove(&id);
                }
                UiEvent::App(_) => {}
            }
        }
    }

    /// 统计 (总数, 进行中, 已完成)
    fn stats(&self) -> (usize, usize, usize) {
        let mut active = 0;
        let mut completed = 0;
        for task in self.tasks.values() {
            match task.state {
                TaskState::Downloading | TaskState::Queued | TaskState::Paused => active += 1,
                TaskState::Completed => completed += 1,
                TaskState::Failed | TaskState::Cancelled => {}
            }
        }
        (self.tasks.len(), active, completed)
    }
}

impl eframe::App for DownloaderApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_events();
        let palette = if self.dark_mode {
            Palette::dark()
        } else {
            Palette::light()
        };
        theme::configure_style(ctx, &palette, self.dark_mode);

        ctx.request_repaint_after(std::time::Duration::from_millis(300));

        egui::TopBottomPanel::top("top")
            .exact_height(64.0)
            .show(ctx, |ui| self.render_header(ui, &palette));

        egui::TopBottomPanel::bottom("bottom")
            .exact_height(30.0)
            .show(ctx, |ui| self.render_status_bar(ui, &palette));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(palette.bg))
            .show(ctx, |ui| self.render_task_list(ui, &palette));

        self.render_new_task_dialog(ctx, &palette);
    }
}

// ============ 渲染函数 ============

impl DownloaderApp {
    fn render_header(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal_centered(|ui| {
            // 品牌标识
            ui.label(RichText::new("⬇").font(FontId::new(26.0, egui::FontFamily::Proportional)).color(p.accent));
            ui.label(RichText::new("Downloader").font(FontId::new(19.0, egui::FontFamily::Proportional)).strong());
            ui.label(RichText::new("多线程下载管理器").font(FontId::new(11.0, egui::FontFamily::Proportional)).color(p.text_dim));

            ui.add_space(20.0);

            // 筛选标签
            let filters = [
                ("全部", Filter::All),
                ("进行中", Filter::Active),
                ("已完成", Filter::Completed),
            ];
            for (label, f) in filters {
                let selected = self.filter == f;
                let btn = egui::Button::new(RichText::new(label).size(13.0).color(if selected { egui::Color32::WHITE } else { p.text }))
                    .fill(if selected { p.accent } else { p.panel_alt })
                    .corner_radius(CornerRadius::same(6));
                if ui.add(btn).clicked() {
                    self.filter = f;
                }
            }

            ui.add_space(ui.available_width() - 230.0);

            // 主题切换
            let theme_icon = if self.dark_mode { "☀" } else { "🌙" };
            if ui.button(theme_icon).on_hover_text("切换主题").clicked() {
                self.dark_mode = !self.dark_mode;
            }

            // 新建任务按钮
            let new_btn = egui::Button::new(RichText::new("＋ 新建任务").strong().color(egui::Color32::WHITE))
                .fill(p.accent)
                .corner_radius(CornerRadius::same(8))
                .min_size(egui::vec2(110.0, 34.0));
            if ui.add(new_btn).clicked() {
                self.dialog.open = true;
                self.dialog.error.clear();
            }
        });
    }

    fn render_status_bar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let (total, active, completed) = self.stats();
        ui.horizontal(|ui| {
            ui.label(RichText::new(&self.status).size(11.0).color(p.text_dim));
            ui.add_space(10.0);
            ui.label(RichText::new(format!("│ 任务 {} · 进行中 {} · 已完成 {}", total, active, completed)).size(11.0).color(p.text_dim));
            ui.add_space(10.0);
            ui.label(RichText::new("│").size(11.0).color(p.text_dim));
            ui.label(RichText::new(&self.server_status).size(11.0).color(p.success));
        });
    }

    fn render_task_list(&mut self, ui: &mut egui::Ui, p: &Palette) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(6.0);

                let mut list: Vec<TaskSnapshot> = self.tasks.values().cloned().collect();
                list.sort_by(|a, b| b.created_at.cmp(&a.created_at));

                let filtered: Vec<TaskSnapshot> = list
                    .into_iter()
                    .filter(|t| match self.filter {
                        Filter::All => true,
                        Filter::Active => matches!(t.state, TaskState::Downloading | TaskState::Queued | TaskState::Paused),
                        Filter::Completed => matches!(t.state, TaskState::Completed),
                    })
                    .collect();

                if filtered.is_empty() {
                    self.render_empty_state(ui, p);
                    return;
                }

                for task in filtered {
                    self.render_task_card(ui, p, &task);
                    ui.add_space(8.0);
                }
            });
    }

    fn render_empty_state(&self, ui: &mut egui::Ui, p: &Palette) {
        let available = ui.available_height();
        ui.vertical_centered(|ui| {
            ui.add_space(available * 0.3);
            ui.label(RichText::new("📥").size(56.0));
            ui.add_space(10.0);
            ui.label(RichText::new("暂无下载任务").font(FontId::new(18.0, egui::FontFamily::Proportional)).color(p.text));
            ui.add_space(6.0);
            ui.label(RichText::new("点击右上角「新建任务」开始下载，或安装 Chrome 插件自动接管下载").size(12.0).color(p.text_dim));
        });
    }

    fn render_task_card(&mut self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        let frame = theme::card_frame(p);
        frame.show(ui, |ui| {
            // 第一行：图标 + 文件名 + 状态徽章
            ui.horizontal(|ui| {
                ui.label(RichText::new(theme::file_icon(&task.file_name)).size(22.0));
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(&task.file_name).strong().size(14.0));
                    ui.label(RichText::new(&task.url).size(10.5).color(p.text_dim));
                });

                ui.add_space(ui.available_width() - 100.0);
                self.render_status_badge(ui, p, task);
            });

            ui.add_space(8.0);

            // 进度条
            draw_progress_bar(ui, task.progress as f32, p, task.state);

            ui.add_space(6.0);

            // 第二行：大小 / 速度 / ETA
            ui.horizontal(|ui| {
                let downloaded = theme::format_bytes(task.downloaded);
                let total = task.total_size.map(theme::format_bytes).unwrap_or_else(|| "未知".to_string());
                let speed = self.speeds.get(&task.id).copied().unwrap_or(0);
                let pct = (task.progress * 100.0) as u32;

                ui.label(RichText::new(format!("{} / {}  ({}%)", downloaded, total, pct)).size(11.5).color(p.text_dim));
                ui.add_space(12.0);
                if task.state == TaskState::Downloading {
                    ui.label(RichText::new(theme::format_speed(speed)).size(11.5).color(p.accent));
                    if let Some(total_bytes) = task.total_size {
                        let remaining = total_bytes.saturating_sub(task.downloaded);
                        ui.label(RichText::new(format!("· 剩余 {}", theme::format_eta(remaining, speed))).size(11.5).color(p.text_dim));
                    }
                } else if let Some(err) = &task.error {
                    ui.label(RichText::new(format!("· {}", err)).size(11.0).color(p.danger));
                }
            });

            ui.add_space(8.0);

            // 第三行：操作按钮
            ui.horizontal(|ui| {
                let id = task.id.clone();
                match task.state {
                    TaskState::Downloading | TaskState::Queued => {
                        if self.small_button(ui, p, "⏸ 暂停", p.warning).clicked() {
                            self.pause(&id);
                        }
                        if self.small_button(ui, p, "✕ 取消", p.danger).clicked() {
                            self.cancel(&id);
                        }
                    }
                    TaskState::Paused => {
                        if self.small_button(ui, p, "▶ 继续", p.success).clicked() {
                            self.resume(&id);
                        }
                        if self.small_button(ui, p, "✕ 取消", p.danger).clicked() {
                            self.cancel(&id);
                        }
                    }
                    TaskState::Completed => {
                        if self.small_button(ui, p, "📂 打开文件夹", p.accent).clicked() {
                            self.open_folder(&task.save_path);
                        }
                    }
                    TaskState::Failed | TaskState::Cancelled => {
                        if self.small_button(ui, p, "↻ 断点续传", p.accent)
                            .on_hover_text("从上次中断的位置继续下载")
                            .clicked()
                        {
                            self.resume(&id);
                        }
                    }
                }

                ui.add_space(ui.available_width() - 60.0);
                if self.small_button(ui, p, "🗑", p.text_dim).on_hover_text("移除任务").clicked() {
                    self.remove(&id);
                }
            });
        });
    }

    fn small_button<'a>(&self, ui: &'a mut egui::Ui, p: &Palette, text: &str, color: egui::Color32) -> egui::Response {
        let btn = egui::Button::new(RichText::new(text).size(11.5).color(color))
            .fill(p.panel)
            .corner_radius(CornerRadius::same(6));
        ui.add(btn)
    }

    fn render_status_badge(&self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        let (text, color) = match task.state {
            TaskState::Downloading => ("下载中", p.accent),
            TaskState::Queued => ("排队中", p.warning),
            TaskState::Paused => ("已暂停", p.warning),
            TaskState::Completed => ("已完成", p.success),
            TaskState::Failed => ("失败", p.danger),
            TaskState::Cancelled => ("已取消", p.text_dim),
        };
        let (w, h) = (78.0, 24.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(12), color.gamma_multiply(0.18));
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            FontId::new(11.0, egui::FontFamily::Proportional),
            color,
        );
    }

    fn render_new_task_dialog(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.dialog.open {
            return;
        }
        let mut open = self.dialog.open;
        egui::Window::new("新建下载任务")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(460.0)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label(RichText::new("下载链接").size(12.0).color(p.text_dim));
                let url_response = ui.add(
                    egui::TextEdit::singleline(&mut self.dialog.url)
                        .hint_text("https://example.com/file.zip")
                        .desired_width(f32::INFINITY)
                        .font(FontId::new(14.0, egui::FontFamily::Proportional)),
                );
                url_response.request_focus();
                ui.add_space(8.0);

                ui.label(RichText::new("文件名（可选）").size(12.0).color(p.text_dim));
                ui.add(
                    egui::TextEdit::singleline(&mut self.dialog.file_name)
                        .hint_text("留空则自动识别")
                        .desired_width(f32::INFINITY)
                        .font(FontId::new(14.0, egui::FontFamily::Proportional)),
                );
                ui.add_space(6.0);

                if !self.dialog.error.is_empty() {
                    ui.label(RichText::new(&self.dialog.error).size(11.5).color(p.danger));
                    ui.add_space(4.0);
                }

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(ui.available_width() - 190.0);
                    if ui.button("取消").clicked() {
                        self.dialog.open = false;
                        self.dialog.error.clear();
                    }
                    let ok = egui::Button::new(RichText::new("开始下载").color(egui::Color32::WHITE).strong())
                        .fill(p.accent)
                        .corner_radius(CornerRadius::same(8));
                    if ui.add(ok).clicked() || url_response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        self.submit_new_task();
                    }
                });
            });
        self.dialog.open = open;
    }
}

/// 自绘圆角进度条
fn draw_progress_bar(ui: &mut egui::Ui, progress: f32, p: &Palette, state: TaskState) {
    let height = 8.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(4), p.progress_track);

    let progress = progress.clamp(0.0, 1.0);
    let fill_width = rect.width() * progress;
    if fill_width > 0.0 {
        let fill_rect = egui::Rect::from_min_size(rect.min, egui::vec2(fill_width, rect.height()));
        let color = match state {
            TaskState::Completed => p.success,
            TaskState::Failed | TaskState::Cancelled => p.danger,
            _ => p.accent,
        };
        painter.rect_filled(fill_rect, CornerRadius::same(4), color);
    }
}
