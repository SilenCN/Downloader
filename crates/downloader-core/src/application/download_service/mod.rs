//! 下载服务：应用层核心用例编排。
//!
//! 模块划分：
//! - 本文件：服务状态、用例入口（创建/暂停/继续/取消/回收站/批量/调度）
//! - [`transfer`]：后台传输执行（分段并发、断点续传、限速、速度上报、失败重试）
//! - [`util`]：分段计算、文件名推导、提示音等无状态工具
//!
//! 它只依赖 `ports` 中的 trait，不认识 reqwest / 磁盘 / egui。

mod transfer;
mod util;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use chrono::Utc;

use crate::application::events::AppEvent;
use crate::application::ports::{
    EventPublisher, FileWriter, HttpClient, Shared, TaskControl, TaskRepository,
};
use crate::application::settings::SettingsStore;
use crate::domain::task::{DownloadTask, TaskId, TaskSnapshot, TaskState};
use crate::infrastructure::error::CoreError;
use crate::infrastructure::rate_limiter::RateLimiter;
use crate::infrastructure::ReqwestClient;

use self::transfer::Runtime;
use self::util::{build_segments, derive_name_from_url};

/// 下载服务配置（初始默认值，运行时以 SettingsStore 为准）
#[derive(Debug, Clone)]
pub struct DownloadConfig {
    pub save_dir: PathBuf,
    pub connections: usize,
    pub max_concurrent_tasks: usize,
}

impl Default for DownloadConfig {
    fn default() -> Self {
        Self {
            save_dir: PathBuf::from("downloads"),
            connections: 8,
            max_concurrent_tasks: 4,
        }
    }
}

/// 下载服务
pub struct DownloadService {
    http: Shared<dyn HttpClient>,
    /// 可配置 HTTP 客户端句柄（生产环境提供，用于代理/UA/Referer 热更新）
    http_config: Option<Arc<ReqwestClient>>,
    writer: Shared<dyn FileWriter>,
    repo: Shared<dyn TaskRepository>,
    events: Shared<dyn EventPublisher>,
    control: Shared<dyn TaskControl>,
    settings: Arc<SettingsStore>,
    limiter: Arc<RateLimiter>,
    semaphore: Arc<tokio::sync::Semaphore>,
    runtimes: Arc<Mutex<HashMap<TaskId, Arc<Runtime>>>>,
}

impl DownloadService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        http: Shared<dyn HttpClient>,
        writer: Shared<dyn FileWriter>,
        repo: Shared<dyn TaskRepository>,
        events: Shared<dyn EventPublisher>,
        control: Shared<dyn TaskControl>,
        settings: Arc<SettingsStore>,
        limiter: Arc<RateLimiter>,
        http_config: Option<Arc<ReqwestClient>>,
    ) -> Self {
        let permits = settings.get().max_concurrent_tasks.max(1);
        Self {
            http,
            http_config,
            writer,
            repo,
            events,
            control,
            settings,
            limiter,
            semaphore: Arc::new(tokio::sync::Semaphore::new(permits)),
            runtimes: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// 应用设置变更：更新 HTTP 配置、限速器、并发闸门
    pub fn apply_settings(&self) {
        let s = self.settings.get();
        if let Some(client) = &self.http_config {
            client.configure(&s.proxy, &s.user_agent, &s.referer);
        }
        self.limiter.set_rate(s.speed_limit_bps);
        // 并发闸门容量调整（通过增减许可）
        let desired = s.max_concurrent_tasks.max(1);
        let current = self.semaphore.available_permits();
        if desired > current {
            // SAFETY: add_permits 是安全 API
            self.semaphore.add_permits(desired - current);
        } else if current > desired {
            // 尝试收回多余许可（可能暂时拿不到正在使用的，等任务结束自然回收）
            let _ = self.semaphore.try_acquire_many((current - desired) as u32);
        }
    }

    /// 创建新任务（可选：定时、连接数、保存目录覆盖）
    pub async fn add_task_with_options(
        &self,
        url: String,
        file_name: Option<String>,
        scheduled_at: Option<chrono::DateTime<Utc>>,
        connections: Option<usize>,
        save_dir: Option<std::path::PathBuf>,
    ) -> Result<TaskSnapshot, CoreError> {
        let save_dir = match save_dir {
            Some(dir) if !dir.as_os_str().is_empty() => {
                std::fs::create_dir_all(&dir)?;
                if !dir.is_dir() {
                    return Err(CoreError::Io(format!("保存目录不可用: {}", dir.display())));
                }
                dir.to_string_lossy().into_owned()
            }
            _ => self.settings.get().save_dir,
        };
        let meta = self.http.probe(&url).await?;
        let name = file_name
            .filter(|s| !s.trim().is_empty())
            .or_else(|| meta.suggested_name.clone())
            .unwrap_or_else(|| derive_name_from_url(&url));

        let conns = connections.unwrap_or_else(|| self.settings.connections());
        let mut task = DownloadTask::new(url, name, save_dir, conns);
        task.total_size = meta.total_size;
        task.segments = build_segments(task.total_size, task.connections);

        // 定时下载：设置状态为 Scheduled，不立即启动
        if let Some(at) = scheduled_at {
            if at > Utc::now() {
                task.state = TaskState::Scheduled;
                task.scheduled_at = Some(at);
            }
        }

        self.repo.upsert(task.clone())?;
        let snapshot = task.snapshot(0);
        self.publish_task_added(&snapshot);

        if task.state != TaskState::Scheduled {
            self.spawn_download(task);
        }
        Ok(snapshot)
    }

    /// 用例：新建并开始一个下载任务（兼容旧调用）
    pub async fn add_task(
        &self,
        url: String,
        file_name: Option<String>,
    ) -> Result<TaskSnapshot, CoreError> {
        self.add_task_with_options(url, file_name, None, None, None).await
    }

    /// 用例：列出所有任务（不含回收站）
    pub fn list_tasks(&self) -> Vec<TaskSnapshot> {
        self.repo
            .list()
            .into_iter()
            .filter(|t| !t.in_trash)
            .map(|t| t.snapshot(0))
            .collect()
    }

    /// 用例：列出回收站任务
    pub fn list_trash(&self) -> Vec<TaskSnapshot> {
        self.repo
            .list()
            .into_iter()
            .filter(|t| t.in_trash)
            .map(|t| t.snapshot(0))
            .collect()
    }

    /// 用例：获取单个任务
    pub fn get_task(&self, id: &TaskId) -> Option<TaskSnapshot> {
        self.repo.get(id).map(|t| t.snapshot(0))
    }

    /// 用例：暂停任务
    pub fn pause_task(&self, id: &TaskId) -> Result<(), CoreError> {
        if let Some(mut task) = self.repo.get(id) {
            if task.state == TaskState::Downloading {
                task.state = TaskState::Paused;
                self.repo.upsert(task.clone())?;
                self.control.pause(id);
                self.events.publish_snapshot(task.snapshot(0));
            }
        }
        Ok(())
    }

    /// 用例：继续任务（支持断点续传）
    pub fn resume_task(&self, id: &TaskId) -> Result<(), CoreError> {
        if let Some(mut task) = self.repo.get(id) {
            if matches!(
                task.state,
                TaskState::Paused | TaskState::Failed | TaskState::Cancelled
            ) {
                let has_live_runtime = self
                    .runtimes
                    .lock()
                    .unwrap()
                    .get(id)
                    .map(|rt| !rt.cancelled.load(Ordering::Relaxed))
                    .unwrap_or(false);

                task.state = TaskState::Downloading;
                task.error = None;
                task.retry_count = 0; // 手动续传重置重试计数
                self.repo.upsert(task.clone())?;
                self.events.publish_snapshot(task.snapshot(0));

                if has_live_runtime {
                    self.control.resume(id);
                } else {
                    self.spawn_download(task);
                }
            }
        }
        Ok(())
    }

    /// 用例：取消任务（保留已下载的分段进度）
    pub async fn cancel_task(&self, id: &TaskId) -> Result<(), CoreError> {
        if let Some(mut task) = self.repo.get(id) {
            if !task.state.is_terminal() && task.state != TaskState::Scheduled {
                task.state = TaskState::Cancelled;
                self.repo.upsert(task.clone())?;
                if let Some(runtime) = self.runtimes.lock().unwrap().get(id) {
                    runtime.cancelled.store(true, Ordering::Relaxed);
                }
                self.control.cancel(id);
                self.events.publish_snapshot(task.snapshot(0));
            }
        }
        Ok(())
    }

    /// 用例：移除任务记录（彻底删除，不进回收站）
    pub async fn remove_task(&self, id: &TaskId) -> Result<(), CoreError> {
        self.cancel_task(id).await?;
        self.repo.remove(id)?;
        self.control.remove(id);
        self.events.publish_event(AppEvent::TaskRemoved { id: id.clone() });
        Ok(())
    }

    // ===== 回收站用例 =====

    /// 移入回收站（先取消运行中的下载）
    pub async fn move_to_trash(&self, id: &TaskId) -> Result<(), CoreError> {
        self.cancel_task(id).await?;
        if let Some(mut task) = self.repo.get(id) {
            task.in_trash = true;
            self.repo.upsert(task)?;
        }
        Ok(())
    }

    /// 从回收站恢复
    pub fn restore_from_trash(&self, id: &TaskId) -> Result<(), CoreError> {
        if let Some(mut task) = self.repo.get(id) {
            task.in_trash = false;
            self.repo.upsert(task)?;
        }
        Ok(())
    }

    /// 清空回收站
    pub async fn empty_trash(&self) -> Result<usize, CoreError> {
        let ids: Vec<TaskId> = self
            .repo
            .list()
            .into_iter()
            .filter(|t| t.in_trash)
            .map(|t| t.id)
            .collect();
        for id in &ids {
            self.repo.remove(id)?;
            self.control.remove(id);
            self.events.publish_event(AppEvent::TaskRemoved { id: id.clone() });
        }
        Ok(ids.len())
    }

    // ===== 批量用例 =====

    pub async fn batch_pause(&self, ids: &[TaskId]) -> Result<usize, CoreError> {
        self.batch_where(ids, |t| t.state == TaskState::Downloading, |id| {
            self.pause_task(id)
        })
    }

    pub async fn batch_resume(&self, ids: &[TaskId]) -> Result<usize, CoreError> {
        self.batch_where(
            ids,
            |t| matches!(t.state, TaskState::Paused | TaskState::Failed | TaskState::Cancelled),
            |id| self.resume_task(id),
        )
    }

    pub async fn batch_cancel(&self, ids: &[TaskId]) -> Result<usize, CoreError> {
        let matched: Vec<TaskId> = ids
            .iter()
            .filter(|id| {
                self.repo
                    .get(id)
                    .map(|t| !t.state.is_terminal() && t.state != TaskState::Scheduled)
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        let mut n = 0;
        for id in &matched {
            self.cancel_task(id).await?;
            n += 1;
        }
        Ok(n)
    }

    pub async fn batch_trash(&self, ids: &[TaskId]) -> Result<usize, CoreError> {
        let mut n = 0;
        for id in ids {
            if self.repo.get(id).is_some() {
                self.move_to_trash(id).await?;
                n += 1;
            }
        }
        Ok(n)
    }

    /// 对满足条件的任务逐条执行同步操作并计数
    fn batch_where<F>(&self, ids: &[TaskId], pred: F, op: impl Fn(&TaskId) -> Result<(), CoreError>) -> Result<usize, CoreError>
    where
        F: Fn(&DownloadTask) -> bool,
    {
        let mut n = 0;
        for id in ids {
            if let Some(t) = self.repo.get(id) {
                if pred(&t) {
                    op(id)?;
                    n += 1;
                }
            }
        }
        Ok(n)
    }

    /// 用例：进程启动后恢复所有被中断的任务，并处理到点的定时任务
    pub async fn resume_interrupted(&self) -> Result<usize, CoreError> {
        let candidates: Vec<DownloadTask> = self
            .repo
            .list()
            .into_iter()
            .filter(|t| {
                !t.in_trash
                    && matches!(t.state, TaskState::Downloading | TaskState::Queued | TaskState::Scheduled)
            })
            .collect();

        let mut count = 0;
        for mut task in candidates {
            // 定时任务未到点：保持 Scheduled，不启动
            if task.state == TaskState::Scheduled {
                if let Some(at) = task.scheduled_at {
                    if at > Utc::now() {
                        continue;
                    }
                }
            }
            task.state = TaskState::Downloading;
            task.scheduled_at = None;
            self.repo.upsert(task.clone())?;
            self.spawn_download(task);
            count += 1;
        }
        Ok(count)
    }

    /// 由 UI 周期性调用：把到点的 Scheduled 任务启动
    pub async fn process_scheduled(&self) -> Result<usize, CoreError> {
        let now = Utc::now();
        let due: Vec<DownloadTask> = self
            .repo
            .list()
            .into_iter()
            .filter(|t| {
                !t.in_trash
                    && t.state == TaskState::Scheduled
                    && t.scheduled_at.map(|at| at <= now).unwrap_or(false)
            })
            .collect();
        let mut count = 0;
        for mut task in due {
            task.state = TaskState::Downloading;
            task.scheduled_at = None;
            self.repo.upsert(task.clone())?;
            self.events.publish_snapshot(task.snapshot(0));
            self.spawn_download(task);
            count += 1;
        }
        Ok(count)
    }

    /// 发布"任务已添加"事件与初始快照
    fn publish_task_added(&self, snapshot: &TaskSnapshot) {
        self.events.publish_event(AppEvent::TaskAdded { task: snapshot.clone() });
        self.events.publish_snapshot(snapshot.clone());
    }
}
