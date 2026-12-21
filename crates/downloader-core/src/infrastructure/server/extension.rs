//! 本地 HTTP 服务：供浏览器扩展通过 fetch 提交下载任务。
//!
//! 只监听 127.0.0.1，不对外暴露。CORS 仅允许浏览器扩展来源
//! （`chrome-extension://`、`moz-extension://`、`safari-web-extension://` 等）
//! 与本机调试来源，避免任意网页调用本地接口。

use std::sync::Arc;

use axum::extract::State;
use axum::http::{header, Method};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tower_http::cors::{AllowOrigin, CorsLayer};

use crate::application::DownloadService;
use crate::domain::TaskSnapshot;
use crate::infrastructure::error::CoreError;

/// 应用状态：本地服务持有的下载服务句柄
#[derive(Clone)]
pub struct ServerState {
    pub service: Arc<DownloadService>,
}

/// 新建任务请求体
#[derive(Debug, Deserialize)]
pub struct AddTaskRequest {
    pub url: String,
    pub file_name: Option<String>,
}

/// 统一 API 响应
#[derive(Debug, Serialize)]
#[serde(tag = "ok", rename_all = "lowercase")]
pub enum ApiResponse {
    Success { data: TaskSnapshot },
    Error { message: String },
}

impl IntoResponse for ApiResponse {
    fn into_response(self) -> axum::response::Response {
        Json(self).into_response()
    }
}

/// 判断请求来源是否允许访问本地 API。
///
/// 允许：
/// - 各浏览器扩展来源（任何 `*-extension://` 或 `extension://`）
/// - 本机 http 调试来源（`localhost` / `127.0.0.1`）
pub(crate) fn is_allowed_origin(origin: &str) -> bool {
    let lower = origin.to_ascii_lowercase();
    if lower.starts_with("http://localhost") || lower.starts_with("http://127.0.0.1") {
        return true;
    }
    match lower.split_once("://") {
        Some((scheme, _)) => {
            scheme == "extension" || scheme == "chrome-extension" || scheme.ends_with("-extension")
        }
        None => false,
    }
}

/// 构建给浏览器扩展使用的 axum Router
pub fn build_extension_router(service: Arc<DownloadService>) -> Router {
    let state = ServerState { service };

    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(|origin, _parts| {
            origin.to_str().map(is_allowed_origin).unwrap_or(false)
        }))
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([header::CONTENT_TYPE]);

    Router::new()
        .route("/api/tasks", post(add_task).get(list_tasks))
        .route("/api/health", get(health))
        .with_state(state)
        .layer(cors)
}

async fn health() -> &'static str {
    "ok"
}

async fn add_task(
    State(state): State<ServerState>,
    Json(req): Json<AddTaskRequest>,
) -> ApiResponse {
    match state.service.add_task(req.url, req.file_name).await {
        Ok(snapshot) => ApiResponse::Success { data: snapshot },
        Err(err) => ApiResponse::Error {
            message: err.to_string(),
        },
    }
}

async fn list_tasks(State(state): State<ServerState>) -> Json<Vec<TaskSnapshot>> {
    Json(state.service.list_tasks())
}

/// 将 CoreError 转换为 API 错误消息（供扩展层复用）
pub fn error_message(err: &CoreError) -> String {
    err.to_string()
}

#[cfg(test)]
mod tests {
    use super::is_allowed_origin;

    #[test]
    fn allows_browser_extension_origins() {
        for origin in [
            "chrome-extension://abcdefghijklmnop",
            "moz-extension://1234-5678",
            "safari-web-extension://ABCDEF",
            "edge-extension://abcdef",
            "opera-extension://abcdef",
            "extension://abcdef",
        ] {
            assert!(is_allowed_origin(origin), "应允许扩展来源: {origin}");
        }
    }

    #[test]
    fn allows_local_debug_origins() {
        assert!(is_allowed_origin("http://localhost:3000"));
        assert!(is_allowed_origin("http://127.0.0.1:8080"));
    }

    #[test]
    fn rejects_regular_web_origins() {
        for origin in [
            "https://evil.example",
            "http://example.com",
            "https://chrome-extension.evil.example",
            "null",
        ] {
            assert!(!is_allowed_origin(origin), "应拒绝网页来源: {origin}");
        }
    }
}
