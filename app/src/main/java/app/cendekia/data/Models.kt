package app.cendekia.data

import app.cendekia.native.Json
import org.json.JSONObject

data class Record(
    val id: String,
    val kind: String,
    val kindLabel: String,
    val title: String,
    val authors: List<String>,
    val year: Int?,
    val venue: String?,
    val doi: String?,
    val urls: List<String>,
    val abstractText: String?,
    val lang: String?,
    val citationCount: Int?,
    val oaStatus: String,
    val oaLocations: List<OaLocation>,
    val license: String?,
    val isRetracted: Boolean?,
    val providers: List<String>,
    val fetchedAt: Long,
    val hasOa: Boolean,
    // The core already emits `issn`; the badge path needs it to know whether a journal is
    // identifiable at all (and therefore whether "SINTA unavailable" is worth saying).
    val issn: List<String> = emptyList(),
) {
    companion object {
        fun from(o: JSONObject): Record {
            val authors = Json.objs(o, "authors").mapNotNull { it.optString("name").takeIf(String::isNotBlank) }
            val locs = Json.objs(o, "oa_locations").map { OaLocation.from(it) }
            return Record(
                id = Json.str(o, "id"),
                kind = Json.str(o, "kind", "other"),
                kindLabel = Json.str(o, "kind_label"),
                title = Json.str(o, "title"),
                authors = authors,
                year = Json.int(o, "year"),
                venue = Json.strOrNull(o, "venue"),
                doi = Json.strOrNull(o, "doi"),
                urls = Json.strings(o, "urls"),
                abstractText = Json.strOrNull(o, "abstract"),
                lang = Json.strOrNull(o, "lang"),
                citationCount = Json.int(o, "citation_count"),
                oaStatus = Json.str(o, "oa_status", "unknown"),
                oaLocations = locs,
                license = Json.strOrNull(o, "license"),
                isRetracted = if (o.has("is_retracted") && !o.isNull("is_retracted")) o.optBoolean("is_retracted") else null,
                providers = Json.strings(o, "providers"),
                fetchedAt = Json.long(o, "fetched_at"),
                hasOa = Json.bool(o, "has_oa"),
                issn = Json.strings(o, "issn"),
            )
        }
    }
}

data class OaLocation(val url: String, val version: String?, val license: String?, val isPdf: Boolean) {
    companion object {
        fun from(o: JSONObject) = OaLocation(
            url = Json.str(o, "url"),
            version = Json.strOrNull(o, "version"),
            license = Json.strOrNull(o, "license"),
            isPdf = Json.bool(o, "is_pdf"),
        )
    }
}

data class ProviderStatus(val provider: String, val state: String, val count: Int, val needs: String?)

data class SearchResult(
    val records: List<Record>,
    val statuses: List<ProviderStatus>,
    val expanded: String,
    val expansions: List<String>,
    val page: Int,
)

data class LibraryItem(
    val id: Long,
    val recordId: String,
    val title: String,
    val authors: String,
    val year: Int?,
    val venue: String?,
    val doi: String?,
    val status: String,
    val favorite: Boolean,
    val addedAt: Long,
    val lastPage: Long?,
    val filePath: String?,
    val collections: List<String>,
    val tags: List<String>,
) {
    companion object {
        fun from(o: JSONObject) = LibraryItem(
            id = Json.long(o, "id"),
            recordId = Json.str(o, "record_id"),
            title = Json.str(o, "title"),
            authors = Json.str(o, "authors"),
            year = Json.int(o, "year"),
            venue = Json.strOrNull(o, "venue"),
            doi = Json.strOrNull(o, "doi"),
            status = Json.str(o, "status", "unread"),
            favorite = Json.bool(o, "favorite"),
            addedAt = Json.long(o, "added_at"),
            lastPage = if (o.has("last_page") && !o.isNull("last_page")) o.optLong("last_page") else null,
            filePath = Json.strOrNull(o, "file_path"),
            collections = Json.strings(o, "collections"),
            tags = Json.strings(o, "tags"),
        )
    }
}

data class Note(val id: Long, val title: String, val body: String, val links: List<String>)

data class Flashcard(val id: Long, val deck: String, val front: String, val back: String, val reps: Int, val intervalDays: Double)

data class Chapter(val id: Long, val title: String, val target: Long, val current: Long, val status: String, val deadline: String?)

data class Checklist(val id: Long, val name: String, val total: Int, val done: Int)

data class SeriesPoint(val year: Int, val value: Double?)

data class DataSeries(val id: String, val name: String, val source: String, val unit: String?, val regionName: String, val points: List<SeriesPoint>, val attribution: String) {
    companion object {
        fun from(o: JSONObject) = DataSeries(
            id = Json.str(o, "id"),
            name = Json.str(o, "name"),
            source = Json.str(o, "source"),
            unit = Json.strOrNull(o, "unit"),
            regionName = Json.str(o, "region_name"),
            points = Json.objs(o, "points").map { SeriesPoint(Json.int(it, "year") ?: 0, Json.dbl(it, "value")) },
            attribution = Json.str(o, "attribution"),
        )
    }
}

data class Opportunity(val id: Long, val title: String, val link: String, val summary: String, val deadline: String?, val kind: String, val status: String)

data class Alert(val id: Long, val kind: String, val title: String, val body: String, val createdAt: Long)

data class ThesisHit(val title: String, val authors: String, val year: Int?, val repository: String, val province: String, val url: String, val doi: String?, val score: Double)

data class AppSettings(
    val language: String,
    val theme: String,
    val saveData: Boolean,
    val wifiOnlyDownloads: Boolean,
    val perProviderTimeout: Int,
    val citationStyle: String,
    val campusProxy: String?,
    val userName: String?,
    val email: String?,
    val aiProvider: String?,
    val aiModel: String?,
    val aiBaseUrl: String?,
    val cacheBytes: Long,
    val cacheEntries: Long,
) {
    companion object {
        fun from(o: JSONObject) = AppSettings(
            language = Json.str(o, "language", "id"),
            theme = Json.str(o, "theme", "system"),
            saveData = Json.bool(o, "save_data"),
            wifiOnlyDownloads = Json.bool(o, "wifi_only_downloads", true),
            perProviderTimeout = Json.int(o, "per_provider_timeout_secs") ?: 12,
            citationStyle = Json.str(o, "citation_style", "apa"),
            campusProxy = Json.strOrNull(o, "campus_proxy"),
            userName = Json.strOrNull(o, "user_name"),
            email = Json.strOrNull(o, "email"),
            aiProvider = Json.strOrNull(o, "ai_provider"),
            aiModel = Json.strOrNull(o, "ai_model"),
            aiBaseUrl = Json.strOrNull(o, "ai_base_url"),
            cacheBytes = Json.long(o, "cache_bytes"),
            cacheEntries = Json.long(o, "cache_entries"),
        )
    }
}

data class Provider(val id: String, val kinds: List<String>, val keyService: String?, val ready: Boolean, val enabled: Boolean) {
    companion object {
        fun from(o: JSONObject) = Provider(
            id = Json.str(o, "id"),
            kinds = Json.strings(o, "kinds"),
            keyService = Json.strOrNull(o, "key_service"),
            ready = Json.bool(o, "ready", true),
            enabled = Json.bool(o, "enabled", true),
        )
    }
}
