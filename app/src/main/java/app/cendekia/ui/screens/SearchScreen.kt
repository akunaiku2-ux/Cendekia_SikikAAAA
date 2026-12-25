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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Clear
import androidx.compose.material.icons.outlined.FilterList
import androidx.compose.material.icons.outlined.History
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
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
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.navigation.NavController
import app.cendekia.AppViewModel
import app.cendekia.R
import app.cendekia.data.ProviderStatus
import app.cendekia.data.Record
import app.cendekia.data.ErrorText
import app.cendekia.data.Repository
import app.cendekia.ui.Routes
import app.cendekia.ui.components.CendekiaTopBar
import app.cendekia.ui.components.EmptyState
import app.cendekia.ui.components.ErrorText
import app.cendekia.ui.components.LoadingBox
import app.cendekia.ui.components.RecordCard
import app.cendekia.ui.components.SectionTitle
import app.cendekia.ui.components.StatusChip
import app.cendekia.ui.components.snackbar
import kotlinx.coroutines.launch
import org.json.JSONObject

private data class KindFilter(val labelRes: Int, val kinds: List<String>)

private val kindFilters = listOf(
    KindFilter(R.string.search_all, emptyList()),
    KindFilter(R.string.search_article, listOf("article", "preprint", "conference_paper")),
    KindFilter(R.string.search_book, listOf("book")),
    KindFilter(R.string.search_dataset, listOf("dataset", "software")),
    KindFilter(R.string.search_thesis, listOf("thesis")),
    KindFilter(R.string.search_regulation, listOf("gov")),
)

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun SearchScreen(nav: NavController, vm: AppViewModel) {
    val context = androidx.compose.ui.platform.LocalContext.current
    val settingsFlow by vm.settings.collectAsState()
    val scope = rememberCoroutineScope()
    val snackbarHostState = remember { SnackbarHostState() }
    var query by remember { mutableStateOf("") }
    var submitted by remember { mutableStateOf("") }
    var selectedKind by remember { mutableStateOf(0) }
    var records by remember { mutableStateOf<List<Record>>(emptyList()) }
    var statuses by remember { mutableStateOf<List<ProviderStatus>>(emptyList()) }
    var expansions by remember { mutableStateOf<List<String>>(emptyList()) }
    var loading by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var page by remember { mutableStateOf(1) }
    var showFilters by remember { mutableStateOf(false) }
    var showHistory by remember { mutableStateOf(false) }
    var history by remember { mutableStateOf<List<String>>(emptyList()) }
    var onlyOa by remember { mutableStateOf(false) }
    var yearFrom by remember { mutableStateOf("") }
    var yearTo by remember { mutableStateOf("") }
    var sort by remember { mutableStateOf("relevance") }

    val incomingQuery by vm.incomingQuery.collectAsState()

    fun runSearch(p: Int = 1, overrideQuery: String? = null) {
        val q = (overrideQuery ?: query).trim().ifEmpty { submitted }
        if (q.isEmpty()) return
        scope.launch {
            loading = true
            error = null
            submitted = q
            Repository.search(
                query = q,
                kinds = kindFilters[selectedKind].kinds,
                yearFrom = yearFrom.toIntOrNull(),
                yearTo = yearTo.toIntOrNull(),
                onlyOa = onlyOa,
                sort = sort,
                page = p,
            ).onSuccess { result ->
                records = if (p == 1) result.records else (records + result.records).distinctBy { it.id }
                statuses = result.statuses
                expansions = result.expansions
                page = p
                if (p == 1) Repository.history().onSuccess { history = it }
            }.onFailure {
                val msg = ErrorText.of(context, it)
                error = msg
                if (p > 1) snackbar(scope, snackbarHostState, msg)
            }
            loading = false
        }
    }

    LaunchedEffect(Unit) {
        Repository.history().onSuccess { history = it }
    }
    LaunchedEffect(incomingQuery) {
        val q = incomingQuery ?: return@LaunchedEffect
        query = q
        vm.consumeIncomingQuery()
        runSearch(1, overrideQuery = q)
    }

    Scaffold(
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = { CendekiaTopBar(stringResource(R.string.app_name), settingsFlow, onSettings = { nav.navigate(Routes.SETTINGS) }) },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            Column(Modifier.padding(horizontal = 16.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    OutlinedTextField(
                        value = query,
                        onValueChange = { query = it },
                        modifier = Modifier.weight(1f),
                        placeholder = { Text(stringResource(R.string.search_hint), maxLines = 1, overflow = TextOverflow.Ellipsis) },
                        singleLine = true,
                        leadingIcon = { IconButton(onClick = { showHistory = true }) { Icon(Icons.Outlined.History, contentDescription = stringResource(R.string.search_saved)) } },
                        trailingIcon = {
                            Row {
                                if (query.isNotEmpty()) {
                                    IconButton(onClick = { query = "" }) { Icon(Icons.Outlined.Clear, null) }
                                }
                                IconButton(onClick = { showFilters = true }) { Icon(Icons.Outlined.FilterList, contentDescription = stringResource(R.string.search_filters)) }
                            }
                        },
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                        keyboardActions = KeyboardActions(onSearch = { runSearch(1) }),
                    )
                    Spacer(Modifier.width(8.dp))
                    Button(onClick = { runSearch(1) }) { Text(stringResource(R.string.search_action)) }
                }
                LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.padding(top = 8.dp)) {
                    items(kindFilters.indices.toList()) { index ->
                        FilterChip(
                            selected = selectedKind == index,
                            onClick = { selectedKind = index; if (submitted.isNotEmpty()) runSearch(1) },
                            label = { Text(stringResource(kindFilters[index].labelRes)) },
                        )
                    }
                }
                if (expansions.isNotEmpty()) {
                    Text(
                        stringResource(R.string.search_expansion) + ": " + expansions.take(4).joinToString(" · "),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.outline,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.padding(top = 4.dp),
                    )
                }
                if (statuses.isNotEmpty()) {
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(4.dp), modifier = Modifier.padding(vertical = 6.dp)) {
                        items(statuses) { status ->
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(status.provider, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                Spacer(Modifier.width(3.dp))
                                StatusChip(status.state, status.count)
                                Spacer(Modifier.width(8.dp))
                            }
                        }
                    }
                }
            }
            when {
                loading && records.isEmpty() -> LoadingBox()
                error != null && records.isEmpty() -> ErrorText(error ?: "")
                records.isEmpty() && submitted.isNotEmpty() -> EmptyState(stringResource(R.string.search_empty))
                records.isEmpty() -> HistoryBlock(history, onPick = { query = it; runSearch(1) }, onOpenSaved = { showHistory = true })
                else -> {
                    LazyColumn(Modifier.fillMaxSize().padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        items(records, key = { it.id }) { record ->
                            RecordCard(record) { nav.navigate(Routes.detail(record.id)) }
                        }
                        item {
                            Row(Modifier.fillMaxWidth().padding(12.dp), horizontalArrangement = Arrangement.Center) {
                                TextButton(onClick = { runSearch(page + 1) }) { Text(stringResource(R.string.search_page_next)) }
                            }
                        }
                    }
                }
            }
        }
    }

    if (showFilters) {
        ModalBottomSheet(onDismissRequest = { showFilters = false }, sheetState = rememberModalBottomSheetState()) {
            Column(Modifier.padding(20.dp).fillMaxWidth()) {
                Text(stringResource(R.string.search_filters), style = MaterialTheme.typography.titleLarge)
                Spacer(Modifier.height(12.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    FilterChip(selected = onlyOa, onClick = { onlyOa = !onlyOa }, label = { Text(stringResource(R.string.search_only_oa)) })
                }
                Spacer(Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(yearFrom, { yearFrom = it.filter(Char::isDigit) }, label = { Text(stringResource(R.string.search_year_from)) }, modifier = Modifier.weight(1f), singleLine = true)
                    OutlinedTextField(yearTo, { yearTo = it.filter(Char::isDigit) }, label = { Text(stringResource(R.string.search_year_to)) }, modifier = Modifier.weight(1f), singleLine = true)
                }
                Spacer(Modifier.height(12.dp))
                Text(stringResource(R.string.search_sort), style = MaterialTheme.typography.titleMedium)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("relevance" to R.string.search_sort_relevance, "newest" to R.string.search_sort_newest, "cited" to R.string.search_sort_cited).forEach { (key, res) ->
                        FilterChip(selected = sort == key, onClick = { sort = key }, label = { Text(stringResource(res)) })
                    }
                }
                Spacer(Modifier.height(16.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(onClick = { showFilters = false; runSearch(1) }, modifier = Modifier.weight(1f)) { Text(stringResource(R.string.search_action)) }
                    TextButton(onClick = { onlyOa = false; yearFrom = ""; yearTo = ""; sort = "relevance" }) { Text(stringResource(R.string.common_cancel)) }
                }
                Spacer(Modifier.height(24.dp))
            }
        }
    }

    if (showHistory) {
        ModalBottomSheet(onDismissRequest = { showHistory = false }, sheetState = rememberModalBottomSheetState()) {
            var saved by remember { mutableStateOf<List<org.json.JSONObject>>(emptyList()) }
            LaunchedEffect(Unit) { Repository.savedSearches().onSuccess { saved = it } }
            var saveName by remember { mutableStateOf("") }
            var alertHours by remember { mutableStateOf("12") }
            Column(Modifier.padding(20.dp)) {
                Text(stringResource(R.string.search_saved), style = MaterialTheme.typography.titleLarge)
                saved.forEach { item ->
                    Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text(item.optString("name"), style = MaterialTheme.typography.titleMedium)
                            Text(item.optString("query"), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                        TextButton(onClick = {
                            query = item.optString("query")
                            showHistory = false
                            runSearch(1)
                        }) { Text(stringResource(R.string.common_open)) }
                    }
                }
                if (saved.isEmpty()) EmptyState(stringResource(R.string.common_none))
                SectionTitle(stringResource(R.string.search_save_new))
                OutlinedTextField(saveName, { saveName = it }, label = { Text(stringResource(R.string.search_save_name)) }, modifier = Modifier.fillMaxWidth(), singleLine = true)
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    OutlinedTextField(alertHours, { alertHours = it.filter(Char::isDigit) }, label = { Text(stringResource(R.string.search_alert_hours)) }, modifier = Modifier.weight(1f), singleLine = true)
                    Button(onClick = {
                        val q = query.trim().ifBlank { submitted }
                        if (q.isBlank()) return@Button
                        scope.launch {
                            Repository.saveSearch(saveName.ifBlank { q.take(40) }, q).onSuccess { id ->
                                Repository.setTopicAlert(id, true, alertHours.toLongOrNull() ?: 12)
                                Repository.savedSearches().onSuccess { saved = it }
                                saveName = ""
                                snackbar(scope, snackbarHostState, context.getString(R.string.common_done))
                            }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                        }
                    }) { Text(stringResource(R.string.common_save)) }
                }
                Spacer(Modifier.height(16.dp))
            }
        }
    }
}

@Composable
private fun HistoryBlock(history: List<String>, onPick: (String) -> Unit, onOpenSaved: () -> Unit) {
    Column(Modifier.padding(16.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(stringResource(R.string.search_history), style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.weight(1f))
            TextButton(onClick = onOpenSaved) { Text(stringResource(R.string.search_saved)) }
        }
        history.take(8).forEach { entry ->
            Surface(
                modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
                shape = androidx.compose.foundation.shape.RoundedCornerShape(10.dp),
                tonalElevation = 1.dp,
                onClick = { onPick(entry) },
            ) {
                Row(Modifier.padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Icon(Icons.Outlined.History, null, modifier = Modifier.width(18.dp))
                    Spacer(Modifier.width(8.dp))
                    Text(entry, style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
        Spacer(Modifier.height(12.dp))
        AssistChip(onClick = onOpenSaved, label = { Text(stringResource(R.string.search_saved)) })
    }
}
