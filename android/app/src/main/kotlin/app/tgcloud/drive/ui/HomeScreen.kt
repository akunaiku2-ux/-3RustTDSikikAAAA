package app.tgcloud.drive.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.tgcloud.drive.design.DrawerItem
import app.tgcloud.drive.design.FileKind
import app.tgcloud.drive.design.FileQueueStatus
import app.tgcloud.drive.design.SpaceStatus
import app.tgcloud.drive.design.TgDivider
import app.tgcloud.drive.design.TgDrawer
import app.tgcloud.drive.design.TgFab
import app.tgcloud.drive.design.TgFileRow
import app.tgcloud.drive.design.TgFilterRow
import app.tgcloud.drive.design.TgIconAction
import app.tgcloud.drive.design.TgMessageState
import app.tgcloud.drive.design.TgSectionHeader
import app.tgcloud.drive.design.TgSpaceRow
import app.tgcloud.drive.design.TgTheme
import app.tgcloud.drive.design.TgTopBar
import uniffi.tg_core.OfflineCounts
import java.util.Locale

/**
 * Home screen: storage list, filter tabs, drawer and FAB, filled only with values from
 * Rust. No Telegram session exists in this build, so no room is invented; the list explains
 * what is missing instead of showing a fake drive.
 */
@Composable
fun HomeScreen(
    state: HomeState,
    theme: TgTheme,
    filter: Int,
    drawerOpen: Boolean,
    onFilter: (Int) -> Unit,
    onDrawer: (Boolean) -> Unit,
    onRetry: () -> Unit,
    onFab: () -> Unit,
) {
    Box(
        Modifier
            .fillMaxSize()
            .background(theme.colors.background),
    ) {
        Column(Modifier.fillMaxSize()) {
            TgTopBar(
                title = "TG Cloud",
                subtitle = subtitleFor(state),
                theme = theme,
                onNavigation = { onDrawer(true) },
                navigationGlyph = "☰",
                navigationDescription = "Buka menu",
                actions = {
                    TgIconAction(
                        glyph = "⭳",
                        description = "Transfer",
                        theme = theme,
                        onClick = { onFilter(TRANSFERS_TAB) },
                    )
                },
            )
            TgDivider(theme)
            TgFilterRow(
                filters = FILTER_LABELS,
                selected = filter,
                theme = theme,
                onSelect = onFilter,
            )
            Box(Modifier.weight(1f)) {
                when {
                    state.opening -> LoadingView(theme)
                    state.storage == StorageKind.Unavailable -> TgMessageState(
                        title = "Penyimpanan lokal tidak dapat dibuka.",
                        detail = "Tidak ada percobaan koneksi. Data lokal tidak direset.",
                        glyph = "⚠",
                        theme = theme,
                        actionLabel = "Coba lagi",
                        onAction = onRetry,
                    )
                    state.storage == StorageKind.UnsupportedSchema -> TgMessageState(
                        title = "Format database lokal tidak dikenali.",
                        detail = "Gunakan versi aplikasi yang kompatibel. Data tidak dihapus.",
                        glyph = "⛔",
                        theme = theme,
                    )
                    sectionForFilter(filter) == HomeSection.Transfers ->
                        TransfersView(state.counts, theme)
                    sectionForFilter(filter) == HomeSection.Category ->
                        CategoryEmptyView(unsupportedFilterLabel(filter), theme)
                    else -> StorageList(state.counts ?: noCounts(), theme)
                }
            }
        }
        Box(
            modifier = Modifier
                .align(Alignment.BottomEnd)
                .padding(16.dp),
        ) {
            TgFab(glyph = "+", description = "Impor", theme = theme, onClick = onFab)
        }
        if (drawerOpen) {
            Box(
                Modifier
                    .fillMaxSize()
                    .background(Color(0x66000000))
                    .clickable(onClick = { onDrawer(false) })
                    .semantics { contentDescription = "Tutup menu" },
            )
            TgDrawer(
                accountLabel = "Belum masuk",
                maskedAccount = "Akun Telegram belum terhubung",
                items = DrawerItems,
                selected = drawerKeyForFilter(filter),
                theme = theme,
                onSelect = { item ->
                    when (item.key) {
                        "spaces" -> onFilter(FILTER_ALL)
                        "transfers" -> onFilter(TRANSFERS_TAB)
                        else -> Unit
                    }
                    onDrawer(false)
                },
            )
        }
    }
}

val DrawerItems = listOf(
    DrawerItem("spaces", "Ruang Penyimpanan", "▣"),
    DrawerItem("transfers", "Transfer", "⇅"),
    DrawerItem("backup", "Backup Otomatis", "↻", enabled = false),
    DrawerItem("foldersync", "Sinkron Folder", "⇄", enabled = false),
    DrawerItem("torrent", "Torrent & Tautan", "⛓", enabled = false),
    DrawerItem("vault", "Brankas", "◆", enabled = false),
    DrawerItem("bots", "Kesehatan Bot", "◎", enabled = false),
    DrawerItem("cache", "Cache & Penyimpanan", "▤"),
    DrawerItem("settings", "Pengaturan", "⚙"),
    DrawerItem("about", "Tentang & Bantuan", "ⓘ"),
)

@Composable
private fun LoadingView(theme: TgTheme) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        CircularProgressIndicator(color = theme.colors.accent)
    }
}

/**
 * The category chips have no file index behind them yet. This says so plainly instead of
 * showing an empty list that could be mistaken for "no files".
 */
@Composable
private fun CategoryEmptyView(category: String?, theme: TgTheme) {
    TgMessageState(
        title = "Belum ada ${category?.lowercase() ?: "berkas"} di perangkat ini.",
        detail = "Impor dan integrasi Telegram belum aktif, jadi daftar berkas per " +
            "kategori belum dapat diisi.",
        glyph = "◌",
        theme = theme,
    )
}

@Composable
private fun StorageList(counts: OfflineCounts, theme: TgTheme) {
    LazyColumn(Modifier.fillMaxSize()) {
        item { TgSectionHeader(text = "Ruangan", theme = theme) }
        if (counts.done.toInt() == 0) {
            item {
                Column(
                    Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 12.dp),
                ) {
                    Text(
                        text = "Belum ada ruang penyimpanan.",
                        color = theme.colors.textPrimary,
                        fontSize = theme.type.body,
                        fontWeight = FontWeight.Medium,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        text = "Hubungkan akun Telegram untuk membuat atau memilih ruang. " +
                            "Integrasi Telegram belum aktif di versi ini.",
                        color = theme.colors.textSecondary,
                        fontSize = theme.type.caption,
                    )
                }
            }
        } else {
            item {
                TgSpaceRow(
                    name = "Penyimpanan Pribadi",
                    preview = "${counts.done} berkas selesai · ${formatBytes(counts.doneBytes.toLong())}",
                    theme = theme,
                    badgeCount = (counts.ready + counts.needsReview + counts.sourceBlocked).toInt(),
                    status = when {
                        counts.needsReview.toInt() > 0 || counts.sourceBlocked.toInt() > 0 ->
                            SpaceStatus.NeedsReview
                        else -> SpaceStatus.None
                    },
                    onClick = {},
                )
            }
        }
        item { TgDivider(theme) }
        item { TgSectionHeader(text = "Antrean transfer", theme = theme) }
        item { QueueSummary(counts, theme) }
    }
}

@Composable
private fun TransfersView(counts: OfflineCounts?, theme: TgTheme) {
    LazyColumn(Modifier.fillMaxSize()) {
        item { TgSectionHeader(text = "Antrean transfer", theme = theme) }
        if (transferStatsUnavailable(counts)) {
            item {
                TgMessageState(
                    title = "Antrean tidak dapat dibaca.",
                    detail = "Buka ulang aplikasi untuk mencoba lagi.",
                    theme = theme,
                )
            }
            return@LazyColumn
        }
        val value = counts ?: noCounts()
        item { QueueSummary(value, theme) }
        if (value.done.toInt() > 0) {
            item { TgDivider(theme) }
            item {
                TgFileRow(
                    name = "Transfer selesai",
                    sizeLabel = formatBytes(value.doneBytes.toLong()),
                    kind = FileKind.Document,
                    theme = theme,
                    status = FileQueueStatus.Done,
                    caption = "${value.done} pekerjaan tercatat di perangkat ini",
                )
            }
        }
        item {
            Text(
                text = "Unggah dan unduh Telegram belum aktif di versi ini. Angka di atas " +
                    "berasal dari antrean lokal.",
                color = theme.colors.textSecondary,
                fontSize = theme.type.caption,
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
            )
        }
    }
}

@Composable
private fun QueueSummary(counts: OfflineCounts, theme: TgTheme) {
    if (!counts.statsAvailable) {
        TgMessageState(
            title = "Antrean tidak dapat dibaca.",
            detail = "Buka ulang aplikasi untuk mencoba lagi.",
            theme = theme,
        )
        return
    }
    val colors = listOf(
        theme.colors.textSecondary,
        theme.colors.accent,
        theme.colors.success,
        theme.colors.failure,
        theme.colors.warning,
    )
    Column(Modifier.fillMaxWidth()) {
        queueRows(counts).zip(colors).forEach { (row, color) ->
            val label = row.label
            val value = row.count.toInt()
            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = label,
                    color = theme.colors.textPrimary,
                    fontSize = theme.type.body,
                    modifier = Modifier.weight(1f),
                )
                Text(
                    text = value.toString(),
                    color = if (value != 0) color else theme.colors.textSecondary,
                    fontSize = theme.type.body,
                    fontWeight = FontWeight.SemiBold,
                )
            }
        }
    }
}

fun noCounts(): OfflineCounts = OfflineCounts(
    ready = 0u,
    running = 0u,
    done = 0u,
    needsReview = 0u,
    sourceBlocked = 0u,
    doneBytes = 0u,
    statsAvailable = false,
)

fun subtitleFor(state: HomeState): String = when (state.storage) {
    StorageKind.Opening -> "Membuka penyimpanan…"
    StorageKind.Ready -> "Penyimpanan siap · Telegram nonaktif"
    StorageKind.Unavailable -> "Penyimpanan tidak tersedia"
    StorageKind.UnsupportedSchema -> "Format database tidak didukung"
}

fun formatBytes(bytes: Long): String {
    if (bytes <= 0) return "0 B"
    val units = listOf("B", "KB", "MB", "GB", "TB")
    var value = bytes.toDouble()
    var unit = 0
    while (value >= 1024 && unit < units.lastIndex) {
        value /= 1024
        unit++
    }
    return if (unit == 0) {
        "${value.toLong()} ${units[unit]}"
    } else {
        String.format(Locale.US, "%.1f %s", value, units[unit])
    }
}
