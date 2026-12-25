package app.cendekia.data

import org.json.JSONArray
import org.json.JSONObject

/**
 * Shapes returned by the Rust FFI. Kept in one file (no custom serializers):
 * every field mirrors the JSON emitted by `core/cendekia-ffi/src/lib.rs`.
 */
data class SeriesResult(
    val id: String,
    val name: String,
    val unit: String?,
    val region: String,
    val regionName: String,
    val source: String,
    val attribution: String,
    val years: List<Int>,
    val values: List<Double?>,
) {
    val points: List<Pair<Int, Double?>> get() = years.zip(values)
    val last: Double? get() = values.lastOrNull { it != null }
}

data class SampleResult(val n: Int?, val nTotal: Int?, val nPerGroup: Int?, val formula: String, val assumptions: String, val achievedPower: Double?)

data class TestChoice(val mainTest: String, val alternative: String, val assumptions: List<String>, val reportTemplate: String, val interpretation: String)

data class OverlapResult(
    val containment: Double,
    val jaccard: Double,
    val longestCommonWords: Int,
    val flaggedSentences: List<String>,
)

data class JournalInfo(
    val found: Boolean,
    val name: String,
    val publisher: String,
    val issn: List<String>,
    val isOa: Boolean,
    val quartile: String,
    val warnings: List<String>,
    val inDoaj: Boolean,
)

object Dto {
    fun series(o: JSONObject?): SeriesResult {
        if (o == null) return SeriesResult("", "", null, "", "", "", "", emptyList(), emptyList())
        val points = JSONArr.objs(o, "points")
        return SeriesResult(
            id = o.optString("id"),
            name = o.optString("name"),
            unit = o.optString("unit").ifBlank { null },
            region = o.optString("region"),
            regionName = o.optString("region_name").ifBlank { o.optString("region") },
            source = o.optString("source"),
            attribution = o.optString("attribution"),
            years = points.map { it.optInt("year") },
            values = points.map { p -> if (p.isNull("value")) null else p.optDouble("value") },
        )
    }

    fun sample(o: JSONObject): SampleResult = SampleResult(
        n = o.optInt("n", -1).takeIf { it >= 0 },
        nTotal = o.optInt("n_total", -1).takeIf { it >= 0 },
        nPerGroup = o.optInt("n_per_group", -1).takeIf { it >= 0 },
        formula = o.optString("formula"),
        assumptions = o.optString("assumptions"),
        achievedPower = if (o.has("achieved_power") && !o.isNull("achieved_power")) o.optDouble("achieved_power") else null,
    )

    fun testChoice(o: JSONObject): TestChoice = TestChoice(
        mainTest = o.optString("main_test"),
        alternative = o.optString("alternative_test"),
        assumptions = JSONArr.strings(o, "assumptions"),
        reportTemplate = o.optString("report_template"),
        interpretation = o.optString("interpretation"),
    )

    fun overlap(o: JSONObject): OverlapResult = OverlapResult(
        containment = o.optDouble("containment", 0.0),
        jaccard = o.optDouble("jaccard", 0.0),
        longestCommonWords = o.optInt("longest_common_words", 0),
        flaggedSentences = JSONArr.strings(o, "flagged_sentences"),
    )

    fun journal(o: JSONObject): JournalInfo = JournalInfo(
        found = o.optBoolean("found", true),
        name = o.optString("name"),
        publisher = o.optString("publisher"),
        issn = JSONArr.strings(o, "issn"),
        isOa = o.optBoolean("is_oa"),
        quartile = o.optString("quartile"),
        warnings = JSONArr.strings(o, "warnings"),
        inDoaj = o.optBoolean("in_doaj"),
    )
}

/** Array readers that never throw. */
object JSONArr {
    fun strings(o: JSONObject?, key: String): List<String> {
        val a = o?.optJSONArray(key) ?: return emptyList()
        return (0 until a.length()).mapNotNull { a.optString(it).takeIf(String::isNotBlank) }
    }

    fun objs(o: JSONObject?, key: String): List<JSONObject> {
        val a = o?.optJSONArray(key) ?: return emptyList()
        return (0 until a.length()).mapNotNull { a.optJSONObject(it) }
    }

    fun ints(o: JSONObject?, key: String): List<Int> {
        val a = o?.optJSONArray(key) ?: return emptyList()
        return (0 until a.length()).map { a.optInt(it) }
    }

    fun dbls(o: JSONObject?, key: String): List<Double?> {
        val a: JSONArray = o?.optJSONArray(key) ?: return emptyList()
        return (0 until a.length()).map { i -> if (a.isNull(i)) null else a.optDouble(i) }
    }

    fun of(vararg values: Any?): JSONArray = JSONArray().also { arr -> values.forEach { arr.put(it) } }
}
