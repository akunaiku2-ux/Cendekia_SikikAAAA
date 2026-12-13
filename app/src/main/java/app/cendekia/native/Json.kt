package app.cendekia.native

import org.json.JSONArray
import org.json.JSONObject

/** Small JSON accessors that never throw on missing/mistyped fields. */
object Json {
    fun str(o: JSONObject?, key: String, def: String = ""): String = o?.optString(key, def) ?: def
    fun strOrNull(o: JSONObject?, key: String): String? {
        val v = o?.optString(key, "").orEmpty()
        return v.ifBlank { null }
    }
    fun int(o: JSONObject?, key: String): Int? = if (o == null || o.isNull(key)) null else o.optInt(key)
    fun long(o: JSONObject?, key: String): Long = o?.optLong(key) ?: 0L
    fun dbl(o: JSONObject?, key: String): Double? = if (o == null || o.isNull(key)) null else o.optDouble(key)
    fun bool(o: JSONObject?, key: String, def: Boolean = false): Boolean = o?.optBoolean(key, def) ?: def
    fun arr(o: JSONObject?, key: String): JSONArray = o?.optJSONArray(key) ?: JSONArray()
    fun obj(o: JSONObject?, key: String): JSONObject? = o?.optJSONObject(key)
    fun strings(o: JSONObject?, key: String): List<String> {
        val a = arr(o, key)
        return (0 until a.length()).mapNotNull { a.optString(it) }
    }
    fun objs(o: JSONObject?, key: String): List<JSONObject> {
        val a = arr(o, key)
        return (0 until a.length()).mapNotNull { a.optJSONObject(it) }
    }
    fun ints(o: JSONObject?, key: String): List<Int> {
        val a = arr(o, key)
        return (0 until a.length()).map { a.optInt(it) }
    }
    fun fromList(items: List<JSONObject>): JSONArray = JSONArray().also { arr -> items.forEach { arr.put(it) } }
}
