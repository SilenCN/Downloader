//! 断点续传验证测试。
//!
//! 构造一个「已下载一部分」的任务（模拟进程中断后的状态），
//! 验证恢复下载时：
//! 1. 从各分段的断点偏移继续请求（Range 起始正确）
//! 2. 最终文件与原始内容完全一致
//! 3. 已完成的分段被跳过

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::extract::{Request, State};
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use downloader_core::application::ports::{
    EventPublisher, FileWriter, HttpClient, TaskControl, TaskRepository,
};
use downloader_core::application::{AppEvent, AppSettings, DownloadService, SettingsStore};
use downloader_core::domain::{
    DownloadTask, SegmentProgress, TaskId, TaskSnapshot, TaskState,
};
use downloader_core::infrastructure::{CoreError, RateLimiter, ReqwestClient, TokioFileWriter, WatchTaskControl};

const FILE_SIZE: usize = 1000;
const CONNECTIONS: usize = 4;

#[derive(Clone)]
struct ServerState {
    data: Arc<Vec<u8>>,
    /// 记录所有收到的 Range 请求值
    ranges: Arc<Mutex<Vec<String>>>,
}

async fn serve_file(State(state): State<ServerState>, req: Request) -> impl IntoResponse {
    let range = req
        .headers()
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    if let Some(range) = range {
        state.ranges.lock().unwrap().push(range.clone());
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
        (
            StatusCode::OK,
            [(header::CONTENT_LENGTH, state.data.len().to_string())],
            state.data.as_ref().clone(),
        )
            .into_response()
    }
}

struct MemRepo {
    tasks: Mutex<HashMap<TaskId, DownloadTask>>,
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

struct NoopEvents;
impl EventPublisher for NoopEvents {
    fn publish_snapshot(&self, _: TaskSnapshot) {}
    fn publish_event(&self, _: AppEvent) {}
}

#[tokio::test]
async fn test_resume_from_segment_checkpoint() {
    // 1. 构造测试数据
    let data: Vec<u8> = (0..FILE_SIZE).map(|i| (i % 251) as u8).collect();
    let data = Arc::new(data);
    let ranges = Arc::new(Mutex::new(Vec::new()));

    let state = ServerState {
        data: Arc::clone(&data),
        ranges: Arc::clone(&ranges),
    };
    let app = Router::new().route("/file.bin", get(serve_file)).with_state(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr: SocketAddr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let url = format!("http://{}/file.bin", addr);

    // 2. 准备临时目录与保存路径
    let temp_dir = tempfile::tempdir().unwrap();
    let save_dir = temp_dir.path().to_path_buf();
    let final_path = save_dir.join("downloaded.bin");
    let temp_path = save_dir.join("downloaded.downloading");

    // 3. 构造「已下载一部分」的任务（模拟中断）
    //    Segment::split(1000, 4) → 每段 250 字节
    let mut task = DownloadTask::new(
        url.clone(),
        "downloaded.bin".to_string(),
        save_dir.to_string_lossy().into_owned(),
        CONNECTIONS,
    );
    task.total_size = Some(FILE_SIZE as u64);
    task.state = TaskState::Downloading;
    task.segments = vec![
        SegmentProgress { index: 0, start: 0, end: 249, downloaded: 100 }, // 段0 已完成 100 字节
        SegmentProgress { index: 1, start: 250, end: 499, downloaded: 0 },
        SegmentProgress { index: 2, start: 500, end: 749, downloaded: 0 },
        SegmentProgress { index: 3, start: 750, end: 999, downloaded: 0 },
    ];
    task.downloaded = 100;

    // 4. 预填充临时文件的前 100 字节（这些是「已下载」的数据）
    std::fs::write(&temp_path, &data[0..100]).unwrap();

    // 5. 组装服务并把任务放入仓库
    let mut test_settings = AppSettings::default();
    test_settings.save_dir = save_dir.to_string_lossy().into_owned();
    let settings_path = save_dir.join("settings_resume.json");
    std::fs::write(&settings_path, serde_json::to_string(&test_settings).unwrap()).unwrap();

    let repo: Arc<dyn TaskRepository> = Arc::new(MemRepo {
        tasks: Mutex::new(HashMap::new()),
    });
    repo.upsert(task.clone()).unwrap();

    let service = DownloadService::new(
        Arc::new(ReqwestClient::new()) as Arc<dyn HttpClient>,
        Arc::new(TokioFileWriter) as Arc<dyn FileWriter>,
        repo,
        Arc::new(NoopEvents) as Arc<dyn EventPublisher>,
        Arc::new(WatchTaskControl::new()) as Arc<dyn TaskControl>,
        Arc::new(SettingsStore::new(settings_path)),
        Arc::new(RateLimiter::new(0)),
        None,
    );

    // 6. 恢复中断任务
    let resumed = service.resume_interrupted().await.unwrap();
    assert_eq!(resumed, 1, "应恢复 1 个中断任务");

    // 7. 等待完成
    let mut completed = false;
    for _ in 0..100 {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        if let Some(t) = service.get_task(&task.id) {
            if t.state == TaskState::Completed {
                completed = true;
                break;
            }
            if t.state == TaskState::Failed {
                panic!("恢复下载失败: {:?}", t.error);
            }
        }
    }
    assert!(completed, "恢复下载未在 5 秒内完成");

    // 8. 验证文件内容完整（关键：前 100 字节必须保留且正确）
    let result = tokio::fs::read(&final_path).await.unwrap();
    assert_eq!(result.len(), FILE_SIZE, "文件大小不匹配");
    assert_eq!(result, *data, "断点续传后文件内容与原始数据不一致");

    // 9. 验证 Range 请求从断点开始：应有 "bytes=100-249"
    let captured = ranges.lock().unwrap().clone();
    assert!(
        captured.iter().any(|r| r == "bytes=100-249"),
        "段0 应从断点 100 继续请求，实际请求: {:?}",
        captured
    );
    // 已完成分段不应重复请求（段0 只请求一次，且从 100 开始）
    let seg0_requests: Vec<_> = captured.iter().filter(|r| r.starts_with("bytes=0-")).collect();
    assert!(seg0_requests.is_empty(), "不应从 0 重新开始下载已完成分段");

    println!(
        "✓ 断点续传测试通过：从段0偏移100继续，Range请求={:?}，文件完整校验一致",
        captured
    );
}
