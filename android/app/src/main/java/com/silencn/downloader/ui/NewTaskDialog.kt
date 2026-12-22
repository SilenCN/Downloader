//! 新建下载任务弹窗：链接、文件名、连接数与定时下载。

package com.silencn.downloader.ui

import android.app.DatePickerDialog
import android.app.TimePickerDialog
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.silencn.downloader.data.DownloadTask
import com.silencn.downloader.data.StorageAccess
import com.silencn.downloader.data.formatDateOnly
import com.silencn.downloader.data.formatTimeOnly
import com.silencn.downloader.i18n.Strings
import kotlinx.coroutines.launch
import java.time.Instant
import java.util.Calendar

@Composable
fun NewTaskDialog(
    initialUrl: String,
    strings: Strings,
    onDismiss: () -> Unit,
    onConfirm: suspend (
        url: String,
        fileName: String?,
        connections: Int?,
        scheduledAtMillis: Long?,
        saveDir: String?,
    ) -> Result<DownloadTask>,
    onCreated: (scheduled: Boolean) -> Unit,
) {
    var url by rememberSaveable { mutableStateOf(initialUrl) }
    var fileName by rememberSaveable { mutableStateOf("") }
    var connections by rememberSaveable { mutableStateOf("") }
    var saveDir by rememberSaveable { mutableStateOf("") }
    var scheduleEnabled by rememberSaveable { mutableStateOf(false) }
    var scheduleMillis by rememberSaveable { mutableLongStateOf(0L) }
    var error by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }

    val cs = MaterialTheme.colorScheme
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val maxHeight = (LocalConfiguration.current.screenHeightDp.dp - 56.dp).coerceAtLeast(240.dp)
    val pickFolder = rememberFolderPicker { picked ->
        if (picked == null) {
            error = strings.t("ErrSaveDir")
        } else {
            saveDir = picked
            error = null
        }
    }

    fun showDatePicker() {
        val base = if (scheduleMillis > 0) scheduleMillis else System.currentTimeMillis() + 5 * 60 * 1000L
        val cal = Calendar.getInstance().apply { timeInMillis = base }
        DatePickerDialog(
            context,
            { _, year, month, day ->
                val updated = Calendar.getInstance().apply {
                    timeInMillis = if (scheduleMillis > 0) scheduleMillis else base
                    set(Calendar.YEAR, year)
                    set(Calendar.MONTH, month)
                    set(Calendar.DAY_OF_MONTH, day)
                    set(Calendar.SECOND, 0)
                    set(Calendar.MILLISECOND, 0)
                }
                scheduleMillis = updated.timeInMillis
                error = null
            },
            cal.get(Calendar.YEAR),
            cal.get(Calendar.MONTH),
            cal.get(Calendar.DAY_OF_MONTH),
        ).show()
    }

    fun showTimePicker() {
        val base = if (scheduleMillis > 0) scheduleMillis else System.currentTimeMillis() + 5 * 60 * 1000L
        val cal = Calendar.getInstance().apply { timeInMillis = base }
        TimePickerDialog(
            context,
            { _, hour, minute ->
                val updated = Calendar.getInstance().apply {
                    timeInMillis = if (scheduleMillis > 0) scheduleMillis else base
                    set(Calendar.HOUR_OF_DAY, hour)
                    set(Calendar.MINUTE, minute)
                    set(Calendar.SECOND, 0)
                    set(Calendar.MILLISECOND, 0)
                }
                scheduleMillis = updated.timeInMillis
                error = null
            },
            cal.get(Calendar.HOUR_OF_DAY),
            cal.get(Calendar.MINUTE),
            true,
        ).show()
    }

    fun submit() {
        val trimmed = url.trim()
        if (trimmed.isEmpty()) {
            error = strings.t("ErrEmptyUrl")
            return
        }
        if (!trimmed.startsWith("http://") && !trimmed.startsWith("https://")) {
            error = strings.t("ErrUrlScheme")
            return
        }
        val connText = connections.trim()
        val connValue = if (connText.isEmpty()) null else connText.toIntOrNull()
        if (connText.isNotEmpty() && (connValue == null || connValue !in 1..32)) {
            error = strings.t("ErrConnNum")
            return
        }
        val taskDir = saveDir.trim().ifEmpty { null }
        if (taskDir != null && !StorageAccess.ensureWritable(context, taskDir)) {
            error = strings.t("ErrSaveDir")
            return
        }
        var scheduledAt: Long? = null
        if (scheduleEnabled) {
            if (scheduleMillis <= 0L) {
                error = strings.t("ErrScheduleFill")
                return
            }
            if (scheduleMillis <= System.currentTimeMillis()) {
                error = strings.t("ErrSchedulePast")
                return
            }
            scheduledAt = scheduleMillis
        }
        error = null
        busy = true
        scope.launch {
            val result = onConfirm(
                trimmed,
                fileName.trim().ifBlank { null },
                connValue,
                scheduledAt,
                taskDir,
            )
            busy = false
            if (result.isSuccess) {
                onCreated(scheduledAt != null)
            } else {
                error = result.exceptionOrNull()?.message ?: strings.t("StatusOpFailed", "")
            }
        }
    }

    Dialog(
        onDismissRequest = { if (!busy) onDismiss() },
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 18.dp),
            contentAlignment = Alignment.Center,
        ) {
            Surface(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = maxHeight),
                shape = RoundedCornerShape(28.dp),
                color = cs.surfaceContainerHigh,
            ) {
                Column(modifier = Modifier.padding(20.dp)) {
                    // 标题栏
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(
                            modifier = Modifier
                                .size(44.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Surface(shape = RoundedCornerShape(14.dp), color = cs.primaryContainer) {
                                Box(Modifier.size(44.dp), contentAlignment = Alignment.Center) {
                                    Icon(
                                        Icons.Rounded.Download,
                                        contentDescription = null,
                                        tint = cs.onPrimaryContainer,
                                        modifier = Modifier.size(24.dp),
                                    )
                                }
                            }
                        }
                        Spacer(Modifier.width(12.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = strings.t("DialogNewTitle"),
                                style = MaterialTheme.typography.titleLarge,
                                color = cs.onSurface,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                text = strings.t("DialogNewSubtitle"),
                                style = MaterialTheme.typography.bodySmall,
                                color = cs.onSurfaceVariant,
                            )
                        }
                        IconButton(onClick = { if (!busy) onDismiss() }) {
                            Icon(Icons.Rounded.Close, contentDescription = strings.t("Close"))
                        }
                    }
                    Spacer(Modifier.height(12.dp))

                    Column(
                        modifier = Modifier
                            .weight(1f, fill = false)
                            .verticalScroll(rememberScrollState()),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        OutlinedTextField(
                            value = url,
                            onValueChange = { url = it; error = null },
                            label = { Text(strings.t("LabelUrl")) },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.fillMaxWidth(),
                            enabled = !busy,
                        )
                        OutlinedTextField(
                            value = fileName,
                            onValueChange = { fileName = it },
                            label = { Text(strings.t("LabelFileName")) },
                            placeholder = { Text(strings.t("HintFileName"), maxLines = 1, overflow = TextOverflow.Ellipsis) },
                            singleLine = true,
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.fillMaxWidth(),
                            enabled = !busy,
                        )
                        OutlinedTextField(
                            value = connections,
                            onValueChange = { connections = it.filter { ch -> ch.isDigit() }.take(2); error = null },
                            label = { Text(strings.t("LabelConnections")) },
                            placeholder = { Text(strings.t("HintConnections")) },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.fillMaxWidth(),
                            enabled = !busy,
                        )
                        OutlinedTextField(
                            value = saveDir,
                            onValueChange = { saveDir = it; error = null },
                            label = { Text(strings.t("FieldSaveDir")) },
                            placeholder = {
                                Text(
                                    strings.t("HintTaskSaveDir"),
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            },
                            singleLine = true,
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.fillMaxWidth(),
                            enabled = !busy,
                            trailingIcon = {
                                IconButton(onClick = { if (!busy) pickFolder() }) {
                                    Icon(
                                        Icons.Rounded.FolderOpen,
                                        contentDescription = strings.t("FieldSaveDir"),
                                    )
                                }
                            },
                        )

                        Surface(
                            color = cs.surfaceContainer,
                            shape = RoundedCornerShape(16.dp),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 14.dp, vertical = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = strings.t("ScheduleEnabled"),
                                        style = MaterialTheme.typography.bodyLarge,
                                        color = cs.onSurface,
                                    )
                                    Text(
                                        text = strings.t("ScheduleHint"),
                                        style = MaterialTheme.typography.bodySmall,
                                        color = cs.onSurfaceVariant,
                                    )
                                }
                                Switch(
                                    checked = scheduleEnabled,
                                    enabled = !busy,
                                    onCheckedChange = { checked ->
                                        scheduleEnabled = checked
                                        if (checked && scheduleMillis <= 0L) {
                                            scheduleMillis = System.currentTimeMillis() + 5 * 60 * 1000L
                                        }
                                        error = null
                                    },
                                )
                            }
                        }

                        if (scheduleEnabled && scheduleMillis > 0L) {
                            val iso = Instant.ofEpochMilli(scheduleMillis).toString()
                            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                PickerField(
                                    label = strings.t("LabelDate"),
                                    value = formatDateOnly(iso),
                                    onClick = { if (!busy) showDatePicker() },
                                    modifier = Modifier.weight(1f),
                                )
                                PickerField(
                                    label = strings.t("LabelTime"),
                                    value = formatTimeOnly(iso),
                                    onClick = { if (!busy) showTimePicker() },
                                    modifier = Modifier.weight(1f),
                                )
                            }
                        }

                        if (!error.isNullOrBlank()) {
                            Text(
                                text = error.orEmpty(),
                                style = MaterialTheme.typography.bodySmall,
                                color = cs.error,
                            )
                        }
                    }

                    Spacer(Modifier.height(12.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        OutlinedButton(
                            onClick = onDismiss,
                            enabled = !busy,
                            shape = RoundedCornerShape(14.dp),
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp),
                            modifier = Modifier
                                .weight(1f)
                                .heightIn(min = 48.dp),
                        ) {
                            Text(strings.t("Cancel"), maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                        Button(
                            onClick = { submit() },
                            enabled = !busy,
                            shape = RoundedCornerShape(14.dp),
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp),
                            modifier = Modifier
                                .weight(1f)
                                .heightIn(min = 48.dp),
                        ) {
                            if (busy) {
                                CircularProgressIndicator(
                                    modifier = Modifier.size(18.dp),
                                    strokeWidth = 2.dp,
                                    color = cs.onPrimary,
                                )
                            } else {
                                Text(
                                    strings.t("StartDownload"),
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun PickerField(
    label: String,
    value: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    Surface(
        onClick = onClick,
        modifier = modifier.heightIn(min = 56.dp),
        shape = RoundedCornerShape(14.dp),
        color = Color.Transparent,
        border = BorderStroke(1.dp, cs.outlineVariant),
    ) {
        Column(modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp)) {
            Text(label, style = MaterialTheme.typography.labelSmall, color = cs.onSurfaceVariant)
            Text(
                text = value,
                style = MaterialTheme.typography.bodyLarge,
                color = cs.onSurface,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}
