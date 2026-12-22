//! 通知：前台下载进度通知与完成通知。

package com.silencn.downloader.service

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.app.NotificationCompat
import com.silencn.downloader.MainActivity
import com.silencn.downloader.R
import com.silencn.downloader.data.TaskState
import com.silencn.downloader.data.UiState
import com.silencn.downloader.data.formatSpeed
import com.silencn.downloader.i18n.Strings
import java.util.concurrent.atomic.AtomicInteger

object Notifications {
    const val CHANNEL_ONGOING = "downloads_ongoing"
    const val CHANNEL_COMPLETE = "downloads_complete"
    const val ONGOING_ID = 1001

    private val completeCounter = AtomicInteger(2000)

    fun ensureChannels(context: Context) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            val ongoing = NotificationChannel(
                CHANNEL_ONGOING,
                "Downloads",
                NotificationManager.IMPORTANCE_LOW,
            ).apply { setShowBadge(false) }
            val complete = NotificationChannel(
                CHANNEL_COMPLETE,
                "Completed",
                NotificationManager.IMPORTANCE_DEFAULT,
            )
            manager.createNotificationChannel(ongoing)
            manager.createNotificationChannel(complete)
        }
    }

    private fun contentIntent(context: Context): PendingIntent {
        val intent = Intent(context, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        return PendingIntent.getActivity(
            context,
            0,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
    }

    /** 前台常驻通知：展示下载中的任务数与实时速度 */
    fun buildOngoing(context: Context, strings: Strings, state: UiState): Notification {
        val active = state.tasks.count {
            !it.task.inTrash && it.task.state in setOf(TaskState.Downloading, TaskState.Queued)
        }
        val downloading = state.tasks.filter { !it.task.inTrash && it.task.state == TaskState.Downloading }
        val text = if (active > 0) {
            "${strings.t("StateDownloading")} $active · ${formatSpeed(state.totalSpeedBps)}"
        } else {
            strings.t("StateScheduled")
        }
        val builder = NotificationCompat.Builder(context, CHANNEL_ONGOING)
            .setSmallIcon(R.drawable.ic_stat_download)
            .setContentTitle("Downloader")
            .setContentText(text)
            .setOnlyAlertOnce(true)
            .setOngoing(true)
            .setSilent(true)
            .setCategory(NotificationCompat.CATEGORY_PROGRESS)
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
            .setContentIntent(contentIntent(context))
        if (downloading.isNotEmpty()) {
            val totalKnown = downloading.all { (it.task.totalSize ?: 0) > 0 }
            if (totalKnown) {
                val totalBytes = downloading.sumOf { it.task.totalSize ?: 0L }.coerceAtLeast(1)
                val doneBytes = downloading.sumOf { it.task.downloaded.coerceAtMost(it.task.totalSize ?: 0L) }
                val percent = ((doneBytes * 100) / totalBytes).toInt().coerceIn(0, 100)
                builder.setProgress(100, percent, false)
            } else {
                builder.setProgress(0, 0, true)
            }
        }
        return builder.build()
    }

    /** 任务完成通知；sound 为 false 时静音 */
    fun notifyCompleted(context: Context, fileName: String, strings: Strings, sound: Boolean) {
        runCatching {
            ensureChannels(context)
            val notification = NotificationCompat.Builder(context, CHANNEL_COMPLETE)
                .setSmallIcon(R.drawable.ic_stat_download)
                .setContentTitle(strings.t("StateCompleted"))
                .setContentText(fileName)
                .setAutoCancel(true)
                .setOnlyAlertOnce(true)
                .setSilent(!sound)
                .setPriority(NotificationCompat.PRIORITY_DEFAULT)
                .setContentIntent(contentIntent(context))
                .build()
            val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            manager.notify(completeCounter.getAndIncrement(), notification)
        }
    }
}
