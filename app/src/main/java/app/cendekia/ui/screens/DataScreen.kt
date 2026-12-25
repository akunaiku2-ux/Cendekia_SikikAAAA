@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@file:Suppress("Deprecation", "UnusedImport")

package app.cendekia.ui.screens

import android.graphics.BitmapFactory
import android.util.Base64
import androidx.compose.foundation.Image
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.ScrollableTabRow
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Tab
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
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.navigation.NavController
import app.cendekia.R
import app.cendekia.data.ErrorText
import app.cendekia.data.Repository
import app.cendekia.ui.components.CendekiaTopBar
import app.cendekia.ui.components.EmptyState
import app.cendekia.ui.components.ErrorText
import app.cendekia.ui.components.LineChart
import app.cendekia.ui.components.SectionTitle
import app.cendekia.ui.components.snackbar
import java.io.File
import kotlinx.coroutines.launch
import org.json.JSONObject

private val dataTabs = listOf(
    R.string.data_series,
    R.string.data_csv_title,
    R.string.data_sample_title,
    R.string.data_test_chooser,
    R.string.data_map,
    R.string.index_title,
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DataScreen(nav: NavController) {
    var tab by remember { mutableStateOf(0) }
    val snackbarHostState = remember { SnackbarHostState() }
    Scaffold(
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = { CendekiaTopBar(stringResource(R.string.data_title), null) },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            androidx.compose.material3.ScrollableTabRow(selectedTabIndex = tab) {
                dataTabs.forEachIndexed { index, res ->
                    Tab(selected = tab == index, onClick = { tab = index }, text = { Text(stringResource(res), maxLines = 1) })
                }
            }
            when (tab) {
                0 -> SeriesTab(snackbarHostState)
                1 -> CsvTab()
                2 -> SampleTab()
                3 -> TestChooserTab()
                4 -> MapTab()
                else -> IndexTab(nav, snackbarHostState)
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SeriesTab(snackbarHostState: SnackbarHostState) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var query by remember { mutableStateOf("") }
    var candidates by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var parsed by remember { mutableStateOf(JSONObject()) }
    var series by remember { mutableStateOf<app.cendekia.data.SeriesResult?>(null) }
    var loading by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        OutlinedTextField(
            query,
            { query = it },
            label = { Text(stringResource(R.string.data_search_hint)) },
            modifier = Modifier.fillMaxWidth(),
        )
        Button(onClick = {
            scope.launch {
                loading = true
                error = null
                Repository.dataCandidates(query)
                    .onSuccess { (cands, p) -> candidates = cands; parsed = p }
                    .onFailure { error = ErrorText.of(context, it) }
                loading = false
            }
        }) { Text(stringResource(R.string.data_candidates)) }
        if (loading) CircularProgressIndicator(Modifier.padding(12.dp))
        error?.let { ErrorText(it) }
        Spacer(Modifier.height(8.dp))
        candidates.filterNot { it.optString("id").startsWith("region:") }.forEach { candidate ->
            val id = candidate.optString("id")
            AssistChip(
                onClick = {
                    scope.launch {
                        loading = true
                        error = null
                        Repository.dataSeries(
                            source = candidate.optString("source", "worldbank"),
                            indicator = id,
                            region = parsed.optString("region_name").ifBlank { "Indonesia" },
                            from = parsed.optInt("year_from").takeIf { it > 1900 },
                            to = parsed.optInt("year_to").takeIf { it > 1900 },
                        ).onSuccess { series = it }.onFailure { error = ErrorText.of(context, it) }
                        loading = false
                    }
                },
                label = { Text(candidate.optString("name"), maxLines = 1, overflow = TextOverflow.Ellipsis) },
            )
        }
        series?.let { s ->
            SectionTitle(s.name)
            Text(
                "${s.regionName} · ${s.source} · ${s.unit ?: stringResource(R.string.common_unknown)}",
                style = MaterialTheme.typography.bodySmall,
            )
            LineChart(s.points, Modifier.fillMaxWidth().height(200.dp).padding(top = 8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                s.points.takeLast(5).forEach { (year, value) ->
                    Text("$year: ${value?.let { v -> "%.2f".format(v) } ?: "—"}", style = MaterialTheme.typography.labelSmall)
                }
            }
            Text(s.attribution, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.outline)
            OutlinedButton(onClick = {
                scope.launch {
                    val target = File(context.filesDir, "exports/series-${System.currentTimeMillis()}.csv")
                    target.parentFile?.mkdirs()
                    Repository.exportSeries(s, target).onSuccess {
                        snackbar(scope, snackbarHostState, target.absolutePath)
                    }.onFailure { error = ErrorText.of(context, it) }
                }
            }) { Text(stringResource(R.string.data_export_csv)) }
        }
        Spacer(Modifier.height(24.dp))
    }
}

@Composable
private fun CsvTab() {
    val scope = rememberCoroutineScope()
    val context = androidx.compose.ui.platform.LocalContext.current
    var file by remember { mutableStateOf<File?>(null) }
    var describe by remember { mutableStateOf<JSONObject?>(null) }
    var result by remember { mutableStateOf<JSONObject?>(null) }
    var column by remember { mutableStateOf("") }
    var columnB by remember { mutableStateOf("") }
    var group by remember { mutableStateOf("") }
    var error by remember { mutableStateOf<String?>(null) }
    var loading by remember { mutableStateOf(false) }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        val picker = androidx.activity.compose.rememberLauncherForActivityResult(
            androidx.activity.result.contract.ActivityResultContracts.OpenDocument(),
        ) { uri ->
            uri ?: return@rememberLauncherForActivityResult
            scope.launch {
                val target = File(context.cacheDir, "import.csv")
                context.contentResolver.openInputStream(uri)?.use { input ->
                    target.outputStream().use { output -> input.copyTo(output, 512 * 1024) }
                }
                file = target
                loading = true
                error = null
                Repository.csvDescribe(target).onSuccess { describe = it }.onFailure { error = ErrorText.of(context, it) }
                loading = false
            }
        }
        OutlinedButton(onClick = { picker.launch(arrayOf("text/csv", "text/comma-separated-values", "text/plain", "*/*")) }) {
            Text(stringResource(R.string.data_csv_open))
        }
        if (loading) CircularProgressIndicator(Modifier.padding(12.dp))
        error?.let { ErrorText(it) }
        describe?.let { d ->
            Text("${d.optInt("rows")} rows", style = MaterialTheme.typography.titleMedium, modifier = Modifier.padding(top = 8.dp))
            val columns = d.optJSONArray("columns")
            val names = (0 until (columns?.length() ?: 0)).mapNotNull { columns?.optJSONObject(it)?.optString("name") }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                names.take(24).forEach { name -> AssistChip(onClick = { column = name }, label = { Text(name, maxLines = 1) }) }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.padding(top = 8.dp)) {
            OutlinedTextField(column, { column = it }, label = { Text("A") }, modifier = Modifier.weight(1f), singleLine = true)
            OutlinedTextField(columnB, { columnB = it }, label = { Text("B") }, modifier = Modifier.weight(1f), singleLine = true)
            OutlinedTextField(group, { group = it }, label = { Text(stringResource(R.string.data_csv_group)) }, modifier = Modifier.weight(1f), singleLine = true)
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.padding(top = 8.dp)) {
            listOf(
                "frequencies" to R.string.data_csv_freq,
                "histogram" to R.string.data_csv_hist,
                "pearson" to R.string.data_csv_pearson,
                "spearman" to R.string.data_csv_spearman,
                "t_test" to R.string.data_csv_ttest,
                "anova" to R.string.data_csv_anova,
                "ols" to R.string.data_csv_regress,
            ).forEach { (op, label) ->
                AssistChip(onClick = {
                    val f = file ?: return@AssistChip
                    scope.launch {
                        loading = true
                        Repository.csvAnalyze(f, op, column, columnB.ifBlank { null }, group.ifBlank { null })
                            .onSuccess { result = it }
                            .onFailure { error = ErrorText.of(context, it) }
                        loading = false
                    }
                }, label = { Text(stringResource(label)) })
            }
        }
        result?.let { r ->
            SectionTitle(stringResource(R.string.data_csv_title))
            Text(r.toString(2), style = MaterialTheme.typography.bodySmall)
        }
        Spacer(Modifier.height(24.dp))
    }
}

@Composable
private fun SampleTab() {
    val context = androidx.compose.ui.platform.LocalContext.current
    val scope = rememberCoroutineScope()
    var population by remember { mutableStateOf("1000") }
    var margin by remember { mutableStateOf("0.05") }
    var effect by remember { mutableStateOf("0.5") }
    var alpha by remember { mutableStateOf("0.05") }
    var power by remember { mutableStateOf("0.8") }
    var testKind by remember { mutableStateOf("t") }
    var result by remember { mutableStateOf<app.cendekia.data.SampleResult?>(null) }
    var error by remember { mutableStateOf<String?>(null) }

    fun show(r: app.cendekia.data.SampleResult) {
        result = r
        error = null
    }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            OutlinedTextField(
                population,
                { population = it },
                label = { Text(stringResource(R.string.data_population)) },
                modifier = Modifier.weight(1f),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
            )
            OutlinedTextField(
                margin,
                { margin = it },
                label = { Text(stringResource(R.string.data_margin)) },
                modifier = Modifier.weight(1f),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
            )
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            AssistChip(onClick = {
                scope.launch {
                    Repository.sampleSlovin(population.toDoubleOrNull() ?: 0.0, margin.toDoubleOrNull() ?: 0.05)
                        .onSuccess { show(it) }.onFailure { error = ErrorText.of(context, it) }
                }
            }, label = { Text(stringResource(R.string.data_sample_slovin)) })
            AssistChip(onClick = {
                scope.launch {
                    Repository.sampleCochran(0.5, margin.toDoubleOrNull() ?: 0.05, population.toDoubleOrNull())
                        .onSuccess { show(it) }.onFailure { error = ErrorText.of(context, it) }
                }
            }, label = { Text(stringResource(R.string.data_sample_cochran)) })
            AssistChip(onClick = {
                scope.launch {
                    Repository.sampleKrejcie(population.toDoubleOrNull() ?: 0.0)
                        .onSuccess { show(it) }.onFailure { error = ErrorText.of(context, it) }
                }
            }, label = { Text(stringResource(R.string.data_sample_krejcie)) })
        }
        SectionTitle(stringResource(R.string.data_sample_power))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            OutlinedTextField(effect, { effect = it }, label = { Text(stringResource(R.string.data_sample_effect)) }, modifier = Modifier.weight(1f), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal))
            OutlinedTextField(alpha, { alpha = it }, label = { Text(stringResource(R.string.data_sample_alpha)) }, modifier = Modifier.weight(1f), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal))
            OutlinedTextField(power, { power = it }, label = { Text(stringResource(R.string.data_sample_power_level)) }, modifier = Modifier.weight(1f), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal))
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.padding(top = 6.dp)) {
            listOf("t", "t_paired", "anova", "r", "chi2", "regression").forEach { kind ->
                FilterChip(selected = testKind == kind, onClick = { testKind = kind }, label = { Text(kind) })
            }
        }
        Button(onClick = {
            scope.launch {
                Repository.power(testKind, effect.toDoubleOrNull() ?: 0.5, alpha.toDoubleOrNull() ?: 0.05, power.toDoubleOrNull() ?: 0.8)
                    .onSuccess { show(it) }.onFailure { error = ErrorText.of(context, it) }
            }
        }) { Text(stringResource(R.string.data_sample_power)) }
        error?.let { ErrorText(it) }
        result?.let { r ->
            Card(Modifier.fillMaxWidth().padding(top = 12.dp)) {
                Column(Modifier.padding(12.dp)) {
                    val n = r.nPerGroup ?: r.nTotal ?: r.n
                    if (n != null) {
                        Text("n = $n", style = MaterialTheme.typography.headlineSmall)
                    }
                    r.nTotal?.let { Text("n total = $it", style = MaterialTheme.typography.titleMedium) }
                    r.achievedPower?.let { Text("power = ${"%.3f".format(it)}", style = MaterialTheme.typography.bodyMedium) }
                    if (r.formula.isNotBlank()) Text(stringResource(R.string.data_formula) + ": " + r.formula, style = MaterialTheme.typography.bodySmall)
                    if (r.assumptions.isNotBlank()) Text(stringResource(R.string.data_assumptions) + ": " + r.assumptions, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
        Spacer(Modifier.height(24.dp))
    }
}

@Composable
private fun TestChooserTab() {
    val context = androidx.compose.ui.platform.LocalContext.current
    val scope = rememberCoroutineScope()
    var purpose by remember { mutableStateOf("compare") }
    var dependent by remember { mutableStateOf("numeric") }
    var independent by remember { mutableStateOf("categorical") }
    var groups by remember { mutableStateOf("two_independent") }
    var normality by remember { mutableStateOf(true) }
    var result by remember { mutableStateOf<app.cendekia.data.TestChoice?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        SectionTitle(stringResource(R.string.data_purpose))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf("compare" to R.string.data_purpose_compare, "relationship" to R.string.data_purpose_relationship, "prediction" to R.string.data_purpose_prediction).forEach { (key, res) ->
                FilterChip(selected = purpose == key, onClick = { purpose = key }, label = { Text(stringResource(res)) })
            }
        }
        SectionTitle(stringResource(R.string.data_scale))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf("numeric" to R.string.data_scale_numeric, "categorical" to R.string.data_scale_categorical, "ordinal" to R.string.data_scale_ordinal).forEach { (key, res) ->
                FilterChip(selected = dependent == key, onClick = { dependent = key }, label = { Text("DV: " + stringResource(res)) })
                FilterChip(selected = independent == key, onClick = { independent = key }, label = { Text("IV: " + stringResource(res)) })
            }
        }
        SectionTitle(stringResource(R.string.data_groups))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf("two_independent" to R.string.data_groups_two_ind, "two_paired" to R.string.data_groups_two_paired, "more_than_two" to R.string.data_groups_more).forEach { (key, res) ->
                FilterChip(selected = groups == key, onClick = { groups = key }, label = { Text(stringResource(res)) })
            }
        }
        Row(verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
            FilterChip(selected = normality, onClick = { normality = true }, label = { Text(stringResource(R.string.data_normality)) })
            FilterChip(selected = !normality, onClick = { normality = false }, label = { Text("non-parametrik") })
        }
        Button(onClick = {
            scope.launch {
                Repository.chooseTest(purpose, dependent, independent, groups, groups == "two_paired", normality)
                    .onSuccess { result = it }.onFailure { error = ErrorText.of(context, it) }
            }
        }) { Text(stringResource(R.string.data_test_chooser)) }
        error?.let { ErrorText(it) }
        result?.let { r ->
            Card(Modifier.fillMaxWidth().padding(top = 12.dp)) {
                Column(Modifier.padding(12.dp)) {
                    Text(r.mainTest, style = MaterialTheme.typography.headlineSmall)
                    if (r.alternative.isNotBlank()) Text("alt: " + r.alternative, style = MaterialTheme.typography.bodyMedium)
                    r.assumptions.forEach { Text("• $it", style = MaterialTheme.typography.bodySmall) }
                    SectionTitle(stringResource(R.string.data_report_template))
                    Text(r.reportTemplate, style = MaterialTheme.typography.bodySmall)
                    SectionTitle(stringResource(R.string.data_assumptions))
                    Text(r.interpretation, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
        Spacer(Modifier.height(24.dp))
    }
}

@Composable
private fun MapTab() {
    val context = androidx.compose.ui.platform.LocalContext.current
    val scope = rememberCoroutineScope()
    var regions by remember { mutableStateOf<List<Pair<String, String>>>(emptyList()) }
    var unavailable by remember { mutableStateOf(false) }
    var scale by remember { mutableStateOf("quantile") }
    var values by remember { mutableStateOf("") }
    var error by remember { mutableStateOf<String?>(null) }
    var bitmap by remember { mutableStateOf<android.graphics.Bitmap?>(null) }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        OutlinedButton(onClick = {
            scope.launch {
                Repository.mapRegions().onSuccess { list ->
                    regions = list
                    unavailable = list.isEmpty()
                }
            }
        }) { Text(stringResource(R.string.data_map)) }
        if (unavailable) {
            Text(stringResource(R.string.data_map_missing), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
        }
        OutlinedTextField(
            values,
            { values = it },
            label = { Text("{\"Aceh\": 12.3, \"Bali\": 4.1}") },
            modifier = Modifier.fillMaxWidth(),
            minLines = 2,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf("quantile" to R.string.data_map_quantile, "equal" to R.string.data_map_equal).forEach { (key, res) ->
                FilterChip(selected = scale == key, onClick = { scale = key }, label = { Text(stringResource(res)) })
            }
        }
        Button(onClick = {
            scope.launch {
                error = null
                val map = if (values.isBlank()) {
                    emptyMap()
                } else {
                    runCatching {
                        val obj = JSONObject(values)
                        val names = obj.names()
                        if (names == null) emptyMap()
                        else (0 until names.length()).associate {
                            val k = names.optString(it)
                            k to obj.optDouble(k, 0.0)
                        }
                    }.getOrElse {
                        error = context.getString(R.string.data_map_json_error)
                        return@launch
                    }
                }
                Repository.mapRender(map, scale).onSuccess { b64 ->
                    if (b64.isBlank()) {
                        unavailable = true
                    } else {
                        val bytes = Base64.decode(b64, Base64.DEFAULT)
                        bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.size)
                    }
                }.onFailure { error = ErrorText.of(context, it) }
            }
        }) { Text(stringResource(R.string.data_map)) }
        error?.let { ErrorText(it) }
        bitmap?.let { bmp ->
            Image(bmp.asImageBitmap(), contentDescription = "choropleth", modifier = Modifier.fillMaxWidth().padding(top = 12.dp))
        }
        Spacer(Modifier.height(24.dp))
    }
}

@Composable
private fun IndexTab(nav: NavController, snackbarHostState: SnackbarHostState) {
    val context = androidx.compose.ui.platform.LocalContext.current
    val scope = rememberCoroutineScope()
    var info by remember { mutableStateOf<JSONObject?>(null) }
    var query by remember { mutableStateOf("") }
    var hits by remember { mutableStateOf<List<app.cendekia.data.ThesisHit>>(emptyList()) }
    var gap by remember { mutableStateOf<JSONObject?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    androidx.compose.runtime.LaunchedEffect(Unit) { Repository.indexInfo().onSuccess { info = it } }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        Text(stringResource(R.string.index_hint), style = MaterialTheme.typography.bodySmall)
        info?.let { i ->
            Text(stringResource(R.string.index_records, i.optLong("records")), style = MaterialTheme.typography.titleMedium)
            // generated_at is a unix-seconds stamp (see build-index). Showing how old the
            // copy is matters more than the exact moment: the index refreshes weekly.
            val stamp = i.optString("generated_at").toLongOrNull() ?: 0L
            if (stamp > 0L) {
                val days = ((System.currentTimeMillis() / 1000L - stamp) / 86_400L).coerceAtLeast(0L)
                Text(
                    stringResource(R.string.index_age, days),
                    style = MaterialTheme.typography.bodySmall,
                )
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            OutlinedButton(onClick = {
                scope.launch {
                    error = null
                    // The manifest ships with the index-latest release; fetch it through
                    // the native stack so the app's UA, cache and rate limits apply.
                    Repository.indexManifest().onFailure { error = ErrorText.of(context, it) }
                        .onSuccess { m ->
                            Repository.indexDownload(m.optString("manifest"))
                                // index_download answers {"shards": n}; the record count
                                // and per-shard detail come from index_info afterwards.
                                .onSuccess { Repository.indexInfo().onSuccess { info = it }; snackbar(scope, snackbarHostState, context.getString(R.string.common_done)) }
                                .onFailure { error = ErrorText.of(context, it) }
                        }
                }
            }) { Text(stringResource(R.string.index_download)) }
            OutlinedButton(onClick = {
                scope.launch { Repository.indexRemove().onSuccess { info = null; hits = emptyList() } }
            }) { Text(stringResource(R.string.index_remove)) }
        }
        Row(verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
            OutlinedTextField(query, { query = it }, modifier = Modifier.weight(1f), singleLine = true)
            TextButton(onClick = {
                scope.launch {
                    Repository.indexSearch(query).onSuccess { hits = it }.onFailure { error = ErrorText.of(context, it) }
                }
            }) { Text(stringResource(R.string.common_search)) }
        }
        OutlinedButton(onClick = {
            scope.launch {
                error = null
                Repository.gapPreview(query).onSuccess { gap = it }.onFailure { error = ErrorText.of(context, it) }
            }
        }) { Text(stringResource(R.string.index_gap_preview)) }
        gap?.let { g ->
            if (!g.optBoolean("available", false)) {
                EmptyState(stringResource(R.string.index_missing))
            } else {
                val provs = g.optJSONArray("provinces")
                val yrs = g.optJSONArray("years")
                SectionTitle(stringResource(R.string.index_gap_provinces))
                (0 until minOf(provs?.length() ?: 0, 8)).forEach { idx ->
                    val o = provs?.optJSONObject(idx)
                    Text("• ${o?.optString("key")}: ${o?.optInt("count")}", style = MaterialTheme.typography.bodySmall)
                }
                SectionTitle(stringResource(R.string.index_gap_years))
                (0 until minOf(yrs?.length() ?: 0, 8)).forEach { idx ->
                    val o = yrs?.optJSONObject(idx)
                    Text("• ${o?.optString("key")}: ${o?.optInt("count")}", style = MaterialTheme.typography.bodySmall)
                }
            }
        }
        error?.let { ErrorText(it) }
        hits.forEach { hit ->
            Card(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
                Column(Modifier.padding(10.dp)) {
                    Text(hit.title, style = MaterialTheme.typography.titleMedium, maxLines = 2)
                    Text("${hit.authors} · ${hit.year ?: ""} · ${hit.repository} · ${hit.province}", style = MaterialTheme.typography.bodySmall)
                }
            }
        }
        if (hits.isEmpty() && query.isNotBlank()) EmptyState(stringResource(R.string.index_missing))
        Spacer(Modifier.height(24.dp))
    }
}

