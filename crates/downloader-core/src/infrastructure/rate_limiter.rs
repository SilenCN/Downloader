//! 全局限速器：令牌桶算法，支持运行时动态调整速率。
//!
//! 所有下载分段共享同一个实例，实现「全局限速」而非「每连接限速」。
//! 令牌按时间连续补充，线程安全，异步等待不阻塞运行时。

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// 全局令牌桶限速器
pub struct RateLimiter {
    /// 当前速率（字节/秒），0 表示不限速
    rate_bps: AtomicU64,
    state: Mutex<BucketState>,
}

struct BucketState {
    /// 当前可用令牌数（字节）
    tokens: f64,
    /// 上次补充令牌的时间
    last: Instant,
    /// 桶容量（秒的突发量）
    capacity: f64,
}

impl RateLimiter {
    pub fn new(rate_bps: u64) -> Self {
        let capacity = Self::capacity_for(rate_bps);
        Self {
            rate_bps: AtomicU64::new(rate_bps),
            state: Mutex::new(BucketState {
                tokens: capacity,
                last: Instant::now(),
                capacity,
            }),
        }
    }

    /// 桶容量：容 1 秒的突发量，至少 64KB，避免速率很低时无法启动
    fn capacity_for(rate_bps: u64) -> f64 {
        if rate_bps == 0 {
            return 0.0;
        }
        rate_bps.max(64 * 1024) as f64
    }

    /// 动态设置速率（字节/秒）
    pub fn set_rate(&self, rate_bps: u64) {
        self.rate_bps.store(rate_bps, Ordering::Relaxed);
        if let Ok(mut state) = self.state.lock() {
            state.capacity = Self::capacity_for(rate_bps);
            // 令牌不超过新容量
            if state.tokens > state.capacity {
                state.tokens = state.capacity;
            }
            if rate_bps == 0 {
                state.tokens = state.capacity;
            }
        }
    }

    pub fn rate(&self) -> u64 {
        self.rate_bps.load(Ordering::Relaxed)
    }

    /// 等待直到可以发送 `bytes` 字节。
    /// 不限速时立即返回。
    pub async fn acquire(&self, bytes: usize) {
        let rate = self.rate_bps.load(Ordering::Relaxed);
        if rate == 0 || bytes == 0 {
            return;
        }

        loop {
            let wait = {
                let mut state = match self.state.lock() {
                    Ok(s) => s,
                    Err(_) => return, // 锁被污染，放行以免卡死下载
                };
                let now = Instant::now();
                let elapsed = now.duration_since(state.last).as_secs_f64();
                // 按当前速率补充令牌
                let rate_now = self.rate_bps.load(Ordering::Relaxed);
                if rate_now == 0 {
                    return;
                }
                state.tokens = (state.tokens + elapsed * rate_now as f64).min(state.capacity);
                state.last = now;

                let needed = bytes as f64;
                if state.tokens >= needed {
                    state.tokens -= needed;
                    return;
                }
                // 计算需要等待的时间
                let deficit = needed - state.tokens;
                Duration::from_secs_f64(deficit / rate_now as f64)
            };
            tokio::time::sleep(wait).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlimited_returns_immediately() {
        let limiter = RateLimiter::new(0);
        assert_eq!(limiter.rate(), 0);
        // acquire 中不限速分支同步返回，这里仅验证状态
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async { limiter.acquire(1024).await });
    }

    #[test]
    fn dynamic_rate_update() {
        let limiter = RateLimiter::new(1024 * 1024);
        assert_eq!(limiter.rate(), 1024 * 1024);
        limiter.set_rate(2 * 1024 * 1024);
        assert_eq!(limiter.rate(), 2 * 1024 * 1024);
        limiter.set_rate(0);
        assert_eq!(limiter.rate(), 0);
    }
}
