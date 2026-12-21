//! 原生桌面下载管理器入口。
//!
//! 启动流程：
//! 1. 创建持久 tokio 运行时（驱动后台下载与本地 HTTP 服务）
//! 2. 组装 AppFacade（领域 + 应用 + 基础设施）
//! 3. 启动本地 HTTP 服务（供 Chrome 插件提交任务）
//! 4. 启动 egui 原生窗口

mod app;
mod bridge;
mod theme;

use std::sync::Arc;

use app::{DownloaderApp, SERVER_PORT};
use bridge::ChannelSink;
use downloader_core::application::DownloadConfig;
use downloader_core::AppFacade;
use eframe::egui::ViewportBuilder;

fn main() -> eframe::Result<()> {
    // 1. 持久 tokio 运行时
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .expect("创建 tokio 运行时失败");
    let handle = runtime.handle().clone();

    // 2. 数据目录
    let data_dir = dirs::data_local_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("Downloader");
    std::fs::create_dir_all(&data_dir).expect("创建数据目录失败");

    let download_dir = dirs::download_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("Downloader");

    let config = DownloadConfig {
        save_dir: download_dir,
        connections: 8,
        max_concurrent_tasks: 4,
    };

    // 3. 事件桥接 + 组装外观
    let (sink, rx) = ChannelSink::new();
    let sink: Arc<ChannelSink> = Arc::new(sink);
    let facade = Arc::new(AppFacade::new(config, data_dir, sink));

    // 4. 恢复上次被中断的下载任务（断点续传）
    let resumed = handle.block_on(facade.resume_interrupted());
    if resumed > 0 {
        println!("[Downloader] 已恢复 {} 个中断任务，从断点继续下载", resumed);
    }

    // 5. 启动本地 HTTP 服务（Chrome 插件接入）
    let router = facade.chrome_router();
    let addr = format!("127.0.0.1:{}", SERVER_PORT);
    handle.spawn(async move {
        match tokio::net::TcpListener::bind(&addr).await {
            Ok(listener) => {
                println!("[Downloader] 本地服务已启动: http://{}", addr);
                if let Err(e) = axum::serve(listener, router).await {
                    eprintln!("[Downloader] 本地服务运行错误: {}", e);
                }
            }
            Err(e) => {
                eprintln!("[Downloader] 本地服务启动失败: {} (端口可能被占用)", e);
            }
        }
    });

    // 6. 启动 egui 原生窗口
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1000.0, 680.0])
            .with_min_inner_size([720.0, 480.0])
            .with_title("Downloader · 多线程下载管理器")
            .with_icon(load_icon()),
        ..Default::default()
    };

    let app = move |cc: &eframe::CreationContext<'_>| {
        // 字体与视觉在 App::update 中配置，这里先设置一次避免闪烁
        let _ = cc;
        let facade = Arc::clone(&facade);
        let handle = handle.clone();
        let rx = rx;
        Ok::<Box<dyn eframe::App>, Box<dyn std::error::Error + Send + Sync>>(Box::new(
            DownloaderApp::new(facade, rx, handle, true),
        ))
    };

    eframe::run_native("Downloader", options, Box::new(app))
}

/// 加载窗口图标（PNG -> egui IconData）
fn load_icon() -> eframe::egui::IconData {
    let icon_bytes = include_bytes!("../icons/icon.png");
    let image = image::load_from_memory(icon_bytes)
        .expect("加载图标失败")
        .to_rgba8();
    let (width, height) = image.dimensions();
    eframe::egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    }
}
