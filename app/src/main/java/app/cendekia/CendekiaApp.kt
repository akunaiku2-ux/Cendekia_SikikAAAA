package app.cendekia

import android.app.Application
import android.app.NotificationChannel
import android.app.NotificationManager
import android.os.Build
import app.cendekia.data.Repository
import app.cendekia.work.AlertsWorker
import app.cendekia.work.IndexWorker
import app.cendekia.work.QueueWorker
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import java.util.concurrent.TimeUnit

class CendekiaApp : Application() {
    override fun onCreate() {
        super.onCreate()
        Repository.init(this)
        createNotificationChannel()
        scheduleWork()
    }

    private fun createNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel("cendekia", getString(R.string.notif_channel), NotificationManager.IMPORTANCE_DEFAULT)
            channel.description = getString(R.string.notif_alerts)
            getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
        }
    }

    private fun scheduleWork() {
        val network = Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build()
        WorkManager.getInstance(this).enqueueUniquePeriodicWork(
            "cendekia-alerts",
            ExistingPeriodicWorkPolicy.KEEP,
            PeriodicWorkRequestBuilder<AlertsWorker>(6, TimeUnit.HOURS).setConstraints(network).build(),
        )
        WorkManager.getInstance(this).enqueueUniquePeriodicWork(
            "cendekia-queue",
            ExistingPeriodicWorkPolicy.KEEP,
            PeriodicWorkRequestBuilder<QueueWorker>(1, TimeUnit.HOURS).setConstraints(network).build(),
        )
        WorkManager.getInstance(this).enqueueUniquePeriodicWork(
            "cendekia-index",
            ExistingPeriodicWorkPolicy.KEEP,
            PeriodicWorkRequestBuilder<IndexWorker>(7, TimeUnit.DAYS).setConstraints(network).build(),
        )
    }
}
