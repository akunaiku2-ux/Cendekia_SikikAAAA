@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@file:Suppress("Deprecation", "UnusedImport")

package app.cendekia.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.navigation.NavController
import app.cendekia.R
import app.cendekia.data.ErrorText
import app.cendekia.data.Repository
import app.cendekia.ui.components.CendekiaTopBar
import app.cendekia.ui.components.EmptyState
import app.cendekia.ui.components.snackbar
import java.io.File
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MatrixScreen(nav: NavController, projectId: Long) {
    val scope = rememberCoroutineScope()
    val snackbarHostState = remember { SnackbarHostState() }
    val context = androidx.compose.ui.platform.LocalContext.current
    var table by remember { mutableStateOf<JSONObject?>(null) }
    var editing by remember { mutableStateOf<Triple<Long, Long, String>?>(null) }
    var cellText by remember { mutableStateOf("") }
    var aiFill by remember { mutableStateOf(false) }
    var newColumn by remember { mutableStateOf("") }
    var addRowOpen by remember { mutableStateOf(false) }

    fun refresh() {
        scope.launch { Repository.matrixTable(projectId).onSuccess { table = it }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) } }
    }
    LaunchedEffect(projectId) { refresh() }

    Scaffold(
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = { CendekiaTopBar(stringResource(R.string.matrix_title), null, onBack = { nav.popBackStack() }) },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            val t = table
            if (t == null) {
                EmptyState("…")
                return@Column
            }
            val columns = t.optJSONArray("columns") ?: org.json.JSONArray()
            val rows = t.optJSONArray("rows") ?: org.json.JSONArray()
            fun columnId(i: Int): Long = columns.optJSONArray(i)?.optLong(0) ?: 0L
            fun columnName(i: Int): String = columns.optJSONArray(i)?.optString(1) ?: ""

            Row(Modifier.padding(horizontal = 12.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                OutlinedTextField(newColumn, { newColumn = it }, label = { Text(stringResource(R.string.matrix_column)) }, modifier = Modifier.weight(1f), singleLine = true)
                Button(onClick = {
                    scope.launch {
                        Repository.matrixAddColumn(projectId, newColumn).onSuccess {
                            newColumn = ""
                            refresh()
                        }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                    }
                }) { Text(stringResource(R.string.common_add)) }
                OutlinedButton(onClick = { addRowOpen = true }) { Text(stringResource(R.string.matrix_row)) }
            }
            Row(Modifier.padding(horizontal = 12.dp, vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                OutlinedButton(onClick = {
                    scope.launch {
                        val target = File(context.filesDir, "exports/matrix-$projectId.csv")
                        target.parentFile?.mkdirs()
                        Repository.matrixExport(projectId, target, docx = false).onSuccess { snackbar(scope, snackbarHostState, target.absolutePath) }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                    }
                }) { Text("CSV") }
                OutlinedButton(onClick = {
                    scope.launch {
                        val target = File(context.filesDir, "exports/matrix-$projectId.docx")
                        target.parentFile?.mkdirs()
                        Repository.matrixExport(projectId, target, docx = true).onSuccess { snackbar(scope, snackbarHostState, target.absolutePath) }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                    }
                }) { Text("DOCX") }
            }
            val horizScroll = rememberScrollState()
            Row(Modifier.horizontalScroll(horizScroll).background(MaterialTheme.colorScheme.surfaceVariant).padding(vertical = 6.dp)) {
                Box(Modifier.width(150.dp).padding(horizontal = 6.dp)) {
                    Text(stringResource(R.string.matrix_study), style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.Bold)
                }
                (0 until columns.length()).forEach { i ->
                    Box(Modifier.width(140.dp).padding(horizontal = 6.dp)) {
                        Text(columnName(i), style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.Bold, maxLines = 2)
                    }
                }
            }
            Column(Modifier.verticalScroll(rememberScrollState()).weight(1f)) {
                (0 until rows.length()).forEach { r ->
                    val row = rows.optJSONObject(r) ?: return@forEach
                    Row(Modifier.horizontalScroll(horizScroll).padding(vertical = 2.dp)) {
                        Box(Modifier.width(150.dp).padding(horizontal = 6.dp)) {
                            Text(row.optString("title"), style = MaterialTheme.typography.bodySmall, maxLines = 3)
                        }
                        val cells = row.optJSONArray("cells")
                        val aiFlags = row.optJSONArray("ai_flags")
                        (0 until columns.length()).forEach { c ->
                            val content = cells?.optString(c).orEmpty()
                            val aiMade = aiFlags?.optBoolean(c, false) == true
                            Surface(
                                shape = RoundedCornerShape(6.dp),
                                tonalElevation = if (aiMade) 3.dp else 1.dp,
                                modifier = Modifier.width(140.dp).height(64.dp).padding(horizontal = 2.dp),
                                onClick = {
                                    editing = Triple(row.optLong("item_id"), columnId(c), content)
                                    cellText = content
                                    aiFill = aiMade
                                },
                            ) {
                                Text(
                                    content,
                                    style = MaterialTheme.typography.labelSmall,
                                    modifier = Modifier.padding(6.dp),
                                    maxLines = 4,
                                )
                            }
                        }
                    }
                }
                Spacer(Modifier.height(24.dp))
            }
        }
    }

    editing?.let { (itemId, columnId, _) ->
        ModalBottomSheet(onDismissRequest = { editing = null }) {
            Column(Modifier.padding(20.dp)) {
                Text(stringResource(R.string.matrix_cell), style = MaterialTheme.typography.titleLarge)
                OutlinedTextField(cellText, { cellText = it }, modifier = Modifier.fillMaxWidth(), minLines = 3)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(top = 8.dp)) {
                    Button(onClick = {
                        scope.launch {
                            Repository.matrixSetCell(projectId, itemId, columnId, cellText, ai = aiFill).onSuccess {
                                editing = null
                                refresh()
                            }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                        }
                    }) { Text(stringResource(R.string.common_save)) }
                    OutlinedButton(onClick = {
                        scope.launch {
                            Repository.matrixSetCell(projectId, itemId, columnId, cellText, ai = true).onSuccess {
                                editing = null
                                refresh()
                            }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                        }
                    }) { Text(stringResource(R.string.matrix_ai)) }
                }
                Spacer(Modifier.height(20.dp))
            }
        }
    }

    if (addRowOpen) {
        var items by remember { mutableStateOf<List<app.cendekia.data.LibraryItem>>(emptyList()) }
        LaunchedEffect(Unit) { Repository.libraryList().onSuccess { items = it } }
        ModalBottomSheet(onDismissRequest = { addRowOpen = false }) {
            Column(Modifier.padding(20.dp).verticalScroll(rememberScrollState())) {
                Text(stringResource(R.string.matrix_add_row), style = MaterialTheme.typography.titleLarge)
                items.take(20).forEach { item ->
                    TextButton(onClick = {
                        scope.launch {
                            Repository.matrixAddRow(projectId, item.id).onSuccess {
                                addRowOpen = false
                                refresh()
                            }.onFailure { snackbar(scope, snackbarHostState, ErrorText.of(context, it)) }
                        }
                    }) { Text(item.title, maxLines = 1) }
                }
                if (items.isEmpty()) EmptyState(stringResource(R.string.library_empty))
                Spacer(Modifier.height(20.dp))
            }
        }
    }
}
