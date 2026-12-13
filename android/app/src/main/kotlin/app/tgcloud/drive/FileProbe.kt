package app.tgcloud.drive

import android.content.ContentResolver
import android.net.Uri
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import java.io.IOException

private const val MAX_PROBE_BYTES = 16 * 1024 * 1024

internal sealed interface FileProbe {
    data class Readable(val bytes: Int) : FileProbe
    data object TooLarge : FileProbe
    data object Unreadable : FileProbe
}

// A read-only probe. Do not trust provider size metadata, keep URI grants, open a
// path, write a cache copy, or hold either the content or URI after this call.
internal suspend fun probeSelectedFile(resolver: ContentResolver, uri: Uri): FileProbe =
    withContext(Dispatchers.IO) {
        if (uri.scheme != ContentResolver.SCHEME_CONTENT) return@withContext FileProbe.Unreadable
        try {
            resolver.openInputStream(uri)?.use { stream ->
                val buffer = ByteArray(32 * 1024)
                var total = 0
                while (total < MAX_PROBE_BYTES) {
                    ensureActive()
                    val read = stream.read(buffer, 0, minOf(buffer.size, MAX_PROBE_BYTES - total))
                    if (read < 0) return@withContext FileProbe.Readable(total)
                    if (read == 0) return@withContext FileProbe.Unreadable
                    total += read
                }
                ensureActive()
                if (stream.read() < 0) FileProbe.Readable(total) else FileProbe.TooLarge
            } ?: FileProbe.Unreadable
        } catch (_: IOException) {
            FileProbe.Unreadable
        } catch (_: SecurityException) {
            FileProbe.Unreadable
        } catch (_: IllegalArgumentException) {
            FileProbe.Unreadable
        }
    }
