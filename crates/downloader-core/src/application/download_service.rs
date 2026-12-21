//! 下载服务：应用层核心用例编排。
//!
//! 职责：
//! - 创建任务、探测资源、计算分段
//! - 并发调度各分段下载（支持断点续传、全局限速）
//! - 处理暂停 / 继续 / 取消 / 失败自动重试
//! - 统计速度与进度并通过事件发布
//! - 进程重启后恢复中断的任务、定时到点自动启动
//! - 批量操作与回收站
//!
//! 它只依赖 `ports` 中的 trait，不认识 reqwest / 磁盘 / egui。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::Utc;
use futures_util::StreamExt;

use crate::application::events::AppEvent;
use crate::application::ports::{
    EventPublisher, FileWriter, HttpClient, Shared, TaskControl, TaskRepository,
};
use crate::application::settings::SettingsStore;
use crate::domain::segment::Segment;
use crate::domain::task::{DownloadTask, SegmentProgress, TaskId, TaskSnapshot, TaskState};
use crate::infrastructure::error::CoreError;
use crate::infrastructure::rate_limiter::RateLimiter;
use crate::infrastructure::ReqwestClient;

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

/// 每个运行任务的共享计数与状态
struct Runtime {
    downloaded: Arc<AtomicU64>,
    cancelled: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    segments: Arc<tokio::sync::Mutex<Vec<SegmentProgress>>>,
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

    /// 创建新任务（可选：定时、连接数覆盖）
    pub async fn add_task_with_options(
        &self,
        url: String,
        file_name: Option<String>,
        scheduled_at: Option<chrono::DateTime<Utc>>,
        connections: Option<usize>,
    ) -> Result<TaskSnapshot, CoreError> {
        let meta = self.http.probe(&url).await?;
        let name = file_name
            .filter(|s| !s.trim().is_empty())
            .or_else(|| meta.suggested_name.clone())
            .unwrap_or_else(|| derive_name_from_url(&url));

        let conns = connections.unwrap_or_else(|| self.settings.connections());
        let mut task = DownloadTask::new(
            url,
            name,
            self.settings.get().save_dir,
            conns,
        );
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
        self.events.publish_event(AppEvent::TaskAdded { task: snapshot.clone() });
        self.events.publish_snapshot(snapshot.clone());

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
        self.add_task_with_options(url, file_name, None, None).await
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
        let ids: Vec<TaskId> = self.repo.list().into_iter().filter(|t| t.in_trash).map(|t| t.id).collect();
        for id in &ids {
            self.repo.remove(id)?;
            self.control.remove(id);
            self.events.publish_event(AppEvent::TaskRemoved { id: id.clone() });
        }
        Ok(ids.len())
    }

    // ===== 批量用例 =====

    pub async fn batch_pause(&self, ids: &[TaskId]) -> Result<usize, CoreError> {
        let mut n = 0;
        for id in ids {
            if let Some(t) = self.repo.get(id) {
                if t.state == TaskState::Downloading {
                    self.pause_task(id)?;
                    n += 1;
                }
            }
        }
        Ok(n)
    }

    pub async fn batch_resume(&self, ids: &[TaskId]) -> Result<usize, CoreError> {
        let mut n = 0;
        for id in ids {
            if let Some(t) = self.repo.get(id) {
                if matches!(t.state, TaskState::Paused | TaskState::Failed | TaskState::Cancelled) {
                    self.resume_task(id)?;
                    n += 1;
                }
            }
        }
        Ok(n)
    }

    pub async fn batch_cancel(&self, ids: &[TaskId]) -> Result<usize, CoreError> {
        let mut n = 0;
        for id in ids {
            let t = self.repo.get(id);
            if let Some(t) = t {
                if !t.state.is_terminal() && t.state != TaskState::Scheduled {
                    self.cancel_task(id).await?;
                    n += 1;
                }
            }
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

    /// 在后台启动一个任务的下载流程
    fn spawn_download(&self, task: DownloadTask) {
        let http = Arc::clone(&self.http);
        let writer = Arc::clone(&self.writer);
        let repo = Arc::clone(&self.repo);
        let events = Arc::clone(&self.events);
        let semaphore = Arc::clone(&self.semaphore);
        let runtimes = Arc::clone(&self.runtimes);
        let control = Arc::clone(&self.control);
        let limiter = Arc::clone(&self.limiter);
        let settings = Arc::clone(&self.settings);
        let save_dir = PathBuf::from(settings.get().save_dir);

        tokio::spawn(async move {
            if let Err(err) = Self::run_task(
                task, http, writer, repo, events, control, semaphore, runtimes, limiter, settings,
                save_dir,
            )
            .await
            {
                tracing::error!("下载任务执行失败: {}", err);
            }
        });
    }

    /// 执行单个任务：分段并发下载（可从断点恢复，支持失败重试）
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
        limiter: Arc<RateLimiter>,
        settings: Arc<SettingsStore>,
        save_dir: PathBuf,
    ) -> Result<(), CoreError> {
        let id = task.id.clone();

        control.create(&id);
        let receiver = control
            .subscribe(&id)
            .ok_or_else(|| CoreError::Internal("控制信号注册失败".into()))?;

        task.state = TaskState::Downloading;
        task.save_path = save_dir.join(&task.file_name).to_string_lossy().into_owned();
        task.error = None;

        if task.segments.is_empty() {
            task.segments = build_segments(task.total_size, task.connections);
        }

        let resumed_downloaded: u64 = task.segments.iter().map(|s| s.downloaded).sum();
        task.downloaded = resumed_downloaded;
        repo.upsert(task.clone())?;

        let runtime = Arc::new(Runtime {
            downloaded: Arc::new(AtomicU64::new(resumed_downloaded)),
            cancelled: Arc::new(AtomicBool::new(false)),
            paused: Arc::new(AtomicBool::new(false)),
            segments: Arc::new(tokio::sync::Mutex::new(task.segments.clone())),
        });
        runtimes.lock().unwrap().insert(id.clone(), Arc::clone(&runtime));

        let save_path = PathBuf::from(&task.save_path);
        let temp_path = save_path.with_extension("downloading");
        writer.prepare(&temp_path, task.total_size).await?;

        let speed_handle = Self::spawn_speed_reporter(
            id.clone(),
            Arc::clone(&runtime),
            Arc::clone(&repo),
            Arc::clone(&events),
        );

        // 并发下载各分段，失败时按配置自动重试（断点从 runtime.segments 继续）
        let max_retries = settings.max_retries();
        let retry_delay = settings.retry_delay_secs();
        let mut first_error: Option<CoreError>;

        loop {
            let mut results = Vec::new();
            let current_segments = runtime.segments.lock().await.clone();
            for segment in current_segments {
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
                let limiter = Arc::clone(&limiter);
                let url = task.url.clone();
                let temp_path = temp_path.clone();
                let mut receiver = receiver.clone();
                let handle = tokio::spawn(async move {
                    let _permit = permit;
                    Self::download_segment(
                        &url, segment, &temp_path, http, writer, runtime, limiter, &mut receiver,
                    )
                    .await
                });
                results.push(handle);
            }

            first_error = None;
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

            // 成功或被取消：跳出重试循环
            if first_error.is_none() || runtime.cancelled.load(Ordering::Relaxed) {
                break;
            }

            // 重试次数耗尽：跳出，交给下方标记为 Failed
            if task.retry_count >= max_retries {
                break;
            }

            task.retry_count += 1;
            let err = first_error.clone().unwrap();
            task.error = Some(format!("{}（第 {} 次重试中…）", err, task.retry_count));
            // 同步进度到 repo 并发布快照
            {
                let segs = runtime.segments.lock().await.clone();
                task.segments = segs;
                task.downloaded = runtime.downloaded.load(Ordering::Relaxed);
            }
            let _ = repo.upsert(task.clone());
            events.publish_snapshot(task.snapshot(0));
            tokio::time::sleep(Duration::from_secs(retry_delay)).await;
        }

        speed_handle.abort();

        let final_segments = runtime.segments.lock().await.clone();
        task.segments = final_segments.clone();
        task.downloaded = runtime.downloaded.load(Ordering::Relaxed);
        let was_cancelled = runtime.cancelled.load(Ordering::Relaxed);

        if let Some(err) = first_error {
            // 重试已耗尽（或被取消打断）：标记为失败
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
            task.state = TaskState::Cancelled;
            repo.upsert(task.clone())?;
            events.publish_snapshot(task.snapshot(0));
        } else {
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
            if settings.sound_on_complete() {
                play_completion_sound();
            }
        }

        {
            let mut guard = runtimes.lock().unwrap();
            if guard.get(&id).map(|rt| Arc::ptr_eq(rt, &runtime)).unwrap_or(false) {
                guard.remove(&id);
            }
        }
        control.remove(&id);
        Ok(())
    }

    /// 下载单个分段：从 next_offset 继续，限速，处理暂停/取消
    async fn download_segment(
        url: &str,
        segment: SegmentProgress,
        path: &PathBuf,
        http: Shared<dyn HttpClient>,
        writer: Shared<dyn FileWriter>,
        runtime: Arc<Runtime>,
        limiter: Arc<RateLimiter>,
        receiver: &mut tokio::sync::watch::Receiver<bool>,
    ) -> Result<(), CoreError> {
        let mut offset = segment.next_offset();
        if segment.end != u64::MAX && offset > segment.end {
            return Ok(());
        }

        let mut stream = http.stream_range(url, offset, segment.end).await?;

        while let Some(chunk) = stream.next().await {
            loop {
                if runtime.cancelled.load(Ordering::Relaxed) {
                    return Ok(());
                }
                let is_paused = *receiver.borrow();
                runtime.paused.store(is_paused, Ordering::Relaxed);
                if !is_paused {
                    break;
                }
                if receiver.changed().await.is_err() {
                    return Ok(());
                }
            }

            let data = chunk?;
            if data.is_empty() {
                break;
            }

            // 全局限速：写入前等待令牌
            limiter.acquire(data.len()).await;

            writer.write_at(path, offset, &data).await?;
            let len = data.len() as u64;
            offset += len;
            runtime.downloaded.fetch_add(len, Ordering::Relaxed);

            {
                let mut segs = runtime.segments.lock().await;
                if let Some(seg) = segs.iter_mut().find(|s| s.index == segment.index) {
                    seg.downloaded += len;
                }
            }

            if segment.end == u64::MAX {
                continue;
            }
            if offset > segment.end {
                break;
            }
        }
        Ok(())
    }

    /// 速度采样器：每 500ms 计算速度、持久化断点、发布快照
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

/// 播放完成提示音（跨平台，失败静默忽略）
fn play_completion_sound() {
    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        let _ = Command::new("powershell")
            .args(["-c", "[console]::beep(880,200)"])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        use std::process::Command;
        let _ = Command::new("afplay")
            .arg("/System/Library/Sounds/Ping.aiff")
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        // 优先 paplay，其次 beep，均失败则静默
        if Command::new("paplay")
            .arg("/usr/share/sounds/freedesktop/stereo/complete.oga")
            .spawn()
            .is_err()
        {
            let _ = Command::new("beep").spawn();
        }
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
