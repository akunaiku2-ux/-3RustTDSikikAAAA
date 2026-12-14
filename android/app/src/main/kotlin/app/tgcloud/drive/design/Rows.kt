package app.tgcloud.drive.design

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

private fun Modifier.clickableCompat(onClick: (() -> Unit)?): Modifier = if (onClick == null) {
    this
} else {
    clickable(onClick = onClick)
}

/**
 * A storage-space row in the style of a chat list entry: avatar, name, second line with
 * real counts, right column with time and badge. All content is supplied by the caller;
 * nothing is fabricated here.
 */
@Composable
fun TgSpaceRow(
    name: String,
    preview: String,
    theme: TgTheme,
    time: String? = null,
    badgeCount: Int = 0,
    status: SpaceStatus = SpaceStatus.None,
    selected: Boolean = false,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = theme.dimens.listRowMinHeight)
            .background(
                when {
                    selected -> theme.colors.selectedRow
                    else -> theme.colors.listItemBackground
                },
            )
            .clickableCompat(onClick)
            .padding(
                start = theme.dimens.rowPaddingStart,
                end = theme.dimens.rowPaddingEnd,
                top = 8.dp,
                bottom = 8.dp,
            ),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        TgAvatar(label = name, theme = theme)
        Spacer(Modifier.width(theme.dimens.rowGap))
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = name,
                    color = theme.colors.textPrimary,
                    fontSize = theme.type.listTitle,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (status != SpaceStatus.None) {
                    Spacer(Modifier.width(6.dp))
                    statusGlyph(status, theme)
                }
            }
            Spacer(Modifier.height(2.dp))
            Text(
                text = preview,
                color = theme.colors.textSecondary,
                fontSize = theme.type.listPreview,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Spacer(Modifier.width(8.dp))
        Column(horizontalAlignment = Alignment.End) {
            if (time != null) {
                Text(
                    text = time,
                    color = if (badgeCount > 0) theme.colors.accent else theme.colors.textSecondary,
                    fontSize = theme.type.caption,
                )
            }
            if (badgeCount > 0) {
                Spacer(Modifier.height(4.dp))
                TgBadge(badgeCount, theme)
            }
        }
    }
}

enum class SpaceStatus { None, Synced, NeedsReview, SourceBlocked }

@Composable
private fun statusGlyph(status: SpaceStatus, theme: TgTheme) {
    val (glyph, description, tint) = when (status) {
        SpaceStatus.Synced -> Triple("✓", "Tersinkron", theme.colors.success)
        SpaceStatus.NeedsReview -> Triple("!", "Perlu tinjauan", theme.colors.failure)
        SpaceStatus.SourceBlocked -> Triple("⚑", "Sumber perlu diperbaiki", theme.colors.warning)
        SpaceStatus.None -> Triple("", "", theme.colors.textSecondary)
    }
    Text(
        text = glyph,
        color = tint,
        fontSize = theme.type.caption,
        modifier = Modifier.semantics { stateDescription = description },
    )
}

/** A local file row with kind glyph, size and queue status on the icon ring. */
@Composable
fun TgFileRow(
    name: String,
    sizeLabel: String,
    kind: FileKind,
    theme: TgTheme,
    status: FileQueueStatus = FileQueueStatus.None,
    caption: String? = null,
    onClick: (() -> Unit)? = null,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = theme.dimens.listRowMinHeight)
            .clickableCompat(onClick)
            .padding(horizontal = theme.dimens.rowPaddingStart, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(contentAlignment = Alignment.Center) {
            TgFileGlyph(kind = kind, theme = theme)
            statusMark(status, theme)
        }
        Spacer(Modifier.width(theme.dimens.rowGap))
        Column(Modifier.weight(1f)) {
            Text(
                text = name,
                color = theme.colors.textPrimary,
                fontSize = theme.type.listTitle,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(2.dp))
            Text(
                text = caption ?: sizeLabel,
                color = theme.colors.textSecondary,
                fontSize = theme.type.caption,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

enum class FileQueueStatus { None, Waiting, Active, Done, NeedsReview, SourceBlocked }

@Composable
private fun statusMark(status: FileQueueStatus, theme: TgTheme) {
    val (glyph, color) = when (status) {
        FileQueueStatus.None -> return
        FileQueueStatus.Waiting -> "◷" to theme.colors.textSecondary
        FileQueueStatus.Active -> "▶" to theme.colors.accent
        FileQueueStatus.Done -> "✓" to theme.colors.success
        FileQueueStatus.NeedsReview -> "!" to theme.colors.failure
        FileQueueStatus.SourceBlocked -> "⚑" to theme.colors.warning
    }
    Box(
        modifier = Modifier
            .size(18.dp)
            .clip(CircleShape)
            .background(theme.colors.surface),
        contentAlignment = Alignment.Center,
    ) {
        Text(text = glyph, color = color, fontSize = 10.sp, fontWeight = FontWeight.Bold)
    }
}
