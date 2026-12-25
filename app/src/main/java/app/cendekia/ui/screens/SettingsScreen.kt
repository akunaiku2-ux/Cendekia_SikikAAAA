@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@file:Suppress("Deprecation", "UnusedImport")

package app.cendekia.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import androidx.navigation.NavController
import app.cendekia.AppViewModel
import app.cendekia.BuildConfig
import app.cendekia.R
import app.cendekia.data.ErrorText
import app.cendekia.data.AppSettings
import app.cendekia.data.Provider
import app.cendekia.data.Repository
import app.cendekia.ui.Routes
import app.cendekia.ui.components.CendekiaTopBar
import app.cendekia.ui.components.ErrorText
import app.cendekia.ui.components.SectionTitle
import app.cendekia.ui.components.snackbar
import kotlinx.coroutines.launch

private val pingableServices = setOf("openalex", "crossref", "semantic_scholar", "core", "bps", "unpaywall", "email", "wayback", "zotero")
private val managedKeys = listOf("ai", "zotero_user", "zotero", "semantic_scholar", "openalex")

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun SettingsScreen(nav: NavController, vm: AppViewModel) {
    val scope = rememberCoroutineScope()
    val snackbarHostState = remember { SnackbarHostState() }
    val settings by vm.settings.collectAsState()
    val context = androidx.compose.ui.platform.LocalContext.current
    var providers by remember { mutableStateOf<List<Provider>>(emptyList()) }
    var keyStates by remember { mutableStateOf<Map<String, Boolean>>(emptyMap()) }
    var keyDialog by remember { mutableStateOf<String?>(null) }
    var keyValue by remember { mutableStateOf("") }
    var wipeConfirm by remember { mutableStateOf(false) }
    var editing by remember { mutableStateOf(settings) }
    var error by remember { mutableStateOf<String?>(null) }

    suspend fun refreshKeys() {
        val next = mutableMapOf<String, Boolean>()
        managedKeys.forEach { k -> next[k] = Repository.hasKey(k) }
        keyStates = next
    }

    LaunchedEffect(Unit) {
        Repository.providers().onSuccess { providers = it }
        refreshKeys()
        if (editing == null) Repository.settings().onSuccess { editing = it }
    }

    Scaffold(
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = { CendekiaTopBar(stringResource(R.string.settings_title), null, onBack = { nav.popBackStack() }) },
    ) { padding ->
        val s = editing
        Column(Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
            if (s == null) {
                Text(stringResource(R.string.common_loading))
                return@Column
            }
            fun save(next: AppSettings) {
                editing = next
                vm.update(next)
            }


            SectionTitle(stringResource(R.string.settings_language))
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf("id" to "Bahasa Indonesia", "en" to "English").forEach { (code, label) ->
                    FilterChip(selected = s.language == code, onClick = { save(s.copy(language = code)) }, label = { Text(label) })
                }
            }

            SectionTitle(stringResource(R.string.settings_theme))
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf("system" to R.string.settings_theme_system, "light" to R.string.settings_theme_light, "dark" to R.string.settings_theme_dark).forEach { (key, res) ->
                    FilterChip(selected = s.theme == key, onClick = { save(s.copy(theme = key)) }, label = { Text(stringResource(res)) })
                }
            }

            SectionTitle(stringResource(R.string.settings_data_saver))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(stringResource(R.string.settings_save_data), modifier = Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                Switch(checked = s.saveData, onCheckedChange = { save(s.copy(saveData = it)) })
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(stringResource(R.string.settings_wifi_only), modifier = Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                Switch(checked = s.wifiOnlyDownloads, onCheckedChange = { save(s.copy(wifiOnlyDownloads = it)) })
            }

            SectionTitle(stringResource(R.string.settings_citation_style))
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf("apa" to "APA", "mla" to "MLA", "chicago" to "Chicago", "ieee" to "IEEE", "vancouver" to "Vancouver", "harvard" to "Harvard", "turabian" to "Turabian", "iso690" to "ISO 690").forEach { (key, label) ->
                    FilterChip(selected = s.citationStyle == key, onClick = { save(s.copy(citationStyle = key)) }, label = { Text(label) })
                }
            }

            SectionTitle(stringResource(R.string.settings_identity))
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                OutlinedTextField(
                    s.userName.orEmpty(),
                    { save(s.copy(userName = it.ifBlank { null })) },
                    label = { Text(stringResource(R.string.settings_name)) },
                    modifier = Modifier.weight(1f),
                    singleLine = true,
                )
                OutlinedTextField(
                    s.email.orEmpty(),
                    { save(s.copy(email = it.ifBlank { null })) },
                    label = { Text(stringResource(R.string.settings_email)) },
                    modifier = Modifier.weight(1f),
                    singleLine = true,
                )
            }
            OutlinedTextField(
                s.campusProxy.orEmpty(),
                { save(s.copy(campusProxy = it.ifBlank { null })) },
                label = { Text(stringResource(R.string.settings_proxy)) },
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
            )

            SectionTitle(stringResource(R.string.settings_providers))
            providers.forEach { provider ->
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(vertical = 2.dp)) {
                    Column(Modifier.weight(1f)) {
                        Text(provider.id, style = MaterialTheme.typography.bodyMedium)
                        Text(
                            (if (provider.keyService != null) "key: ${provider.keyService}" else "") + (if (!provider.ready) " · ${stringResource(R.string.settings_provider_needs_key)}" else ""),
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.outline,
                        )
                    }
                    if (provider.keyService != null) {
                        TextButton(onClick = { keyDialog = provider.keyService; keyValue = "" }) {
                            Text(stringResource(R.string.settings_set_key))
                        }
                    }
                    Switch(
                        checked = provider.enabled,
                        onCheckedChange = { enabled ->
                            scope.launch {
                                Repository.setProviderEnabled(provider.id, enabled).onSuccess {
                                    Repository.providers().onSuccess { providers = it }
                                }
                            }
                        },
                    )
                }
            }

            SectionTitle(stringResource(R.string.settings_ai))
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf("off", "openai", "anthropic", "gemini", "ollama").forEach { key ->
                    FilterChip(selected = (s.aiProvider ?: "off") == key, onClick = { save(s.copy(aiProvider = if (key == "off") null else key)) }, label = { Text(key) })
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(vertical = 4.dp)) {
                Column(Modifier.weight(1f)) {
                    Text(stringResource(R.string.settings_ai_key), style = MaterialTheme.typography.bodyMedium)
                    Text(
                        stringResource(if (keyStates["ai"] == true) R.string.settings_key_saved else R.string.settings_key_empty),
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.outline,
                    )
                }
                TextButton(onClick = { keyDialog = "ai"; keyValue = "" }) {
                    Text(stringResource(R.string.settings_set_key))
                }
            }
            OutlinedTextField(
                s.aiModel.orEmpty(),
                { save(s.copy(aiModel = it.ifBlank { null })) },
                label = { Text(stringResource(R.string.settings_ai_model)) },
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
            )
            OutlinedTextField(
                s.aiBaseUrl.orEmpty(),
                { save(s.copy(aiBaseUrl = it.ifBlank { null })) },
                label = { Text(stringResource(R.string.settings_ai_base)) },
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
            )
            Text(stringResource(R.string.settings_ai_hint), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.outline)

            SectionTitle(stringResource(R.string.settings_keys))
            listOf(
                "zotero_user" to context.getString(R.string.settings_zotero_user),
                "zotero" to context.getString(R.string.settings_zotero_key),
                "semantic_scholar" to "Semantic Scholar",
                "openalex" to "OpenAlex",
            ).forEach { (serviceId, label) ->
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(vertical = 2.dp)) {
                    Column(Modifier.weight(1f)) {
                        Text(label, style = MaterialTheme.typography.bodyMedium)
                        Text(
                            stringResource(if (keyStates[serviceId] == true) R.string.settings_key_saved else R.string.settings_key_empty),
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.outline,
                        )
                    }
                    TextButton(onClick = { keyDialog = serviceId; keyValue = "" }) {
                        Text(stringResource(R.string.settings_set_key))
                    }
                }
            }

            SectionTitle(stringResource(R.string.settings_cache))
            Text("${app.cendekia.util.humanBytes(s.cacheBytes)} · ${s.cacheEntries}", style = MaterialTheme.typography.bodyMedium)
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                val doneText = stringResource(R.string.common_done)
                OutlinedButton(onClick = {
                    scope.launch { Repository.clearCache().onSuccess { vm.refreshSettings(); snackbar(scope, snackbarHostState, doneText) } }
                }) { Text(stringResource(R.string.tool_storage_clear)) }
                OutlinedButton(onClick = { vm.refreshSettings() }) { Text(stringResource(R.string.common_refresh)) }
            }

            SectionTitle(stringResource(R.string.settings_notes_saved))
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                OutlinedButton(onClick = { nav.navigate(Routes.NOTES) }) { Text(stringResource(R.string.notes_title)) }
                OutlinedButton(onClick = { nav.navigate(Routes.OPPS) }) { Text(stringResource(R.string.opps_title)) }
                OutlinedButton(onClick = { nav.navigate(Routes.CHECKLISTS) }) { Text(stringResource(R.string.checklist_title)) }
            }

            SectionTitle(stringResource(R.string.settings_data_management))
            OutlinedButton(onClick = {
                scope.launch {
                    val target = java.io.File(context.filesDir, "exports/cendekia-${System.currentTimeMillis()}.zip")
                    target.parentFile?.mkdirs()
                    Repository.exportAll(target).onSuccess { snackbar(scope, snackbarHostState, target.absolutePath) }.onFailure { error = ErrorText.of(context, it) }
                }
            }) { Text(stringResource(R.string.export_full)) }
            TextButton(onClick = { wipeConfirm = true }) {
                Text(stringResource(R.string.settings_wipe), color = MaterialTheme.colorScheme.error)
            }
            error?.let { ErrorText(it) }

            SectionTitle(stringResource(R.string.settings_about))
            Text("Cendekia ${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE})", style = MaterialTheme.typography.bodySmall)
            Text(stringResource(R.string.settings_about_body), style = MaterialTheme.typography.bodySmall)
            Spacer(Modifier.height(32.dp))
        }
    }

    keyDialog?.let { service ->
        val isPublicId = service == "zotero_user" || service == "email"
        ModalBottomSheet(onDismissRequest = { keyDialog = null }) {
            Column(Modifier.padding(20.dp)) {
                Text(service, style = MaterialTheme.typography.titleLarge)
                OutlinedTextField(
                    keyValue,
                    { keyValue = it },
                    label = { Text(stringResource(R.string.settings_key_value)) },
                    modifier = Modifier.fillMaxWidth(),
                    visualTransformation = if (isPublicId) VisualTransformation.None else PasswordVisualTransformation(),
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(top = 8.dp)) {
                    Button(onClick = {
                        scope.launch {
                            Repository.setKey(service, keyValue).onSuccess {
                                keyDialog = null
                                Repository.providers().onSuccess { providers = it }
                                refreshKeys()
                                vm.refreshSettings()
                                if (service in pingableServices) {
                                    Repository.testKey(service).onSuccess { ok ->
                                        snackbar(
                                            scope,
                                            snackbarHostState,
                                            context.getString(if (ok) R.string.settings_key_saved else R.string.common_failed),
                                        )
                                    }.onFailure {
                                        snackbar(scope, snackbarHostState, ErrorText.of(context, it))
                                    }
                                } else {
                                    snackbar(scope, snackbarHostState, context.getString(R.string.settings_key_saved))
                                }
                            }.onFailure {
                                snackbar(scope, snackbarHostState, ErrorText.of(context, it))
                            }
                        }
                    }) { Text(stringResource(R.string.common_save)) }
                    OutlinedButton(onClick = {
                        scope.launch {
                            Repository.setKey(service, null).onSuccess {
                                keyDialog = null
                                Repository.providers().onSuccess { providers = it }
                                refreshKeys()
                                vm.refreshSettings()
                                snackbar(scope, snackbarHostState, context.getString(R.string.common_done))
                            }.onFailure {
                                snackbar(scope, snackbarHostState, ErrorText.of(context, it))
                            }
                        }
                    }) { Text(stringResource(R.string.settings_key_remove)) }
                }
                Spacer(Modifier.height(20.dp))
            }
        }
    }

    if (wipeConfirm) {
        ModalBottomSheet(onDismissRequest = { wipeConfirm = false }) {
            Column(Modifier.padding(20.dp)) {
                Text(stringResource(R.string.settings_wipe_confirm), style = MaterialTheme.typography.titleMedium)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(top = 12.dp)) {
                    Button(onClick = {
                        scope.launch {
                            Repository.wipeAll(keepSettings = true).onSuccess {
                                wipeConfirm = false
                                vm.refreshSettings()
                                snackbar(scope, snackbarHostState, context.getString(R.string.common_done))
                            }.onFailure {
                                snackbar(scope, snackbarHostState, ErrorText.of(context, it))
                            }
                        }
                    }) { Text(stringResource(R.string.settings_wipe_keep_settings)) }
                    OutlinedButton(onClick = {
                        scope.launch {
                            Repository.wipeAll(keepSettings = false).onSuccess {
                                wipeConfirm = false
                                Repository.settings().onSuccess { editing = it }
                                Repository.providers().onSuccess { providers = it }
                                refreshKeys()
                                vm.refreshSettings()
                                snackbar(scope, snackbarHostState, context.getString(R.string.common_done))
                            }.onFailure {
                                snackbar(scope, snackbarHostState, ErrorText.of(context, it))
                            }
                        }
                    }) { Text(stringResource(R.string.settings_wipe_all)) }
                }
                Spacer(Modifier.height(20.dp))
            }
        }
    }
}

