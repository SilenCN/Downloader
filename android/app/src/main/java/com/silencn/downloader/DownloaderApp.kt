//! 应用入口：初始化下载引擎与通知渠道。

package com.silencn.downloader

import android.app.Application
import com.silencn.downloader.data.DownloadEngine
import com.silencn.downloader.service.Notifications

class DownloaderApp : Application() {
    override fun onCreate() {
        super.onCreate()
        DownloadEngine.init(this)
        Notifications.ensureChannels(this)
    }
}
