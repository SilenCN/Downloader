//! 端口（trait）：应用层与基础设施层之间的契约。
//!
//! 应用层只认识这些 trait。任何具体实现（reqwest、磁盘、Tauri 事件、
//! axum 服务）都通过实现这些 trait 接入，从而可以独立替换与测试。

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use axum::Router;
use futures_util::stream::BoxStream;

use crate::domain::task::{TaskId, TaskSnapshot};
use crate::infrastructure::error::CoreError;

/// 远端资源的元信息（由 HEAD 请求探测得到）
#[derive(Debug, Clone, Default)]
pub struct ResourceMeta {
    /// 文件总字节数，未知时为 None
    pub total_size: Option<u64>,
    /// 服务器是否支持 Range 请求
    pub supports_range: bool,
    /// 从 Content-Disposition 解析出的建议文件名
    pub suggested_name: Option<String>,
}

/// 端口：HTTP 客户端。
/// 负责探测资源、按字节区间拉取数据流。
#[async_trait]
pub trait HttpClient: Send + Sync + 'static {
    /// 探测资源元信息
    async fn probe(&self, url: &str) -> Result<ResourceMeta, CoreError>;

    /// 拉取 `[start, end]` 区间的数据流
    async fn stream_range(
        &self,
        url: &str,
        start: u64,
        end: u64,
    ) -> Result<BoxStream<'static, Result<bytes::Bytes, CoreError>>, CoreError>;
}

/// 端口：文件写入。
/// 负责预分配文件、在指定偏移写入数据。
#[async_trait]
pub trait FileWriter: Send + Sync + 'static {
    /// 准备目标文件：
    /// - 文件不存在时创建并预分配到 `total_size`
    /// - 文件已存在时保留内容（用于断点续传）
    async fn prepare(&self, path: &PathBuf, total_size: Option<u64>) -> Result<(), CoreError>;

    /// 在 `offset` 偏移处写入一段数据
    async fn write_at(&self, path: &PathBuf, offset: u64, data: &[u8]) -> Result<(), CoreError>;

    /// 将临时文件重命名为最终文件名
    async fn finalize(&self, from: &PathBuf, to: &PathBuf) -> Result<(), CoreError>;

    /// 删除文件（取消/失败时清理）
    async fn remove(&self, path: &PathBuf) -> Result<(), CoreError>;
}

/// 端口：任务仓库。负责任务的持久化。
#[async_trait]
pub trait TaskRepository: Send + Sync + 'static {
    fn get(&self, id: &TaskId) -> Option<crate::domain::DownloadTask>;
    fn list(&self) -> Vec<crate::domain::DownloadTask>;
    fn upsert(&self, task: crate::domain::DownloadTask) -> Result<(), CoreError>;
    fn remove(&self, id: &TaskId) -> Result<(), CoreError>;
}

/// 端口：事件发布。应用层通过它把进度/状态推送给 UI。
pub trait EventPublisher: Send + Sync + 'static {
    /// 发布任务快照（进度更新）
    fn publish_snapshot(&self, snapshot: TaskSnapshot);
    /// 发布应用事件（新增/完成/失败等）
    fn publish_event(&self, event: crate::application::AppEvent);
}

/// 端口：任务注册表，保存每个任务的暂停/取消信号发送端。
/// 这是一个并发原语的封装，放在端口层便于应用层使用。
pub trait TaskControl: Send + Sync + 'static {
    /// 创建一个运行中的控制信号（值为 true 表示暂停）
    fn create(&self, id: &TaskId);
    /// 订阅任务的暂停信号，返回接收端
    fn subscribe(&self, id: &TaskId) -> Option<tokio::sync::watch::Receiver<bool>>;
    /// 发送暂停信号
    fn pause(&self, id: &TaskId);
    /// 发送继续信号
    fn resume(&self, id: &TaskId);
    /// 发送取消信号（通过独立标记，这里用暂停通道广播后由 Runtime 检查）
    fn cancel(&self, id: &TaskId);
    /// 移除控制信号（任务终结时）
    fn remove(&self, id: &TaskId);
}

/// 端口：本地 HTTP 服务的构建能力。
/// 由基础设施层提供 axum Router，Tauri 表现层负责启动监听。
pub trait HttpServerFactory: Send + Sync + 'static {
    fn build_router(&self) -> Router;
}

/// 便于在 trait 对象间传递的共享句柄类型别名
pub type Shared<T> = Arc<T>;
