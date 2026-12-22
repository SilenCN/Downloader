//! 通用组件：色调按钮、状态胶囊、文件图标块、统计瓦片与速度卡。

package com.silencn.downloader.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.InsertDriveFile
import androidx.compose.material.icons.rounded.Android
import androidx.compose.material.icons.rounded.Build
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.FolderZip
import androidx.compose.material.icons.rounded.Image
import androidx.compose.material.icons.rounded.Movie
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.PictureAsPdf
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.silencn.downloader.data.formatSpeed
import com.silencn.downloader.i18n.Strings

val LocalStrings = staticCompositionLocalOf { Strings("zh-Hans", emptyMap(), emptyMap()) }

/** 色调按钮（Filled tonal button）：最小高度 44dp 满足触控目标 */
@Composable
fun ToneButton(
    text: String,
    container: Color,
    content: Color,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    height: Dp = 44.dp,
) {
    Surface(
        onClick = onClick,
        modifier = modifier.heightIn(min = height),
        shape = RoundedCornerShape(14.dp),
        color = container,
        contentColor = content,
    ) {
        Box(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = text,
                style = MaterialTheme.typography.labelLarge,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

/** 描边按钮（次要操作） */
@Composable
fun OutlineToneButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    height: Dp = 44.dp,
) {
    val cs = MaterialTheme.colorScheme
    Surface(
        onClick = onClick,
        modifier = modifier.heightIn(min = height),
        shape = RoundedCornerShape(14.dp),
        color = Color.Transparent,
        contentColor = cs.onSurfaceVariant,
        border = BorderStroke(1.dp, cs.outlineVariant),
    ) {
        Box(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = text,
                style = MaterialTheme.typography.labelLarge,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

/** 状态胶囊徽章 */
@Composable
fun StatusBadge(text: String, container: Color, content: Color, modifier: Modifier = Modifier) {
    Surface(
        modifier = modifier,
        shape = RoundedCornerShape(50),
        color = container,
        contentColor = content,
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.labelMedium,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
        )
    }
}

private fun fileExtension(name: String): String {
    val dot = name.lastIndexOf('.')
    return if (dot > 0 && dot < name.length - 1) name.substring(dot + 1).lowercase() else ""
}

private data class FileVisual(val icon: ImageVector, val container: Color, val content: Color)

@Composable
private fun fileVisual(fileName: String): FileVisual {
    val cs = MaterialTheme.colorScheme
    val ext = fileExtension(fileName)
    return when (ext) {
        "zip", "rar", "7z", "tar", "gz", "bz2", "xz", "iso" ->
            FileVisual(Icons.Rounded.FolderZip, cs.tertiaryContainer, cs.onTertiaryContainer)
        "mp4", "mkv", "avi", "mov", "wmv", "flv", "webm", "m4v", "ts" ->
            FileVisual(Icons.Rounded.Movie, cs.primaryContainer, cs.onPrimaryContainer)
        "mp3", "wav", "flac", "aac", "ogg", "m4a", "wma" ->
            FileVisual(Icons.Rounded.MusicNote, cs.secondaryContainer, cs.onSecondaryContainer)
        "jpg", "jpeg", "png", "gif", "webp", "bmp", "svg", "heic" -> {
            val extColors = LocalExtColors.current
            FileVisual(Icons.Rounded.Image, extColors.infoContainer, extColors.onInfoContainer)
        }
        "apk" -> {
            val extColors = LocalExtColors.current
            FileVisual(Icons.Rounded.Android, extColors.successContainer, extColors.onSuccessContainer)
        }
        "pdf" -> FileVisual(Icons.Rounded.PictureAsPdf, cs.errorContainer, cs.onErrorContainer)
        "doc", "docx", "txt", "rtf", "md", "xls", "xlsx", "ppt", "pptx", "csv" ->
            FileVisual(Icons.Rounded.Description, cs.secondaryContainer, cs.onSecondaryContainer)
        "exe", "msi", "dmg", "pkg", "deb", "rpm", "appimage" ->
            FileVisual(Icons.Rounded.Build, cs.surfaceContainerHighest, cs.onSurfaceVariant)
        else -> FileVisual(Icons.AutoMirrored.Rounded.InsertDriveFile, cs.surfaceContainerHighest, cs.onSurfaceVariant)
    }
}

/** 文件类型图标块（色调容器） */
@Composable
fun FileIconTile(fileName: String, modifier: Modifier = Modifier, size: Dp = 44.dp) {
    val visual = fileVisual(fileName)
    Box(
        modifier = modifier
            .size(size)
            .clip(RoundedCornerShape(14.dp))
            .background(visual.container),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = visual.icon,
            contentDescription = null,
            tint = visual.content,
            modifier = Modifier.size(size * 0.52f),
        )
    }
}

/** 统计瓦片：小标题 + 大号数值 */
@Composable
fun StatTile(
    label: String,
    value: String,
    container: Color,
    content: Color,
    modifier: Modifier = Modifier,
    height: Dp = 78.dp,
    valueFontSize: TextUnit = 20.sp,
    hPadding: Dp = 12.dp,
) {
    Column(
        modifier = modifier
            .height(height)
            .clip(RoundedCornerShape(20.dp))
            .background(container)
            .padding(horizontal = hPadding, vertical = 10.dp),
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = content.copy(alpha = 0.82f),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = value,
            fontSize = valueFontSize,
            fontWeight = FontWeight.Bold,
            color = content,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** 实时速度卡片 */
@Composable
fun SpeedCard(
    speedBps: Long,
    downloading: Int,
    total: Int,
    strings: Strings,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = RoundedCornerShape(24.dp),
        color = cs.surfaceContainerHigh,
    ) {
        Box(modifier = Modifier.fillMaxWidth().height(96.dp)) {
            // 装饰圆（裁剪在卡片圆角内）
            Box(
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(top = 10.dp, end = 14.dp)
                    .size(56.dp)
                    .clip(CircleShape)
                    .background(cs.primaryContainer.copy(alpha = 0.55f)),
            )
            Box(
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .padding(end = 62.dp, bottom = 8.dp)
                    .size(20.dp)
                    .clip(CircleShape)
                    .background(cs.tertiaryContainer.copy(alpha = 0.7f)),
            )
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 18.dp, vertical = 12.dp),
            ) {
                Text(
                    text = strings.t("SpeedTitle"),
                    style = MaterialTheme.typography.labelMedium,
                    color = cs.onSurfaceVariant,
                )
                Spacer(Modifier.height(2.dp))
                Text(
                    text = formatSpeed(speedBps),
                    fontSize = 27.sp,
                    fontWeight = FontWeight.Bold,
                    color = cs.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Spacer(Modifier.height(2.dp))
                Text(
                    text = strings.t("SpeedSub", downloading, total),
                    style = MaterialTheme.typography.bodySmall,
                    color = cs.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

/** 空态插画块：大圆角色块 + 两个漂浮圆点 */
@Composable
fun EmptyGlyph(icon: ImageVector, modifier: Modifier = Modifier) {
    val cs = MaterialTheme.colorScheme
    Box(modifier = modifier.size(96.dp)) {
        Box(
            modifier = Modifier
                .align(Alignment.TopEnd)
                .padding(top = 6.dp, end = 2.dp)
                .size(22.dp)
                .clip(CircleShape)
                .background(cs.tertiaryContainer),
        )
        Box(
            modifier = Modifier
                .align(Alignment.BottomStart)
                .padding(start = 2.dp, bottom = 6.dp)
                .size(14.dp)
                .clip(CircleShape)
                .background(cs.secondaryContainer),
        )
        Box(
            modifier = Modifier
                .align(Alignment.Center)
                .size(84.dp)
                .clip(RoundedCornerShape(28.dp))
                .background(cs.primaryContainer),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = cs.onPrimaryContainer,
                modifier = Modifier.size(38.dp),
            )
        }
    }
}

/** 分类抽屉里的数量徽标 */
@Composable
fun CountBadge(count: Int, selected: Boolean) {
    val cs = MaterialTheme.colorScheme
    val bg = if (selected) cs.secondaryContainer else cs.surfaceContainerHighest
    val fg = if (selected) cs.onSecondaryContainer else cs.onSurfaceVariant
    Box(
        modifier = Modifier
            .clip(CircleShape)
            .background(bg)
            .padding(horizontal = 8.dp, vertical = 2.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = count.toString(),
            style = MaterialTheme.typography.labelSmall,
            fontWeight = FontWeight.SemiBold,
            color = fg,
        )
    }
}

/** 卡片式分隔线 */
@Composable
fun ThinDivider(modifier: Modifier = Modifier) {
    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(1.dp)
            .background(MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f)),
    )
}

/** 制作一个小圆点（调色板 / 状态） */
@Composable
fun Dot(color: Color, size: Dp = 8.dp, modifier: Modifier = Modifier) {
    Box(
        modifier = modifier
            .size(size)
            .clip(CircleShape)
            .background(color)
            .border(0.dp, Color.Transparent),
    )
}
