//! 下载引擎：任务队列、多线程分段下载、断点续传、限速、重试与持久化。
//!
//! 单例由 Application 初始化；所有状态变更受 `lock` 保护，
//! 通过 `StateFlow<UiState>` 向界面与前台服务广播。

package com.silencn.downloader.data

import android.content.Context
import android.media.AudioManager
import android.media.ToneGenerator
import com.silencn.downloader.i18n.I18n
import com.silencn.downloader.service.DownloadService
import com.silencn.downloader.service.Notifications
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import okhttp3.Call
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import java.io.File
import java.io.IOException
import java.io.RandomAccessFile
import java.net.InetSocketAddress
import java.net.Proxy
import java.net.URLDecoder
import java.time.Instant
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.atomic.AtomicReference

/** 运行中任务的停止原因 */
enum class StopReason { None, Pause, Cancel, Remove, Restart }

/** 一次探测得到的远端文件信息 */
data class ProbeResult(
    val totalSize: Long?,
    val suggestedName: String?,
    val acceptsRanges: Boolean,
)

/** 单个运行任务的线程安全运行态 */
class TaskRuntime(
    val id: String,
    val segments: List<SegmentProgress>,
) {
    val progress: Array<AtomicLong> = Array(segments.size) { AtomicLong(segments[it].downloaded.coerceAtLeast(0)) }
    val done: Array<AtomicBoolean> = Array(segments.size) { AtomicBoolean(segments[it].isComplete) }
    val stop = AtomicReference(StopReason.None)
    val calls: MutableSet<Call> = ConcurrentHashMap.newKeySet()

    @Volatile
    var job: Job? = null

    fun isComplete(index: Int): Boolean {
        val seg = segments[index]
        return if (seg.end == Long.MAX_VALUE) {
            done[index].get()
        } else {
            seg.start + progress[index].get() > seg.end
        }
    }

    fun allComplete(): Boolean = segments.indices.all { isComplete(it) }

    fun total(): Long {
        var sum = 0L
        for (p in progress) sum += p.get()
        return sum
    }

    fun snapshotSegments(): List<SegmentProgress> =
        segments.mapIndexed { i, seg -> seg.copy(downloaded = progress[i].get()) }

    fun cancelCalls() {
        for (call in calls) runCatching { call.cancel() }
    }
}

class DownloadEngine private constructor(context: Context) {
    private val appContext: Context = context.applicationContext
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        coerceInputValues = true
    }
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val lock = Any()

    private val tasks = LinkedHashMap<String, DownloadTask>()
    private val speeds = HashMap<String, Long>()
    private val active = HashMap<String, TaskRuntime>()
    private val limiter = RateLimiter()
    private val apiServer = LocalApiServer(this)

    private val _state = MutableStateFlow(UiState())
    val state: StateFlow<UiState> = _state.asStateFlow()

    private var settings = AppSettings()

    @Volatile
    private var client: OkHttpClient = OkHttpClient()

    private val settingsFile: File get() = File(appContext.filesDir, "settings.json")
    private val tasksFile: File get() = File(appContext.filesDir, "tasks.json")

    init {
        loadFromDisk()
        client = buildClient(settings)
        limiter.setRate(settings.speedLimitBps)
        synchronized(lock) { emitLocked() }
        scope.launch {
            delay(150)
            schedulerLoop()
        }
        scope.launch { apiServer.serve() }
    }

    // ===== 启动与持久化 =====

    private fun loadFromDisk() {
        val loadedSettings = runCatching {
            if (settingsFile.exists()) json.decodeFromString<AppSettings>(settingsFile.readText()) else AppSettings()
        }.getOrElse { AppSettings() }
        if (loadedSettings.saveDir.isBlank()) {
            loadedSettings.saveDir = defaultDownloadDir().absolutePath
        }
        loadedSettings.normalize()
        settings = loadedSettings
        runCatching { File(settings.saveDir).mkdirs() }

        runCatching {
            if (tasksFile.exists()) {
                val list = json.decodeFromString<List<DownloadTask>>(tasksFile.readText())
                tasks.clear()
                for (t in list) tasks[t.id] = t
            }
        }
    }

    private fun saveSettingsLocked() {
        runCatching { settingsFile.writeText(json.encodeToString(settings)) }
    }

    private fun saveTasksLocked() {
        runCatching { tasksFile.writeText(json.encodeToString(tasks.values.toList())) }
    }

    private fun emitLocked() {
        // 新建的任务排在最前，便于添加后立即看到
        val list = tasks.values.toList().asReversed().map { TaskUi(it.copy(), speeds[it.id] ?: 0L) }
        _state.value = UiState(
            tasks = list,
            settings = settings.copy(),
            totalSpeedBps = speeds.values.sum(),
        )
    }

    // ===== 设置与对外查询 =====

    fun defaultDownloadDir(): File =
        appContext.getExternalFilesDir(null)?.let { File(it, "Downloader") } ?: File(appContext.filesDir, "Downloader")

    fun defaultSettings(): AppSettings = AppSettings(saveDir = defaultDownloadDir().absolutePath)

    fun settingsSnapshot(): AppSettings = synchronized(lock) { settings.copy() }

    fun updateSettings(newSettings: AppSettings) {
        synchronized(lock) {
            val normalized = newSettings.copy().apply {
                if (saveDir.isBlank()) saveDir = defaultDownloadDir().absolutePath
                normalize()
            }
            settings = normalized
            client = buildClient(normalized)
            limiter.setRate(normalized.speedLimitBps)
            runCatching { File(normalized.saveDir).mkdirs() }
            saveSettingsLocked()
            emitLocked()
            pumpLocked()
        }
    }

    // ===== 新建任务 =====

    suspend fun addTask(
        url: String,
        fileName: String? = null,
        connections: Int? = null,
        scheduledAtMillis: Long? = null,
        saveDir: String? = null,
    ): Result<DownloadTask> = withContext(Dispatchers.IO) {
        runCatching {
            val trimmed = url.trim()
            require(trimmed.startsWith("http://") || trimmed.startsWith("https://")) {
                "链接必须以 http:// 或 https:// 开头"
            }
            val snapshot = synchronized(lock) { settings.copy() }
            val targetDir = saveDir?.trim()?.takeIf { it.isNotEmpty() } ?: snapshot.saveDir
            require(StorageAccess.ensureWritable(appContext, targetDir)) { "保存目录不可用或没有写入权限" }
            val dir = File(targetDir)
            val probe = probeUrl(trimmed, snapshot, client)
            val chosenName = fileName?.takeIf { it.isNotBlank() }?.let { sanitizeFileName(it) }
                ?: probe.suggestedName?.let { sanitizeFileName(it) }
                ?: sanitizeFileName(deriveNameFromUrl(trimmed))
            val conns = (connections ?: snapshot.connections).coerceIn(1, 32)
            val segments = if (probe.totalSize != null && probe.totalSize > 0 && probe.acceptsRanges) {
                buildSegments(probe.totalSize, conns)
            } else {
                buildSegments(null, conns)
            }
            val scheduled = scheduledAtMillis?.takeIf { it > System.currentTimeMillis() }
            val task = DownloadTask(
                id = UUID.randomUUID().toString(),
                url = trimmed,
                fileName = chosenName,
                savePath = File(dir, chosenName).absolutePath,
                totalSize = probe.totalSize,
                state = if (scheduled != null) TaskState.Scheduled else TaskState.Queued,
                connections = conns,
                segments = segments,
                scheduledAt = scheduled?.let { Instant.ofEpochMilli(it).toString() },
            )
            synchronized(lock) {
                tasks[task.id] = task
                saveTasksLocked()
                emitLocked()
                pumpLocked()
                task.copy()
            }
        }
    }

    private fun probeUrl(url: String, s: AppSettings, http: OkHttpClient): ProbeResult {
        var suggestedName: String? = null
        var size: Long? = null
        var acceptsRanges = false
        var headOk = false

        fun capture(resp: Response) {
            parseContentDisposition(resp.header("Content-Disposition"))?.let { suggestedName = it }
        }

        try {
            val req = baseRequest(url, s).head().build()
            http.newCall(req).execute().use { resp ->
                if (resp.isSuccessful) {
                    headOk = true
                    capture(resp)
                    size = resp.header("Content-Length")?.toLongOrNull()?.takeIf { it > 0 }
                    acceptsRanges = resp.header("Accept-Ranges")?.lowercase()?.contains("bytes") == true
                }
            }
        } catch (_: Exception) {
        }

        try {
            val req = baseRequest(url, s).header("Range", "bytes=0-0").get().build()
            http.newCall(req).execute().use { resp ->
                if (resp.isSuccessful) {
                    capture(resp)
                    if (resp.code == 206) {
                        acceptsRanges = true
                        val range = parseContentRange(resp.header("Content-Range"))
                        if (range?.total != null && range.total!! > 0) size = range.total
                    } else if (resp.code == 200) {
                        if (size == null) size = resp.header("Content-Length")?.toLongOrNull()?.takeIf { it > 0 }
                    }
                } else if (!headOk) {
                    throw IOException("HTTP ${resp.code}")
                }
            }
        } catch (e: IOException) {
            if (!headOk) throw e
        }

        return ProbeResult(size, suggestedName, acceptsRanges)
    }

    private fun baseRequest(url: String, s: AppSettings): Request.Builder {
        val builder = Request.Builder().url(url).header("Accept-Encoding", "identity")
        builder.header("User-Agent", s.userAgent.ifBlank { DEFAULT_UA })
        if (s.referer.isNotBlank()) builder.header("Referer", s.referer)
        return builder
    }

    private fun buildClient(s: AppSettings): OkHttpClient {
        val builder = OkHttpClient.Builder()
            .connectTimeout(20, TimeUnit.SECONDS)
            .readTimeout(30, TimeUnit.SECONDS)
            .writeTimeout(30, TimeUnit.SECONDS)
            .retryOnConnectionFailure(true)
            .followRedirects(true)
            .followSslRedirects(true)
        parseProxy(s.proxy)?.let { builder.proxy(it) }
        return builder.build()
    }

    private fun parseProxy(raw: String): Proxy? {
        val text = raw.trim()
        if (text.isEmpty()) return null
        val socks = text.startsWith("socks", ignoreCase = true)
        val hostPort = text.substringAfter("://", text).substringBefore('/')
        val host = hostPort.substringBeforeLast(':', "")
        val port = hostPort.substringAfterLast(':', "").toIntOrNull() ?: return null
        if (host.isBlank() || port !in 1..65535) return null
        return Proxy(
            if (socks) Proxy.Type.SOCKS else Proxy.Type.HTTP,
            InetSocketAddress(host, port),
        )
    }

    // ===== 调度循环 =====

    private suspend fun schedulerLoop() {
        while (currentCoroutineContext().isActive) {
            try {
                synchronized(lock) { pumpLocked() }
            } catch (_: Exception) {
            }
            delay(500)
        }
    }

    /** 启动到期的定时任务，并按并发上限启动排队任务（须持有 lock） */
    private fun pumpLocked(): Boolean {
        var changed = false
        val now = System.currentTimeMillis()
        for (t in tasks.values) {
            if (!t.inTrash && t.state == TaskState.Scheduled) {
                val at = parseIsoMillis(t.scheduledAt)
                if (at != null && at <= now) {
                    t.state = TaskState.Queued
                    t.scheduledAt = null
                    changed = true
                }
            }
        }

        val limit = settings.maxConcurrentTasks.coerceAtLeast(1)
        if (active.size < limit) {
            val candidates = tasks.values
                .filter {
                    !it.inTrash &&
                        (it.state == TaskState.Queued || it.state == TaskState.Downloading) &&
                        !active.containsKey(it.id)
                }
                .sortedBy { it.createdAt }
            for (t in candidates) {
                if (active.size >= limit) break
                t.state = TaskState.Downloading
                t.error = null
                if (t.savePath.isBlank()) {
                    val dir = File(settings.saveDir).apply { runCatching { mkdirs() } }
                    t.savePath = File(dir, t.fileName).absolutePath
                } else {
                    File(t.savePath).parentFile?.let { dir -> runCatching { dir.mkdirs() } }
                }
                val temp = tempFileFor(t)
                if (!temp.exists() && t.segments.any { it.downloaded > 0 }) {
                    t.segments = t.segments.map { it.copy(downloaded = 0) }
                    t.downloaded = 0
                }
                if (t.segments.isEmpty()) t.segments = buildSegments(t.totalSize, t.connections)
                val runtime = TaskRuntime(t.id, t.segments)
                active[t.id] = runtime
                runtime.job = scope.launch { runTask(t.id, runtime) }
                changed = true
            }
        }
        if (changed) {
            saveTasksLocked()
            emitLocked()
        }
        maybeStartServiceLocked()
        return changed
    }

    private fun maybeStartServiceLocked() {
        val needService = active.isNotEmpty() || tasks.values.any {
            !it.inTrash && it.state in setOf(TaskState.Downloading, TaskState.Queued, TaskState.Scheduled)
        }
        if (needService) DownloadService.ensureRunning(appContext)
    }

    // ===== 单任务执行 =====

    private suspend fun runTask(id: String, rt: TaskRuntime) {
        var lastError: String? = null
        val reporter = scope.launch { reportProgress(id, rt) }
        try {
            while (rt.stop.get() == StopReason.None) {
                val roundError = runSegmentRound(id, rt)
                if (rt.stop.get() != StopReason.None) {
                    lastError = null
                    break
                }
                if (roundError == null) break
                lastError = roundError
                val (maxRetries, delaySecs, retryCount) = synchronized(lock) {
                    Triple(settings.maxRetries, settings.retryDelaySecs, tasks[id]?.retryCount ?: 0)
                }
                if (retryCount >= maxRetries) break
                synchronized(lock) {
                    val t = tasks[id] ?: return@synchronized
                    t.retryCount = retryCount + 1
                    t.error = roundError
                    saveTasksLocked()
                    emitLocked()
                }
                var waitMs = delaySecs * 1000L
                while (waitMs > 0 && rt.stop.get() == StopReason.None) {
                    val step = minOf(waitMs, 100L)
                    delay(step)
                    waitMs -= step
                }
            }
        } catch (e: Exception) {
            lastError = e.message ?: e.javaClass.simpleName
        } finally {
            reporter.cancel()
            finishRun(id, rt, lastError)
        }
    }

    /** 以 500ms 周期汇总进度、速度并周期性落盘 */
    private suspend fun reportProgress(id: String, rt: TaskRuntime) {
        var lastTotal = rt.total()
        var lastTime = System.nanoTime()
        var tick = 0
        while (currentCoroutineContext().isActive && rt.stop.get() == StopReason.None) {
            delay(500)
            if (rt.stop.get() != StopReason.None) break
            val total = rt.total()
            val now = System.nanoTime()
            val dt = (now - lastTime).coerceAtLeast(1)
            val speed = ((total - lastTotal).coerceAtLeast(0) * 1_000_000_000.0 / dt).toLong()
            lastTotal = total
            lastTime = now
            synchronized(lock) {
                val t = tasks[id] ?: return
                if (active[id] !== rt) return
                t.downloaded = total
                t.segments = rt.snapshotSegments()
                speeds[id] = speed
                emitLocked()
                tick++
                if (tick % 2 == 0) saveTasksLocked()
            }
        }
    }

    /** 执行一轮所有未完成分段；返回首个错误（全部完成返回 null） */
    private suspend fun runSegmentRound(id: String, rt: TaskRuntime): String? {
        val todo = rt.segments.indices.filter { !rt.isComplete(it) }
        if (todo.isEmpty()) return null
        var firstError: String? = null
        val temp = synchronized(lock) {
            val t = tasks[id] ?: return null
            tempFileFor(t).also { it.parentFile?.let { dir -> runCatching { dir.mkdirs() } } }
        }
        // 同一轮内并行下载各分段；任一失败则取消其余连接
        val jobs = todo.map { index ->
            scope.launch {
                val err = downloadSegment(id, rt, index, temp)
                if (err != null && rt.stop.get() == StopReason.None) {
                    synchronized(lock) {
                        if (firstError == null) firstError = err
                    }
                    rt.cancelCalls()
                }
            }
        }
        jobs.forEach { it.join() }
        if (rt.stop.get() != StopReason.None) return null
        return firstError
    }

    private fun downloadSegment(id: String, rt: TaskRuntime, index: Int, temp: File): String? {
        val seg = rt.segments[index]
        val progress = rt.progress[index]
        var loop = true
        while (loop && rt.stop.get() == StopReason.None) {
            val offset = seg.start + progress.get()
            if (seg.end != Long.MAX_VALUE && offset > seg.end) return null
            if (rt.isComplete(index)) return null

            val snapshot = synchronized(lock) { settings.copy() }
            val http = client
            val url = synchronized(lock) { tasks[id]?.url } ?: return "任务不存在"
            val requestBuilder = baseRequest(url, snapshot)
            if (seg.end != Long.MAX_VALUE) {
                requestBuilder.header("Range", "bytes=$offset-${seg.end}")
            } else if (offset > 0) {
                requestBuilder.header("Range", "bytes=$offset-")
            }
            val call = http.newCall(requestBuilder.build())
            rt.calls.add(call)
            try {
                call.execute().use { resp ->
                    val code = resp.code
                    if (code == 416) {
                        if (seg.end != Long.MAX_VALUE && offset > seg.end) {
                            rt.done[index].set(true)
                            return null
                        }
                        return "HTTP 416"
                    }
                    if (code != 200 && code != 206) return "HTTP $code"
                    val body = resp.body ?: return "响应为空"

                    if (code == 200 && offset > 0) {
                        // 服务器忽略了 Range：单分段任务从头重下
                        if (rt.segments.size > 1) return "服务器不支持分段续传"
                        val old = progress.getAndSet(0)
                        if (old != 0L) {
                            rt.done[index].set(false)
                            RandomAccessFile(temp, "rw").use { it.setLength(0) }
                        }
                        return@use
                    }

                    val range = parseContentRange(resp.header("Content-Range"))
                    if (code == 206 && range?.start != null && range.start != offset) {
                        return "服务器返回的分段范围不匹配"
                    }
                    val knownTotal = range?.total
                        ?: if (code == 200) resp.header("Content-Length")?.toLongOrNull() else null
                    if (knownTotal != null && knownTotal > 0) updateTotalSize(id, knownTotal)

                    val writeStart = if (code == 206) offset else 0L
                    val buffer = ByteArray(BUFFER_SIZE)
                    var writtenInResponse = 0L
                    RandomAccessFile(temp, "rw").use { raf ->
                        raf.seek(writeStart)
                        val stream = body.byteStream()
                        while (rt.stop.get() == StopReason.None) {
                            var n = stream.read(buffer)
                            if (n < 0) break
                            if (n == 0) continue
                            if (seg.end != Long.MAX_VALUE) {
                                val current = progress.get()
                                val remaining = (seg.end - seg.start + 1) - current
                                if (remaining <= 0) {
                                    n = 0
                                    break
                                }
                                if (n.toLong() > remaining) n = remaining.toInt()
                            }
                            if (n > 0) {
                                if (!limiter.acquire(n.toLong()) { rt.stop.get() != StopReason.None }) return null
                                raf.write(buffer, 0, n)
                                progress.addAndGet(n.toLong())
                                writtenInResponse += n
                            }
                        }
                    }
                    if (rt.stop.get() != StopReason.None) return null
                    if (seg.end == Long.MAX_VALUE) {
                        rt.done[index].set(true)
                        return null
                    }
                    if (seg.start + progress.get() > seg.end) {
                        rt.done[index].set(true)
                        return null
                    }
                    if (writtenInResponse == 0L) return "连接提前断开"
                    // 否则继续循环，从新的断点请求剩余区间
                }
            } catch (e: IOException) {
                if (rt.stop.get() != StopReason.None) return null
                return e.message ?: "网络错误"
            } finally {
                rt.calls.remove(call)
            }
        }
        return null
    }

    private fun updateTotalSize(id: String, total: Long) {
        if (total <= 0) return
        synchronized(lock) {
            val t = tasks[id] ?: return
            if (t.totalSize == null) {
                t.totalSize = total
                emitLocked()
            }
        }
    }

    private fun finishRun(id: String, rt: TaskRuntime, lastError: String?) {
        var completed: DownloadTask? = null
        synchronized(lock) {
            if (active[id] !== rt) return
            active.remove(id)
            speeds.remove(id)
            val task = tasks[id]
            if (task == null) {
                emitLocked()
                pumpLocked()
                return
            }
            task.segments = rt.snapshotSegments()
            task.downloaded = rt.total()
            val stop = rt.stop.get()
            if (stop == StopReason.Pause || stop == StopReason.Cancel || stop == StopReason.Remove || stop == StopReason.Restart) {
                if (stop == StopReason.Pause && task.state == TaskState.Downloading) {
                    task.state = TaskState.Paused
                } else if (stop == StopReason.Cancel && task.state == TaskState.Downloading) {
                    task.state = TaskState.Cancelled
                }
            } else if (rt.allComplete()) {
                val temp = tempFileFor(task)
                val dir = File(task.savePath).parentFile ?: File(settings.saveDir)
                val target = uniqueTarget(dir, task.fileName)
                if (temp.exists() && temp.renameTo(target)) {
                    task.fileName = target.name
                    task.savePath = target.absolutePath
                    task.state = TaskState.Completed
                    task.error = null
                    task.totalSize = task.totalSize ?: task.downloaded
                    if (task.totalSize != null && task.downloaded > task.totalSize!!) {
                        task.totalSize = task.downloaded
                    }
                    completed = task
                } else {
                    task.state = TaskState.Failed
                    task.error = "无法写入目标文件"
                }
            } else {
                task.state = TaskState.Failed
                task.error = lastError ?: "下载失败"
            }
            saveTasksLocked()
            emitLocked()
            pumpLocked()
        }
        completed?.let { notifyCompleted(it) }
    }

    private fun notifyCompleted(task: DownloadTask) {
        val snapshot = synchronized(lock) { settings.copy() }
        val strings = I18n.strings(appContext, snapshot.language)
        Notifications.notifyCompleted(appContext, task.fileName, strings, snapshot.soundOnComplete)
        if (snapshot.soundOnComplete) {
            scope.launch {
                runCatching {
                    val tone = ToneGenerator(AudioManager.STREAM_NOTIFICATION, 70)
                    tone.startTone(ToneGenerator.TONE_PROP_ACK, 220)
                    delay(400)
                    tone.release()
                }
            }
        }
    }

    private fun tempFileFor(task: DownloadTask): File {
        val target = File(task.savePath)
        val parent = target.parentFile
        val name = target.name
        val dot = name.lastIndexOf('.')
        val stem = if (dot > 0) name.substring(0, dot) else name
        return File(parent, "$stem.downloading")
    }

    private fun uniqueTarget(dir: File, name: String): File {
        val direct = File(dir, name)
        if (!direct.exists()) return direct
        val dot = name.lastIndexOf('.')
        val base = if (dot > 0) name.substring(0, dot) else name
        val ext = if (dot > 0) name.substring(dot) else ""
        var i = 1
        while (true) {
            val candidate = File(dir, "$base ($i)$ext")
            if (!candidate.exists()) return candidate
            i++
        }
    }

    // ===== 任务操作 =====

    fun pauseTask(id: String) {
        synchronized(lock) {
            val t = tasks[id] ?: return
            if (t.state != TaskState.Downloading && t.state != TaskState.Queued) return
            t.state = TaskState.Paused
            active[id]?.let { rt ->
                if (rt.stop.compareAndSet(StopReason.None, StopReason.Pause)) rt.cancelCalls()
            }
            saveTasksLocked()
            emitLocked()
            pumpLocked()
        }
    }

    fun resumeTask(id: String) {
        synchronized(lock) {
            val t = tasks[id] ?: return
            if (t.inTrash || t.state !in setOf(TaskState.Paused, TaskState.Failed, TaskState.Cancelled)) return
            t.state = TaskState.Queued
            t.error = null
            t.retryCount = 0
            active[id]?.let { rt ->
                if (rt.stop.compareAndSet(StopReason.None, StopReason.Restart)) rt.cancelCalls()
            }
            saveTasksLocked()
            emitLocked()
            pumpLocked()
        }
    }

    fun cancelTask(id: String) {
        synchronized(lock) {
            val t = tasks[id] ?: return
            if (t.state == TaskState.Completed || t.state == TaskState.Cancelled) return
            t.state = TaskState.Cancelled
            t.error = null
            active[id]?.let { rt ->
                if (rt.stop.compareAndSet(StopReason.None, StopReason.Cancel)) rt.cancelCalls()
            }
            saveTasksLocked()
            emitLocked()
            pumpLocked()
        }
    }

    fun startScheduledNow(id: String) {
        synchronized(lock) {
            val t = tasks[id] ?: return
            if (t.state != TaskState.Scheduled) return
            t.state = TaskState.Queued
            t.scheduledAt = null
            t.error = null
            saveTasksLocked()
            emitLocked()
            pumpLocked()
        }
    }

    fun moveToTrash(id: String) {
        synchronized(lock) {
            val t = tasks[id] ?: return
            if (t.inTrash) return
            if (!t.state.isTerminal) t.state = TaskState.Cancelled
            t.inTrash = true
            t.error = null
            active[id]?.let { rt ->
                if (rt.stop.compareAndSet(StopReason.None, StopReason.Cancel)) rt.cancelCalls()
            }
            saveTasksLocked()
            emitLocked()
            pumpLocked()
        }
    }

    fun restoreFromTrash(id: String) {
        synchronized(lock) {
            val t = tasks[id] ?: return
            t.inTrash = false
            saveTasksLocked()
            emitLocked()
            pumpLocked()
        }
    }

    fun removeTask(id: String) {
        synchronized(lock) {
            val t = tasks[id] ?: return
            active[id]?.let { rt ->
                if (rt.stop.compareAndSet(StopReason.None, StopReason.Remove)) rt.cancelCalls()
            }
            tasks.remove(id)
            speeds.remove(id)
            saveTasksLocked()
            emitLocked()
            pumpLocked()
        }
    }

    fun emptyTrash(): Int {
        synchronized(lock) {
            val ids = tasks.values.filter { it.inTrash }.map { it.id }
            for (id in ids) {
                active[id]?.let { rt ->
                    if (rt.stop.compareAndSet(StopReason.None, StopReason.Remove)) rt.cancelCalls()
                }
                tasks.remove(id)
                speeds.remove(id)
            }
            saveTasksLocked()
            emitLocked()
            pumpLocked()
            return ids.size
        }
    }

    fun batchPause(ids: Collection<String>): Int {
        var n = 0
        for (id in ids.toList()) {
            val state = synchronized(lock) { tasks[id]?.state }
            if (state == TaskState.Downloading || state == TaskState.Queued) {
                pauseTask(id)
                n++
            }
        }
        return n
    }

    fun batchResume(ids: Collection<String>): Int {
        var n = 0
        for (id in ids.toList()) {
            val ok = synchronized(lock) {
                val t = tasks[id]
                t != null && !t.inTrash && t.state in setOf(TaskState.Paused, TaskState.Failed, TaskState.Cancelled)
            }
            if (ok) {
                resumeTask(id)
                n++
            }
        }
        return n
    }

    fun batchTrash(ids: Collection<String>): Int {
        var n = 0
        for (id in ids.toList()) {
            val ok = synchronized(lock) { tasks[id]?.inTrash == false }
            if (ok) {
                moveToTrash(id)
                n++
            }
        }
        return n
    }

    companion object {
        const val SERVER_PORT = 16888
        const val DEFAULT_UA = "Downloader/0.1.10 (Android)"
        private const val BUFFER_SIZE = 32 * 1024

        @Volatile
        private var instance: DownloadEngine? = null

        fun init(context: Context): DownloadEngine {
            instance?.let { return it }
            synchronized(this) {
                instance?.let { return it }
                val created = DownloadEngine(context)
                instance = created
                return created
            }
        }

        fun get(): DownloadEngine = instance ?: error("DownloadEngine 尚未初始化")
    }
}

// ===== 工具函数 =====

internal fun parseIsoMillis(text: String?): Long? =
    text?.let { runCatching { Instant.parse(it).toEpochMilli() }.getOrNull() }

internal data class ContentRangeInfo(val start: Long?, val end: Long?, val total: Long?)

internal fun parseContentRange(header: String?): ContentRangeInfo? {
    if (header.isNullOrBlank()) return null
    val match = Regex("bytes\\s+(?:(\\d+)-(\\d+)|\\*)/(\\d+|\\*)", RegexOption.IGNORE_CASE).find(header)
        ?: return null
    val start = match.groupValues[1].toLongOrNull()
    val end = match.groupValues[2].toLongOrNull()
    val total = match.groupValues[3].toLongOrNull()
    return ContentRangeInfo(start, end, total)
}

internal fun parseContentDisposition(value: String?): String? {
    if (value.isNullOrBlank()) return null
    val star = Regex("filename\\*\\s*=\\s*([^']*)''([^;]+)", RegexOption.IGNORE_CASE).find(value)
    if (star != null) {
        val charset = star.groupValues[1].ifBlank { "UTF-8" }
        val encoded = star.groupValues[2].trim().trim('"')
        val decoded = runCatching { URLDecoder.decode(encoded, charset) }.getOrNull()
        if (!decoded.isNullOrBlank()) return sanitizeFileName(decoded)
    }
    val plain = Regex("filename\\s*=\\s*\"?([^\";]+)\"?", RegexOption.IGNORE_CASE).find(value)
    if (plain != null) return sanitizeFileName(plain.groupValues[1])
    return null
}
