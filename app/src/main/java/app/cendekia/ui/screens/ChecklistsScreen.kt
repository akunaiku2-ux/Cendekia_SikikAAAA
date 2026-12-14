@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@file:Suppress("Deprecation", "UnusedImport")

package app.cendekia.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AssistChip
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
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
import app.cendekia.data.ErrorText
import app.cendekia.data.Checklist
import app.cendekia.data.Repository
import app.cendekia.ui.Routes
import app.cendekia.ui.components.CendekiaTopBar
import app.cendekia.ui.components.EmptyState
import app.cendekia.ui.components.ErrorText
import app.cendekia.ui.components.SectionTitle
import kotlinx.coroutines.launch
import org.json.JSONObject

@Composable
fun ChecklistsScreen(nav: NavController) {
    val context = androidx.compose.ui.platform.LocalContext.current
    val scope = rememberCoroutineScope()
    var templates by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var lists by remember { mutableStateOf<List<Checklist>>(emptyList()) }
    var error by remember { mutableStateOf<String?>(null) }
    fun refresh() {
        scope.launch {
            // A checklist that fails to load must say so: an empty screen otherwise reads
            // as "you have no checklists", which is a different and wrong message.
            error = null
            Repository.checklistTemplates()
                .onSuccess { templates = it }
                .onFailure { error = ErrorText.of(context, it) }
            Repository.checklists()
                .onSuccess { lists = it }
                .onFailure { error = ErrorText.of(context, it) ?: error }
        }
    }
    LaunchedEffect(Unit) { refresh() }
    Scaffold(topBar = { CendekiaTopBar(stringResource(R.string.checklist_title), null, onBack = { nav.popBackStack() }) }) { padding ->
        Column(Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
            error?.let { ErrorText(it) }
            SectionTitle(stringResource(R.string.checklist_templates))
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                templates.forEach { t ->
                    AssistChip(
                        onClick = {
                            scope.launch {
                                Repository.instantiateChecklist(t.optString("key"))
                                    .onSuccess { refresh() }
                                    .onFailure { error = ErrorText.of(context, it) }
                            }
                        },
                        label = { Text(t.optString("name"), maxLines = 1) },
                    )
                }
            }
            SectionTitle(stringResource(R.string.checklist_mine))
            lists.forEach { list ->
                val progress = if (list.total > 0) list.done.toFloat() / list.total else 0f
                Surface(
                    onClick = { nav.navigate(Routes.checklist(list.id)) },
                    shape = RoundedCornerShape(12.dp),
                    tonalElevation = 1.dp,
                    modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp),
                ) {
                    Column(Modifier.padding(12.dp)) {
                        Text(list.name, style = MaterialTheme.typography.titleMedium)
                        LinearProgressIndicator(progress = { progress }, modifier = Modifier.fillMaxWidth().padding(top = 6.dp))
                        Text("${list.done}/${list.total}", style = MaterialTheme.typography.labelSmall)
                    }
                }
            }
            if (lists.isEmpty()) EmptyState(stringResource(R.string.checklist_empty))
            Spacer(Modifier.height(24.dp))
        }
    }
}
