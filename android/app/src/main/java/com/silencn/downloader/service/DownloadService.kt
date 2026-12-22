//! 下载前台服务：让下载任务在应用退到后台后继续运行，并更新进度通知。

package com.silencn.downloader.service

import android.annotation.SuppressLint
import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import com.silencn.downloader.data.DownloadEngine
import com.silencn.downloader.data.TaskState
import com.silencn.downloader.i18n.I18n
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch

class DownloadService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private var observeJob: Job? = null
    private var wakeLock: PowerManager.WakeLock? = null

    override fun onCreate() {
        super.onCreate()
        running = true
        Notifications.ensureChannels(this)
        val notification = buildNotification()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(Notifications.ONGOING_ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
        } else {
            startForeground(Notifications.ONGOING_ID, notification)
        }
        acquireWakeLock()

        observeJob = scope.launch {
            DownloadEngine.get().state.collectLatest { state ->
                updateNotification()
                val hasWork = state.tasks.any {
                    !it.task.inTrash && it.task.state in setOf(
                        TaskState.Downloading,
                        TaskState.Queued,
                        TaskState.Scheduled,
                    )
                }
                if (!hasWork) {
                    delay(900)
                    val latest = DownloadEngine.get().state.value
                    val stillWorking = latest.tasks.any {
                        !it.task.inTrash && it.task.state in setOf(
                            TaskState.Downloading,
                            TaskState.Queued,
                            TaskState.Scheduled,
                        )
                    }
                    if (!stillWorking) stopSelf()
                }
            }
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        updateNotification()
        return START_NOT_STICKY
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onDestroy() {
        running = false
        observeJob?.cancel()
        scope.cancel()
        releaseWakeLock()
        stopForeground(STOP_FOREGROUND_REMOVE)
        super.onDestroy()
    }

    private fun buildNotification() = run {
        val state = DownloadEngine.get().state.value
        val strings = I18n.strings(this, state.settings.language)
        Notifications.buildOngoing(this, strings, state)
    }

    private fun updateNotification() {
        runCatching {
            val notification = buildNotification()
            NotificationManagerCompat.from(this).notify(Notifications.ONGOING_ID, notification)
        }
    }

    @SuppressLint("WakelockTimeout")
    private fun acquireWakeLock() {
        if (wakeLock?.isHeld == true) return
        runCatching {
            val power = getSystemService(Context.POWER_SERVICE) as PowerManager
            wakeLock = power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "Downloader:downloads").apply {
                setReferenceCounted(false)
                acquire()
            }
        }
    }

    private fun releaseWakeLock() {
        runCatching { wakeLock?.let { if (it.isHeld) it.release() } }
        wakeLock = null
    }

    companion object {
        @Volatile
        private var running = false

        /** 确保前台服务已启动（由引擎在有活动任务时调用） */
        fun ensureRunning(context: Context) {
            if (running) return
            runCatching {
                val intent = Intent(context, DownloadService::class.java)
                ContextCompat.startForegroundService(context, intent)
            }
        }
    }
}
