package com.mali.openhuaweiband10.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

// Exact iOS system palette matching the iPhone screenshots
val IosBlue = Color(0xFF0A84FF)
val IosPink = Color(0xFFFF375F)
val IosOrange = Color(0xFFFF9F0A)
val IosIndigo = Color(0xFF5E5CE6)
val IosTeal = Color(0xFF30D1C8)
val IosCyan = Color(0xFF32ADE6)
val IosGreen = Color(0xFF30D158)
val IosRed = Color(0xFFFF453A)
val IosYellow = Color(0xFFFFD60A)
val IosPurple = Color(0xFFBF5AF2)
val IosGray = Color(0xFF8E8E93)

val DarkBg = Color(0xFF000000)
val DarkCard = Color(0xFF1C1C1E)
val DarkCardElevated = Color(0xFF2C2C2E)
val DarkDivider = Color(0xFF2C2C2E)
val DarkSecondaryText = Color(0xFF8E8E93)

val LightBg = Color(0xFFF2F2F7)
val LightCard = Color(0xFFFFFFFF)
val LightCardElevated = Color(0xFFE5E5EA)
val LightDivider = Color(0xFFE5E5EA)
val LightSecondaryText = Color(0xFF6C6C70)

private val DarkColors = darkColorScheme(
    primary = IosBlue,
    onPrimary = Color.White,
    secondary = IosTeal,
    tertiary = IosIndigo,
    background = DarkBg,
    onBackground = Color.White,
    surface = DarkCard,
    onSurface = Color.White,
    surfaceVariant = DarkCardElevated,
    onSurfaceVariant = DarkSecondaryText,
    outline = DarkDivider,
    error = IosRed,
)

private val LightColors = lightColorScheme(
    primary = Color(0xFF007AFF),
    onPrimary = Color.White,
    secondary = Color(0xFF00A89E),
    tertiary = Color(0xFF5856D6),
    background = LightBg,
    onBackground = Color.Black,
    surface = LightCard,
    onSurface = Color.Black,
    surfaceVariant = LightCardElevated,
    onSurfaceVariant = LightSecondaryText,
    outline = LightDivider,
    error = Color(0xFFFF3B30),
)

@Composable
fun OpenBandTheme(
    themeMode: String,
    content: @Composable () -> Unit,
) {
    val dark = when (themeMode) {
        "dark" -> true
        "light" -> false
        else -> isSystemInDarkTheme()
    }
    MaterialTheme(
        colorScheme = if (dark) DarkColors else LightColors,
        content = content,
    )
}
