//! 领域层：纯业务逻辑与数据结构，不依赖任何框架或 IO 实现。
//!
//! 这一层只回答「下载任务是什么、有哪些状态、如何分段」，
//! 不关心「怎么发 HTTP 请求、怎么写入磁盘、怎么通知 UI」。

pub mod segment;
pub mod task;

pub use segment::Segment;
pub use task::{DownloadTask, SegmentProgress, TaskId, TaskSnapshot, TaskState};
