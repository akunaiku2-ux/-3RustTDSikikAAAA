package app.tgcloud.drive

import uniffi.tg_core.FolderPruneOutcome
import uniffi.tg_core.FolderPruneResult
import uniffi.tg_core.pruneEmptyFolders
import java.io.File

/** The one account/room this build can address; both identifiers must be positive. */
object StoragePrune {
    const val ACCOUNT = 1L
    const val ROOM = 2L

    /** Written next to the database so the emulator smoke can read the real outcome. */
    fun marker(database: File): File = File(database.parentFile, "prune-status.txt")

    /**
     * Prune empty nested folders for the offline scope. Files are never deleted,
     * moved or re-parented, so a no-op or a failure is harmless.
     */
    suspend fun prune(database: File): FolderPruneResult {
        val result = try {
            pruneEmptyFolders(database.absolutePath, ACCOUNT, ROOM)
        } catch (_: LinkageError) {
            FolderPruneResult(FolderPruneOutcome.UNAVAILABLE, 0u, 0u)
        }
        // The marker records only counters and an outcome name: no path, title or account.
        runCatching {
            marker(database).writeText(
                "outcome=${result.outcome.name.lowercase()} " +
                    "removed=${result.foldersRemoved} " +
                    "inconsistent=${result.inconsistentFolders}\n",
            )
        }
        return result
    }
}
