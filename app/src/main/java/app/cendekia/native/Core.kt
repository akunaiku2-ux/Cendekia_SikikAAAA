package app.cendekia.native

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * Single JNI entry point into the Rust core. Every call is `nativeCall(method, json)`
 * and returns a `{"ok":..,"data":..}` envelope; errors never throw across JNI.
 */
object Core {
    init {
        System.loadLibrary("cendekia")
    }

    private external fun nativeCall(method: String, argsJson: String): String

    class CoreException(val code: String, override val message: String) : Exception(message)

    /**
     * Returns the *unwrapped* `data` value. When the core answers with a scalar or array
     * (e.g. `history` -> `[]`, `library_add` -> `12`) it is wrapped under `value` so that
     * callers always get an object. Errors are thrown as [CoreException].
     */
    fun raw(method: String, args: JSONObject = JSONObject()): JSONObject {
        val reply = nativeCall(method, args.toString())
        val envelope = JSONObject(reply)
        if (!envelope.optBoolean("ok", false)) {
            throw CoreException(envelope.optString("code", "other"), envelope.optString("message", "error"))
        }
        return when (val data = envelope.opt("data")) {
            null, JSONObject.NULL -> JSONObject()
            is JSONObject -> data
            else -> JSONObject().put("value", data)
        }
    }

    /** Raw scalar/array/object value without the object coercion. */
    fun value(method: String, args: JSONObject = JSONObject()): Any? {
        val reply = nativeCall(method, args.toString())
        val envelope = JSONObject(reply)
        if (!envelope.optBoolean("ok", false)) {
            throw CoreException(envelope.optString("code", "other"), envelope.optString("message", "error"))
        }
        return envelope.opt("data")
    }

    fun <T> run(method: String, args: JSONObject = JSONObject(), block: (JSONObject) -> T): Result<T> = runCatching {
        block(raw(method, args))
    }

    fun init(context: Context) {
        val files = context.filesDir
        File(files, "downloads").mkdirs()
        File(files, "exports").mkdirs()
        File(context.cacheDir, "http").mkdirs()
        raw(
            "init",
            JSONObject()
                .put("db_path", File(files, "cendekia.db").absolutePath)
                .put("cache_dir", File(context.cacheDir, "http").absolutePath)
                .put("download_dir", File(files, "downloads").absolutePath),
        )
    }

    // ── typed helpers ───────────────────────────────────────────────────────
    fun settings(): JSONObject = raw("settings")
    fun updateSettings(json: JSONObject) { raw("update_settings", json) }
    fun providers(): JSONArray = raw("providers").optJSONArray("providers") ?: JSONArray()
    fun enabledProviderIds(): List<String> {
        val arr = raw("enabled_providers").optJSONArray("data") ?: JSONArray()
        return (0 until arr.length()).map { arr.optString(it) }
    }
    fun setEnabledProviders(ids: List<String>) {
        raw("set_enabled_providers", JSONObject().put("ids", JSONArray(ids)))
    }
    fun appInfo(): JSONObject = raw("app_info")
}
