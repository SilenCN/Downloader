//! 应用层：用例编排。
//!
//! 通过 `ports` 中定义的 trait 依赖基础设施，而不是依赖具体实现。

pub mod download_service;
pub mod events;
pub mod ports;

pub use download_service::{DownloadConfig, DownloadService};
pub use events::AppEvent;
