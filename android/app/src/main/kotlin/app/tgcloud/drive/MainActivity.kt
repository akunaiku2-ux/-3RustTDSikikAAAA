package app.tgcloud.drive

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.Gravity
import android.view.View
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.concurrent.Executor
import uniffi.tg_core.LocalStorageStatus
import uniffi.tg_core.localQueueCounts
import uniffi.tg_core.prepareLocalStorage

class MainActivity : Activity() {
    // The pinned core coroutine jar does not install an Android Main dispatcher.
    private val mainHandler = Handler(Looper.getMainLooper())
    private val main = Executor { task -> check(mainHandler.post(task)) }.asCoroutineDispatcher()
    private val scope = CoroutineScope(SupervisorJob() + main)

    private lateinit var storageNotice: TextView
    private lateinit var queueSummary: TextView
    private lateinit var queueCounts: TextView
    private lateinit var retryStorageButton: Button
    private var openingStorage = false

    private lateinit var pickerButton: Button
    private lateinit var probeStatus: TextView
    private var pickerPending = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        storageNotice = TextView(this).apply {
            gravity = Gravity.CENTER
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }
        queueSummary = TextView(this).apply {
            gravity = Gravity.CENTER
            visibility = View.GONE
        }
        queueCounts = TextView(this).apply {
            gravity = Gravity.CENTER
            visibility = View.GONE
        }
        retryStorageButton = Button(this).apply {
            setText(R.string.storage_retry)
            setAllCaps(false)
            visibility = View.GONE
            setOnClickListener { refreshStorage() }
        }
        pickerPending = savedInstanceState?.getBoolean(PICKER_PENDING) == true
        pickerButton = Button(this).apply {
            setText(R.string.file_probe_pick)
            setAllCaps(false)
            isEnabled = !pickerPending
            setOnClickListener { openFilePicker() }
        }
        probeStatus = TextView(this).apply {
            gravity = Gravity.CENTER
            setText(R.string.file_probe_hint)
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }
        val inset = (24 * resources.displayMetrics.density).toInt()
        val panel = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            setPadding(inset, inset, inset, inset)
            addView(storageNotice)
            addView(queueSummary, LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = inset })
            addView(queueCounts, LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = inset / 2 })
            addView(retryStorageButton, LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = inset })
            addView(pickerButton, LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = inset })
            addView(probeStatus)
        }
        setContentView(ScrollView(this).apply {
            isFillViewport = true
            addView(panel)
        })
        refreshStorage()
    }

    private fun refreshStorage() {
        if (openingStorage) return
        openingStorage = true
        retryStorageButton.visibility = View.GONE
        queueSummary.visibility = View.GONE
        queueCounts.visibility = View.GONE
        storageNotice.setText(R.string.storage_opening)
        scope.launch {
            try {
                val status = try {
                    withContext(Dispatchers.IO) { openStorage() }
                } catch (cancelled: CancellationException) {
                    throw cancelled
                } catch (_: Exception) {
                    LocalStorageStatus.UNAVAILABLE
                }
                val summary = when (status) {
                    LocalStorageStatus.READY_EMPTY -> R.string.queue_empty
                    LocalStorageStatus.READY_QUEUED -> R.string.queue_queued
                    LocalStorageStatus.READY_PREVIOUSLY_RUNNING -> R.string.queue_previously_running
                    LocalStorageStatus.READY_SOURCE_BLOCKED -> R.string.queue_source_blocked
                    LocalStorageStatus.READY_NEEDS_REVIEW -> R.string.queue_needs_review
                    LocalStorageStatus.READY_COMPLETED -> R.string.queue_completed
                    LocalStorageStatus.UNAVAILABLE, LocalStorageStatus.UNSUPPORTED_SCHEMA -> null
                }
                val counts = if (summary == null) null else try {
                    withContext(Dispatchers.IO) { loadQueueCounts() }
                } catch (cancelled: CancellationException) {
                    throw cancelled
                } catch (_: Exception) {
                    null
                }
                when {
                    status == LocalStorageStatus.UNSUPPORTED_SCHEMA -> {
                        storageNotice.setText(R.string.storage_unsupported_schema)
                    }
                    summary == null -> {
                        storageNotice.setText(R.string.storage_unavailable)
                        retryStorageButton.visibility = View.VISIBLE
                    }
                    else -> {
                        storageNotice.setText(R.string.storage_ready)
                        queueSummary.setText(summary)
                        queueSummary.visibility = View.VISIBLE
                        if (counts != null) {
                            queueCounts.text = getString(
                                R.string.queue_counts,
                                counts.queued,
                                counts.previouslyRunning,
                                counts.completed,
                                counts.needsReview,
                                counts.sourceBlocked,
                            )
                            queueCounts.visibility = View.VISIBLE
                        }
                    }
                }
            } finally {
                openingStorage = false
            }
        }
    }

    // Activity's platform API avoids adding AndroidX just for this one temporary grant.
    @Suppress("DEPRECATION")
    private fun openFilePicker() {
        pickerPending = true
        pickerButton.isEnabled = false
        try {
            startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE)
                type = "*/*"
                putExtra(Intent.EXTRA_LOCAL_ONLY, true)
            }, PICK_FILE)
        } catch (_: ActivityNotFoundException) {
            pickerPending = false
            pickerButton.isEnabled = true
            probeStatus.setText(R.string.file_probe_unavailable)
        }
    }

    @Deprecated("Required by the platform Activity result API used for ACTION_OPEN_DOCUMENT.")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode != PICK_FILE) return
        pickerPending = false
        if (resultCode != RESULT_OK) {
            pickerButton.isEnabled = true
            probeStatus.setText(R.string.file_probe_cancelled)
            return
        }
        val uri = data?.data
        if (uri == null) {
            pickerButton.isEnabled = true
            probeStatus.setText(R.string.file_probe_unreadable)
            return
        }
        probeStatus.setText(R.string.file_probe_reading)
        scope.launch {
            when (val result = probeSelectedFile(contentResolver, uri)) {
                is FileProbe.Readable -> probeStatus.text = resources.getQuantityString(
                    R.plurals.file_probe_readable, result.bytes, result.bytes,
                )
                FileProbe.TooLarge -> probeStatus.setText(R.string.file_probe_too_large)
                FileProbe.Unreadable -> probeStatus.setText(R.string.file_probe_unreadable)
            }
            pickerButton.isEnabled = true
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean(PICKER_PENDING, pickerPending)
    }

    private fun localDatabasePath(): String = getDatabasePath("offline.db").apply {
        parentFile?.mkdirs()
    }.absolutePath

    private suspend fun openStorage(): LocalStorageStatus = try {
        prepareLocalStorage(localDatabasePath())
    } catch (_: LinkageError) {
        LocalStorageStatus.UNAVAILABLE
    }

    private suspend fun loadQueueCounts() = try {
        localQueueCounts(localDatabasePath())
    } catch (_: LinkageError) {
        null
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
