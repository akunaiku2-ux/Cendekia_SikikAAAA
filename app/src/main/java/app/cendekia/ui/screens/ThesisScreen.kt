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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.LinearProgressIndicator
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
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.navigation.NavController
import app.cendekia.R
import app.cendekia.data.Chapter
import app.cendekia.data.ErrorText
import app.cendekia.data.Repository
import app.cendekia.ui.components.CendekiaTopBar
import app.cendekia.ui.components.EmptyState
import app.cendekia.ui.components.SectionTitle
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ThesisScreen(nav: NavController, projectId: Long) {
    val scope = rememberCoroutineScope()
    val snackbarHostState = remember { SnackbarHostState() }
    // Every write here is silent on failure by construction (onSuccess-only chains);
    // route the failures to the snackbar that already exists on this screen.
    val context = androidx.compose.ui.platform.LocalContext.current
    fun report(err: Throwable) {
        scope.launch { snackbarHostState.showSnackbar(ErrorText.of(context, err)) }
    }
    var chapters by remember { mutableStateOf<List<Chapter>>(emptyList()) }
    var meetings by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var usingRecord by remember { mutableStateOf<JSONArray?>(null) }
    var newChapter by remember { mutableStateOf("") }
    var newTarget by remember { mutableStateOf("") }
    var editingChapter by remember { mutableStateOf<Chapter?>(null) }
    var words by remember { mutableStateOf("") }
    var status by remember { mutableStateOf("draft") }
    var meetingOpen by remember { mutableStateOf(false) }
    var meetingDate by remember { mutableStateOf("") }
    var meetingAdvisor by remember { mutableStateOf("") }
    var meetingNotes by remember { mutableStateOf("") }
    var bindOpen by remember { mutableStateOf(false) }
    var bindChapter by remember { mutableStateOf<Chapter?>(null) }

    fun refresh() {
        scope.launch {
            Repository.chapters(projectId).onSuccess { chapters = it }.onFailure { report(it) }
            Repository.meetings(projectId).onSuccess { meetings = it }.onFailure { report(it) }
        }
    }
    LaunchedEffect(projectId) { refresh() }

    Scaffold(
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = { CendekiaTopBar(stringResource(R.string.thesis_title), null, onBack = { nav.popBackStack() }) },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
            val totalWords = chapters.sumOf { it.current }
            Text(stringResource(R.string.thesis_total_words, totalWords), style = MaterialTheme.typography.titleMedium)
            chapters.forEach { chapter ->
                Surface(tonalElevation = 1.dp, onClick = {
                    editingChapter = chapter
                    words = chapter.current.toString()
                    status = chapter.status
                }, modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp)) {
                    Column(Modifier.padding(12.dp)) {
                        Text(chapter.title, style = MaterialTheme.typography.titleMedium)
                        val progress = if (chapter.target > 0) (chapter.current.toFloat() / chapter.target).coerceIn(0f, 1f) else 0f
                        LinearProgressIndicator(progress = { progress }, modifier = Modifier.fillMaxWidth())
                        Row {
                            Text("${chapter.current}/${chapter.target}", style = MaterialTheme.typography.labelSmall)
                            Spacer(Modifier.weight(1f))
                            Text(chapter.status, style = MaterialTheme.typography.labelSmall)
                        }
                    }
                }
            }
            if (chapters.isEmpty()) EmptyState(stringResource(R.string.thesis_no_chapters))

            Row(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                OutlinedTextField(newChapter, { newChapter = it }, label = { Text(stringResource(R.string.thesis_chapter_title)) }, modifier = Modifier.weight(1f), singleLine = true)
                OutlinedTextField(newTarget, { newTarget = it.filter(Char::isDigit) }, label = { Text(stringResource(R.string.thesis_target)) }, modifier = Modifier.weight(0.5f), singleLine = true)
            }
            Button(onClick = {
                scope.launch {
                    Repository.addChapter(projectId, newChapter, newTarget.toLongOrNull())
                        .onSuccess {
                            newChapter = ""
                            newTarget = ""
                            refresh()
                        }
                        .onFailure { report(it) }
                }
            }) { Text(stringResource(R.string.thesis_add_chapter)) }

            SectionTitle(stringResource(R.string.thesis_meetings))
            meetings.forEach { m ->
                Text("${m.optString("date")} · ${m.optString("advisor")}", style = MaterialTheme.typography.bodySmall)
                Text(m.optString("notes"), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            OutlinedButton(onClick = { meetingOpen = true }) { Text(stringResource(R.string.thesis_add_meeting)) }

            SectionTitle(stringResource(R.string.thesis_using))
            OutlinedButton(onClick = { bindChapter = chapters.firstOrNull(); bindOpen = true }) {
                Text(stringResource(R.string.thesis_chapters_using))
            }
            usingRecord?.let { arr ->
                (0 until arr.length()).forEach { i ->
                    val o = arr.optJSONObject(i)
                    Text(
                        "• ${o?.optString("project_title")} — ${o?.optString("chapter_id")}",
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
            }
            Spacer(Modifier.height(32.dp))
        }
    }

    editingChapter?.let { chapter ->
        ModalBottomSheet(onDismissRequest = { editingChapter = null }) {
            Column(Modifier.padding(20.dp)) {
                Text(chapter.title, style = MaterialTheme.typography.titleLarge)
                OutlinedTextField(words, { words = it.filter(Char::isDigit) }, label = { Text(stringResource(R.string.thesis_words)) }, modifier = Modifier.fillMaxWidth())
                androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("draft" to R.string.thesis_status_draft, "revising" to R.string.thesis_status_revising, "done" to R.string.thesis_status_done).forEach { (key, res) ->
                        androidx.compose.material3.FilterChip(selected = status == key, onClick = { status = key }, label = { Text(stringResource(res)) })
                    }
                }
                Button(onClick = {
                    scope.launch {
                        Repository.updateChapter(chapter.id, words.toLongOrNull() ?: chapter.current, status)
                            .onSuccess {
                                editingChapter = null
                                refresh()
                            }
                            .onFailure { report(it) }
                    }
                }) { Text(stringResource(R.string.common_save)) }
                Spacer(Modifier.height(20.dp))
            }
        }
    }

    if (meetingOpen) {
        ModalBottomSheet(onDismissRequest = { meetingOpen = false }) {
            Column(Modifier.padding(20.dp)) {
                OutlinedTextField(meetingDate, { meetingDate = it }, label = { Text(stringResource(R.string.thesis_meeting_date)) }, modifier = Modifier.fillMaxWidth())
                OutlinedTextField(meetingAdvisor, { meetingAdvisor = it }, label = { Text(stringResource(R.string.thesis_meeting_advisor)) }, modifier = Modifier.fillMaxWidth())
                OutlinedTextField(meetingNotes, { meetingNotes = it }, label = { Text(stringResource(R.string.thesis_meeting_notes)) }, modifier = Modifier.fillMaxWidth())
                Button(onClick = {
                    scope.launch {
                        Repository.addMeeting(projectId, meetingDate, meetingAdvisor, meetingNotes)
                            .onSuccess {
                                meetingOpen = false
                                refresh()
                            }
                            .onFailure { report(it) }
                    }
                }) { Text(stringResource(R.string.common_save)) }
                Spacer(Modifier.height(20.dp))
            }
        }
    }

    if (bindOpen) {
        ModalBottomSheet(onDismissRequest = { bindOpen = false }) {
            var library by remember { mutableStateOf<List<app.cendekia.data.LibraryItem>>(emptyList()) }
            var pickedRecord by remember { mutableStateOf<String?>(null) }
            LaunchedEffect(Unit) {
                Repository.libraryList().onSuccess { library = it }.onFailure { report(it) }
            }
            Column(Modifier.padding(20.dp).verticalScroll(rememberScrollState())) {
                Text(stringResource(R.string.thesis_no_chapters), style = MaterialTheme.typography.labelSmall)
                chapters.take(10).forEach { chapter ->
                    TextButton(onClick = { bindChapter = chapter }) {
                        Text((if (chapter.id == bindChapter?.id) "✓ " else "") + chapter.title)
                    }
                }
                SectionTitle(stringResource(R.string.write_cite_select))
                library.take(10).forEach { item ->
                    TextButton(onClick = { pickedRecord = item.recordId }) {
                        Text((if (item.recordId == pickedRecord) "✓ " else "") + item.title, maxLines = 1)
                    }
                }
                Button(onClick = {
                    val chapter = bindChapter ?: return@Button
                    val record = pickedRecord ?: return@Button
                    scope.launch {
                        Repository.linkChapter(chapter.id, record)
                            .onSuccess {
                                Repository.chapterImpact(record)
                                    .onSuccess { usingRecord = JSONArray(it) }
                                    .onFailure { report(it) }
                                bindOpen = false
                            }
                            .onFailure { report(it) }
                    }
                }) { Text(stringResource(R.string.common_save)) }
                Spacer(Modifier.height(20.dp))
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ChecklistScreen(nav: NavController, checklistId: Long) {
    val scope = rememberCoroutineScope()
    val snackbarHostState = remember { SnackbarHostState() }
    val context = androidx.compose.ui.platform.LocalContext.current
    var items by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var name by remember { mutableStateOf("") }
    var progress by remember { mutableStateOf(0.0) }
    fun report(err: Throwable) {
        scope.launch { snackbarHostState.showSnackbar(ErrorText.of(context, err)) }
    }
    fun refresh() {
        scope.launch {
            Repository.checklistItems(checklistId).onSuccess { items = it }.onFailure { report(it) }
            Repository.checklistProgress(checklistId).onSuccess { progress = it }
        }
    }
    LaunchedEffect(checklistId) {
        Repository.checklists()
            .onSuccess { list -> name = list.firstOrNull { it.id == checklistId }?.name.orEmpty() }
            .onFailure { report(it) }
        refresh()
    }
    Scaffold(
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = { CendekiaTopBar(name.ifBlank { stringResource(R.string.checklist_title) }, null, onBack = { nav.popBackStack() }) },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
            LinearProgressIndicator(
                progress = { progress.toFloat().coerceIn(0f, 1f) },
                modifier = Modifier.fillMaxWidth().padding(top = 8.dp, bottom = 4.dp),
            )
            Text(
                "${(progress * 100).toInt()}%",
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.outline,
                modifier = Modifier.padding(bottom = 8.dp),
            )
            items.forEach { item ->
                val done = item.optBoolean("done", false) || item.optInt("done") == 1
                Surface(tonalElevation = 1.dp, modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp), onClick = {
                    scope.launch {
                        Repository.checklistDone(item.optLong("id"), !done)
                            .onSuccess { refresh() }
                            .onFailure { report(it) }
                    }
                }) {
                    Row(Modifier.padding(12.dp)) {
                        Text(if (done) "☑" else "☐", style = MaterialTheme.typography.titleMedium, modifier = Modifier.padding(end = 8.dp))
                        Column {
                            Text(item.optString("title"), style = MaterialTheme.typography.bodyMedium)
                            val hint = item.optString("hint")
                            if (hint.isNotBlank()) Text(hint, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.outline)
                        }
                    }
                }
            }
            if (items.isEmpty()) EmptyState(stringResource(R.string.common_none))
            Spacer(Modifier.height(24.dp))
        }
    }
}
