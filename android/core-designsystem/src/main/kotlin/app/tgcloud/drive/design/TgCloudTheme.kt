package app.tgcloud.drive.design

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

/** Semantic colors for the TgLike theme. Evidence for each value: docs/design/TOKENS.md. */
data class TgColors(
    val background: Color,
    val textPrimary: Color,
    val textSecondary: Color,
    val accent: Color,
    val onAccent: Color,
    val divider: Color,
)

/** Text roles sized from the measured list title/preview scale; see TOKENS.md. */
data class TgTypography(
    val title: TextStyle,
    val body: TextStyle,
    val caption: TextStyle,
    val action: TextStyle,
)

private val DayColors = TgColors(
    background = Color(0xFFFFFFFF),
    textPrimary = Color(0xFF333333),
    textSecondary = Color(0xFF808384),
    accent = Color(0xFF238AE3),
    onAccent = Color(0xFFFFFFFF),
    divider = Color(0xFFE6E6E6),
)

private val NightColors = TgColors(
    background = Color(0xFF181819),
    textPrimary = Color(0xFFFFFFFF),
    // Observed #6EFFFFFF composited over the observed #181819 content surface.
    textSecondary = Color(0xFF7C7C7C),
    accent = Color(0xFF64B5EF),
    // [HIPOTESIS] dark label on the light night accent; confirm in a parity round.
    onAccent = Color(0xFF181819),
    divider = Color(0xFF000000),
)

val LocalTgColors = staticCompositionLocalOf { DayColors }

val LocalTgTypography = staticCompositionLocalOf { defaultTypography(DayColors) }

private fun defaultTypography(colors: TgColors) = TgTypography(
    // 17/16sp sizes are measured from the reference list; weight and leading are [HIPOTESIS].
    title = TextStyle(
        fontSize = 17.sp,
        fontWeight = FontWeight.Medium,
        lineHeight = 22.sp,
        color = colors.textPrimary,
    ),
    body = TextStyle(
        fontSize = 16.sp,
        lineHeight = 22.sp,
        color = colors.textPrimary,
    ),
    caption = TextStyle(
        fontSize = 14.sp,
        lineHeight = 18.sp,
        color = colors.textSecondary,
    ),
    action = TextStyle(
        fontSize = 15.sp,
        fontWeight = FontWeight.Medium,
        lineHeight = 18.sp,
        color = colors.onAccent,
    ),
)

@Composable
fun TgCloudTheme(content: @Composable () -> Unit) {
    val colors = if (isSystemInDarkTheme()) NightColors else DayColors
    CompositionLocalProvider(
        LocalTgColors provides colors,
        LocalTgTypography provides remember(colors) { defaultTypography(colors) },
        content = content,
    )
}
