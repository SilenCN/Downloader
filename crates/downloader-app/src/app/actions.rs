//! 用户操作：将界面交互转发为应用层用例调用，并更新状态栏提示。

use chrono::{DateTime, Local, TimeZone, Utc};

use super::DownloaderApp;

impl DownloaderApp {
    pub(crate) fn submit_new_task(&mut self) {
        let url = self.dialog.url.trim().to_string();
        if url.is_empty() {
            self.dialog.error = "请输入下载链接".to_string();
            return;
        }
        if !url.starts_with("http://") && !url.starts_with("https://") {
            self.dialog.error = "链接必须以 http:// 或 https:// 开头".to_string();
            return;
        }

        // 解析连接数
        let connections = self.dialog.connections.trim().parse::<usize>().ok();
        if !self.dialog.connections.trim().is_empty() && connections.is_none() {
            self.dialog.error = "连接数必须是数字（1~32）".to_string();
            return;
        }

        // 解析定时
        let scheduled_at = if self.dialog.schedule_enabled {
            match parse_schedule(&self.dialog.schedule_date, &self.dialog.schedule_time) {
                Ok(dt) => Some(dt),
                Err(e) => {
                    self.dialog.error = e;
                    return;
                }
            }
        } else {
            None
        };

        let file_name = self.dialog.file_name.trim().to_string();
        let name_opt = if file_name.is_empty() { None } else { Some(file_name) };
        let service = self.facade.service();
        let result = self.run_async(service.add_task_with_options(
            url, name_opt, scheduled_at, connections,
        ));

        match result {
            Ok(_) => {
                self.dialog.open = false;
                self.dialog.url.clear();
                self.dialog.file_name.clear();
                self.dialog.connections.clear();
                self.dialog.schedule_enabled = false;
                self.dialog.error.clear();
                self.status = if scheduled_at.is_some() {
                    "定时任务已创建"
                } else {
                    "任务已创建，开始下载"
                }
                .to_string();
            }
            Err(err) => {
                self.dialog.error = err.to_string();
            }
        }
    }

    pub(crate) fn pause(&mut self, id: &str) {
        match self.facade.service().pause_task(&id.to_string()) {
            Ok(_) => self.status = "已暂停".to_string(),
            Err(e) => self.status = format!("暂停失败: {}", e),
        }
    }

    pub(crate) fn resume(&mut self, id: &str) {
        match self.facade.service().resume_task(&id.to_string()) {
            Ok(_) => self.status = "已继续".to_string(),
            Err(e) => self.status = format!("继续失败: {}", e),
        }
    }

    pub(crate) fn cancel(&mut self, id: &str) {
        let service = self.facade.service();
        let id = id.to_string();
        match self.run_async(service.cancel_task(&id)) {
            Ok(_) => self.status = "已取消".to_string(),
            Err(e) => self.status = format!("取消失败: {}", e),
        }
    }

    pub(crate) fn trash(&mut self, id: &str) {
        let service = self.facade.service();
        let id = id.to_string();
        match self.run_async(service.move_to_trash(&id)) {
            Ok(_) => self.status = "已移入回收站".to_string(),
            Err(e) => self.status = format!("操作失败: {}", e),
        }
        self.selected.remove(&id);
    }

    pub(crate) fn restore(&mut self, id: &str) {
        let service = self.facade.service();
        match service.restore_from_trash(&id.to_string()) {
            Ok(_) => self.status = "已恢复到全部任务".to_string(),
            Err(e) => self.status = format!("恢复失败: {}", e),
        }
    }

    pub(crate) fn delete_permanent(&mut self, id: &str) {
        let service = self.facade.service();
        let id = id.to_string();
        match self.run_async(service.remove_task(&id)) {
            Ok(_) => self.status = "已永久删除".to_string(),
            Err(e) => self.status = format!("删除失败: {}", e),
        }
        self.selected.remove(&id);
    }

    pub(crate) fn open_folder(&mut self, path: &str) {
        let folder = std::path::Path::new(path)
            .parent()
            .unwrap_or_else(|| std::path::Path::new(path));
        if let Err(e) = opener::open(folder) {
            self.status = format!("打开文件夹失败: {}", e);
        }
    }

    pub(crate) fn apply_settings(&mut self) {
        if let Some(dialog) = &mut self.settings_dialog {
            dialog.sync();
            match self.facade.update_settings(dialog.draft.clone()) {
                Ok(_) => {
                    self.status = "设置已保存并生效".to_string();
                    if let Some(d) = &mut self.settings_dialog {
                        d.open = false;
                    }
                }
                Err(e) => {
                    if let Some(d) = &mut self.settings_dialog {
                        d.error = e.to_string();
                    }
                }
            }
        }
    }
}

/// 解析定时日期时间
fn parse_schedule(date: &str, time: &str) -> Result<DateTime<Utc>, String> {
    if date.trim().is_empty() || time.trim().is_empty() {
        return Err("请填写定时日期和时间".to_string());
    }
    let datetime_str = format!("{}T{}:00", date.trim(), time.trim());
    let local = chrono::NaiveDateTime::parse_from_str(&datetime_str, "%Y-%m-%dT%H:%M:%S")
        .map_err(|_| "日期时间格式应为 YYYY-MM-DD 和 HH:MM".to_string())?;
    let local_dt = Local
        .from_local_datetime(&local)
        .single()
        .ok_or_else(|| "无效的本地时间".to_string())?;
    if local_dt <= Local::now() {
        return Err("定时时间必须晚于当前时间".to_string());
    }
    Ok(local_dt.with_timezone(&Utc))
}
