package app.cendekia.util

import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

fun humanBytes(bytes: Long): String {
    if (bytes <= 0) return "0 B"
    val units = listOf("B", "KB", "MB", "GB")
    var value = bytes.toDouble()
    var unit = 0
    while (value >= 1024 && unit < units.lastIndex) {
        value /= 1024
        unit++
    }
    return String.format(Locale.US, if (value >= 10 || unit == 0) "%.0f %s" else "%.1f %s", value, units[unit])
}

fun formatMillis(millis: Long): String {
    if (millis <= 0) return "—"
    val fmt = SimpleDateFormat("d MMM yyyy HH:mm", Locale.getDefault())
    return fmt.format(Date(millis))
}
