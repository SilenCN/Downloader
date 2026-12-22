//! 任务与设置数据模型。
//!
//! 字段命名与旧版（Rust 核心）的 JSON 保持一致（snake_case），
//! 升级后可直接读取原有 tasks.json / settings.json，断点进度不丢失。

package com.silencn.downloader.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import java.time.Instant

/** 当前时间的 ISO-8601 字符串（UTC） */
fun nowIso(): String = Instant.now().toString()

/** 任务状态机 */
@Serializable
enum class TaskState {
    @SerialName("queued")
    Queued,

    @SerialName("scheduled")
    Scheduled,

    @SerialName("downloading")
    Downloading,

    @SerialName("paused")
    Paused,

    @SerialName("completed")
    Completed,

    @SerialName("failed")
    Failed,

    @SerialName("cancelled")
    Cancelled;

    val isTerminal: Boolean
        get() = this == Completed || this == Cancelled

    /** 文案键 */
    val labelKey: String
        get() = when (this) {
            Queued -> "StateQueued"
            Scheduled -> "StateScheduled"
            Downloading -> "StateDownloading"
            Paused -> "StatePaused"
            Completed -> "StateCompleted"
            Failed -> "StateFailed"
            Cancelled -> "StateCancelled"
        }
}

/** 单个分段的断点进度（闭区间 `[start, end]`） */
@Serializable
data class SegmentProgress(
    val index: Int,
    val start: Long,
    val end: Long,
    val downloaded: Long = 0,
) {
    val nextOffset: Long
        get() = start + downloaded

    /** 分段长度；未知大小时为 Long.MAX_VALUE */
    val length: Long
        get() = if (end == Long.MAX_VALUE) Long.MAX_VALUE else end - start + 1

    val isComplete: Boolean
        get() = end != Long.MAX_VALUE && nextOffset > end
}

/** 下载任务实体 */
@Serializable
data class DownloadTask(
    val id: String,
    val url: String,
    @SerialName("file_name")
    var fileName: String,
    @SerialName("save_path")
    var savePath: String,
    @SerialName("total_size")
    var totalSize: Long? = null,
    var downloaded: Long = 0,
    var state: TaskState = TaskState.Queued,
    @SerialName("created_at")
    var createdAt: String = nowIso(),
    var connections: Int = 8,
    var error: String? = null,
    var segments: List<SegmentProgress> = emptyList(),
    @SerialName("in_trash")
    var inTrash: Boolean = false,
    @SerialName("retry_count")
    var retryCount: Int = 0,
    @SerialName("scheduled_at")
    var scheduledAt: String? = null,
) {
    /** 进度 0.0 ~ 1.0；总大小未知时返回 0 */
    val progress: Float
        get() {
            val total = totalSize ?: return 0f
            if (total <= 0) return 0f
            return (downloaded.toDouble() / total.toDouble()).coerceIn(0.0, 1.0).toFloat()
        }

    val remainingBytes: Long
        get() {
            val total = totalSize ?: return 0
            return (total - downloaded).coerceAtLeast(0)
        }
}

/** 界面快照：任务 + 当前实时速度 */
data class TaskUi(
    val task: DownloadTask,
    val speedBps: Long = 0,
) {
    val progress: Float get() = task.progress
}

/** 界面整体状态 */
data class UiState(
    val tasks: List<TaskUi> = emptyList(),
    val settings: AppSettings = AppSettings(),
    val totalSpeedBps: Long = 0,
)

/** 应用设置（与 Rust `AppSettings` 字段对齐，额外增加深色主题持久化） */
@Serializable
data class AppSettings(
    @SerialName("save_dir")
    var saveDir: String = "",
    var connections: Int = 8,
    @SerialName("max_concurrent_tasks")
    var maxConcurrentTasks: Int = 4,
    @SerialName("speed_limit_bps")
    var speedLimitBps: Long = 0,
    @SerialName("max_retries")
    var maxRetries: Int = 3,
    @SerialName("retry_delay_secs")
    var retryDelaySecs: Int = 2,
    @SerialName("sound_on_complete")
    var soundOnComplete: Boolean = true,
    var proxy: String = "",
    @SerialName("user_agent")
    var userAgent: String = "",
    var referer: String = "",
    @SerialName("auto_start")
    var autoStart: Boolean = false,
    var language: String = "",
    @SerialName("dark_theme")
    var darkTheme: Boolean = true,
) {
    /** 规范化：把非法数值收敛到合法范围 */
    fun normalize() {
        connections = connections.coerceIn(1, 32)
        maxConcurrentTasks = maxConcurrentTasks.coerceIn(1, 16)
        speedLimitBps = speedLimitBps.coerceAtLeast(0)
        maxRetries = maxRetries.coerceAtLeast(0)
        retryDelaySecs = retryDelaySecs.coerceIn(0, 3600)
    }
}

/** 构建分段：与 Rust `Segment::split` 相同，均匀切分并保证无空洞 */
fun buildSegments(totalSize: Long?, connections: Int): List<SegmentProgress> {
    if (totalSize == null || totalSize <= 0) {
        return listOf(SegmentProgress(index = 0, start = 0, end = Long.MAX_VALUE, downloaded = 0))
    }
    val count = connections.coerceAtLeast(1).toLong().coerceAtMost(totalSize)
    val base = totalSize / count
    val remainder = totalSize % count
    val result = ArrayList<SegmentProgress>(count.toInt())
    var cursor = 0L
    for (i in 0 until count) {
        val len = base + if (i < remainder) 1 else 0
        val end = cursor + len - 1
        result.add(SegmentProgress(index = i.toInt(), start = cursor, end = end, downloaded = 0))
        cursor = end + 1
    }
    return result
}

/** 从 URL 推导文件名（去掉查询参数） */
fun deriveNameFromUrl(url: String): String {
    val withoutQuery = url.substringBefore('?').substringBefore('#')
    val withoutScheme = withoutQuery.substringAfter("://", withoutQuery)
    val path = withoutScheme.substringAfter('/', "")
    val name = path.substringAfterLast('/')
    return name.ifBlank { "download" }
}

/** 清理文件名中的路径分隔符与控制字符，避免目录穿越 */
fun sanitizeFileName(raw: String): String {
    val cleaned = raw.trim().map { ch ->
        if (ch == '/' || ch == '\\' || ch.code < 0x20) '_' else ch
    }.joinToString("").trim('.', ' ')
    return cleaned.ifBlank { "download" }.take(160)
}
