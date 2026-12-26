@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@file:Suppress("Deprecation", "UnusedImport")

package app.cendekia.ui.screens

import android.content.Intent
import android.net.Uri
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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ContentCopy
import androidx.compose.material.icons.outlined.Download
import androidx.compose.material.icons.outlined.Language
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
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
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.navigation.NavController
import app.cendekia.AppViewModel
import app.cendekia.R
import app.cendekia.data.ErrorText
import app.cendekia.data.Record
import app.cendekia.data.Repository
import app.cendekia.ui.Routes
import app.cendekia.ui.components.CendekiaTopBar
import app.cendekia.ui.components.EmptyState
import app.cendekia.ui.components.ErrorText
import app.cendekia.ui.components.LoadingBox
import app.cendekia.ui.components.RetractionBanner
import app.cendekia.ui.components.SectionTitle
import app.cendekia.ui.components.SourceLine
import app.cendekia.ui.components.snackbar
import kotlinx.coroutines.launch
import org.json.JSONObject

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun DetailScreen(nav: NavController, recordId: String, vm: AppViewModel) {
    val settingsFlow by vm.settings.collectAsState()
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current
    val scope = rememberCoroutineScope()
    val snackbarHostState = remember { SnackbarHostState() }
    var record by remember { mutableStateOf<Record?>(null) }
    var loading by remember { mutableStateOf(true) }
    var error by remember { mutableStateOf<String?>(null) }
    var retraction by remember { mutableStateOf("none") }
    var access by remember { mutableStateOf<Repository.AccessRoute?>(null) }
    var badges by remember { mutableStateOf<JSONObject?>(null) }
    var contexts by remember { mutableStateOf<List<Triple<String, String, String>>>(emptyList()) }
    var reviews by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var reviewsChecked by remember { mutableStateOf(false) }
    var funding by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var fundingChecked by remember { mutableStateOf(false) }
    var threeMinute by remember { mutableStateOf<Repository.ThreeMinute?>(null) }
    var savedItemId by remember { mutableStateOf<Long?>(null) }
    var showGraph by remember { mutableStateOf(false) }
    var licenseSheet by remember { mutableStateOf<JSONObject?>(null) }

    LaunchedEffect(recordId) {
        loading = true
        Repository.record(recordId).onSuccess { rec ->
            record = rec
            if (rec != null) {
                Repository.retractionCheck(rec.id, rec.doi).onSuccess { retraction = it.severity }
                Repository.badges(rec.id).onSuccess { badges = it }
                Repository.threeMinute(rec.id).onSuccess { threeMinute = it }
            }
        }.onFailure { error = ErrorText.of(context, it) }
        loading = false
    }

    val rec = record
    Scaffold(
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = {
            CendekiaTopBar(
                stringResource(R.string.detail_title),
                settingsFlow,
                onBack = { nav.popBackStack() },
                onSettings = { nav.navigate(Routes.SETTINGS) },
            )
        },
    ) { padding ->
        when {
            loading -> LoadingBox()
            rec == null -> ErrorText(error ?: stringResource(R.string.err_not_found))
            else -> Column(
                Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp),
            ) {
                Spacer(Modifier.height(8.dp))
                RetractionBanner(retraction) { }
                Text(rec.title, style = MaterialTheme.typography.headlineMedium)
                val authorLine = rec.authors.joinToString(", ")
                if (authorLine.isNotBlank()) {
                    Spacer(Modifier.height(6.dp))
                    Text(authorLine, style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                val meta = listOfNotNull(rec.venue, rec.year?.toString(), rec.kindLabel).joinToString(" · ")
                Text(meta, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.outline)

                Spacer(Modifier.height(10.dp))
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    rec.oaStatus.takeIf { it != "unknown" }?.let { AssistChip(onClick = {}, label = { Text(it) }) }
                    badges?.let { b ->
                        if (b.optBoolean("in_doaj", false)) AssistChip(onClick = {}, label = { Text(stringResource(R.string.badge_doaj)) })
                        if (b.optBoolean("preprint", false)) AssistChip(onClick = {}, label = { Text(stringResource(R.string.badge_preprint)) })
                        // `sinta_level` is null both when a journal is unranked and when no
                        // table shipped, so the two cases use different wording: a level
                        // chip when known, the "unavailable" string when there is no data
                        // at all. `tool_sinta_missing` existed for this and was never shown.
                        when {
                            b.optInt("sinta_level", 0) > 0 ->
                                AssistChip(onClick = {}, label = { Text(stringResource(R.string.badge_sinta, b.optInt("sinta_level"))) })
                            !b.optBoolean("sinta_available", false) && rec.issn.isNotEmpty() ->
                                AssistChip(onClick = {}, label = { Text(stringResource(R.string.tool_sinta_missing)) })
                        }
                    }
                    rec.citationCount?.let { AssistChip(onClick = {}, label = { Text("${stringResource(R.string.detail_citations)}: $it") }) }
                    rec.license?.let {
                        AssistChip(
                            onClick = {
                                scope.launch {
                                    val english = settingsFlow?.language == "en"
                                    Repository.licenseInfo(rec.id, english)
                                        .onSuccess { licenseSheet = it }
                                        .onFailure { err -> snackbar(scope, snackbarHostState, ErrorText.of(context, err)) }
                                }
                            },
                            label = { Text(it) },
                        )
                    }
                }

                Spacer(Modifier.height(10.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(onClick = {
                        scope.launch {
                            Repository.libraryAdd(rec.id).onSuccess { id ->
                                savedItemId = id
                                snackbar(scope, snackbarHostState, context.getString(R.string.detail_saved))
                            }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                        }
                    }) { Text(stringResource(R.string.detail_save)) }
                    OutlinedButton(onClick = {
                        scope.launch {
                            val text = Repository.quickCitation(rec.id, null).getOrElse { "" }
                            clipboard.setText(AnnotatedString(text))
                            snackbar(scope, snackbarHostState, context.getString(R.string.common_copied))
                        }
                    }) { Text(stringResource(R.string.detail_cite)) }
                    IconButton(onClick = {
                        val url = rec.urls.firstOrNull() ?: rec.doi?.let { "https://doi.org/$it" } ?: return@IconButton
                        runCatching {
                            context.startActivity(Intent(Intent.ACTION_SEND).apply {
                                type = "text/plain"
                                putExtra(Intent.EXTRA_TEXT, "${rec.title}\n$url")
                            })
                        }.onFailure { snackbar(scope, snackbarHostState, context.getString(R.string.common_failed)) }
                    }) { Icon(Icons.Outlined.Share, contentDescription = stringResource(R.string.common_share)) }
                }

                savedItemId?.let { itemId ->
                    Spacer(Modifier.height(8.dp))
                    OutlinedButton(onClick = { nav.navigate(Routes.reader(itemId)) }) {
                        Icon(Icons.Outlined.Download, null, Modifier.size(18.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(stringResource(R.string.detail_open_pdf))
                    }
                }

                if (rec.urls.isNotEmpty()) {
                    Spacer(Modifier.height(10.dp))
                    rec.urls.take(2).forEach { url ->
                        Text(
                            url,
                            style = MaterialTheme.typography.bodySmall.copy(textDecoration = TextDecoration.Underline),
                            color = MaterialTheme.colorScheme.primary,
                            modifier = Modifier.padding(vertical = 2.dp),
                            maxLines = 1,
                        )
                        TextButton(onClick = {
                            runCatching {
                                context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
                            }.onFailure { snackbar(scope, snackbarHostState, context.getString(R.string.common_failed)) }
                        }) {
                            Icon(Icons.Outlined.Language, null, Modifier.size(16.dp))
                            Spacer(Modifier.width(4.dp))
                            Text(stringResource(R.string.detail_open_url))
                        }
                    }
                }

                SectionTitle(stringResource(R.string.detail_abstract))
                Text(
                    rec.abstractText?.takeIf { it.isNotBlank() } ?: stringResource(R.string.detail_abstract_empty),
                    style = app.cendekia.ui.theme.Reading,
                )

                threeMinute?.takeIf { it.available }?.let { tm ->
                    SectionTitle(stringResource(R.string.detail_three_minute))
                    tm.highlights.forEach { line ->
                        Text("• $line", style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(vertical = 2.dp))
                    }
                    Text("${tm.wordCount} words", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.outline)
                }

                SectionTitle(stringResource(R.string.detail_access))
                if (access == null) {
                    OutlinedButton(onClick = {
                        scope.launch {
                            Repository.access(rec.id).onSuccess { access = it }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                        }
                    }) { Text(stringResource(R.string.detail_access)) }
                } else {
                    val route = access!!
                    if (route.free.isNotEmpty()) {
                        Text(stringResource(R.string.detail_free_copies), style = MaterialTheme.typography.titleMedium)
                        route.free.forEach { loc ->
                            Text(
                                "${loc.optString("version")} · ${loc.optString("via")}",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            TextButton(onClick = {
                                runCatching {
                                    context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(loc.optString("url"))))
                                }.onFailure { snackbar(scope, snackbarHostState, context.getString(R.string.common_failed)) }
                            }) { Text(loc.optString("url"), maxLines = 1) }
                        }
                    }
                    route.email?.let { email ->
                        Text(stringResource(R.string.detail_email_author), style = MaterialTheme.typography.titleMedium)
                        Text(email.optString("subject"), style = MaterialTheme.typography.bodySmall)
                        TextButton(onClick = {
                            clipboard.setText(AnnotatedString(email.optString("body")))
                            snackbar(scope, snackbarHostState, context.getString(R.string.common_copied))
                        }) {
                            Icon(Icons.Outlined.ContentCopy, null, Modifier.size(16.dp))
                            Spacer(Modifier.width(4.dp))
                            Text(stringResource(R.string.common_copy))
                        }
                        TextButton(onClick = {
                            val mail = email.optString("email").ifBlank { "" }
                            runCatching {
                                context.startActivity(Intent(Intent.ACTION_SENDTO, Uri.parse("mailto:$mail?subject=${Uri.encode(email.optString("subject"))}&body=${Uri.encode(email.optString("body"))}")))
                            }.onFailure { snackbar(scope, snackbarHostState, context.getString(R.string.common_failed)) }
                        }) { Text(stringResource(R.string.detail_email_author)) }
                    }
                    route.proxy?.let { proxy ->
                        Text(stringResource(R.string.detail_campus_proxy), style = MaterialTheme.typography.titleMedium)
                        TextButton(onClick = {
                            runCatching {
                                context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(proxy.optString("url"))))
                            }.onFailure { snackbar(scope, snackbarHostState, context.getString(R.string.common_failed)) }
                        }) { Text(proxy.optString("url"), maxLines = 1) }
                    }
                    route.alternatives.forEach { alt ->
                        Text("• ${alt.title}", style = MaterialTheme.typography.bodySmall, maxLines = 2)
                    }
                }

                SectionTitle(stringResource(R.string.detail_citation_contexts))
                if (contexts.isEmpty()) {
                    TextButton(onClick = {
                        scope.launch {
                            Repository.citationContexts(rec.id).onSuccess { contexts = it }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                        }
                    }) { Text(stringResource(R.string.common_open)) }
                } else {
                    contexts.take(6).forEach { (title, intents, text) ->
                        Text(title, style = MaterialTheme.typography.titleMedium, maxLines = 1)
                        Text("“$text”", style = MaterialTheme.typography.bodySmall)
                        Text(intents, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.outline)
                    }
                }

                SectionTitle(stringResource(R.string.detail_open_reviews))
                if (!reviewsChecked) {
                    TextButton(onClick = {
                        scope.launch {
                            Repository.openReviews(rec.id)
                                .onSuccess { reviews = it; reviewsChecked = true }
                                .onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                        }
                    }) { Text(stringResource(R.string.common_open)) }
                } else if (reviews.isEmpty()) {
                    Text(stringResource(R.string.common_none), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.outline)
                } else {
                    reviews.take(5).forEach { r ->
                        val body = listOf(r.optString("rating"), r.optString("summary"), r.optString("title"), r.optString("doi"))
                            .filter { it.isNotBlank() }
                            .joinToString(" · ")
                            .take(200)
                        Text("${r.optString("source")}: $body", style = MaterialTheme.typography.bodySmall)
                    }
                }

                SectionTitle(stringResource(R.string.detail_funding))
                if (!fundingChecked) {
                    TextButton(onClick = {
                        scope.launch {
                            Repository.funding(rec.id)
                                .onSuccess { funding = it; fundingChecked = true }
                                .onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                        }
                    }) { Text(stringResource(R.string.common_open)) }
                } else if (funding.isEmpty()) {
                    Text(stringResource(R.string.common_none), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.outline)
                } else {
                    funding.forEach { Text("• ${it.optString("type")}: ${it.optString("text").take(300)}", style = MaterialTheme.typography.bodySmall) }
                }

                SectionTitle(stringResource(R.string.detail_graph))
                OutlinedButton(onClick = { showGraph = !showGraph }) { Text(stringResource(R.string.detail_graph)) }
                if (showGraph) {
                    CitationGraphBlock(rec.id)
                }

                SectionTitle(stringResource(R.string.detail_sources))
                rec.providers.distinct().forEach { provider ->
                    Text(provider, style = MaterialTheme.typography.bodySmall)
                }
                SourceLine(rec.providers.joinToString(", "), rec.fetchedAt)

                Spacer(Modifier.height(28.dp))
            }
        }
    }

    licenseSheet?.let { info ->
        ModalBottomSheet(onDismissRequest = { licenseSheet = null }) {
            Column(Modifier.padding(20.dp)) {
                Text(info.optString("short").ifBlank { info.optString("id") }, style = MaterialTheme.typography.titleLarge)
                Spacer(Modifier.height(6.dp))
                Text(
                    stringResource(if (info.optBoolean("can_share")) R.string.detail_license_share_ok else R.string.detail_license_share_no),
                    style = MaterialTheme.typography.bodyMedium,
                )
                val attr = info.optString("attribution")
                if (attr.isNotBlank()) {
                    Spacer(Modifier.height(8.dp))
                    Text(attr, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Spacer(Modifier.height(8.dp))
                    OutlinedButton(onClick = {
                        clipboard.setText(AnnotatedString(attr))
                        licenseSheet = null
                        snackbar(scope, snackbarHostState, context.getString(R.string.common_copied))
                    }) { Text(stringResource(R.string.detail_license_attribution)) }
                }
                Spacer(Modifier.height(20.dp))
            }
        }
    }
}

@Composable
private fun CitationGraphBlock(recordId: String) {
    var graph by remember { mutableStateOf<Repository.Graph?>(null) }
    var failed by remember { mutableStateOf(false) }
    LaunchedEffect(recordId) {
        // Without the failure branch this block spins forever on a network error, which
        // reads as "still loading" when nothing is coming.
        Repository.citationGraph(recordId, 60)
            .onSuccess { graph = it }
            .onFailure { failed = true }
    }
    val g = graph
    if ((g == null && failed) || (g != null && g.nodes.isEmpty())) {
        EmptyState(stringResource(R.string.graph_unavailable))
    } else if (g == null) {
        LoadingBox()
    } else {
        app.cendekia.ui.components.GraphCanvas(
            nodes = g.nodes.mapNotNull { n ->
                val id = n.optString("id")
                val title = n.optString("title")
                if (id.isBlank()) null else id to title
            },
            edges = g.edges.map { e -> e.optString("from") to e.optString("to") },
            modifier = Modifier.fillMaxWidth().height(240.dp),
        )
    }
}
