package app.cendekia.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

private val Ink = Color(0xFF1B1F3B)
private val Amber = Color(0xFFF2B705)
private val Teal = Color(0xFF0E7C66)
private val Sand = Color(0xFFFDF8EC)

private val Light = lightColorScheme(
    primary = Ink,
    onPrimary = Color.White,
    primaryContainer = Color(0xFFDDE3FF),
    onPrimaryContainer = Ink,
    secondary = Teal,
    onSecondary = Color.White,
    secondaryContainer = Color(0xFFB8EFE1),
    onSecondaryContainer = Color(0xFF00201A),
    tertiary = Amber,
    onTertiary = Ink,
    tertiaryContainer = Color(0xFFFFE7A3),
    onTertiaryContainer = Color(0xFF241A00),
    background = Sand,
    onBackground = Ink,
    surface = Color(0xFFFFFBF2),
    onSurface = Ink,
    surfaceVariant = Color(0xFFEAE6DC),
    onSurfaceVariant = Color(0xFF49463C),
    error = Color(0xFFB3261E),
    onError = Color.White,
)

private val Dark = darkColorScheme(
    primary = Color(0xFFB8C4FF),
    onPrimary = Color(0xFF14204C),
    primaryContainer = Color(0xFF2D3A6B),
    onPrimaryContainer = Color(0xFFDDE3FF),
    secondary = Color(0xFF7CD9C4),
    onSecondary = Color(0xFF00382E),
    secondaryContainer = Color(0xFF005143),
    onSecondaryContainer = Color(0xFFB8EFE1),
    tertiary = Color(0xFFF2B705),
    onTertiary = Color(0xFF1B1F3B),
    tertiaryContainer = Color(0xFF6A4E00),
    onTertiaryContainer = Color(0xFFFFE7A3),
    background = Color(0xFF12141F),
    onBackground = Color(0xFFE6E2D9),
    surface = Color(0xFF191C28),
    onSurface = Color(0xFFE6E2D9),
    surfaceVariant = Color(0xFF2A2E3C),
    onSurfaceVariant = Color(0xFFCAC6BC),
    error = Color(0xFFFFB4AB),
    onError = Color(0xFF690005),
)

@Composable
fun CendekiaTheme(theme: String = "system", content: @Composable () -> Unit) {
    val dark = when (theme) {
        "dark" -> true
        "light" -> false
        else -> isSystemInDarkTheme()
    }
    val scheme = if (dark) Dark else Light
    MaterialTheme(colorScheme = scheme, typography = CendekiaTypography, content = content)
}
