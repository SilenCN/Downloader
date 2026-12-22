//! 主界面内容：搜索、批量操作、统计区、任务列表与空态。

package com.silencn.downloader.ui

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.Checkbox
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.silencn.downloader.data.TaskState
import com.silencn.downloader.data.TaskUi
import com.silencn.downloader.data.formatBytes
import com.silencn.downloader.i18n.Strings

@Composable
fun TaskHomeContent(
    modifier: Modifier,
    strings: Strings,
    category: Category,
    tasks: List<TaskUi>,
    visible: List<TaskUi>,
    counts: TaskCounts,
    totalSpeed: Long,
    query: String,
    onQueryChange: (String) -> Unit,
    selectedIds: Set<String>,
    onToggleSelect: (String) -> Unit,
    onToggleSelectAll: () -> Unit,
    onClearSelection: () -> Unit,
    onBatchPause: () -> Unit,
    onBatchResume: () -> Unit,
    onBatchTrash: () -> Unit,
    onEmptyTrash: () -> Unit,
    actions: TaskCardActions,
    onNewTask: () -> Unit,
) {
    LazyColumn(
        modifier = modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 116.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        item(key = "search") {
            SearchField(
                query = query,
                strings = strings,
                onQueryChange = onQueryChange,
            )
        }

        if (selectedIds.isNotEmpty()) {
            item(key = "batch") {
                BatchBar(
                    selectedCount = selectedIds.size,
                    strings = strings,
                    onClearSelection = onClearSelection,
                    onBatchPause = onBatchPause,
                    onBatchResume = onBatchResume,
                    onBatchTrash = onBatchTrash,
                )
            }
        }

        if (tasks.isNotEmpty()) {
            item(key = "stats") {
                StatsSection(tasks = tasks, counts = counts, totalSpeed = totalSpeed, strings = strings)
            }
        }

        if (visible.isEmpty()) {
            item(key = "empty") {
                EmptyState(
                    category = category,
                    query = query,
                    counts = counts,
                    strings = strings,
                    onNewTask = onNewTask,
                )
            }
        } else {
            if (category == Category.Trash) {
                item(key = "empty_trash") {
                    ToneButton(
                        text = strings.t("EmptyTrash"),
                        container = MaterialTheme.colorScheme.errorContainer,
                        content = MaterialTheme.colorScheme.onErrorContainer,
                        onClick = onEmptyTrash,
                        modifier = Modifier.fillMaxWidth(),
                        height = 46.dp,
                    )
                }
            } else {
                item(key = "select_all") {
                    val allSelected = visible.isNotEmpty() && visible.all { it.task.id in selectedIds }
                    Surface(
                        onClick = onToggleSelectAll,
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 44.dp),
                        color = MaterialTheme.colorScheme.surfaceContainerLow,
                        shape = RoundedCornerShape(16.dp),
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Checkbox(checked = allSelected, onCheckedChange = { onToggleSelectAll() })
                            Text(
                                text = strings.t("SelectAll", visible.size),
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.padding(start = 2.dp, end = 10.dp),
                            )
                        }
                    }
                }
            }

            items(visible, key = { it.task.id }) { item ->
                TaskCard(
                    item = item,
                    strings = strings,
                    selected = item.task.id in selectedIds,
                    actions = actions,
                    onToggleSelect = { onToggleSelect(item.task.id) },
                )
            }
        }
    }
}

@Composable
private fun SearchField(query: String, strings: Strings, onQueryChange: (String) -> Unit) {
    OutlinedTextField(
        value = query,
        onValueChange = onQueryChange,
        modifier = Modifier.fillMaxWidth(),
        placeholder = {
            Text(
                text = strings.t("SearchHint"),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        },
        leadingIcon = { Icon(Icons.Rounded.Search, contentDescription = null) },
        trailingIcon = {
            if (query.isNotEmpty()) {
                IconButton(onClick = { onQueryChange("") }) {
                    Icon(Icons.Rounded.Close, contentDescription = strings.t("ClearSearch"))
                }
            }
        },
        singleLine = true,
        shape = RoundedCornerShape(16.dp),
        textStyle = MaterialTheme.typography.bodyLarge,
    )
}

@Composable
private fun BatchBar(
    selectedCount: Int,
    strings: Strings,
    onClearSelection: () -> Unit,
    onBatchPause: () -> Unit,
    onBatchResume: () -> Unit,
    onBatchTrash: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalExtColors.current
    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(20.dp),
        color = cs.surfaceContainerLow,
    ) {
        Column(modifier = Modifier.padding(12.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = strings.t("SelectedCount", selectedCount),
                    style = MaterialTheme.typography.labelLarge,
                    color = cs.primary,
                    modifier = Modifier.weight(1f),
                )
                OutlineToneButton(
                    text = strings.t("CancelSelection"),
                    onClick = onClearSelection,
                    height = 40.dp,
                )
            }
            Spacer(Modifier.height(8.dp))
            Row(
                modifier = Modifier.horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                ToneButton(
                    text = strings.t("BtnPause"),
                    container = ext.warningContainer,
                    content = ext.onWarningContainer,
                    onClick = onBatchPause,
                )
                ToneButton(
                    text = strings.t("BtnResume"),
                    container = ext.successContainer,
                    content = ext.onSuccessContainer,
                    onClick = onBatchResume,
                )
                ToneButton(
                    text = strings.t("BatchTrash"),
                    container = cs.errorContainer,
                    content = cs.onErrorContainer,
                    onClick = onBatchTrash,
                )
            }
        }
    }
}

@Composable
private fun StatsSection(tasks: List<TaskUi>, counts: TaskCounts, totalSpeed: Long, strings: Strings) {
    val cs = MaterialTheme.colorScheme
    val ext = LocalExtColors.current
    val downloading = tasks.count { !it.task.inTrash && it.task.state == TaskState.Downloading }
    val downloadedBytes = tasks.sumOf { it.task.downloaded }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SpeedCard(
            speedBps = totalSpeed,
            downloading = downloading,
            total = counts.total,
            strings = strings,
        )
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            StatTile(
                label = strings.t("StatInProgress"),
                value = counts.active.toString(),
                container = cs.secondaryContainer,
                content = cs.onSecondaryContainer,
                modifier = Modifier.weight(1f),
            )
            StatTile(
                label = strings.t("StatCompleted"),
                value = counts.completed.toString(),
                container = cs.tertiaryContainer,
                content = cs.onTertiaryContainer,
                modifier = Modifier.weight(1f),
            )
            StatTile(
                label = strings.t("StatDownloaded"),
                value = formatBytes(downloadedBytes),
                container = cs.primaryContainer,
                content = cs.onPrimaryContainer,
                modifier = Modifier.weight(1f),
            )
        }
    }
}

@Composable
private fun EmptyState(
    category: Category,
    query: String,
    counts: TaskCounts,
    strings: Strings,
    onNewTask: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val hasSearch = query.isNotEmpty()
    val isTrash = category == Category.Trash
    val (icon, title, hint, showCta) = when {
        isTrash && counts.trash == 0 -> Quad(
            Icons.Rounded.DeleteOutline,
            strings.t("EmptyTrashTitle"),
            strings.t("EmptyTrashHint"),
            false,
        )
        hasSearch -> Quad(
            Icons.Rounded.Search,
            strings.t("EmptySearchTitle"),
            strings.t("EmptySearchHint"),
            false,
        )
        category == Category.All -> Quad(
            Icons.Rounded.Download,
            strings.t("EmptyTitle"),
            strings.t("EmptyHint"),
            true,
        )
        else -> Quad(
            category.icon,
            strings.t(category.labelKey),
            categorySubtitle(category, counts, strings),
            false,
        )
    }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = 30.dp, start = 12.dp, end = 12.dp, bottom = 20.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        EmptyGlyph(icon)
        Spacer(Modifier.height(14.dp))
        Text(
            text = title,
            fontSize = 20.sp,
            fontWeight = FontWeight.Bold,
            color = cs.onSurface,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(6.dp))
        Text(
            text = hint,
            style = MaterialTheme.typography.bodyMedium,
            color = cs.onSurfaceVariant,
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(horizontal = 16.dp),
        )
        if (showCta) {
            Spacer(Modifier.height(18.dp))
            ToneButton(
                text = strings.t("NewFirstTask"),
                container = cs.primary,
                content = cs.onPrimary,
                onClick = onNewTask,
                height = 52.dp,
                modifier = Modifier.padding(horizontal = 8.dp),
            )
        }
    }
}

private data class Quad<A, B, C, D>(val first: A, val second: B, val third: C, val fourth: D)
