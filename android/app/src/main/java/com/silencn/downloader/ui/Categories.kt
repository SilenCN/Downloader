//! 分类筛选与统计辅助。

package com.silencn.downloader.ui

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.List
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material.icons.rounded.PauseCircle
import androidx.compose.ui.graphics.vector.ImageVector
import com.silencn.downloader.data.DownloadTask
import com.silencn.downloader.data.TaskState
import com.silencn.downloader.i18n.Strings

enum class Category(val labelKey: String) {
    All("CatAll"),
    Downloading("CatDownloading"),
    Completed("CatCompleted"),
    Paused("CatPaused"),
    Failed("CatFailed"),
    Trash("CatTrash");

    val icon: ImageVector
        get() = when (this) {
            All -> Icons.AutoMirrored.Rounded.List
            Downloading -> Icons.Rounded.Download
            Completed -> Icons.Rounded.CheckCircle
            Paused -> Icons.Rounded.PauseCircle
            Failed -> Icons.Rounded.ErrorOutline
            Trash -> Icons.Rounded.DeleteOutline
        }

    fun matches(task: DownloadTask): Boolean = when (this) {
        All -> !task.inTrash
        Downloading -> !task.inTrash && task.state in setOf(
            TaskState.Downloading,
            TaskState.Queued,
            TaskState.Scheduled,
        )
        Completed -> !task.inTrash && task.state == TaskState.Completed
        Paused -> !task.inTrash && task.state == TaskState.Paused
        Failed -> !task.inTrash && (task.state == TaskState.Failed || task.state == TaskState.Cancelled)
        Trash -> task.inTrash
    }
}

data class TaskCounts(
    val total: Int,
    val active: Int,
    val completed: Int,
    val paused: Int,
    val failed: Int,
    val trash: Int,
) {
    fun of(category: Category): Int = when (category) {
        Category.All -> total
        Category.Downloading -> active
        Category.Completed -> completed
        Category.Paused -> paused
        Category.Failed -> failed
        Category.Trash -> trash
    }
}

fun countTasks(tasks: List<DownloadTask>): TaskCounts {
    val total = tasks.count { !it.inTrash }
    val active = tasks.count {
        !it.inTrash && it.state in setOf(TaskState.Downloading, TaskState.Queued, TaskState.Scheduled)
    }
    val completed = tasks.count { !it.inTrash && it.state == TaskState.Completed }
    val paused = tasks.count { !it.inTrash && it.state == TaskState.Paused }
    val failed = tasks.count {
        !it.inTrash && (it.state == TaskState.Failed || it.state == TaskState.Cancelled)
    }
    val trash = tasks.count { it.inTrash }
    return TaskCounts(total, active, completed, paused, failed, trash)
}

/** 当前分类的副标题（用于空态提示） */
fun categorySubtitle(category: Category, counts: TaskCounts, strings: Strings): String = when (category) {
    Category.All -> strings.t("SubAll", counts.total, counts.active, counts.completed)
    Category.Downloading -> strings.t("SubDownloading", counts.active)
    Category.Completed -> strings.t("SubCompleted", counts.completed)
    Category.Paused -> strings.t("SubPaused", counts.paused)
    Category.Failed -> strings.t("SubFailed", counts.failed)
    Category.Trash -> strings.t("SubTrash", counts.trash)
}
