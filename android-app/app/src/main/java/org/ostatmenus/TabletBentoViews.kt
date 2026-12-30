package org.ostatmenus

import android.os.Build
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.text.SimpleDateFormat
import java.util.*
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt

// ---------------------------------------------------------------------------
// Responsive Tablet / Phone Design Tokens
// ---------------------------------------------------------------------------

val LocalIsTablet = staticCompositionLocalOf { false }

data class UiTokens(
    val isTablet: Boolean,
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
    val isTablet = LocalIsTablet.current
    return remember(isTablet) {
        if (isTablet) {
            UiTokens(
                isTablet = true,
                cardRadius = 22.dp,
                cardPad = 18.dp,
                cardGap = 12.dp,
                sectionGap = 14.dp,
                headerSp = 13.sp,
                trailingSp = 13.5.sp,
                bodySp = 14.5.sp,
                valueSp = 14.5.sp,
                captionSp = 12.5.sp,
                buttonSp = 13.5.sp,
                kpiHeroSp = 36.sp,
                ringMd = 100,
                ringLg = 134,
                ringSpeed = 148,
                chartHeight = 140.dp,
                pillPadH = 16.dp,
                pillPadV = 9.dp,
            )
        } else {
            UiTokens(
                isTablet = false,
                cardRadius = 18.dp,
                cardPad = 14.dp,
                cardGap = 10.dp,
                sectionGap = 12.dp,
                headerSp = 11.5.sp,
                trailingSp = 12.sp,
                bodySp = 12.sp,
                valueSp = 12.sp,
                captionSp = 10.5.sp,
                buttonSp = 12.sp,
                kpiHeroSp = 28.sp,
                ringMd = 74,
                ringLg = 92,
                ringSpeed = 116,
                chartHeight = 82.dp,
                pillPadH = 12.dp,
                pillPadV = 7.dp,
            )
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
    if (ui.isTablet) {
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

fun NavTab.icon(): ImageVector = when (this) {
    NavTab.Overview -> Icons.Rounded.Dashboard
    NavTab.Cpu -> Icons.Rounded.Memory
    NavTab.Memory -> Icons.Rounded.DeveloperBoard
    NavTab.Storage -> Icons.Rounded.Storage
    NavTab.Network -> Icons.Rounded.Wifi
    NavTab.Thermal -> Icons.Rounded.Thermostat
    NavTab.Power -> Icons.Rounded.BatteryChargingFull
    NavTab.Weather -> Icons.Rounded.WbSunny
    NavTab.Astronomy -> Icons.Rounded.NightsStay
    NavTab.Settings -> Icons.Rounded.Settings
}

fun weatherIconVector(code: Int, isDay: Boolean = true): ImageVector = when (code) {
    0 -> if (isDay) Icons.Rounded.WbSunny else Icons.Rounded.NightsStay
    1, 2 -> Icons.Rounded.WbCloudy
    3 -> Icons.Rounded.Cloud
    in 45..48 -> Icons.Rounded.CloudQueue
    in 51..67, in 80..82 -> Icons.Rounded.WaterDrop
    in 71..77, in 85..86 -> Icons.Rounded.AcUnit
    in 95..99 -> Icons.Rounded.Thunderstorm
    else -> Icons.Rounded.WbCloudy
}

fun weatherTintColor(code: Int, isDay: Boolean = true): Color = when (code) {
    0 -> if (isDay) Color(0xFFFFC954) else Color(0xFFFAE69E)
    1, 2 -> Color(0xFF8CC4FF)
    3, in 45..48 -> Color(0xFF9FB2CC)
    in 51..67, in 80..82 -> Color(0xFF47B8FF)
    in 71..77, in 85..86 -> Color(0xFFD6EEFF)
    in 95..99 -> Color(0xFFFF9B54)
    else -> Color(0xFF8CC4FF)
}

fun weatherCodeToLabel(code: Int): String = when (code) {
    0 -> "Clear Sky"
    1 -> "Mainly Clear"
    2 -> "Partly Cloudy"
    3 -> "Overcast"
    in 45..48 -> "Foggy"
    in 51..57 -> "Drizzle"
    in 61..67 -> "Rain"
    in 71..77 -> "Snow"
    in 80..82 -> "Showers"
    in 85..86 -> "Snow Showers"
    in 95..99 -> "Thunderstorm"
    else -> "Cloudy"
}

// ---------------------------------------------------------------------------
// 1. Overview — Full-Viewport 3-Row Bento Dashboard (Pixel Tablet & Phone)
// ---------------------------------------------------------------------------

@Composable
fun OverviewBentoDashboard(
    t: MobileTelemetry,
    w: WeatherState,
    theme: GlassTheme,
    fahrenheit: Boolean,
    timeframe: String,
    onTimeframe: (String) -> Unit,
    onNavigate: (NavTab) -> Unit,
) {
    val ui = rememberUiTokens()
    val scroll = rememberScrollState()
    val healthCol = when {
        t.healthScore >= 80 -> Color(0xFF47D6A3)
        t.healthScore >= 58 -> Color(0xFFFACA48)
        else -> Color(0xFFF55770)
    }
    val thermCol = when (t.thermalStatus) {
        "Nominal" -> Color(0xFF47D6A3)
        "Light" -> Color(0xFF4DD1E6)
        "Moderate" -> Color(0xFFFACA48)
        else -> Color(0xFFF55770)
    }
    val batCol = if (t.batteryPct < 20) Color(0xFFF55770) else Color(0xFF47D6A3)
    val availMem = max(0L, t.memTotalBytes - t.memUsedBytes)

    if (ui.isTablet) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(scroll)
                .padding(horizontal = 14.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            // ROW 1: 3 Equal-Height Hero Bento Cards (Health | Thermal & Power | Weather & Sky)
            Row(
                modifier = Modifier.fillMaxWidth().height(IntrinsicSize.Min),
                horizontalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                // Hero 1: System Health
                GlassCardBox(
                    title = "SYSTEM HEALTH",
                    trailing = t.healthGrade,
                    theme = theme,
                    modifier = Modifier.weight(1f).fillMaxHeight(),
                    onClick = { onNavigate(NavTab.Cpu) }
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(16.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        RingGaugeBox(t.healthScore / 100.0, "HEALTH", "${t.healthScore}", healthCol, theme, 92)
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                            Text(
                                t.bottleneck,
                                color = theme.textPrimary,
                                fontSize = 18.sp,
                                fontWeight = FontWeight.Bold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            Text(
                                t.insights.firstOrNull()?.title ?: "All Subsystems Balanced",
                                color = theme.textSecondary,
                                fontSize = 13.sp,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis
                            )
                            Text(
                                "10-Step Triage & Bench →",
                                color = theme.accent,
                                fontSize = 12.5.sp,
                                fontWeight = FontWeight.SemiBold,
                                maxLines = 1
                            )
                        }
                    }
                }

                // Hero 2: Thermal & Battery
                GlassCardBox(
                    title = "THERMAL & POWER",
                    trailing = t.thermalStatus,
                    theme = theme,
                    modifier = Modifier.weight(1f).fillMaxHeight(),
                    onClick = { onNavigate(NavTab.Thermal) }
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(16.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        RingGaugeBox(
                            t.batteryPct / 100.0,
                            if (t.batteryCharging) "CHG" else "BAT",
                            "${t.batteryPct.toInt()}%",
                            batCol,
                            theme,
                            92
                        )
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                            Text(
                                t.thermalStatus,
                                color = thermCol,
                                fontSize = 18.sp,
                                fontWeight = FontWeight.Bold,
                                maxLines = 1
                            )
                            Text(
                                "${fmtTempPublic(t.batteryTempC, fahrenheit)} · ${t.batteryHealthLabel}",
                                color = theme.textPrimary,
                                fontSize = 13.5.sp,
                                fontFamily = FontFamily.Monospace,
                                maxLines = 1
                            )
                            Text(
                                "Up ${fmtUptimePublic(t.uptimeSecs)} · ${if (t.batteryCharging) "AC" else "Battery"}",
                                color = theme.textSecondary,
                                fontSize = 12.5.sp,
                                fontFamily = FontFamily.Monospace,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    }
                }

                // Hero 3: Weather & Sky
                GlassCardBox(
                    title = if (w.available) w.city.uppercase() else "WEATHER & SKY",
                    trailing = t.moonName,
                    theme = theme,
                    modifier = Modifier.weight(1f).fillMaxHeight(),
                    onClick = { onNavigate(NavTab.Weather) }
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(14.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Box(
                            modifier = Modifier
                                .size(64.dp)
                                .clip(CircleShape)
                                .background(weatherTintColor(w.weatherCode, w.isDay).copy(alpha = 0.16f)),
                            contentAlignment = Alignment.Center
                        ) {
                            Icon(
                                imageVector = weatherIconVector(w.weatherCode, w.isDay),
                                contentDescription = w.condition,
                                tint = weatherTintColor(w.weatherCode, w.isDay),
                                modifier = Modifier.size(36.dp)
                            )
                        }
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Row(
                                verticalAlignment = Alignment.Bottom,
                                horizontalArrangement = Arrangement.spacedBy(8.dp)
                            ) {
                                Text(
                                    if (w.available) fmtTempPublic(w.tempC, fahrenheit) else "--°",
                                    color = theme.textPrimary,
                                    fontSize = 30.sp,
                                    fontWeight = FontWeight.Bold,
                                    fontFamily = FontFamily.Monospace,
                                    maxLines = 1
                                )
                                Text(
                                    SimpleDateFormat("HH:mm", Locale.getDefault()).format(Date()),
                                    color = theme.accent,
                                    fontSize = 15.sp,
                                    fontWeight = FontWeight.Bold,
                                    fontFamily = FontFamily.Monospace,
                                    modifier = Modifier.padding(bottom = 4.dp)
                                )
                            }
                            Text(
                                if (w.available) "${w.condition} · H ${fmtTempPublic(w.highC, fahrenheit)} / L ${fmtTempPublic(w.lowC, fahrenheit)}"
                                else "Syncing local forecast…",
                                color = theme.textSecondary,
                                fontSize = 13.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            Text(
                                "☀ ${w.sunrise.ifBlank { t.sunrise }} · ☾ ${w.sunset.ifBlank { t.sunset }}",
                                color = theme.textSecondary,
                                fontSize = 12.sp,
                                fontFamily = FontFamily.Monospace,
                                maxLines = 1
                            )
                        }
                    }
                }
            }

            // ROW 2: Wide Live Charts (CPU & Cores | Network Traffic)
            Row(
                modifier = Modifier.fillMaxWidth().height(IntrinsicSize.Min),
                horizontalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                Box(Modifier.weight(1f).fillMaxHeight()) {
                    CpuGlassCard(t, theme, timeframe, onTimeframe, modifier = Modifier.fillMaxHeight()) {
                        onNavigate(NavTab.Cpu)
                    }
                }
                Box(Modifier.weight(1f).fillMaxHeight()) {
                    NetworkGlassCard(t, theme, modifier = Modifier.fillMaxHeight()) {
                        onNavigate(NavTab.Network)
                    }
                }
            }

            // ROW 3: Memory | Storage (50/50 balanced Bento with composition bar & quick links)
            Row(
                modifier = Modifier.fillMaxWidth().height(IntrinsicSize.Min),
                horizontalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                GlassCardBox(
                    title = "MEMORY",
                    trailing = "${fmtBytesPublic(t.memUsedBytes)} / ${fmtBytesPublic(t.memTotalBytes)}",
                    theme = theme,
                    modifier = Modifier.weight(1f).fillMaxHeight(),
                    onClick = { onNavigate(NavTab.Memory) }
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(18.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        val memCol = when (t.memPressureLevel) {
                            "Critical" -> Color(0xFFF55770)
                            "Warning" -> Color(0xFFFAAD42)
                            else -> theme.accent
                        }
                        RingGaugeBox(t.memPct / 100.0, t.memPressureLevel, "${t.memPct.toInt()}%", memCol, theme, 96)
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                    LegendMetric("App", fmtBytesPublic(t.memAppBytes), theme.accent, theme)
                                    LegendMetric("Cache", fmtBytesPublic(t.memCachedBytes), Color(0xFF47D6A3), theme)
                                }
                                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                    LegendMetric("Kernel", fmtBytesPublic(t.memWiredBytes), theme.secondary, theme)
                                    LegendMetric("Avail", fmtBytesPublic(availMem), theme.textSecondary, theme)
                                }
                            }
                            // Compact segmented bar
                            val totD = max(1L, t.memTotalBytes).toDouble()
                            val segs = listOf(
                                t.memAppBytes to theme.accent,
                                t.memWiredBytes to theme.secondary,
                                t.memCachedBytes to Color(0xFF47D6A3),
                                t.memCompressedBytes to Color(0xFFFAAD42),
                            ).filter { it.first > 0L }
                            val segDen = max(totD, segs.sumOf { it.first }.toDouble())
                            Canvas(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(10.dp)
                                    .clip(RoundedCornerShape(5.dp))
                                    .background(Color.White.copy(alpha = if (theme.isLight) 0.30f else 0.10f))
                            ) {
                                var x = 1f
                                val usable = max(10f, size.width - 2f)
                                segs.forEach { (b, c) ->
                                    val bw = max(4f, (b / segDen).toFloat() * usable - 2f)
                                    if (x + bw <= size.width) {
                                        drawRoundRect(c, Offset(x, 1f), Size(bw, size.height - 2f), CornerRadius(4f, 4f))
                                        x += bw + 2f
                                    }
                                }
                            }
                        }
                    }
                }

                GlassCardBox(
                    title = "STORAGE",
                    trailing = "${t.storagePct.toInt()}% Used · UFS/F2FS",
                    theme = theme,
                    modifier = Modifier.weight(1f).fillMaxHeight(),
                    onClick = { onNavigate(NavTab.Storage) }
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(18.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        RingGaugeBox(t.storagePct / 100.0, "USED", "${t.storagePct.toInt()}%", Color(0xFF47D6A3), theme, 96)
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text(
                                "${fmtBytesPublic(t.storageFreeBytes)} Free",
                                color = theme.textPrimary,
                                fontSize = 22.sp,
                                fontWeight = FontWeight.Bold,
                                fontFamily = FontFamily.Monospace,
                                maxLines = 1
                            )
                            Text(
                                "${fmtBytesPublic(t.storageUsedBytes)} used of ${fmtBytesPublic(t.storageTotalBytes)}",
                                color = theme.textSecondary,
                                fontSize = 13.5.sp,
                                fontFamily = FontFamily.Monospace,
                                maxLines = 1
                            )
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(10.dp)
                                    .clip(RoundedCornerShape(5.dp))
                                    .background(Color.White.copy(alpha = if (theme.isLight) 0.30f else 0.10f))
                            ) {
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth((t.storagePct / 100.0).toFloat().coerceIn(0.03f, 1f))
                                        .fillMaxHeight()
                                        .clip(RoundedCornerShape(5.dp))
                                        .background(Brush.horizontalGradient(listOf(Color(0xFF47D6A3), theme.accent)))
                                )
                            }
                            Text(
                                "Space Map · File Locks · Disk Speed Test →",
                                color = Color(0xFF47D6A3),
                                fontSize = 12.5.sp,
                                fontWeight = FontWeight.SemiBold,
                                maxLines = 1
                            )
                        }
                    }
                }
            }
        }
    } else {
        // Phone single-column scrollable Bento stack
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(scroll)
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            InsightsGlassCard(t, theme)
            CpuGlassCard(t, theme, timeframe, onTimeframe) { onNavigate(NavTab.Cpu) }
            MemoryGlassCard(t, theme) { onNavigate(NavTab.Memory) }
            StorageGlassCard(t, theme) { onNavigate(NavTab.Storage) }
            NetworkGlassCard(t, theme) { onNavigate(NavTab.Network) }
            ThermalPowerGlassCard(t, theme, fahrenheit) { onNavigate(NavTab.Power) }
            WeatherAstroGlassCard(t, w, theme, fahrenheit) { onNavigate(NavTab.Weather) }
            FirstFiveMinutesTriageCard(theme)
        }
    }
}

@Composable
private fun LegendMetric(label: String, value: String, dot: Color, theme: GlassTheme) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Box(Modifier.size(8.dp).clip(CircleShape).background(dot))
        Text(label, color = theme.textSecondary, fontSize = 13.sp, maxLines = 1, modifier = Modifier.weight(1f))
        Text(value, color = theme.textPrimary, fontSize = 13.sp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace, maxLines = 1, softWrap = false)
    }
}

// ---------------------------------------------------------------------------
// 2. CPU & GPU — Segmented Bento Command Center (Overview | Activity | Triage | Bench)
// ---------------------------------------------------------------------------

@Composable
fun CpuBentoSection(
    t: MobileTelemetry,
    theme: GlassTheme,
    timeframe: String,
    onTimeframe: (String) -> Unit,
    initialSubTab: Int = 0,
) {
    val ui = rememberUiTokens()
    var subTab by remember(initialSubTab) { mutableIntStateOf(initialSubTab.coerceIn(0, 3)) }
    val tabs = listOf(
        Triple(0, "Overview", Icons.Rounded.Speed),
        Triple(1, "Activity", Icons.Rounded.ViewList),
        Triple(2, "Triage", Icons.Rounded.HealthAndSafety),
        Triple(3, "Bench", Icons.Rounded.Bolt),
    )

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(if (ui.isTablet) 14.dp else 14.dp),
        verticalArrangement = Arrangement.spacedBy(ui.sectionGap)
    ) {
        // Sub-tab segmented pill bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .then(if (!ui.isTablet) Modifier.horizontalScroll(rememberScrollState()) else Modifier),
            horizontalArrangement = Arrangement.spacedBy(if (ui.isTablet) 10.dp else 6.dp)
        ) {
            tabs.forEach { (idx, label, icon) ->
                val active = subTab == idx
                Row(
                    modifier = Modifier
                        .then(if (ui.isTablet) Modifier.weight(1f) else Modifier)
                        .clip(RoundedCornerShape(99.dp))
                        .background(
                            if (active) theme.accent
                            else if (theme.isLight) Color.Black.copy(alpha = 0.07f) else Color.White.copy(alpha = 0.09f)
                        )
                        .border(1.dp, if (active) theme.accent else theme.border.copy(alpha = 0.4f), RoundedCornerShape(99.dp))
                        .clickable { subTab = idx }
                        .padding(horizontal = ui.pillPadH, vertical = ui.pillPadV),
                    horizontalArrangement = Arrangement.Center,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Icon(
                        imageVector = icon,
                        contentDescription = label,
                        tint = if (active) Color.White else theme.textSecondary,
                        modifier = Modifier.size(if (ui.isTablet) 18.dp else 15.dp)
                    )
                    Spacer(Modifier.width(6.dp))
                    Text(
                        label,
                        color = if (active) Color.White else theme.textPrimary,
                        fontSize = ui.buttonSp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        softWrap = false
                    )
                }
            }
        }

        when (subTab) {
            0 -> {
                BentoRow(
                    leftWeight = 1.05f,
                    rightWeight = 0.95f,
                    left = {
                        CpuGlassCard(t, theme, timeframe, onTimeframe)
                        GlassCardBox("COMPUTE & SYSTEM", "${t.cpuCores} Logical Cores", theme) {
                            InfoRow("Hardware Model", "${Build.MANUFACTURER} ${Build.MODEL}", theme)
                            InfoRow("CPU Architecture", Build.SUPPORTED_ABIS.firstOrNull() ?: "arm64-v8a", theme)
                            t.cpuFreqMhz?.let { mhz ->
                                InfoRow("Current Clock", String.format(Locale.US, "%.2f GHz", mhz / 1000.0), theme)
                            }
                            InfoRow("Primary Bottleneck", t.bottleneck, theme)
                            InfoRow("System Health", "${t.healthScore}/100 (${t.healthGrade})", theme)
                            InfoRow("Session Uptime", fmtUptimePublic(t.uptimeSecs), theme)
                        }
                    },
                    right = {
                        PerCoreGlassCard(t, theme)
                        GlassCardBox(
                            "TOP PROCESSES",
                            "${t.totalProcesses} procs · ${t.totalThreads} thr",
                            theme,
                            onClick = { subTab = 1 }
                        ) {
                            val top = t.processes.sortedByDescending { it.cpuPct }.take(5)
                            if (top.isEmpty()) {
                                Text(
                                    "Tap to open full Activity Monitor table.",
                                    color = theme.textSecondary,
                                    fontSize = ui.bodySp
                                )
                            } else {
                                top.forEach { p ->
                                    InfoRow(
                                        "${p.name} (PID ${p.pid})",
                                        "${"%.1f".format(p.cpuPct)}% · ${if (p.memoryBytes > 0L) fmtBytesPublic(p.memoryBytes) else "—"}",
                                        theme
                                    )
                                }
                            }
                            Text(
                                "Open Full Activity Monitor →",
                                color = theme.accent,
                                fontSize = ui.captionSp,
                                fontWeight = FontWeight.SemiBold
                            )
                        }
                    }
                )
            }
            1 -> ActivityMonitorGlassCard(t, theme)
            2 -> FirstFiveMinutesTriageCard(theme)
            else -> SystemBenchmarkGlassCard(theme)
        }
    }
}

// ---------------------------------------------------------------------------
// 3. Dedicated Thermal Envelope Bento Screen (No longer shares a tiny card!)
// ---------------------------------------------------------------------------

@Composable
fun ThermalBentoSection(
    t: MobileTelemetry,
    theme: GlassTheme,
    fahrenheit: Boolean,
) {
    val ui = rememberUiTokens()
    val thermCol = when (t.thermalStatus) {
        "Nominal" -> Color(0xFF47D6A3)
        "Light" -> Color(0xFF4DD1E6)
        "Moderate" -> Color(0xFFFACA48)
        "Severe" -> Color(0xFFFF8C42)
        else -> Color(0xFFF55770)
    }
    val headroomNote = when (t.thermalStatus) {
        "Nominal" -> "Full sustained boost headroom — zero thermal throttling."
        "Light" -> "Mild thermal rise — background workloads lightly paced."
        "Moderate" -> "Sustained load active — clocks gently moderated."
        "Severe" -> "High device temperature — heavy throttling engaged."
        else -> "Critical thermal envelope — cool device immediately."
    }
    val stages = listOf("Nominal", "Light", "Moderate", "Severe", "Critical")
    val activeIdx = stages.indexOf(t.thermalStatus).coerceAtLeast(0)

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(ui.sectionGap)
    ) {
        BentoRow(
            leftWeight = 1.05f,
            rightWeight = 0.95f,
            left = {
                GlassCardBox("THERMAL ENVELOPE", t.thermalStatus.uppercase(), theme) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(if (ui.isTablet) 24.dp else 16.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        RingGaugeBox(
                            frac = t.thermalFrac.coerceIn(0.08, 1.0),
                            label = "THERMAL",
                            value = "${(t.thermalFrac * 100).toInt()}%",
                            tint = thermCol,
                            theme = theme,
                            sizeDp = ui.ringLg
                        )
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            Text(
                                t.thermalStatus,
                                color = thermCol,
                                fontSize = if (ui.isTablet) 32.sp else 24.sp,
                                fontWeight = FontWeight.Bold
                            )
                            Text(
                                headroomNote,
                                color = theme.textSecondary,
                                fontSize = ui.bodySp,
                                lineHeight = if (ui.isTablet) 21.sp else 17.sp
                            )
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(99.dp))
                                    .background(thermCol.copy(alpha = 0.18f))
                                    .padding(horizontal = 12.dp, vertical = 5.dp)
                            ) {
                                Text(
                                    "Battery Sensor: ${fmtTempPublic(t.batteryTempC, fahrenheit)}",
                                    color = thermCol,
                                    fontSize = ui.captionSp,
                                    fontWeight = FontWeight.Bold,
                                    fontFamily = FontFamily.Monospace
                                )
                            }
                        }
                    }

                    // 5-stage visual thermal envelope meter
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        stages.forEachIndexed { idx, st ->
                            val reached = idx <= activeIdx
                            val segCol = when (idx) {
                                0 -> Color(0xFF47D6A3)
                                1 -> Color(0xFF4DD1E6)
                                2 -> Color(0xFFFACA48)
                                3 -> Color(0xFFFF8C42)
                                else -> Color(0xFFF55770)
                            }
                            Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(5.dp)) {
                                Box(
                                    Modifier
                                        .fillMaxWidth()
                                        .height(if (ui.isTablet) 8.dp else 6.dp)
                                        .clip(RoundedCornerShape(4.dp))
                                        .background(if (reached) segCol else Color.White.copy(alpha = 0.10f))
                                )
                                Text(
                                    st,
                                    color = if (idx == activeIdx) segCol else theme.textSecondary,
                                    fontSize = if (ui.isTablet) 12.sp else 9.5.sp,
                                    fontWeight = if (idx == activeIdx) FontWeight.Bold else FontWeight.Medium,
                                    maxLines = 1
                                )
                            }
                        }
                    }
                }

                // Live Compute Thermal Load Graph
                GlassCardBox("COMPUTE THERMAL LOAD", "${"%.1f".format(t.cpuTotalPct)}% CPU", theme) {
                    Canvas(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(ui.chartHeight)
                            .clip(RoundedCornerShape(12.dp))
                            .background(Color.Black.copy(alpha = if (theme.isLight) 0.06f else 0.28f))
                            .padding(8.dp)
                    ) {
                        val bars = 48
                        val slot = size.width / bars
                        val bw = max(3f, slot - 2.5f)
                        val data = t.cpuSeries.takeLast(bars)
                        val offset = max(0, bars - data.size)
                        data.forEachIndexed { idx, (u, s) ->
                            val x = (offset + idx) * slot
                            val tot = (u + s).coerceIn(0.0, 100.0)
                            val uh = ((u.coerceIn(0.0, 100.0) / 100.0) * size.height).toFloat()
                            val sh = ((s.coerceIn(0.0, 100.0 - u) / 100.0) * size.height).toFloat()
                            val topCol = if (tot > 75.0) Color(0xFFF55770) else thermCol
                            if (uh > 1f) drawRoundRect(theme.accent, Offset(x, size.height - uh), Size(bw, uh), CornerRadius(3f, 3f))
                            if (sh > 1f) drawRoundRect(topCol, Offset(x, size.height - uh - sh), Size(bw, sh), CornerRadius(3f, 3f))
                        }
                    }
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                        Text("User ${"%.1f".format(t.cpuUserPct)}% · Sys ${"%.1f".format(t.cpuSysPct)}%", color = theme.textSecondary, fontSize = ui.captionSp, fontFamily = FontFamily.Monospace)
                        Text("${t.cpuCores} Active Cores", color = thermCol, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                    }
                }
            },
            right = {
                GlassCardBox("THERMAL SENSORS & HARDWARE", "${Build.MANUFACTURER} ${Build.MODEL}", theme) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(14.dp))
                            .background(Color.White.copy(alpha = if (theme.isLight) 0.40f else 0.06f))
                            .padding(if (ui.isTablet) 16.dp else 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text("BATTERY PACK TEMP", color = theme.textSecondary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold)
                            Text(
                                fmtTempPublic(t.batteryTempC, fahrenheit),
                                color = theme.textPrimary,
                                fontSize = ui.kpiHeroSp,
                                fontWeight = FontWeight.Bold,
                                fontFamily = FontFamily.Monospace
                            )
                        }
                        Icon(
                            imageVector = Icons.Rounded.Thermostat,
                            contentDescription = "Temperature",
                            tint = thermCol,
                            modifier = Modifier.size(if (ui.isTablet) 46.dp else 34.dp)
                        )
                    }
                    InfoRow("PowerManager Envelope", t.thermalStatus, theme)
                    InfoRow("Thermal Headroom Index", "${(100 - (t.thermalFrac * 100).toInt()).coerceIn(0, 100)}%", theme)
                    InfoRow("Battery Cell Health", t.batteryHealthLabel, theme)
                    InfoRow("Power Delivery", if (t.batteryCharging) "Charging / AC" else "Discharging (Battery)", theme)
                    t.cpuFreqMhz?.let { mhz ->
                        InfoRow("Active CPU Clock", String.format(Locale.US, "%.2f GHz", mhz / 1000.0), theme)
                    }
                    InfoRow("Logical Cores", "${t.cpuCores} cores", theme)
                    InfoRow("Session Uptime", fmtUptimePublic(t.uptimeSecs), theme)
                }

                GlassCardBox("SOC THERMAL MONITOR", "Android PowerManager", theme) {
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.Top) {
                        Icon(
                            imageVector = Icons.Rounded.VerifiedUser,
                            contentDescription = null,
                            tint = Color(0xFF47D6A3),
                            modifier = Modifier.size(if (ui.isTablet) 24.dp else 18.dp)
                        )
                        Text(
                            "Android exposes real-time SoC thermal pressure envelopes (Nominal → Light → Moderate → Severe → Critical) alongside the calibrated battery pack thermistor for full Google Play compliance.",
                            color = theme.textSecondary,
                            fontSize = ui.bodySp,
                            lineHeight = if (ui.isTablet) 21.sp else 17.sp
                        )
                    }
                }
            }
        )
    }
}

// ---------------------------------------------------------------------------
// 4. Dedicated Power & Battery Bento Screen
// ---------------------------------------------------------------------------

@Composable
fun PowerBentoSection(
    t: MobileTelemetry,
    theme: GlassTheme,
    fahrenheit: Boolean,
) {
    val ui = rememberUiTokens()
    val batCol = when {
        t.batteryPct < 20.0 -> Color(0xFFF55770)
        t.batteryPct < 45.0 -> Color(0xFFFACA48)
        else -> Color(0xFF47D6A3)
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(ui.sectionGap)
    ) {
        BentoRow(
            leftWeight = 1f,
            rightWeight = 1f,
            left = {
                GlassCardBox("BATTERY & CHARGE STATE", if (t.batteryCharging) "CHARGING" else "ON BATTERY", theme) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(if (ui.isTablet) 24.dp else 16.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        RingGaugeBox(
                            frac = t.batteryPct / 100.0,
                            label = if (t.batteryCharging) "CHG" else "BAT",
                            value = "${t.batteryPct.toInt()}%",
                            tint = batCol,
                            theme = theme,
                            sizeDp = ui.ringLg
                        )
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            Text(
                                "${t.batteryPct.toInt()}%",
                                color = theme.textPrimary,
                                fontSize = if (ui.isTablet) 42.sp else 30.sp,
                                fontWeight = FontWeight.Bold,
                                fontFamily = FontFamily.Monospace
                            )
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(99.dp))
                                    .background(batCol.copy(alpha = 0.20f))
                                    .padding(horizontal = 12.dp, vertical = 5.dp)
                            ) {
                                Text(
                                    if (t.batteryCharging) "⚡ Charging / AC Power" else "● Discharging · ${t.batteryHealthLabel}",
                                    color = batCol,
                                    fontSize = ui.captionSp,
                                    fontWeight = FontWeight.Bold
                                )
                            }
                            Text(
                                "Pack ${fmtTempPublic(t.batteryTempC, fahrenheit)} · ${if (t.batteryVoltageV > 0.5) "${"%.2f".format(t.batteryVoltageV)} V" else "Nominal V"}",
                                color = theme.textSecondary,
                                fontSize = ui.bodySp,
                                fontFamily = FontFamily.Monospace
                            )
                        }
                    }

                    // Visual horizontal battery gauge
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(if (ui.isTablet) 14.dp else 10.dp)
                            .clip(RoundedCornerShape(7.dp))
                            .background(Color.White.copy(alpha = if (theme.isLight) 0.30f else 0.10f))
                    ) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth((t.batteryPct / 100.0).toFloat().coerceIn(0.03f, 1f))
                                .fillMaxHeight()
                                .clip(RoundedCornerShape(7.dp))
                                .background(Brush.horizontalGradient(listOf(batCol, theme.accent)))
                        )
                    }
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                        Text("0%", color = theme.textSecondary, fontSize = ui.captionSp, fontFamily = FontFamily.Monospace)
                        Text("50%", color = theme.textSecondary, fontSize = ui.captionSp, fontFamily = FontFamily.Monospace)
                        Text("100%", color = theme.textSecondary, fontSize = ui.captionSp, fontFamily = FontFamily.Monospace)
                    }
                }

                GlassCardBox("ENERGY CONTEXT", t.healthGrade, theme) {
                    InfoRow("Active CPU Load", "${"%.1f".format(t.cpuTotalPct)}% (${t.cpuCores} cores)", theme)
                    InfoRow("Memory Pressure", "${t.memPct.toInt()}% (${t.memPressureLevel})", theme)
                    InfoRow("Thermal Envelope", t.thermalStatus, theme)
                    InfoRow("Session Uptime", fmtUptimePublic(t.uptimeSecs), theme)
                }
            },
            right = {
                GlassCardBox("ELECTRICAL & CELL DIAGNOSTICS", t.batteryTech, theme) {
                    InfoRow(
                        "Battery Health",
                        t.batteryHealthPct?.let { "${it.toInt()}% (${t.batteryHealthLabel})" } ?: t.batteryHealthLabel,
                        theme
                    )
                    InfoRow("Charge Cycles", t.batteryCycles?.let { "$it cycles" } ?: "Not reported by HAL", theme)
                    InfoRow("Pack Temperature", fmtTempPublic(t.batteryTempC, fahrenheit), theme)
                    InfoRow(
                        "Pack Voltage",
                        if (t.batteryVoltageV > 0.5) "${"%.2f".format(t.batteryVoltageV)} V" else "Nominal",
                        theme
                    )
                    InfoRow("Cell Chemistry", t.batteryTech, theme)
                    InfoRow("Power Source", if (t.batteryCharging) "AC / USB-C Power" else "Internal Battery", theme)
                    InfoRow("Device", "${Build.MANUFACTURER} ${Build.MODEL}", theme)
                    InfoRow("Android API", "API ${Build.VERSION.SDK_INT} (${Build.VERSION.RELEASE})", theme)
                }
            }
        )
    }
}

// ---------------------------------------------------------------------------
// 5. Dedicated Weather Bento Screen (Hero + Atmospheric KPIs + Hourly + 5-Day)
// ---------------------------------------------------------------------------

@Composable
fun WeatherBentoSection(
    t: MobileTelemetry,
    w: WeatherState,
    theme: GlassTheme,
    fahrenheit: Boolean,
) {
    val ui = rememberUiTokens()
    val tint = weatherTintColor(w.weatherCode, w.isDay)

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(ui.sectionGap)
    ) {
        BentoRow(
            leftWeight = 0.95f,
            rightWeight = 1.05f,
            left = {
                // Hero Current Conditions Card
                GlassCardBox(
                    title = if (w.available) w.city.uppercase() else "LOCAL WEATHER",
                    trailing = SimpleDateFormat("EEE, MMM d", Locale.getDefault()).format(Date()),
                    theme = theme
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(if (ui.isTablet) 20.dp else 14.dp)
                    ) {
                        Box(
                            modifier = Modifier
                                .size(if (ui.isTablet) 88.dp else 64.dp)
                                .clip(CircleShape)
                                .background(tint.copy(alpha = 0.16f)),
                            contentAlignment = Alignment.Center
                        ) {
                            Icon(
                                imageVector = weatherIconVector(w.weatherCode, w.isDay),
                                contentDescription = w.condition,
                                tint = tint,
                                modifier = Modifier.size(if (ui.isTablet) 52.dp else 36.dp)
                            )
                        }
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Text(
                                if (w.available) fmtTempPublic(w.tempC, fahrenheit) else "--°",
                                color = theme.textPrimary,
                                fontSize = if (ui.isTablet) 52.sp else 38.sp,
                                fontWeight = FontWeight.Bold,
                                fontFamily = FontFamily.Monospace
                            )
                            Text(
                                w.condition,
                                color = tint,
                                fontSize = if (ui.isTablet) 20.sp else 16.sp,
                                fontWeight = FontWeight.Bold
                            )
                            if (w.available) {
                                Text(
                                    "H ${fmtTempPublic(w.highC, fahrenheit)} · L ${fmtTempPublic(w.lowC, fahrenheit)} · Feels ${fmtTempPublic(w.feelsLikeC, fahrenheit)}",
                                    color = theme.textSecondary,
                                    fontSize = ui.bodySp,
                                    fontFamily = FontFamily.Monospace
                                )
                            }
                        }
                    }
                }

                // 2x2 Atmospheric Telemetry Bento Grid
                GlassCardBox("ATMOSPHERIC TELEMETRY", "Open-Meteo Live", theme) {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        AtmoKpiTile("HUMIDITY", "${w.humidity}%", Icons.Rounded.WaterDrop, Color(0xFF47B8FF), theme, Modifier.weight(1f))
                        AtmoKpiTile("WIND", "${"%.0f".format(w.windKmh)} km/h", Icons.Rounded.Air, Color(0xFF47D6A3), theme, Modifier.weight(1f))
                    }
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        AtmoKpiTile("PRESSURE", "${w.pressureHpa.toInt()} hPa", Icons.Rounded.Compress, theme.accent, theme, Modifier.weight(1f))
                        AtmoKpiTile("UV MAX", "${"%.1f".format(w.uvIndexMax)}", Icons.Rounded.WbSunny, Color(0xFFFACA48), theme, Modifier.weight(1f))
                    }
                }
            },
            right = {
                // Hourly Outlook Card
                GlassCardBox("HOURLY OUTLOOK", "Next ${max(6, w.hourly.size)} Hours", theme) {
                    if (w.hourly.isEmpty()) {
                        Text("Syncing hourly temperature curve…", color = theme.textSecondary, fontSize = ui.bodySp)
                    } else {
                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(if (ui.isTablet) 10.dp else 8.dp)
                        ) {
                            w.hourly.forEach { hr ->
                                Column(
                                    modifier = Modifier
                                        .width(if (ui.isTablet) 82.dp else 64.dp)
                                        .clip(RoundedCornerShape(14.dp))
                                        .background(Color.White.copy(alpha = if (theme.isLight) 0.42f else 0.06f))
                                        .padding(vertical = if (ui.isTablet) 12.dp else 8.dp, horizontal = 6.dp),
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                    verticalArrangement = Arrangement.spacedBy(6.dp)
                                ) {
                                    Text(hr.hourLabel, color = theme.textSecondary, fontSize = ui.captionSp, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.SemiBold)
                                    Icon(
                                        imageVector = weatherIconVector(hr.weatherCode, true),
                                        contentDescription = null,
                                        tint = weatherTintColor(hr.weatherCode, true),
                                        modifier = Modifier.size(if (ui.isTablet) 26.dp else 20.dp)
                                    )
                                    Text(
                                        fmtTempPublic(hr.tempC, fahrenheit),
                                        color = theme.textPrimary,
                                        fontSize = if (ui.isTablet) 16.sp else 13.sp,
                                        fontWeight = FontWeight.Bold,
                                        fontFamily = FontFamily.Monospace
                                    )
                                }
                            }
                        }
                    }
                }

                // 5-Day Forecast Card
                GlassCardBox("5-DAY FORECAST", w.city, theme) {
                    if (w.daily.isEmpty()) {
                        InfoRow("Today High / Low", "${fmtTempPublic(w.highC, fahrenheit)} / ${fmtTempPublic(w.lowC, fahrenheit)}", theme)
                        InfoRow("Sunrise / Sunset", "${w.sunrise.ifBlank { t.sunrise }} / ${w.sunset.ifBlank { t.sunset }}", theme)
                    } else {
                        val minAll = w.daily.minOf { it.lowC }
                        val maxAll = max(minAll + 1.0, w.daily.maxOf { it.highC })
                        w.daily.forEach { d ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(Color.White.copy(alpha = if (theme.isLight) 0.35f else 0.05f))
                                    .padding(horizontal = 12.dp, vertical = if (ui.isTablet) 10.dp else 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp)
                            ) {
                                Text(
                                    d.dayLabel,
                                    color = theme.textPrimary,
                                    fontSize = ui.bodySp,
                                    fontWeight = FontWeight.Bold,
                                    modifier = Modifier.width(if (ui.isTablet) 64.dp else 48.dp)
                                )
                                Icon(
                                    imageVector = weatherIconVector(d.weatherCode, true),
                                    contentDescription = null,
                                    tint = weatherTintColor(d.weatherCode, true),
                                    modifier = Modifier.size(if (ui.isTablet) 24.dp else 18.dp)
                                )
                                if (d.precipPct > 0) {
                                    Text(
                                        "${d.precipPct}%",
                                        color = Color(0xFF47B8FF),
                                        fontSize = ui.captionSp,
                                        fontWeight = FontWeight.Bold,
                                        fontFamily = FontFamily.Monospace,
                                        modifier = Modifier.width(if (ui.isTablet) 42.dp else 32.dp)
                                    )
                                } else {
                                    Spacer(Modifier.width(if (ui.isTablet) 42.dp else 32.dp))
                                }
                                Text(
                                    fmtTempPublic(d.lowC, fahrenheit),
                                    color = theme.textSecondary,
                                    fontSize = ui.valueSp,
                                    fontFamily = FontFamily.Monospace,
                                    textAlign = TextAlign.End,
                                    modifier = Modifier.width(if (ui.isTablet) 48.dp else 36.dp)
                                )
                                // Temperature span bar
                                val startFrac = ((d.lowC - minAll) / (maxAll - minAll)).toFloat().coerceIn(0f, 0.9f)
                                val endFrac = ((d.highC - minAll) / (maxAll - minAll)).toFloat().coerceIn(startFrac + 0.08f, 1f)
                                Canvas(Modifier.weight(1f).height(if (ui.isTablet) 8.dp else 6.dp)) {
                                    drawRoundRect(
                                        color = Color.White.copy(alpha = 0.12f),
                                        size = size,
                                        cornerRadius = CornerRadius(4f, 4f)
                                    )
                                    val x0 = startFrac * size.width
                                    val x1 = endFrac * size.width
                                    drawRoundRect(
                                        brush = Brush.horizontalGradient(listOf(Color(0xFF47B8FF), Color(0xFFFFB547))),
                                        topLeft = Offset(x0, 0f),
                                        size = Size(max(8f, x1 - x0), size.height),
                                        cornerRadius = CornerRadius(4f, 4f)
                                    )
                                }
                                Text(
                                    fmtTempPublic(d.highC, fahrenheit),
                                    color = theme.textPrimary,
                                    fontSize = ui.valueSp,
                                    fontWeight = FontWeight.Bold,
                                    fontFamily = FontFamily.Monospace,
                                    textAlign = TextAlign.End,
                                    modifier = Modifier.width(if (ui.isTablet) 48.dp else 36.dp)
                                )
                            }
                        }
                    }
                }
            }
        )
    }
}

@Composable
private fun AtmoKpiTile(
    label: String,
    value: String,
    icon: ImageVector,
    tint: Color,
    theme: GlassTheme,
    modifier: Modifier = Modifier,
) {
    val ui = rememberUiTokens()
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(14.dp))
            .background(Color.White.copy(alpha = if (theme.isLight) 0.42f else 0.06f))
            .padding(if (ui.isTablet) 14.dp else 10.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Icon(icon, contentDescription = null, tint = tint, modifier = Modifier.size(if (ui.isTablet) 18.dp else 14.dp))
            Text(label, color = theme.textSecondary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1)
        }
        Text(
            value,
            color = theme.textPrimary,
            fontSize = if (ui.isTablet) 22.sp else 16.sp,
            fontWeight = FontWeight.Bold,
            fontFamily = FontFamily.Monospace,
            maxLines = 1
        )
    }
}

// ---------------------------------------------------------------------------
// 6. Dedicated Sky / Astronomy & World Clocks Bento Screen
// ---------------------------------------------------------------------------

@Composable
fun AstronomyBentoSection(
    t: MobileTelemetry,
    w: WeatherState,
    theme: GlassTheme,
) {
    val ui = rememberUiTokens()
    val p = ((t.moonPhase % 1.0) + 1.0) % 1.0
    val illuminationPct = ((1.0 - cos(2.0 * Math.PI * p)) * 50.0).toInt().coerceIn(0, 100)
    val lunarAgeDays = p * 29.53
    val daysToFull = if (p <= 0.5) (0.5 - p) * 29.53 else (1.5 - p) * 29.53
    val daysToNew = (1.0 - p) * 29.53
    val riseStr = w.sunrise.ifBlank { t.sunrise }
    val setStr = w.sunset.ifBlank { t.sunset }

    // Estimate sun arc progress (0..1) from current local hour
    val cal = Calendar.getInstance()
    val nowMin = cal.get(Calendar.HOUR_OF_DAY) * 60 + cal.get(Calendar.MINUTE)
    val sunProg = ((nowMin - 420) / 660.0).coerceIn(0.0, 1.0).toFloat()

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(ui.sectionGap)
    ) {
        BentoRow(
            leftWeight = 0.95f,
            rightWeight = 1.05f,
            left = {
                GlassCardBox("LUNAR PHASE STUDIO", "$illuminationPct% ILLUMINATED", theme) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(if (ui.isTablet) 24.dp else 16.dp)
                    ) {
                        Canvas(Modifier.size(if (ui.isTablet) 146.dp else 96.dp)) {
                            val r = size.minDimension * 0.44f
                            val cx = size.width * 0.5f
                            val cy = size.height * 0.5f
                            // Soft lunar halo
                            drawCircle(Color(0xFFFAE69E).copy(alpha = 0.14f), r * 1.14f, Offset(cx, cy))
                            // Dark hemisphere
                            drawCircle(Color(0xFF1D2236), r, Offset(cx, cy))
                            val cosP = cos(2.0 * Math.PI * p)
                            val steps = r.toInt().coerceAtLeast(24)
                            for (i in -steps..steps) {
                                val dy = (i.toDouble() / steps) * r
                                val hw = sqrt(max(0.0, r * r - dy * dy))
                                val tx = hw * cosP
                                val lx = if (p < 0.5) cx + tx else cx - hw
                                val rx = if (p < 0.5) cx + hw else cx - tx
                                if (rx > lx) {
                                    drawRect(
                                        Color(0xFFFAE69E),
                                        Offset(lx.toFloat(), (cy + dy).toFloat()),
                                        Size((rx - lx).toFloat(), 1.8f)
                                    )
                                }
                            }
                            drawCircle(Color(0xFFFAE69E).copy(alpha = 0.35f), r, Offset(cx, cy), style = Stroke(2f))
                        }
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text(
                                t.moonName,
                                color = theme.textPrimary,
                                fontSize = if (ui.isTablet) 26.sp else 20.sp,
                                fontWeight = FontWeight.Bold
                            )
                            Text(
                                "$illuminationPct% Lit",
                                color = Color(0xFFFAE69E),
                                fontSize = if (ui.isTablet) 20.sp else 15.sp,
                                fontWeight = FontWeight.Bold,
                                fontFamily = FontFamily.Monospace
                            )
                            Text(
                                "Lunar Day ${"%.1f".format(lunarAgeDays)} of 29.5",
                                color = theme.textSecondary,
                                fontSize = ui.bodySp,
                                fontFamily = FontFamily.Monospace
                            )
                        }
                    }
                    InfoRow("Cycle Progress", "${(p * 100).toInt()}%", theme)
                    InfoRow("Next Full Moon", "in ${"%.1f".format(daysToFull)} days", theme)
                    InfoRow("Next New Moon", "in ${"%.1f".format(daysToNew)} days", theme)
                }
            },
            right = {
                // Solar Trajectory Arc Card
                GlassCardBox("SOLAR TRAJECTORY", w.city.ifBlank { "Local Horizon" }, theme) {
                    Canvas(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(if (ui.isTablet) 128.dp else 90.dp)
                            .clip(RoundedCornerShape(14.dp))
                            .background(Color.Black.copy(alpha = if (theme.isLight) 0.05f else 0.25f))
                    ) {
                        val padX = 28.dp.toPx()
                        val horizonY = size.height * 0.78f
                        val arcW = max(20f, size.width - padX * 2f)
                        val arcPeak = size.height * 0.62f

                        // Horizon line
                        drawLine(
                            color = Color.White.copy(alpha = 0.22f),
                            start = Offset(padX * 0.5f, horizonY),
                            end = Offset(size.width - padX * 0.5f, horizonY),
                            strokeWidth = 2f
                        )
                        // Full arc path
                        val arc = Path()
                        val steps = 40
                        for (i in 0..steps) {
                            val f = i / steps.toFloat()
                            val x = padX + f * arcW
                            val y = horizonY - (sin(f * Math.PI).toFloat() * arcPeak)
                            if (i == 0) arc.moveTo(x, y) else arc.lineTo(x, y)
                        }
                        drawPath(arc, color = Color(0xFFFFC954).copy(alpha = 0.45f), style = Stroke(3.dp.toPx(), cap = StrokeCap.Round))

                        // Current sun position
                        val sx = padX + sunProg * arcW
                        val sy = horizonY - (sin(sunProg * Math.PI).toFloat() * arcPeak)
                        drawCircle(Color(0xFFFFC954).copy(alpha = 0.25f), 18.dp.toPx(), Offset(sx, sy))
                        drawCircle(Color(0xFFFFC954), 8.dp.toPx(), Offset(sx, sy))
                        drawCircle(Color.White, 3.5.dp.toPx(), Offset(sx, sy))
                    }
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                        Column {
                            Text("SUNRISE", color = theme.textSecondary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold)
                            Text(riseStr, color = Color(0xFFFFC954), fontSize = if (ui.isTablet) 20.sp else 16.sp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                        }
                        Column(horizontalAlignment = Alignment.CenterHorizontally) {
                            Text("ELEVATION", color = theme.textSecondary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold)
                            Text("${(sin(sunProg * Math.PI) * 100).toInt()}%", color = theme.textPrimary, fontSize = if (ui.isTablet) 20.sp else 16.sp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                        }
                        Column(horizontalAlignment = Alignment.End) {
                            Text("SUNSET", color = theme.textSecondary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold)
                            Text(setStr, color = Color(0xFFFA8F5C), fontSize = if (ui.isTablet) 20.sp else 16.sp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                        }
                    }
                }

                // World Clocks & Local Time Card
                val now = Date()
                val localTime = SimpleDateFormat("HH:mm:ss", Locale.getDefault()).format(now)
                val localDate = SimpleDateFormat("EEEE, MMMM d, yyyy", Locale.getDefault()).format(now)
                val zones = listOf(
                    "UTC" to "UTC",
                    "New York" to "America/New_York",
                    "London" to "Europe/London",
                    "Tokyo" to "Asia/Tokyo",
                )
                GlassCardBox("WORLD CLOCKS", TimeZone.getDefault().getDisplayName(false, TimeZone.SHORT), theme) {
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.SpaceBetween) {
                        Text(
                            localTime,
                            color = theme.textPrimary,
                            fontSize = if (ui.isTablet) 36.sp else 26.sp,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace
                        )
                        Text(
                            localDate,
                            color = theme.textSecondary,
                            fontSize = ui.bodySp,
                            modifier = Modifier.padding(bottom = 4.dp)
                        )
                    }
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        zones.forEach { (city, tzId) ->
                            val fmt = SimpleDateFormat("HH:mm", Locale.US).apply { timeZone = TimeZone.getTimeZone(tzId) }
                            Column(
                                modifier = Modifier
                                    .weight(1f)
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(Color.White.copy(alpha = if (theme.isLight) 0.42f else 0.06f))
                                    .padding(vertical = if (ui.isTablet) 10.dp else 8.dp, horizontal = 8.dp),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(3.dp)
                            ) {
                                Text(city, color = theme.textSecondary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1)
                                Text(fmt.format(now), color = theme.textPrimary, fontSize = if (ui.isTablet) 18.sp else 14.sp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                            }
                        }
                    }
                }
            }
        )
    }
}

fun fmtTempPublic(c: Double, f: Boolean): String =
    if (f) "${(c * 9.0 / 5.0 + 32.0).toInt()}°F" else "${c.toInt()}°C"

fun fmtUptimePublic(s: Long): String {
    val d = s / 86400
    val h = (s % 86400) / 3600
    val m = (s % 3600) / 60
    return when {
        d > 0 -> "${d}d ${h}h ${m}m"
        h > 0 -> "${h}h ${m}m"
        else -> "${m}m ${s % 60}s"
    }
}
