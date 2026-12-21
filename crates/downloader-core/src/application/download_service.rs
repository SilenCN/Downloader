//! 下载服务：应用层核心用例编排。
//!
//! 职责：
//! - 创建任务、探测资源、计算分段
//! - 并发调度各分段下载（支持断点续传）
//! - 处理暂停 / 继续 / 取消
//! - 统计速度与进度并通过事件发布
//! - 进程重启后恢复中断的任务
//!
//! 它只依赖 `ports` 中的 trait，不认识 reqwest / 磁盘 / egui。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::StreamExt;

use crate::application::events::AppEvent;
use crate::application::ports::{
    EventPublisher, FileWriter, HttpClient, Shared, TaskControl, TaskRepository,
};
use crate::domain::segment::Segment;
use crate::domain::task::{DownloadTask, SegmentProgress, TaskId, TaskSnapshot, TaskState};
use crate::infrastructure::error::CoreError;

/// 下载服务配置
#[derive(Debug, Clone)]
pub struct DownloadConfig {
    /// 文件保存目录
    pub save_dir: PathBuf,
    /// 每个任务的并发连接数
    pub connections: usize,
    /// 全局同时进行的任务数上限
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

/// 每个运行任务的共享计数与状态
struct Runtime {
    /// 已下载字节数（所有分段累加，含恢复前的进度）
    downloaded: Arc<AtomicU64>,
    /// 取消标记
    cancelled: Arc<AtomicBool>,
    /// 暂停标记（由 TaskControl 的 watch 通道驱动，这里缓存当前值）
    paused: Arc<AtomicBool>,
    /// 各分段的实时进度（与任务持久化数据同步）
    segments: Arc<tokio::sync::Mutex<Vec<SegmentProgress>>>,
}

/// 下载服务
pub struct DownloadService {
    http: Shared<dyn HttpClient>,
    writer: Shared<dyn FileWriter>,
    repo: Shared<dyn TaskRepository>,
    events: Shared<dyn EventPublisher>,
    control: Shared<dyn TaskControl>,
    config: DownloadConfig,
    /// 全局并发闸门
    semaphore: Arc<tokio::sync::Semaphore>,
    /// 运行中任务的运行时表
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
        config: DownloadConfig,
    ) -> Self {
        let permits = config.max_concurrent_tasks.max(1);
        Self {
            http,
            writer,
            repo,
            events,
            control,
            config,
            semaphore: Arc::new(tokio::sync::Semaphore::new(permits)),
            runtimes: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// 用例：新建并开始一个下载任务
    pub async fn add_task(
        &self,
        url: String,
        file_name: Option<String>,
    ) -> Result<TaskSnapshot, CoreError> {
        // 1. 探测资源
        let meta = self.http.probe(&url).await?;

        // 2. 推导文件名
        let name = file_name
            .filter(|s| !s.trim().is_empty())
            .or_else(|| meta.suggested_name.clone())
            .unwrap_or_else(|| derive_name_from_url(&url));

        // 3. 构造实体
        let mut task = DownloadTask::new(
            url,
            name,
            self.config.save_dir.to_string_lossy().into_owned(),
            self.config.connections,
        );
        task.total_size = meta.total_size;

        // 4. 初始化分段断点进度
        task.segments = build_segments(task.total_size, task.connections);

        // 5. 落库
        self.repo.upsert(task.clone())?;

        // 6. 生成快照并发布「新增」事件
        let snapshot = task.snapshot(0);
        self.events
            .publish_event(AppEvent::TaskAdded { task: snapshot.clone() });
        self.events.publish_snapshot(snapshot.clone());

        // 7. 启动后台下载
        self.spawn_download(task);

        Ok(snapshot)
    }

    /// 用例：列出所有任务
    pub fn list_tasks(&self) -> Vec<TaskSnapshot> {
        self.repo
            .list()
            .into_iter()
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

    /// 用例：继续任务（支持断点续传）。
    ///
    /// - 若任务仍在运行（进程内暂停）：发继续信号唤醒等待中的分段。
    /// - 若进程已重启（无运行时）：从持久化的分段断点重新启动下载。
    pub fn resume_task(&self, id: &TaskId) -> Result<(), CoreError> {
        if let Some(mut task) = self.repo.get(id) {
            // Paused：暂停后继续；Failed / Cancelled：失败或取消后从断点重试
            if matches!(
                task.state,
                TaskState::Paused | TaskState::Failed | TaskState::Cancelled
            ) {
                // 只有「活跃且未取消」的运行时才能用信号唤醒；
                // 已取消/失败的运行时即将退出，必须重新启动才能续传。
                let has_live_runtime = self
                    .runtimes
                    .lock()
                    .unwrap()
                    .get(id)
                    .map(|rt| !rt.cancelled.load(Ordering::Relaxed))
                    .unwrap_or(false);

                task.state = TaskState::Downloading;
                task.error = None;
                self.repo.upsert(task.clone())?;
                self.events.publish_snapshot(task.snapshot(0));

                if has_live_runtime {
                    self.control.resume(id);
                } else {
                    // 无活跃运行时：从持久化的分段断点续传
                    self.spawn_download(task);
                }
            }
        }
        Ok(())
    }

    /// 用例：取消任务（保留已下载的分段进度，便于之后重试）
    pub async fn cancel_task(&self, id: &TaskId) -> Result<(), CoreError> {
        if let Some(mut task) = self.repo.get(id) {
            if !task.state.is_terminal() {
                task.state = TaskState::Cancelled;
                self.repo.upsert(task.clone())?;
                // 设置运行时取消标记，使各分段下载循环尽快退出
                if let Some(runtime) = self.runtimes.lock().unwrap().get(id) {
                    runtime.cancelled.store(true, Ordering::Relaxed);
                }
                self.control.cancel(id);
                self.events.publish_snapshot(task.snapshot(0));
            }
        }
        Ok(())
    }

    /// 用例：移除任务记录（不删除已下载文件）
    pub async fn remove_task(&self, id: &TaskId) -> Result<(), CoreError> {
        self.cancel_task(id).await?;
        self.repo.remove(id)?;
        self.control.remove(id);
        self.events.publish_event(AppEvent::TaskRemoved { id: id.clone() });
        Ok(())
    }

    /// 用例：进程启动后恢复所有被中断的任务。
    ///
    /// 将 `Downloading` / `Queued` 状态的任务重新调度，从各自的分段断点继续。
    /// `Paused` 状态由用户显式恢复，不自动继续。
    pub async fn resume_interrupted(&self) -> Result<usize, CoreError> {
        let candidates: Vec<DownloadTask> = self
            .repo
            .list()
            .into_iter()
            .filter(|t| matches!(t.state, TaskState::Downloading | TaskState::Queued))
            .collect();

        let mut count = 0;
        for mut task in candidates {
            task.state = TaskState::Downloading;
            self.repo.upsert(task.clone())?;
            self.spawn_download(task);
            count += 1;
        }
        Ok(count)
    }

    /// 在后台启动一个任务的下载流程
    fn spawn_download(&self, task: DownloadTask) {
        let http = Arc::clone(&self.http);
        let writer = Arc::clone(&self.writer);
        let repo = Arc::clone(&self.repo);
        let events = Arc::clone(&self.events);
        let semaphore = Arc::clone(&self.semaphore);
        let runtimes = Arc::clone(&self.runtimes);
        let control = Arc::clone(&self.control);
        let save_dir = self.config.save_dir.clone();

        tokio::spawn(async move {
            if let Err(err) = Self::run_task(
                task, http, writer, repo, events, control, semaphore, runtimes, save_dir,
            )
            .await
            {
                tracing::error!("下载任务执行失败: {}", err);
            }
        });
    }

    /// 执行单个任务：分段并发下载（可从断点恢复）
    #[allow(clippy::too_many_arguments)]
    async fn run_task(
        mut task: DownloadTask,
        http: Shared<dyn HttpClient>,
        writer: Shared<dyn FileWriter>,
        repo: Shared<dyn TaskRepository>,
        events: Shared<dyn EventPublisher>,
        control: Shared<dyn TaskControl>,
        semaphore: Arc<tokio::sync::Semaphore>,
        runtimes: Arc<Mutex<HashMap<TaskId, Arc<Runtime>>>>,
        save_dir: PathBuf,
    ) -> Result<(), CoreError> {
        let id = task.id.clone();

        // 注册控制信号
        control.create(&id);
        let receiver = control.subscribe(&id)
            .ok_or_else(|| CoreError::Internal("控制信号注册失败".into()))?;

        // 状态 -> 下载中，保存路径
        task.state = TaskState::Downloading;
        task.save_path = save_dir.join(&task.file_name).to_string_lossy().into_owned();
        task.error = None;

        // 若任务没有分段进度（兼容旧数据），重新构建
        if task.segments.is_empty() {
            task.segments = build_segments(task.total_size, task.connections);
        }

        // 计算已下载总量（含恢复前的进度）
        let resumed_downloaded: u64 = task.segments.iter().map(|s| s.downloaded).sum();
        task.downloaded = resumed_downloaded;
        repo.upsert(task.clone())?;

        // 准备运行时计数
        let runtime = Arc::new(Runtime {
            downloaded: Arc::new(AtomicU64::new(resumed_downloaded)),
            cancelled: Arc::new(AtomicBool::new(false)),
            paused: Arc::new(AtomicBool::new(false)),
            segments: Arc::new(tokio::sync::Mutex::new(task.segments.clone())),
        });
        runtimes.lock().unwrap().insert(id.clone(), Arc::clone(&runtime));

        // 准备文件（不截断，保留断点数据）
        let save_path = PathBuf::from(&task.save_path);
        let temp_path = save_path.with_extension("downloading");
        writer.prepare(&temp_path, task.total_size).await?;

        // 启动速度采样器
        let speed_handle = Self::spawn_speed_reporter(
            id.clone(),
            Arc::clone(&runtime),
            Arc::clone(&repo),
            Arc::clone(&events),
        );

        // 并发下载各分段（跳过已完成的分段）
        let mut results = Vec::new();
        for segment in task.segments.clone() {
            if segment.is_complete() {
                continue;
            }

            let permit = semaphore
                .clone()
                .acquire_owned()
                .await
                .map_err(|e| CoreError::Internal(e.to_string()))?;

            let http = Arc::clone(&http);
            let writer = Arc::clone(&writer);
            let runtime = Arc::clone(&runtime);
            let url = task.url.clone();
            let temp_path = temp_path.clone();
            let mut receiver = receiver.clone();

            let handle = tokio::spawn(async move {
                let _permit = permit;
                Self::download_segment(
                    &url, segment, &temp_path, http, writer, runtime, &mut receiver,
                )
                .await
            });
            results.push(handle);
        }

        // 等待所有分段完成
        let mut first_error: Option<CoreError> = None;
        for handle in results {
            match handle.await {
                Ok(Ok(())) => {}
                Ok(Err(e)) => {
                    if first_error.is_none() {
                        first_error = Some(e);
                    }
                }
                Err(e) => {
                    if first_error.is_none() {
                        first_error = Some(CoreError::Internal(e.to_string()));
                    }
                }
            }
        }

        // 停止速度采样
        speed_handle.abort();

        // 同步最终下载量与分段进度
        let final_segments = runtime.segments.lock().await.clone();
        task.segments = final_segments.clone();
        task.downloaded = runtime.downloaded.load(Ordering::Relaxed);
        let was_cancelled = runtime.cancelled.load(Ordering::Relaxed);

        if let Some(err) = first_error {
            // 失败：保留临时文件与分段进度，便于重试续传
            task.state = TaskState::Failed;
            task.error = Some(err.to_string());
            let snapshot = task.snapshot(0);
            repo.upsert(task)?;
            events.publish_event(AppEvent::TaskFailed {
                task: snapshot.clone(),
                reason: snapshot.error.clone().unwrap_or_default(),
            });
            events.publish_snapshot(snapshot);
        } else if was_cancelled {
            // 取消：保留进度与临时文件
            task.state = TaskState::Cancelled;
            repo.upsert(task.clone())?;
            events.publish_snapshot(task.snapshot(0));
        } else {
            // 成功：重命名临时文件为最终文件
            writer.finalize(&temp_path, &save_path).await?;
            task.state = TaskState::Completed;
            task.error = None;
            if let Some(total) = task.total_size {
                task.downloaded = total;
            }
            let snapshot = task.snapshot(0);
            repo.upsert(task)?;
            events.publish_event(AppEvent::TaskCompleted {
                task: snapshot.clone(),
            });
            events.publish_snapshot(snapshot);
        }

        // 仅当 map 中的运行时仍是自己时才移除，避免误删续传后新建的运行时
        {
            let mut guard = runtimes.lock().unwrap();
            if guard.get(&id).map(|rt| Arc::ptr_eq(rt, &runtime)).unwrap_or(false) {
                guard.remove(&id);
            }
        }
        control.remove(&id);
        Ok(())
    }

    /// 下载单个分段：从 `segment.next_offset()` 处继续，处理暂停/取消，按偏移写入
    async fn download_segment(
        url: &str,
        segment: SegmentProgress,
        path: &PathBuf,
        http: Shared<dyn HttpClient>,
        writer: Shared<dyn FileWriter>,
        runtime: Arc<Runtime>,
        receiver: &mut tokio::sync::watch::Receiver<bool>,
    ) -> Result<(), CoreError> {
        let mut offset = segment.next_offset();
        if segment.end != u64::MAX && offset > segment.end {
            return Ok(()); // 已完成
        }

        let mut stream = http.stream_range(url, offset, segment.end).await?;

        while let Some(chunk) = stream.next().await {
            // 检查控制状态
            loop {
                if runtime.cancelled.load(Ordering::Relaxed) {
                    return Ok(());
                }
                let is_paused = *receiver.borrow();
                runtime.paused.store(is_paused, Ordering::Relaxed);
                if !is_paused {
                    break;
                }
                // 等待状态变化（继续或取消）
                if receiver.changed().await.is_err() {
                    return Ok(());
                }
            }

            let data = chunk?;
            if data.is_empty() {
                break;
            }
            writer.write_at(path, offset, &data).await?;
            let len = data.len() as u64;
            offset += len;
            runtime.downloaded.fetch_add(len, Ordering::Relaxed);

            // 更新该分段的断点进度
            {
                let mut segs = runtime.segments.lock().await;
                if let Some(seg) = segs.iter_mut().find(|s| s.index == segment.index) {
                    seg.downloaded += len;
                }
            }

            // 未知大小的分段以 u64::MAX 为 end，遇到流结束即可
            if segment.end == u64::MAX {
                continue;
            }
            if offset > segment.end {
                break;
            }
        }
        Ok(())
    }

    /// 启动速度采样器：每 500ms 计算速度、持久化断点进度并发布快照
    fn spawn_speed_reporter(
        id: TaskId,
        runtime: Arc<Runtime>,
        repo: Shared<dyn TaskRepository>,
        events: Shared<dyn EventPublisher>,
    ) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut last = runtime.downloaded.load(Ordering::Relaxed);
            let mut interval = tokio::time::interval(Duration::from_millis(500));
            interval.tick().await;
            loop {
                interval.tick().await;
                let current = runtime.downloaded.load(Ordering::Relaxed);
                let delta = current.saturating_sub(last);
                last = current;
                let speed = (delta as f64 / 0.5) as u64;

                if let Some(mut task) = repo.get(&id) {
                    if task.state == TaskState::Downloading {
                        task.downloaded = current;
                        // 持久化分段断点进度
                        task.segments = runtime.segments.lock().await.clone();
                        let _ = repo.upsert(task.clone());
                        events.publish_snapshot(task.snapshot(speed));
                    }
                }

                if runtime.cancelled.load(Ordering::Relaxed) {
                    break;
                }
            }
        })
    }
}

/// 根据总大小与并发数构建分段断点进度
fn build_segments(total_size: Option<u64>, connections: usize) -> Vec<SegmentProgress> {
    match total_size {
        Some(total) if total > 0 => Segment::split(total, connections)
            .iter()
            .map(SegmentProgress::new)
            .collect(),
        // 未知大小：单连接流式下载
        _ => vec![SegmentProgress {
            index: 0,
            start: 0,
            end: u64::MAX,
            downloaded: 0,
        }],
    }
}

/// 从 URL 推导文件名
fn derive_name_from_url(url: &str) -> String {
    let without_query = url.split('?').next().unwrap_or(url);
    let name = without_query.rsplit('/').next().unwrap_or("download");
    if name.is_empty() {
        "download".to_string()
    } else {
        name.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derive_name_strips_query() {
        assert_eq!(
            derive_name_from_url("https://x.com/a/file.zip?token=1"),
            "file.zip"
        );
        assert_eq!(derive_name_from_url("https://x.com/"), "download");
    }

    #[test]
    fn build_segments_covers_total() {
        let segs = build_segments(Some(1000), 4);
        assert_eq!(segs.len(), 4);
        let total: u64 = segs.iter().map(|s| s.end - s.start + 1).sum();
        assert_eq!(total, 1000);
        assert!(segs.iter().all(|s| s.downloaded == 0));
    }

    #[test]
    fn build_segments_unknown_size_single() {
        let segs = build_segments(None, 8);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].end, u64::MAX);
    }
}
