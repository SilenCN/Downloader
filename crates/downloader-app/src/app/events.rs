//! 后台事件处理与统计计算。

use downloader_core::application::AppEvent;
use downloader_core::domain::TaskState;

use crate::bridge::UiEvent;
use crate::i18n::Key;

use super::DownloaderApp;

impl DownloaderApp {
    pub(crate) fn drain_events(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                UiEvent::Snapshot(snapshot) => {
                    self.tasks.insert(snapshot.id.clone(), snapshot);
                }
                UiEvent::App(AppEvent::TaskRemoved { id }) => {
                    self.tasks.remove(&id);
                    self.selected.remove(&id);
                }
                UiEvent::App(_) => {}
            }
        }
        // 定时处理到点任务
        let n = self.run_async(self.facade.process_scheduled());
        if n > 0 {
            let n = n.to_string();
            self.set_status(Key::StatusScheduledStarted, &[&n]);
        }
    }

    /// 采样总速度（每 500ms）
    pub(crate) fn sample_speed(&mut self) {
        if self.last_speed_sample.elapsed().as_millis() >= 500 {
            let speed: u64 = self
                .tasks
                .values()
                .filter(|t| t.state == TaskState::Downloading)
                .map(|t| t.speed_bps)
                .sum();
            self.speed_history.remove(0);
            self.speed_history.push(speed as f64);
            self.last_speed_sample = std::time::Instant::now();
        }
    }

    /// 当前分类 + 搜索词下可见的任务数
    pub(crate) fn visible_count(&self) -> usize {
        let query = self.search.trim().to_lowercase();
        self.tasks
            .values()
            .filter(|t| self.category.matches(t))
            .filter(|t| {
                query.is_empty()
                    || t.file_name.to_lowercase().contains(&query)
                    || t.url.to_lowercase().contains(&query)
            })
            .count()
    }

    /// 统计：(总数, 进行中, 已完成, 总下载量, 当前速度)
    pub(crate) fn stats(&self) -> (usize, usize, usize, u64, u64) {
        let mut total = 0usize;
        let mut active = 0;
        let mut completed = 0;
        let mut total_bytes = 0u64;
        let mut speed = 0u64;
        for t in self.tasks.values() {
            if t.in_trash {
                continue;
            }
            total += 1;
            match t.state {
                TaskState::Downloading | TaskState::Queued | TaskState::Scheduled => active += 1,
                TaskState::Completed => {
                    completed += 1;
                    total_bytes += t.downloaded;
                }
                _ => {}
            }
            if t.state == TaskState::Downloading {
                speed += t.speed_bps;
            }
        }
        (
            total,
            active,
            completed,
            total_bytes.max(self.total_downloaded),
            speed,
        )
    }
}
