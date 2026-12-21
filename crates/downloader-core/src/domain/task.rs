//! 实体：下载任务，以及对外暴露的任务快照。
//!
//! 断点续传的核心：`SegmentProgress` 记录每个分段已下载的连续字节数，
//! 随任务一起持久化。恢复时从 `start + downloaded` 处继续请求与写入。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::segment::Segment;

/// 任务唯一标识
pub type TaskId = String;

/// 任务状态机
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskState {
    /// 排队中（刚创建）
    #[default]
    Queued,
    /// 定时等待中（到点自动开始）
    Scheduled,
    /// 下载中
    Downloading,
    /// 已暂停
    Paused,
    /// 已完成
    Completed,
    /// 失败
    Failed,
    /// 已取消
    Cancelled,
}

impl TaskState {
    /// 是否为终态（不可自动恢复下载）
    pub fn is_terminal(self) -> bool {
        matches!(self, TaskState::Completed | TaskState::Cancelled)
    }

    /// 是否为活动状态（进行中/排队/定时/暂停）
    pub fn is_active(self) -> bool {
        matches!(
            self,
            TaskState::Downloading | TaskState::Queued | TaskState::Scheduled | TaskState::Paused
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            TaskState::Queued => "排队中",
            TaskState::Scheduled => "定时等待",
            TaskState::Downloading => "下载中",
            TaskState::Paused => "已暂停",
            TaskState::Completed => "已完成",
            TaskState::Failed => "失败",
            TaskState::Cancelled => "已取消",
        }
    }
}

/// 单个分段的断点进度。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SegmentProgress {
    pub index: usize,
    /// 分段起始字节（含）
    pub start: u64,
    /// 分段结束字节（含）；未知大小时为 u64::MAX
    pub end: u64,
    /// 该分段已连续下载的字节数
    pub downloaded: u64,
}

impl SegmentProgress {
    /// 由分段值对象创建初始进度（0）
    pub fn new(segment: &Segment) -> Self {
        Self {
            index: segment.index,
            start: segment.start,
            end: segment.end,
            downloaded: 0,
        }
    }

    /// 下一个应请求的字节偏移
    pub fn next_offset(&self) -> u64 {
        self.start.saturating_add(self.downloaded)
    }

    /// 该分段是否已完成
    pub fn is_complete(&self) -> bool {
        if self.end == u64::MAX {
            return false;
        }
        self.next_offset() > self.end
    }
}

/// 下载任务实体：持有身份、来源、目标、进度与状态。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadTask {
    pub id: TaskId,
    pub url: String,
    /// 展示用的文件名
    pub file_name: String,
    /// 完整保存路径（最终文件）
    pub save_path: String,
    /// 文件总大小（探测不到时为 None）
    pub total_size: Option<u64>,
    /// 已下载字节数
    pub downloaded: u64,
    /// 当前状态
    pub state: TaskState,
    /// 创建时间
    pub created_at: DateTime<Utc>,
    /// 并发连接数
    pub connections: usize,
    /// 失败原因
    pub error: Option<String>,
    /// 各分段的断点进度（断点续传的关键持久化数据）
    pub segments: Vec<SegmentProgress>,

    // ===== IDM 风格增强字段（均带默认值，兼容旧数据） =====
    /// 是否位于回收站
    #[serde(default)]
    pub in_trash: bool,
    /// 已自动重试次数
    #[serde(default)]
    pub retry_count: u32,
    /// 定时开始时间（Some 表示等待到点自动下载）
    #[serde(default)]
    pub scheduled_at: Option<DateTime<Utc>>,
}

impl DownloadTask {
    /// 创建一个新任务。`connections` 至少为 1。
    pub fn new(
        url: impl Into<String>,
        file_name: impl Into<String>,
        save_dir: impl Into<String>,
        connections: usize,
    ) -> Self {
        let id = Uuid::new_v4().to_string();
        let file_name = file_name.into();
        let save_path = std::path::Path::new(&save_dir.into())
            .join(&file_name)
            .to_string_lossy()
            .into_owned();
        Self {
            id,
            url: url.into(),
            file_name,
            save_path,
            total_size: None,
            downloaded: 0,
            state: TaskState::Queued,
            created_at: Utc::now(),
            connections: connections.max(1),
            error: None,
            segments: Vec::new(),
            in_trash: false,
            retry_count: 0,
            scheduled_at: None,
        }
    }

    /// 下载进度（0.0 ~ 1.0）。总大小未知时返回 0。
    pub fn progress(&self) -> f64 {
        match self.total_size {
            Some(total) if total > 0 => (self.downloaded as f64 / total as f64).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }

    /// 生成一个面向 UI 的不可变快照。
    pub fn snapshot(&self, speed_bps: u64) -> TaskSnapshot {
        TaskSnapshot {
            id: self.id.clone(),
            url: self.url.clone(),
            file_name: self.file_name.clone(),
            save_path: self.save_path.clone(),
            total_size: self.total_size,
            downloaded: self.downloaded,
            progress: self.progress(),
            speed_bps,
            state: self.state,
            error: self.error.clone(),
            created_at: self.created_at,
            connections: self.connections,
            in_trash: self.in_trash,
            retry_count: self.retry_count,
            scheduled_at: self.scheduled_at,
        }
    }
}

/// 任务快照：UI 通过它渲染，避免直接暴露可变实体。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskSnapshot {
    pub id: TaskId,
    pub url: String,
    pub file_name: String,
    pub save_path: String,
    pub total_size: Option<u64>,
    pub downloaded: u64,
    /// 0.0 ~ 1.0
    pub progress: f64,
    /// 每秒字节数
    pub speed_bps: u64,
    pub state: TaskState,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,

    // ===== IDM 风格增强字段 =====
    #[serde(default)]
    pub connections: usize,
    #[serde(default)]
    pub in_trash: bool,
    #[serde(default)]
    pub retry_count: u32,
    #[serde(default)]
    pub scheduled_at: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_is_clamped_and_handles_unknown_size() {
        let mut task = DownloadTask::new("https://x/y", "y", "/tmp", 8);
        assert_eq!(task.progress(), 0.0);
        task.total_size = Some(100);
        task.downloaded = 40;
        assert!((task.progress() - 0.4).abs() < 1e-9);
        task.downloaded = 200;
        assert_eq!(task.progress(), 1.0);
    }

    #[test]
    fn connections_at_least_one() {
        let task = DownloadTask::new("https://x/y", "y", "/tmp", 0);
        assert_eq!(task.connections, 1);
    }

    #[test]
    fn new_task_has_idm_defaults() {
        let task = DownloadTask::new("https://x/y", "y", "/tmp", 8);
        assert!(!task.in_trash);
        assert_eq!(task.retry_count, 0);
        assert!(task.scheduled_at.is_none());
    }

    #[test]
    fn segment_progress_next_offset_and_completion() {
        let seg = Segment {
            index: 0,
            start: 100,
            end: 199,
        };
        let mut p = SegmentProgress::new(&seg);
        assert_eq!(p.next_offset(), 100);
        assert!(!p.is_complete());
        p.downloaded = 100;
        assert_eq!(p.next_offset(), 200);
        assert!(p.is_complete());
    }

    #[test]
    fn segment_progress_unknown_size_never_complete_by_offset() {
        let p = SegmentProgress {
            index: 0,
            start: 0,
            end: u64::MAX,
            downloaded: u64::MAX - 1,
        };
        assert!(!p.is_complete());
    }
}
