package app.tgcloud.drive.ui

import app.tgcloud.drive.data.OfflineRepository
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.tg_core.OfflineCounts

/**
 * JVM tests for the mapping between Rust storage results and the Compose screen state.
 * The expected subtitle strings are the same labels the emulator smoke test asserts, so
 * a wording change is caught here before it reaches the device job. No Android runtime,
 * ViewModel or dispatcher is needed: every tested function is pure Kotlin.
 */
class HomeStateTest {

    private fun counts(
        ready: UInt = 0u,
        running: UInt = 0u,
        done: UInt = 0u,
        needsReview: UInt = 0u,
        sourceBlocked: UInt = 0u,
        doneBytes: ULong = 0u,
        statsAvailable: Boolean = true,
    ) = OfflineCounts(
        ready = ready,
        running = running,
        done = done,
        needsReview = needsReview,
        sourceBlocked = sourceBlocked,
        doneBytes = doneBytes,
        statsAvailable = statsAvailable,
    )

    @Test
    fun readyStateCarriesCountsAndStopsOpening() {
        val value = counts(ready = 2u, done = 3u, doneBytes = 2048u)

        val state = storageStateFor(OfflineRepository.Storage.Ready(value))

        assertFalse(state.opening)
        assertEquals(StorageKind.Ready, state.storage)
        assertEquals(value, state.counts)
        assertEquals("Penyimpanan siap · Telegram nonaktif", subtitleFor(state))
    }

    @Test
    fun unavailableStateHasNoCounts() {
        val state = storageStateFor(OfflineRepository.Storage.Unavailable)

        assertFalse(state.opening)
        assertEquals(StorageKind.Unavailable, state.storage)
        assertNull(state.counts)
        assertEquals("Penyimpanan tidak tersedia", subtitleFor(state))
    }

    @Test
    fun unsupportedSchemaIsDistinctFromUnavailable() {
        val state = storageStateFor(OfflineRepository.Storage.UnsupportedSchema)

        assertFalse(state.opening)
        assertEquals(StorageKind.UnsupportedSchema, state.storage)
        assertNull(state.counts)
        assertEquals("Format database tidak didukung", subtitleFor(state))
    }

    @Test
    fun openingStateIsTheInitialDefault() {
        val state = HomeState()

        assertTrue(state.opening)
        assertEquals(StorageKind.Opening, state.storage)
        assertNull(state.counts)
        assertEquals("Membuka penyimpanan…", subtitleFor(state))
    }

    @Test
    fun noCountsIsAllZeroAndMarksStatsUnavailable() {
        val value = noCounts()

        assertEquals(0, value.ready.toInt())
        assertEquals(0, value.running.toInt())
        assertEquals(0, value.done.toInt())
        assertEquals(0, value.needsReview.toInt())
        assertEquals(0, value.sourceBlocked.toInt())
        assertEquals(0L, value.doneBytes.toLong())
        assertFalse(value.statsAvailable)
    }

    @Test
    fun formatBytesMatchesTheDisplayedUnits() {
        assertEquals("0 B", formatBytes(0))
        assertEquals("0 B", formatBytes(-1))
        assertEquals("512 B", formatBytes(512))
        assertEquals("1023 B", formatBytes(1023))
        assertEquals("1.0 KB", formatBytes(1024))
        assertEquals("1.5 KB", formatBytes(1536))
        assertEquals("1.0 MB", formatBytes(1024L * 1024))
        assertEquals("2.5 GB", formatBytes(5L * 512 * 1024 * 1024))
        assertEquals("5.0 TB", formatBytes(5L * 1024 * 1024 * 1024 * 1024))
    }

    @Test
    fun transfersTabIsTheLastFilterChip() {
        // The top-bar Transfer action selects the chip at TRANSFERS_TAB; the filter labels
        // are a private list, so this pins the constant the screen and smoke test rely on.
        assertEquals(6, TRANSFERS_TAB)
    }

    @Test
    fun drawerItemsKeepFutureFeaturesDisabled() {
        val byKey = DrawerItems.associateBy { it.key }

        assertEquals("Ruang Penyimpanan", byKey.getValue("spaces").label)
        assertTrue(byKey.getValue("spaces").enabled)
        assertTrue(byKey.getValue("transfers").enabled)
        for (key in listOf("backup", "foldersync", "torrent", "vault", "bots")) {
            assertFalse("$key must stay disabled until its feature exists", byKey.getValue(key).enabled)
        }
    }
}
