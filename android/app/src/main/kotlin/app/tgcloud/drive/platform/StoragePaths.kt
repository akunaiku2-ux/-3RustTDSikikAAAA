package app.tgcloud.drive.platform

import android.content.Context
import java.io.File

/**
 * The single place that decides where the private SQLite file lives. Kept in Kotlin
 * because it depends on the Android app data directory; Rust only receives an absolute
 * path and must never be given a shared-storage location.
 */
class StoragePaths(context: Context) {
    private val dir: File = File(context.noBackupFilesDir, "core")

    val databasePath: String

    init {
        // noBackupFilesDir keeps the queue out of Android auto-backup; create it once
        // and fail loudly only through the Rust status if it cannot be used.
        dir.mkdirs()
        databasePath = File(dir, "offline.db").absolutePath
    }
}
