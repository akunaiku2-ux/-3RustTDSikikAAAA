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
