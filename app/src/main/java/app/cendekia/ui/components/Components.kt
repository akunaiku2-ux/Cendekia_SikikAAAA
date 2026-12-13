@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@file:Suppress("Deprecation", "UnusedImport")

package app.cendekia.ui.components

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Article
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.MenuBook
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.Warning
import androidx.compose.material3.AssistChip
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHostState
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.cendekia.R
import app.cendekia.data.AppSettings
import app.cendekia.data.Record
import app.cendekia.util.formatMillis
import app.cendekia.util.humanBytes

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun CendekiaTopBar(title: String, settings: AppSettings?, onBack: (() -> Unit)? = null, onSettings: (() -> Unit)? = null) {
    TopAppBar(
        title = { Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis) },
        navigationIcon = {
            if (onBack != null) {
                IconButton(onClick = onBack) {
                    Icon(androidx.compose.material.icons.Icons.AutoMirrored.Outlined.ArrowBack, contentDescription = stringResource(R.string.common_back))
                }
            }
        },
        actions = {
            if (onSettings != null) {
                IconButton(onClick = onSettings) {
                    Icon(Icons.Outlined.Settings, contentDescription = stringResource(R.string.settings_title))
                }
            }
        },
        colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.surface),
    )
}

@Composable
fun StatusChip(state: String, count: Int) {
    val (label, color) = when (state) {
        "ok" -> count.toString() to MaterialTheme.colorScheme.secondary
        "timeout" -> stringResource(R.string.search_status_timeout) to MaterialTheme.colorScheme.tertiary
        "error" -> stringResource(R.string.search_status_error) to MaterialTheme.colorScheme.error
        "key_missing" -> stringResource(R.string.search_status_key_missing) to MaterialTheme.colorScheme.outline
        else -> state to MaterialTheme.colorScheme.outline
    }
    Surface(color = color.copy(alpha = 0.14f), shape = RoundedCornerShape(50)) {
        Text(label, modifier = Modifier.padding(horizontal = 8.dp, vertical = 2.dp), style = MaterialTheme.typography.labelSmall, color = color)
    }
}

@Composable
fun KindIcon(kind: String, modifier: Modifier = Modifier) {
    val icon = when (kind) {
        "book" -> Icons.Outlined.MenuBook
        "dataset" -> Icons.Outlined.Description
        "thesis" -> Icons.Outlined.Description
        else -> Icons.Outlined.Article
    }
    Icon(icon, contentDescription = kind, modifier = modifier)
}

@Composable
fun RetractionBanner(severity: String, onOpen: () -> Unit) {
    if (severity == "none" || severity.isBlank()) return
    val (text, color) = when (severity) {
        "retracted" -> stringResource(R.string.detail_retracted) to MaterialTheme.colorScheme.error
        "concern" -> stringResource(R.string.detail_retraction_concern) to MaterialTheme.colorScheme.tertiary
        else -> stringResource(R.string.detail_retraction_corrected) to MaterialTheme.colorScheme.outline
    }
    Surface(color = color.copy(alpha = 0.15f), modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).clickable(onClick = onOpen)) {
        Row(Modifier.padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.Outlined.Warning, contentDescription = null, tint = color, modifier = Modifier.size(20.dp))
            Spacer(Modifier.width(8.dp))
            Text(text, style = MaterialTheme.typography.titleMedium, color = color)
        }
    }
}

@Composable
fun RecordCard(record: Record, onClick: () -> Unit) {
    Surface(shape = RoundedCornerShape(16.dp), tonalElevation = 1.dp, modifier = Modifier.fillMaxWidth().clickable(onClick = onClick)) {
        Column(Modifier.padding(14.dp)) {
            Row(verticalAlignment = Alignment.Top) {
                KindIcon(record.kind, Modifier.padding(top = 2.dp).size(18.dp))
                Spacer(Modifier.width(8.dp))
                Column(Modifier.weight(1f)) {
                    Text(record.title, style = MaterialTheme.typography.titleMedium, maxLines = 3, overflow = TextOverflow.Ellipsis)
                    val meta = buildList {
                        if (record.authors.isNotEmpty()) add(record.authors.take(3).joinToString(", ") + if (record.authors.size > 3) " et al." else "")
                        record.venue?.let { add(it) }
                        record.year?.let { add(it.toString()) }
                    }.joinToString(" · ")
                    if (meta.isNotBlank()) {
                        Text(meta, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                if (record.hasOa) OpenBadge(record.oaStatus)
                else LockedBadge()
                if (record.isRetracted == true) {
                    StatusChip("error", 0)
                    Text(stringResource(R.string.detail_retracted), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.error)
                }
                record.citationCount?.let {
                    Text("• $it", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                Spacer(Modifier.weight(1f))
                record.providers.take(2).forEach { Text(it, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.outline) }
            }
        }
    }
}

@Composable
fun OpenBadge(status: String) {
    val label = when (status) {
        "gold" -> "OA"
        "diamond" -> "Diamond"
        "green" -> "Green"
        "hybrid" -> "Hybrid"
        "bronze" -> "Bronze"
        else -> "OA"
    }
    Surface(color = MaterialTheme.colorScheme.secondaryContainer, shape = RoundedCornerShape(6.dp)) {
        Text(label, Modifier.padding(horizontal = 6.dp, vertical = 1.dp), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSecondaryContainer)
    }
}

@Composable
fun LockedBadge() {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Icon(Icons.Outlined.Lock, contentDescription = null, modifier = Modifier.size(12.dp), tint = MaterialTheme.colorScheme.outline)
        Text(stringResource(R.string.detail_access), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.outline)
    }
}

@Composable
fun EmptyState(text: String, modifier: Modifier = Modifier) {
    Box(modifier.fillMaxWidth().padding(32.dp), contentAlignment = Alignment.Center) {
        Text(text, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
fun LoadingBox() {
    Box(Modifier.fillMaxWidth().padding(24.dp), contentAlignment = Alignment.Center) {
        CircularProgressIndicator(Modifier.size(28.dp), strokeWidth = 3.dp)
    }
}

@Composable
fun SourceLine(source: String, fetchedAt: Long) {
    Text(
        stringResource(R.string.common_source_fetched, source, formatMillis(fetchedAt * 1000)),
        style = MaterialTheme.typography.labelSmall,
        color = MaterialTheme.colorScheme.outline,
    )
}

@Composable
fun CacheLine(bytes: Long) {
    Text(stringResource(R.string.tool_cache_bytes, humanBytes(bytes)), style = MaterialTheme.typography.bodySmall)
}

@Composable
fun ChipRow(labels: List<String>, modifier: Modifier = Modifier) {
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        labels.take(4).forEach { AssistChip(onClick = {}, label = { Text(it, style = MaterialTheme.typography.labelSmall) }) }
    }
}

@Composable
fun CitationCheckCard(check: app.cendekia.data.Repository.CitationCheck) {
    Surface(shape = RoundedCornerShape(14.dp), tonalElevation = 2.dp, modifier = Modifier.fillMaxWidth().padding(top = 12.dp)) {
        Column(Modifier.padding(14.dp)) {
            Text(stringResource(R.string.write_check_total, check.total), style = MaterialTheme.typography.titleMedium)
            if (check.missing.isNotEmpty()) {
                Text(stringResource(R.string.write_check_missing) + ": " + check.missing.take(6).joinToString("; "), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
            }
            if (check.unused.isNotEmpty()) {
                Text(stringResource(R.string.write_check_unused) + ": " + check.unused.take(6).joinToString("; "), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.tertiary)
            }
            if (check.duplicates.isNotEmpty()) {
                Text(stringResource(R.string.write_check_dup) + ": " + check.duplicates.take(6).joinToString("; "), style = MaterialTheme.typography.bodySmall)
            }
            if (check.missing.isEmpty() && check.unused.isEmpty() && check.duplicates.isEmpty()) {
                Text(stringResource(R.string.write_check_ok), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.secondary)
            }
            if (check.bibliography.isNotEmpty()) {
                Spacer(Modifier.height(6.dp))
                Text(stringResource(R.string.write_check_found), style = MaterialTheme.typography.labelSmall)
                check.bibliography.take(4).forEach { Text("• " + it.take(120), style = MaterialTheme.typography.labelSmall) }
            }
        }
    }
}

@Composable
fun ErrorText(message: String) {
    Text(message, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
}

@Composable
fun SectionTitle(text: String) {
    Text(text, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 16.dp, bottom = 6.dp))
}

@Composable
fun <T> SimpleList(items: List<T>, empty: String, item: @Composable (T) -> Unit) {
    if (items.isEmpty()) {
        EmptyState(empty)
    } else {
        LazyColumn(Modifier.fillMaxWidth()) {
            items(items) { entry -> Box(Modifier.padding(vertical = 2.dp)) { item(entry) } }
        }
    }
}

fun snackbar(scope: kotlinx.coroutines.CoroutineScope, snackbarHostState: SnackbarHostState, message: String) {
    scope.launch { snackbarHostState.showSnackbar(message) }
}
