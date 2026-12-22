//! 平台目录解析：允许上层在移动端等 `dirs` 不可用的平台注入默认下载目录。
//!
//! 桌面平台直接使用 `dirs::download_dir()`；Android 上由应用入口通过
//! [`set_default_download_dir`] 注入应用可写的外部下载目录。

use std::path::PathBuf;
use std::sync::OnceLock;

static DEFAULT_DOWNLOAD_DIR: OnceLock<PathBuf> = OnceLock::new();

/// 覆盖默认下载目录（仅在首次调用时生效）。
pub fn set_default_download_dir(dir: PathBuf) {
    let _ = DEFAULT_DOWNLOAD_DIR.set(dir);
}

/// 返回默认下载目录：优先使用上层注入的值，其次系统下载目录，最后回退到当前目录。
pub fn default_download_dir() -> PathBuf {
    if let Some(dir) = DEFAULT_DOWNLOAD_DIR.get() {
        return dir.clone();
    }
    dirs::download_dir().unwrap_or_else(|| PathBuf::from("."))
}
