//! UI 状态模型：分类筛选、新建任务弹窗草稿、设置面板草稿。

use downloader_core::application::AppSettings;
use downloader_core::domain::{TaskSnapshot, TaskState};

use crate::i18n::{Key, Language};

/// 侧边栏分类
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Category {
    All,
    Downloading,
    Completed,
    Paused,
    Failed,
    Trash,
}

impl Category {
    /// 分类名称对应的文案键
    pub(crate) fn key(self) -> Key {
        match self {
            Category::All => Key::CatAll,
            Category::Downloading => Key::CatDownloading,
            Category::Completed => Key::CatCompleted,
            Category::Paused => Key::CatPaused,
            Category::Failed => Key::CatFailed,
            Category::Trash => Key::CatTrash,
        }
    }

    pub(crate) fn icon(self) -> &'static str {
        match self {
            Category::All => "▤",
            Category::Downloading => "↓",
            Category::Completed => "✓",
            Category::Paused => "‖",
            Category::Failed => "!",
            Category::Trash => "×",
        }
    }

    pub(crate) fn matches(self, t: &TaskSnapshot) -> bool {
        match self {
            Category::All => !t.in_trash,
            Category::Downloading => {
                !t.in_trash
                    && matches!(
                        t.state,
                        TaskState::Downloading | TaskState::Queued | TaskState::Scheduled
                    )
            }
            Category::Completed => !t.in_trash && t.state == TaskState::Completed,
            Category::Paused => !t.in_trash && t.state == TaskState::Paused,
            Category::Failed => {
                !t.in_trash && matches!(t.state, TaskState::Failed | TaskState::Cancelled)
            }
            Category::Trash => t.in_trash,
        }
    }
}

/// 新建任务弹窗状态
#[derive(Default)]
pub(crate) struct NewTaskDialog {
    pub(crate) open: bool,
    /// 打开弹窗后的第一帧自动聚焦链接输入框（仅一次）
    pub(crate) focus_url: bool,
    pub(crate) url: String,
    pub(crate) file_name: String,
    /// 自定义保存目录（留空则使用设置中的默认保存目录）
    pub(crate) save_dir: String,
    pub(crate) connections: String,
    pub(crate) schedule_enabled: bool,
    pub(crate) schedule_date: String, // YYYY-MM-DD
    pub(crate) schedule_time: String, // HH:MM
    pub(crate) error: String,
}

/// 设置页面分类
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingsSection {
    Download,
    Interface,
    Retry,
    Network,
}

impl SettingsSection {
    pub(crate) const ALL: [Self; 4] = [Self::Download, Self::Interface, Self::Retry, Self::Network];

    pub(crate) fn label(self) -> Key {
        match self {
            Self::Download => Key::GroupDownload,
            Self::Interface => Key::GroupInterface,
            Self::Retry => Key::GroupRetry,
            Self::Network => Key::GroupNetwork,
        }
    }
}

/// 设置页面状态（数值字段用字符串缓存，避免 TextEdit 借用临时值）
pub(crate) struct SettingsDialog {
    pub(crate) open: bool,
    pub(crate) section: SettingsSection,
    pub(crate) draft: AppSettings,
    pub(crate) connections: String,
    pub(crate) max_tasks: String,
    pub(crate) max_retries: String,
    pub(crate) retry_delay: String,
    pub(crate) limit_kb: String,
    pub(crate) error: String,
    /// 是否跟随系统语言
    pub(crate) language_follow_system: bool,
    /// 选中的界面语言（未跟随系统时生效）
    pub(crate) language: Language,
}

impl SettingsDialog {
    pub(crate) fn from_settings(s: &AppSettings) -> Self {
        let follow = s.language.trim().is_empty();
        let language = if follow {
            Language::detect_system()
        } else {
            Language::from_code(&s.language).unwrap_or_else(Language::detect_system)
        };
        Self {
            open: true,
            section: SettingsSection::Download,
            draft: s.clone(),
            connections: s.connections.to_string(),
            max_tasks: s.max_concurrent_tasks.to_string(),
            max_retries: s.max_retries.to_string(),
            retry_delay: s.retry_delay_secs.to_string(),
            limit_kb: (s.speed_limit_bps / 1024).to_string(),
            error: String::new(),
            language_follow_system: follow,
            language,
        }
    }

    /// 把字符串缓存与语言选择同步回 draft
    pub(crate) fn sync(&mut self) {
        self.draft.connections = self.connections.parse().unwrap_or(8);
        self.draft.max_concurrent_tasks = self.max_tasks.parse().unwrap_or(4);
        self.draft.max_retries = self.max_retries.parse().unwrap_or(0);
        self.draft.retry_delay_secs = self.retry_delay.parse().unwrap_or(2);
        self.draft.speed_limit_bps = self.limit_kb.parse::<u64>().unwrap_or(0) * 1024;
        self.draft.language = if self.language_follow_system {
            String::new()
        } else {
            self.language.code().to_string()
        };
    }
}
