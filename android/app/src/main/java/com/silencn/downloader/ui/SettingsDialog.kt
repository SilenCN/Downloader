//! 设置弹窗：下载、重试、网络与语言设置，保存后立即生效。

package com.silencn.downloader.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExposedDropdownMenuBox
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MenuAnchorType
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.silencn.downloader.data.AppSettings
import com.silencn.downloader.data.StorageAccess
import com.silencn.downloader.i18n.I18n
import com.silencn.downloader.i18n.Strings

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsDialog(
    settings: AppSettings,
    defaults: AppSettings,
    strings: Strings,
    onDismiss: () -> Unit,
    onSave: (AppSettings) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val context = LocalContext.current
    var saveDir by rememberSaveable { mutableStateOf(settings.saveDir) }
    var connections by rememberSaveable { mutableStateOf(settings.connections.toString()) }
    var maxTasks by rememberSaveable { mutableStateOf(settings.maxConcurrentTasks.toString()) }
    var speedKb by rememberSaveable { mutableStateOf((settings.speedLimitBps / 1024).toString()) }
    var maxRetries by rememberSaveable { mutableStateOf(settings.maxRetries.toString()) }
    var retryDelay by rememberSaveable { mutableStateOf(settings.retryDelaySecs.toString()) }
    var soundOnComplete by rememberSaveable { mutableStateOf(settings.soundOnComplete) }
    var proxy by rememberSaveable { mutableStateOf(settings.proxy) }
    var userAgent by rememberSaveable { mutableStateOf(settings.userAgent) }
    var referer by rememberSaveable { mutableStateOf(settings.referer) }
    var followSystem by rememberSaveable { mutableStateOf(settings.language.isBlank()) }
    var langCode by rememberSaveable {
        mutableStateOf(
            if (settings.language.isBlank()) "zh-Hans" else I18n.fromCode(settings.language) ?: "zh-Hans",
        )
    }
    var error by remember { mutableStateOf<String?>(null) }
    var langExpanded by remember { mutableStateOf(false) }
    val pickFolder = rememberFolderPicker { picked ->
        if (picked == null) {
            error = strings.t("ErrSaveDir")
        } else {
            saveDir = picked
            error = null
        }
    }

    val maxHeight = (LocalConfiguration.current.screenHeightDp.dp - 56.dp).coerceAtLeast(280.dp)

    fun resetDefaults() {
        saveDir = defaults.saveDir
        connections = defaults.connections.toString()
        maxTasks = defaults.maxConcurrentTasks.toString()
        speedKb = (defaults.speedLimitBps / 1024).toString()
        maxRetries = defaults.maxRetries.toString()
        retryDelay = defaults.retryDelaySecs.toString()
        soundOnComplete = defaults.soundOnComplete
        proxy = defaults.proxy
        userAgent = defaults.userAgent
        referer = defaults.referer
        followSystem = true
        langCode = "zh-Hans"
        error = null
    }

    fun save() {
        val conn = connections.trim().toIntOrNull()
        if (conn == null || conn !in 1..32) {
            error = strings.t("ErrConnNum")
            return
        }
        val targetDir = saveDir.trim().ifBlank { defaults.saveDir }
        if (!StorageAccess.ensureWritable(context, targetDir)) {
            error = strings.t("ErrSaveDir")
            return
        }
        val updated = settings.copy(
            saveDir = targetDir,
            connections = conn,
            maxConcurrentTasks = (maxTasks.trim().toIntOrNull() ?: 4).coerceIn(1, 16),
            speedLimitBps = (speedKb.trim().toLongOrNull() ?: 0L).coerceAtLeast(0L) * 1024L,
            maxRetries = (maxRetries.trim().toIntOrNull() ?: 0).coerceAtLeast(0),
            retryDelaySecs = (retryDelay.trim().toIntOrNull() ?: 2).coerceIn(0, 3600),
            soundOnComplete = soundOnComplete,
            proxy = proxy.trim(),
            userAgent = userAgent.trim(),
            referer = referer.trim(),
            language = if (followSystem) "" else langCode,
        )
        onSave(updated)
    }

    Dialog(
        onDismissRequest = onDismiss,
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
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Surface(shape = RoundedCornerShape(14.dp), color = cs.primaryContainer) {
                            Box(Modifier.size(44.dp), contentAlignment = Alignment.Center) {
                                Icon(
                                    Icons.Rounded.Tune,
                                    contentDescription = null,
                                    tint = cs.onPrimaryContainer,
                                    modifier = Modifier.size(24.dp),
                                )
                            }
                        }
                        Spacer(Modifier.width(12.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = strings.t("DialogSettingsTitle"),
                                style = MaterialTheme.typography.titleLarge,
                                color = cs.onSurface,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                text = strings.t("DialogSettingsSubtitle"),
                                style = MaterialTheme.typography.bodySmall,
                                color = cs.onSurfaceVariant,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        IconButton(onClick = onDismiss) {
                            Icon(Icons.Rounded.Close, contentDescription = strings.t("Close"))
                        }
                    }
                    Spacer(Modifier.height(10.dp))

                    Column(
                        modifier = Modifier
                            .weight(1f, fill = false)
                            .verticalScroll(rememberScrollState()),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        GroupTitle(strings.t("GroupDownload"))
                        SettingsField(
                            label = strings.t("FieldSaveDir"),
                            value = saveDir,
                            onValueChange = { saveDir = it; error = null },
                            hint = strings.t("HintSaveDir"),
                            trailingIcon = {
                                IconButton(onClick = { pickFolder() }) {
                                    Icon(
                                        Icons.Rounded.FolderOpen,
                                        contentDescription = strings.t("FieldSaveDir"),
                                    )
                                }
                            },
                        )
                        SettingsField(
                            label = strings.t("LabelConnections"),
                            value = connections,
                            onValueChange = { connections = it.filter { c -> c.isDigit() }.take(2); error = null },
                            hint = strings.t("HintConnectionsSetting"),
                            keyboardType = KeyboardType.Number,
                        )
                        SettingsField(
                            label = strings.t("FieldMaxTasks"),
                            value = maxTasks,
                            onValueChange = { maxTasks = it.filter { c -> c.isDigit() }.take(2) },
                            hint = strings.t("HintMaxTasks"),
                            keyboardType = KeyboardType.Number,
                        )
                        SettingsField(
                            label = strings.t("FieldSpeedLimit"),
                            value = speedKb,
                            onValueChange = { speedKb = it.filter { c -> c.isDigit() }.take(8) },
                            hint = strings.t("HintSpeedLimit"),
                            keyboardType = KeyboardType.Number,
                        )
                        SwitchRow(
                            title = strings.t("SoundOnComplete"),
                            checked = soundOnComplete,
                            onCheckedChange = { soundOnComplete = it },
                        )

                        GroupTitle(strings.t("GroupRetry"))
                        SettingsField(
                            label = strings.t("FieldMaxRetries"),
                            value = maxRetries,
                            onValueChange = { maxRetries = it.filter { c -> c.isDigit() }.take(3) },
                            hint = strings.t("HintMaxRetries"),
                            keyboardType = KeyboardType.Number,
                        )
                        SettingsField(
                            label = strings.t("FieldRetryDelay"),
                            value = retryDelay,
                            onValueChange = { retryDelay = it.filter { c -> c.isDigit() }.take(4) },
                            hint = strings.t("HintRetryDelay"),
                            keyboardType = KeyboardType.Number,
                        )

                        GroupTitle(strings.t("GroupNetwork"))
                        SettingsField(
                            label = strings.t("FieldProxy"),
                            value = proxy,
                            onValueChange = { proxy = it },
                            hint = strings.t("HintProxy"),
                            keyboardType = KeyboardType.Uri,
                        )
                        SettingsField(
                            label = "User-Agent",
                            value = userAgent,
                            onValueChange = { userAgent = it },
                            hint = strings.t("HintUserAgent"),
                            keyboardType = KeyboardType.Uri,
                        )
                        SettingsField(
                            label = "Referer",
                            value = referer,
                            onValueChange = { referer = it },
                            hint = strings.t("HintReferer"),
                            keyboardType = KeyboardType.Uri,
                        )

                        GroupTitle(strings.t("FieldLanguage"))
                        ExposedDropdownMenuBox(
                            expanded = langExpanded,
                            onExpandedChange = { langExpanded = !langExpanded },
                        ) {
                            val langLabel = if (followSystem) {
                                strings.t("LanguageSystem")
                            } else {
                                I18n.LANGUAGES.firstOrNull { it.first == langCode }?.second ?: langCode
                            }
                            OutlinedTextField(
                                value = langLabel,
                                onValueChange = {},
                                readOnly = true,
                                label = { Text(strings.t("FieldLanguage")) },
                                trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(expanded = langExpanded) },
                                supportingText = { Text(strings.t("HintLanguage")) },
                                singleLine = true,
                                shape = RoundedCornerShape(14.dp),
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .menuAnchor(MenuAnchorType.PrimaryNotEditable, enabled = true),
                            )
                            ExposedDropdownMenu(
                                expanded = langExpanded,
                                onDismissRequest = { langExpanded = false },
                            ) {
                                DropdownMenuItem(
                                    text = { Text(strings.t("LanguageSystem")) },
                                    onClick = {
                                        followSystem = true
                                        langExpanded = false
                                    },
                                )
                                for ((code, name) in I18n.LANGUAGES) {
                                    DropdownMenuItem(
                                        text = { Text(name) },
                                        onClick = {
                                            followSystem = false
                                            langCode = code
                                            langExpanded = false
                                        },
                                    )
                                }
                            }
                        }
                    }

                    if (!error.isNullOrBlank()) {
                        Spacer(Modifier.height(8.dp))
                        Text(
                            text = error.orEmpty(),
                            style = MaterialTheme.typography.bodySmall,
                            color = cs.error,
                        )
                    }

                    Spacer(Modifier.height(10.dp))
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        TextButton(onClick = { resetDefaults() }) {
                            Text(strings.t("RestoreDefaults"))
                        }
                        Spacer(Modifier.weight(1f))
                        Button(
                            onClick = { save() },
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.heightIn(min = 48.dp),
                        ) {
                            Text(strings.t("Save"))
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun GroupTitle(text: String) {
    Text(
        text = text,
        style = MaterialTheme.typography.labelLarge,
        color = MaterialTheme.colorScheme.primary,
        modifier = Modifier.padding(top = 4.dp),
    )
}

@Composable
private fun SettingsField(
    label: String,
    value: String,
    onValueChange: (String) -> Unit,
    hint: String,
    keyboardType: KeyboardType = KeyboardType.Text,
    trailingIcon: (@Composable () -> Unit)? = null,
) {
    OutlinedTextField(
        value = value,
        onValueChange = onValueChange,
        label = { Text(label) },
        supportingText = { Text(hint) },
        singleLine = true,
        keyboardOptions = KeyboardOptions(keyboardType = keyboardType),
        trailingIcon = trailingIcon,
        shape = RoundedCornerShape(14.dp),
        modifier = Modifier.fillMaxWidth(),
    )
}

@Composable
private fun SwitchRow(title: String, checked: Boolean, onCheckedChange: (Boolean) -> Unit) {
    Surface(
        color = MaterialTheme.colorScheme.surfaceContainer,
        shape = RoundedCornerShape(16.dp),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = title,
                style = MaterialTheme.typography.bodyLarge,
                color = MaterialTheme.colorScheme.onSurface,
                modifier = Modifier.weight(1f),
            )
            Switch(checked = checked, onCheckedChange = onCheckedChange)
        }
    }
}
