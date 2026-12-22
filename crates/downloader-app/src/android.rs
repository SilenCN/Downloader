//! Android 入口：由 `android-activity` 的 NativeActivity 调用 `android_main`。
//!
//! 数据目录使用应用私有目录，下载目录使用应用专属外部目录
//! （`Android/data/<包名>/files/Downloader`，无需存储权限）。

use std::path::PathBuf;

use winit::platform::android::activity::AndroidApp;

use crate::{app_creator, AppContext};

#[no_mangle]
pub fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("Downloader"),
    );

    // 私有数据目录：存放 settings.json / tasks.json
    let data_dir = app
        .internal_data_path()
        .unwrap_or_else(|| PathBuf::from("."));
    // 应用专属外部目录：文件管理器可访问，无需申请存储权限
    let external_root = app.external_data_path().unwrap_or_else(|| data_dir.clone());
    let download_dir = external_root.join("Downloader");
    // 让「恢复默认设置」时的默认下载目录与当前平台一致
    downloader_core::infrastructure::paths::set_default_download_dir(external_root);

    log::info!("data_dir={:?} download_dir={:?}", data_dir, download_dir);

    let ctx = AppContext::prepare(data_dir, download_dir);
    let AppContext {
        _runtime,
        handle,
        facade,
        rx,
        lang,
    } = ctx;

    let options = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };

    if let Err(err) =
        eframe::run_native("Downloader", options, app_creator(facade, rx, handle, lang))
    {
        log::error!("eframe 运行失败: {err}");
    }
    drop(_runtime);
}
