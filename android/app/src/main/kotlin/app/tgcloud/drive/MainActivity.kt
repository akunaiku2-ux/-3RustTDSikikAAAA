package app.tgcloud.drive

import android.content.ActivityNotFoundException
import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import uniffi.tg_core.FolderPruneOutcome
import uniffi.tg_core.LocalStorageStatus
import uniffi.tg_core.prepareLocalStorage

class MainActivity : ComponentActivity() {
    // kotlinx-coroutines-android installs the Main dispatcher; the scope is
    // cancelled with the Activity so no coroutine outlives it.
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)

    private var openingStorage = false
    private var pickerPending = false

    private var noticeRes by mutableStateOf(R.string.storage_opening)
    private var summaryRes by mutableStateOf<Int?>(null)
    private var pruneText by mutableStateOf<String?>(null)
    private var retryVisible by mutableStateOf(false)
    private var pickEnabled by mutableStateOf(true)
    private var probe by mutableStateOf<ProbeState>(ProbeState.Hint)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        pickerPending = savedInstanceState?.getBoolean(PICKER_PENDING) == true
        pickEnabled = !pickerPending
        setContent {
            StorageStartupScreen(
                noticeRes = noticeRes,
                summaryRes = summaryRes,
                pruneText = pruneText,
                retryVisible = retryVisible,
                onRetry = ::refreshStorage,
                pickEnabled = pickEnabled,
                onPick = ::openFilePicker,
                probe = probe,
            )
        }
        refreshStorage()
    }

    private fun refreshStorage() {
        if (openingStorage) return
        openingStorage = true
        retryVisible = false
        summaryRes = null
        pruneText = null
        noticeRes = R.string.storage_opening
        scope.launch {
            val status = withContext(Dispatchers.IO) { openStorage() }
            val summary = when (status) {
                LocalStorageStatus.READY_EMPTY -> R.string.queue_empty
                LocalStorageStatus.READY_QUEUED -> R.string.queue_queued
                LocalStorageStatus.READY_PREVIOUSLY_RUNNING -> R.string.queue_previously_running
                LocalStorageStatus.READY_SOURCE_BLOCKED -> R.string.queue_source_blocked
                LocalStorageStatus.READY_NEEDS_REVIEW -> R.string.queue_needs_review
                LocalStorageStatus.READY_COMPLETED -> R.string.queue_completed
                LocalStorageStatus.UNAVAILABLE, LocalStorageStatus.UNSUPPORTED_SCHEMA -> null
            }
            openingStorage = false
            when {
                status == LocalStorageStatus.UNSUPPORTED_SCHEMA -> {
                    noticeRes = R.string.storage_unsupported_schema
                }
                summary == null -> {
                    noticeRes = R.string.storage_unavailable
                    retryVisible = true
                }
                else -> {
                    noticeRes = R.string.storage_ready
                    summaryRes = summary
                    runPrune()
                }
            }
        }
    }

    // The prune runs after the storage probes so a failed prune cannot hide a
    // storage problem, and it is the only place the app deletes anything.
    private fun runPrune() {
        scope.launch {
            val database = databaseFile()
            val result = withContext(Dispatchers.IO) { StoragePrune.prune(database) }
            pruneText = when (result.outcome) {
                FolderPruneOutcome.PRUNED -> {
                    if (result.foldersRemoved == 0u) {
                        getString(R.string.prune_none)
                    } else {
                        resources.getQuantityString(
                            R.plurals.prune_removed,
                            result.foldersRemoved.toInt(),
                            result.foldersRemoved.toInt(),
                        )
                    }
                }
                FolderPruneOutcome.INVALID_SCOPE -> getString(R.string.prune_invalid_scope)
                // A schema or database problem is already reported by the storage
                // notice; the prune line stays hidden instead of repeating it.
                FolderPruneOutcome.UNSUPPORTED_SCHEMA,
                FolderPruneOutcome.UNAVAILABLE,
                -> null
            }
        }
    }

    // The local-only extra is not part of the standard result contract, so the
    // probe keeps the platform result API that the F4 smoke flow documents.
    @Suppress("DEPRECATION")
    private fun openFilePicker() {
        pickerPending = true
        pickEnabled = false
        try {
            startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE)
                type = "*/*"
                putExtra(Intent.EXTRA_LOCAL_ONLY, true)
            }, PICK_FILE)
        } catch (_: ActivityNotFoundException) {
            pickerPending = false
            pickEnabled = true
            probe = ProbeState.PickerUnavailable
        }
    }

    @Deprecated("Required by the platform Activity result API used for ACTION_OPEN_DOCUMENT.")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode != PICK_FILE) return
        pickerPending = false
        if (resultCode != RESULT_OK) {
            pickEnabled = true
            probe = ProbeState.Cancelled
            return
        }
        val uri = data?.data
        if (uri == null) {
            pickEnabled = true
            probe = ProbeState.Unreadable
            return
        }
        probe = ProbeState.Reading
        scope.launch {
            probe = when (val result = probeSelectedFile(contentResolver, uri)) {
                is FileProbe.Readable -> ProbeState.Readable(result.bytes)
                FileProbe.TooLarge -> ProbeState.TooLarge
                FileProbe.Unreadable -> ProbeState.Unreadable
            }
            pickEnabled = true
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean(PICKER_PENDING, pickerPending)
    }

    private fun databaseFile(): File = getDatabasePath("offline.db").apply {
        parentFile?.mkdirs()
    }

    private fun localDatabasePath(): String = databaseFile().absolutePath

    private suspend fun openStorage(): LocalStorageStatus = try {
        prepareLocalStorage(localDatabasePath())
    } catch (_: LinkageError) {
        LocalStorageStatus.UNAVAILABLE
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }

    private companion object {
        const val PICK_FILE = 17
        const val PICKER_PENDING = "picker-pending"
    }
}
