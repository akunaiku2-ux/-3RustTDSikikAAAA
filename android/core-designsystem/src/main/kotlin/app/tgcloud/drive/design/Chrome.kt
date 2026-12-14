package app.tgcloud.drive.design

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/**
 * Side drawer: account header with a masked identifier, then navigation rows. The drawer
 * is opened from the top bar button; every row is also reachable with TalkBack.
 */
@Composable
fun TgDrawer(
    accountLabel: String,
    maskedAccount: String,
    items: List<DrawerItem>,
    selected: String?,
    theme: TgTheme,
    onSelect: (DrawerItem) -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxHeight()
            .fillMaxWidth(0.82f)
            .background(theme.colors.surface)
            .verticalScroll(rememberScrollState()),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = theme.dimens.rowPaddingStart, vertical = 20.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TgAvatar(label = accountLabel, theme = theme, size = 56.dp, fontSize = 22.sp)
            Spacer(Modifier.width(12.dp))
            Column {
                Text(
                    text = accountLabel,
                    color = theme.colors.textPrimary,
                    fontSize = theme.type.listTitle,
                    fontWeight = FontWeight.SemiBold,
                )
                Spacer(Modifier.height(2.dp))
                Text(
                    text = maskedAccount,
                    color = theme.colors.textSecondary,
                    fontSize = theme.type.caption,
                )
            }
        }
        TgDivider(theme)
        items.forEach { item ->
            DrawerRow(item = item, selected = item.key == selected, theme = theme) {
                onSelect(item)
            }
        }
        Spacer(Modifier.height(24.dp))
        Text(
            text = "Klien tidak resmi. Tidak berafiliasi dengan Telegram.",
            color = theme.colors.textSecondary,
            fontSize = theme.type.caption,
            modifier = Modifier.padding(horizontal = theme.dimens.rowPaddingStart),
        )
        Spacer(Modifier.height(16.dp))
    }
}

data class DrawerItem(val key: String, val label: String, val glyph: String, val enabled: Boolean = true)

@Composable
private fun DrawerRow(item: DrawerItem, selected: Boolean, theme: TgTheme, onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = theme.dimens.touchTarget)
            .background(if (selected) theme.colors.selectedRow else Color.Transparent)
            .clickable(enabled = item.enabled, role = Role.Tab, onClick = onClick)
            .semantics { this.selected = selected }
            .padding(horizontal = theme.dimens.rowPaddingStart, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = item.glyph,
            color = if (item.enabled) theme.colors.textPrimary else theme.colors.textSecondary,
            fontSize = theme.type.listTitle,
            modifier = Modifier.width(32.dp),
        )
        Text(
            text = item.label,
            color = if (item.enabled) theme.colors.textPrimary else theme.colors.textSecondary,
            fontSize = theme.type.body,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
        )
    }
}

/** Round FAB with a drawn glyph and a spoken label. */
@Composable
fun TgFab(
    glyph: String,
    description: String,
    theme: TgTheme,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .size(theme.dimens.fabSize)
            .background(theme.colors.accent, CircleShape)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = glyph,
            color = theme.colors.onAccent,
            fontSize = theme.type.appBarTitle,
            fontWeight = FontWeight.SemiBold,
        )
    }
}

/** Centred message used for empty and error states; optional retry action. */
@Composable
fun TgMessageState(
    title: String,
    detail: String? = null,
    glyph: String? = null,
    theme: TgTheme,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null,
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = androidx.compose.foundation.layout.Arrangement.Center,
    ) {
        if (glyph != null) {
            Text(text = glyph, fontSize = 40.sp, color = theme.colors.textSecondary)
            Spacer(Modifier.height(12.dp))
        }
        Text(
            text = title,
            color = theme.colors.textPrimary,
            fontSize = theme.type.listTitle,
            fontWeight = FontWeight.Medium,
            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
        )
        if (detail != null) {
            Spacer(Modifier.height(8.dp))
            Text(
                text = detail,
                color = theme.colors.textSecondary,
                fontSize = theme.type.body,
                textAlign = androidx.compose.ui.text.style.TextAlign.Center,
            )
        }
        if (actionLabel != null && onAction != null) {
            Spacer(Modifier.height(20.dp))
            Box(
                modifier = Modifier
                    .heightIn(min = theme.dimens.touchTarget)
                    .clickable(role = Role.Button, onClick = onAction)
                    .padding(horizontal = 16.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = actionLabel,
                    color = theme.colors.accent,
                    fontSize = theme.type.body,
                    fontWeight = FontWeight.SemiBold,
                )
            }
        }
    }
}
