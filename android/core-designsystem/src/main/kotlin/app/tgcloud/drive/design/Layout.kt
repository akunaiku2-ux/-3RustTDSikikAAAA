package app.tgcloud.drive.design

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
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
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

/**
 * Top bar without insets, 56 dp on phones. Actions are plain icon buttons that meet the
 * 48 dp touch target. This is a layout in our own code; it does not reuse Telegram widgets.
 */
@Composable
fun TgTopBar(
    title: String,
    theme: TgTheme,
    subtitle: String? = null,
    onNavigation: (() -> Unit)? = null,
    navigationGlyph: String = "☰",
    navigationDescription: String = "Buka menu",
    actions: @Composable () -> Unit = {},
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(theme.dimens.topBarHeight)
            .background(theme.colors.headerBackground)
            .padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        TgIconAction(
            glyph = navigationGlyph,
            description = navigationDescription,
            theme = theme,
            enabled = onNavigation != null,
            onClick = { onNavigation?.invoke() },
        )
        Column(
            modifier = Modifier
                .weight(1f)
                .padding(start = if (onNavigation == null) 16.dp else 4.dp),
        ) {
            Text(
                text = title,
                color = theme.colors.textPrimary,
                fontSize = theme.type.appBarTitle,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (subtitle != null) {
                Text(
                    text = subtitle,
                    color = theme.colors.textSecondary,
                    fontSize = theme.type.caption,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        actions()
    }
}

/** A text-glyph icon action. A 48 dp target with a spoken description. */
@Composable
fun TgIconAction(
    glyph: String,
    description: String,
    theme: TgTheme,
    enabled: Boolean = true,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .size(theme.dimens.touchTarget)
            .clip(CircleShape)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .semantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = glyph,
            color = if (enabled) theme.colors.textPrimary else theme.colors.textSecondary,
            fontSize = theme.type.appBarTitle,
        )
    }
}

@Composable
fun TgDivider(theme: TgTheme, insetStart: androidx.compose.ui.unit.Dp = 0.dp) {
    Spacer(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = insetStart)
            .height(theme.dimens.dividerThickness)
            .background(theme.colors.divider),
    )
}

/** Section header in accent colour, like settings groups. */
@Composable
fun TgSectionHeader(text: String, theme: TgTheme) {
    Text(
        text = text,
        color = theme.colors.accent,
        fontSize = theme.type.sectionHeader,
        fontWeight = FontWeight.SemiBold,
        modifier = Modifier.padding(
            start = theme.dimens.rowPaddingStart,
            end = theme.dimens.rowPaddingEnd,
            top = theme.dimens.sectionPaddingTop,
            bottom = theme.dimens.sectionPaddingBottom,
        ),
    )
}

/** One settings-style row: title, optional value, optional chevron. */
@Composable
fun TgSettingsRow(
    title: String,
    theme: TgTheme,
    value: String? = null,
    onClick: (() -> Unit)? = null,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = theme.dimens.touchTarget)
            .clickable(enabled = onClick != null, role = Role.Button) { onClick?.invoke() }
            .padding(horizontal = theme.dimens.rowPaddingStart, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = title,
            color = theme.colors.textPrimary,
            fontSize = theme.type.body,
            modifier = Modifier.weight(1f),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (value != null) {
            Text(
                text = value,
                color = theme.colors.textSecondary,
                fontSize = theme.type.caption,
                maxLines = 1,
            )
        }
        if (onClick != null) {
            Spacer(Modifier.width(6.dp))
            Text(text = "›", color = theme.colors.textSecondary, fontSize = theme.type.body)
        }
    }
}

/** Count badge on a row, as used for pending transfers. */
@Composable
fun TgBadge(count: Int, theme: TgTheme) {
    if (count <= 0) return
    Box(
        modifier = Modifier
            .height(theme.dimens.badgeHeight)
            .background(theme.colors.badge, CircleShape)
            .padding(horizontal = 6.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = if (count > 99) "99+" else count.toString(),
            color = theme.colors.onAccent,
            fontSize = theme.type.caption,
            fontWeight = FontWeight.Medium,
        )
    }
}

/**
 * Horizontal filter chips row (folder tabs). Selected chip uses the accent fill and
 * carries the selected state for TalkBack. Seven chips do not fit on a phone width, so
 * the row scrolls horizontally instead of clipping the last chip.
 */
@Composable
fun TgFilterRow(
    filters: List<String>,
    selected: Int,
    theme: TgTheme,
    onSelect: (Int) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = theme.dimens.rowPaddingStart, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        filters.forEachIndexed { index, label ->
            val isSelected = index == selected
            Box(
                modifier = Modifier
                    .height(theme.dimens.chipHeight)
                    .clip(RoundedCornerShape(percent = 50))
                    .background(if (isSelected) theme.colors.accent else theme.colors.background)
                    .clickable(role = Role.Tab) { onSelect(index) }
                    .semantics { this.selected = isSelected }
                    .padding(horizontal = 12.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = label,
                    color = if (isSelected) theme.colors.onAccent else theme.colors.textPrimary,
                    fontSize = theme.type.tab,
                    maxLines = 1,
                )
            }
        }
    }
}
