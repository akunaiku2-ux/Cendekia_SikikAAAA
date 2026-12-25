@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@file:Suppress("Deprecation", "UnusedImport")

package app.cendekia.ui.screens

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.ScrollableTabRow
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLifecycleOwner
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.navigation.NavController
import app.cendekia.AppViewModel
import app.cendekia.R
import app.cendekia.data.ErrorText
import app.cendekia.data.Repository
import app.cendekia.ui.Routes
import app.cendekia.ui.components.CendekiaTopBar
import app.cendekia.ui.components.EmptyState
import app.cendekia.ui.components.ErrorText
import app.cendekia.ui.components.LoadingBox
import app.cendekia.ui.components.SectionTitle
import app.cendekia.ui.components.snackbar
import com.google.mlkit.vision.barcode.BarcodeScanning
import com.google.mlkit.vision.common.InputImage
import com.google.mlkit.vision.text.TextRecognition
import com.google.mlkit.vision.text.latin.TextRecognizerOptions
import java.util.concurrent.Executors
import kotlinx.coroutines.launch
import org.json.JSONObject

private val toolTabs = listOf(
    R.string.tool_scan,
    R.string.tool_quality,
    R.string.tool_alerts,
    R.string.tool_opps,
    R.string.tool_storage,
    R.string.ai_title,
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ToolsScreen(nav: NavController, vm: AppViewModel) {
    val settingsFlow by vm.settings.collectAsState()
    var tab by remember { mutableStateOf(0) }
    val snackbarHostState = remember { SnackbarHostState() }
    Scaffold(
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = {
            CendekiaTopBar(
                stringResource(R.string.tools_title),
                settingsFlow,
                onSettings = { nav.navigate(Routes.SETTINGS) },
            )
        },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            androidx.compose.material3.ScrollableTabRow(selectedTabIndex = tab) {
                toolTabs.forEachIndexed { index, res ->
                    androidx.compose.material3.Tab(selected = tab == index, onClick = { tab = index }, text = { Text(stringResource(res), maxLines = 1) })
                }
            }
            when (tab) {
                0 -> ScanTab(snackbarHostState)
                1 -> QualityTab()
                2 -> AlertsTab()
                3 -> OpportunitiesScreen(nav, embedded = true, snackbarHostState = snackbarHostState)
                4 -> StorageTab(snackbarHostState)
                else -> AiTab(snackbarHostState)
            }
        }
    }
}

@androidx.annotation.OptIn(androidx.camera.core.ExperimentalGetImage::class)
@Composable
private fun ScanTab(snackbarHostState: SnackbarHostState) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val lifecycleOwner = LocalLifecycleOwner.current
    var mode by remember { mutableStateOf("text") }
    var hasPermission by remember {
        mutableStateOf(ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED)
    }
    val permissionLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        hasPermission = granted
    }
    var result by remember { mutableStateOf("") }
    var lastQr by remember { mutableStateOf("") }
    var scanKind by remember { mutableStateOf("") }
    var translation by remember { mutableStateOf("") }
    var translateOn by remember { mutableStateOf(false) }
    val recognizer = remember { TextRecognition.getClient(TextRecognizerOptions.DEFAULT_OPTIONS) }
    val barcodeScanner = remember { BarcodeScanning.getClient() }
    val executor = remember { Executors.newSingleThreadExecutor() }
    var provider by remember { mutableStateOf<ProcessCameraProvider?>(null) }

    DisposableEffect(Unit) {
        onDispose {
            provider?.unbindAll()
            recognizer.close()
            barcodeScanner.close()
            executor.shutdown()
        }
    }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            FilterChip(selected = mode == "text", onClick = { mode = "text" }, label = { Text(stringResource(R.string.tool_scan_text)) })
            FilterChip(selected = mode == "qr", onClick = { mode = "qr" }, label = { Text(stringResource(R.string.tool_scan_qr)) })
            FilterChip(selected = translateOn, onClick = { translateOn = !translateOn }, label = { Text(stringResource(R.string.tool_scan_translate)) })
        }
        if (!hasPermission) {
            Button(onClick = { permissionLauncher.launch(Manifest.permission.CAMERA) }) {
                Text(stringResource(R.string.tool_scan_permission))
            }
        } else {
            Box(Modifier.fillMaxWidth().height(320.dp).padding(vertical = 8.dp)) {
                AndroidView(
                    modifier = Modifier.fillMaxSize(),
                    factory = { ctx ->
                        val previewView = PreviewView(ctx)
                        val cameraProviderFuture = ProcessCameraProvider.getInstance(ctx)
                        cameraProviderFuture.addListener({
                            val cameraProvider = cameraProviderFuture.get()
                            provider = cameraProvider
                            val preview = Preview.Builder().build().also { it.setSurfaceProvider(previewView.surfaceProvider) }
                            val analysis = ImageAnalysis.Builder().setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST).build()
                            analysis.setAnalyzer(executor) { imageProxy ->
                                val mediaImage = imageProxy.image
                                if (mediaImage == null) {
                                    imageProxy.close()
                                    return@setAnalyzer
                                }
                                val image = InputImage.fromMediaImage(mediaImage, imageProxy.imageInfo.rotationDegrees)
                                if (mode == "qr") {
                                    barcodeScanner.process(image)
                                        .addOnSuccessListener { barcodes ->
                                            barcodes.firstOrNull()?.rawValue?.let { value ->
                                                if (value != lastQr) {
                                                    lastQr = value
                                                    result = value
                                                    scanKind = "qr"
                                                    scope.launch {
                                                        // QR may be a DOI/URL: resolve through lookup when possible.
                                                        Repository.lookup(value).onSuccess { rec ->
                                                            if (rec != null) {
                                                                Repository.libraryAdd(rec.id)
                                                                snackbar(scope, snackbarHostState, rec.title)
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        .addOnCompleteListener { imageProxy.close() }
                                } else {
                                    recognizer.process(image)
                                        .addOnSuccessListener { text ->
                                            val content = text.text.trim()
                                            if (content.length > 20) {
                                                result = content
                                                scanKind = "text"
                                            }
                                        }
                                        .addOnCompleteListener { imageProxy.close() }
                                }
                            }
                            runCatching {
                                cameraProvider.unbindAll()
                                cameraProvider.bindToLifecycle(lifecycleOwner, CameraSelector.DEFAULT_BACK_CAMERA, preview, analysis)
                            }
                        }, ContextCompat.getMainExecutor(ctx))
                        previewView
                    },
                )
            }
        }
        if (result.isNotBlank()) {
            Text(stringResource(R.string.tool_scan_result), style = MaterialTheme.typography.titleMedium)
            OutlinedTextField(result, { result = it }, modifier = Modifier.fillMaxWidth(), minLines = 4)
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Button(onClick = {
                    scope.launch {
                        Repository.createNote("scan", result)
                            .onSuccess { snackbar(scope, snackbarHostState, context.getString(R.string.common_done)) }
                            .onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                    }
                }) { Text(stringResource(R.string.tool_scan_to_note)) }
                OutlinedButton(onClick = {
                    scope.launch {
                        Repository.statcheck(result).onSuccess { check ->
                            result = result + "\n\n---\n" + check.toString(2)
                        }
                    }
                }) { Text(stringResource(R.string.tool_quality_statcheck)) }
            }
            if (translateOn) {
                OutlinedButton(onClick = {
                    scope.launch { translation = translateText(context, result) }
                }) { Text(stringResource(R.string.tool_scan_translate)) }
                if (translation.isNotBlank()) Text(translation, style = MaterialTheme.typography.bodyMedium)
            }
        }
        Spacer(Modifier.height(24.dp))
    }
}

private suspend fun translateText(context: android.content.Context, text: String): String {
    val recognizer = com.google.mlkit.nl.languageid.LanguageIdentification.getClient()
    val identifier = try {
        kotlinx.coroutines.suspendCancellableCoroutine<String?> { cont ->
            recognizer.identifyLanguage(text)
                .addOnSuccessListener { cont.resumeWith(Result.success(it)) }
                .addOnFailureListener { cont.resumeWith(Result.success(null)) }
        }
    } finally {
        recognizer.close()
    }
    val source = identifier?.takeIf { it != "und" && it.isNotBlank() } ?: "en"
    val target = if (source == "id") "en" else "id"
    val options = com.google.mlkit.nl.translate.TranslatorOptions.Builder()
        .setSourceLanguage(source)
        .setTargetLanguage(target)
        .build()
    val translator = com.google.mlkit.nl.translate.Translation.getClient(options)
    return try {
        val ready = kotlinx.coroutines.suspendCancellableCoroutine<Boolean> { cont ->
            translator.downloadModelIfNeeded()
                .addOnSuccessListener { cont.resumeWith(Result.success(true)) }
                .addOnFailureListener { cont.resumeWith(Result.success(false)) }
        }
        if (!ready) return text
        kotlinx.coroutines.suspendCancellableCoroutine<String?> { cont ->
            translator.translate(text)
                .addOnSuccessListener { cont.resumeWith(Result.success(it)) }
                .addOnFailureListener { cont.resumeWith(Result.success(null)) }
        } ?: text
    } finally {
        translator.close()
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun QualityTab() {
    val context = androidx.compose.ui.platform.LocalContext.current
    val scope = rememberCoroutineScope()
    var text by remember { mutableStateOf("") }
    var paraphrase by remember { mutableStateOf("") }
    var title by remember { mutableStateOf("") }
    var statResult by remember { mutableStateOf<JSONObject?>(null) }
    var grimResult by remember { mutableStateOf<JSONObject?>(null) }
    var overlap by remember { mutableStateOf<app.cendekia.data.OverlapResult?>(null) }
    var novelty by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var journalQuery by remember { mutableStateOf("") }
    var isIssn by remember { mutableStateOf(false) }
    var journal by remember { mutableStateOf<JSONObject?>(null) }
    var claimText by remember { mutableStateOf("") }
    var claim by remember { mutableStateOf<JSONObject?>(null) }
    var error by remember { mutableStateOf<String?>(null) }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        OutlinedTextField(text, { text = it }, label = { Text(stringResource(R.string.tool_quality_text)) }, modifier = Modifier.fillMaxWidth(), minLines = 4)
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Button(onClick = {
                scope.launch { Repository.statcheck(text).onSuccess { statResult = it }.onFailure { error = ErrorText.of(context, it) } }
            }) { Text(stringResource(R.string.tool_quality_statcheck)) }
            OutlinedButton(onClick = {
                scope.launch { Repository.grim(text).onSuccess { grimResult = it }.onFailure { error = ErrorText.of(context, it) } }
            }) { Text(stringResource(R.string.tool_quality_grim)) }
        }
        statResult?.let { r ->
            SectionTitle(stringResource(R.string.tool_quality_statcheck))
            Text(
                stringResource(R.string.tool_stats_summary, r.optInt("checked"), r.optInt("inconsistencies"), r.optInt("decision_errors")),
                style = MaterialTheme.typography.bodyMedium,
            )
            objsOf(r, "findings").take(8).forEach { f ->
                Text(
                    "• ${f.optString("reported_p")} → ${"%.4f".format(f.optDouble("computed_p"))}" + (if (f.optBoolean("decision_error")) " ⚠" else ""),
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            if (r.optInt("checked") == 0) {
                Text(stringResource(R.string.tool_no_findings), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.outline)
            }
        }
        grimResult?.let { r ->
            SectionTitle(stringResource(R.string.tool_quality_grim))
            Text(stringResource(R.string.tool_grim_summary, r.optInt("inconsistent")), style = MaterialTheme.typography.bodyMedium)
            objsOf(r, "items").take(8).forEach { i ->
                Text(
                    "• mean ${i.optDouble("mean")}, n ${i.optInt("n")} · " + (if (i.optBoolean("possible")) "OK" else "GRIM-inconsistent"),
                    style = MaterialTheme.typography.bodySmall,
                    color = if (i.optBoolean("possible")) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.error,
                )
            }
        }

        SectionTitle(stringResource(R.string.tool_quality_overlap))
        OutlinedTextField(paraphrase, { paraphrase = it }, label = { Text(stringResource(R.string.tool_quality_paraphrase)) }, modifier = Modifier.fillMaxWidth(), minLines = 3)
        OutlinedButton(onClick = {
            scope.launch { Repository.overlap(text, paraphrase).onSuccess { overlap = it }.onFailure { error = ErrorText.of(context, it) } }
        }) { Text(stringResource(R.string.tool_quality_overlap)) }
        overlap?.let { o ->
            Text(
                stringResource(R.string.tool_overlap_values, o.containment * 100, o.jaccard * 100),
                style = MaterialTheme.typography.bodyMedium,
            )
            if (o.longestCommonWords > 0) {
                Text(
                    stringResource(R.string.tool_overlap_longest, o.longestCommonWords),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.outline,
                )
            }
            o.flaggedSentences.take(5).forEach { sentence ->
                Text("• “$sentence”", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
            }
        }

        SectionTitle(stringResource(R.string.tool_quality_novelty))
        OutlinedTextField(title, { title = it }, label = { Text(stringResource(R.string.tool_quality_title)) }, modifier = Modifier.fillMaxWidth())
        OutlinedButton(onClick = {
            scope.launch { Repository.novelty(title).onSuccess { novelty = it }.onFailure { error = ErrorText.of(context, it) } }
        }) { Text(stringResource(R.string.tool_quality_novelty)) }
        novelty.take(8).forEach { c ->
            val meta = listOfNotNull(
                c.optInt("year", 0).takeIf { it > 0 }?.toString(),
                c.optString("campus").takeIf { it.isNotBlank() },
            ).joinToString(" · ")
            val suffix = if (meta.isNotBlank()) " ($meta)" else ""
            Text(
                "• ${"%.0f".format(c.optDouble("score", 0.0) * 100)}% · ${c.optString("title")}$suffix",
                style = MaterialTheme.typography.bodySmall,
                maxLines = 2,
            )
        }

        SectionTitle(stringResource(R.string.tool_claim))
        Text(stringResource(R.string.tool_claim_hint), style = MaterialTheme.typography.bodySmall)
        OutlinedTextField(
            claimText,
            { claimText = it },
            label = { Text(stringResource(R.string.tool_claim_text)) },
            modifier = Modifier.fillMaxWidth(),
            minLines = 2,
        )
        OutlinedButton(onClick = {
            error = null
            scope.launch {
                Repository.claimCheck(claimText).onSuccess { claim = it }.onFailure { error = ErrorText.of(context, it) }
            }
        }) { Text(stringResource(R.string.tool_claim_check)) }
        claim?.let { c ->
            val official = c.optJSONArray("official")
            if (official == null || official.length() == 0) {
                Text(stringResource(R.string.tool_claim_none), style = MaterialTheme.typography.bodySmall)
            } else {
                for (k in 0 until official.length()) {
                    val row = official.optJSONObject(k) ?: continue
                    Text(
                        "${row.optString("variable")} · ${row.optString("region")} ${row.optString("period")} · ${row.optDouble("value")}",
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
                // Never present this as a verdict: the core deliberately says "suggested
                // match, not right/wrong" because BPS variable naming is fuzzy.
                if (!c.isNull("delta")) {
                    Text(
                        stringResource(R.string.tool_claim_delta, c.optDouble("delta")),
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
                Text(c.optString("note"), style = MaterialTheme.typography.bodySmall)
            }
        }

        SectionTitle(stringResource(R.string.tool_journal))
        Text(stringResource(R.string.tool_journal_hint), style = MaterialTheme.typography.bodySmall)
        Row(verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
            OutlinedTextField(journalQuery, { journalQuery = it }, label = { Text(stringResource(R.string.tool_journal_query)) }, modifier = Modifier.weight(1f), singleLine = true)
            TextButton(onClick = { isIssn = !isIssn }) { Text(if (isIssn) "ISSN" else stringResource(R.string.tool_journal_name)) }
        }
        OutlinedButton(onClick = {
            scope.launch { Repository.journal(journalQuery, isIssn).onSuccess { journal = it }.onFailure { error = ErrorText.of(context, it) } }
        }) { Text(stringResource(R.string.tool_journal_query)) }
        journal?.let { r ->
            Text(r.optString("query").ifBlank { journalQuery }, style = MaterialTheme.typography.titleMedium)
            val indicators = objsOf(r, "indicators")
            if (indicators.isEmpty()) Text(stringResource(R.string.common_none), style = MaterialTheme.typography.bodySmall)
            indicators.forEach { ind ->
                val status = ind.optString("status")
                val color = when (status) {
                    "positive" -> MaterialTheme.colorScheme.secondary
                    "negative" -> MaterialTheme.colorScheme.error
                    else -> MaterialTheme.colorScheme.outline
                }
                Text(
                    "• ${ind.optString("id")}: ${ind.optString("detail")}",
                    style = MaterialTheme.typography.bodySmall,
                    color = color,
                )
            }
            if (r.optString("checklist_url").isNotBlank()) {
                Text(r.optString("checklist_url"), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.primary)
            }
        }
        error?.let { ErrorText(it) }
        Spacer(Modifier.height(24.dp))
    }
}

private fun objsOf(o: JSONObject, key: String): List<JSONObject> {
    val arr = o.optJSONArray(key) ?: return emptyList()
    return (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
}

@Composable
private fun AlertsTab() {
    val context = androidx.compose.ui.platform.LocalContext.current
    val scope = rememberCoroutineScope()
    var alerts by remember { mutableStateOf<List<app.cendekia.data.Alert>>(emptyList()) }
    var error by remember { mutableStateOf<String?>(null) }
    fun refresh() {
        scope.launch {
            Repository.alerts()
                .onSuccess { alerts = it }
                .onFailure { error = ErrorText.of(context, it) }
        }
    }
    LaunchedEffect(Unit) { refresh() }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Button(onClick = {
                scope.launch {
                    Repository.checkAlerts().onSuccess { refresh() }.onFailure { error = ErrorText.of(context, it) }
                }
            }) { Text(stringResource(R.string.tool_alerts_check)) }
            OutlinedButton(onClick = { refresh() }) { Text(stringResource(R.string.common_refresh)) }
        }
        error?.let { ErrorText(it) }
        if (alerts.isEmpty()) EmptyState(stringResource(R.string.tool_alerts_empty))
        alerts.forEach { alert ->
            androidx.compose.material3.Surface(
                tonalElevation = 1.dp,
                modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp),
                shape = androidx.compose.foundation.shape.RoundedCornerShape(12.dp),
                onClick = { scope.launch { Repository.alertRead(alert.id) } },
            ) {
                Column(Modifier.padding(12.dp)) {
                    Text(alert.title, style = MaterialTheme.typography.titleMedium)
                    Text(alert.body, style = MaterialTheme.typography.bodySmall, maxLines = 3)
                    Text(alert.kind, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.outline)
                }
            }
        }
        Spacer(Modifier.height(24.dp))
    }
}

@Composable
private fun StorageTab(snackbarHostState: SnackbarHostState) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var cache by remember { mutableStateOf<Pair<Long, Long>?>(null) }
    var night by remember { mutableStateOf<JSONObject?>(null) }
    var start by remember { mutableStateOf("23:00") }
    var end by remember { mutableStateOf("06:00") }
    var queue by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var queuePaused by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        Repository.queueStatus().onSuccess { queuePaused = it }
        Repository.cacheStats().onSuccess { cache = it }
        Repository.nightWindow().onSuccess {
            night = it
            start = it.optString("start", "23:00")
            end = it.optString("end", "06:00")
        }
        Repository.queueItems().onSuccess { queue = it }
    }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        SectionTitle(stringResource(R.string.tool_storage_cache))
        cache?.let { (entries, bytes) ->
            Text(stringResource(R.string.tool_cache_bytes, app.cendekia.util.humanBytes(bytes)) + " · $entries", style = MaterialTheme.typography.bodyMedium)
        }
        OutlinedButton(onClick = {
            scope.launch {
                Repository.clearCache()
                    // A silent failure here is the worst kind: the user believes the
                    // megabytes are gone when they are still on disk.
                    .onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                    .onSuccess {
                        Repository.cacheStats().onSuccess { cache = it }
                        snackbar(scope, snackbarHostState, context.getString(R.string.common_done))
                    }
            }
        }) { Text(stringResource(R.string.tool_storage_clear)) }

        SectionTitle(stringResource(R.string.tool_night))
        Text(stringResource(R.string.tool_night_hint), style = MaterialTheme.typography.bodySmall)
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            OutlinedTextField(start, { start = it }, label = { Text(stringResource(R.string.tool_night_start)) }, modifier = Modifier.weight(1f), singleLine = true)
            OutlinedTextField(end, { end = it }, label = { Text(stringResource(R.string.tool_night_end)) }, modifier = Modifier.weight(1f), singleLine = true)
        }
        Button(onClick = {
            scope.launch {
                Repository.setNightWindow(start, end, wifi = true, charging = false)
                    .onSuccess { snackbar(scope, snackbarHostState, context.getString(R.string.common_done)) }
                    .onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
            }
        }) { Text(stringResource(R.string.common_save)) }

        SectionTitle(stringResource(R.string.tool_queue))
        if (queuePaused) {
            Text(stringResource(R.string.tool_queue_paused), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.error)
        }
        queue.take(20).forEach { item ->
            Text("${item.optString("status")} · ${item.optString("url").take(60)}", style = MaterialTheme.typography.bodySmall)
        }
        if (queue.isEmpty()) EmptyState(stringResource(R.string.tool_queue_empty))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = {
                scope.launch {
                    Repository.runQueue()
                        .onSuccess { res ->
                            val msg = if (res.optBoolean("paused", false)) {
                                context.getString(R.string.tool_queue_paused)
                            } else {
                                context.getString(R.string.common_done)
                            }
                            snackbar(scope, snackbarHostState, msg)
                            Repository.queueItems().onSuccess { queue = it }
                        }
                        .onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                }
            }) { Text(stringResource(R.string.tool_queue_run)) }
            OutlinedButton(onClick = {
                scope.launch {
                    val call = if (queuePaused) Repository.queueResume() else Repository.queuePause()
                    call.onSuccess {
                        queuePaused = !queuePaused
                        snackbar(scope, snackbarHostState, context.getString(R.string.common_done))
                    }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                }
            }) {
                Text(stringResource(if (queuePaused) R.string.tool_queue_resume else R.string.tool_queue_pause))
            }
        }
        Spacer(Modifier.height(24.dp))
    }
}

/**
 * BYOK assistant (spec F41).
 *
 * Runs only when the user presses the button: no background calls, no key, nothing is
 * sent anywhere unless asked. The disclaimer is not decoration -- AI output is
 * unverified, and this app's whole point is verifiable sources.
 */
@Composable
private fun AiTab(snackbarHostState: SnackbarHostState) {
    val context = androidx.compose.ui.platform.LocalContext.current
    val scope = rememberCoroutineScope()
    var prompt by remember { mutableStateOf("") }
    var answer by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    // stringResource is @Composable: hoist every label used inside scope.launch.
    val titleLabel = stringResource(R.string.ai_title)
    val insertedLabel = stringResource(R.string.ai_insert_note)

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        Text(stringResource(R.string.ai_note), style = MaterialTheme.typography.bodySmall)
        OutlinedTextField(
            prompt,
            { prompt = it },
            label = { Text(stringResource(R.string.ai_prompt)) },
            modifier = Modifier.fillMaxWidth(),
            minLines = 3,
        )
        Spacer(Modifier.height(6.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Button(
                enabled = prompt.isNotBlank() && !busy,
                onClick = {
                    error = null
                    busy = true
                    answer = null
                    scope.launch {
                        Repository.aiComplete(
                            system = "Anda asisten akademik. Jawab ringkas dalam bahasa Indonesia " +
                                "dan sebutkan bila suatu klaim butuh verifikasi.",
                            prompt = prompt,
                        )
                            .onSuccess { answer = it }
                            .onFailure { error = ErrorText.of(context, it) }
                        busy = false
                    }
                },
            ) { Text(stringResource(R.string.ai_prompt)) }
            OutlinedButton(
                enabled = !answer.isNullOrBlank(),
                onClick = {
                    val text = answer ?: return@OutlinedButton
                    scope.launch {
                        Repository.createNote(titleLabel, text)
                            .onSuccess {
                                answer = null
                                prompt = ""
                                snackbar(scope, snackbarHostState, insertedLabel)
                            }
                            .onFailure {
                                snackbar(scope, snackbarHostState, ErrorText.of(context, it))
                            }
                    }
                },
            ) { Text(stringResource(R.string.ai_insert_note)) }
        }
        if (busy) LoadingBox()
        error?.let { ErrorText(it) }
        answer?.let { text ->
            Spacer(Modifier.height(8.dp))
            androidx.compose.material3.Surface(tonalElevation = 1.dp) {
                Text(text, modifier = Modifier.padding(12.dp), style = MaterialTheme.typography.bodyMedium)
            }
            Spacer(Modifier.height(6.dp))
            Text(
                stringResource(R.string.ai_disclaimer),
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.outline,
            )
        }
        Spacer(Modifier.height(24.dp))
    }
}
