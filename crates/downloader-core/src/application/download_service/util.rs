//! 无状态工具函数：分段计算、文件名推导、完成提示音。

use crate::domain::segment::Segment;
use crate::domain::task::SegmentProgress;

/// 根据总大小与并发数构建分段断点进度
pub(super) fn build_segments(total_size: Option<u64>, connections: usize) -> Vec<SegmentProgress> {
    match total_size {
        Some(total) if total > 0 => Segment::split(total, connections)
            .iter()
            .map(SegmentProgress::new)
            .collect(),
        _ => vec![SegmentProgress {
            index: 0,
            start: 0,
            end: u64::MAX,
            downloaded: 0,
        }],
    }
}

/// 从 URL 推导文件名
pub(super) fn derive_name_from_url(url: &str) -> String {
    let without_query = url.split('?').next().unwrap_or(url);
    let name = without_query.rsplit('/').next().unwrap_or("download");
    if name.is_empty() {
        "download".to_string()
    } else {
        name.to_string()
    }
}

/// 播放完成提示音（跨平台，失败静默忽略）
pub(super) fn play_completion_sound() {
    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        let _ = Command::new("powershell")
            .args(["-c", "[console]::beep(880,200)"])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        use std::process::Command;
        let _ = Command::new("afplay")
            .arg("/System/Library/Sounds/Ping.aiff")
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        // 优先 paplay，其次 beep，均失败则静默
        if Command::new("paplay")
            .arg("/usr/share/sounds/freedesktop/stereo/complete.oga")
            .spawn()
            .is_err()
        {
            let _ = Command::new("beep").spawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derive_name_strips_query() {
        assert_eq!(
            derive_name_from_url("https://x.com/a/file.zip?token=1"),
            "file.zip"
        );
        assert_eq!(derive_name_from_url("https://x.com/"), "download");
    }

    #[test]
    fn build_segments_covers_total() {
        let segs = build_segments(Some(1000), 4);
        assert_eq!(segs.len(), 4);
        let total: u64 = segs.iter().map(|s| s.end - s.start + 1).sum();
        assert_eq!(total, 1000);
        assert!(segs.iter().all(|s| s.downloaded == 0));
    }

    #[test]
    fn build_segments_unknown_size_single() {
        let segs = build_segments(None, 8);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].end, u64::MAX);
    }
}
