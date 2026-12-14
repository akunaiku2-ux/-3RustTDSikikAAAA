package app.tgcloud.drive.ui

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tgcloud.drive.data.OfflineRepository
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import uniffi.tg_core.OfflineCounts

/** Immutable screen state; the ViewModel only maps Rust results into it. */
data class HomeState(
    val opening: Boolean = true,
    val storage: StorageKind = StorageKind.Opening,
    val counts: OfflineCounts? = null,
)

enum class StorageKind { Opening, Ready, Unavailable, UnsupportedSchema }

/**
 * Holds no transfer rules. It asks the repository to open storage on creation and on an
 * explicit retry; concurrent retries are ignored so two opens cannot race the database.
 */
class HomeViewModel(private val repository: OfflineRepository) : ViewModel() {
    private val mutable = MutableStateFlow(HomeState())
    val state: StateFlow<HomeState> = mutable.asStateFlow()
    private var running = false

    init {
        open()
    }

    fun retry() = open()

    private fun open() {
        if (running) return
        running = true
        mutable.value = mutable.value.copy(opening = true)
        viewModelScope.launch {
            mutable.value = storageStateFor(repository.open())
            running = false
        }
    }
}

/**
 * Maps a repository result to the screen state. It is a pure function so the mapping is
 * unit-tested on the JVM without a ViewModel, a dispatcher or the native library.
 */
fun storageStateFor(storage: OfflineRepository.Storage): HomeState = when (storage) {
    is OfflineRepository.Storage.Ready -> HomeState(
        opening = false,
        storage = StorageKind.Ready,
        counts = storage.counts,
    )
    OfflineRepository.Storage.Unavailable -> HomeState(
        opening = false,
        storage = StorageKind.Unavailable,
    )
    OfflineRepository.Storage.UnsupportedSchema -> HomeState(
        opening = false,
        storage = StorageKind.UnsupportedSchema,
    )
}

/** Filter chips. Index 0 is "Semua"; the last chip is the Transfer view. */
const val FILTER_ALL = 0

/** Which chip the top bar and drawer point at for the transfer summary. */
const val TRANSFERS_TAB = 6

/** One row of the redacted queue summary, in display order. */
data class QueueRow(val label: String, val count: Long)

/**
 * Maps the redacted counts to the five queue rows shown on the Transfer tab and under the
 * home list. Labels are the exact strings the emulator smoke test asserts on screen.
 */
fun queueRows(counts: OfflineCounts): List<QueueRow> = listOf(
    QueueRow("Menunggu", counts.ready.toLong()),
    QueueRow("Berjalan (terakhir tercatat)", counts.running.toLong()),
    QueueRow("Selesai", counts.done.toLong()),
    QueueRow("Perlu tinjauan", counts.needsReview.toLong()),
    QueueRow("Sumber perlu diperbaiki", counts.sourceBlocked.toLong()),
)

/** True when the database could not be read; the Transfer tab must say so, not show zeros. */
fun transferStatsUnavailable(counts: OfflineCounts?): Boolean = counts == null || !counts.statsAvailable

/** Label of a category chip (Video..Arsip) that has no file data behind it yet, or null. */
fun unsupportedFilterLabel(filter: Int): String? =
    if (filter in 1..5) FILTER_LABELS.getOrNull(filter) else null

val FILTER_LABELS = listOf("Semua", "Video", "Foto", "Dokumen", "Audio", "Arsip", "Transfer")

/** Which content view a filter chip opens. */
enum class HomeSection { All, Category, Transfers }

fun sectionForFilter(filter: Int): HomeSection = when (filter) {
    FILTER_ALL -> HomeSection.All
    TRANSFERS_TAB -> HomeSection.Transfers
    else -> HomeSection.Category
}

/** Drawer key highlighted for a filter chip; the category chips belong to the home list. */
fun drawerKeyForFilter(filter: Int): String = when (sectionForFilter(filter)) {
    HomeSection.Transfers -> "transfers"
    else -> "spaces"
}
