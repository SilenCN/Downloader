//! 本地 HTTP API（仅监听 127.0.0.1:16888），供浏览器扩展与脚本提交任务。
//!
//! 路由：
//! - GET  /api/health  -> ok
//! - GET  /api/tasks   -> 任务快照数组（不含回收站）
//! - POST /api/tasks   -> 新建任务 `{ "url": "...", "file_name": "..." }`

package com.silencn.downloader.data

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.ByteArrayOutputStream
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.Socket

class LocalApiServer(private val engine: DownloadEngine) {
    private var serverSocket: ServerSocket? = null
    private val scope = CoroutineScope(Dispatchers.IO + SupervisorJob())
    private val json = Json { ignoreUnknownKeys = true }

    suspend fun serve() = withContext(Dispatchers.IO) {
        runCatching {
            val socket = ServerSocket()
            socket.reuseAddress = true
            socket.bind(InetSocketAddress(InetAddress.getByName("127.0.0.1"), DownloadEngine.SERVER_PORT))
            serverSocket = socket
            while (true) {
                val client = socket.accept()
                scope.launch { handleClient(client) }
            }
        }
    }

    private suspend fun handleClient(socket: Socket) {
        socket.use { s ->
            runCatching {
                s.soTimeout = 10_000
                val input = s.getInputStream()
                val headBytes = ByteArrayOutputStream()
                while (headBytes.size() < 16_384) {
                    val b = input.read()
                    if (b < 0) break
                    headBytes.write(b)
                    val text = headBytes.toString(Charsets.ISO_8859_1)
                    if (text.endsWith("\r\n\r\n") || text.endsWith("\n\n")) break
                }
                val headText = headBytes.toString(Charsets.ISO_8859_1)
                val lines = headText.split(Regex("\r?\n")).filter { it.isNotEmpty() }
                val requestLine = lines.firstOrNull() ?: return
                val parts = requestLine.split(' ')
                val method = parts.getOrNull(0)?.uppercase() ?: return
                val path = parts.getOrNull(1)?.substringBefore('?') ?: "/"
                val headers = HashMap<String, String>()
                for (line in lines.drop(1)) {
                    val idx = line.indexOf(':')
                    if (idx > 0) {
                        headers[line.substring(0, idx).trim().lowercase()] = line.substring(idx + 1).trim()
                    }
                }
                val contentLength = headers["content-length"]?.toIntOrNull()?.coerceIn(0, 1_048_576) ?: 0
                val bodyBytes = ByteArray(contentLength)
                var read = 0
                while (read < contentLength) {
                    val n = input.read(bodyBytes, read, contentLength - read)
                    if (n < 0) break
                    read += n
                }
                val body = String(bodyBytes, 0, read, Charsets.UTF_8)
                val origin = headers["origin"]

                if (method == "OPTIONS") {
                    writeResponse(s, 204, "No Content", "", "", origin)
                    return
                }

                when {
                    method == "GET" && path == "/api/health" -> {
                        writeResponse(s, 200, "OK", "text/plain; charset=utf-8", "ok", origin)
                    }
                    method == "GET" && path == "/api/tasks" -> {
                        val snapshots = engine.state.value.tasks
                            .filter { !it.task.inTrash }
                            .map { taskJson(it.task, it.speedBps) }
                        val payload = buildJsonArray { snapshots.forEach { add(it) } }.toString()
                        writeResponse(s, 200, "OK", "application/json; charset=utf-8", payload, origin)
                    }
                    method == "POST" && path == "/api/tasks" -> {
                        val result = runCatching {
                            val obj = json.parseToJsonElement(body).jsonObject
                            val url = obj["url"]?.jsonPrimitive?.content?.trim().orEmpty()
                            val fileName = obj["file_name"]?.jsonPrimitive?.content?.takeIf { it.isNotBlank() }
                            require(url.isNotEmpty()) { "缺少 url" }
                            url to fileName
                        }
                        if (result.isFailure) {
                            val payload = errorJson(result.exceptionOrNull()?.message ?: "请求格式错误")
                            writeResponse(s, 400, "Bad Request", "application/json; charset=utf-8", payload, origin)
                            return
                        }
                        val (url, fileName) = result.getOrThrow()
                        val added = engine.addTask(url, fileName)
                        if (added.isSuccess) {
                            val task = added.getOrThrow()
                            val snapshot = engine.state.value.tasks.firstOrNull { it.task.id == task.id }
                            val data = taskJson(task, snapshot?.speedBps ?: 0L)
                            val payload = buildJsonObject {
                                put("ok", JsonPrimitive("success"))
                                put("data", data)
                            }.toString()
                            writeResponse(s, 200, "OK", "application/json; charset=utf-8", payload, origin)
                        } else {
                            val message = added.exceptionOrNull()?.message ?: "添加任务失败"
                            writeResponse(s, 200, "OK", "application/json; charset=utf-8", errorJson(message), origin)
                        }
                    }
                    else -> {
                        writeResponse(
                            s,
                            404,
                            "Not Found",
                            "application/json; charset=utf-8",
                            errorJson("not found"),
                            origin,
                        )
                    }
                }
            }
        }
    }

    private fun errorJson(message: String): String = buildJsonObject {
        put("ok", JsonPrimitive("error"))
        put("message", JsonPrimitive(message))
    }.toString()

    private fun taskJson(task: DownloadTask, speedBps: Long): JsonObject = buildJsonObject {
        put("id", JsonPrimitive(task.id))
        put("url", JsonPrimitive(task.url))
        put("file_name", JsonPrimitive(task.fileName))
        put("save_path", JsonPrimitive(task.savePath))
        if (task.totalSize != null) put("total_size", JsonPrimitive(task.totalSize)) else put("total_size", JsonNull)
        put("downloaded", JsonPrimitive(task.downloaded))
        put("progress", JsonPrimitive(task.progress.toDouble()))
        put("speed_bps", JsonPrimitive(speedBps))
        put("state", JsonPrimitive(stateCode(task.state)))
        if (task.error != null) put("error", JsonPrimitive(task.error)) else put("error", JsonNull)
        put("created_at", JsonPrimitive(task.createdAt))
        put("connections", JsonPrimitive(task.connections))
        put("in_trash", JsonPrimitive(task.inTrash))
        put("retry_count", JsonPrimitive(task.retryCount))
        if (task.scheduledAt != null) put("scheduled_at", JsonPrimitive(task.scheduledAt)) else put("scheduled_at", JsonNull)
    }

    private fun stateCode(state: TaskState): String = when (state) {
        TaskState.Queued -> "queued"
        TaskState.Scheduled -> "scheduled"
        TaskState.Downloading -> "downloading"
        TaskState.Paused -> "paused"
        TaskState.Completed -> "completed"
        TaskState.Failed -> "failed"
        TaskState.Cancelled -> "cancelled"
    }

    private fun writeResponse(
        socket: Socket,
        status: Int,
        reason: String,
        contentType: String,
        body: String,
        origin: String?,
    ) {
        val payload = body.toByteArray(Charsets.UTF_8)
        val builder = StringBuilder()
        builder.append("HTTP/1.1 ").append(status).append(' ').append(reason).append("\r\n")
        if (contentType.isNotEmpty()) builder.append("Content-Type: ").append(contentType).append("\r\n")
        builder.append("Content-Length: ").append(payload.size).append("\r\n")
        builder.append("Connection: close\r\n")
        if (origin != null && isAllowedOrigin(origin)) {
            builder.append("Access-Control-Allow-Origin: ").append(origin).append("\r\n")
            builder.append("Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n")
            builder.append("Access-Control-Allow-Headers: Content-Type\r\n")
            builder.append("Vary: Origin\r\n")
        }
        builder.append("\r\n")
        val out = socket.getOutputStream()
        out.write(builder.toString().toByteArray(Charsets.ISO_8859_1))
        if (payload.isNotEmpty()) out.write(payload)
        out.flush()
    }

    companion object {
        /** 允许浏览器扩展与本机调试来源跨域访问（与桌面端规则一致） */
        fun isAllowedOrigin(origin: String): Boolean {
            val lower = origin.lowercase()
            if (lower.startsWith("http://localhost") || lower.startsWith("http://127.0.0.1")) return true
            val scheme = lower.substringBefore("://", "")
            return scheme == "extension" || scheme == "chrome-extension" || scheme.endsWith("-extension")
        }
    }
}
