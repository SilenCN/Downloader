//! TaskRepository 端口的 JSON 文件实现。
//!
//! 任务元数据保存在内存中，变更时同步落盘到 JSON 文件，
//! 应用启动时从文件恢复。锁操作极短且不含 await，使用 std::sync::Mutex。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::application::ports::TaskRepository;
use crate::domain::task::{DownloadTask, TaskId};
use crate::infrastructure::error::CoreError;

pub struct JsonTaskRepository {
    tasks: Arc<Mutex<HashMap<TaskId, DownloadTask>>>,
    file_path: PathBuf,
}

impl JsonTaskRepository {
    pub fn new(file_path: PathBuf) -> Self {
        let repo = Self {
            tasks: Arc::new(Mutex::new(HashMap::new())),
            file_path,
        };
        repo.load_from_disk();
        repo
    }

    fn load_from_disk(&self) {
        let content = match std::fs::read_to_string(&self.file_path) {
            Ok(c) => c,
            Err(_) => return,
        };
        if let Ok(list) = serde_json::from_str::<Vec<DownloadTask>>(&content) {
            if let Ok(mut tasks) = self.tasks.lock() {
                for task in list {
                    tasks.insert(task.id.clone(), task);
                }
            }
        }
    }

    fn flush(&self, tasks: &HashMap<TaskId, DownloadTask>) -> Result<(), CoreError> {
        if let Some(parent) = self.file_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let list: Vec<&DownloadTask> = tasks.values().collect();
        let json = serde_json::to_string_pretty(&list)?;
        std::fs::write(&self.file_path, json)?;
        Ok(())
    }
}

impl TaskRepository for JsonTaskRepository {
    fn get(&self, id: &TaskId) -> Option<DownloadTask> {
        self.tasks.lock().ok()?.get(id).cloned()
    }

    fn list(&self) -> Vec<DownloadTask> {
        let tasks = match self.tasks.lock() {
            Ok(t) => t,
            Err(_) => return Vec::new(),
        };
        let mut list: Vec<DownloadTask> = tasks.values().cloned().collect();
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        list
    }

    fn upsert(&self, task: DownloadTask) -> Result<(), CoreError> {
        let mut tasks = self.tasks.lock().map_err(|e| CoreError::Internal(e.to_string()))?;
        tasks.insert(task.id.clone(), task);
        self.flush(&tasks)
    }

    fn remove(&self, id: &TaskId) -> Result<(), CoreError> {
        let mut tasks = self.tasks.lock().map_err(|e| CoreError::Internal(e.to_string()))?;
        tasks.remove(id);
        self.flush(&tasks)
    }
}
