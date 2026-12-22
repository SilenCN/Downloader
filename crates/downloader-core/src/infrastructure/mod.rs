//! 基础设施层：端口的具体实现。
//!
//! - `error`：核心错误类型
//! - `http`：基于 reqwest 的 HTTP 客户端
//! - `fs`：基于 tokio::fs 的文件写入器
//! - `persistence`：基于 JSON 文件的任务仓库
//! - `control`：基于 tokio::sync::watch 的任务控制
//! - `server`：基于 axum 的本地 HTTP 服务（浏览器扩展接入）
//! - `rate_limiter`：全局令牌桶限速器
//! - `autostart`：各平台开机自启动项（XDG / LaunchAgent / 注册表）
//! - `paths`：默认下载目录解析（支持移动端注入）

pub mod autostart;
pub mod control;
pub mod error;
pub mod fs;
pub mod http;
pub mod paths;
pub mod persistence;
pub mod rate_limiter;
pub mod server;

pub use control::WatchTaskControl;
pub use error::CoreError;
pub use fs::TokioFileWriter;
pub use http::ReqwestClient;
pub use persistence::JsonTaskRepository;
pub use rate_limiter::RateLimiter;
pub use server::build_extension_router;
