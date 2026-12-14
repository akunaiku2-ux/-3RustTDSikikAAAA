package app.tgcloud.drive.design

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.unit.TextUnit

/**
 * Design tokens in code. Every colour comes from docs/design/TOKENS.md and keeps the
 * label recorded there; nothing is invented here. Values marked [HIPOTESIS] there stay
 * marked here so a review round can close them.
 *
 * Names, icons and layout are our own. No Telegram asset, string or font is used.
 */
@Immutable
data class TgColors(
    val background: Color,
    val surface: Color,
    val listItemBackground: Color,
    val divider: Color,
    val textPrimary: Color,
    val textSecondary: Color,
    val accent: Color,
    val onAccent: Color,
    val badge: Color,
    val success: Color,
    val failure: Color,
    val warning: Color,
    val selectedRow: Color,
    val pressedRow: Color,
    val headerBackground: Color,
) {
    /** Secondary text on the numbered night palette is an ARGB overlay. */
    fun secondaryText(): Color = textSecondary
}

// [DIAMATI-REFERENSI] Day theme. Background/dividers from ThemeColors defaults,
// accent from day.attheme:210-213. Content background is our own white, matching the
// measured bar colour, because the Day file's content background was not observed.
val TgDay = TgColors(
    background = Color(0xFFFFFFFF),
    surface = Color(0xFFFFFFFF),
    listItemBackground = Color(0xFFFFFFFF),
    divider = Color(0xFFE6E6E6),
    textPrimary = Color(0xFF1A1D21),
    textSecondary = Color(0xFF75787A),
    accent = Color(0xFF238AE3),
    onAccent = Color(0xFFFFFFFF),
    badge = Color(0xFF238AE3),
    success = Color(0xFF4FAE4E),
    failure = Color(0xFFE04A3F),
    warning = Color(0xFFE8A33D),
    selectedRow = Color(0xFF3D8AE3).copy(alpha = 0.12f),
    pressedRow = Color(0x14000000),
    headerBackground = Color(0xFFFFFFFF),
)

// [DIAMATI-REFERENSI] Night theme from night.attheme:88-101, 199-235, 355-361.
// Header #232326, content #181819, primary text #FFFFFF, accent #64B5EF.
val TgNight = TgColors(
    background = Color(0xFF181819),
    surface = Color(0xFF232326),
    listItemBackground = Color(0xFF181819),
    divider = Color(0xFF000000),
    textPrimary = Color(0xFFFFFFFF),
    textSecondary = Color(0xAAFFFFFF),
    accent = Color(0xFF64B5EF),
    onAccent = Color(0xFF0A0A0A),
    badge = Color(0xFF64B5EF),
    success = Color(0xFF6FC96D),
    failure = Color(0xFFF2726A),
    warning = Color(0xFFF0B056),
    selectedRow = Color(0xFF64B5EF).copy(alpha = 0.16f),
    pressedRow = Color(0x22FFFFFF),
    headerBackground = Color(0xFF232326),
)

/** Accent choices. Only measured accents and the neutral default are offered. */
enum class TgAccent(val light: Color, val dark: Color, val label: String) {
    Blue(Color(0xFF238AE3), Color(0xFF64B5EF), "Biru"),
    Green(Color(0xFF4FAE4E), Color(0xFF6FC96D), "Hijau"),
    Orange(Color(0xFFE8A33D), Color(0xFFF0B056), "Jingga"),
    Violet(Color(0xFF8A5CF6), Color(0xFFB79CFF), "Ungu");

    fun apply(colors: TgColors, night: Boolean): TgColors =
        colors.copy(
            accent = if (night) dark else light,
            badge = if (night) dark else light,
        )
}

/**
 * Type scale. [DIAMATI-REFERENSI] list title/preview 17/16 dp in two-line mode,
 * recorded in TOKENS.md; expressed as sp so Android font scaling applies.
 * Other roles are our own consistent scale, not measured Telegram values.
 */
@Immutable
data class TgType(
    val listTitle: TextUnit = 17.sp,
    val listPreview: TextUnit = 16.sp,
    val appBarTitle: TextUnit = 20.sp,
    val sectionHeader: TextUnit = 14.sp,
    val body: TextUnit = 15.sp,
    val caption: TextUnit = 13.sp,
    val tab: TextUnit = 14.sp,
    val numeric: TextUnit = 14.sp,
)

/**
 * Dimensions. Measured: top bar 56 dp portrait phone, 58 dp tablet; two/three-line
 * list rows 70/76 dp baseline; avatar 56 dp in list mode is [HIPOTESIS] pending review.
 */
@Immutable
data class TgDimens(
    val topBarHeight: Dp = 56.dp,
    val listRowMinHeight: Dp = 70.dp,
    val avatarSize: Dp = 54.dp,
    val avatarRadius: Dp = 27.dp,
    val rowPaddingStart: Dp = 16.dp,
    val rowPaddingEnd: Dp = 16.dp,
    val rowGap: Dp = 12.dp,
    val dividerInsetStart: Dp = 82.dp,
    val dividerThickness: Dp = 0.5.dp,
    val iconSize: Dp = 24.dp,
    val fabSize: Dp = 56.dp,
    val fabMiniSize: Dp = 40.dp,
    val badgeMinWidth: Dp = 20.dp,
    val badgeHeight: Dp = 20.dp,
    val sectionPaddingTop: Dp = 18.dp,
    val sectionPaddingBottom: Dp = 6.dp,
    val touchTarget: Dp = 48.dp,
    val sheetCorner: Dp = 16.dp,
    val dialogCorner: Dp = 14.dp,
    val chipHeight: Dp = 32.dp,
    val progressRing: Dp = 26.dp,
)

/** Motion. [HIPOTESIS]: not measured; kept short and cancelled by the system setting. */
object TgMotion {
    const val fastMs = 150
    const val normalMs = 220
    const val slowMs = 320
    // Compose's standard deceleration curve, used instead of inventing a bezier.
    val standardEasing = androidx.compose.animation.core.FastOutSlowInEasing
}

@Immutable
data class TgTheme(
    val colors: TgColors,
    val type: TgType,
    val dimens: TgDimens,
    val isNight: Boolean,
)

fun tgTheme(isNight: Boolean, accent: TgAccent): TgTheme {
    val base = if (isNight) TgNight else TgDay
    return TgTheme(
        colors = accent.apply(base, isNight),
        type = TgType(),
        dimens = TgDimens(),
        isNight = isNight,
    )
}
