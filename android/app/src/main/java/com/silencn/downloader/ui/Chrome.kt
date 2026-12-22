//! 顶栏与侧边抽屉导航。

package com.silencn.downloader.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.DarkMode
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.LightMode
import androidx.compose.material.icons.rounded.Menu
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material3.DrawerState
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.silencn.downloader.data.TaskState
import com.silencn.downloader.data.TaskUi
import com.silencn.downloader.data.formatBytes
import com.silencn.downloader.i18n.Strings

/** 顶栏：菜单按钮 + 当前分类标题 + 主题切换 + 设置 */
@Composable
fun DownloaderTopBar(
    title: String,
    dark: Boolean,
    strings: Strings,
    onMenu: () -> Unit,
    onToggleTheme: () -> Unit,
    onSettings: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    Surface(color = cs.background) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .statusBarsPadding()
                .height(56.dp)
                .padding(horizontal = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onMenu) {
                Icon(Icons.Rounded.Menu, contentDescription = "Menu", tint = cs.onSurface)
            }
            Text(
                text = title,
                style = MaterialTheme.typography.headlineSmall,
                color = cs.onSurface,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .weight(1f)
                    .padding(horizontal = 4.dp),
            )
            IconButton(onClick = onToggleTheme) {
                Icon(
                    imageVector = if (dark) Icons.Rounded.LightMode else Icons.Rounded.DarkMode,
                    contentDescription = strings.t("ThemeTip"),
                    tint = cs.onSurfaceVariant,
                )
            }
            IconButton(onClick = onSettings) {
                Icon(
                    imageVector = Icons.Rounded.Settings,
                    contentDescription = strings.t("DialogSettingsTitle"),
                    tint = cs.onSurfaceVariant,
                )
            }
        }
    }
}

/** 覆盖式导航抽屉：品牌区 + 6 个分类（数量徽标）+ 统计信息 + 版本号 */
@Composable
fun DrawerContent(
    category: Category,
    tasks: List<TaskUi>,
    counts: TaskCounts,
    totalSpeed: Long,
    strings: Strings,
    version: String,
    onSelect: (Category) -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    ModalDrawerSheet(
        modifier = Modifier.width(304.dp),
        drawerShape = RoundedCornerShape(topEnd = 28.dp, bottomEnd = 28.dp),
        drawerContainerColor = cs.surfaceContainerLow,
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding()
                .padding(horizontal = 12.dp, vertical = 14.dp),
        ) {
            Row(
                modifier = Modifier.padding(horizontal = 8.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .size(44.dp)
                        .clip(RoundedCornerShape(14.dp))
                        .background(cs.primary),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Download,
                        contentDescription = null,
                        tint = cs.onPrimary,
                        modifier = Modifier.size(24.dp),
                    )
                }
                Spacer(Modifier.width(12.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = "Downloader",
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                        color = cs.onSurface,
                        maxLines = 1,
                    )
                    Text(
                        text = strings.t("Tagline"),
                        style = MaterialTheme.typography.bodySmall,
                        color = cs.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            Spacer(Modifier.height(12.dp))

            Column(
                modifier = Modifier
                    .weight(1f)
                    .verticalScroll(rememberScrollState()),
            ) {
                for (cat in Category.entries) {
                    val selected = cat == category
                    Surface(
                        onClick = { onSelect(cat) },
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 2.dp)
                            .heightIn(min = 48.dp),
                        shape = RoundedCornerShape(18.dp),
                        color = if (selected) cs.secondaryContainer else Color.Transparent,
                        contentColor = if (selected) cs.onSecondaryContainer else cs.onSurfaceVariant,
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(
                                imageVector = cat.icon,
                                contentDescription = null,
                                modifier = Modifier.size(22.dp),
                            )
                            Spacer(Modifier.width(12.dp))
                            Text(
                                text = strings.t(cat.labelKey),
                                style = MaterialTheme.typography.bodyLarge,
                                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f),
                            )
                            CountBadge(counts.of(cat), selected)
                        }
                    }
                }

                if (tasks.isNotEmpty()) {
                    Spacer(Modifier.height(14.dp))
                    DrawerStats(tasks = tasks, counts = counts, totalSpeed = totalSpeed, strings = strings)
                }
            }

            Text(
                text = "v$version",
                style = MaterialTheme.typography.labelSmall,
                color = cs.onSurfaceVariant,
                modifier = Modifier
                    .align(Alignment.CenterHorizontally)
                    .padding(top = 8.dp, bottom = 2.dp),
            )
        }
    }
}

/** 抽屉内的统计区：速度卡 + 三张统计瓦片（紧凑尺寸适配抽屉宽度） */
@Composable
private fun DrawerStats(
    tasks: List<TaskUi>,
    counts: TaskCounts,
    totalSpeed: Long,
    strings: Strings,
) {
    val cs = MaterialTheme.colorScheme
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
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            StatTile(
                label = strings.t("StatInProgress"),
                value = counts.active.toString(),
                container = cs.secondaryContainer,
                content = cs.onSecondaryContainer,
                modifier = Modifier.weight(1f),
                height = 64.dp,
                valueFontSize = 17.sp,
                hPadding = 8.dp,
            )
            StatTile(
                label = strings.t("StatCompleted"),
                value = counts.completed.toString(),
                container = cs.tertiaryContainer,
                content = cs.onTertiaryContainer,
                modifier = Modifier.weight(1f),
                height = 64.dp,
                valueFontSize = 17.sp,
                hPadding = 8.dp,
            )
            StatTile(
                label = strings.t("StatDownloaded"),
                value = formatBytes(downloadedBytes),
                container = cs.primaryContainer,
                content = cs.onPrimaryContainer,
                modifier = Modifier.weight(1f),
                height = 64.dp,
                valueFontSize = 17.sp,
                hPadding = 8.dp,
            )
        }
    }
}

/** 供状态栏 / 抽屉协调使用 */
@Composable
fun rememberDrawerIsOpen(drawerState: DrawerState): Boolean = drawerState.isOpen
