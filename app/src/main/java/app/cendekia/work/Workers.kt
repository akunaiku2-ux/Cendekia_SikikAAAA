package app.cendekia.work

import android.content.Context
import androidx.work.CoroutineWorker
import androidx.work.WorkerParameters
import app.cendekia.R
import app.cendekia.data.Repository

/** Periodic topic alerts (F45) driven entirely by the Rust core. */
class AlertsWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        Repository.init(applicationContext)
        Repository.checkAlerts().onSuccess { summary ->
            val fresh = summary.optInt("new", 0)
            if (fresh > 0) {
                val count = applicationContext.resources.getQuantityString(
                    R.plurals.alert_new_count, fresh, fresh,
                )
                Notifications.notify(
                    applicationContext,
                    "topic-alerts",
                    applicationContext.getString(R.string.alerts_title),
                    count,
                    groupKey = "cendekia.alerts",
                )
            }
        }
        return Result.success()
    }
}

/** Night-window download queue (F33). */
class QueueWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        Repository.init(applicationContext)
        Repository.runQueue()
        return Result.success()
    }
}

/**
 * Weekly static-index refresh (F56).
 *
 * Only runs for a user who already downloaded the index once: an index nobody asked for
 * must not consume metered data. When it does run, it compares the published manifest
 * with the local one and only re-downloads when the corpus actually changed.
 */
class IndexWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        Repository.init(applicationContext)
        val info = Repository.indexInfo().getOrNull() ?: return Result.success()
        val localShards = info.optJSONArray("shards")?.length() ?: 0
        val localRecords = info.optLong("records", 0)
        if (localShards == 0) return Result.success()

        val manifest = Repository.indexManifest().getOrNull() ?: return Result.success()
        val publishedRecords = manifest.optLong("records", 0)
        val publishedAt = manifest.optString("generated_at")
        val localAt = info.optString("generated_at")
        // Same corpus, same stamp: nothing to download. Anything else means the weekly
        // job published newer data, so swap it in.
        if (publishedRecords == localRecords && publishedAt.isNotEmpty() && publishedAt == localAt) {
            return Result.success()
        }
        return Repository.indexDownload(manifest.optString("manifest"))
            .fold({ Result.success() }, { Result.retry() })
    }
}
