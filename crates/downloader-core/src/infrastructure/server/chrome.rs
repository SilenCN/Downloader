//! 本地 HTTP 服务：供 Chrome 扩展通过 fetch 提交下载任务。
//!
//! 只监听 127.0.0.1，不对外暴露。CORS 允许 chrome-extension:// 来源。

use std::sync::Arc;

use axum::extract::State;
use axum::http::{header, Method};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tower_http::cors::{Any, CorsLayer};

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

/// 构建给 Chrome 扩展使用的 axum Router
pub fn build_chrome_router(service: Arc<DownloadService>) -> Router {
    let state = ServerState { service };

    let cors = CorsLayer::new()
        .allow_origin(Any)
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
