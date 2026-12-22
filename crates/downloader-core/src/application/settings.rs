//! 应用设置：集中管理 IDM 风格的可配置项，支持 JSON 持久化。
//!
//! 设置是应用层概念，存放在独立的 Store 中，通过 Arc 共享给各用例与 UI，
//! 修改后即时生效（限速器、HTTP 客户端会读取最新值）。

use std::path::PathBuf;
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

use crate::infrastructure::error::CoreError;

/// 应用设置快照
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    /// 默认下载目录
    pub save_dir: String,
    /// 每个任务并发连接数（1~32）
    pub connections: usize,
    /// 同时进行的任务数上限
    pub max_concurrent_tasks: usize,
    /// 全局限速（字节/秒），0 表示不限速
    pub speed_limit_bps: u64,
    /// 失败自动重试次数，0 表示不重试
    pub max_retries: u32,
    /// 重试间隔（秒）
    pub retry_delay_secs: u64,
    /// 下载完成后是否播放提示音
    pub sound_on_complete: bool,
    /// 代理地址（http://host:port 或 socks5://host:port），空表示不使用
    pub proxy: String,
    /// 自定义 User-Agent，空表示使用默认
    pub user_agent: String,
    /// 自定义 Referer，空表示不设置
    pub referer: String,
    /// 是否随系统开机自动启动
    #[serde(default)]
    pub auto_start: bool,
    /// 界面语言代码（如 "zh-Hans"、"en-US"）；空字符串表示跟随系统
    #[serde(default)]
    pub language: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        let save_dir = crate::infrastructure::paths::default_download_dir()
            .join("Downloader")
            .to_string_lossy()
            .into_owned();
        Self {
            save_dir,
            connections: 8,
            max_concurrent_tasks: 4,
            speed_limit_bps: 0,
            max_retries: 3,
            retry_delay_secs: 2,
            sound_on_complete: true,
            proxy: String::new(),
            user_agent: String::new(),
            referer: String::new(),
            auto_start: false,
            language: String::new(),
        }
    }
}

impl AppSettings {
    /// 合并来自磁盘的局部配置：缺失字段用默认值补齐（兼容旧版本/字段新增）。
    pub fn merge_with_defaults(mut self, raw: serde_json::Value) -> Self {
        if let Some(v) = raw.get("save_dir").and_then(|x| x.as_str()) {
            self.save_dir = v.to_string();
        }
        if let Some(v) = raw.get("connections").and_then(|x| x.as_u64()) {
            self.connections = v as usize;
        }
        if let Some(v) = raw.get("max_concurrent_tasks").and_then(|x| x.as_u64()) {
            self.max_concurrent_tasks = v as usize;
        }
        if let Some(v) = raw.get("speed_limit_bps").and_then(|x| x.as_u64()) {
            self.speed_limit_bps = v;
        }
        if let Some(v) = raw.get("max_retries").and_then(|x| x.as_u64()) {
            self.max_retries = v as u32;
        }
        if let Some(v) = raw.get("retry_delay_secs").and_then(|x| x.as_u64()) {
            self.retry_delay_secs = v;
        }
        if let Some(v) = raw.get("sound_on_complete").and_then(|x| x.as_bool()) {
            self.sound_on_complete = v;
        }
        if let Some(v) = raw.get("proxy").and_then(|x| x.as_str()) {
            self.proxy = v.to_string();
        }
        if let Some(v) = raw.get("user_agent").and_then(|x| x.as_str()) {
            self.user_agent = v.to_string();
        }
        if let Some(v) = raw.get("referer").and_then(|x| x.as_str()) {
            self.referer = v.to_string();
        }
        if let Some(v) = raw.get("auto_start").and_then(|x| x.as_bool()) {
            self.auto_start = v;
        }
        if let Some(v) = raw.get("language").and_then(|x| x.as_str()) {
            self.language = v.to_string();
        }
        self
    }

    /// 规范化：把非法数值收敛到合法范围
    pub fn normalize(&mut self) {
        self.connections = self.connections.clamp(1, 32);
        self.max_concurrent_tasks = self.max_concurrent_tasks.clamp(1, 16);
    }
}

/// 线程安全的设置存储，负责读写磁盘并广播变更。
pub struct SettingsStore {
    settings: RwLock<AppSettings>,
    file_path: PathBuf,
}

impl SettingsStore {
    pub fn new(file_path: PathBuf) -> Self {
        let mut settings = AppSettings::default();
        if let Ok(content) = std::fs::read_to_string(&file_path) {
            if let Ok(raw) = serde_json::from_str::<serde_json::Value>(&content) {
                settings = settings.merge_with_defaults(raw);
            }
        }
        settings.normalize();
        Self {
            settings: RwLock::new(settings),
            file_path,
        }
    }

    /// 读取当前设置快照
    pub fn get(&self) -> AppSettings {
        self.settings.read().map(|s| s.clone()).unwrap_or_default()
    }

    /// 更新设置并持久化
    pub fn update(&self, settings: AppSettings) -> Result<AppSettings, CoreError> {
        let mut normalized = settings;
        normalized.normalize();
        if let Some(parent) = self.file_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(&normalized)?;
        std::fs::write(&self.file_path, json)?;
        let mut guard = self
            .settings
            .write()
            .map_err(|e| CoreError::Internal(e.to_string()))?;
        *guard = normalized.clone();
        Ok(normalized)
    }

    /// 读取单项：连接数
    pub fn connections(&self) -> usize {
        self.settings.read().map(|s| s.connections).unwrap_or(8)
    }

    /// 读取单项：全局限速
    pub fn speed_limit_bps(&self) -> u64 {
        self.settings.read().map(|s| s.speed_limit_bps).unwrap_or(0)
    }

    /// 读取单项：最大重试
    pub fn max_retries(&self) -> u32 {
        self.settings.read().map(|s| s.max_retries).unwrap_or(0)
    }

    /// 读取单项：重试间隔
    pub fn retry_delay_secs(&self) -> u64 {
        self.settings
            .read()
            .map(|s| s.retry_delay_secs)
            .unwrap_or(2)
    }

    /// 读取单项：完成后提示音
    pub fn sound_on_complete(&self) -> bool {
        self.settings
            .read()
            .map(|s| s.sound_on_complete)
            .unwrap_or(true)
    }

    /// 读取单项：代理
    pub fn proxy(&self) -> String {
        self.settings
            .read()
            .map(|s| s.proxy.clone())
            .unwrap_or_default()
    }

    /// 读取单项：User-Agent
    pub fn user_agent(&self) -> String {
        self.settings
            .read()
            .map(|s| s.user_agent.clone())
            .unwrap_or_default()
    }

    /// 读取单项：Referer
    pub fn referer(&self) -> String {
        self.settings
            .read()
            .map(|s| s.referer.clone())
            .unwrap_or_default()
    }

    /// 读取单项：开机自启动
    pub fn auto_start(&self) -> bool {
        self.settings.read().map(|s| s.auto_start).unwrap_or(false)
    }

    /// 读取单项：界面语言代码（空表示跟随系统）
    #[allow(dead_code)]
    pub fn language(&self) -> String {
        self.settings
            .read()
            .map(|s| s.language.clone())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sane() {
        let s = AppSettings::default();
        assert_eq!(s.connections, 8);
        assert_eq!(s.max_retries, 3);
        assert_eq!(s.speed_limit_bps, 0);
        assert!(!s.auto_start);
    }

    #[test]
    fn merge_with_defaults_fills_missing_fields() {
        let raw = serde_json::json!({ "connections": 4, "max_retries": 0, "auto_start": true });
        let s = AppSettings::default().merge_with_defaults(raw);
        assert_eq!(s.connections, 4);
        assert_eq!(s.max_retries, 0);
        assert!(s.auto_start);
        assert_eq!(s.max_concurrent_tasks, 4); // 未提及字段保留默认
    }

    #[test]
    fn normalize_clamps_ranges() {
        let mut s = AppSettings::default();
        s.connections = 100;
        s.max_concurrent_tasks = 0;
        s.normalize();
        assert_eq!(s.connections, 32);
        assert_eq!(s.max_concurrent_tasks, 1);
    }
}
