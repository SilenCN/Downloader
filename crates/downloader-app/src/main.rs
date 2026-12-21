//! 原生桌面下载管理器入口。
//!
//! 启动流程：
//! 1. 创建持久 tokio 运行时（驱动后台下载与本地 HTTP 服务）
//! 2. 组装 AppFacade（领域 + 应用 + 基础设施）
//! 3. 启动本地 HTTP 服务（供浏览器扩展提交任务）
//! 4. 按系统/设置解析界面语言并启动 egui 原生窗口

mod app;
mod bridge;
mod fonts;
mod i18n;
mod theme;

use std::sync::Arc;

use app::{DownloaderApp, SERVER_PORT};
use bridge::ChannelSink;
use downloader_core::application::DownloadConfig;
use downloader_core::AppFacade;
use eframe::egui::ViewportBuilder;
use i18n::{Key, Language};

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

    // 5. 启动本地 HTTP 服务（浏览器扩展接入）
    let router = facade.extension_router();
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

    // 6. 界面语言：设置中已保存则用之，否则跟随系统
    let lang = Language::resolve(&facade.get_settings().language);

    // 7. 启动 egui 原生窗口
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([860.0, 560.0])
            .with_title(i18n::t(lang, Key::WindowTitle))
            .with_icon(load_icon()),
        ..Default::default()
    };

    let app = move |cc: &eframe::CreationContext<'_>| {
        // 先安装多语言字体，保证首帧即可正确显示
        fonts::install(&cc.egui_ctx, lang);
        let facade = Arc::clone(&facade);
        let handle = handle.clone();
        let rx = rx;
        let mut app = DownloaderApp::new(facade, rx, handle, true, lang);
        app.mark_fonts_installed(lang);
        Ok::<Box<dyn eframe::App>, Box<dyn std::error::Error + Send + Sync>>(Box::new(app))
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
