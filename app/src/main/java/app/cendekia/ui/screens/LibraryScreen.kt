@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@file:Suppress("Deprecation", "UnusedImport")

package app.cendekia.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Link
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material.icons.outlined.Star
import androidx.compose.material.icons.outlined.StarBorder
import androidx.compose.material3.AssistChip
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.navigation.NavController
import app.cendekia.AppViewModel
import app.cendekia.R
import app.cendekia.data.ErrorText
import app.cendekia.data.LibraryItem
import app.cendekia.data.Repository
import app.cendekia.ui.Routes
import app.cendekia.ui.components.CendekiaTopBar
import app.cendekia.ui.components.EmptyState
import app.cendekia.ui.components.snackbar
import java.io.File
import kotlinx.coroutines.launch
import org.json.JSONObject

private val statusFilters = listOf(
    null to R.string.library_all,
    "unread" to R.string.library_unread,
    "reading" to R.string.library_reading,
    "done" to R.string.library_done,
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LibraryScreen(nav: NavController, vm: AppViewModel) {
    val settingsFlow by vm.settings.collectAsState()
    val scope = rememberCoroutineScope()
    val snackbarHostState = remember { SnackbarHostState() }
    val context = androidx.compose.ui.platform.LocalContext.current
    var items by remember { mutableStateOf<List<LibraryItem>>(emptyList()) }
    var statusIndex by remember { mutableStateOf(0) }
    var favoritesOnly by remember { mutableStateOf(false) }
    var collections by remember { mutableStateOf<List<Pair<Long, String>>>(emptyList()) }
    var selectedCollection by remember { mutableStateOf<String?>(null) }
    var deadLinks by remember { mutableStateOf<List<org.json.JSONObject>>(emptyList()) }
    var showDead by remember { mutableStateOf(false) }
    var showExport by remember { mutableStateOf(false) }

    fun refresh() {
        scope.launch {
            Repository.libraryList(collection = selectedCollection, status = statusFilters[statusIndex].first, favorites = favoritesOnly)
                .onSuccess { items = it }
            Repository.collections().onSuccess { collections = it }
        }
    }

    LaunchedEffect(Unit) { refresh() }
    LaunchedEffect(statusIndex, favoritesOnly, selectedCollection) { refresh() }

    Scaffold(
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = {
            CendekiaTopBar(
                stringResource(R.string.library_title),
                settingsFlow,
                onSettings = { nav.navigate(Routes.SETTINGS) },
            )
        },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            Row(Modifier.padding(horizontal = 16.dp, vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                statusFilters.forEachIndexed { index, (_, label) ->
                    FilterChip(selected = statusIndex == index, onClick = { statusIndex = index }, label = { Text(stringResource(label)) })
                }
                FilterChip(
                    selected = favoritesOnly,
                    onClick = { favoritesOnly = !favoritesOnly },
                    label = { Icon(Icons.Outlined.Star, null, Modifier.width(16.dp)) },
                )
            }
            if (collections.isNotEmpty()) {
                LazyRow(Modifier.padding(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    item {
                        FilterChip(
                            selected = selectedCollection == null,
                            onClick = { selectedCollection = null },
                            label = { Text(stringResource(R.string.library_all)) },
                        )
                    }
                    items(collections) { (_, name) ->
                        FilterChip(
                            selected = selectedCollection == name,
                            onClick = { selectedCollection = name },
                            label = { Text(name) },
                        )
                    }
                }
            }
            Row(Modifier.padding(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                TextButton(onClick = {
                    scope.launch {
                        Repository.deadLinks().onSuccess { deadLinks = it; showDead = true }
                    }
                }) { Icon(Icons.Outlined.Link, null, Modifier.width(16.dp)); Spacer(Modifier.width(4.dp)); Text(stringResource(R.string.library_dead_links)) }
                TextButton(onClick = { showExport = true }) {
                    Icon(Icons.Outlined.Share, null, Modifier.width(16.dp))
                    Spacer(Modifier.width(4.dp))
                    Text(stringResource(R.string.library_export))
                }
            }
            if (items.isEmpty()) {
                EmptyState(stringResource(R.string.library_empty))
            } else {
                LazyColumn(Modifier.fillMaxSize().padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    items(items, key = { it.id }) { item ->
                        LibraryRow(
                            item = item,
                            onOpen = { nav.navigate(Routes.detail(item.recordId)) },
                            onRead = { nav.navigate(Routes.reader(item.id)) },
                            onFavorite = {
                                scope.launch { Repository.libraryFavorite(item.id).onSuccess { refresh() }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) } }
                            },
                            onStatus = { status ->
                                scope.launch { Repository.libraryStatus(item.id, status).onSuccess { refresh() }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) } }
                            },
                            onCheck = {
                                scope.launch {
                                    Repository.linkCheck(item.id).onSuccess { check ->
                                        snackbar(scope, snackbarHostState, if (check.ok) "200 OK" else (check.archive ?: "404"))
                                        refresh()
                                    }
                                }
                            },
                            onShare = {
                                scope.launch {
                                    val target = java.io.File(context.filesDir, "exports/share-${item.id}.cendekia")
                                    target.parentFile?.mkdirs()
                                    Repository.shareBundle(listOf(item.recordId), target).onSuccess {
                                        snackbar(scope, snackbarHostState, target.absolutePath)
                                    }
                                }
                            },
                        )
                    }
                    item { Spacer(Modifier.height(24.dp)) }
                }
            }
        }
    }
    if (showDead) {
        androidx.compose.material3.ModalBottomSheet(onDismissRequest = { showDead = false }) {
            Column(Modifier.padding(20.dp)) {
                Text(stringResource(R.string.library_dead_links), style = MaterialTheme.typography.titleLarge)
                deadLinks.take(40).forEach { link ->
                    Text(link.optString("url"), style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                if (deadLinks.isEmpty()) EmptyState(stringResource(R.string.common_none))
                Spacer(Modifier.height(20.dp))
            }
        }
    }
    if (showExport) {
        // The Rust core can emit BibTeX, RIS, CSL-JSON and a DOCX reference list, but
        // nothing in the app ever asked it to; the whole library was unexportable.
        val formats = listOf(
            Triple("bibtex", R.string.cite_export_bibtex, "bib"),
            Triple("ris", R.string.cite_export_ris, "ris"),
            Triple("csl", R.string.cite_export_csl, "json"),
            Triple("docx", R.string.cite_export_docx, "docx"),
        )
        androidx.compose.material3.ModalBottomSheet(onDismissRequest = { showExport = false }) {
            Column(Modifier.padding(20.dp)) {
                Text(stringResource(R.string.library_export), style = MaterialTheme.typography.titleLarge)
                Text(
                    stringResource(R.string.library_export_hint, items.size),
                    style = MaterialTheme.typography.bodySmall,
                )
                Spacer(Modifier.height(8.dp))
                formats.forEach { (format, label, ext) ->
                    TextButton(
                        onClick = {
                            // export_* resolves records by their record_id, not the
                            // library row id, so passing `it.id` would export nothing.
                            val ids = items.map { it.recordId }
                            val target = java.io.File(context.filesDir, "exports/pustaka.$ext")
                            target.parentFile?.mkdirs()
                            scope.launch {
                                Repository.exportCitations(
                                    ids = ids,
                                    style = "apa",
                                    target = target,
                                    format = format,
                                )
                                    .onSuccess {
                                        showExport = false
                                        snackbar(scope, snackbarHostState, target.absolutePath)
                                    }
                                    .onFailure {
                                        snackbar(
                                            scope,
                                            snackbarHostState,
                                            ErrorText.of(context, it),
                                        )
                                    }
                            }
                        },
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text(stringResource(label)) }
                }
                Spacer(Modifier.height(20.dp))
            }
        }
    }
}

@Composable
private fun LibraryRow(
    item: LibraryItem,
    onOpen: () -> Unit,
    onRead: () -> Unit,
    onFavorite: () -> Unit,
    onStatus: (String) -> Unit,
    onCheck: () -> Unit,
    onShare: () -> Unit,
) {
    Surface(shape = RoundedCornerShape(16.dp), tonalElevation = 1.dp, onClick = onOpen, modifier = Modifier.fillMaxWidth()) {
        Column(Modifier.padding(14.dp)) {
            Row(verticalAlignment = Alignment.Top) {
                Column(Modifier.weight(1f)) {
                    Text(item.title, style = MaterialTheme.typography.titleMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    val meta = listOfNotNull(item.authors.takeIf { it.isNotBlank() }, item.year?.toString(), item.venue).joinToString(" · ")
                    Text(meta, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
                }
                IconButton(onClick = onFavorite) {
                    Icon(if (item.favorite) Icons.Outlined.Star else Icons.Outlined.StarBorder, contentDescription = null)
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                FilterChip(selected = item.status == "unread", onClick = { onStatus("unread") }, label = { Text(stringResource(R.string.library_unread), style = MaterialTheme.typography.labelSmall) })
                FilterChip(selected = item.status == "reading", onClick = { onStatus("reading") }, label = { Text(stringResource(R.string.library_reading), style = MaterialTheme.typography.labelSmall) })
                FilterChip(selected = item.status == "done", onClick = { onStatus("done") }, label = { Text(stringResource(R.string.library_done), style = MaterialTheme.typography.labelSmall) })
                Spacer(Modifier.weight(1f))
                IconButton(onClick = onCheck) { Icon(Icons.Outlined.Link, null) }
                IconButton(onClick = onShare) { Icon(Icons.Outlined.Share, null) }
                TextButton(onClick = onRead) { Text(stringResource(R.string.library_open_reader)) }
            }
        }
    }
}
