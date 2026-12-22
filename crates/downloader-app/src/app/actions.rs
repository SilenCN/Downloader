//! 用户操作：将界面交互转发为应用层用例调用，并更新状态栏提示。

use chrono::{DateTime, Local, TimeZone, Utc};

use crate::i18n::{Key, Language};

use super::DownloaderApp;

impl DownloaderApp {
    /// 打开新建任务弹窗并聚焦链接输入框
    pub(crate) fn open_new_task_dialog(&mut self) {
        self.dialog.open = true;
        self.dialog.focus_url = true;
        self.dialog.error.clear();
        if self.dialog.connections.is_empty() {
            self.dialog.connections = self.facade.get_settings().connections.to_string();
        }
    }

    pub(crate) fn submit_new_task(&mut self) {
        let url = self.dialog.url.trim().to_string();
        if url.is_empty() {
            self.dialog.error = self.t(Key::ErrEmptyUrl).to_string();
            return;
        }
        if !url.starts_with("http://") && !url.starts_with("https://") {
            self.dialog.error = self.t(Key::ErrUrlScheme).to_string();
            return;
        }

        // 解析连接数
        let connections = self.dialog.connections.trim().parse::<usize>().ok();
        if !self.dialog.connections.trim().is_empty() && connections.is_none() {
            self.dialog.error = self.t(Key::ErrConnNum).to_string();
            return;
        }

        // 解析定时
        let scheduled_at = if self.dialog.schedule_enabled {
            match parse_schedule(
                self.lang,
                &self.dialog.schedule_date,
                &self.dialog.schedule_time,
            ) {
                Ok(dt) => Some(dt),
                Err(e) => {
                    self.dialog.error = e;
                    return;
                }
            }
        } else {
            None
        };

        // 自定义保存目录（留空使用默认目录）
        let save_dir_raw = self.dialog.save_dir.trim().to_string();
        let save_dir = if save_dir_raw.is_empty() {
            None
        } else {
            let path = expand_tilde(&save_dir_raw);
            let usable = std::fs::create_dir_all(&path)
                .map(|_| path.is_dir())
                .unwrap_or(false);
            if !usable {
                self.dialog.error = self.t(Key::ErrSaveDir).to_string();
                return;
            }
            Some(path)
        };

        let file_name = self.dialog.file_name.trim().to_string();
        let name_opt = if file_name.is_empty() {
            None
        } else {
            Some(file_name)
        };
        let service = self.facade.service();
        let result = self.run_async(service.add_task_with_options(
            url,
            name_opt,
            scheduled_at,
            connections,
            save_dir,
        ));

        match result {
            Ok(_) => {
                self.dialog.open = false;
                self.dialog.url.clear();
                self.dialog.file_name.clear();
                self.dialog.save_dir.clear();
                self.dialog.connections.clear();
                self.dialog.schedule_enabled = false;
                self.dialog.error.clear();
                if scheduled_at.is_some() {
                    self.set_status(Key::StatusScheduledCreated, &[]);
                } else {
                    self.set_status(Key::StatusTaskCreated, &[]);
                }
            }
            Err(err) => {
                self.dialog.error = err.to_string();
            }
        }
    }

    pub(crate) fn pause(&mut self, id: &str) {
        match self.facade.service().pause_task(&id.to_string()) {
            Ok(_) => self.set_status(Key::StatusPaused, &[]),
            Err(e) => {
                let msg = e.to_string();
                self.set_error_status(Key::StatusPauseFailed, &[&msg]);
            }
        }
    }

    pub(crate) fn resume(&mut self, id: &str) {
        match self.facade.service().resume_task(&id.to_string()) {
            Ok(_) => self.set_status(Key::StatusResumed, &[]),
            Err(e) => {
                let msg = e.to_string();
                self.set_error_status(Key::StatusResumeFailed, &[&msg]);
            }
        }
    }

    pub(crate) fn cancel(&mut self, id: &str) {
        let service = self.facade.service();
        let id = id.to_string();
        match self.run_async(service.cancel_task(&id)) {
            Ok(_) => self.set_status(Key::StatusCancelled, &[]),
            Err(e) => {
                let msg = e.to_string();
                self.set_error_status(Key::StatusCancelFailed, &[&msg]);
            }
        }
    }

    pub(crate) fn trash(&mut self, id: &str) {
        let service = self.facade.service();
        let id = id.to_string();
        match self.run_async(service.move_to_trash(&id)) {
            Ok(_) => self.set_status(Key::StatusTrashed, &[]),
            Err(e) => {
                let msg = e.to_string();
                self.set_error_status(Key::StatusOpFailed, &[&msg]);
            }
        }
        self.selected.remove(&id);
    }

    pub(crate) fn restore(&mut self, id: &str) {
        let service = self.facade.service();
        match service.restore_from_trash(&id.to_string()) {
            Ok(_) => self.set_status(Key::StatusRestored, &[]),
            Err(e) => {
                let msg = e.to_string();
                self.set_error_status(Key::StatusRestoreFailed, &[&msg]);
            }
        }
    }

    pub(crate) fn delete_permanent(&mut self, id: &str) {
        let service = self.facade.service();
        let id = id.to_string();
        match self.run_async(service.remove_task(&id)) {
            Ok(_) => self.set_status(Key::StatusDeleted, &[]),
            Err(e) => {
                let msg = e.to_string();
                self.set_error_status(Key::StatusDeleteFailed, &[&msg]);
            }
        }
        self.selected.remove(&id);
    }

    /// 切换开机自启动（状态栏开关与设置面板共用同一持久化设置）
    pub(crate) fn toggle_auto_start(&mut self) {
        let target = !self.facade.auto_start_enabled();
        match self.facade.set_auto_start(target) {
            Ok(true) => self.set_status(Key::StatusAutoStartOn, &[]),
            Ok(false) => self.set_status(Key::StatusAutoStartOff, &[]),
            Err(e) => {
                let msg = e.to_string();
                self.set_error_status(Key::StatusAutoStartFailed, &[&msg]);
            }
        }
    }

    pub(crate) fn open_folder(&mut self, path: &str) {
        let folder = std::path::Path::new(path)
            .parent()
            .unwrap_or_else(|| std::path::Path::new(path));
        if let Err(e) = opener::open(folder) {
            let msg = e.to_string();
            self.set_error_status(Key::StatusOpenFolderFailed, &[&msg]);
        }
    }
}

/// 将 `~` 或 `~/...` 展开为用户主目录
pub(crate) fn expand_tilde(input: &str) -> std::path::PathBuf {
    if input == "~" {
        if let Some(home) = dirs::home_dir() {
            return home;
        }
    } else if let Some(rest) = input.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    std::path::PathBuf::from(input)
}

/// 解析定时日期时间
fn parse_schedule(lang: Language, date: &str, time: &str) -> Result<DateTime<Utc>, String> {
    if date.trim().is_empty() || time.trim().is_empty() {
        return Err(crate::i18n::t(lang, Key::ErrScheduleFill).to_string());
    }
    let datetime_str = format!("{}T{}:00", date.trim(), time.trim());
    let local = chrono::NaiveDateTime::parse_from_str(&datetime_str, "%Y-%m-%dT%H:%M:%S")
        .map_err(|_| crate::i18n::t(lang, Key::ErrScheduleFormat).to_string())?;
    let local_dt = Local
        .from_local_datetime(&local)
        .single()
        .ok_or_else(|| crate::i18n::t(lang, Key::ErrScheduleInvalid).to_string())?;
    if local_dt <= Local::now() {
        return Err(crate::i18n::t(lang, Key::ErrSchedulePast).to_string());
    }
    Ok(local_dt.with_timezone(&Utc))
}
