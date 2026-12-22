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
use eframe::egui;

use crate::bridge::UiEvent;
use crate::fonts;
use crate::i18n::{self, Key, Language};
use crate::theme::{self, Palette};

use self::models::{Category, NewTaskDialog, SettingsDialog};

/// 本地 HTTP 服务端口（浏览器扩展连接此端口）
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
    /// 状态栏文字是否表示失败（决定圆点颜色）
    status_is_error: bool,
    /// 当前界面语言
    lang: Language,
    /// 已加载字体的语言（语言变化时重建字体）
    applied_lang: Option<Language>,
    /// 侧边栏是否折叠
    sidebar_collapsed: bool,
    /// 是否为紧凑（手机 / 窄窗口）布局
    compact: bool,
    /// 移动端导航抽屉是否打开
    drawer_open: bool,
    /// 系统栏安全区内边距（逻辑点，上 / 下 / 左 / 右）
    safe_top: f32,
    safe_bottom: f32,
    safe_left: f32,
    safe_right: f32,
    /// 上次查询安全区时的屏幕尺寸
    insets_screen: (f32, f32),
    /// 安全区查询帧计数（定期刷新，覆盖旋转 / 系统栏显隐）
    insets_tick: u32,
    /// 已应用到系统栏图标颜色的主题
    applied_dark_bars: Option<bool>,
}

impl DownloaderApp {
    pub fn new(
        facade: Arc<AppFacade>,
        rx: std::sync::mpsc::Receiver<UiEvent>,
        runtime: tokio::runtime::Handle,
        dark_mode: bool,
        lang: Language,
    ) -> Self {
        // 同时载入回收站任务，保证「回收站」分类可见
        let mut all_tasks = facade.service().list_tasks();
        all_tasks.extend(facade.service().list_trash());
        let tasks: HashMap<String, TaskSnapshot> =
            all_tasks.into_iter().map(|t| (t.id.clone(), t)).collect();
        let total_downloaded = tasks
            .values()
            .filter(|t| !t.in_trash && t.state == TaskState::Completed)
            .map(|t| t.downloaded)
            .sum();
        let server_status = i18n::tf(lang, Key::ServerStatus, &[&SERVER_PORT.to_string()]);
        let status = i18n::t(lang, Key::Ready).to_string();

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
            status,
            server_status,
            status_is_error: false,
            lang,
            applied_lang: None,
            sidebar_collapsed: false,
            compact: false,
            drawer_open: false,
            safe_top: 0.0,
            safe_bottom: 0.0,
            safe_left: 0.0,
            safe_right: 0.0,
            insets_screen: (0.0, 0.0),
            insets_tick: 0,
            applied_dark_bars: None,
        }
    }

    /// 启动时已由入口安装字体，记录已应用的语言避免重复重建
    pub fn mark_fonts_installed(&mut self, lang: Language) {
        self.applied_lang = Some(lang);
    }

    /// 取当前语言的单条文案
    pub(crate) fn t(&self, key: Key) -> &'static str {
        i18n::t(self.lang, key)
    }

    /// 取当前语言的格式模板并填充参数
    pub(crate) fn tf(&self, key: Key, args: &[&str]) -> String {
        i18n::tf(self.lang, key, args)
    }

    /// 状态栏提示（成功/普通）
    pub(crate) fn set_status(&mut self, key: Key, args: &[&str]) {
        self.status = self.tf(key, args);
        self.status_is_error = false;
    }

    /// 状态栏提示（失败，显示危险色）
    pub(crate) fn set_error_status(&mut self, key: Key, args: &[&str]) {
        self.status = self.tf(key, args);
        self.status_is_error = true;
    }

    /// 切换界面语言并重置状态栏文案
    pub(crate) fn apply_language(&mut self, lang: Language) {
        self.lang = lang;
        self.status = self.t(Key::Ready).to_string();
        self.status_is_error = false;
        self.server_status = self.tf(Key::ServerStatus, &[&SERVER_PORT.to_string()]);
    }

    /// 任务状态的本地化名称
    pub(crate) fn state_label(&self, state: TaskState) -> &'static str {
        let key = match state {
            TaskState::Queued => Key::StateQueued,
            TaskState::Scheduled => Key::StateScheduled,
            TaskState::Downloading => Key::StateDownloading,
            TaskState::Paused => Key::StatePaused,
            TaskState::Completed => Key::StateCompleted,
            TaskState::Failed => Key::StateFailed,
            TaskState::Cancelled => Key::StateCancelled,
        };
        self.t(key)
    }

    /// 分类的本地化名称
    pub(crate) fn category_label(&self, cat: Category) -> &'static str {
        self.t(cat.key())
    }

    fn run_async<F, T>(&self, future: F) -> T
    where
        F: std::future::Future<Output = T>,
    {
        self.runtime.block_on(future)
    }

    /// 语言变化时重建字体并更新窗口标题
    fn apply_pending_language(&mut self, ctx: &egui::Context) {
        if self.applied_lang == Some(self.lang) {
            return;
        }
        fonts::install(ctx, self.lang);
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(
            self.t(Key::WindowTitle).to_string(),
        ));
        self.applied_lang = Some(self.lang);
    }

    /// 刷新系统栏（状态栏 / 导航栏）安全区：屏幕尺寸变化时立即查询，否则定期查询。
    /// 桌面平台恒为 0，不产生额外开销。
    fn refresh_safe_insets(&mut self, ctx: &egui::Context) {
        let size = ctx.screen_rect().size();
        let size_changed = (size.x - self.insets_screen.0).abs() > 0.5
            || (size.y - self.insets_screen.1).abs() > 0.5;
        self.insets_tick = self.insets_tick.wrapping_add(1);
        if !size_changed && (self.insets_tick & 0x0F) != 0 {
            return;
        }
        self.insets_screen = (size.x, size.y);
        let (top, bottom, left, right) = platform_insets_px();
        let ppp = ctx.pixels_per_point().max(0.1);
        self.safe_top = top / ppp;
        self.safe_bottom = bottom / ppp;
        self.safe_left = left / ppp;
        self.safe_right = right / ppp;
    }

    /// 主题变化时同步 Android 系统栏（全面屏布局 + 状态栏图标明暗）
    fn apply_system_bars(&mut self) {
        if self.applied_dark_bars == Some(self.dark_mode) {
            return;
        }
        self.applied_dark_bars = Some(self.dark_mode);
        platform_apply_system_bars(self.dark_mode);
    }

    /// 弹窗打开时绘制半透明遮罩，聚焦当前任务并支持点击空白处关闭
    fn render_modal_backdrop(&mut self, ctx: &egui::Context) {
        let modal_open = self.dialog.open
            || self
                .settings_dialog
                .as_ref()
                .map(|d| d.open)
                .unwrap_or(false);
        if !modal_open {
            return;
        }
        let screen = ctx.screen_rect();
        let alpha = if self.dark_mode { 160 } else { 80 };
        let resp = egui::Area::new(egui::Id::new("modal_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, response) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                ui.painter()
                    .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(alpha));
                response
            })
            .inner;
        if resp.clicked() {
            self.dialog.open = false;
            self.dialog.error.clear();
            if let Some(d) = &mut self.settings_dialog {
                d.open = false;
            }
        }
    }
}

// ============ egui App 实现 ============

impl eframe::App for DownloaderApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.apply_pending_language(ctx);
        self.apply_system_bars();
        self.drain_events();
        self.sample_speed();
        let palette = if self.dark_mode {
            Palette::dark()
        } else {
            Palette::light()
        };
        theme::configure_style(ctx, &palette);

        ctx.request_repaint_after(std::time::Duration::from_millis(250));

        // 窄窗口 / 手机（含手机横屏）：切换为紧凑单列布局（顶栏 + 导航抽屉 + 悬浮按钮）
        let screen = ctx.screen_rect().size();
        self.compact = screen.x < 720.0 || screen.y < 560.0;
        self.refresh_safe_insets(ctx);
        let (st, sb, sl, sr) = (
            self.safe_top,
            self.safe_bottom,
            self.safe_left,
            self.safe_right,
        );

        if self.compact {
            egui::TopBottomPanel::bottom("bottom_compact")
                .exact_height(36.0 + sb)
                .frame(
                    egui::Frame::new()
                        .fill(palette.surface_container_low)
                        .inner_margin(egui::Margin {
                            left: px(16.0 + sl),
                            right: px(16.0 + sr),
                            top: 7,
                            bottom: px(7.0 + sb),
                        }),
                )
                .show(ctx, |ui| self.render_compact_status_bar(ui, &palette));

            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(palette.surface)
                        .inner_margin(egui::Margin {
                            left: px(14.0 + sl),
                            right: px(14.0 + sr),
                            top: px(8.0 + st),
                            bottom: 8,
                        }),
                )
                .show(ctx, |ui| self.render_main_compact(ui, &palette));

            self.render_fab(ctx, &palette);
            self.render_mobile_drawer(ctx, &palette);
        } else {
            self.drawer_open = false;
            // 左侧导航栏（M3 Navigation Drawer / Rail）
            egui::SidePanel::left("sidebar")
                .exact_width(if self.sidebar_collapsed { 76.0 } else { 232.0 })
                .frame(
                    egui::Frame::new()
                        .fill(palette.surface_container_low)
                        .inner_margin(egui::Margin {
                            left: 12,
                            right: 12,
                            top: px(14.0 + st),
                            bottom: px(14.0 + sb),
                        }),
                )
                .show(ctx, |ui| self.render_sidebar(ui, &palette));

            // 底部状态栏（M3 Bottom App Bar 风格）
            egui::TopBottomPanel::bottom("bottom")
                .exact_height(40.0 + sb)
                .frame(
                    egui::Frame::new()
                        .fill(palette.surface_container_low)
                        .inner_margin(egui::Margin {
                            left: px(18.0 + sl),
                            right: px(18.0 + sr),
                            top: 8,
                            bottom: px(8.0 + sb),
                        }),
                )
                .show(ctx, |ui| self.render_status_bar(ui, &palette));

            // 主内容区
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(palette.surface)
                        .inner_margin(egui::Margin {
                            left: px(24.0 + sl),
                            right: px(24.0 + sr),
                            top: px(18.0 + st),
                            bottom: 18,
                        }),
                )
                .show(ctx, |ui| self.render_main(ui, &palette));
        }

        self.render_modal_backdrop(ctx);
        self.render_new_task_dialog(ctx, &palette);
        self.render_settings_dialog(ctx, &palette);
    }
}

/// f32 逻辑点转 egui `Margin` 使用的 i8
pub(crate) fn px(v: f32) -> i8 {
    v.round().clamp(0.0, 127.0) as i8
}

/// 系统栏安全区（物理像素）：Android 通过 JNI 查询，其余平台恒为 0
#[cfg(target_os = "android")]
fn platform_insets_px() -> (f32, f32, f32, f32) {
    crate::android::insets_px()
}

#[cfg(not(target_os = "android"))]
fn platform_insets_px() -> (f32, f32, f32, f32) {
    (0.0, 0.0, 0.0, 0.0)
}

/// 同步系统栏样式：Android 通过 JNI 设置，其余平台无操作
#[cfg(target_os = "android")]
fn platform_apply_system_bars(dark: bool) {
    crate::android::apply_system_bars(dark);
}

#[cfg(not(target_os = "android"))]
fn platform_apply_system_bars(_dark: bool) {}
