package app.tgcloud.drive.design

import androidx.compose.ui.graphics.Color
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** JVM tests for the pure parts of the design system: theme choice and avatar colour. */
class ThemeTest {

    @Test
    fun dayThemeUsesMeasuredDayColours() {
        val theme = tgTheme(isNight = false, accent = TgAccent.Blue)

        assertFalse(theme.isNight)
        assertEquals(Color(0xFFFFFFFF), theme.colors.background)
        assertEquals(Color(0xFF238AE3), theme.colors.accent)
        assertEquals(Color(0xFF1A1D21), theme.colors.textPrimary)
    }

    @Test
    fun nightThemeUsesMeasuredNightColours() {
        val theme = tgTheme(isNight = true, accent = TgAccent.Blue)

        assertTrue(theme.isNight)
        assertEquals(Color(0xFF181819), theme.colors.background)
        assertEquals(Color(0xFF232326), theme.colors.surface)
        assertEquals(Color(0xFF64B5EF), theme.colors.accent)
    }

    @Test
    fun accentChoiceOnlyChangesAccentAndBadge() {
        val blue = tgTheme(isNight = false, accent = TgAccent.Blue)
        val green = tgTheme(isNight = false, accent = TgAccent.Green)

        assertEquals(Color(0xFF4FAE4E), green.colors.accent)
        assertEquals(Color(0xFF4FAE4E), green.colors.badge)
        assertEquals(blue.colors.background, green.colors.background)
        assertEquals(blue.colors.textPrimary, green.colors.textPrimary)
        assertEquals(blue.colors.failure, green.colors.failure)
    }

    @Test
    fun avatarColourIsDeterministicPerLabel() {
        // Empty label hashes to 0, so it takes the first palette entry.
        assertEquals(Color(0xFF7A5CF0), avatarColor(""))
        // "Video" hashes to 82650203: 82650203 % 8 = 3 -> fourth entry.
        assertEquals(Color(0xFFE08A3C), avatarColor("Video"))
        assertEquals(Color(0xFF3FA36B), avatarColor("Photo"))
        assertEquals(avatarColor("Penyimpanan Pribadi"), avatarColor("Penyimpanan Pribadi"))
        assertNotEquals(avatarColor("Video"), avatarColor("Photo"))
        assertEquals(avatarColor(FileKind.Document.name), avatarColor("Document"))
    }
}
