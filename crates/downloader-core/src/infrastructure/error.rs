//! 核心错误类型：贯穿各层，统一转换外部错误。

use thiserror::Error;

/// 核心库统一错误
#[derive(Debug, Error, Clone)]
pub enum CoreError {
    #[error("HTTP 请求错误: {0}")]
    Http(String),

    #[error("文件操作错误: {0}")]
    Io(String),

    #[error("序列化错误: {0}")]
    Serialization(String),

    #[error("任务不存在: {0}")]
    TaskNotFound(String),

    #[error("内部错误: {0}")]
    Internal(String),
}

impl From<reqwest::Error> for CoreError {
    fn from(err: reqwest::Error) -> Self {
        CoreError::Http(err.to_string())
    }
}

impl From<std::io::Error> for CoreError {
    fn from(err: std::io::Error) -> Self {
        CoreError::Io(err.to_string())
    }
}

impl From<serde_json::Error> for CoreError {
    fn from(err: serde_json::Error) -> Self {
        CoreError::Serialization(err.to_string())
    }
}

impl From<tokio::task::JoinError> for CoreError {
    fn from(err: tokio::task::JoinError) -> Self {
        CoreError::Internal(err.to_string())
    }
}
