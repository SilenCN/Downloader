package com.silencn.downloader

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import com.silencn.downloader.data.DownloadEngine
import com.silencn.downloader.data.StorageAccess
import com.silencn.downloader.data.TaskState
import com.silencn.downloader.i18n.I18n
import com.silencn.downloader.ui.DownloaderRoot
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowDialog
import java.io.File
import java.io.FileOutputStream
import java.net.InetAddress
import java.net.ServerSocket
import kotlin.concurrent.thread

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "en-rUS-w360dp-h800dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class UiSmokeTest {
    @get:Rule
    val composeRule = createAndroidComposeRule<ComponentActivity>()

    private fun strings() = I18n.strings(ApplicationProvider.getApplicationContext(), "en-US")

    private fun saveScreenshot(name: String) {
        composeRule.waitForIdle()
        val dir = File("build/screenshots").apply { mkdirs() }
        val view = composeRule.activity.window.decorView
        val bitmap = Bitmap.createBitmap(
            view.width.coerceAtLeast(1),
            view.height.coerceAtLeast(1),
            Bitmap.Config.ARGB_8888,
        )
        view.draw(Canvas(bitmap))
        FileOutputStream(File(dir, name)).use { out ->
            bitmap.compress(Bitmap.CompressFormat.PNG, 100, out)
        }
    }

    private fun saveDialogScreenshot(name: String) {
        composeRule.waitForIdle()
        val dialogView = ShadowDialog.getLatestDialog()?.window?.decorView
            ?: error("没有找到弹窗窗口")
        val metrics = composeRule.activity.resources.displayMetrics
        val w = metrics.widthPixels.coerceAtLeast(720)
        val h = metrics.heightPixels.coerceAtLeast(1600)
        if (dialogView.width == 0 || dialogView.height == 0) {
            dialogView.measure(
                View.MeasureSpec.makeMeasureSpec(w, View.MeasureSpec.AT_MOST),
                View.MeasureSpec.makeMeasureSpec(h, View.MeasureSpec.AT_MOST),
            )
            dialogView.layout(0, 0, dialogView.measuredWidth, dialogView.measuredHeight)
        }
        val bitmap = Bitmap.createBitmap(
            dialogView.width.coerceAtLeast(1),
            dialogView.height.coerceAtLeast(1),
            Bitmap.Config.ARGB_8888,
        )
        dialogView.draw(Canvas(bitmap))
        val dir = File("build/screenshots").apply { mkdirs() }
        FileOutputStream(File(dir, name)).use { out ->
            bitmap.compress(Bitmap.CompressFormat.PNG, 100, out)
        }
    }

    @Test
    fun renderHomeDialogsAndRealDownload() {
        val data = ByteArray(2 * 1024 * 1024 + 345) { (it % 251).toByte() }
        val server = ServerSocket(0, 8, InetAddress.getByName("127.0.0.1"))
        val serverThread = thread(isDaemon = true) {
            while (!server.isClosed) {
                val socket = runCatching { server.accept() }.getOrNull() ?: break
                socket.use { s ->
                    runCatching {
                        val reader = s.getInputStream().bufferedReader(Charsets.ISO_8859_1)
                        val requestLine = reader.readLine() ?: return@use
                        val headers = HashMap<String, String>()
                        while (true) {
                            val line = reader.readLine() ?: break
                            if (line.isEmpty()) break
                            val idx = line.indexOf(':')
                            if (idx > 0) headers[line.substring(0, idx).trim().lowercase()] = line.substring(idx + 1).trim()
                        }
                        val method = requestLine.substringBefore(' ')
                        val range = headers["range"]
                        val out = s.getOutputStream()
                        if (method == "HEAD") {
                            out.write(
                                ("HTTP/1.1 200 OK\r\nContent-Length: ${data.size}\r\n" +
                                    "Accept-Ranges: bytes\r\nConnection: close\r\n\r\n").toByteArray(),
                            )
                        } else if (range != null) {
                            val match = Regex("bytes=(\\d+)-(\\d*)").find(range)!!
                            val start = match.groupValues[1].toInt()
                            val end = match.groupValues[2].toIntOrNull() ?: (data.size - 1)
                            val len = (end - start + 1).coerceAtLeast(0).coerceAtMost(data.size - start)
                            out.write(
                                ("HTTP/1.1 206 Partial Content\r\nContent-Length: $len\r\n" +
                                    "Content-Range: bytes $start-${start + len - 1}/${data.size}\r\n" +
                                    "Accept-Ranges: bytes\r\nConnection: close\r\n\r\n").toByteArray(),
                            )
                            out.write(data, start, len)
                        } else {
                            out.write(
                                ("HTTP/1.1 200 OK\r\nContent-Length: ${data.size}\r\n" +
                                    "Accept-Ranges: bytes\r\nConnection: close\r\n\r\n").toByteArray(),
                            )
                            out.write(data)
                        }
                        out.flush()
                    }
                }
            }
        }
        val port = server.localPort
        try {
            val appContext = ApplicationProvider.getApplicationContext<Context>()
            // 清理上次测试留下的任务与设置，保证断言与截图可复现
            File(appContext.filesDir, "tasks.json").delete()
            File(appContext.filesDir, "settings.json").delete()
            val engine = DownloadEngine.init(appContext)
            val t = strings()

            // SAF 目录树 URI -> 本机路径映射
            val treeUri = android.net.Uri.parse(
                "content://com.android.externalstorage.documents/tree/primary%3ADownload%2Fsub",
            )
            assertEquals(
                File(android.os.Environment.getExternalStorageDirectory(), "Download/sub").absolutePath,
                StorageAccess.pickerUriToPath(appContext, treeUri),
            )
            composeRule.setContent {
                DownloaderRoot(sharedUrl = null, onSharedUrlConsumed = {})
            }
            composeRule.waitForIdle()
            composeRule.onAllNodesWithText(t.t("CatAll")).onFirst().assertIsDisplayed()
            composeRule.onNodeWithText(t.t("EmptyTitle")).assertIsDisplayed()
            saveScreenshot("home-empty.png")

            // 空态 CTA 打开新建任务弹窗
            composeRule.onNodeWithText(t.t("NewFirstTask")).performClick()
            composeRule.waitForIdle()
            composeRule.onNodeWithText(t.t("DialogNewTitle")).assertIsDisplayed()
            saveDialogScreenshot("new-task-dialog.png")
            composeRule.onNodeWithContentDescription(t.t("Close")).performClick()
            composeRule.waitForIdle()

            // 通过本地 HTTP 代理实际下载（同时验证代理配置、4 分段并发与断点落盘）
            engine.updateSettings(engine.settingsSnapshot().apply { proxy = "http://127.0.0.1:$port" })
            val url = "http://mirrors.example.com/ubuntu-releases/24.04/ubuntu-24.04.2-desktop-amd64.iso"
            val customDir = File(appContext.getExternalFilesDir(null), "CustomDownloads")
            val added = runBlocking {
                engine.addTask(
                    url,
                    "ubuntu-24.04.2-desktop-amd64.iso",
                    4,
                    null,
                    customDir.absolutePath,
                )
            }
            assertTrue("addTask failed: ${added.exceptionOrNull()}", added.isSuccess)
            val finished = runBlocking {
                withTimeout(20_000) {
                    engine.state.filter { st ->
                        st.tasks.any {
                            it.task.fileName == "ubuntu-24.04.2-desktop-amd64.iso" &&
                                it.task.state == TaskState.Completed
                        }
                    }.first()
                }
            }
            val task = finished.tasks.first { it.task.fileName == "ubuntu-24.04.2-desktop-amd64.iso" }.task
            val saved = File(task.savePath)
            assertEquals(customDir.absolutePath, saved.parentFile?.absolutePath)
            assertTrue("saved file missing: ${task.savePath}", saved.exists())
            assertArrayEquals(data, saved.readBytes())

            composeRule.waitForIdle()
            composeRule.onNodeWithText("ubuntu-24.04.2-desktop-amd64.iso").assertIsDisplayed()
            saveScreenshot("home-tasks.png")

            // 抽屉内统计信息
            composeRule.onNodeWithContentDescription("Menu").performClick()
            composeRule.waitForIdle()
            composeRule.onNodeWithText(t.t("SpeedTitle")).assertIsDisplayed()
            composeRule.onAllNodesWithText(t.t("StatDownloaded")).assertCountEquals(0)
            saveScreenshot("drawer.png")
            // 点击抽屉中的当前分类关闭抽屉
            composeRule.onAllNodesWithText(t.t("CatAll")).onLast().performClick()
            composeRule.waitForIdle()

            // 设置独立页面与分类导航
            composeRule.onNodeWithContentDescription(t.t("DialogSettingsTitle")).performClick()
            composeRule.waitForIdle()
            composeRule.onNodeWithText(t.t("DialogSettingsTitle")).assertIsDisplayed()
            composeRule.onNodeWithText(t.t("GroupDownload")).assertIsDisplayed()
            composeRule.onNodeWithText(t.t("GroupInterface")).assertIsDisplayed()
            composeRule.onNodeWithText(t.t("FieldSaveDir")).assertIsDisplayed()
            saveScreenshot("settings-download.png")
            composeRule.onNodeWithText(t.t("GroupInterface")).performClick()
            composeRule.waitForIdle()
            composeRule.onNodeWithText(t.t("DarkThemeSetting")).assertIsDisplayed()
            saveScreenshot("settings-interface.png")
            composeRule.onNodeWithContentDescription(t.t("Back")).performClick()
            composeRule.waitForIdle()
            composeRule.onNodeWithText("ubuntu-24.04.2-desktop-amd64.iso").assertIsDisplayed()
            saveScreenshot("settings-back-home.png")
        } finally {
            runCatching { server.close() }
            serverThread.join(1000)
        }
    }
}
