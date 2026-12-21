//! 集成测试：验证多线程分块下载引擎端到端工作。
//!
//! 启动一个支持 Range 请求的本地 HTTP 服务器，构造 8MB 测试数据，
//! 用 ReqwestClient + TokioFileWriter + DownloadService 下载，
//! 验证：文件完整、分块请求数 > 1、状态变为 Completed。

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use downloader_core::application::ports::{
    EventPublisher, FileWriter, HttpClient, TaskControl, TaskRepository,
};
use downloader_core::application::{AppEvent, DownloadService, SettingsStore};
use downloader_core::infrastructure::RateLimiter;
use downloader_core::domain::{DownloadTask, TaskId, TaskSnapshot};
use downloader_core::infrastructure::{
    CoreError, ReqwestClient, TokioFileWriter, WatchTaskControl,
};
const FILE_SIZE: usize = 8 * 1024 * 1024; // 8MB

/// 测试用 HTTP 服务器状态
#[derive(Clone)]
struct ServerState {
    data: Arc<Vec<u8>>,
    range_requests: Arc<AtomicUsize>,
}

/// 支持 Range 的 handler
async fn serve_file(State(state): State<ServerState>, req: Request) -> impl IntoResponse {
    let range_header = req
        .headers()
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    if let Some(range) = range_header {
        state.range_requests.fetch_add(1, Ordering::Relaxed);
        // 解析 "bytes=start-end"
        let spec = range.strip_prefix("bytes=").unwrap_or(&range);
        let mut parts = spec.split('-');
        let start: usize = parts.next().unwrap_or("0").parse().unwrap_or(0);
        let end: usize = parts
            .next()
            .unwrap_or("")
            .parse()
            .unwrap_or(state.data.len() - 1);
        let end = end.min(state.data.len() - 1);

        if start > end || start >= state.data.len() {
            return (
                StatusCode::RANGE_NOT_SATISFIABLE,
                [(header::CONTENT_RANGE, format!("bytes */{}", state.data.len()))],
                Vec::new(),
            )
                .into_response();
        }

        let slice = state.data[start..=end].to_vec();
        (
            StatusCode::PARTIAL_CONTENT,
            [
                (header::CONTENT_RANGE, format!("bytes {}-{}/{}", start, end, state.data.len())),
                (header::CONTENT_LENGTH, slice.len().to_string()),
            ],
            slice,
        )
            .into_response()
    } else {
        // 完整响应
        (
            StatusCode::OK,
            [(header::CONTENT_LENGTH, state.data.len().to_string())],
            state.data.as_ref().clone(),
        )
            .into_response()
    }
}

/// 内存任务仓库
struct MemRepo {
    tasks: std::sync::Mutex<HashMap<TaskId, DownloadTask>>,
}
impl TaskRepository for MemRepo {
    fn get(&self, id: &TaskId) -> Option<DownloadTask> {
        self.tasks.lock().unwrap().get(id).cloned()
    }
    fn list(&self) -> Vec<DownloadTask> {
        self.tasks.lock().unwrap().values().cloned().collect()
    }
    fn upsert(&self, task: DownloadTask) -> Result<(), CoreError> {
        self.tasks.lock().unwrap().insert(task.id.clone(), task);
        Ok(())
    }
    fn remove(&self, id: &TaskId) -> Result<(), CoreError> {
        self.tasks.lock().unwrap().remove(id);
        Ok(())
    }
}

/// 测试事件发布器（忽略事件）
struct NoopEvents;
impl EventPublisher for NoopEvents {
    fn publish_snapshot(&self, _snapshot: TaskSnapshot) {}
    fn publish_event(&self, _event: AppEvent) {}
}

#[tokio::test]
async fn test_multipart_download_end_to_end() {
    // 1. 构造测试数据（可识别的字节模式）
    let data: Vec<u8> = (0..FILE_SIZE).map(|i| (i % 251) as u8).collect();
    let data = Arc::new(data);
    let range_requests = Arc::new(AtomicUsize::new(0));

    let state = ServerState {
        data: Arc::clone(&data),
        range_requests: Arc::clone(&range_requests),
    };
    let app = Router::new().route("/file.bin", get(serve_file)).with_state(state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr: SocketAddr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let url = format!("http://{}/file.bin", addr);

    // 2. 组装服务
    let temp_dir = tempfile::tempdir().unwrap();
    let save_dir = temp_dir.path().to_path_buf();

    let mut test_settings = downloader_core::application::AppSettings::default();
    test_settings.save_dir = save_dir.to_string_lossy().into_owned();
    let settings_path = temp_dir.path().join("settings.json");
    std::fs::write(&settings_path, serde_json::to_string(&test_settings).unwrap()).unwrap();

    let http: Arc<dyn HttpClient> = Arc::new(ReqwestClient::new());
    let writer: Arc<dyn FileWriter> = Arc::new(TokioFileWriter);
    let repo: Arc<dyn TaskRepository> = Arc::new(MemRepo {
        tasks: std::sync::Mutex::new(HashMap::new()),
    });
    let events: Arc<dyn EventPublisher> = Arc::new(NoopEvents);
    let control: Arc<dyn TaskControl> = Arc::new(WatchTaskControl::new());
    let settings = Arc::new(SettingsStore::new(settings_path));
    let limiter = Arc::new(RateLimiter::new(0)); // 测试不限速

    let service = DownloadService::new(
        http, writer, repo, events, control, settings, limiter, None,
    );

    // 3. 创建任务并等待完成
    let snapshot = service
        .add_task(url, Some("downloaded.bin".to_string()))
        .await
        .unwrap();
    let task_id = snapshot.id;

    // 轮询等待完成
    let mut completed = false;
    for _ in 0..100 {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        let task = service.get_task(&task_id).unwrap();
        if task.state == downloader_core::domain::TaskState::Completed {
            completed = true;
            break;
        }
        if task.state == downloader_core::domain::TaskState::Failed {
            panic!("下载失败: {:?}", task.error);
        }
    }
    assert!(completed, "下载未在 10 秒内完成");

    // 4. 验证文件完整
    let downloaded_path = save_dir.join("downloaded.bin");
    let downloaded = tokio::fs::read(&downloaded_path).await.unwrap();
    assert_eq!(downloaded.len(), FILE_SIZE, "文件大小不匹配");
    assert_eq!(downloaded, *data, "文件内容不匹配");

    // 5. 验证确实发生了多分块请求（>1 个 Range 请求）
    let requests = range_requests.load(Ordering::Relaxed);
    assert!(requests > 1, "应发生多个 Range 请求，实际: {}", requests);

    println!("✓ 集成测试通过：8MB 文件通过 {} 个 Range 请求下载完成，内容校验一致", requests);
}
