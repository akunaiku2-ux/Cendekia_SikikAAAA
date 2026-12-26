@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@file:Suppress("Deprecation", "UnusedImport")

package app.cendekia.ui.screens

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Bookmark
import androidx.compose.material.icons.outlined.ContentCopy
import androidx.compose.material.icons.outlined.Highlight
import androidx.compose.material.icons.outlined.Remove
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Slider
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
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.dp
import androidx.navigation.NavController
import app.cendekia.R
import app.cendekia.data.ErrorText
import app.cendekia.data.Repository
import app.cendekia.ui.components.CendekiaTopBar
import app.cendekia.ui.components.ErrorText
import app.cendekia.ui.components.snackbar
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File
import java.net.URL

private data class RenderedPage(val bitmap: Bitmap, val chunks: List<JSONObject>, val text: String)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ReaderScreen(nav: NavController, itemId: Long) {
    val scope = rememberCoroutineScope()
    val snackbarHostState = remember { SnackbarHostState() }
    val clipboard = LocalClipboardManager.current
    val context = androidx.compose.ui.platform.LocalContext.current
    var pdfFile by remember { mutableStateOf<File?>(null) }
    var missing by remember { mutableStateOf(false) }
    var unavailable by remember { mutableStateOf<String?>(null) }
    var page by remember { mutableStateOf(0) }
    var pageCount by remember { mutableStateOf(0) }
    var rendered by remember { mutableStateOf<RenderedPage?>(null) }
    var scale by remember { mutableStateOf(2.0f) }
    var zoom by remember { mutableStateOf(1.0f) }
    var offset by remember { mutableStateOf(Offset.Zero) }
    var outline by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var sections by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var highlights by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var showSearch by remember { mutableStateOf(false) }
    var showOutline by remember { mutableStateOf(false) }
    var showHighlight by remember { mutableStateOf(false) }
    var searchNeedle by remember { mutableStateOf("") }
    var searchHits by remember { mutableStateOf<List<Int>>(emptyList()) }
    var libraryTitle by remember { mutableStateOf("") }

    // Resolve the local PDF: saved file path, local cache, else download the best OA link.
    LaunchedEffect(itemId) {
        Repository.libraryList().onSuccess { items ->
            val item = items.firstOrNull { it.id == itemId }
            libraryTitle = item?.title.orEmpty()
            val savedPage = ((item?.lastPage ?: 1L).toInt() - 1).coerceAtLeast(0)
            if (savedPage > 0) page = savedPage
            val existing = item?.filePath?.let { File(it) }
            if (existing != null && existing.exists() && isValidPdf(existing)) {
                pdfFile = existing
                return@onSuccess
            }
            val cached = File(File(context.filesDir, "downloads"), "item-$itemId.pdf")
            if (isValidPdf(cached)) {
                pdfFile = cached
                return@onSuccess
            } else if (cached.exists()) {
                cached.delete()
            }
            val recordId = item?.recordId
            if (recordId != null) {
                Repository.record(recordId).onSuccess { rec ->
                    val target = rec?.oaLocations?.firstOrNull { it.isPdf }?.url ?: rec?.oaLocations?.firstOrNull()?.url ?: rec?.urls?.firstOrNull()
                    if (target == null) {
                        missing = true
                        return@onSuccess
                    }
                    scope.launch {
                        val file = withContext(Dispatchers.IO) { downloadPdf(context, target, itemId) }
                        if (file == null) {
                            missing = true
                        } else {
                            pdfFile = file
                        }
                    }
                }.onFailure { missing = true }
            } else {
                missing = true
            }
        }.onFailure { missing = true }
    }

    LaunchedEffect(pdfFile) {
        val file = pdfFile ?: return@LaunchedEffect
        Repository.pdfPages(file).onSuccess { count ->
            pageCount = count
            if (count > 0 && page >= count) page = count - 1
            Repository.pdfOutline(file).onSuccess { outline = it }
            Repository.pdfSections(file).onSuccess { sections = it }
        }.onFailure {
            unavailable = ErrorText.of(context, it)
        }
        Repository.highlights(itemId).onSuccess { highlights = it }
    }

    LaunchedEffect(pdfFile, page, scale) {
        val file = pdfFile ?: return@LaunchedEffect
        Repository.pdfRender(file, page, scale).onSuccess { p ->
            val bitmap = withContext(Dispatchers.Default) {
                val bmp = Bitmap.createBitmap(p.width, p.height, Bitmap.Config.ARGB_8888)
                val pixels = IntArray(p.width * p.height)
                var i = 0
                var j = 0
                while (i + 2 < p.rgb.size && j < pixels.size) {
                    val r = p.rgb[i].toInt() and 0xFF
                    val g = p.rgb[i + 1].toInt() and 0xFF
                    val b = p.rgb[i + 2].toInt() and 0xFF
                    pixels[j] = (0xFF shl 24) or (r shl 16) or (g shl 8) or b
                    i += 3
                    j++
                }
                bmp.setPixels(pixels, 0, p.width, 0, 0, p.width, p.height)
                bmp
            }
            val (text, chunks) = Repository.pdfText(file, page).getOrElse { "" to emptyList() }
            rendered = RenderedPage(bitmap, chunks, text)
            Repository.setLastPage(itemId, (page + 1).toLong())
        }.onFailure { unavailable = ErrorText.of(context, it) }
    }

    val file = pdfFile
    Scaffold(
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = {
            CendekiaTopBar(
                stringResource(R.string.reader_title),
                null,
                onBack = { nav.popBackStack() },
            )
        },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            when {
                missing -> ErrorText(stringResource(R.string.reader_pdf_missing))
                unavailable != null -> ErrorText(stringResource(R.string.reader_pdf_unavailable) + "\n${unavailable}")
                file == null -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { CircularProgressIndicator() }
                else -> {
                    Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                        IconButton(onClick = { if (page > 0) page-- }) { Icon(Icons.Outlined.Remove, "prev") }
                        Text("${page + 1} / $pageCount", style = MaterialTheme.typography.labelLarge)
                        IconButton(onClick = { if (page + 1 < pageCount) page++ }) { Icon(Icons.Outlined.Add, "next") }
                        Spacer(Modifier.weight(1f))
                        IconButton(onClick = { showOutline = true }) { Icon(Icons.Outlined.Bookmark, null) }
                        IconButton(onClick = { showSearch = true }) { Icon(Icons.Outlined.Search, stringResource(R.string.reader_search)) }
                        IconButton(onClick = { showHighlight = true }) { Icon(Icons.Outlined.Highlight, stringResource(R.string.reader_highlight)) }
                        IconButton(onClick = {
                            rendered?.let { clipboard.setText(AnnotatedString(it.text)) }
                            snackbar(scope, snackbarHostState, context.getString(R.string.common_copied))
                        }) { Icon(Icons.Outlined.ContentCopy, stringResource(R.string.reader_copy)) }
                    }
                    Slider(
                        value = scale / 4f,
                        onValueChange = { scale = (it * 4f).coerceIn(0.6f, 4f) },
                        modifier = Modifier.padding(horizontal = 12.dp),
                    )
                    Box(
                        Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surfaceVariant)
                            .pointerInput(Unit) {
                                detectTransformGestures { _, pan, zoomChange, _ ->
                                    zoom = (zoom * zoomChange).coerceIn(0.6f, 5f)
                                    offset += pan
                                }
                            }
                            .pointerInput(rendered) {
                                detectTapGestures(onLongPress = { tap ->
                                    val page0 = rendered ?: return@detectTapGestures
                                    val bmp = page0.bitmap
                                    val scaleFactor = size.width / bmp.width.toFloat()
                                    val xPx = (tap.x - offset.x) / (zoom * scaleFactor)
                                    val yPx = (tap.y - offset.y) / (zoom * scaleFactor)
                                    val xPt = xPx / scale
                                    val yPt = (bmp.height - yPx) / scale
                                    val hit = page0.chunks.firstOrNull { chunk ->
                                        val l = chunk.optDouble("left", 0.0)
                                        val r = chunk.optDouble("right", 0.0)
                                        val top = chunk.optDouble("top", 0.0)
                                        val bottom = chunk.optDouble("bottom", 0.0)
                                        xPt >= l - 4.0 && xPt <= r + 4.0 && yPt >= bottom - 4.0 && yPt <= top + 4.0
                                    }
                                    if (hit != null) {
                                        val midY = (hit.optDouble("top", 0.0) + hit.optDouble("bottom", 0.0)) / 2.0
                                        val lineChunks = page0.chunks
                                            .filter { c ->
                                                val cy = (c.optDouble("top", 0.0) + c.optDouble("bottom", 0.0)) / 2.0
                                                kotlin.math.abs(cy - midY) <= 8.0
                                            }
                                            .sortedBy { it.optDouble("left", 0.0) }
                                        val line = buildString {
                                            var prevRight: Double? = null
                                            for (c in lineChunks) {
                                                val chunkText = c.optString("text")
                                                if (chunkText.isEmpty()) continue
                                                val left = c.optDouble("left", 0.0)
                                                val right = c.optDouble("right", left)
                                                if (prevRight != null && left - prevRight > 1.5 &&
                                                    isNotEmpty() && !last().isWhitespace() && !chunkText.first().isWhitespace()
                                                ) {
                                                    append(' ')
                                                }
                                                append(chunkText)
                                                prevRight = maxOf(prevRight ?: right, right)
                                            }
                                        }.trim()
                                        val quote = line.ifBlank { hit.optString("text") }
                                        scope.launch {
                                            Repository.addHighlight(itemId, (page + 1).toLong(), quote, "amber", null, null, null)
                                            Repository.highlights(itemId).onSuccess { highlights = it }
                                            snackbar(scope, snackbarHostState, context.getString(R.string.reader_highlight))
                                        }
                                    }
                                })
                            },
                        contentAlignment = Alignment.TopStart,
                    ) {
                        rendered?.let { page0 ->
                            Box(
                                Modifier.graphicsLayer {
                                    scaleX = zoom
                                    scaleY = zoom
                                    translationX = offset.x
                                    translationY = offset.y
                                    transformOrigin = androidx.compose.ui.graphics.TransformOrigin(0f, 0f)
                                },
                            ) {
                                Image(
                                    bitmap = page0.bitmap.asImageBitmap(),
                                    contentDescription = libraryTitle.ifBlank { "PDF" },
                                    modifier = Modifier.fillMaxWidth(),
                                )
                            }
                        }
                    }
                }
            }
        }
    }

    if (showSearch) {
        ModalBottomSheet(onDismissRequest = { showSearch = false }) {
            Column(Modifier.padding(20.dp)) {
                Text(stringResource(R.string.reader_search), style = MaterialTheme.typography.titleLarge)
                OutlinedTextField(searchNeedle, { searchNeedle = it }, singleLine = true, modifier = Modifier.fillMaxWidth())
                TextButton(onClick = {
                    val f = pdfFile ?: return@TextButton
                    scope.launch { Repository.pdfSearch(f, searchNeedle).onSuccess { searchHits = it }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) } }
                }) { Text(stringResource(R.string.common_search)) }
                LazyRow {
                    items(searchHits) { hit ->
                        TextButton(onClick = { page = hit; showSearch = false }) { Text("${hit + 1}") }
                    }
                }
                Spacer(Modifier.height(20.dp))
            }
        }
    }
    if (showOutline) {
        ModalBottomSheet(onDismissRequest = { showOutline = false }) {
            Column(Modifier.padding(20.dp).verticalScroll(rememberScrollState())) {
                Text(stringResource(R.string.reader_outline), style = MaterialTheme.typography.titleLarge)
                outline.take(80).forEach { node ->
                    Row(Modifier.fillMaxWidth().padding(start = (node.optInt("depth") * 12).dp, top = 4.dp)) {
                        TextButton(onClick = {
                            node.optInt("page", -1).takeIf { it >= 0 }?.let { page = it }
                            showOutline = false
                        }) { Text(node.optString("title"), maxLines = 1) }
                    }
                }
                if (sections.isNotEmpty()) {
                    Text(stringResource(R.string.reader_sections), style = MaterialTheme.typography.titleMedium)
                    sections.take(30).forEach { s ->
                        TextButton(onClick = { page = s.optInt("page"); showOutline = false }) {
                            Text("${s.optString("kind")} · p${s.optInt("page") + 1}")
                        }
                    }
                }
                Spacer(Modifier.height(20.dp))
            }
        }
    }
    if (showHighlight) {
        ModalBottomSheet(onDismissRequest = { showHighlight = false }) {
            Column(Modifier.padding(20.dp).verticalScroll(rememberScrollState())) {
                Text(stringResource(R.string.library_highlights), style = MaterialTheme.typography.titleLarge)
                highlights.forEach { h ->
                    Surface(tonalElevation = 1.dp, modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp)) {
                        Column(Modifier.padding(10.dp)) {
                            Text("p${h.optLong("page")} · ${h.optString("color")}", style = MaterialTheme.typography.labelSmall)
                            Text(h.optString("quote"), style = MaterialTheme.typography.bodySmall, maxLines = 4)
                            TextButton(onClick = {
                                scope.launch {
                                    Repository.flashcardFromHighlight(h.optLong("id"), null)
                                    snackbar(scope, snackbarHostState, context.getString(R.string.flashcard_from_highlight))
                                }
                            }) { Text(stringResource(R.string.flashcard_from_highlight)) }
                        }
                    }
                }
                if (highlights.isEmpty()) Text(stringResource(R.string.common_none), style = MaterialTheme.typography.bodySmall)
                Spacer(Modifier.height(20.dp))
            }
        }
    }
}

private fun isValidPdf(file: File): Boolean {
    if (!file.exists() || file.length() < 1024L) return false
    return runCatching {
        val buf = ByteArray(1024)
        val read = file.inputStream().use { it.read(buf) }
        if (read < 5) false
        else String(buf, 0, read, Charsets.US_ASCII).contains("%PDF-")
    }.getOrDefault(false)
}

private fun downloadPdf(context: android.content.Context, url: String, itemId: Long): File? = runCatching {
    val dir = File(context.filesDir, "downloads").apply { mkdirs() }
    val target = File(dir, "item-$itemId.pdf")
    val tmp = File(dir, "item-$itemId.pdf.tmp")
    var currentUrl = url
    var conn: java.net.HttpURLConnection? = null
    try {
        for (hop in 0..5) {
            val parsed = URL(currentUrl)
            if (parsed.protocol != "https" && parsed.protocol != "http") return@runCatching null
            val next = (parsed.openConnection() as? java.net.HttpURLConnection) ?: return@runCatching null
            next.instanceFollowRedirects = false
            next.connectTimeout = 15_000
            next.readTimeout = 60_000
            next.setRequestProperty("User-Agent", "Cendekia/1.0 (https://github.com/akunaiku2-ux/Cendekia_SikikAAAA)")
            val code = next.responseCode
            if (code in 300..399) {
                val loc = next.getHeaderField("Location")?.takeIf { it.isNotBlank() }
                next.disconnect()
                if (loc == null || hop == 5) return@runCatching null
                currentUrl = URL(parsed, loc).toString()
                continue
            }
            conn = next
            break
        }
        val active = conn ?: return@runCatching null
        if (active.responseCode !in 200..299) return@runCatching null
        active.inputStream.use { input ->
            tmp.outputStream().use { output -> input.copyTo(output, 256 * 1024) }
        }
        if (!isValidPdf(tmp)) {
            tmp.delete()
            return@runCatching null
        }
        if (target.exists()) target.delete()
        if (!tmp.renameTo(target)) {
            tmp.copyTo(target, overwrite = true)
            tmp.delete()
        }
        if (isValidPdf(target)) target else null
    } finally {
        conn?.disconnect()
        if (tmp.exists()) tmp.delete()
    }
}.getOrNull()
