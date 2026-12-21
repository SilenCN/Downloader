//! 应用事件：除进度快照外，任务生命周期中的关键节点事件。

use serde::Serialize;

use crate::domain::task::{TaskId, TaskSnapshot};

/// 事件名称常量，前端据此订阅
pub const EVENT_TASK_SNAPSHOT: &str = "task://snapshot";
pub const EVENT_TASK_ADDED: &str = "task://added";
pub const EVENT_TASK_COMPLETED: &str = "task://completed";
pub const EVENT_TASK_FAILED: &str = "task://failed";
pub const EVENT_TASK_REMOVED: &str = "task://removed";

/// 应用事件枚举
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AppEvent {
    TaskAdded { task: TaskSnapshot },
    TaskCompleted { task: TaskSnapshot },
    TaskFailed { task: TaskSnapshot, reason: String },
    TaskRemoved { id: TaskId },
}
