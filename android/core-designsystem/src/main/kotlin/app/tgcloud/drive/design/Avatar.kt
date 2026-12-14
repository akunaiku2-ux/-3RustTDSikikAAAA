package app.tgcloud.drive.design

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.sp
import kotlin.math.absoluteValue

/**
 * Initial-based avatar. Colours are derived deterministically from the label so the same
 * room always looks the same; the palette is our own (Telegram's peer palette was not
 * measured and is not copied). Provides a content description for TalkBack.
 */
@Composable
fun TgAvatar(
    label: String,
    theme: TgTheme,
    size: androidx.compose.ui.unit.Dp = theme.dimens.avatarSize,
    fontSize: TextUnit = 20.sp,
) {
    val initials = label.trim().take(2).uppercase().ifEmpty { "?" }
    Text(
        text = initials,
        color = Color.White,
        fontSize = fontSize,
        fontWeight = FontWeight.Medium,
        maxLines = 1,
        overflow = TextOverflow.Clip,
        modifier = Modifier
            .wrapContentSize(Alignment.Center)
            .size(size)
            .background(avatarColor(label), CircleShape),
    )
}

/** Palette index is a stable hash, not a random draw. */
fun avatarColor(label: String): Color = AvatarPalette[label.fold(0) { acc, c -> acc * 31 + c.code }.absoluteValue % AvatarPalette.size]

private val AvatarPalette = listOf(
    Color(0xFF7A5CF0),
    Color(0xFF2E9BE6),
    Color(0xFF3FA36B),
    Color(0xFFE08A3C),
    Color(0xFFD2557A),
    Color(0xFF4C7BD9),
    Color(0xFFB4892C),
    Color(0xFF5C9E8F),
)

/** Small square thumbnail placeholder used until real media decoding exists. */
@Composable
fun TgFileGlyph(
    kind: FileKind,
    theme: TgTheme,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier
            .size(theme.dimens.avatarSize)
            .background(avatarColor(kind.name), CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = kind.label,
            color = Color.White,
            fontSize = 11.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
        )
    }
}

enum class FileKind(val label: String) {
    Video("VID"),
    Photo("IMG"),
    Audio("AUD"),
    Document("DOC"),
    Archive("ZIP"),
    Encrypted("LOCK"),
}
