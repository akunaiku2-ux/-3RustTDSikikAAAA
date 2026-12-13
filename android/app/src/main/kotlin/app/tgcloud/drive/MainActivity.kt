package app.tgcloud.drive

import android.app.Activity
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.Gravity
import android.view.View
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.concurrent.Executor
import uniffi.tg_core.LocalStorageStatus
import uniffi.tg_core.prepareLocalStorage

class MainActivity : Activity() {
    // The pinned core coroutine jar does not install an Android Main dispatcher.
    private val mainHandler = Handler(Looper.getMainLooper())
    private val main = Executor { task -> check(mainHandler.post(task)) }.asCoroutineDispatcher()
    private val scope = CoroutineScope(SupervisorJob() + main)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val notice = TextView(this).apply {
            gravity = Gravity.CENTER
            setText(R.string.storage_opening)
        }
        val queueSummary = TextView(this).apply {
            gravity = Gravity.CENTER
            visibility = View.GONE
        }
        val inset = (24 * resources.displayMetrics.density).toInt()
        val panel = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            setPadding(inset, inset, inset, inset)
            addView(notice)
            addView(queueSummary, LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = inset })
        }
        setContentView(ScrollView(this).apply {
            isFillViewport = true
            addView(panel)
        })
        scope.launch {
            val summary = when (withContext(Dispatchers.IO) { openStorage() }) {
                LocalStorageStatus.READY_EMPTY -> R.string.queue_empty
                LocalStorageStatus.READY_QUEUED -> R.string.queue_queued
                LocalStorageStatus.READY_PREVIOUSLY_RUNNING -> R.string.queue_previously_running
                LocalStorageStatus.READY_SOURCE_BLOCKED -> R.string.queue_source_blocked
                LocalStorageStatus.READY_NEEDS_REVIEW -> R.string.queue_needs_review
                LocalStorageStatus.READY_COMPLETED -> R.string.queue_completed
                LocalStorageStatus.UNAVAILABLE -> null
            }
            if (summary == null) {
                notice.setText(R.string.storage_unavailable)
            } else {
                notice.setText(R.string.storage_ready)
                queueSummary.setText(summary)
                queueSummary.visibility = View.VISIBLE
            }
        }
    }

    private suspend fun openStorage(): LocalStorageStatus = try {
        prepareLocalStorage(getDatabasePath("offline.db").apply {
            parentFile?.mkdirs()
        }.absolutePath)
    } catch (_: LinkageError) {
        LocalStorageStatus.UNAVAILABLE
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }
}
