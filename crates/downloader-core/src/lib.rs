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

use application::{DownloadConfig, DownloadService};
use domain::TaskSnapshot;
use infrastructure::{
    build_chrome_router, JsonTaskRepository, ReqwestClient, TokioFileWriter, WatchTaskControl,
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
}

impl AppFacade {
    /// 创建外观。`data_dir` 用于存放任务元数据 JSON。
    pub fn new(
        config: DownloadConfig,
        data_dir: PathBuf,
        sink: Arc<dyn EventSink>,
    ) -> Self {
        let http = Arc::new(ReqwestClient::new());
        let writer = Arc::new(TokioFileWriter);
        let repo = Arc::new(JsonTaskRepository::new(data_dir.join("tasks.json")));
        let control = Arc::new(WatchTaskControl::new());
        let events = Arc::new(SinkPublisher { sink });

        let service = Arc::new(DownloadService::new(
            http,
            writer,
            repo,
            events,
            control,
            config,
        ));

        Self { service }
    }

    /// 获取下载服务句柄（供本地 HTTP 服务与 UI 共用）
    pub fn service(&self) -> Arc<DownloadService> {
        Arc::clone(&self.service)
    }

    /// 构建 Chrome 扩展使用的本地 HTTP Router
    pub fn chrome_router(&self) -> Router {
        build_chrome_router(Arc::clone(&self.service))
    }

    /// 应用启动时恢复被中断的任务，返回恢复数量。
    pub async fn resume_interrupted(&self) -> usize {
        self.service.resume_interrupted().await.unwrap_or(0)
    }
}
