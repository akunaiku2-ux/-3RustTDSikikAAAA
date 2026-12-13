package app.tgcloud.probe

import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.yield
import uniffi.probe_ffi.completedBytes
import uniffi.probe_ffi.liveReads
import uniffi.probe_ffi.pendingRead

suspend fun main(): Unit = coroutineScope {
    check(completedBytes(42L, 64L) == 42L)
    check(completedBytes(65L, 64L) == -1L)
    repeat(4) {
        val read = launch {
            pendingRead()
            error("the test source must remain pending")
        }
        try {
            withTimeout(4_000) {
                while (liveReads() == 0U) yield()
            }
            check(liveReads() == 1U)
        } finally {
            read.cancelAndJoin()
        }
        check(read.isCancelled && liveReads() == 0U)
    }
}
