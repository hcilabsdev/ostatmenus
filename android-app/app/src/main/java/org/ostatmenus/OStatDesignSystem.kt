package org.ostatmenus

import android.os.Build
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

// ---------------------------------------------------------------------------
// 3-Tier Material 3 Window Size Classes (Compact / Medium / Expanded)
// ---------------------------------------------------------------------------

enum class WindowClass {
    Compact,   // < 600 dp (Phones, narrow split-screen)
    Medium,    // 600..839 dp (Portrait Pixel Tablet, unfolded foldables)
    Expanded   // >= 840 dp (Landscape Pixel Tablet, Chromebooks, large tablets)
}

val LocalWindowClass = staticCompositionLocalOf { WindowClass.Compact }
val LocalIsTablet = staticCompositionLocalOf { false }

fun computeWindowClass(screenWidthDp: Int): WindowClass = when {
    screenWidthDp >= 840 -> WindowClass.Expanded
    screenWidthDp >= 600 -> WindowClass.Medium
    else -> WindowClass.Compact
}

// ---------------------------------------------------------------------------
// Calm Material 3 Semantic Color Schemes + Android 12+ Dynamic Color
// ---------------------------------------------------------------------------

@Composable
fun rememberOStatColorScheme(theme: GlassTheme): ColorScheme {
    val ctx = LocalContext.current
    if (theme == GlassTheme.DynamicSystem && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
        val isSysDark = androidx.compose.foundation.isSystemInDarkTheme()
        return if (isSysDark) dynamicDarkColorScheme(ctx) else dynamicLightColorScheme(ctx)
    }
    return remember(theme) {
        if (theme.isLight) {
            lightColorScheme(
                primary = theme.accent,
                onPrimary = Color.White,
                primaryContainer = theme.accent.copy(alpha = 0.14f),
                onPrimaryContainer = Color(0xFF153673),
                secondary = theme.secondary,
                onSecondary = Color.White,
                secondaryContainer = theme.accent.copy(alpha = 0.14f),
                onSecondaryContainer = Color(0xFF153673),
                background = theme.bgTop,
                onBackground = theme.textPrimary,
                surface = theme.bgTop,
                onSurface = theme.textPrimary,
                surfaceVariant = Color(0xFFE7ECF5),
                onSurfaceVariant = theme.textSecondary,
                surfaceContainerLowest = Color(0xFFFFFFFF),
                surfaceContainerLow = Color(0xFFEEF2F8),
                surfaceContainer = Color(0xFFFFFFFF),
                surfaceContainerHigh = Color(0xFFE6ECF6),
                surfaceContainerHighest = Color(0xFFDCE4F0),
                outline = Color(0xFFBAC5D8),
                outlineVariant = Color(0xFFD9E1EE),
            )
        } else {
            val canvas = theme.bgTop
            val card = theme.cardBg
            val well = when (theme) {
                GlassTheme.MidnightOled -> Color(0xFF0A0C12)
                GlassTheme.NordFrost -> Color(0xFF212936)
                GlassTheme.SunsetGlass -> Color(0xFF1D111C)
                else -> Color(0xFF121620)
            }
            val high = when (theme) {
                GlassTheme.MidnightOled -> Color(0xFF1A1E2B)
                GlassTheme.NordFrost -> Color(0xFF343E4F)
                GlassTheme.SunsetGlass -> Color(0xFF321E2F)
                else -> Color(0xFF232A3A)
            }
            darkColorScheme(
                primary = theme.accent,
                onPrimary = Color(0xFF081226),
                primaryContainer = theme.accent.copy(alpha = 0.22f),
                onPrimaryContainer = Color(0xFFDCE7FF),
                secondary = theme.secondary,
                onSecondary = Color(0xFF260A16),
                secondaryContainer = theme.accent.copy(alpha = 0.22f),
                onSecondaryContainer = Color(0xFFDCE7FF),
                background = canvas,
                onBackground = theme.textPrimary,
                surface = canvas,
                onSurface = theme.textPrimary,
                surfaceVariant = high,
                onSurfaceVariant = theme.textSecondary,
                surfaceContainerLowest = well,
                surfaceContainerLow = well,
                surfaceContainer = card,
                surfaceContainerHigh = high,
                surfaceContainerHighest = high.copy(alpha = 1f),
                outline = theme.textSecondary.copy(alpha = 0.35f),
                outlineVariant = theme.textSecondary.copy(alpha = 0.14f),
            )
        }
    }
}

val OStatTypography = Typography(
    displaySmall = TextStyle(
        fontSize = 36.sp,
        lineHeight = 44.sp,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = (-0.5).sp,
        fontFeatureSettings = "tnum",
    ),
    headlineMedium = TextStyle(
        fontSize = 28.sp,
        lineHeight = 36.sp,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = (-0.25).sp,
    ),
    headlineSmall = TextStyle(
        fontSize = 22.sp,
        lineHeight = 28.sp,
        fontWeight = FontWeight.SemiBold,
    ),
    titleMedium = TextStyle(
        fontSize = 17.sp,
        lineHeight = 24.sp,
        fontWeight = FontWeight.SemiBold,
    ),
    titleSmall = TextStyle(
        fontSize = 14.5.sp,
        lineHeight = 20.sp,
        fontWeight = FontWeight.SemiBold,
    ),
    bodyLarge = TextStyle(
        fontSize = 15.5.sp,
        lineHeight = 22.sp,
        fontWeight = FontWeight.Normal,
    ),
    bodyMedium = TextStyle(
        fontSize = 14.sp,
        lineHeight = 20.sp,
        fontWeight = FontWeight.Normal,
    ),
    labelLarge = TextStyle(
        fontSize = 14.sp,
        lineHeight = 20.sp,
        fontWeight = FontWeight.SemiBold,
    ),
    labelMedium = TextStyle(
        fontSize = 12.5.sp,
        lineHeight = 16.sp,
        fontWeight = FontWeight.Medium,
    ),
)

// Calm semantic accent tokens (75–82% saturation, easy on the eyes in Dark & Light)
object OStatPalette {
    @Composable
    fun positive(): Color = if (MaterialTheme.colorScheme.surface.luminanceCompat() > 0.5f) Color(0xFF1E8E64) else Color(0xFF5AD4A6)

    @Composable
    fun warning(): Color = if (MaterialTheme.colorScheme.surface.luminanceCompat() > 0.5f) Color(0xFFB8760A) else Color(0xFFEAB85E)

    @Composable
    fun critical(): Color = if (MaterialTheme.colorScheme.surface.luminanceCompat() > 0.5f) Color(0xFFC73652) else Color(0xFFE86F88)

    @Composable
    fun info(): Color = if (MaterialTheme.colorScheme.surface.luminanceCompat() > 0.5f) Color(0xFF1D74A8) else Color(0xFF6BBCE8)

    @Composable
    fun chipBg(): Color = MaterialTheme.colorScheme.surfaceContainerHigh

    @Composable
    fun wellBg(): Color = MaterialTheme.colorScheme.surfaceContainerLow
}

private fun Color.luminanceCompat(): Float = 0.2126f * red + 0.7152f * green + 0.0722f * blue

// ---------------------------------------------------------------------------
// Spacing & Sizing Tokens Driven by WindowClass
// ---------------------------------------------------------------------------

data class UiTokens(
    val windowClass: WindowClass,
    val isTablet: Boolean,
    val isExpanded: Boolean,
    val outerPadH: Dp,
    val outerPadV: Dp,
    val cardRadius: Dp,
    val cardPad: Dp,
    val cardGap: Dp,
    val sectionGap: Dp,
    val headerSp: TextUnit,
    val trailingSp: TextUnit,
    val bodySp: TextUnit,
    val valueSp: TextUnit,
    val captionSp: TextUnit,
    val buttonSp: TextUnit,
    val kpiHeroSp: TextUnit,
    val ringMd: Int,
    val ringLg: Int,
    val ringSpeed: Int,
    val chartHeight: Dp,
    val pillPadH: Dp,
    val pillPadV: Dp,
)

@Composable
fun rememberUiTokens(): UiTokens {
    val wc = LocalWindowClass.current
    return remember(wc) {
        when (wc) {
            WindowClass.Expanded -> UiTokens(
                windowClass = wc,
                isTablet = true,
                isExpanded = true,
                outerPadH = 28.dp,
                outerPadV = 20.dp,
                cardRadius = 24.dp,
                cardPad = 24.dp,
                cardGap = 16.dp,
                sectionGap = 20.dp,
                headerSp = 17.sp,
                trailingSp = 14.sp,
                bodySp = 15.sp,
                valueSp = 15.sp,
                captionSp = 13.sp,
                buttonSp = 14.sp,
                kpiHeroSp = 38.sp,
                ringMd = 104,
                ringLg = 132,
                ringSpeed = 144,
                chartHeight = 164.dp,
                pillPadH = 18.dp,
                pillPadV = 12.dp,
            )
            WindowClass.Medium -> UiTokens(
                windowClass = wc,
                isTablet = true,
                isExpanded = false,
                outerPadH = 24.dp,
                outerPadV = 18.dp,
                cardRadius = 22.dp,
                cardPad = 22.dp,
                cardGap = 14.dp,
                sectionGap = 18.dp,
                headerSp = 16.5.sp,
                trailingSp = 13.5.sp,
                bodySp = 15.sp,
                valueSp = 15.sp,
                captionSp = 13.sp,
                buttonSp = 14.sp,
                kpiHeroSp = 34.sp,
                ringMd = 96,
                ringLg = 124,
                ringSpeed = 134,
                chartHeight = 148.dp,
                pillPadH = 16.dp,
                pillPadV = 12.dp,
            )
            WindowClass.Compact -> UiTokens(
                windowClass = wc,
                isTablet = false,
                isExpanded = false,
                outerPadH = 16.dp,
                outerPadV = 14.dp,
                cardRadius = 20.dp,
                cardPad = 18.dp,
                cardGap = 12.dp,
                sectionGap = 16.dp,
                headerSp = 15.5.sp,
                trailingSp = 13.sp,
                bodySp = 14.sp,
                valueSp = 14.sp,
                captionSp = 12.sp,
                buttonSp = 13.5.sp,
                kpiHeroSp = 30.sp,
                ringMd = 82,
                ringLg = 104,
                ringSpeed = 118,
                chartHeight = 110.dp,
                pillPadH = 14.dp,
                pillPadV = 10.dp,
            )
        }
    }
}

// ---------------------------------------------------------------------------
// Calm Borderless Material 3 Surface Card, Layout & Native Controls
// ---------------------------------------------------------------------------

/**
 * Calm, borderless Material 3 tonal surface container (zero wireframe border soup).
 * Accepts the existing GlassCardBox signature for seamless reuse across all modules.
 */
@Composable
fun GlassCardBox(
    title: String,
    trailing: String,
    theme: GlassTheme,
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit
) {
    val ui = rememberUiTokens()
    val cs = MaterialTheme.colorScheme
    val shape = RoundedCornerShape(ui.cardRadius)
    val prettyTitle = remember(title) { formatCalmCardTitle(title) }

    val cardContent: @Composable () -> Unit = {
        Column(
            modifier = Modifier.fillMaxWidth().padding(ui.cardPad),
            verticalArrangement = Arrangement.spacedBy(ui.cardGap)
        ) {
            Row(
                Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Text(
                    text = prettyTitle,
                    color = cs.onSurface,
                    style = MaterialTheme.typography.titleMedium.copy(fontSize = ui.headerSp),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f)
                )
                if (trailing.isNotBlank()) {
                    Text(
                        text = trailing,
                        color = cs.onSurfaceVariant,
                        style = MaterialTheme.typography.bodyMedium.copy(
                            fontSize = ui.trailingSp,
                            fontFamily = FontFamily.Monospace,
                            fontWeight = FontWeight.Medium,
                            fontFeatureSettings = "tnum"
                        ),
                        maxLines = 1,
                        softWrap = false,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }
            content()
        }
    }

    if (onClick != null) {
        Surface(
            onClick = onClick,
            modifier = modifier.fillMaxWidth().semantics(mergeDescendants = false) {},
            shape = shape,
            color = cs.surfaceContainer,
            tonalElevation = 1.dp,
            content = cardContent
        )
    } else {
        Surface(
            modifier = modifier.fillMaxWidth(),
            shape = shape,
            color = cs.surfaceContainer,
            tonalElevation = 1.dp,
            content = cardContent
        )
    }
}

private fun formatCalmCardTitle(raw: String): String {
    // Convert legacy ALL-CAPS shouted titles into calm, readable Title Case while preserving acronyms
    val letters = raw.filter { it.isLetter() }
    if (letters.isEmpty() || letters.any { it.isLowerCase() }) return raw
    val acronyms = setOf(
        "CPU", "GPU", "RAM", "SSD", "LAN", "IP", "GPS", "DNS", "MAC", "VPN",
        "TCP", "UDP", "ZRAM", "IPERF3", "IOPS", "SOC", "UFS", "API", "WI-FI", "SIM", "PRO", "USE"
    )
    return raw.split(" ").joinToString(" ") { word ->
        val clean = word.trim(',', '.', '·', '(', ')', ':')
        when {
            word == "·" || word == "&" || word == "/" || word == "-" -> word
            clean in acronyms -> word
            word.startsWith("WI-FI") -> "Wi-Fi" + word.removePrefix("WI-FI")
            else -> word.lowercase().replaceFirstChar { it.uppercase() }
        }
    }
}

@Composable
fun BentoRow(
    modifier: Modifier = Modifier,
    gapDp: Int? = null,
    leftWeight: Float = 1f,
    rightWeight: Float = 1f,
    equalHeight: Boolean = false,
    left: @Composable ColumnScope.() -> Unit,
    right: @Composable ColumnScope.() -> Unit,
) {
    val ui = rememberUiTokens()
    val gap = (gapDp ?: ui.sectionGap.value.toInt()).dp
    // Only split into 2 columns on Expanded (>= 840 dp) so portrait tablets (Medium 600–839 dp) never squeeze!
    if (ui.isExpanded) {
        val rowMod = if (equalHeight) modifier.fillMaxWidth().height(IntrinsicSize.Min) else modifier.fillMaxWidth()
        Row(
            modifier = rowMod,
            horizontalArrangement = Arrangement.spacedBy(gap),
            verticalAlignment = Alignment.Top
        ) {
            Column(
                modifier = Modifier.weight(leftWeight).then(if (equalHeight) Modifier.fillMaxHeight() else Modifier),
                verticalArrangement = Arrangement.spacedBy(gap),
                content = left
            )
            Column(
                modifier = Modifier.weight(rightWeight).then(if (equalHeight) Modifier.fillMaxHeight() else Modifier),
                verticalArrangement = Arrangement.spacedBy(gap),
                content = right
            )
        }
    } else {
        Column(
            modifier = modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(gap)
        ) {
            left()
            right()
        }
    }
}

/**
 * Native Material 3 SingleChoiceSegmentedButtonRow for 2–4 sub-sections,
 * or 48dp accessible FilterChips row for 5+ sub-sections (zero custom Box buttons).
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun OStatSegmentedBar(
    items: List<Pair<Int, String>>,
    selectedId: Int,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
    icons: Map<Int, ImageVector> = emptyMap(),
) {
    val ui = rememberUiTokens()
    if (items.size <= 4 && ui.windowClass != WindowClass.Compact) {
        SingleChoiceSegmentedButtonRow(
            modifier = modifier.fillMaxWidth().heightIn(min = 48.dp)
        ) {
            items.forEachIndexed { index, (id, label) ->
                val isSelected = selectedId == id
                SegmentedButton(
                    selected = isSelected,
                    onClick = { onSelect(id) },
                    shape = SegmentedButtonDefaults.itemShape(index = index, count = items.size),
                    modifier = Modifier.heightIn(min = 48.dp),
                    icon = {
                        icons[id]?.let { vec ->
                            Icon(vec, contentDescription = null, modifier = Modifier.size(18.dp))
                        }
                    },
                    label = {
                        Text(
                            label,
                            style = MaterialTheme.typography.labelLarge,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                )
            }
        }
    } else {
        Row(
            modifier = modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            items.forEach { (id, label) ->
                val isSelected = selectedId == id
                FilterChip(
                    selected = isSelected,
                    onClick = { onSelect(id) },
                    modifier = Modifier.heightIn(min = 48.dp),
                    leadingIcon = icons[id]?.let { vec ->
                        { Icon(vec, contentDescription = null, modifier = Modifier.size(18.dp)) }
                    },
                    label = {
                        Text(
                            label,
                            style = MaterialTheme.typography.labelLarge,
                            maxLines = 1,
                            softWrap = false
                        )
                    }
                )
            }
        }
    }
}

/**
 * Accessible 48dp Material 3 Pill Chip with TalkBack role & selected state.
 */
@Composable
fun OStatPillChip(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    accentColor: Color = MaterialTheme.colorScheme.primary,
) {
    val cs = MaterialTheme.colorScheme
    Surface(
        onClick = onClick,
        modifier = modifier
            .heightIn(min = 48.dp)
            .semantics {
                this.role = Role.Tab
                this.selected = selected
            },
        shape = RoundedCornerShape(99.dp),
        color = if (selected) accentColor.copy(alpha = 0.22f) else cs.surfaceContainerHigh,
        border = if (selected) BorderStroke(1.dp, accentColor.copy(alpha = 0.55f)) else null
    ) {
        Box(
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
            contentAlignment = Alignment.Center
        ) {
            Text(
                text = label,
                color = if (selected) accentColor else cs.onSurface,
                style = MaterialTheme.typography.labelLarge,
                maxLines = 1,
                softWrap = false
            )
        }
    }
}

/**
 * Accessible 48dp Primary Action Button with clean Material 3 shape and contrast.
 */
@Composable
fun OStatActionButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    containerColor: Color = MaterialTheme.colorScheme.primary,
    contentColor: Color = MaterialTheme.colorScheme.onPrimary,
    enabled: Boolean = true,
) {
    Button(
        onClick = onClick,
        enabled = enabled,
        modifier = modifier.heightIn(min = 48.dp),
        shape = RoundedCornerShape(99.dp),
        colors = ButtonDefaults.buttonColors(
            containerColor = containerColor,
            contentColor = contentColor
        ),
        contentPadding = PaddingValues(horizontal = 20.dp, vertical = 12.dp)
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelLarge,
            maxLines = 1,
            softWrap = false
        )
    }
}

/**
 * Calm, spacious key-value row using Material 3 color roles & tabular numerals.
 */
@Composable
fun InfoRow(k: String, v: String, theme: GlassTheme) {
    val cs = MaterialTheme.colorScheme
    Row(
        Modifier.fillMaxWidth().padding(vertical = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(16.dp),
        verticalAlignment = Alignment.Top
    ) {
        Text(
            text = k,
            color = cs.onSurfaceVariant,
            style = MaterialTheme.typography.bodyMedium,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(0.46f)
        )
        Text(
            text = v,
            color = cs.onSurface,
            style = MaterialTheme.typography.bodyMedium.copy(
                fontWeight = FontWeight.SemiBold,
                fontFamily = FontFamily.Monospace,
                fontFeatureSettings = "tnum"
            ),
            textAlign = TextAlign.End,
            modifier = Modifier.weight(0.54f)
        )
    }
}
