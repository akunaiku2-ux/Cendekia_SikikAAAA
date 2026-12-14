package app.cendekia.data

import android.content.Context
import androidx.annotation.StringRes
import app.cendekia.R
import app.cendekia.native.Core
import java.io.IOException
import java.net.SocketTimeoutException
import java.net.UnknownHostException

/**
 * Turns a failure into something a user can act on.
 *
 * The core answers with a machine `code` (`network`, `timeout`, `rate_limited`, …) and
 * an English `message`. Showing the message leaks implementation wording and ignores
 * the localisation the app already ships, so every screen that displays an error maps
 * the code through here instead.
 */
object ErrorText {

    @StringRes
    fun resourceFor(throwable: Throwable): Int? = when {
        throwable is Core.CoreException -> when (throwable.code) {
            "network" -> R.string.err_network
            "timeout" -> R.string.err_timeout
            "rate_limited" -> R.string.err_rate_limited
            "offline" -> R.string.err_offline
            "key_missing" -> R.string.err_key_missing
            "policy_blocked" -> R.string.err_policy
            "too_large" -> R.string.err_too_large
            "parse" -> R.string.err_parse
            "pdf" -> R.string.err_pdf
            "not_found" -> R.string.err_not_found
            // `config`, `db` and `lock` have no user-facing phrasing; falling back to the
            // core's own message keeps the screen honest instead of inventing a cause.
            else -> null
        }
        throwable is SocketTimeoutException -> R.string.err_timeout
        throwable is UnknownHostException -> R.string.err_network
        throwable is IOException -> R.string.err_network
        else -> null
    }

    /** Localized, human-readable text for a failure; never empty. */
    fun of(context: Context, throwable: Throwable): String {
        val res = resourceFor(throwable)
        if (res != null) return context.getString(res)
        val detail = throwable.message?.takeIf { it.isNotBlank() }
        return detail ?: context.getString(R.string.common_failed)
    }
}
