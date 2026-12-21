//! # downloader-core
//!
//! 多线程分块下载引擎，采用分层架构：
//! - `domain`：领域实体与值对象（纯逻辑）
//! - `application`：用例编排与端口定义
//! - `infrastructure`：端口的具体实现
//!
//! 本 crate 不依赖任何 GUI 框架，可独立编译与测试。
//! 上层应用（如 egui 桌面端）通过 `AppFacade` 使用。

pub mod application;
pub mod domain;
pub mod infrastructure;

use std::path::PathBuf;
use std::sync::Arc;

use application::{AppSettings, DownloadConfig, DownloadService, SettingsStore};
use infrastructure::CoreError;
use domain::TaskSnapshot;
use infrastructure::{
    autostart, build_extension_router, JsonTaskRepository, RateLimiter, ReqwestClient,
    TokioFileWriter, WatchTaskControl,
};
use axum::Router;

/// 事件订阅者：上层应用实现此 trait 接收进度/状态事件。
pub trait EventSink: Send + Sync + 'static {
    fn on_snapshot(&self, snapshot: TaskSnapshot);
    fn on_event(&self, event: application::AppEvent);
}

/// 把 EventSink 适配成应用层的 EventPublisher 端口
struct SinkPublisher {
    sink: Arc<dyn EventSink>,
}

impl application::ports::EventPublisher for SinkPublisher {
    fn publish_snapshot(&self, snapshot: TaskSnapshot) {
        self.sink.on_snapshot(snapshot);
    }
    fn publish_event(&self, event: application::AppEvent) {
        self.sink.on_event(event);
    }
}

/// 应用外观：组装所有依赖，供上层使用。
pub struct AppFacade {
    service: Arc<DownloadService>,
    settings: Arc<SettingsStore>,
}

impl AppFacade {
    /// 创建外观。`data_dir` 用于存放任务元数据与设置 JSON。
    /// `config` 提供首次启动时的默认值（若 settings.json 不存在）。
    pub fn new(
        config: DownloadConfig,
        data_dir: PathBuf,
        sink: Arc<dyn EventSink>,
    ) -> Self {
        // 设置存储：首次启动时用 config 覆盖默认下载目录/连接数/并发
        let mut defaults = AppSettings::default();
        defaults.save_dir = config.save_dir.to_string_lossy().into_owned();
        defaults.connections = config.connections;
        defaults.max_concurrent_tasks = config.max_concurrent_tasks;
        // 先把默认值写入 settings.json（若不存在），再由 SettingsStore 读取
        let settings_path = data_dir.join("settings.json");
        if !settings_path.exists() {
            let _ = std::fs::create_dir_all(&data_dir);
            let _ = std::fs::write(
                &settings_path,
                serde_json::to_string_pretty(&defaults).unwrap_or_default(),
            );
        }
        let settings = Arc::new(SettingsStore::new(settings_path));
        // 已开启开机启动时，刷新自启项以匹配当前可执行文件路径（如程序被移动）
        if settings.auto_start() {
            if let Err(e) = autostart::sync(true) {
                eprintln!("[Downloader] 更新开机启动项失败: {}", e);
            }
        }

        let http = Arc::new(ReqwestClient::new());
        let limiter = Arc::new(RateLimiter::new(settings.speed_limit_bps()));
        // 应用代理/UA/Referer 与并发/限速初值
        {
            let s = settings.get();
            http.configure(&s.proxy, &s.user_agent, &s.referer);
        }

        let writer = Arc::new(TokioFileWriter);
        let repo = Arc::new(JsonTaskRepository::new(data_dir.join("tasks.json")));
        let control = Arc::new(WatchTaskControl::new());
        let events = Arc::new(SinkPublisher { sink });

        let service = Arc::new(DownloadService::new(
            http.clone(),
            writer,
            repo,
            events,
            control,
            Arc::clone(&settings),
            limiter,
            Some(http),
        ));

        Self { service, settings }
    }

    /// 获取下载服务句柄（供本地 HTTP 服务与 UI 共用）
    pub fn service(&self) -> Arc<DownloadService> {
        Arc::clone(&self.service)
    }

    /// 构建浏览器扩展使用的本地 HTTP Router
    pub fn extension_router(&self) -> Router {
        build_extension_router(Arc::clone(&self.service))
    }

    /// 应用启动时恢复被中断的任务，返回恢复数量。
    pub async fn resume_interrupted(&self) -> usize {
        self.service.resume_interrupted().await.unwrap_or(0)
    }

    /// 处理到点的定时任务，返回启动数量。
    pub async fn process_scheduled(&self) -> usize {
        self.service.process_scheduled().await.unwrap_or(0)
    }

    /// 读取当前设置
    pub fn get_settings(&self) -> AppSettings {
        self.settings.get()
    }

    /// 更新设置并立即使其生效（限速、代理、UA、并发、开机启动）
    pub fn update_settings(&self, settings: AppSettings) -> Result<AppSettings, CoreError> {
        let prev = self.settings.get();
        let auto_start_changed = settings.auto_start != prev.auto_start;
        // 先落地系统自启项，失败则不保存设置，保持两边一致
        if auto_start_changed {
            autostart::set_enabled(settings.auto_start)?;
        }
        let updated = match self.settings.update(settings) {
            Ok(updated) => updated,
            Err(e) => {
                if auto_start_changed {
                    let _ = autostart::set_enabled(prev.auto_start);
                }
                return Err(e);
            }
        };
        self.service.apply_settings();
        Ok(updated)
    }

    /// 当前是否开启开机自启动（以设置项为准，启动时会同步系统自启项）
    pub fn auto_start_enabled(&self) -> bool {
        self.settings.auto_start()
    }

    /// 切换开机自启动，返回切换后的状态
    pub fn set_auto_start(&self, enabled: bool) -> Result<bool, CoreError> {
        let mut settings = self.settings.get();
        if settings.auto_start == enabled {
            // 状态未变：仍刷新一次系统项，避免自启文件被外部删除
            if enabled {
                autostart::set_enabled(true)?;
            }
            return Ok(enabled);
        }
        settings.auto_start = enabled;
        self.update_settings(settings)?;
        Ok(enabled)
    }
}
