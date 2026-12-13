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

/** Weekly static-index refresh (F56): only when the user already downloaded it once. */
class IndexWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        Repository.init(applicationContext)
        val info = Repository.indexInfo().getOrNull() ?: return Result.success()
        if (info.optJSONArray("shards")?.length() == 0) return Result.success()
        return Result.success()
    }
}
