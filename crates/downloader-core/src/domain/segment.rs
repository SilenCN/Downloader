//! 值对象：下载分段。
//!
//! 一个文件被切分为若干个字节区间 [start, end]（含 end），
//! 每个区间由一个独立连接负责下载，从而并行提速。

use serde::{Deserialize, Serialize};

/// 一个下载分段，区间为闭区间 `[start, end]`（含 end）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Segment {
    /// 分段序号，从 0 开始
    pub index: usize,
    /// 起始字节（含）
    pub start: u64,
    /// 结束字节（含）
    pub end: u64,
}

impl Segment {
    /// 该分段的字节数
    pub fn len(&self) -> u64 {
        self.end - self.start + 1
    }

    /// 分段是否为空（正常不会出现）
    pub fn is_empty(&self) -> bool {
        self.end < self.start
    }

    /// 将总大小切分为 `count` 个尽量均匀的分段。
    ///
    /// - 若无法确定文件大小或文件太小，返回单个分段。
    /// - 分段数不会超过总字节数。
    pub fn split(total_size: u64, count: usize) -> Vec<Segment> {
        if total_size == 0 {
            return Vec::new();
        }
        let count = count.max(1).min(total_size as usize);
        let base = total_size / count as u64;
        let remainder = total_size % count as u64;

        let mut segments = Vec::with_capacity(count);
        let mut cursor = 0u64;
        for index in 0..count {
            let extra = if (index as u64) < remainder { 1 } else { 0 };
            let len = base + extra;
            let end = cursor + len - 1;
            segments.push(Segment {
                index,
                start: cursor,
                end,
            });
            cursor = end + 1;
        }
        segments
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_covers_whole_file_without_gaps() {
        let segments = Segment::split(1000, 8);
        assert_eq!(segments.len(), 8);
        assert_eq!(segments.first().unwrap().start, 0);
        assert_eq!(segments.last().unwrap().end, 999);
        let total: u64 = segments.iter().map(|s| s.len()).sum();
        assert_eq!(total, 1000);
        for pair in segments.windows(2) {
            assert_eq!(pair[0].end + 1, pair[1].start);
        }
    }

    #[test]
    fn split_never_exceeds_total_size() {
        let segments = Segment::split(3, 16);
        assert_eq!(segments.len(), 3);
        assert_eq!(segments.iter().map(|s| s.len()).sum::<u64>(), 3);
    }

    #[test]
    fn split_handles_zero_and_one() {
        assert!(Segment::split(0, 8).is_empty());
        let segments = Segment::split(1, 8);
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].len(), 1);
    }
}
