package app.cendekia.data

import android.content.Context
import app.cendekia.native.Core
import app.cendekia.native.Core.CoreException
import app.cendekia.native.Json
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * All app data access. Every method is a thin, typed wrapper over the Rust core;
 * no network or database logic lives in Kotlin.
 */
object Repository {
    private lateinit var appContext: Context
    private var initialized = false

    fun init(context: Context) {
        if (initialized) return
        appContext = context.applicationContext
        Core.init(appContext)
        initialized = true
    }

    private suspend fun <T> call(method: String, args: JSONObject = JSONObject(), parse: (JSONObject) -> T): Result<T> =
        withContext(Dispatchers.IO) {
            try {
                Result.success(parse(Core.raw(method, args)))
            } catch (e: CoreException) {
                Result.failure(e)
            } catch (e: Throwable) {
                Result.failure(e)
            }
        }

    /**
     * Ops whose payload is a *list* at the top level (`history`, `open_reviews`, …).
     * `Core.raw` wraps those under `value`, so the parser receives a synthetic object.
     */
    private suspend fun <T> callArray(method: String, args: JSONObject = JSONObject(), parse: (JSONArray) -> T): Result<T> =
        withContext(Dispatchers.IO) {
            try {
                val payload = Core.value(method, args)
                val array = when (payload) {
                    is JSONArray -> payload
                    null, JSONObject.NULL -> JSONArray()
                    else -> JSONArray().put(payload)
                }
                Result.success(parse(array))
            } catch (e: CoreException) {
                Result.failure(e)
            } catch (e: Throwable) {
                Result.failure(e)
            }
        }

    // ── settings & providers ────────────────────────────────────────────────
    suspend fun settings(): Result<AppSettings> = call("settings", JSONObject()) { AppSettings.from(it) }

    suspend fun setCleartextAllowed(hosts: List<String>): Result<Unit> =
        call("set_cleartext_allowed", JSONObject().put("hosts", JSONArray(hosts))) { }

    suspend fun setCampusProxy(url: String?): Result<Unit> =
        call("set_campus_proxy", JSONObject().put("url", url ?: "")) { }

    suspend fun updateSettings(s: AppSettings): Result<Unit> = call(
        "update_settings",
        JSONObject()
            .put("language", s.language)
            .put("theme", s.theme)
            .put("save_data", s.saveData)
            .put("wifi_only_downloads", s.wifiOnlyDownloads)
            .put("wifi_only_alerts", false)
            .put("per_provider_timeout_secs", s.perProviderTimeout)
            .put("citation_style", s.citationStyle)
            .put("campus_proxy", s.campusProxy ?: "")
            .put("user_name", s.userName ?: "")
            .put("email", s.email ?: "")
            .put("ai_provider", s.aiProvider ?: "")
            .put("ai_model", s.aiModel ?: "")
            .put("ai_base_url", s.aiBaseUrl ?: "")
            .put("download_dir", "")
            .put("cache_bytes", s.cacheBytes)
            .put("cache_entries", s.cacheEntries),
    ) { }

    suspend fun providers(): Result<List<Provider>> = callArray("providers") { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it)?.let(Provider::from) }
    }

    suspend fun setProviderEnabled(id: String, enabled: Boolean): Result<Unit> = withContext(Dispatchers.IO) {
        try {
            val current = (Core.value("enabled_providers") as? JSONArray)?.let { arr ->
                (0 until arr.length()).map { arr.optString(it) }.filter { it.isNotBlank() }
            } ?: emptyList()
            val all = (Core.value("providers") as? JSONArray)?.let { arr ->
                (0 until arr.length()).map { arr.optJSONObject(it)?.optString("id").orEmpty() }.filter { it.isNotBlank() }
            } ?: emptyList()
            val next = if (enabled) (current + id).distinct() else (if (current.isEmpty()) all else current).filter { it != id }
            Core.raw("set_enabled_providers", JSONObject().put("ids", JSONArray(next)))
            Result.success(Unit)
        } catch (e: Throwable) {
            Result.failure(e)
        }
    }

    suspend fun setKey(service: String, value: String?): Result<Unit> = call("set_key", JSONObject().put("service", service).put("value", value ?: "")) { }

    suspend fun hasKey(service: String): Boolean = withContext(Dispatchers.IO) {
        runCatching {
            when (val payload = Core.value("has_key", JSONObject().put("service", service))) {
                is Boolean -> payload
                is JSONObject -> payload.optBoolean("has", false)
                else -> false
            }
        }.getOrDefault(false)
    }

    suspend fun testKey(service: String): Result<Boolean> = call("test_key", JSONObject().put("service", service)) { it.optBoolean("ok") }

    // ── search ──────────────────────────────────────────────────────────────
    suspend fun search(
        query: String,
        kinds: List<String> = emptyList(),
        yearFrom: Int? = null,
        yearTo: Int? = null,
        onlyOa: Boolean = false,
        sort: String = "relevance",
        page: Int = 1,
        providers: List<String> = emptyList(),
    ): Result<SearchResult> = call(
        "search",
        JSONObject()
            .put("query", query)
            .put("kinds", kinds.joinToString(","))
            .apply {
                if (yearFrom != null && yearFrom > 0) put("year_from", yearFrom)
                if (yearTo != null && yearTo > 0) put("year_to", yearTo)
            }
            .put("only_oa", onlyOa)
            .put("sort", sort)
            .put("page", page)
            .put("providers", JSONArray(providers)),
    ) { data ->
        SearchResult(
            records = Json.objs(data, "records").map(Record::from),
            statuses = Json.objs(data, "statuses").map {
                ProviderStatus(Json.str(it, "provider"), Json.str(it, "state"), Json.int(it, "count") ?: 0, Json.strOrNull(it, "needs"))
            },
            expanded = Json.str(data, "query_expanded"),
            expansions = Json.objs(data, "expansions").map { "${it.optString("from")} → ${it.optString("to")}" },
            page = Json.int(data, "page") ?: page,
        )
    }

    suspend fun lookup(identifier: String): Result<Record?> = call("lookup", JSONObject().put("identifier", identifier)) { data ->
        data.optJSONObject("record")?.takeIf { it.length() > 0 }?.let(Record::from)
    }

    suspend fun record(id: String): Result<Record?> = call("lookup", JSONObject().put("identifier", id)) { data ->
        data.optJSONObject("record")?.takeIf { it.length() > 0 }?.let(Record::from)
    }

    suspend fun history(): Result<List<String>> = callArray("history") { arr ->
        (0 until arr.length()).mapNotNull { i ->
            val o = arr.optJSONObject(i)
            (o?.optString("query") ?: arr.optString(i)).takeIf(String::isNotBlank)
        }
    }

    suspend fun expandQuery(query: String): Result<List<String>> = call("expand_query", JSONObject().put("query", query)) { data ->
        Json.objs(data, "expansions").map { "${it.optString("from")} → ${it.optString("to")}" }
    }

    suspend fun saveSearch(name: String, query: String): Result<Long> =
        call("save_search", JSONObject().put("name", name).put("query", query)) { it.optLong("value") }

    suspend fun savedSearches(): Result<List<JSONObject>> = callArray("saved_searches") { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
    }

    suspend fun setTopicAlert(id: Long, enabled: Boolean, hours: Long = 12): Result<Unit> =
        call("set_topic_alert", JSONObject().put("id", id).put("enabled", enabled).put("hours", hours)) { }

    // ── detail enrichment ───────────────────────────────────────────────────
    data class Retraction(val severity: String, val notices: List<JSONObject>)

    suspend fun retractionCheck(recordId: String, doi: String?): Result<Retraction> =
        call("retraction_check", JSONObject().put("record_id", recordId).put("doi", doi ?: "")) { data ->
            Retraction(Json.str(data, "severity", "none"), Json.objs(data, "notices"))
        }

    suspend fun badges(recordId: String): Result<JSONObject> = call("badges", JSONObject().put("record_id", recordId)) { it }

    data class AccessRoute(val free: List<JSONObject>, val email: JSONObject?, val proxy: JSONObject?, val alternatives: List<Record>, val notes: List<String>)

    suspend fun access(recordId: String): Result<AccessRoute> = call("access_resolve", JSONObject().put("record_id", recordId)) { data ->
        AccessRoute(
            free = Json.objs(data, "free"),
            email = Json.obj(data, "email"),
            proxy = Json.obj(data, "proxy"),
            alternatives = Json.objs(data, "alternatives").map(Record::from),
            notes = Json.strings(data, "notes"),
        )
    }

    suspend fun relatedOpen(recordId: String): Result<List<Record>> =
        callArray("related_open", JSONObject().put("record_id", recordId)) { arr ->
            (0 until arr.length()).mapNotNull { arr.optJSONObject(it)?.let(Record::from) }
        }

    suspend fun citationContexts(recordId: String): Result<List<Triple<String, String, String>>> =
        call("citation_contexts", JSONObject().put("record_id", recordId)) { data ->
            Json.objs(data, "contexts").flatMap { ctx ->
                val title = Json.str(ctx, "title")
                val intents = Json.strings(ctx, "intents").joinToString(",")
                Json.strings(ctx, "contexts").map { Triple(title, intents, it) }
            }
        }

    suspend fun openReviews(recordId: String): Result<List<JSONObject>> =
        callArray("open_reviews", JSONObject().put("record_id", recordId)) { arr ->
            (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
        }

    suspend fun funding(recordId: String): Result<List<JSONObject>> =
        callArray("funding_statements", JSONObject().put("record_id", recordId)) { arr ->
            (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
        }

    data class Graph(val nodes: List<JSONObject>, val edges: List<JSONObject>)

    suspend fun citationGraph(recordId: String, limit: Int = 60): Result<Graph> =
        call("citation_graph", JSONObject().put("record_id", recordId).put("limit", limit)) { data ->
            Graph(Json.objs(data, "nodes"), Json.objs(data, "edges"))
        }

    data class ThreeMinute(val available: Boolean, val highlights: List<String>, val wordCount: Int)

    suspend fun threeMinute(recordId: String): Result<ThreeMinute> =
        call("three_minute_read", JSONObject().put("record_id", recordId)) { data ->
            ThreeMinute(Json.bool(data, "available"), Json.strings(data, "highlights"), Json.int(data, "word_count") ?: 0)
        }

    // ── library ─────────────────────────────────────────────────────────────
    suspend fun libraryAdd(recordId: String): Result<Long> = call("library_add", JSONObject().put("record_id", recordId)) { it.optLong("value") }

    suspend fun libraryRemove(itemId: Long): Result<Unit> = call("library_remove", JSONObject().put("item_id", itemId)) { }

    suspend fun libraryList(collection: String? = null, tag: String? = null, status: String? = null, favorites: Boolean = false): Result<List<LibraryItem>> =
        callArray(
            "library_list",
            JSONObject()
                .put("collection", collection ?: "")
                .put("tag", tag ?: "")
                .put("status", status ?: "")
                .put("favorite_only", favorites),
        ) { arr ->
            (0 until arr.length()).mapNotNull { arr.optJSONObject(it)?.let(LibraryItem::from) }
        }

    suspend fun libraryStatus(itemId: Long, status: String): Result<Unit> =
        call("library_set_status", JSONObject().put("item_id", itemId).put("status", status)) { }

    suspend fun libraryFavorite(itemId: Long): Result<Boolean> =
        call("library_toggle_favorite", JSONObject().put("item_id", itemId)) { it.optBoolean("value") }

    suspend fun setLastPage(itemId: Long, page: Long): Result<Unit> =
        call("library_set_last_page", JSONObject().put("item_id", itemId).put("page", page)) { }

    suspend fun collections(): Result<List<Pair<Long, String>>> = callArray("collections") { arr ->
        (0 until arr.length()).mapNotNull { i ->
            arr.optJSONObject(i)?.let { Json.long(it, "id") to Json.str(it, "name") }
        }
    }

    suspend fun createCollection(name: String): Result<Long> = call("collection_create", JSONObject().put("name", name)) { it.optLong("value") }

    suspend fun assignCollection(itemId: Long, collectionId: Long): Result<Unit> =
        call("collection_assign", JSONObject().put("item_id", itemId).put("collection_id", collectionId)) { }

    suspend fun addTag(itemId: Long, tag: String): Result<Unit> =
        call("tag_add", JSONObject().put("item_id", itemId).put("tag", tag)) { }

    suspend fun tags(): Result<List<String>> = callArray("tags") { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it)?.let { o -> Json.str(o, "name") } }
    }

    suspend fun addHighlight(itemId: Long, page: Long, quote: String, color: String, note: String?, rect: String?, tag: String?): Result<Long> =
        call(
            "highlight_add",
            JSONObject()
                .put("item_id", itemId)
                .put("page", page)
                .put("quote", quote)
                .put("color", color)
                .put("note", note ?: "")
                .put("rect", rect ?: "")
                .put("tag", tag ?: ""),
        ) { it.optLong("value") }

    suspend fun highlights(itemId: Long): Result<List<JSONObject>> = callArray("highlight_list", JSONObject().put("item_id", itemId)) { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
    }

    suspend fun highlightNote(id: Long, note: String): Result<Unit> =
        call("highlight_note", JSONObject().put("highlight_id", id).put("note", note)) { }

    suspend fun searchLibrary(query: String): Result<List<Long>> = callArray("library_search", JSONObject().put("query", query)) { arr ->
        (0 until arr.length()).map { arr.optLong(it) }
    }

    data class LinkCheck(val ok: Boolean, val status: Int, val archive: String?, val checked: Boolean)

    suspend fun linkCheck(itemId: Long): Result<LinkCheck> = call("link_check", JSONObject().put("item_id", itemId)) { data ->
        LinkCheck(Json.bool(data, "ok"), Json.int(data, "status") ?: 0, Json.strOrNull(data, "archive"), Json.bool(data, "checked"))
    }

    suspend fun deadLinks(): Result<List<JSONObject>> = callArray("dead_links") { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
    }

    // ── notes ───────────────────────────────────────────────────────────────
    suspend fun createNote(title: String, body: String): Result<Long> =
        call("note_create", JSONObject().put("title", title).put("body", body)) { it.optLong("value") }

    suspend fun updateNote(id: Long, title: String, body: String): Result<Unit> =
        call("note_update", JSONObject().put("id", id).put("title", title).put("body", body)) { }

    suspend fun note(id: Long): Result<Note?> = call("note_get", JSONObject().put("id", id)) { data ->
        // Core.raw already unwraps the envelope's `data` object, so `note_get` arrives flat.
        val obj = data.optJSONObject("data") ?: data
        if (obj.length() == 0 || !obj.has("id")) null
        else Note(Json.long(obj, "id"), Json.str(obj, "title"), Json.str(obj, "body"), Json.strings(obj, "links"))
    }

    suspend fun notes(): Result<List<Note>> = callArray("notes") { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it)?.let { o -> Note(Json.long(o, "id"), Json.str(o, "title"), "", emptyList()) } }
    }

    suspend fun searchNotes(query: String): Result<List<Note>> = callArray("notes_search", JSONObject().put("query", query)) { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it)?.let { o -> Note(Json.long(o, "id"), Json.str(o, "title"), "", emptyList()) } }
    }

    suspend fun noteBacklinks(id: Long): Result<List<Note>> = callArray("note_backlinks", JSONObject().put("id", id)) { arr ->
        (0 until arr.length()).mapNotNull { item ->
            when (val entry = arr.opt(item)) {
                is JSONObject -> Note(Json.long(entry, "id"), Json.str(entry, "title"), "", emptyList())
                is JSONArray -> Note(entry.optLong(0), entry.optString(1), "", emptyList())
                else -> null
            }
        }
    }

    data class Graph2(val nodes: List<Pair<Long, String>>, val edges: List<Pair<Long, Long>>)

    suspend fun notesGraph(): Result<Graph2> = call("notes_graph") { data ->
        val nodes = Json.objs(data, "nodes").map { Json.long(it, "id") to Json.str(it, "title") }
        val edges = Json.objs(data, "edges").map {
            (Json.obj(it, "from")?.let { f -> Json.long(f, "id") } ?: it.optLong("from")) to
                (Json.obj(it, "to")?.let { t -> Json.long(t, "id") } ?: it.optLong("to"))
        }
        Graph2(nodes, edges)
    }

    suspend fun dailyNote(date: String): Result<Long> = call("note_daily", JSONObject().put("date", date)) { it.optLong("value") }

    // ── flashcards ──────────────────────────────────────────────────────────
    suspend fun addFlashcard(deck: String, front: String, back: String, itemId: Long? = null): Result<Long> =
        call("flashcard_add", JSONObject().put("deck", deck).put("front", front).put("back", back).apply { if (itemId != null && itemId > 0) put("item_id", itemId) }) { it.optLong("value") }

    suspend fun dueFlashcards(deck: String? = null, limit: Int = 30): Result<List<Flashcard>> =
        callArray("flashcards_due", JSONObject().put("deck", deck ?: "").put("limit", limit)) { arr ->
            (0 until arr.length()).mapNotNull {
                arr.optJSONObject(it)?.let { o ->
                    Flashcard(Json.long(o, "id"), Json.str(o, "deck"), Json.str(o, "front"), Json.str(o, "back"), Json.int(o, "reps") ?: 0, Json.dbl(o, "interval_days") ?: 0.0)
                }
            }
        }

    suspend fun reviewFlashcard(cardId: Long, grade: Int): Result<Double> =
        call("flashcard_review", JSONObject().put("card_id", cardId).put("grade", grade)) {
            Json.dbl(it, "interval_days") ?: it.optDouble("value", 0.0)
        }

    suspend fun flashcardDecks(): Result<List<Triple<String, Int, Int>>> = callArray("flashcard_decks") { arr ->
        (0 until arr.length()).mapNotNull { i ->
            arr.optJSONObject(i)?.let { o -> Triple(Json.str(o, "deck"), Json.int(o, "total") ?: 0, Json.int(o, "due") ?: 0) }
        }
    }

    suspend fun flashcardFromHighlight(highlightId: Long, deck: String? = null): Result<Long> =
        call("flashcard_from_highlight", JSONObject().put("highlight_id", highlightId).put("deck", deck ?: "")) { it.optLong("value") }

    suspend fun exportFlashcards(target: File): Result<Unit> = call("flashcards_export_csv", JSONObject().put("path", target.absolutePath)) { }

    suspend fun flashcardStats(): Result<Triple<Long, Long, Double>> = call("flashcard_stats") { data ->
        Triple(Json.long(data, "total"), Json.long(data, "reviewed"), Json.dbl(data, "avg_ease") ?: 0.0)
    }

    // ── matrix ──────────────────────────────────────────────────────────────
    suspend fun matrixProjects(): Result<List<JSONObject>> = callArray("matrix_projects") { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
    }

    suspend fun createMatrix(name: String): Result<Long> = call("matrix_create", JSONObject().put("name", name)) { it.optLong("value") }

    suspend fun matrixTable(projectId: Long): Result<JSONObject> = call("matrix_table", JSONObject().put("project_id", projectId)) { it }

    suspend fun matrixSetCell(projectId: Long, itemId: Long, columnId: Long, content: String, ai: Boolean): Result<Unit> =
        call(
            "matrix_set_cell",
            JSONObject().put("project_id", projectId).put("item_id", itemId).put("column_id", columnId).put("content", content).put("ai_generated", ai),
        ) { }

    suspend fun matrixAddColumn(projectId: Long, name: String): Result<Long> =
        call("matrix_add_column", JSONObject().put("project_id", projectId).put("name", name)) { it.optLong("value") }

    suspend fun matrixAddRow(projectId: Long, itemId: Long): Result<Unit> =
        call("matrix_add_row", JSONObject().put("project_id", projectId).put("item_id", itemId)) { }

    suspend fun matrixExport(projectId: Long, target: File, docx: Boolean): Result<Unit> =
        call(if (docx) "matrix_export_docx" else "matrix_export_csv", JSONObject().put("project_id", projectId).put("path", target.absolutePath)) { }

    // ── thesis & checklists ─────────────────────────────────────────────────
    suspend fun thesisProjects(): Result<List<JSONObject>> = callArray("thesis_projects") { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
    }

    suspend fun createThesis(title: String, deadline: String?): Result<Long> =
        call("thesis_create", JSONObject().put("title", title).put("deadline", deadline ?: "")) { it.optLong("value") }

    suspend fun chapters(projectId: Long): Result<List<Chapter>> = callArray("thesis_chapters", JSONObject().put("project_id", projectId)) { arr ->
        (0 until arr.length()).mapNotNull {
            arr.optJSONObject(it)?.let { o ->
                Chapter(Json.long(o, "id"), Json.str(o, "title"), Json.long(o, "target_words"), Json.long(o, "current_words"), Json.str(o, "status"), Json.strOrNull(o, "deadline"))
            }
        }
    }

    suspend fun addChapter(projectId: Long, title: String, target: Long?): Result<Long> =
        call("thesis_add_chapter", JSONObject().put("project_id", projectId).put("title", title).apply { if (target != null && target > 0) put("target_words", target) }) { it.optLong("value") }

    suspend fun updateChapter(chapterId: Long, words: Long, status: String): Result<Unit> =
        call("thesis_update_chapter", JSONObject().put("chapter_id", chapterId).put("current_words", words).put("status", status)) { }

    suspend fun linkChapter(chapterId: Long, recordId: String): Result<Unit> =
        call("thesis_link_chapter", JSONObject().put("chapter_id", chapterId).put("record_id", recordId)) { }

    suspend fun chapterImpact(recordId: String): Result<List<JSONObject>> = callArray("chapter_impact", JSONObject().put("record_id", recordId)) { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
    }

    suspend fun meetings(projectId: Long): Result<List<JSONObject>> = callArray("thesis_meetings", JSONObject().put("project_id", projectId)) { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
    }

    suspend fun addMeeting(projectId: Long, date: String, advisor: String, notes: String): Result<Long> =
        call("thesis_meeting", JSONObject().put("project_id", projectId).put("date", date).put("advisor", advisor).put("notes", notes)) { it.optLong("value") }

    suspend fun checklistTemplates(): Result<List<JSONObject>> = callArray("checklist_templates") { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
    }

    suspend fun instantiateChecklist(template: String): Result<Long> =
        call("checklist_instantiate", JSONObject().put("template", template)) { it.optLong("value") }

    suspend fun checklists(): Result<List<Checklist>> = callArray("checklists") { arr ->
        (0 until arr.length()).mapNotNull {
            arr.optJSONObject(it)?.let { o -> Checklist(Json.long(o, "id"), Json.str(o, "name"), Json.int(o, "total") ?: 0, Json.int(o, "done") ?: 0) }
        }
    }

    suspend fun checklistItems(id: Long): Result<List<JSONObject>> = callArray("checklist_items", JSONObject().put("checklist_id", id)) { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
    }

    suspend fun checklistDone(itemId: Long, done: Boolean): Result<Unit> =
        call("checklist_done", JSONObject().put("item_id", itemId).put("done", done)) { }

    suspend fun checklistProgress(id: Long): Result<Double> =
        call("checklist_progress", JSONObject().put("checklist_id", id)) { it.optDouble("value", 0.0) }

    // ── citations ───────────────────────────────────────────────────────────
    suspend fun bibliography(ids: List<String>, style: String): Result<List<String>> =
        call("bibliography", JSONObject().put("ids", JSONArray(ids)).put("style", style)) { data ->
            when (val payload = data.opt("entries")) {
                is JSONArray -> (0 until payload.length()).map { payload.optString(it) }
                is String -> listOf(payload)
                else -> Json.strings(data, "value")
            }
        }

    suspend fun inText(ids: List<String>, style: String): Result<String> =
        call("in_text_citation", JSONObject().put("ids", JSONArray(ids)).put("style", style)) { it.optString("value") }

    suspend fun quickCitation(recordId: String, page: Int?): Result<String> =
        call("quick_citation", JSONObject().put("record_id", recordId).apply { if (page != null && page > 0) put("page", page) }) { it.optString("value") }

    suspend fun citationStyles(): Result<List<Pair<String, String>>> = callArray("citation_styles") { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it)?.let { o -> Json.str(o, "id") to Json.str(o, "name") } }
    }

    suspend fun exportCitations(ids: List<String>, style: String, target: File, format: String): Result<Unit> {
        val method = when (format) {
            "bibtex" -> "export_bibtex"
            "ris" -> "export_ris"
            "csl" -> "export_csl_json"
            "docx" -> "export_reference_docx"
            else -> "export_bibtex"
        }
        return call(method, JSONObject().put("ids", JSONArray(ids)).put("style", style).put("path", target.absolutePath)) { }
    }

    suspend fun importBibliography(target: File): Result<List<String>> =
        callArray("import_bibliography", JSONObject().put("path", target.absolutePath)) { arr ->
            (0 until arr.length()).map { arr.optString(it) }
        }

    data class CitationCheck(
        val missing: List<String>,
        val unused: List<String>,
        val duplicates: List<String>,
        val total: Int,
        val bibliography: List<String>,
    )

    suspend fun checkDocx(target: File): Result<CitationCheck> = call("check_docx_citations", JSONObject().put("path", target.absolutePath)) { data ->
        CitationCheck(
            missing = Json.strings(data, "missing"),
            unused = Json.strings(data, "unused"),
            duplicates = Json.strings(data, "duplicates"),
            total = Json.int(data, "total") ?: 0,
            bibliography = Json.strings(data, "bibliography"),
        )
    }

    suspend fun fitness(target: File): Result<JSONObject> = call("bibliography_fitness", JSONObject().put("path", target.absolutePath)) { it }

    // ── quality ─────────────────────────────────────────────────────────────
    suspend fun statcheck(text: String): Result<JSONObject> = call("statcheck", JSONObject().put("text", text)) { it }

    suspend fun grim(text: String): Result<JSONObject> = call("grim", JSONObject().put("text", text)) { it }

    suspend fun overlap(source: String, paraphrase: String): Result<OverlapResult> =
        call("overlap_check", JSONObject().put("source", source).put("paraphrase", paraphrase)) { Dto.overlap(it) }

    /** Fact-check a cited statistic against official BPS data (F30). */
    suspend fun claimCheck(text: String): Result<JSONObject> = call("claim_check", JSONObject().put("text", text)) { it }

    suspend fun novelty(title: String): Result<List<JSONObject>> = callArray("novelty_check", JSONObject().put("title", title)) { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
    }

    suspend fun diversity(ids: List<String>): Result<JSONObject> =
        call("diversity", JSONObject().put("ids", JSONArray(ids))) { it }

    suspend fun journal(query: String, isIssn: Boolean): Result<JSONObject> =
        call("check_journal", JSONObject().put("query", query).put("is_issn", isIssn)) { data ->
            JSONObject()
                .put("query", Json.str(data, "query"))
                .put("issn_valid", data.optBoolean("issn_valid", false))
                .put("checklist_url", Json.str(data, "checklist_url"))
                .put("indicators", JSONArray(Json.objs(data, "indicators")))
        }

    // ── data ────────────────────────────────────────────────────────────────
    suspend fun dataCandidates(query: String): Result<Pair<List<JSONObject>, JSONObject>> =
        call("data_candidates", JSONObject().put("query", query)) { data ->
            Json.objs(data, "candidates") to (Json.obj(data, "parsed") ?: JSONObject())
        }

    suspend fun dataSeries(source: String, indicator: String, region: String, from: Int?, to: Int?): Result<SeriesResult> =
        call(
            "data_series",
            JSONObject()
                .put("source", source)
                .put("indicator", indicator)
                .put("region", region)
                .apply {
                    if (from != null && from > 0) put("from_year", from)
                    if (to != null && to > 0) put("to_year", to)
                },
        ) { Dto.series(it) }

    suspend fun exportSeries(series: SeriesResult, target: File): Result<Unit> {
        val points = JSONArray()
        series.years.forEachIndexed { index, year ->
            points.put(JSONObject().put("year", year).put("value", series.values.getOrNull(index) ?: JSONObject.NULL))
        }
        val one = JSONObject()
            .put("id", series.id)
            .put("name", series.name)
            .put("source", series.source.ifBlank { "worldbank" })
            .put("unit", series.unit ?: JSONObject.NULL)
            .put("region", series.region)
            .put("region_name", series.regionName.ifBlank { series.region })
            .put("points", points)
            .put("attribution", series.attribution.ifBlank { "World Bank / BPS" })
            .put("fetched_at", System.currentTimeMillis() / 1000)
        return call("data_export_csv", JSONObject().put("series", JSONArray().put(one)).put("path", target.absolutePath)) { }
    }

    suspend fun csvDescribe(file: File): Result<JSONObject> = call("csv_describe", JSONObject().put("path", file.absolutePath)) { it }

    suspend fun csvAnalyze(file: File, op: String, colA: String, colB: String? = null, group: String? = null): Result<JSONObject> =
        call(
            "csv_analyze",
            JSONObject().put("path", file.absolutePath).put("op", op).put("col_a", colA).put("col_b", colB ?: "").put("group", group ?: ""),
        ) { it }

    suspend fun regress(file: File, xs: List<String>, y: String): Result<JSONObject> =
        call("csv_regress", JSONObject().put("path", file.absolutePath).put("xs", JSONArray(xs)).put("y", y)) { it }

    suspend fun sampleSlovin(population: Double, margin: Double): Result<SampleResult> =
        call("sample_slovin", JSONObject().put("population", population).put("margin", margin)) { Dto.sample(it) }

    suspend fun sampleCochran(p: Double, margin: Double, population: Double?): Result<SampleResult> =
        call("sample_cochran", JSONObject().put("p", p).put("margin", margin).apply { if (population != null && population > 0.0) put("population", population) }) { Dto.sample(it) }

    suspend fun sampleKrejcie(population: Double): Result<SampleResult> =
        call("sample_krejcie", JSONObject().put("population", population)) { Dto.sample(it) }

    suspend fun power(test: String, effect: Double, alpha: Double, power: Double): Result<SampleResult> =
        call("power_required", JSONObject().put("test", test).put("effect", effect).put("alpha", alpha).put("power", power)) { Dto.sample(it) }

    suspend fun chooseTest(
        purpose: String,
        dependent: String,
        independent: String,
        groups: String,
        paired: Boolean,
        normality: Boolean?,
    ): Result<TestChoice> = call(
        "choose_test",
        JSONObject()
            .put("purpose", purpose)
            .put("dependent_scale", dependent)
            .put("independent_scale", independent)
            .put("groups", groups)
            .put("paired", paired)
            .put("normality_ok", normality ?: JSONObject.NULL),
    ) { Dto.testChoice(it) }

    suspend fun mapRegions(): Result<List<Pair<String, String>>> = call("map_regions") { data ->
        Json.objs(data, "regions").map { Json.str(it, "code") to Json.str(it, "name") }
    }

    suspend fun mapRender(values: Map<String, Double>, scale: String): Result<String> =
        call("map_render", JSONObject().put("values", JSONObject(values as Map<*, *>)).put("scale", scale).put("width", 1000).put("height", 640)) { data ->
            if (!data.optBoolean("available", false)) "" else data.optString("png_base64")
        }

    // ── index ───────────────────────────────────────────────────────────────
    suspend fun gapPreview(topic: String): Result<JSONObject> =
        call("gap_preview", JSONObject().put("topic", topic)) { it }

    suspend fun indexSearch(query: String, limit: Int = 30, province: String? = null): Result<List<ThesisHit>> =
        call("index_search", JSONObject().put("query", query).put("limit", limit).put("province", province ?: "")) { data ->
            Json.objs(data, "records").map { o ->
                ThesisHit(
                    title = Json.str(o, "title"),
                    authors = Json.str(o, "authors"),
                    year = Json.int(o, "year"),
                    repository = Json.str(o, "repository"),
                    province = Json.str(o, "province"),
                    url = Json.str(o, "url"),
                    doi = Json.strOrNull(o, "doi"),
                    score = Json.dbl(o, "score") ?: 0.0,
                )
            }
        }

    suspend fun indexInfo(): Result<JSONObject> = call("index_info") { it }

    /** Published manifest, fetched through the native HTTP layer (UA, cache, limits). */
    suspend fun indexManifest(url: String = ""): Result<JSONObject> = call("index_manifest", JSONObject().put("url", url)) { it }

    suspend fun indexDownload(manifest: String): Result<JSONObject> = call("index_download", JSONObject().put("manifest", manifest)) { it }

    suspend fun indexRemove(): Result<Unit> = call("index_remove") { }

    // ── pdf ─────────────────────────────────────────────────────────────────
    data class PdfPage(val width: Int, val height: Int, val rgb: ByteArray)

    suspend fun pdfPages(file: File): Result<Int> = call("pdf_pages", JSONObject().put("path", file.absolutePath)) { it.optInt("pages") }

    suspend fun pdfRender(file: File, page: Int, scale: Float): Result<PdfPage> =
        call("pdf_render", JSONObject().put("path", file.absolutePath).put("page", page).put("scale", scale)) { data ->
            val b64 = data.optString("rgb_base64")
            PdfPage(data.optInt("width"), data.optInt("height"), android.util.Base64.decode(b64, android.util.Base64.DEFAULT))
        }

    suspend fun pdfText(file: File, page: Int): Result<Pair<String, List<JSONObject>>> =
        call("pdf_text", JSONObject().put("path", file.absolutePath).put("page", page)) { data ->
            data.optString("text") to Json.objs(data, "chunks")
        }

    suspend fun pdfOutline(file: File): Result<List<JSONObject>> = callArray("pdf_outline", JSONObject().put("path", file.absolutePath)) { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
    }

    suspend fun pdfSearch(file: File, needle: String): Result<List<Int>> = callArray("pdf_search", JSONObject().put("path", file.absolutePath).put("needle", needle)) { arr ->
        (0 until arr.length()).map { arr.optInt(it) }
    }

    suspend fun pdfSections(file: File): Result<List<JSONObject>> = callArray("pdf_section", JSONObject().put("path", file.absolutePath)) { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
    }

    // ── downloads, opportunities, alerts ────────────────────────────────────
    suspend fun queueDownload(url: String, recordId: String?, kind: String = "pdf"): Result<Long> =
        call("queue_download", JSONObject().put("url", url).put("record_id", recordId ?: "").put("kind", kind)) { it.optLong("value") }

    suspend fun queueItems(): Result<List<JSONObject>> = callArray("queue_items") { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
    }

    suspend fun runQueue(): Result<JSONObject> = call("run_queue") { it }

    suspend fun queuePause(): Result<Unit> = call("queue_pause") { }

    suspend fun queueResume(): Result<Unit> = call("queue_resume") { }

    suspend fun queueStatus(): Result<Boolean> = call("queue_status") { it.optBoolean("paused", false) }

    suspend fun nightWindow(): Result<JSONObject> = call("night_window") { it }

    suspend fun setNightWindow(start: String, end: String, wifi: Boolean, charging: Boolean): Result<Unit> =
        call("set_night_window", JSONObject().put("start", start).put("end", end).put("wifi_only", wifi).put("charging_only", charging)) { }

    suspend fun opportunityFeeds(): Result<List<JSONObject>> = callArray("opportunity_feeds") { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
    }

    suspend fun addOpportunityFeed(name: String, url: String, kind: String): Result<Unit> =
        call("opportunity_add_feed", JSONObject().put("name", name).put("url", url).put("kind", kind)) { }

    suspend fun refreshOpportunities(): Result<JSONObject> = call("opportunity_refresh") { it }

    suspend fun opportunities(keyword: String? = null, kind: String = ""): Result<List<Opportunity>> =
        callArray("opportunities", JSONObject().put("keyword", keyword ?: "").put("kind", kind)) { arr ->
            (0 until arr.length()).mapNotNull { i ->
                arr.optJSONObject(i)?.let {
                    Opportunity(
                        id = Json.long(it, "id"),
                        title = Json.str(it, "title"),
                        link = Json.str(it, "link"),
                        summary = Json.str(it, "summary"),
                        deadline = Json.strOrNull(it, "deadline"),
                        kind = Json.str(it, "kind"),
                        status = Json.str(it, "status"),
                    )
                }
            }
        }

    suspend fun alerts(unreadOnly: Boolean = false): Result<List<Alert>> = callArray("alerts", JSONObject().put("unread_only", unreadOnly)) { data ->
        (0 until data.length()).mapNotNull { data.optJSONObject(it) }.map {
            Alert(Json.long(it, "id"), Json.str(it, "kind"), Json.str(it, "title"), Json.str(it, "body"), Json.long(it, "created_at"))
        }
    }

    suspend fun alertRead(id: Long): Result<Unit> = call("alert_read", JSONObject().put("id", id)) { }

    suspend fun checkAlerts(): Result<JSONObject> = call("check_alerts") { it }

    // ── export & privacy ────────────────────────────────────────────────────
    suspend fun exportAll(target: File): Result<Unit> = call("export_all", JSONObject().put("path", target.absolutePath)) { }

    suspend fun previewBundle(file: File): Result<JSONObject> = call("preview_share_bundle", JSONObject().put("path", file.absolutePath)) { it }

    suspend fun importBundle(file: File): Result<JSONObject> = call("import_share_bundle", JSONObject().put("path", file.absolutePath)) { it }

    suspend fun shareBundle(ids: List<String>, target: File): Result<JSONObject> =
        call("share_bundle", JSONObject().put("ids", JSONArray(ids)).put("path", target.absolutePath)) { it }

    suspend fun wipeAll(keepSettings: Boolean): Result<Unit> = call("wipe_all", JSONObject().put("keep_settings", keepSettings)) { }

    suspend fun traffic(): Result<List<JSONObject>> = callArray("traffic_summary") { arr ->
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
    }

    suspend fun cacheStats(): Result<Pair<Long, Long>> = call("cache_stats") { data ->
        Json.long(data, "entries") to Json.long(data, "bytes")
    }

    suspend fun clearCache(): Result<Unit> = call("clear_cache") { }

    // ── AI & Zotero ─────────────────────────────────────────────────────────
    suspend fun aiComplete(system: String, prompt: String): Result<String> =
        call("ai_complete", JSONObject().put("system", system).put("prompt", prompt)) { it.optString("text") }

    suspend fun licenseInfo(recordId: String, english: Boolean): Result<JSONObject> =
        call("license_info", JSONObject().put("record_id", recordId).put("english", english)) { it }

    suspend fun zoteroPush(ids: List<String>): Result<Int> =
        call("zotero_push", JSONObject().put("ids", JSONArray(ids))) { it.optInt("sent") }
}
