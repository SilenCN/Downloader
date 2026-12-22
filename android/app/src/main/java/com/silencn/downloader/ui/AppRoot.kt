//! 应用根组件：主题、多语言、状态收集、抽屉与弹窗编排。

package com.silencn.downloader.ui

import android.Manifest
import android.app.Activity
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.rememberDrawerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.silencn.downloader.BuildConfig
import com.silencn.downloader.data.DownloadEngine
import com.silencn.downloader.data.DownloadTask
import com.silencn.downloader.i18n.I18n
import kotlinx.coroutines.launch
import java.util.Locale

@Composable
fun DownloaderRoot(
    sharedUrl: String?,
    onSharedUrlConsumed: () -> Unit,
) {
    val context = LocalContext.current
    val engine = remember { DownloadEngine.get() }
    val state by engine.state.collectAsStateWithLifecycle()
    val settings = state.settings

    val configuration = LocalConfiguration.current
    val systemLocale = remember(configuration) { Locale.getDefault() }
    val strings = remember(settings.language, systemLocale) {
        I18n.strings(context, settings.language, systemLocale)
    }

    // Android 13+ 通知权限（下载进度 / 完成通知）
    val permissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { }
    LaunchedEffect(Unit) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val granted = ContextCompat.checkSelfPermission(
                context,
                Manifest.permission.POST_NOTIFICATIONS,
            ) == PackageManager.PERMISSION_GRANTED
            if (!granted) permissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }

    DownloaderTheme(settings.darkTheme) {
        CompositionLocalProvider(LocalStrings provides strings) {
            val view = LocalView.current
            val activity = context as? Activity
            SideEffect {
                activity?.window?.let { window ->
                    WindowCompat.getInsetsController(window, view).apply {
                        isAppearanceLightStatusBars = !settings.darkTheme
                        isAppearanceLightNavigationBars = !settings.darkTheme
                    }
                }
            }

            var categoryName by rememberSaveable { mutableStateOf(Category.All.name) }
            val category = remember(categoryName) {
                runCatching { Category.valueOf(categoryName) }.getOrDefault(Category.All)
            }
            var search by rememberSaveable { mutableStateOf("") }
            var selected by remember { mutableStateOf(setOf<String>()) }
            var showNewTask by rememberSaveable { mutableStateOf(false) }
            var newTaskSession by remember { mutableIntStateOf(0) }
            var initialUrl by remember { mutableStateOf("") }
            var showSettings by rememberSaveable { mutableStateOf(false) }
            var settingsSession by remember { mutableIntStateOf(0) }
            var snackbarMsg by remember { mutableStateOf<String?>(null) }
            val drawerState = rememberDrawerState(DrawerValue.Closed)
            val scope = rememberCoroutineScope()
            val snackbarHostState = remember { SnackbarHostState() }

            LaunchedEffect(sharedUrl) {
                if (!sharedUrl.isNullOrBlank()) {
                    initialUrl = Regex("https?://\\S+").find(sharedUrl)?.value ?: sharedUrl.trim()
                    newTaskSession++
                    showNewTask = true
                    onSharedUrlConsumed()
                }
            }

            LaunchedEffect(snackbarMsg) {
                val message = snackbarMsg ?: return@LaunchedEffect
                snackbarHostState.showSnackbar(message)
                snackbarMsg = null
            }

            val tasks = state.tasks
            val counts = countTasks(tasks.map { it.task })
            val query = search.trim()
            val visible = tasks.filter { item ->
                category.matches(item.task) &&
                    (query.isEmpty() ||
                        item.task.fileName.contains(query, ignoreCase = true) ||
                        item.task.url.contains(query, ignoreCase = true))
            }
            val selectedIds = selected.filter { id ->
                tasks.any { it.task.id == id && !it.task.inTrash }
            }.toSet()

            val actions = TaskCardActions(
                onPause = { id ->
                    engine.pauseTask(id)
                    snackbarMsg = strings.t("StatusPaused")
                },
                onResume = { id ->
                    engine.resumeTask(id)
                    snackbarMsg = strings.t("StatusResumed")
                },
                onCancel = { id ->
                    engine.cancelTask(id)
                    snackbarMsg = strings.t("StatusCancelled")
                },
                onTrash = { id ->
                    engine.moveToTrash(id)
                    selected = selected - id
                    snackbarMsg = strings.t("StatusTrashed")
                },
                onRestore = { id ->
                    engine.restoreFromTrash(id)
                    snackbarMsg = strings.t("StatusRestored")
                },
                onDelete = { id ->
                    engine.removeTask(id)
                    selected = selected - id
                    snackbarMsg = strings.t("StatusDeleted")
                },
                onStartNow = { id ->
                    engine.startScheduledNow(id)
                    snackbarMsg = strings.t("StatusResumed")
                },
                onOpenFolder = { id ->
                    val task = tasks.firstOrNull { it.task.id == id }?.task
                    snackbarMsg = strings.t("StatusSavedAt", task?.savePath ?: settings.saveDir)
                },
            )

            if (showSettings) {
                key(settingsSession) {
                    SettingsScreen(
                        settings = settings,
                        defaults = remember(settings.saveDir) { engine.defaultSettings() },
                        strings = strings,
                        onBack = { showSettings = false },
                        onSave = { updated ->
                            engine.updateSettings(updated)
                            showSettings = false
                            val newStrings = I18n.strings(context, updated.language, systemLocale)
                            snackbarMsg = newStrings.t("StatusSettingsSaved")
                        },
                    )
                }
            } else {
                ModalNavigationDrawer(
                    drawerState = drawerState,
                    gesturesEnabled = !showNewTask && !showSettings,
                    drawerContent = {
                        DrawerContent(
                            category = category,
                            tasks = tasks,
                            counts = counts,
                            totalSpeed = state.totalSpeedBps,
                            strings = strings,
                            version = BuildConfig.VERSION_NAME,
                            onSelect = { selectedCategory ->
                                categoryName = selectedCategory.name
                                selected = emptySet()
                                scope.launch { drawerState.close() }
                            },
                        )
                    },
                ) {
                    Scaffold(
                        modifier = Modifier.fillMaxSize(),
                        containerColor = MaterialTheme.colorScheme.background,
                        snackbarHost = { SnackbarHost(snackbarHostState) },
                        topBar = {
                            DownloaderTopBar(
                                title = strings.t(category.labelKey),
                                dark = settings.darkTheme,
                                strings = strings,
                                onMenu = { scope.launch { drawerState.open() } },
                                onToggleTheme = {
                                    engine.updateSettings(settings.copy(darkTheme = !settings.darkTheme))
                                },
                                onSettings = {
                                    settingsSession++
                                    showSettings = true
                                },
                            )
                        },
                        floatingActionButton = {
                            val emptyHome = category == Category.All && tasks.isEmpty() && search.isBlank()
                            if (selectedIds.isEmpty() && !showNewTask && !showSettings && !emptyHome) {
                                FloatingActionButton(
                                    onClick = {
                                        initialUrl = ""
                                        newTaskSession++
                                        showNewTask = true
                                    },
                                    containerColor = MaterialTheme.colorScheme.primaryContainer,
                                    contentColor = MaterialTheme.colorScheme.onPrimaryContainer,
                                    shape = RoundedCornerShape(20.dp),
                                ) {
                                    Icon(
                                        Icons.Rounded.Add,
                                        contentDescription = strings.t("NewTask"),
                                        modifier = Modifier.size(28.dp),
                                    )
                                }
                            }
                        },
                    ) { padding ->
                        TaskHomeContent(
                            modifier = Modifier.padding(padding),
                            strings = strings,
                            category = category,
                            tasks = tasks,
                            visible = visible,
                            counts = counts,
                            query = search,
                            onQueryChange = { search = it },
                            selectedIds = selectedIds,
                            onToggleSelect = { id ->
                                selected = if (id in selected) selected - id else selected + id
                            },
                            onToggleSelectAll = {
                                val selectable = visible.filter { !it.task.inTrash }.map { it.task.id }.toSet()
                                val allSelected = selectable.isNotEmpty() && selectable.all { it in selectedIds }
                                selected = if (allSelected) selected - selectable else selected + selectable
                            },
                            onClearSelection = { selected = emptySet() },
                            onBatchPause = {
                                val ids = selectedIds.toList()
                                engine.batchPause(ids)
                                snackbarMsg = strings.t("StatusBatchPause", ids.size)
                            },
                            onBatchResume = {
                                val ids = selectedIds.toList()
                                engine.batchResume(ids)
                                snackbarMsg = strings.t("StatusBatchResume", ids.size)
                            },
                            onBatchTrash = {
                                val ids = selectedIds.toList()
                                engine.batchTrash(ids)
                                selected = emptySet()
                                snackbarMsg = strings.t("StatusBatchTrash", ids.size)
                            },
                            onEmptyTrash = {
                                val cleared = engine.emptyTrash()
                                selected = emptySet()
                                snackbarMsg = strings.t("StatusTrashCleared", cleared)
                            },
                            actions = actions,
                            onNewTask = {
                                initialUrl = ""
                                newTaskSession++
                                showNewTask = true
                            },
                        )
                    }
                }

            }

            if (showNewTask) {
                key(newTaskSession) {
                    NewTaskDialog(
                        initialUrl = initialUrl,
                        strings = strings,
                        onDismiss = { showNewTask = false },
                        onConfirm = { url, fileName, conns, scheduledAt, saveDir ->
                            engine.addTask(url, fileName, conns, scheduledAt, saveDir)
                        },
                        onCreated = { scheduled ->
                            showNewTask = false
                            snackbarMsg = strings.t(if (scheduled) "StatusScheduledCreated" else "StatusTaskCreated")
                        },
                    )
                }
            }

        }
    }
}
