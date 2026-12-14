package app.tgcloud.drive

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import app.tgcloud.drive.design.LocalTgColors
import app.tgcloud.drive.design.LocalTgTypography
import app.tgcloud.drive.design.TgCloudTheme
import app.tgcloud.drive.design.TgLikeButton

/** Result states of the read-only local file probe; text lives in string resources. */
internal sealed interface ProbeState {
    data object Hint : ProbeState
    data object Cancelled : ProbeState
    data object Reading : ProbeState
    data class Readable(val bytes: Int) : ProbeState
    data object TooLarge : ProbeState
    data object Unreadable : ProbeState
    data object PickerUnavailable : ProbeState
}

/**
 * The offline bootstrap screen: storage status, offline queue summary, retry and
 * the read-only file probe. Strings and visibility rules are unchanged from the
 * platform-widget version so the F4 smoke assertions keep guarding this screen.
 */
@Composable
internal fun StorageStartupScreen(
    noticeRes: Int,
    summaryRes: Int?,
    pruneText: String?,
    retryVisible: Boolean,
    onRetry: () -> Unit,
    pickEnabled: Boolean,
    onPick: () -> Unit,
    probe: ProbeState,
) {
    TgCloudTheme {
        val colors = LocalTgColors.current
        val typography = LocalTgTypography.current
        BoxWithConstraints(
            Modifier
                .fillMaxSize()
                .background(colors.background)
                .windowInsetsPadding(WindowInsets.systemBars),
        ) {
            val viewport = maxHeight
            Column(
                Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState()),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                // Viewport-minimum inner column reproduces the old fillViewport
                // centering while still scrolling when the font scale grows.
                Column(
                    Modifier
                        .fillMaxWidth()
                        .heightIn(min = viewport)
                        .padding(24.dp),
                    verticalArrangement = Arrangement.Center,
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    // Short viewports (landscape) drop the branding so the
                    // probe hint stays above the fold without scrolling,
                    // matching the platform screen the smoke asserts on.
                    if (viewport >= 480.dp) {
                        Image(
                            painter = painterResource(R.drawable.ic_launcher),
                            contentDescription = null,
                            modifier = Modifier.size(64.dp),
                        )
                        Spacer(Modifier.height(16.dp))
                        BasicText(stringResource(R.string.app_name), style = typography.title)
                        Spacer(Modifier.height(24.dp))
                    }
                    BasicText(
                        stringResource(noticeRes),
                        style = typography.body.copy(textAlign = TextAlign.Center),
                        modifier = Modifier.semantics {
                            liveRegion = LiveRegionMode.Polite
                        },
                    )
                    if (summaryRes != null) {
                        Spacer(Modifier.height(12.dp))
                        BasicText(
                            stringResource(summaryRes),
                            style = typography.body.copy(
                                color = colors.textSecondary,
                                textAlign = TextAlign.Center,
                            ),
                        )
                    }
                    if (pruneText != null) {
                        Spacer(Modifier.height(12.dp))
                        BasicText(
                            pruneText,
                            style = typography.caption.copy(textAlign = TextAlign.Center),
                            modifier = Modifier.semantics {
                                liveRegion = LiveRegionMode.Polite
                            },
                        )
                    }
                    if (retryVisible) {
                        Spacer(Modifier.height(24.dp))
                        TgLikeButton(
                            text = stringResource(R.string.storage_retry),
                            onClick = onRetry,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                    Spacer(Modifier.height(16.dp))
                    TgLikeButton(
                        text = stringResource(R.string.file_probe_pick),
                        onClick = onPick,
                        modifier = Modifier.fillMaxWidth(),
                        enabled = pickEnabled,
                    )
                    Spacer(Modifier.height(12.dp))
                    BasicText(
                        probeText(probe),
                        style = typography.caption.copy(textAlign = TextAlign.Center),
                        modifier = Modifier.semantics {
                            liveRegion = LiveRegionMode.Polite
                        },
                    )
                }
            }
        }
    }
}

@Composable
private fun probeText(probe: ProbeState): String = when (probe) {
    ProbeState.Hint -> stringResource(R.string.file_probe_hint)
    ProbeState.Cancelled -> stringResource(R.string.file_probe_cancelled)
    ProbeState.Reading -> stringResource(R.string.file_probe_reading)
    is ProbeState.Readable -> pluralStringResource(
        R.plurals.file_probe_readable,
        probe.bytes,
        probe.bytes,
    )
    ProbeState.TooLarge -> stringResource(R.string.file_probe_too_large)
    ProbeState.Unreadable -> stringResource(R.string.file_probe_unreadable)
    ProbeState.PickerUnavailable -> stringResource(R.string.file_probe_unavailable)
}
