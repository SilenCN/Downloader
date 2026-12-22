//! 全局令牌桶限速器：所有下载连接共享同一速率上限（字节/秒，0 表示不限速）。

package com.silencn.downloader.data

class RateLimiter {
    @Volatile
    private var rateBps: Long = 0

    private var nextFreeNanos: Long = 0

    fun setRate(bps: Long) {
        rateBps = bps.coerceAtLeast(0)
    }

    /**
     * 为即将写入的 [bytes] 字节预约时间片，并阻塞到可以发送。
     * [cancelled] 返回 true 时提前返回 false（任务被暂停 / 取消）。
     */
    fun acquire(bytes: Long, cancelled: () -> Boolean): Boolean {
        val rate = rateBps
        if (rate <= 0 || bytes <= 0) return !cancelled()
        val targetNanos: Long
        synchronized(this) {
            val now = System.nanoTime()
            if (nextFreeNanos < now) nextFreeNanos = now
            val cost = (bytes.toDouble() * 1_000_000_000.0 / rate.toDouble()).toLong().coerceAtLeast(1)
            nextFreeNanos += cost
            targetNanos = nextFreeNanos
        }
        while (true) {
            if (cancelled()) return false
            val remaining = targetNanos - System.nanoTime()
            if (remaining <= 0) return true
            val sleepMs = (remaining / 1_000_000).coerceIn(1, 50)
            try {
                Thread.sleep(sleepMs)
            } catch (_: InterruptedException) {
                Thread.currentThread().interrupt()
                return false
            }
        }
    }
}
