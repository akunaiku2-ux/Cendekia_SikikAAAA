@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@file:Suppress("Deprecation", "UnusedImport")

package app.cendekia.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.navigation.NavController
import app.cendekia.R
import app.cendekia.data.ErrorText
import app.cendekia.data.Opportunity
import app.cendekia.data.Repository
import app.cendekia.ui.components.CendekiaTopBar
import app.cendekia.ui.components.EmptyState
import app.cendekia.ui.components.ErrorText
import app.cendekia.ui.components.SectionTitle
import app.cendekia.ui.components.snackbar
import kotlinx.coroutines.launch
import org.json.JSONObject

private val kinds = listOf("" to R.string.opps_kind_all, "scholarship" to R.string.opps_kind_scholarship, "conference" to R.string.opps_kind_conference, "call" to R.string.opps_kind_call, "job" to R.string.opps_kind_job, "grant" to R.string.opps_kind_grant)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun OpportunitiesScreen(
    nav: NavController,
    embedded: Boolean = false,
    snackbarHostState: SnackbarHostState? = null,
) {
    val context = androidx.compose.ui.platform.LocalContext.current
    val scope = rememberCoroutineScope()
    val hostState = snackbarHostState ?: remember { SnackbarHostState() }
    val uriHandler = LocalUriHandler.current
    var items by remember { mutableStateOf<List<Opportunity>>(emptyList()) }
    var kind by remember { mutableStateOf("") }
    var keyword by remember { mutableStateOf("") }
    var error by remember { mutableStateOf<String?>(null) }
    var feeds by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var showFeeds by remember { mutableStateOf(false) }
    var feedName by remember { mutableStateOf("") }
    var feedUrl by remember { mutableStateOf("") }
    var feedKind by remember { mutableStateOf("scholarship") }

    fun refresh() {
        scope.launch {
            Repository.opportunities(keyword.ifBlank { null }, kind).onSuccess { items = it }.onFailure { error = ErrorText.of(context, it) }
            Repository.opportunityFeeds().onSuccess { feeds = it }
        }
    }
    LaunchedEffect(kind) { refresh() }

    val content: @Composable () -> Unit = {
        Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
            Row(verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
                OutlinedTextField(keyword, { keyword = it }, modifier = Modifier.weight(1f), placeholder = { Text(stringResource(R.string.opps_search)) }, singleLine = true)
                Button(onClick = { refresh() }, modifier = Modifier.padding(start = 6.dp)) { Text(stringResource(R.string.common_search)) }
            }
            androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.padding(vertical = 6.dp)) {
                kinds.forEach { (key, res) ->
                    FilterChip(selected = kind == key, onClick = { kind = key }, label = { Text(stringResource(res)) })
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                OutlinedButton(onClick = {
                    scope.launch {
                        Repository.refreshOpportunities().onSuccess { result ->
                            snackbar(scope, hostState, result.optInt("added").toString())
                            refresh()
                        }.onFailure { error = ErrorText.of(context, it) }
                    }
                }) { Text(stringResource(R.string.opps_refresh)) }
                TextButton(onClick = { showFeeds = true }) { Text(stringResource(R.string.opps_feeds)) }
            }
            error?.let { ErrorText(it) }
            if (items.isEmpty()) EmptyState(stringResource(R.string.opps_empty))
            LazyColumn {
                items(items, key = { it.id }) { item ->
                    Surface(
                        shape = RoundedCornerShape(12.dp),
                        tonalElevation = 1.dp,
                        modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp),
                        onClick = { if (item.link.isNotBlank()) runCatching { uriHandler.openUri(item.link) } },
                    ) {
                        Column(Modifier.padding(12.dp)) {
                            Text(item.title, style = MaterialTheme.typography.titleMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
                            Text(item.summary, style = MaterialTheme.typography.bodySmall, maxLines = 3, overflow = TextOverflow.Ellipsis)
                            Row {
                                Text(item.kind, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.secondary)
                                item.deadline?.let {
                                    Spacer(Modifier.weight(1f))
                                    Text(it, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.tertiary)
                                }
                            }
                        }
                    }
                }
                item { Spacer(Modifier.height(24.dp)) }
            }
        }
    }

    if (embedded) content() else Scaffold(
        snackbarHost = { SnackbarHost(hostState) },
        topBar = { CendekiaTopBar(stringResource(R.string.opps_title), null, onBack = { nav.popBackStack() }) },
    ) { padding ->
        androidx.compose.foundation.layout.Box(Modifier.padding(padding)) { content() }
    }

    if (showFeeds) {
        ModalBottomSheet(onDismissRequest = { showFeeds = false }) {
            Column(Modifier.padding(20.dp).verticalScroll(rememberScrollState())) {
                Text(stringResource(R.string.opps_feeds), style = MaterialTheme.typography.titleLarge)
                feeds.forEach { feed ->
                    Text("${feed.optString("name")} · ${feed.optString("kind")}", style = MaterialTheme.typography.bodySmall)
                    Text(feed.optString("url"), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.outline, maxLines = 1)
                }
                SectionTitle(stringResource(R.string.opps_add_feed))
                OutlinedTextField(feedName, { feedName = it }, label = { Text(stringResource(R.string.opps_feed_name)) }, modifier = Modifier.fillMaxWidth(), singleLine = true)
                OutlinedTextField(feedUrl, { feedUrl = it }, label = { Text(stringResource(R.string.opps_feed_url)) }, modifier = Modifier.fillMaxWidth(), singleLine = true)
                androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    kinds.drop(1).forEach { (key, res) ->
                        FilterChip(selected = feedKind == key, onClick = { feedKind = key }, label = { Text(stringResource(res)) })
                    }
                }
                Button(onClick = {
                    scope.launch {
                        Repository.addOpportunityFeed(feedName, feedUrl, feedKind).onSuccess {
                            feedName = ""
                            feedUrl = ""
                            Repository.opportunityFeeds().onSuccess { feeds = it }
                        }.onFailure { error = ErrorText.of(context, it) }
                    }
                }) { Text(stringResource(R.string.common_add)) }
                Spacer(Modifier.height(24.dp))
            }
        }
    }
}
