//! 应用库：桌面与 Android 共用的下载管理器界面与启动流程。
//!
//! 桌面入口见 [`run_desktop`]；Android 入口位于 `android` 模块，
//! 由 `android-activity` 的 NativeActivity 通过 `android_main` 符号调用。

mod app;
mod bridge;
mod fonts;
mod i18n;
mod theme;

#[cfg(target_os = "android")]
mod android;

use std::path::PathBuf;
use std::sync::Arc;

use app::{DownloaderApp, SERVER_PORT};
use bridge::ChannelSink;
use downloader_core::application::DownloadConfig;
use downloader_core::AppFacade;
use i18n::Language;

/// 组装完成的运行上下文：后台运行时、外观、事件通道与界面语言。
pub(crate) struct AppContext {
    /// 持久 tokio 运行时（保持存活直到应用退出）
    _runtime: tokio::runtime::Runtime,
    handle: tokio::runtime::Handle,
    facade: Arc<AppFacade>,
    rx: std::sync::mpsc::Receiver<bridge::UiEvent>,
    lang: Language,
}

impl AppContext {
    /// 创建 tokio 运行时、组装 AppFacade、恢复中断任务并启动本地 HTTP 服务。
    pub(crate) fn prepare(data_dir: PathBuf, download_dir: PathBuf) -> Self {
        // 1. 持久 tokio 运行时
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .enable_all()
            .build()
            .expect("创建 tokio 运行时失败");
        let handle = runtime.handle().clone();

        // 2. 目录
        std::fs::create_dir_all(&data_dir).expect("创建数据目录失败");
        let _ = std::fs::create_dir_all(&download_dir);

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

        Self {
            _runtime: runtime,
            handle,
            facade,
            rx,
            lang,
        }
    }
}

/// 创建 eframe 应用工厂（桌面与 Android 共用）
type AppCreator = Box<
    dyn FnOnce(
        &eframe::CreationContext<'_>,
    ) -> Result<Box<dyn eframe::App>, Box<dyn std::error::Error + Send + Sync>>,
>;

pub(crate) fn app_creator(
    facade: Arc<AppFacade>,
    rx: std::sync::mpsc::Receiver<bridge::UiEvent>,
    handle: tokio::runtime::Handle,
    lang: Language,
) -> AppCreator {
    Box::new(move |cc| {
        // 先安装多语言字体，保证首帧即可正确显示
        fonts::install(&cc.egui_ctx, lang);
        let mut app = DownloaderApp::new(facade, rx, handle, true, lang);
        app.mark_fonts_installed(lang);
        Ok::<Box<dyn eframe::App>, Box<dyn std::error::Error + Send + Sync>>(Box::new(app))
    })
}

/// 桌面入口：创建原生窗口并运行事件循环。
#[cfg(not(target_os = "android"))]
pub fn run_desktop() -> eframe::Result<()> {
    use eframe::egui::ViewportBuilder;
    let data_dir = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Downloader");
    let download_dir = dirs::download_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Downloader");
    let ctx = AppContext::prepare(data_dir, download_dir);
    let AppContext {
        _runtime,
        handle,
        facade,
        rx,
        lang,
    } = ctx;

    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([360.0, 560.0])
            .with_title(i18n::t(lang, i18n::Key::WindowTitle))
            .with_icon(load_icon()),
        ..Default::default()
    };

    eframe::run_native("Downloader", options, app_creator(facade, rx, handle, lang))?;
    drop(_runtime);
    Ok(())
}

/// 加载窗口图标（PNG -> egui IconData）
#[cfg(not(target_os = "android"))]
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
