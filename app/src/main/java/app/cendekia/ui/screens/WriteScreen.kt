@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@file:Suppress("Deprecation", "UnusedImport")

package app.cendekia.ui.screens

import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.ScrollableTabRow
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.navigation.NavController
import app.cendekia.R
import app.cendekia.data.ErrorText
import app.cendekia.data.Repository
import app.cendekia.ui.Routes
import app.cendekia.ui.components.CendekiaTopBar
import app.cendekia.ui.components.CitationCheckCard
import app.cendekia.ui.components.EmptyState
import app.cendekia.ui.components.ErrorText
import app.cendekia.ui.components.SectionTitle
import app.cendekia.ui.components.snackbar
import java.io.File
import kotlinx.coroutines.launch
import org.json.JSONObject

private val writeTabs = listOf(
    R.string.write_tab_thesis,
    R.string.write_tab_matrix,
    R.string.write_tab_cite,
    R.string.write_tab_check,
    R.string.write_tab_checklist,
    R.string.write_tab_export,
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun WriteScreen(nav: NavController) {
    var tab by remember { mutableStateOf(0) }
    val snackbarHostState = remember { SnackbarHostState() }
    Scaffold(
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = { CendekiaTopBar(stringResource(R.string.write_title), null) },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            androidx.compose.material3.ScrollableTabRow(selectedTabIndex = tab) {
                writeTabs.forEachIndexed { index, res ->
                    androidx.compose.material3.Tab(selected = tab == index, onClick = { tab = index }, text = { Text(stringResource(res), maxLines = 1) })
                }
            }
            when (tab) {
                0 -> ThesisTab(nav, snackbarHostState)
                1 -> MatrixTab(nav, snackbarHostState)
                2 -> CiteTab(snackbarHostState)
                3 -> CheckTab()
                4 -> ChecklistTab(nav, snackbarHostState)
                else -> ExportTab(raw = false, snackbarHostState = snackbarHostState)
            }
        }
    }
}

@Composable
private fun ThesisTab(nav: NavController, snackbarHostState: SnackbarHostState) {
    val scope = rememberCoroutineScope()
    val context = androidx.compose.ui.platform.LocalContext.current
    var projects by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var showNew by remember { mutableStateOf(false) }
    var newTitle by remember { mutableStateOf("") }
    var newDeadline by remember { mutableStateOf("") }

    fun refresh() {
        scope.launch { Repository.thesisProjects().onSuccess { projects = it } }
    }
    LaunchedEffect(Unit) { refresh() }

    Column(Modifier.fillMaxSize().padding(16.dp)) {
        Row {
            Text(stringResource(R.string.thesis_projects), style = MaterialTheme.typography.titleMedium, modifier = Modifier.weight(1f))
            Button(onClick = { showNew = true }) { Text(stringResource(R.string.common_new)) }
        }
        if (projects.isEmpty()) EmptyState(stringResource(R.string.thesis_empty))
        LazyColumn {
            items(projects) { project ->
                val id = project.optLong("id")
                Surface(onClick = { nav.navigate(Routes.thesis(id)) }, shape = RoundedCornerShape(12.dp), tonalElevation = 1.dp, modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp)) {
                    Column(Modifier.padding(12.dp)) {
                        Text(project.optString("title"), style = MaterialTheme.typography.titleMedium)
                        Text(
                            listOfNotNull(project.optString("deadline").takeIf { it.isNotBlank() }, "${project.optInt("chapters")} " + stringResource(R.string.thesis_chapters_count)).joinToString(" · "),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }
    }
    if (showNew) {
        ModalBottomSheet(onDismissRequest = { showNew = false }) {
            Column(Modifier.padding(20.dp)) {
                Text(stringResource(R.string.thesis_new), style = MaterialTheme.typography.titleLarge)
                OutlinedTextField(newTitle, { newTitle = it }, label = { Text(stringResource(R.string.thesis_title_field)) }, modifier = Modifier.fillMaxWidth())
                OutlinedTextField(newDeadline, { newDeadline = it }, label = { Text(stringResource(R.string.thesis_deadline)) }, modifier = Modifier.fillMaxWidth())
                Button(onClick = {
                    scope.launch {
                        Repository.createThesis(newTitle, newDeadline.ifBlank { null }).onSuccess {
                            showNew = false
                            newTitle = ""
                            newDeadline = ""
                            refresh()
                        }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                    }
                }, modifier = Modifier.padding(top = 8.dp)) { Text(stringResource(R.string.common_save)) }
                Spacer(Modifier.height(20.dp))
            }
        }
    }
}

@Composable
private fun MatrixTab(nav: NavController, snackbarHostState: SnackbarHostState) {
    val scope = rememberCoroutineScope()
    val context = androidx.compose.ui.platform.LocalContext.current
    var projects by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var showNew by remember { mutableStateOf(false) }
    var name by remember { mutableStateOf("") }
    LaunchedEffect(Unit) { Repository.matrixProjects().onSuccess { projects = it } }
    Column(Modifier.fillMaxSize().padding(16.dp)) {
        Row {
            Text(stringResource(R.string.matrix_projects), style = MaterialTheme.typography.titleMedium, modifier = Modifier.weight(1f))
            Button(onClick = { showNew = true }) { Text(stringResource(R.string.common_new)) }
        }
        projects.forEach { p ->
            Surface(onClick = { nav.navigate(Routes.matrix(p.optLong("id"))) }, shape = RoundedCornerShape(12.dp), tonalElevation = 1.dp, modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp)) {
                Column(Modifier.padding(12.dp)) {
                    Text(p.optString("name"), style = MaterialTheme.typography.titleMedium)
                    Text(p.optString("created_at"), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.outline)
                }
            }
        }
        if (projects.isEmpty()) EmptyState(stringResource(R.string.matrix_empty))
    }
    if (showNew) {
        ModalBottomSheet(onDismissRequest = { showNew = false }) {
            Column(Modifier.padding(20.dp)) {
                OutlinedTextField(name, { name = it }, label = { Text(stringResource(R.string.matrix_name)) }, modifier = Modifier.fillMaxWidth())
                Button(onClick = {
                    scope.launch {
                        Repository.createMatrix(name).onSuccess {
                            showNew = false
                            name = ""
                            Repository.matrixProjects().onSuccess { projects = it }
                        }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                    }
                }) { Text(stringResource(R.string.common_save)) }
                Spacer(Modifier.height(20.dp))
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun CiteTab(snackbarHostState: SnackbarHostState) {
    val scope = rememberCoroutineScope()
    val context = androidx.compose.ui.platform.LocalContext.current
    var items by remember { mutableStateOf<List<app.cendekia.data.LibraryItem>>(emptyList()) }
    var selected by remember { mutableStateOf<Set<Long>>(emptySet()) }
    var styles by remember { mutableStateOf<List<Pair<String, String>>>(emptyList()) }
    var style by remember { mutableStateOf("apa") }
    var bibliography by remember { mutableStateOf<List<String>>(emptyList()) }
    var inText by remember { mutableStateOf("") }
    var format by remember { mutableStateOf("bibtex") }
    var check by remember { mutableStateOf<Repository.CitationCheck?>(null) }
    var error by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(Unit) {
        Repository.libraryList().onSuccess { items = it }
        Repository.citationStyles().onSuccess { styles = it }
    }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        Text(stringResource(R.string.write_cite_hint), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.outline)
        androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            styles.take(12).forEach { (id, label) ->
                FilterChip(selected = style == id, onClick = { style = id }, label = { Text(label, maxLines = 1) })
            }
        }
        SectionTitle(stringResource(R.string.write_cite_select))
        items.take(30).forEach { item ->
            val checked = selected.contains(item.id)
            Surface(onClick = {
                selected = if (checked) selected - item.id else selected + item.id
            }, shape = RoundedCornerShape(8.dp), tonalElevation = if (checked) 3.dp else 1.dp, modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp)) {
                Text(
                    (if (checked) "✓ " else "") + item.title,
                    style = MaterialTheme.typography.bodySmall,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.padding(10.dp),
                )
            }
        }
        if (items.isEmpty()) EmptyState(stringResource(R.string.library_empty))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.padding(top = 8.dp)) {
            Button(onClick = {
                scope.launch {
                    val ids = items.filter { selected.contains(it.id) }.map { it.recordId }
                    Repository.bibliography(ids, style).onSuccess { bibliography = it }.onFailure { error = ErrorText.of(context, it) }
                }
            }) { Text(stringResource(R.string.write_cite_generate)) }
            OutlinedButton(onClick = {
                scope.launch {
                    val ids = items.filter { selected.contains(it.id) }.map { it.recordId }
                    Repository.inText(ids, style).onSuccess { inText = it }.onFailure { error = ErrorText.of(context, it) }
                }
            }) { Text(stringResource(R.string.write_cite_intext)) }
        }
        error?.let { ErrorText(it) }
        if (inText.isNotBlank()) {
            Surface(tonalElevation = 2.dp, modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp)) {
                Text(inText, Modifier.padding(10.dp), style = MaterialTheme.typography.bodyMedium)
            }
        }
        bibliography.forEach { Text(it, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(vertical = 2.dp)) }
        if (bibliography.isNotEmpty()) {
            SectionTitle(stringResource(R.string.write_export_title))
            androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                listOf("bibtex", "ris", "csl", "docx").forEach { fmt ->
                    FilterChip(selected = format == fmt, onClick = { format = fmt }, label = { Text(fmt) })
                }
            }
            Button(onClick = {
                scope.launch {
                    val ids = items.filter { selected.contains(it.id) }.map { it.recordId }
                    val ext = when (format) {
                        "bibtex" -> "bib"
                        "csl" -> "json"
                        else -> format
                    }
                    val target = File(context.filesDir, "exports/references-$style.$ext")
                    target.parentFile?.mkdirs()
                    Repository.exportCitations(ids, style, target, format).onSuccess {
                        snackbar(scope, snackbarHostState, target.absolutePath)
                    }.onFailure { error = ErrorText.of(context, it) }
                }
            }) { Text(stringResource(R.string.common_export)) }
        }
        Spacer(Modifier.height(24.dp))
    }
}

@Composable
private fun CheckTab() {
    val scope = rememberCoroutineScope()
    val context = androidx.compose.ui.platform.LocalContext.current
    var check by remember { mutableStateOf<Repository.CitationCheck?>(null) }
    var fitness by remember { mutableStateOf<JSONObject?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    val picker = androidx.activity.compose.rememberLauncherForActivityResult(
        androidx.activity.result.contract.ActivityResultContracts.OpenDocument(),
    ) { uri ->
        uri ?: return@rememberLauncherForActivityResult
        scope.launch {
            error = null
            check = null
            fitness = null
            val target = File(context.cacheDir, "check.docx")
            val copied = context.contentResolver.openInputStream(uri)?.use { input ->
                target.outputStream().use { output -> input.copyTo(output, 512 * 1024) }
                true
            } ?: false
            if (!copied) {
                error = context.getString(R.string.common_failed)
                return@launch
            }
            Repository.checkDocx(target).onSuccess { check = it }.onFailure { error = ErrorText.of(context, it) }
            Repository.fitness(target).onSuccess { fitness = it }
        }
    }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        Text(stringResource(R.string.write_check_hint), style = MaterialTheme.typography.bodySmall)
        OutlinedButton(onClick = { picker.launch(arrayOf("application/vnd.openxmlformats-officedocument.wordprocessingml.document", "*/*")) }) {
            Text(stringResource(R.string.write_check_pick))
        }
        error?.let { ErrorText(it) }
        check?.let { CitationCheckCard(it) }
        fitness?.let { f ->
            SectionTitle(stringResource(R.string.write_check_fitness))
            Text(
                stringResource(
                    R.string.write_fitness_metrics,
                    f.optInt("count"),
                    f.optInt("median_age"),
                    f.optDouble("share_last_5", 0.0) * 100.0,
                    f.optDouble("oa_share", 0.0) * 100.0,
                ),
                style = MaterialTheme.typography.bodySmall,
            )
            Text(
                stringResource(
                    R.string.write_fitness_types,
                    f.optInt("journals"),
                    f.optInt("books"),
                    f.optInt("other"),
                ),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.outline,
            )
        }
    }
}

@Composable
private fun ChecklistTab(nav: NavController, snackbarHostState: SnackbarHostState) {
    val scope = rememberCoroutineScope()
    val context = androidx.compose.ui.platform.LocalContext.current
    var templates by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var lists by remember { mutableStateOf<List<app.cendekia.data.Checklist>>(emptyList()) }
    var error by remember { mutableStateOf<String?>(null) }
    fun refresh() {
        scope.launch {
            error = null
            Repository.checklistTemplates()
                .onSuccess { templates = it }
                .onFailure { error = ErrorText.of(context, it) }
            Repository.checklists()
                .onSuccess { lists = it }
                .onFailure { error = ErrorText.of(context, it) }
        }
    }
    LaunchedEffect(Unit) { refresh() }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        error?.let { ErrorText(it) }
        SectionTitle(stringResource(R.string.checklist_templates))
        androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            templates.forEach { t ->
                AssistChip(onClick = {
                    scope.launch {
                        Repository.instantiateChecklist(t.optString("key"))
                            .onSuccess { refresh() }
                            .onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                    }
                }, label = { Text(t.optString("name"), maxLines = 1) })
            }
        }
        SectionTitle(stringResource(R.string.checklist_mine))
        lists.forEach { list ->
            val progress = if (list.total > 0) list.done.toFloat() / list.total else 0f
            Surface(onClick = { nav.navigate(Routes.checklist(list.id)) }, shape = RoundedCornerShape(12.dp), tonalElevation = 1.dp, modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp)) {
                Column(Modifier.padding(12.dp)) {
                    Text(list.name, style = MaterialTheme.typography.titleMedium)
                    LinearProgressIndicator(progress = { progress }, modifier = Modifier.fillMaxWidth().padding(top = 6.dp))
                    Text("${list.done}/${list.total}", style = MaterialTheme.typography.labelSmall)
                }
            }
        }
        if (lists.isEmpty()) EmptyState(stringResource(R.string.checklist_empty))
    }
}

@Composable
fun ExportTab(raw: Boolean, snackbarHostState: SnackbarHostState = remember { SnackbarHostState() }) {
    val scope = rememberCoroutineScope()
    val context = androidx.compose.ui.platform.LocalContext.current
    var traffic by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var error by remember { mutableStateOf<String?>(null) }
    var preview by remember { mutableStateOf<JSONObject?>(null) }
    var bundle by remember { mutableStateOf<File?>(null) }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        SectionTitle(stringResource(R.string.export_full))
        Text(stringResource(R.string.export_full_hint), style = MaterialTheme.typography.bodySmall)
        OutlinedButton(onClick = {
            scope.launch {
                val target = File(context.filesDir, "exports/cendekia-${System.currentTimeMillis()}.zip")
                target.parentFile?.mkdirs()
                Repository.exportAll(target).onSuccess { snackbar(scope, snackbarHostState, target.absolutePath) }.onFailure { error = ErrorText.of(context, it) }
            }
        }) { Text(stringResource(R.string.export_full)) }

        SectionTitle(stringResource(R.string.export_bundle))
        OutlinedButton(onClick = {
            scope.launch {
                Repository.libraryList().onSuccess { items ->
                    val target = File(context.filesDir, "exports/share-${System.currentTimeMillis()}.cendekia")
                    target.parentFile?.mkdirs()
                    Repository.shareBundle(items.map { it.recordId }, target).onSuccess {
                        bundle = target
                        Repository.previewBundle(target).onSuccess { preview = it }
                    }.onFailure { error = ErrorText.of(context, it) }
                }
            }
        }) { Text(stringResource(R.string.export_bundle_create)) }
        bundle?.let { file ->
            preview?.let { p ->
                Text(
                    stringResource(R.string.export_bundle_summary, p.optInt("records"), p.optInt("notes"), p.optInt("highlights")),
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            Button(onClick = {
                scope.launch {
                    Repository.importBundle(file)
                        .onSuccess { snackbar(scope, snackbarHostState, context.getString(R.string.common_done)) }
                        .onFailure { error = ErrorText.of(context, it) }
                }
            }) { Text(stringResource(R.string.export_bundle_import)) }
            OutlinedButton(onClick = {
                // F54: share sheet via the FileProvider declared in the manifest.
                val uri = androidx.core.content.FileProvider.getUriForFile(context, "${context.packageName}.files", file)
                val send = android.content.Intent(android.content.Intent.ACTION_SEND).apply {
                    type = "application/octet-stream"
                    putExtra(android.content.Intent.EXTRA_STREAM, uri)
                    addFlags(android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION)
                }
                context.startActivity(android.content.Intent.createChooser(send, context.getString(R.string.export_bundle_share)))
            }) { Text(stringResource(R.string.export_bundle_share)) }
            QrCodePanel(reference = file.name)
        }

        SectionTitle(stringResource(R.string.export_zotero))
        OutlinedButton(onClick = {
            scope.launch {
                Repository.libraryList().onSuccess { items ->
                    Repository.zoteroPush(items.map { it.recordId }).onSuccess {
                        snackbar(scope, snackbarHostState, context.getString(R.string.zotero_sent, it))
                    }.onFailure { error = ErrorText.of(context, it) }
                }
            }
        }) { Text(stringResource(R.string.export_zotero)) }
        error?.let { ErrorText(it) }

        SectionTitle(stringResource(R.string.tool_traffic))
        OutlinedButton(onClick = {
            scope.launch { Repository.traffic().onSuccess { traffic = it }.onFailure { error = ErrorText.of(context, it) } }
        }) { Text(stringResource(R.string.common_refresh)) }
        traffic.take(20).forEach { row ->
            Text(
                "${row.optString("host")} (${row.optString("day")}) · ${row.optInt("requests")} req · ${app.cendekia.util.humanBytes(row.optLong("bytes"))}",
                style = MaterialTheme.typography.bodySmall,
            )
        }
        Spacer(Modifier.height(24.dp))
    }
}

/** F54: single reference QR (zxing core, on-device, no network). */
@Composable
private fun QrCodePanel(reference: String) {
    var bitmap by remember { mutableStateOf<android.graphics.Bitmap?>(null) }
    LaunchedEffect(reference) {
        bitmap = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Default) {
            runCatching {
                val matrix = com.google.zxing.qrcode.QRCodeWriter().encode(reference, com.google.zxing.BarcodeFormat.QR_CODE, 480, 480)
                val bmp = android.graphics.Bitmap.createBitmap(matrix.width, matrix.height, android.graphics.Bitmap.Config.ARGB_8888)
                for (x in 0 until matrix.width) {
                    for (y in 0 until matrix.height) {
                        bmp.setPixel(x, y, if (matrix.get(x, y)) android.graphics.Color.BLACK else android.graphics.Color.WHITE)
                    }
                }
                bmp
            }.getOrNull()
        }
    }
    SectionTitle(stringResource(R.string.export_qr))
    bitmap?.let { bmp ->
        androidx.compose.foundation.Image(
            bmp.asImageBitmap(),
            contentDescription = stringResource(R.string.export_qr),
            modifier = Modifier.fillMaxWidth(),
        )
    }
}
