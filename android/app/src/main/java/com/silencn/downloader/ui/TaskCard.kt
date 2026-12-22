//! 任务卡片：文件图标、状态徽章、进度条、元信息与操作按钮。

package com.silencn.downloader.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material3.Checkbox
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.silencn.downloader.data.TaskState
import com.silencn.downloader.data.TaskUi
import com.silencn.downloader.data.formatBytes
import com.silencn.downloader.data.formatDateTime
import com.silencn.downloader.data.formatSpeed
import com.silencn.downloader.i18n.Strings

data class TaskCardActions(
    val onPause: (String) -> Unit,
    val onResume: (String) -> Unit,
    val onCancel: (String) -> Unit,
    val onTrash: (String) -> Unit,
    val onRestore: (String) -> Unit,
    val onDelete: (String) -> Unit,
    val onStartNow: (String) -> Unit,
    val onOpenFolder: (String) -> Unit,
)

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun TaskCard(
    item: TaskUi,
    strings: Strings,
    selected: Boolean,
    actions: TaskCardActions,
    onToggleSelect: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val task = item.task
    val cs = MaterialTheme.colorScheme
    val ext = LocalExtColors.current
    val cardBg = if (ext.dark) cs.surfaceContainer else cs.surfaceContainerLowest
    val fill = if (selected) lerp(cardBg, cs.primaryContainer, 0.6f) else cardBg
    val shape = RoundedCornerShape(24.dp)
    val accent = stateAccent(task.state)

    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = shape,
        color = fill,
        border = if (selected) BorderStroke(2.dp, cs.primary) else null,
        shadowElevation = 1.dp,
    ) {
        Column(modifier = Modifier.fillMaxWidth().padding(14.dp)) {
            // 头部：选择框 + 文件图标 + 文件名/来源 + 删除
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (!task.inTrash) {
                    Checkbox(
                        checked = selected,
                        onCheckedChange = { onToggleSelect() },
                    )
                }
                FileIconTile(fileName = task.fileName, size = 44.dp)
                Spacer(Modifier.width(8.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = task.fileName,
                        fontSize = 15.5.sp,
                        fontWeight = FontWeight.Bold,
                        color = cs.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Spacer(Modifier.height(2.dp))
                    Text(
                        text = task.url,
                        style = MaterialTheme.typography.bodySmall,
                        color = cs.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                if (!task.inTrash) {
                    IconButton(
                        onClick = { actions.onTrash(task.id) },
                        modifier = Modifier.size(44.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.DeleteOutline,
                            contentDescription = strings.t("TrashTip"),
                            tint = cs.onSurfaceVariant,
                            modifier = Modifier.size(22.dp),
                        )
                    }
                }
            }

            Spacer(Modifier.height(8.dp))

            // 状态徽章 + 实时速度
            Row(verticalAlignment = Alignment.CenterVertically) {
                val (badgeBg, badgeFg) = stateContainerColors(task.state)
                StatusBadge(
                    text = strings.t(task.state.labelKey),
                    container = badgeBg,
                    content = badgeFg,
                )
                Spacer(Modifier.weight(1f))
                if (task.state == TaskState.Downloading && item.speedBps > 0) {
                    Text(
                        text = formatSpeed(item.speedBps),
                        style = MaterialTheme.typography.labelLarge,
                        color = cs.primary,
                        maxLines = 1,
                    )
                }
            }

            Spacer(Modifier.height(10.dp))

            // 进度条
            val unknownSize = task.totalSize == null || (task.totalSize ?: 0) <= 0
            val barModifier = Modifier
                .fillMaxWidth()
                .height(6.dp)
                .clip(RoundedCornerShape(3.dp))
            if (task.state == TaskState.Downloading && unknownSize) {
                LinearProgressIndicator(
                    modifier = barModifier,
                    color = accent,
                    trackColor = cs.secondaryContainer,
                )
            } else {
                LinearProgressIndicator(
                    progress = { task.progress },
                    modifier = barModifier,
                    color = accent,
                    trackColor = cs.secondaryContainer,
                )
            }

            // 元信息
            val meta = buildMeta(task, strings, item.speedBps)
            if (meta.isNotEmpty()) {
                Spacer(Modifier.height(8.dp))
                Text(
                    text = meta,
                    style = MaterialTheme.typography.bodySmall,
                    color = cs.onSurfaceVariant,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if ((task.state == TaskState.Failed || task.state == TaskState.Cancelled) && !task.error.isNullOrBlank()) {
                Spacer(Modifier.height(4.dp))
                Text(
                    text = task.error.orEmpty(),
                    style = MaterialTheme.typography.bodySmall,
                    color = cs.error,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            Spacer(Modifier.height(10.dp))

            // 操作按钮（44dp 触控高度，自动换行）
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                val extColors = ext
                if (task.inTrash) {
                    ToneButton(
                        text = strings.t("BtnRestore"),
                        container = extColors.successContainer,
                        content = extColors.onSuccessContainer,
                        onClick = { actions.onRestore(task.id) },
                    )
                    ToneButton(
                        text = strings.t("BtnDeletePermanent"),
                        container = cs.errorContainer,
                        content = cs.onErrorContainer,
                        onClick = { actions.onDelete(task.id) },
                    )
                } else {
                    when (task.state) {
                        TaskState.Downloading, TaskState.Queued -> {
                            ToneButton(
                                text = strings.t("BtnPause"),
                                container = extColors.warningContainer,
                                content = extColors.onWarningContainer,
                                onClick = { actions.onPause(task.id) },
                            )
                            ToneButton(
                                text = strings.t("BtnCancel"),
                                container = cs.errorContainer,
                                content = cs.onErrorContainer,
                                onClick = { actions.onCancel(task.id) },
                            )
                        }
                        TaskState.Paused -> {
                            ToneButton(
                                text = strings.t("BtnResume"),
                                container = extColors.successContainer,
                                content = extColors.onSuccessContainer,
                                onClick = { actions.onResume(task.id) },
                            )
                            ToneButton(
                                text = strings.t("BtnCancel"),
                                container = cs.errorContainer,
                                content = cs.onErrorContainer,
                                onClick = { actions.onCancel(task.id) },
                            )
                        }
                        TaskState.Failed, TaskState.Cancelled -> {
                            ToneButton(
                                text = strings.t("BtnResumeBreakpoint"),
                                container = extColors.successContainer,
                                content = extColors.onSuccessContainer,
                                onClick = { actions.onResume(task.id) },
                            )
                        }
                        TaskState.Scheduled -> {
                            ToneButton(
                                text = strings.t("BtnStartNow"),
                                container = cs.primaryContainer,
                                content = cs.onPrimaryContainer,
                                onClick = { actions.onStartNow(task.id) },
                            )
                            ToneButton(
                                text = strings.t("BtnCancel"),
                                container = cs.errorContainer,
                                content = cs.onErrorContainer,
                                onClick = { actions.onCancel(task.id) },
                            )
                        }
                        TaskState.Completed -> {
                            ToneButton(
                                text = strings.t("BtnOpenFolder"),
                                container = cs.secondaryContainer,
                                content = cs.onSecondaryContainer,
                                onClick = { actions.onOpenFolder(task.id) },
                            )
                        }
                    }
                }
            }
        }
    }
}

private fun buildMeta(task: com.silencn.downloader.data.DownloadTask, strings: Strings, speedBps: Long): String {
    val parts = mutableListOf<String>()
    val total = task.totalSize
    when (task.state) {
        TaskState.Downloading, TaskState.Queued, TaskState.Paused -> {
            parts += if (total != null && total > 0) {
                "${formatBytes(task.downloaded)} / ${formatBytes(total)}"
            } else {
                formatBytes(task.downloaded)
            }
            if (task.state == TaskState.Downloading && total != null && total > 0) {
                parts += strings.t("Remaining", formatBytes(task.remainingBytes))
            }
            if (task.state == TaskState.Paused) {
                parts += strings.t("ConnectionsN", task.connections)
            }
            if (task.state == TaskState.Queued && task.connections > 0) {
                parts += strings.t("ConnectionsN", task.connections)
            }
            if (speedBps > 0 && task.state == TaskState.Downloading) {
                parts += formatSpeed(speedBps)
            }
        }
        TaskState.Scheduled -> {
            parts += strings.t("ScheduledAt", formatDateTime(task.scheduledAt))
        }
        TaskState.Completed -> {
            if (total != null && total > 0) parts += formatBytes(total)
        }
        TaskState.Failed, TaskState.Cancelled -> {
            if (task.retryCount > 0) parts += strings.t("RetryN", task.retryCount)
        }
    }
    return parts.joinToString(" · ")
}
