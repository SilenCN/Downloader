//! 主 Activity：启用全面屏并承载 Compose 界面，接收分享链接。

package com.silencn.downloader

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.mutableStateOf
import com.silencn.downloader.data.DownloadEngine
import com.silencn.downloader.ui.DownloaderRoot

class MainActivity : ComponentActivity() {
    private val sharedUrl = mutableStateOf<String?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        DownloadEngine.init(applicationContext)
        handleIntent(intent)
        setContent {
            DownloaderRoot(
                sharedUrl = sharedUrl.value,
                onSharedUrlConsumed = { sharedUrl.value = null },
            )
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIntent(intent)
    }

    private fun handleIntent(intent: Intent?) {
        if (intent?.action == Intent.ACTION_SEND) {
            val text = intent.getStringExtra(Intent.EXTRA_TEXT)
            if (!text.isNullOrBlank()) {
                sharedUrl.value = Regex("https?://\\S+").find(text)?.value ?: text.trim()
            }
        }
    }
}
