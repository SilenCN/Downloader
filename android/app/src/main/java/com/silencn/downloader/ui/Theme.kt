//! Material 3 Expressive 主题：与桌面端一致的紫罗兰语义色板、大圆角与字阶。

package com.silencn.downloader.ui

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.silencn.downloader.data.TaskState

@Immutable
data class ExtColors(
    val dark: Boolean,
    val success: Color,
    val onSuccess: Color,
    val successContainer: Color,
    val onSuccessContainer: Color,
    val warning: Color,
    val onWarning: Color,
    val warningContainer: Color,
    val onWarningContainer: Color,
    val info: Color,
    val onInfo: Color,
    val infoContainer: Color,
    val onInfoContainer: Color,
)

val LocalExtColors = staticCompositionLocalOf {
    ExtColors(
        dark = true,
        success = Color(0xFF83DBA0),
        onSuccess = Color(0xFF00391B),
        successContainer = Color(0xFF1B5335),
        onSuccessContainer = Color(0xFFA6F4B8),
        warning = Color(0xFFF5BF48),
        onWarning = Color(0xFF3F2E00),
        warningContainer = Color(0xFF5B4300),
        onWarningContainer = Color(0xFFFFDEA8),
        info = Color(0xFF9ECBFF),
        onInfo = Color(0xFF003258),
        infoContainer = Color(0xFF00497A),
        onInfoContainer = Color(0xFFCFE5FF),
    )
}

private val LightExt = ExtColors(
    dark = false,
    success = Color(0xFF1B6E3C),
    onSuccess = Color.White,
    successContainer = Color(0xFFA6F4B8),
    onSuccessContainer = Color(0xFF00210A),
    warning = Color(0xFF7A5900),
    onWarning = Color.White,
    warningContainer = Color(0xFFFFDEA8),
    onWarningContainer = Color(0xFF261900),
    info = Color(0xFF00639B),
    onInfo = Color.White,
    infoContainer = Color(0xFFCFE5FF),
    onInfoContainer = Color(0xFF001D33),
)

private val DarkExt = ExtColors(
    dark = true,
    success = Color(0xFF83DBA0),
    onSuccess = Color(0xFF00391B),
    successContainer = Color(0xFF1B5335),
    onSuccessContainer = Color(0xFFA6F4B8),
    warning = Color(0xFFF5BF48),
    onWarning = Color(0xFF3F2E00),
    warningContainer = Color(0xFF5B4300),
    onWarningContainer = Color(0xFFFFDEA8),
    info = Color(0xFF9ECBFF),
    onInfo = Color(0xFF003258),
    infoContainer = Color(0xFF00497A),
    onInfoContainer = Color(0xFFCFE5FF),
)

private val LightScheme: ColorScheme = lightColorScheme(
    primary = Color(0xFF5C4AE0),
    onPrimary = Color.White,
    primaryContainer = Color(0xFFE7DEFF),
    onPrimaryContainer = Color(0xFF1E0A66),
    secondary = Color(0xFF625B71),
    onSecondary = Color.White,
    secondaryContainer = Color(0xFFE8DEF8),
    onSecondaryContainer = Color(0xFF1D192B),
    tertiary = Color(0xFFB5476B),
    onTertiary = Color.White,
    tertiaryContainer = Color(0xFFFFD9E2),
    onTertiaryContainer = Color(0xFF3E0017),
    error = Color(0xFFBA1A1A),
    onError = Color.White,
    errorContainer = Color(0xFFFFDAD6),
    onErrorContainer = Color(0xFF410002),
    background = Color(0xFFFDF8FF),
    onBackground = Color(0xFF1C1B20),
    surface = Color(0xFFFDF8FF),
    onSurface = Color(0xFF1C1B20),
    surfaceVariant = Color(0xFFE7E0EC),
    onSurfaceVariant = Color(0xFF49454F),
    outline = Color(0xFF79747E),
    outlineVariant = Color(0xFFCAC4D0),
    scrim = Color.Black,
    inverseSurface = Color(0xFF323035),
    inverseOnSurface = Color(0xFFF5EFF7),
    inversePrimary = Color(0xFFCDC0FF),
).copy(
    surfaceContainerLowest = Color(0xFFFFFFFF),
    surfaceContainerLow = Color(0xFFF7F2FA),
    surfaceContainer = Color(0xFFF1ECF7),
    surfaceContainerHigh = Color(0xFFEBE5F0),
    surfaceContainerHighest = Color(0xFFE5DFEA),
    surfaceBright = Color(0xFFFDF8FF),
    surfaceDim = Color(0xFFDDD8E3),
    surfaceTint = Color(0xFF5C4AE0),
)

private val DarkScheme: ColorScheme = darkColorScheme(
    primary = Color(0xFFCFC0FF),
    onPrimary = Color(0xFF381E72),
    primaryContainer = Color(0xFF4F378B),
    onPrimaryContainer = Color(0xFFEADDFF),
    secondary = Color(0xFFCCC2DC),
    onSecondary = Color(0xFF332D41),
    secondaryContainer = Color(0xFF4A4458),
    onSecondaryContainer = Color(0xFFE8DEF8),
    tertiary = Color(0xFFFFB1CB),
    onTertiary = Color(0xFF5E1133),
    tertiaryContainer = Color(0xFF7B2949),
    onTertiaryContainer = Color(0xFFFFD9E2),
    error = Color(0xFFFFB4AB),
    onError = Color(0xFF690005),
    errorContainer = Color(0xFF93000A),
    onErrorContainer = Color(0xFFFFDAD6),
    background = Color(0xFF141218),
    onBackground = Color(0xFFE6E0E9),
    surface = Color(0xFF141218),
    onSurface = Color(0xFFE6E0E9),
    surfaceVariant = Color(0xFF49454F),
    onSurfaceVariant = Color(0xFFCAC4D0),
    outline = Color(0xFF938F99),
    outlineVariant = Color(0xFF49454F),
    scrim = Color.Black,
    inverseSurface = Color(0xFFE6E0E9),
    inverseOnSurface = Color(0xFF323035),
    inversePrimary = Color(0xFF5C4AE0),
).copy(
    surfaceContainerLowest = Color(0xFF0F0D13),
    surfaceContainerLow = Color(0xFF1C1A21),
    surfaceContainer = Color(0xFF211F26),
    surfaceContainerHigh = Color(0xFF2B2930),
    surfaceContainerHighest = Color(0xFF36343B),
    surfaceBright = Color(0xFF3B383F),
    surfaceDim = Color(0xFF141218),
    surfaceTint = Color(0xFFCFC0FF),
)

private val AppTypography = Typography(
    displaySmall = TextStyle(fontSize = 34.sp, fontWeight = FontWeight.Bold, lineHeight = 40.sp, letterSpacing = (-0.5).sp),
    headlineSmall = TextStyle(fontSize = 20.sp, fontWeight = FontWeight.Bold, lineHeight = 26.sp),
    titleLarge = TextStyle(fontSize = 22.sp, fontWeight = FontWeight.Bold, lineHeight = 28.sp),
    titleMedium = TextStyle(fontSize = 16.sp, fontWeight = FontWeight.SemiBold, lineHeight = 22.sp),
    titleSmall = TextStyle(fontSize = 14.sp, fontWeight = FontWeight.SemiBold, lineHeight = 20.sp),
    bodyLarge = TextStyle(fontSize = 15.sp, lineHeight = 22.sp),
    bodyMedium = TextStyle(fontSize = 13.5.sp, lineHeight = 19.sp),
    bodySmall = TextStyle(fontSize = 11.5.sp, lineHeight = 16.sp),
    labelLarge = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.SemiBold, lineHeight = 18.sp),
    labelMedium = TextStyle(fontSize = 11.5.sp, fontWeight = FontWeight.Medium, lineHeight = 16.sp),
    labelSmall = TextStyle(fontSize = 10.5.sp, fontWeight = FontWeight.Medium, lineHeight = 14.sp),
)

private val AppShapes = Shapes(
    extraSmall = RoundedCornerShape(6.dp),
    small = RoundedCornerShape(10.dp),
    medium = RoundedCornerShape(14.dp),
    large = RoundedCornerShape(20.dp),
    extraLarge = RoundedCornerShape(28.dp),
)

/** 状态对应的主色（进度条、状态点） */
@Composable
fun stateAccent(state: TaskState): Color {
    val ext = LocalExtColors.current
    val cs = MaterialTheme.colorScheme
    return when (state) {
        TaskState.Downloading -> cs.primary
        TaskState.Queued -> ext.info
        TaskState.Scheduled, TaskState.Paused -> ext.warning
        TaskState.Completed -> ext.success
        TaskState.Failed -> cs.error
        TaskState.Cancelled -> cs.onSurfaceVariant
    }
}

/** 状态徽章配色（容器背景 / 前景） */
@Composable
fun stateContainerColors(state: TaskState): Pair<Color, Color> {
    val ext = LocalExtColors.current
    val cs = MaterialTheme.colorScheme
    return when (state) {
        TaskState.Downloading -> cs.primaryContainer to cs.onPrimaryContainer
        TaskState.Queued -> ext.infoContainer to ext.onInfoContainer
        TaskState.Scheduled, TaskState.Paused -> ext.warningContainer to ext.onWarningContainer
        TaskState.Completed -> ext.successContainer to ext.onSuccessContainer
        TaskState.Failed -> cs.errorContainer to cs.onErrorContainer
        TaskState.Cancelled -> cs.surfaceContainerHighest to cs.onSurfaceVariant
    }
}

@Composable
fun DownloaderTheme(darkTheme: Boolean, content: @Composable () -> Unit) {
    val ext = if (darkTheme) DarkExt else LightExt
    CompositionLocalProvider(LocalExtColors provides ext) {
        MaterialTheme(
            colorScheme = if (darkTheme) DarkScheme else LightScheme,
            typography = AppTypography,
            shapes = AppShapes,
            content = content,
        )
    }
}
