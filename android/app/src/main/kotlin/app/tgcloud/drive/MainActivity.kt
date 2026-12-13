package app.tgcloud.drive

import android.app.Activity
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.Gravity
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
        setContentView(notice)
        scope.launch {
            val status = withContext(Dispatchers.IO) { openStorage() }
            val message = when (status) {
                LocalStorageStatus.READY -> R.string.storage_ready
                LocalStorageStatus.UNAVAILABLE -> R.string.storage_unavailable
            }
            notice.setText(message)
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
