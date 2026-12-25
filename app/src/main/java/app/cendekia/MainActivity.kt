@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@file:Suppress("Deprecation", "UnusedImport")

package app.cendekia

import android.app.LocaleManager
import android.content.res.Configuration
import android.os.Build
import android.content.Intent
import android.os.Bundle
import android.os.LocaleList
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalConfiguration
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import app.cendekia.data.AppSettings
import app.cendekia.data.Repository
import app.cendekia.ui.AppNav
import app.cendekia.ui.theme.CendekiaTheme
import java.util.Locale
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

/** One shared view model (manual DI, no framework): settings + connection state. */
class AppViewModel : ViewModel() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val _settings = MutableStateFlow<AppSettings?>(null)
    val settings: StateFlow<AppSettings?> = _settings.asStateFlow()
    private val _incomingQuery = MutableStateFlow<String?>(null)
    val incomingQuery: StateFlow<String?> = _incomingQuery.asStateFlow()

    fun submitIncomingQuery(raw: String?) {
        val cleaned = raw?.trim()?.takeIf { it.isNotEmpty() } ?: return
        _incomingQuery.value = cleaned
    }

    fun consumeIncomingQuery() {
        _incomingQuery.value = null
    }

    init {
        refreshSettings()
    }

    fun refreshSettings() {
        scope.launch {
            Repository.settings().onSuccess { _settings.value = it }
        }
    }

    fun update(settings: AppSettings) {
        _settings.value = settings
        scope.launch { Repository.updateSettings(settings).onSuccess { refreshSettings() } }
    }

    override fun onCleared() {
        scope.cancel()
        super.onCleared()
    }
}

class MainActivity : ComponentActivity() {
    private val vm: AppViewModel by viewModels {
        object : ViewModelProvider.Factory {
            @Suppress("UNCHECKED_CAST")
            override fun <T : ViewModel> create(modelClass: Class<T>): T = AppViewModel() as T
        }
    }

    private fun handleIntent(intent: Intent?) {
        when (intent?.action) {
            Intent.ACTION_SEND -> vm.submitIncomingQuery(intent.getStringExtra(Intent.EXTRA_TEXT))
            Intent.ACTION_VIEW -> {
                val data = intent.data
                val q = data?.getQueryParameter("q")
                    ?: data?.getQueryParameter("doi")
                    ?: data?.lastPathSegment?.takeIf { it.isNotBlank() }
                vm.submitIncomingQuery(q)
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIntent(intent)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        handleIntent(intent)
        enableEdgeToEdge()
        setContent {
            val settings by vm.settings.collectAsState()
            val theme = settings?.theme ?: "system"
            val lang = settings?.language
            val baseConfig = LocalConfiguration.current
            LaunchedEffect(lang) {
                val target = lang?.takeIf { it == "id" || it == "en" } ?: return@LaunchedEffect
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    val lm = getSystemService(LocaleManager::class.java)
                    if (lm != null && lm.applicationLocales.toLanguageTags() != target) {
                        lm.applicationLocales = LocaleList.forLanguageTags(target)
                    }
                }
            }
            val effectiveConfig = remember(baseConfig, lang) {
                val target = lang?.takeIf { it == "id" || it == "en" }
                if (target != null && Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
                    val locale = Locale(target)
                    Locale.setDefault(locale)
                    Configuration(baseConfig).apply { setLocale(locale) }.also { cfg ->
                        resources.updateConfiguration(cfg, resources.displayMetrics)
                    }
                } else {
                    baseConfig
                }
            }
            CompositionLocalProvider(LocalConfiguration provides effectiveConfig) {
                CendekiaTheme(theme = theme) {
                    AppNav(vm)
                }
            }
        }
    }
}
