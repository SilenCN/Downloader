//! FileWriter 端口的 tokio::fs 实现。
//!
//! 多分段并发写入同一文件时，不能使用共享游标的 seek + write，
//! 因为多个线程会互相覆盖游标位置。这里使用平台原生的「定位写入」：
//! - Unix: FileExt::write_at
//! - Windows: seek_write
//! 它们不共享文件游标，天然支持并发按偏移写入。

use std::path::PathBuf;

use async_trait::async_trait;
use tokio::fs::OpenOptions;

use crate::application::ports::FileWriter;
use crate::infrastructure::error::CoreError;

pub struct TokioFileWriter;

#[async_trait]
impl FileWriter for TokioFileWriter {
    async fn prepare(&self, path: &PathBuf, total_size: Option<u64>) -> Result<(), CoreError> {
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let existed = path.exists();
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false) // 不截断：断点续传时保留已下载内容
            .open(path)
            .await?;
        // 仅新文件预分配空间；续传时文件已存在，不改动其长度
        if !existed {
            if let Some(size) = total_size {
                file.set_len(size).await?;
            }
        }
        Ok(())
    }

    async fn write_at(&self, path: &PathBuf, offset: u64, data: &[u8]) -> Result<(), CoreError> {
        let path = path.clone();
        let data = data.to_vec();
        tokio::task::spawn_blocking(move || write_at_blocking(&path, offset, &data)).await?
    }

    async fn finalize(&self, from: &PathBuf, to: &PathBuf) -> Result<(), CoreError> {
        // Windows 上 rename 到已存在的文件会失败，先删除目标
        if to.exists() {
            tokio::fs::remove_file(to).await?;
        }
        tokio::fs::rename(from, to).await?;
        Ok(())
    }

    async fn remove(&self, path: &PathBuf) -> Result<(), CoreError> {
        match tokio::fs::remove_file(path).await {
            Ok(_) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(CoreError::Io(e.to_string())),
        }
    }
}

/// 在指定偏移同步写入（在 spawn_blocking 中执行）。
/// 使用操作系统提供的定位写入 API，不共享文件游标。
#[cfg(unix)]
fn write_at_blocking(path: &PathBuf, offset: u64, data: &[u8]) -> Result<(), CoreError> {
    use std::fs::OpenOptions as StdOpenOptions;
    use std::os::unix::fs::FileExt;

    let file = StdOpenOptions::new().write(true).open(path)?;
    let mut remaining = data;
    let mut pos = offset;
    while !remaining.is_empty() {
        let written = file.write_at(remaining, pos)?;
        if written == 0 {
            return Err(CoreError::Io("写入 0 字节".into()));
        }
        pos += written as u64;
        remaining = &remaining[written..];
    }
    Ok(())
}

#[cfg(windows)]
fn write_at_blocking(path: &PathBuf, offset: u64, data: &[u8]) -> Result<(), CoreError> {
    use std::io::Seek;
    use std::{fs::OpenOptions as StdOpenOptions, io::Write};

    let mut file = StdOpenOptions::new().write(true).open(path)?;
    let mut remaining = data;
    let mut pos = offset;
    while !remaining.is_empty() {
        file.seek(std::io::SeekFrom::Start(pos))?;
        let written = file.write(remaining)?;
        if written == 0 {
            return Err(CoreError::Io("写入 0 字节".into()));
        }
        pos += written as u64;
        remaining = &remaining[written..];
    }
    Ok(())
}
