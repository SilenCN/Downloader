//! 后台传输执行：单任务生命周期（分段并发 → 断点续传 → 失败重试 → 收尾）。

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
use crate::application::settings::SettingsStore;
use crate::domain::task::{DownloadTask, SegmentProgress, TaskId, TaskState};
use crate::infrastructure::error::CoreError;
use crate::infrastructure::rate_limiter::RateLimiter;

use super::util::{build_segments, play_completion_sound};
use super::DownloadService;

/// 每个运行任务的共享计数与状态
pub(super) struct Runtime {
    pub(super) downloaded: Arc<AtomicU64>,
    pub(super) cancelled: Arc<AtomicBool>,
    #[allow(dead_code)]
    pub(super) paused: Arc<AtomicBool>,
    pub(super) segments: Arc<tokio::sync::Mutex<Vec<SegmentProgress>>>,
}

impl DownloadService {
    /// 在后台启动一个任务的下载流程
    pub(super) fn spawn_download(&self, task: DownloadTask) {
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
        let (receiver, runtime) =
            Self::init_runtime(&mut task, &control, &repo, &runtimes, save_dir)?;

        let save_path = PathBuf::from(&task.save_path);
        let temp_path = save_path.with_extension("downloading");
        writer.prepare(&temp_path, task.total_size).await?;

        let speed_handle = Self::spawn_speed_reporter(
            id.clone(),
            Arc::clone(&runtime),
            Arc::clone(&repo),
            Arc::clone(&events),
        );

        let (first_error, was_cancelled) = Self::drive_segments(
            &mut task, &http, &writer, &repo, &events, &runtime, &receiver, semaphore, &limiter,
            &settings, &temp_path,
        )
        .await?;

        speed_handle.abort();

        let final_segments = runtime.segments.lock().await.clone();
        task.segments = final_segments;
        task.downloaded = runtime.downloaded.load(Ordering::Relaxed);

        Self::finish_task(
            &mut task, first_error, was_cancelled, &writer, &repo, &events, &settings, &temp_path,
            &save_path,
        )
        .await?;

        {
            let mut guard = runtimes.lock().unwrap();
            if guard.get(&id).map(|rt| Arc::ptr_eq(rt, &runtime)).unwrap_or(false) {
                guard.remove(&id);
            }
        }
        control.remove(&id);
        Ok(())
    }

    /// 初始化任务运行态与控制通道，返回控制信号订阅
    fn init_runtime(
        task: &mut DownloadTask,
        control: &Shared<dyn TaskControl>,
        repo: &Shared<dyn TaskRepository>,
        runtimes: &Arc<Mutex<HashMap<TaskId, Arc<Runtime>>>>,
        save_dir: PathBuf,
    ) -> Result<(tokio::sync::watch::Receiver<bool>, Arc<Runtime>), CoreError> {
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
        runtimes.lock().unwrap().insert(id, Arc::clone(&runtime));
        Ok((receiver, runtime))
    }

    /// 驱动各分段并发下载，失败时按配置自动重试（断点从 runtime.segments 继续）
    #[allow(clippy::too_many_arguments)]
    async fn drive_segments(
        task: &mut DownloadTask,
        http: &Shared<dyn HttpClient>,
        writer: &Shared<dyn FileWriter>,
        repo: &Shared<dyn TaskRepository>,
        events: &Shared<dyn EventPublisher>,
        runtime: &Arc<Runtime>,
        receiver: &tokio::sync::watch::Receiver<bool>,
        semaphore: Arc<tokio::sync::Semaphore>,
        limiter: &Arc<RateLimiter>,
        settings: &SettingsStore,
        temp_path: &PathBuf,
    ) -> Result<(Option<CoreError>, bool), CoreError> {
        let max_retries = settings.max_retries();
        let retry_delay = settings.retry_delay_secs();

        loop {
            let first_error = Self::run_segment_round(
                &task.url, http, writer, runtime, receiver, &semaphore, limiter, temp_path,
            )
            .await?;

            if first_error.is_none() || runtime.cancelled.load(Ordering::Relaxed) {
                return Ok((first_error, runtime.cancelled.load(Ordering::Relaxed)));
            }
            if task.retry_count >= max_retries {
                return Ok((first_error, false));
            }

            task.retry_count += 1;
            let err = first_error.clone().unwrap();
            task.error = Some(format!("{}（第 {} 次重试中…）", err, task.retry_count));
            {
                let segs = runtime.segments.lock().await.clone();
                task.segments = segs;
                task.downloaded = runtime.downloaded.load(Ordering::Relaxed);
            }
            let _ = repo.upsert(task.clone());
            events.publish_snapshot(task.snapshot(0));
            tokio::time::sleep(Duration::from_secs(retry_delay)).await;
        }
    }

    /// 启动一轮所有未完成分段的并发下载，返回首个错误（若有）
    #[allow(clippy::too_many_arguments)]
    async fn run_segment_round(
        url: &str,
        http: &Shared<dyn HttpClient>,
        writer: &Shared<dyn FileWriter>,
        runtime: &Arc<Runtime>,
        receiver: &tokio::sync::watch::Receiver<bool>,
        semaphore: &Arc<tokio::sync::Semaphore>,
        limiter: &Arc<RateLimiter>,
        temp_path: &PathBuf,
    ) -> Result<Option<CoreError>, CoreError> {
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
            let http = Arc::clone(http);
            let writer = Arc::clone(writer);
            let runtime = Arc::clone(runtime);
            let limiter = Arc::clone(limiter);
            let url = url.to_string();
            let temp_path = temp_path.clone();
            let mut receiver = receiver.clone();
            results.push(tokio::spawn(async move {
                let _permit = permit;
                Self::download_segment(
                    &url, segment, &temp_path, http, writer, runtime, limiter, &mut receiver,
                )
                .await
            }));
        }

        let mut first_error = None;
        for handle in results {
            let outcome = handle.await.map_err(|e| CoreError::Internal(e.to_string()))?;
            if let Err(e) = outcome {
                if first_error.is_none() {
                    first_error = Some(e);
                }
            }
        }
        Ok(first_error)
    }

    /// 任务收尾：失败 / 取消 / 完成三种终态
    #[allow(clippy::too_many_arguments)]
    async fn finish_task(
        task: &mut DownloadTask,
        first_error: Option<CoreError>,
        was_cancelled: bool,
        writer: &Shared<dyn FileWriter>,
        repo: &Shared<dyn TaskRepository>,
        events: &Shared<dyn EventPublisher>,
        settings: &SettingsStore,
        temp_path: &PathBuf,
        save_path: &PathBuf,
    ) -> Result<(), CoreError> {
        if let Some(err) = first_error {
            task.state = TaskState::Failed;
            task.error = Some(err.to_string());
            let snapshot = task.snapshot(0);
            repo.upsert(task.clone())?;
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
            writer.finalize(temp_path, save_path).await?;
            task.state = TaskState::Completed;
            task.error = None;
            if let Some(total) = task.total_size {
                task.downloaded = total;
            }
            let snapshot = task.snapshot(0);
            repo.upsert(task.clone())?;
            events.publish_event(AppEvent::TaskCompleted {
                task: snapshot.clone(),
            });
            events.publish_snapshot(snapshot);
            if settings.sound_on_complete() {
                play_completion_sound();
            }
        }
        Ok(())
    }

    /// 下载单个分段：从 next_offset 继续，限速，处理暂停/取消
    #[allow(clippy::too_many_arguments)]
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
