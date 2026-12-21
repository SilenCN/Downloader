//! 应用控制器：状态管理、用例调用、事件循环与顶层布局。
//!
//! 模块划分：
//! - `models`：纯 UI 状态模型（分类、弹窗草稿）
//! - `actions`：用户操作到应用层用例的转发
//! - `events`：后台事件处理与统计
//! - `views`：各区域视图渲染（侧边栏/工具栏/主面板/任务卡片/弹窗）
//!
//! UI 不持有业务逻辑，只通过 AppFacade 调用用例、通过事件通道更新状态。
//! 布局：左侧分类导航 + 顶部工具栏 + 统计区 + 任务列表 + 底部状态栏。

mod actions;
mod events;
mod models;
mod views;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use downloader_core::domain::{TaskSnapshot, TaskState};
use downloader_core::AppFacade;
use eframe::egui::{self, Stroke};

use crate::bridge::UiEvent;
use crate::theme::{self, Palette};

use self::models::{Category, NewTaskDialog, SettingsDialog};

/// 本地 HTTP 服务端口（Chrome 扩展连接此端口）
pub const SERVER_PORT: u16 = 16888;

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
