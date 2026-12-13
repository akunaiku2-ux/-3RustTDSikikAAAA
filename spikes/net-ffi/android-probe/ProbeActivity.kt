package app.tgcloud.probe

import android.app.Activity
import android.os.Bundle
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import uniffi.probe_ffi.completedBytes
import uniffi.probe_ffi.pendingRead

// A build-only entry point gives R8 reachable suspend calls to retain.
class ProbeActivity : Activity() {
    private val calls = CoroutineScope(Dispatchers.Default)

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        calls.launch {
            check(completedBytes(2, 4) == 2L)
            pendingRead()
        }
    }

    override fun onDestroy() {
        calls.cancel()
        super.onDestroy()
    }
}
