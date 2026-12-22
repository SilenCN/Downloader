//! 展示格式化：字节数、速度、时间。

package com.silencn.downloader.data

import java.text.SimpleDateFormat
import java.time.Instant
import java.util.Date
import java.util.Locale

private val BYTE_UNITS = listOf("B", "KB", "MB", "GB", "TB")

/** 人类可读的字节数（1024 进制，保留一位小数） */
fun formatBytes(bytes: Long): String {
    if (bytes < 0) return "0 B"
    if (bytes < 1024) return "$bytes B"
    var value = bytes.toDouble()
    var unit = 0
    while (value >= 1024.0 && unit < BYTE_UNITS.lastIndex) {
        value /= 1024.0
        unit++
    }
    return if (value >= 100.0) {
        String.format(Locale.US, "%.0f %s", value, BYTE_UNITS[unit])
    } else {
        String.format(Locale.US, "%.1f %s", value, BYTE_UNITS[unit])
    }
}

/** 下载速度文本 */
fun formatSpeed(bps: Long): String = "${formatBytes(bps)}/s"

/** 把 ISO-8601 时间格式化为本地 `yyyy-MM-dd HH:mm` */
fun formatDateTime(iso: String?): String {
    if (iso.isNullOrBlank()) return "-"
    return runCatching {
        val date = Date.from(Instant.parse(iso))
        SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.getDefault()).format(date)
    }.getOrElse { iso }
}

/** 解析 ISO-8601 时间到本地格式化文本（用于时间选择器回显） */
fun formatDateOnly(iso: String?): String {
    if (iso.isNullOrBlank()) return ""
    return runCatching {
        val date = Date.from(Instant.parse(iso))
        SimpleDateFormat("yyyy-MM-dd", Locale.getDefault()).format(date)
    }.getOrElse { "" }
}

fun formatTimeOnly(iso: String?): String {
    if (iso.isNullOrBlank()) return ""
    return runCatching {
        val date = Date.from(Instant.parse(iso))
        SimpleDateFormat("HH:mm", Locale.getDefault()).format(date)
    }.getOrElse { "" }
}
