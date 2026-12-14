package app.tgcloud.drive.data

import app.tgcloud.drive.platform.StoragePaths
import kotlinx.coroutines.withContext
import kotlinx.coroutines.Dispatchers
import uniffi.tg_core.LocalStorageStatus
import uniffi.tg_core.OfflineCounts
import uniffi.tg_core.prepareLocalStorage
import uniffi.tg_core.readOfflineCounts

/**
 * Owns the only bridge to Rust storage. Kotlin does no transfer logic: it asks Rust to
 * open the private database and read redacted counts. Values are passed through as-is so
 * the UI can never show a number Rust did not produce.
 */
class OfflineRepository(private val paths: StoragePaths) {

    sealed interface Storage {
        data class Ready(val counts: OfflineCounts) : Storage
        data object Unavailable : Storage
        data object UnsupportedSchema : Storage
    }

    suspend fun open(): Storage = withContext(Dispatchers.IO) {
        val status = try {
            prepareLocalStorage(paths.databasePath)
        } catch (_: LinkageError) {
            return@withContext Storage.Unavailable
        } catch (_: Exception) {
            // The bridge reports typed status; unknown failures must not crash the UI.
            return@withContext Storage.Unavailable
        }
        when (status) {
            LocalStorageStatus.UNAVAILABLE -> Storage.Unavailable
            LocalStorageStatus.UNSUPPORTED_SCHEMA -> Storage.UnsupportedSchema
            else -> Storage.Ready(readCounts())
        }
    }

    suspend fun refreshCounts(): OfflineCounts? = withContext(Dispatchers.IO) {
        try {
            readCounts().takeIf { it.statsAvailable }
        } catch (_: LinkageError) {
            null
        } catch (_: Exception) {
            null
        }
    }

    private suspend fun readCounts(): OfflineCounts = readOfflineCounts(paths.databasePath)
}
