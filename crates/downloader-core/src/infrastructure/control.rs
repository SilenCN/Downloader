//! 任务控制实现：基于 tokio::sync::watch 广播暂停/继续信号。
//!
//! 每个任务对应一个 watch 通道，值为 `true` 表示暂停，`false` 表示运行。
//! 锁内操作极短且不含 await，使用 std::sync::Mutex 即可。

use std::collections::HashMap;
use std::sync::Mutex;

use tokio::sync::watch;

use crate::application::ports::TaskControl;
use crate::domain::task::TaskId;

/// 基于 watch 通道的任务控制器
pub struct WatchTaskControl {
    senders: Mutex<HashMap<TaskId, watch::Sender<bool>>>,
}

impl WatchTaskControl {
    pub fn new() -> Self {
        Self {
            senders: Mutex::new(HashMap::new()),
        }
    }
}

impl Default for WatchTaskControl {
    fn default() -> Self {
        Self::new()
    }
}

impl TaskControl for WatchTaskControl {
    fn create(&self, id: &TaskId) {
        let (tx, _) = watch::channel(false);
        if let Ok(mut senders) = self.senders.lock() {
            senders.insert(id.clone(), tx);
        }
    }

    fn subscribe(&self, id: &TaskId) -> Option<watch::Receiver<bool>> {
        let senders = self.senders.lock().ok()?;
        senders.get(id).map(|tx| tx.subscribe())
    }

    fn pause(&self, id: &TaskId) {
        if let Ok(senders) = self.senders.lock() {
            if let Some(tx) = senders.get(id) {
                let _ = tx.send(true);
            }
        }
    }

    fn resume(&self, id: &TaskId) {
        if let Ok(senders) = self.senders.lock() {
            if let Some(tx) = senders.get(id) {
                let _ = tx.send(false);
            }
        }
    }

    fn cancel(&self, id: &TaskId) {
        // 取消由 Runtime 的 cancelled 标记驱动；
        // 这里广播 continue 以唤醒可能正在等待暂停的下载循环。
        if let Ok(senders) = self.senders.lock() {
            if let Some(tx) = senders.get(id) {
                let _ = tx.send(false);
            }
        }
    }

    fn remove(&self, id: &TaskId) {
        if let Ok(mut senders) = self.senders.lock() {
            senders.remove(id);
        }
    }
}
