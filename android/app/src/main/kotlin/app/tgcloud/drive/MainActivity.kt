package app.tgcloud.drive

import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.collectAsState
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import app.tgcloud.drive.data.OfflineRepository
import app.tgcloud.drive.design.TgAccent
import app.tgcloud.drive.design.tgTheme
import app.tgcloud.drive.platform.StoragePaths
import app.tgcloud.drive.ui.HomeScreen
import app.tgcloud.drive.ui.HomeViewModel

/**
 * Single activity. It only wires storage, theme and screen state; all queue logic stays
 * in Rust. The Compose tree is the "TgLike" design system, written for this app.
 */
class MainActivity : ComponentActivity() {
    private val repository by lazy { OfflineRepository(StoragePaths(applicationContext)) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            val ctx = LocalContext.current
            val homeViewModel = viewModel<HomeViewModel>(factory = homeFactory())
            val state by homeViewModel.state.collectAsState()
            var filter by remember { mutableIntStateOf(0) }
            var drawerOpen by remember { mutableStateOf(false) }
            val dark = isSystemInDarkTheme()
            val theme = remember(dark) { tgTheme(isNight = dark, accent = TgAccent.Blue) }
            HomeScreen(
                state = state,
                theme = theme,
                filter = filter,
                drawerOpen = drawerOpen,
                onFilter = { index ->
                    filter = index
                    drawerOpen = false
                },
                onDrawer = { drawerOpen = it },
                onRetry = homeViewModel::retry,
                onFab = {
                    Toast.makeText(ctx, "Impor belum tersedia: integrasi Telegram belum aktif.", Toast.LENGTH_LONG).show()
                },
            )
        }
    }

    @Suppress("UNCHECKED_CAST")
    private fun homeFactory(): ViewModelProvider.Factory = object : ViewModelProvider.Factory {
        override fun <T : ViewModel> create(modelClass: Class<T>): T =
            HomeViewModel(repository) as T
    }
}
