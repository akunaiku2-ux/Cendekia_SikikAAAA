package app.cendekia.work

import android.Manifest
import android.app.Notification
import android.app.NotificationManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import app.cendekia.R

object Notifications {
    /** Every notification is posted on the one channel created in CendekiaApp. */
    private const val CHANNEL_ID = "cendekia"

    /**
     * @param tag stable grouping key (never used as a channel id)
     * @param title visible title
     * @param body visible body
     * @param groupKey when set, notifications collapse under this summary key
     */
    fun notify(context: Context, tag: String, title: String, body: String, groupKey: String? = null) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) return
        val builder = NotificationCompat.Builder(context, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(NotificationCompat.BigTextStyle().bigText(body))
            .setAutoCancel(true)
            .setChannelId(CHANNEL_ID)
        if (groupKey != null) builder.setGroup(groupKey)
        val notification: Notification = builder.build()
        context.getSystemService(NotificationManager::class.java).notify(tag, 1001, notification)
    }
}
