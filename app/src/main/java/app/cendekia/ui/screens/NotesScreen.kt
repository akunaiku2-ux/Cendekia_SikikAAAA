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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.navigation.NavController
import app.cendekia.R
import app.cendekia.data.Flashcard
import app.cendekia.data.ErrorText
import app.cendekia.data.Note
import app.cendekia.data.Repository
import app.cendekia.ui.components.CendekiaTopBar
import app.cendekia.ui.components.EmptyState
import app.cendekia.ui.components.GraphCanvas
import app.cendekia.ui.components.SectionTitle
import app.cendekia.ui.components.snackbar
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlinx.coroutines.launch

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NotesScreen(nav: NavController) {
    val scope = rememberCoroutineScope()
    val snackbarHostState = remember { SnackbarHostState() }
    val context = androidx.compose.ui.platform.LocalContext.current
    var tab by remember { mutableStateOf(0) }
    var notes by remember { mutableStateOf<List<Note>>(emptyList()) }
    var query by remember { mutableStateOf("") }
    var editing by remember { mutableStateOf<Note?>(null) }
    var showEditor by remember { mutableStateOf(false) }
    var title by remember { mutableStateOf("") }
    var body by remember { mutableStateOf("") }
    var backlinks by remember { mutableStateOf<List<Note>>(emptyList()) }

    var decks by remember { mutableStateOf<List<Triple<String, Int, Int>>>(emptyList()) }
    var due by remember { mutableStateOf<List<Flashcard>>(emptyList()) }
    var reviewing by remember { mutableStateOf<Flashcard?>(null) }
    var showAddCard by remember { mutableStateOf(false) }
    var cardDeck by remember { mutableStateOf("default") }
    var cardFront by remember { mutableStateOf("") }
    var cardBack by remember { mutableStateOf("") }
    var graph by remember { mutableStateOf<Repository.Graph2?>(null) }
    var cardStats by remember { mutableStateOf<Triple<Long, Long, Double>?>(null) }

    fun refreshNotes() {
        scope.launch {
            if (query.isBlank()) Repository.notes().onSuccess { notes = it }
            else Repository.searchNotes(query).onSuccess { notes = it }
        }
    }

    fun refreshCards() {
        scope.launch {
            Repository.flashcardDecks().onSuccess { decks = it }
            Repository.dueFlashcards(limit = 40).onSuccess { due = it }
            Repository.flashcardStats().onSuccess { cardStats = it }
        }
    }

    LaunchedEffect(tab, query) {
        if (tab == 0) refreshNotes() else refreshCards()
    }
    LaunchedEffect(tab) {
        if (tab == 2) Repository.notesGraph().onSuccess { graph = it }
    }

    Scaffold(
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = { CendekiaTopBar(stringResource(R.string.notes_title), null, onBack = { nav.popBackStack() }) },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            Row(Modifier.padding(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf(R.string.notes_tab_notes, R.string.notes_tab_cards, R.string.notes_tab_graph).forEachIndexed { index, res ->
                    FilterChip(selected = tab == index, onClick = { tab = index }, label = { Text(stringResource(res)) })
                }
            }
            when (tab) {
                0 -> Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
                    Row {
                        OutlinedTextField(query, { query = it }, modifier = Modifier.weight(1f), label = { Text(stringResource(R.string.notes_search)) }, singleLine = true)
                        Spacer(Modifier.width(6.dp))
                        Button(onClick = {
                            editing = null; title = ""; body = ""; backlinks = emptyList(); showEditor = true
                        }) { Text(stringResource(R.string.notes_new)) }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        OutlinedButton(onClick = {
                            scope.launch {
                                val today = SimpleDateFormat("yyyy-MM-dd", Locale.US).format(Date())
                                Repository.dailyNote(today).onSuccess { id ->
                                    Repository.note(id).onSuccess { editing = it; title = it?.title ?: today; body = it?.body ?: ""; showEditor = true }
                                    Repository.noteBacklinks(id).onSuccess { backlinks = it }
                                }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                            }
                        }) { Text(stringResource(R.string.notes_daily)) }
                        OutlinedButton(onClick = {
                            scope.launch {
                                Repository.notesGraph().onSuccess {
                                    snackbar(scope, snackbarHostState, context.getString(R.string.notes_wikilink_hint))
                                }
                            }
                        }) { Text(stringResource(R.string.notes_link)) }
                    }
                    if (notes.isEmpty()) EmptyState(stringResource(R.string.notes_empty))
                    LazyColumn(Modifier.fillMaxSize()) {
                        items(notes, key = { it.id }) { note ->
                            Surface(shape = RoundedCornerShape(12.dp), tonalElevation = 1.dp, modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp), onClick = {
                                scope.launch {
                                    Repository.note(note.id).onSuccess { full ->
                                        editing = full
                                        title = full?.title ?: note.title
                                        body = full?.body ?: ""
                                        Repository.noteBacklinks(note.id).onSuccess { backlinks = it }
                                        showEditor = true
                                    }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                                }
                            }) {
                                Column(Modifier.padding(12.dp)) {
                                    Text(note.title.ifBlank { stringResource(R.string.notes_untitled) }, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                }
                            }
                        }
                        item { Spacer(Modifier.height(24.dp)) }
                    }
                }
                1 -> Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        Button(onClick = { showAddCard = true }) { Text(stringResource(R.string.notes_add_card)) }
                        OutlinedButton(onClick = {
                            scope.launch {
                                val target = java.io.File(context.filesDir, "exports/flashcards.csv")
                                target.parentFile?.mkdirs()
                                Repository.exportFlashcards(target)
                                    .onSuccess { snackbar(scope, snackbarHostState, target.absolutePath) }
                                    .onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                            }
                        }) { Text(stringResource(R.string.notes_export_cards)) }
                    }
                    cardStats?.let { (total, reviewed, _) ->
                        Text(
                            stringResource(R.string.notes_cards_stats, total.toInt(), reviewed.toInt()),
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.outline,
                            modifier = Modifier.padding(top = 6.dp),
                        )
                    }
                    decks.forEach { (deck, total, dueCount) ->
                        Text("$deck · $dueCount/$total", style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(vertical = 4.dp))
                    }
                    SectionTitle(stringResource(R.string.notes_due))
                    if (due.isEmpty()) EmptyState(stringResource(R.string.notes_no_due))
                    LazyColumn(Modifier.fillMaxSize()) {
                        items(due, key = { it.id }) { card ->
                            Surface(shape = RoundedCornerShape(12.dp), tonalElevation = 1.dp, modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp), onClick = { reviewing = card }) {
                                Column(Modifier.padding(12.dp)) {
                                    Text(card.front, style = MaterialTheme.typography.titleMedium, maxLines = 2)
                                    Text(card.deck, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.outline)
                                }
                            }
                        }
                        item { Spacer(Modifier.height(24.dp)) }
                    }
                }
                else -> Column(Modifier.fillMaxSize().padding(16.dp)) {
                    val g = graph
                    if (g == null || g.nodes.isEmpty()) {
                        EmptyState(stringResource(R.string.notes_graph_empty))
                    } else {
                        val nodeIds = g.nodes.map { it.first }.toHashSet()
                        GraphCanvas(
                            nodes = g.nodes.map { it.first.toString() to it.second },
                            edges = g.edges.mapNotNull { (from, to) ->
                                if (from in nodeIds && to in nodeIds) {
                                    from.toString() to to.toString()
                                } else {
                                    null
                                }
                            },
                            modifier = Modifier.fillMaxWidth().height(300.dp),
                        )
                    }
                }
            }
        }
    }

    if (showEditor) {
        ModalBottomSheet(onDismissRequest = { showEditor = false }) {
            Column(Modifier.padding(20.dp).fillMaxWidth()) {
                OutlinedTextField(title, { title = it }, label = { Text(stringResource(R.string.notes_title_field)) }, modifier = Modifier.fillMaxWidth(), singleLine = true)
                OutlinedTextField(body, { body = it }, label = { Text(stringResource(R.string.notes_body)) }, modifier = Modifier.fillMaxWidth().height(220.dp))
                Text(stringResource(R.string.notes_wikilink_hint), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.outline)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(top = 8.dp)) {
                    Button(onClick = {
                        scope.launch {
                            val current = editing
                            if (current == null) {
                                Repository.createNote(title, body)
                                    .onSuccess { showEditor = false; refreshNotes() }
                                    .onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                            } else {
                                Repository.updateNote(current.id, title, body)
                                    .onSuccess { showEditor = false; refreshNotes() }
                                    .onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                            }
                        }
                    }) { Text(stringResource(R.string.common_save)) }
                    TextButton(onClick = { showEditor = false }) { Text(stringResource(R.string.common_cancel)) }
                }
                if (backlinks.isNotEmpty()) {
                    SectionTitle(stringResource(R.string.notes_backlinks))
                    backlinks.forEach { Text("← ${it.title}", style = MaterialTheme.typography.bodySmall) }
                }
                Spacer(Modifier.height(20.dp))
            }
        }
    }

    if (reviewing != null) {
        val card = reviewing!!
        ModalBottomSheet(onDismissRequest = { reviewing = null }) {
            Column(Modifier.padding(24.dp)) {
                Text(card.front, style = MaterialTheme.typography.headlineSmall)
                Spacer(Modifier.height(12.dp))
                Text(card.back, style = MaterialTheme.typography.bodyLarge)
                Spacer(Modifier.height(16.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf(1 to R.string.card_again, 2 to R.string.card_hard, 3 to R.string.card_good, 4 to R.string.card_easy).forEach { (grade, res) ->
                        OutlinedButton(onClick = {
                            scope.launch {
                                Repository.reviewFlashcard(card.id, grade).onSuccess {
                                    reviewing = null
                                    refreshCards()
                                }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                            }
                        }) { Text(stringResource(res)) }
                    }
                }
                Spacer(Modifier.height(20.dp))
            }
        }
    }

    if (showAddCard) {
        ModalBottomSheet(onDismissRequest = { showAddCard = false }) {
            Column(Modifier.padding(20.dp)) {
                OutlinedTextField(cardDeck, { cardDeck = it }, label = { Text(stringResource(R.string.notes_deck)) }, singleLine = true)
                OutlinedTextField(cardFront, { cardFront = it }, label = { Text(stringResource(R.string.notes_front)) }, modifier = Modifier.fillMaxWidth())
                OutlinedTextField(cardBack, { cardBack = it }, label = { Text(stringResource(R.string.notes_back)) }, modifier = Modifier.fillMaxWidth())
                Row(Modifier.padding(top = 8.dp)) {
                    Button(onClick = {
                        scope.launch {
                            Repository.addFlashcard(cardDeck, cardFront, cardBack).onSuccess {
                                showAddCard = false
                                cardFront = ""
                                cardBack = ""
                                refreshCards()
                            }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                        }
                    }) { Text(stringResource(R.string.common_save)) }
                }
                Spacer(Modifier.height(20.dp))
            }
        }
    }
}
