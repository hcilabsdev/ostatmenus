package org.ostatmenus

import android.os.Build
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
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
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.text.SimpleDateFormat
import java.util.*
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.sin
import kotlin.math.sqrt

// ---------------------------------------------------------------------------
// Consolidated 5 Top-Level Material 3 Hubs (+ Settings Utility Destination)
// ---------------------------------------------------------------------------

enum class MainHub(val label: String, val icon: ImageVector) {
    Overview("Overview", Icons.Rounded.Dashboard),
    System("System", Icons.Rounded.Memory),
    Storage("Storage", Icons.Rounded.Storage),
    Network("Network", Icons.Rounded.Wifi),
    Environment("Sky", Icons.Rounded.WbSunny),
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
    0 -> if (isDay) Color(0xFFEAB85E) else Color(0xFFE8D89C)
    1, 2 -> Color(0xFF7CB2EB)
    3, in 45..48 -> Color(0xFF93A5BF)
    in 51..67, in 80..82 -> Color(0xFF5CAEE8)
    in 71..77, in 85..86 -> Color(0xFFC2DEF5)
    in 95..99 -> Color(0xFFE8955A)
    else -> Color(0xFF7CB2EB)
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
// 1. Overview — Calm, Airy Material 3 Bento Dashboard
// ---------------------------------------------------------------------------

@Composable
fun OverviewBentoDashboard(
    t: MobileTelemetry,
    w: WeatherState,
    theme: GlassTheme,
    fahrenheit: Boolean,
    timeframe: String,
    onTimeframe: (String) -> Unit,
    onOpenDestination: (hub: MainHub, subSection: Int) -> Unit,
) {
    val ui = rememberUiTokens()
    val cs = MaterialTheme.colorScheme
    val posCol = OStatPalette.positive()
    val warnCol = OStatPalette.warning()
    val critCol = OStatPalette.critical()

    val healthCol = when {
        t.healthScore >= 80 -> posCol
        t.healthScore >= 58 -> warnCol
        else -> critCol
    }
    val thermCol = when (t.thermalStatus) {
        "Nominal" -> posCol
        "Light" -> OStatPalette.info()
        "Moderate" -> warnCol
        else -> critCol
    }
    val batCol = if (t.batteryPct < 20) critCol else posCol
    val availMem = max(0L, t.memTotalBytes - t.memUsedBytes)
    val hmFmt = remember { SimpleDateFormat("HH:mm", Locale.getDefault()) }
    val nowTime = hmFmt.format(Date())

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = ui.outerPadH, vertical = ui.outerPadV),
        verticalArrangement = Arrangement.spacedBy(ui.sectionGap)
    ) {
        // ROW 1: Calm Hero Summary Strip (3 cards on Expanded, 1-col airy stack on Medium/Compact)
        if (ui.isExpanded) {
            Row(
                modifier = Modifier.fillMaxWidth().height(IntrinsicSize.Min),
                horizontalArrangement = Arrangement.spacedBy(ui.sectionGap)
            ) {
                OverviewHeroHealthCard(
                    t = t, healthCol = healthCol, theme = theme,
                    modifier = Modifier.weight(1f).fillMaxHeight(),
                    onClick = { onOpenDestination(MainHub.System, 0) }
                )
                OverviewHeroPowerThermalCard(
                    t = t, thermCol = thermCol, batCol = batCol, fahrenheit = fahrenheit, theme = theme,
                    modifier = Modifier.weight(1f).fillMaxHeight(),
                    onClick = { onOpenDestination(MainHub.System, 2) }
                )
                OverviewHeroWeatherCard(
                    t = t, w = w, nowTime = nowTime, fahrenheit = fahrenheit, theme = theme,
                    modifier = Modifier.weight(1f).fillMaxHeight(),
                    onClick = { onOpenDestination(MainHub.Environment, 0) }
                )
            }
        } else {
            OverviewHeroHealthCard(
                t = t, healthCol = healthCol, theme = theme,
                onClick = { onOpenDestination(MainHub.System, 0) }
            )
            OverviewHeroPowerThermalCard(
                t = t, thermCol = thermCol, batCol = batCol, fahrenheit = fahrenheit, theme = theme,
                onClick = { onOpenDestination(MainHub.System, 2) }
            )
            OverviewHeroWeatherCard(
                t = t, w = w, nowTime = nowTime, fahrenheit = fahrenheit, theme = theme,
                onClick = { onOpenDestination(MainHub.Environment, 0) }
            )
        }

        // ROW 2: Generous Live Telemetry Charts (CPU & Network)
        BentoRow(
            left = {
                CpuGlassCard(t, theme, timeframe, onTimeframe) {
                    onOpenDestination(MainHub.System, 0)
                }
            },
            right = {
                NetworkGlassCard(t, theme) {
                    onOpenDestination(MainHub.Network, 0)
                }
            }
        )

        // ROW 3: Memory & Storage (spacious 2-col on Expanded, relaxed stack on Medium/Compact)
        BentoRow(
            left = {
                GlassCardBox(
                    title = "Memory",
                    trailing = "${fmtBytesPublic(t.memUsedBytes)} / ${fmtBytesPublic(t.memTotalBytes)}",
                    theme = theme,
                    onClick = { onOpenDestination(MainHub.System, 1) }
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(20.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        val memCol = when (t.memPressureLevel) {
                            "Critical" -> critCol
                            "Warning" -> warnCol
                            else -> cs.primary
                        }
                        RingGaugeBox(t.memPct / 100.0, t.memPressureLevel, "${t.memPct.toInt()}%", memCol, theme, ui.ringMd)
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            LegendMetric("App Memory", fmtBytesPublic(t.memAppBytes), cs.primary)
                            LegendMetric("Page Cache", fmtBytesPublic(t.memCachedBytes), posCol)
                            LegendMetric("Available", fmtBytesPublic(availMem), cs.onSurfaceVariant)
                        }
                    }
                    // Calm segmented usage bar
                    val totD = max(1L, t.memTotalBytes).toDouble()
                    val segs = listOf(
                        t.memAppBytes to cs.primary,
                        t.memWiredBytes to cs.secondary,
                        t.memCachedBytes to posCol,
                        t.memCompressedBytes to warnCol,
                    ).filter { it.first > 0L }
                    val segDen = max(totD, segs.sumOf { it.first }.toDouble())
                    Canvas(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(10.dp)
                            .clip(RoundedCornerShape(5.dp))
                            .background(OStatPalette.wellBg())
                    ) {
                        var x = 0f
                        val usable = max(10f, size.width)
                        segs.forEach { (b, c) ->
                            val bw = max(4f, (b / segDen).toFloat() * usable - 3f)
                            if (x + bw <= size.width) {
                                drawRoundRect(c, Offset(x, 0f), Size(bw, size.height), CornerRadius(5f, 5f))
                                x += bw + 3f
                            }
                        }
                    }
                }
            },
            right = {
                GlassCardBox(
                    title = "Storage",
                    trailing = "${t.storagePct.toInt()}% used",
                    theme = theme,
                    onClick = { onOpenDestination(MainHub.Storage, 0) }
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(20.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        RingGaugeBox(t.storagePct / 100.0, "Used", "${t.storagePct.toInt()}%", posCol, theme, ui.ringMd)
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text(
                                "${fmtBytesPublic(t.storageFreeBytes)} Free",
                                color = cs.onSurface,
                                style = MaterialTheme.typography.headlineSmall.copy(
                                    fontFamily = FontFamily.Monospace,
                                    fontFeatureSettings = "tnum"
                                ),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            Text(
                                "${fmtBytesPublic(t.storageUsedBytes)} of ${fmtBytesPublic(t.storageTotalBytes)}",
                                color = cs.onSurfaceVariant,
                                style = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace),
                                maxLines = 1
                            )
                            Text(
                                "Space Map · Speed Test →",
                                color = cs.primary,
                                style = MaterialTheme.typography.labelLarge,
                                maxLines = 1
                            )
                        }
                    }
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(10.dp)
                            .clip(RoundedCornerShape(5.dp))
                            .background(OStatPalette.wellBg())
                    ) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth((t.storagePct / 100.0).toFloat().coerceIn(0.03f, 1f))
                                .fillMaxHeight()
                                .clip(RoundedCornerShape(5.dp))
                                .background(posCol)
                        )
                    }
                }
            }
        )

        Spacer(Modifier.height(12.dp))
    }
}

@Composable
private fun OverviewHeroHealthCard(
    t: MobileTelemetry,
    healthCol: Color,
    theme: GlassTheme,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    GlassCardBox(
        title = "System Health",
        trailing = t.healthGrade,
        theme = theme,
        modifier = modifier.semantics(mergeDescendants = true) {},
        onClick = onClick
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(18.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            RingGaugeBox(t.healthScore / 100.0, "Score", "${t.healthScore}", healthCol, theme, 90)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(
                    t.bottleneck,
                    color = cs.onSurface,
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                Text(
                    t.insights.firstOrNull()?.title ?: "All subsystems balanced",
                    color = cs.onSurfaceVariant,
                    style = MaterialTheme.typography.bodyMedium,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
    }
}

@Composable
private fun OverviewHeroPowerThermalCard(
    t: MobileTelemetry,
    thermCol: Color,
    batCol: Color,
    fahrenheit: Boolean,
    theme: GlassTheme,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    GlassCardBox(
        title = "Thermal & Power",
        trailing = t.thermalStatus,
        theme = theme,
        modifier = modifier.semantics(mergeDescendants = true) {},
        onClick = onClick
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(18.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            RingGaugeBox(
                t.batteryPct / 100.0,
                if (t.batteryCharging) "Chg" else "Bat",
                "${t.batteryPct.toInt()}%",
                batCol,
                theme,
                90
            )
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(
                    t.thermalStatus,
                    color = thermCol,
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 1
                )
                Text(
                    "${fmtTempPublic(t.batteryTempC, fahrenheit)} · ${t.batteryHealthLabel}",
                    color = cs.onSurface,
                    style = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace),
                    maxLines = 1
                )
                Text(
                    "Up ${fmtUptimePublic(t.uptimeSecs)}",
                    color = cs.onSurfaceVariant,
                    style = MaterialTheme.typography.labelMedium.copy(fontFamily = FontFamily.Monospace),
                    maxLines = 1
                )
            }
        }
    }
}

@Composable
private fun OverviewHeroWeatherCard(
    t: MobileTelemetry,
    w: WeatherState,
    nowTime: String,
    fahrenheit: Boolean,
    theme: GlassTheme,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    val cs = MaterialTheme.colorScheme
    val tint = weatherTintColor(w.weatherCode, w.isDay)
    GlassCardBox(
        title = if (w.available) w.city else "Weather",
        trailing = nowTime,
        theme = theme,
        modifier = modifier.semantics(mergeDescendants = true) {},
        onClick = onClick
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(16.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            Box(
                modifier = Modifier
                    .size(64.dp)
                    .clip(CircleShape)
                    .background(tint.copy(alpha = 0.16f)),
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = weatherIconVector(w.weatherCode, w.isDay),
                    contentDescription = w.condition,
                    tint = tint,
                    modifier = Modifier.size(34.dp)
                )
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(
                    if (w.available) fmtTempPublic(w.tempC, fahrenheit) else "--°",
                    color = cs.onSurface,
                    style = MaterialTheme.typography.headlineMedium.copy(
                        fontFamily = FontFamily.Monospace,
                        fontFeatureSettings = "tnum"
                    ),
                    maxLines = 1
                )
                Text(
                    if (w.available) "${w.condition} · ${fmtTempPublic(w.lowC, fahrenheit)} / ${fmtTempPublic(w.highC, fahrenheit)}"
                    else "Syncing forecast…",
                    color = cs.onSurfaceVariant,
                    style = MaterialTheme.typography.bodyMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
    }
}

@Composable
private fun LegendMetric(label: String, value: String, dot: Color) {
    val cs = MaterialTheme.colorScheme
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Box(Modifier.size(8.dp).clip(CircleShape).background(dot))
        Text(label, color = cs.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
        Text(value, color = cs.onSurface, style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.SemiBold, fontFamily = FontFamily.Monospace, fontFeatureSettings = "tnum"), maxLines = 1, softWrap = false)
    }
}

// ---------------------------------------------------------------------------
// 2. Consolidated System Hub (CPU | Memory | Thermal | Power)
// ---------------------------------------------------------------------------

@Composable
fun SystemHubSection(
    t: MobileTelemetry,
    theme: GlassTheme,
    fahrenheit: Boolean,
    timeframe: String,
    onTimeframe: (String) -> Unit,
    section: Int,
    onSectionChange: (Int) -> Unit,
    initialCpuSubTab: Int = 0,
) {
    val ui = rememberUiTokens()
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = ui.outerPadH, vertical = ui.outerPadV),
        verticalArrangement = Arrangement.spacedBy(ui.sectionGap)
    ) {
        OStatSegmentedBar(
            items = listOf(0 to "CPU", 1 to "Memory", 2 to "Thermal", 3 to "Power"),
            selectedId = section,
            onSelect = onSectionChange,
            icons = mapOf(
                0 to Icons.Rounded.Memory,
                1 to Icons.Rounded.DeveloperBoard,
                2 to Icons.Rounded.Thermostat,
                3 to Icons.Rounded.BatteryChargingFull,
            )
        )

        when (section) {
            0 -> CpuBentoContent(t, theme, timeframe, onTimeframe, initialCpuSubTab)
            1 -> AndroidMemorySection(t, theme)
            2 -> ThermalBentoContent(t, theme, fahrenheit)
            else -> PowerBentoContent(t, theme, fahrenheit)
        }

        Spacer(Modifier.height(12.dp))
    }
}

@Composable
private fun CpuBentoContent(
    t: MobileTelemetry,
    theme: GlassTheme,
    timeframe: String,
    onTimeframe: (String) -> Unit,
    initialSubTab: Int = 0,
) {
    val cs = MaterialTheme.colorScheme
    var subTab by remember(initialSubTab) { mutableIntStateOf(initialSubTab.coerceIn(0, 3)) }

    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        listOf(
            0 to "Overview",
            1 to "Activity",
            2 to "Triage",
            3 to "Bench",
        ).forEach { (idx, label) ->
            FilterChip(
                selected = subTab == idx,
                onClick = { subTab = idx },
                modifier = Modifier.heightIn(min = 48.dp),
                label = { Text(label, style = MaterialTheme.typography.labelLarge) }
            )
        }
    }

    when (subTab) {
        0 -> {
            BentoRow(
                leftWeight = 1.05f,
                rightWeight = 0.95f,
                left = {
                    CpuGlassCard(t, theme, timeframe, onTimeframe)
                    GlassCardBox("Compute & System", "${t.cpuCores} cores", theme) {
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
                        "Top Processes",
                        "${t.totalProcesses} procs · ${t.totalThreads} thr",
                        theme,
                        onClick = { subTab = 1 }
                    ) {
                        val top = t.processes.sortedByDescending { it.cpuPct }.take(5)
                        if (top.isEmpty()) {
                            Text(
                                "Tap to open the Activity Monitor.",
                                color = cs.onSurfaceVariant,
                                style = MaterialTheme.typography.bodyMedium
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
                            "Open Activity Monitor →",
                            color = cs.primary,
                            style = MaterialTheme.typography.labelLarge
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

// ---------------------------------------------------------------------------
// 3. Calm Thermal Content
// ---------------------------------------------------------------------------

@Composable
private fun ThermalBentoContent(
    t: MobileTelemetry,
    theme: GlassTheme,
    fahrenheit: Boolean,
) {
    val ui = rememberUiTokens()
    val cs = MaterialTheme.colorScheme
    val posCol = OStatPalette.positive()
    val warnCol = OStatPalette.warning()
    val critCol = OStatPalette.critical()
    val infoCol = OStatPalette.info()

    val thermCol = when (t.thermalStatus) {
        "Nominal" -> posCol
        "Light" -> infoCol
        "Moderate" -> warnCol
        else -> critCol
    }
    val headroomNote = when (t.thermalStatus) {
        "Nominal" -> "Full sustained boost headroom with zero thermal throttling."
        "Light" -> "Mild thermal rise; background workloads lightly paced."
        "Moderate" -> "Sustained load active; clocks gently moderated."
        "Severe" -> "High device temperature; heavy throttling engaged."
        else -> "Critical thermal envelope; cool device immediately."
    }
    val stages = listOf("Nominal", "Light", "Moderate", "Severe", "Critical")
    val activeIdx = stages.indexOf(t.thermalStatus).coerceAtLeast(0)

    BentoRow(
        leftWeight = 1.05f,
        rightWeight = 0.95f,
        left = {
            GlassCardBox("Thermal Envelope", t.thermalStatus, theme) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(22.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    RingGaugeBox(
                        frac = t.thermalFrac.coerceIn(0.08, 1.0),
                        label = "Load",
                        value = "${(t.thermalFrac * 100).toInt()}%",
                        tint = thermCol,
                        theme = theme,
                        sizeDp = ui.ringLg
                    )
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(
                            t.thermalStatus,
                            color = thermCol,
                            style = MaterialTheme.typography.headlineMedium
                        )
                        Text(
                            headroomNote,
                            color = cs.onSurfaceVariant,
                            style = MaterialTheme.typography.bodyMedium
                        )
                        Surface(
                            shape = RoundedCornerShape(99.dp),
                            color = thermCol.copy(alpha = 0.14f)
                        ) {
                            Text(
                                "Battery Sensor: ${fmtTempPublic(t.batteryTempC, fahrenheit)}",
                                color = thermCol,
                                style = MaterialTheme.typography.labelLarge.copy(fontFamily = FontFamily.Monospace),
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp)
                            )
                        }
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    stages.forEachIndexed { idx, st ->
                        val reached = idx <= activeIdx
                        val segCol = when (idx) {
                            0 -> posCol
                            1 -> infoCol
                            2 -> warnCol
                            3 -> Color(0xFFE88C42)
                            else -> critCol
                        }
                        Column(
                            Modifier.weight(1f),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            Box(
                                Modifier
                                    .fillMaxWidth()
                                    .height(8.dp)
                                    .clip(RoundedCornerShape(4.dp))
                                    .background(if (reached) segCol else OStatPalette.wellBg())
                            )
                            Text(
                                st,
                                color = if (idx == activeIdx) segCol else cs.onSurfaceVariant,
                                style = MaterialTheme.typography.labelMedium,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    }
                }
            }

            GlassCardBox("Compute Thermal Load", "${"%.1f".format(t.cpuTotalPct)}% CPU", theme) {
                Canvas(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(ui.chartHeight)
                        .clip(RoundedCornerShape(14.dp))
                        .background(OStatPalette.wellBg())
                        .padding(10.dp)
                ) {
                    val bars = 48
                    val slot = size.width / bars
                    val bw = max(3f, slot - 3f)
                    val data = t.cpuSeries.takeLast(bars)
                    val offset = max(0, bars - data.size)
                    data.forEachIndexed { idx, (u, s) ->
                        val x = (offset + idx) * slot
                        val tot = (u + s).coerceIn(0.0, 100.0)
                        val uh = ((u.coerceIn(0.0, 100.0) / 100.0) * size.height).toFloat()
                        val sh = ((s.coerceIn(0.0, 100.0 - u) / 100.0) * size.height).toFloat()
                        val topCol = if (tot > 75.0) critCol else thermCol
                        if (uh > 1f) drawRoundRect(cs.primary, Offset(x, size.height - uh), Size(bw, uh), CornerRadius(3f, 3f))
                        if (sh > 1f) drawRoundRect(topCol, Offset(x, size.height - uh - sh), Size(bw, sh), CornerRadius(3f, 3f))
                    }
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text("User ${"%.1f".format(t.cpuUserPct)}% · Sys ${"%.1f".format(t.cpuSysPct)}%", color = cs.onSurfaceVariant, style = MaterialTheme.typography.labelMedium.copy(fontFamily = FontFamily.Monospace))
                    Text("${t.cpuCores} Active Cores", color = thermCol, style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold, fontFamily = FontFamily.Monospace))
                }
            }
        },
        right = {
            GlassCardBox("Thermal Sensors & Hardware", Build.MODEL, theme) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(16.dp))
                        .background(OStatPalette.wellBg())
                        .padding(18.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text("Battery Pack Temp", color = cs.onSurfaceVariant, style = MaterialTheme.typography.labelMedium)
                        Text(
                            fmtTempPublic(t.batteryTempC, fahrenheit),
                            color = cs.onSurface,
                            style = MaterialTheme.typography.displaySmall.copy(fontFamily = FontFamily.Monospace)
                        )
                    }
                    Icon(
                        imageVector = Icons.Rounded.Thermostat,
                        contentDescription = "Temperature",
                        tint = thermCol,
                        modifier = Modifier.size(40.dp)
                    )
                }
                InfoRow("PowerManager Envelope", t.thermalStatus, theme)
                InfoRow("Thermal Headroom", "${(100 - (t.thermalFrac * 100).toInt()).coerceIn(0, 100)}%", theme)
                InfoRow("Battery Health", t.batteryHealthLabel, theme)
                InfoRow("Power Source", if (t.batteryCharging) "Charging / AC" else "Battery", theme)
                t.cpuFreqMhz?.let { mhz ->
                    InfoRow("CPU Clock", String.format(Locale.US, "%.2f GHz", mhz / 1000.0), theme)
                }
                InfoRow("Logical Cores", "${t.cpuCores} cores", theme)
                InfoRow("Session Uptime", fmtUptimePublic(t.uptimeSecs), theme)
            }

            GlassCardBox("SoC Thermal Monitor", "PowerManager", theme) {
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.Top) {
                    Icon(
                        imageVector = Icons.Rounded.VerifiedUser,
                        contentDescription = null,
                        tint = posCol,
                        modifier = Modifier.size(22.dp)
                    )
                    Text(
                        "Android reports calibrated SoC thermal pressure states alongside the battery pack thermistor with zero elevated permissions required.",
                        color = cs.onSurfaceVariant,
                        style = MaterialTheme.typography.bodyMedium
                    )
                }
            }
        }
    )
}

// ---------------------------------------------------------------------------
// 4. Calm Power & Battery Content
// ---------------------------------------------------------------------------

@Composable
private fun PowerBentoContent(
    t: MobileTelemetry,
    theme: GlassTheme,
    fahrenheit: Boolean,
) {
    val ui = rememberUiTokens()
    val cs = MaterialTheme.colorScheme
    val batCol = when {
        t.batteryPct < 20.0 -> OStatPalette.critical()
        t.batteryPct < 45.0 -> OStatPalette.warning()
        else -> OStatPalette.positive()
    }

    BentoRow(
        left = {
            GlassCardBox("Battery & Charge", if (t.batteryCharging) "Charging" else "On Battery", theme) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(22.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    RingGaugeBox(
                        frac = t.batteryPct / 100.0,
                        label = if (t.batteryCharging) "Chg" else "Bat",
                        value = "${t.batteryPct.toInt()}%",
                        tint = batCol,
                        theme = theme,
                        sizeDp = ui.ringLg
                    )
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(
                            "${t.batteryPct.toInt()}%",
                            color = cs.onSurface,
                            style = MaterialTheme.typography.displaySmall.copy(fontFamily = FontFamily.Monospace)
                        )
                        Surface(
                            shape = RoundedCornerShape(99.dp),
                            color = batCol.copy(alpha = 0.16f)
                        ) {
                            Text(
                                if (t.batteryCharging) "Charging · AC Power" else "Discharging · ${t.batteryHealthLabel}",
                                color = batCol,
                                style = MaterialTheme.typography.labelLarge,
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp)
                            )
                        }
                        Text(
                            "Pack ${fmtTempPublic(t.batteryTempC, fahrenheit)} · ${if (t.batteryVoltageV > 0.5) "${"%.2f".format(t.batteryVoltageV)} V" else "Nominal V"}",
                            color = cs.onSurfaceVariant,
                            style = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace)
                        )
                    }
                }

                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(12.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .background(OStatPalette.wellBg())
                ) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth((t.batteryPct / 100.0).toFloat().coerceIn(0.03f, 1f))
                            .fillMaxHeight()
                            .clip(RoundedCornerShape(6.dp))
                            .background(batCol)
                    )
                }
            }

            GlassCardBox("Energy Context", t.healthGrade, theme) {
                InfoRow("Active CPU Load", "${"%.1f".format(t.cpuTotalPct)}% (${t.cpuCores} cores)", theme)
                InfoRow("Memory Pressure", "${t.memPct.toInt()}% (${t.memPressureLevel})", theme)
                InfoRow("Thermal Envelope", t.thermalStatus, theme)
                InfoRow("Session Uptime", fmtUptimePublic(t.uptimeSecs), theme)
            }
        },
        right = {
            GlassCardBox("Cell Diagnostics", t.batteryTech, theme) {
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

// ---------------------------------------------------------------------------
// 5. Consolidated Environment Hub (Weather | Sky & Clocks)
// ---------------------------------------------------------------------------

@Composable
fun EnvironmentHubSection(
    t: MobileTelemetry,
    w: WeatherState,
    theme: GlassTheme,
    fahrenheit: Boolean,
    section: Int,
    onSectionChange: (Int) -> Unit,
) {
    val ui = rememberUiTokens()
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = ui.outerPadH, vertical = ui.outerPadV),
        verticalArrangement = Arrangement.spacedBy(ui.sectionGap)
    ) {
        OStatSegmentedBar(
            items = listOf(0 to "Weather", 1 to "Sky & Clocks"),
            selectedId = section,
            onSelect = onSectionChange,
            icons = mapOf(
                0 to Icons.Rounded.WbSunny,
                1 to Icons.Rounded.NightsStay,
            )
        )

        if (section == 0) {
            WeatherBentoContent(t, w, theme, fahrenheit)
        } else {
            AstronomyBentoContent(t, w, theme)
        }

        Spacer(Modifier.height(12.dp))
    }
}

@Composable
private fun WeatherBentoContent(
    t: MobileTelemetry,
    w: WeatherState,
    theme: GlassTheme,
    fahrenheit: Boolean,
) {
    val cs = MaterialTheme.colorScheme
    val tint = weatherTintColor(w.weatherCode, w.isDay)
    val dateFmt = remember { SimpleDateFormat("EEE, MMM d", Locale.getDefault()) }

    BentoRow(
        leftWeight = 0.95f,
        rightWeight = 1.05f,
        left = {
            GlassCardBox(
                title = if (w.available) w.city else "Local Weather",
                trailing = dateFmt.format(Date()),
                theme = theme
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(20.dp)
                ) {
                    Box(
                        modifier = Modifier
                            .size(80.dp)
                            .clip(CircleShape)
                            .background(tint.copy(alpha = 0.16f)),
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(
                            imageVector = weatherIconVector(w.weatherCode, w.isDay),
                            contentDescription = w.condition,
                            tint = tint,
                            modifier = Modifier.size(46.dp)
                        )
                    }
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Text(
                            if (w.available) fmtTempPublic(w.tempC, fahrenheit) else "--°",
                            color = cs.onSurface,
                            style = MaterialTheme.typography.displaySmall.copy(fontSize = 46.sp, fontFamily = FontFamily.Monospace)
                        )
                        Text(
                            w.condition,
                            color = tint,
                            style = MaterialTheme.typography.titleMedium
                        )
                        if (w.available) {
                            Text(
                                "H ${fmtTempPublic(w.highC, fahrenheit)} · L ${fmtTempPublic(w.lowC, fahrenheit)} · Feels ${fmtTempPublic(w.feelsLikeC, fahrenheit)}",
                                color = cs.onSurfaceVariant,
                                style = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace)
                            )
                        }
                    }
                }
            }

            GlassCardBox("Atmospheric Telemetry", "Open-Meteo", theme) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    AtmoKpiTile("Humidity", "${w.humidity}%", Icons.Rounded.WaterDrop, OStatPalette.info(), Modifier.weight(1f))
                    AtmoKpiTile("Wind", "${"%.0f".format(w.windKmh)} km/h", Icons.Rounded.Air, OStatPalette.positive(), Modifier.weight(1f))
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    AtmoKpiTile("Pressure", "${w.pressureHpa.toInt()} hPa", Icons.Rounded.Compress, cs.primary, Modifier.weight(1f))
                    AtmoKpiTile("UV Max", "${"%.1f".format(w.uvIndexMax)}", Icons.Rounded.WbSunny, OStatPalette.warning(), Modifier.weight(1f))
                }
            }
        },
        right = {
            GlassCardBox("Hourly Outlook", "Next ${max(6, w.hourly.size)}h", theme) {
                if (w.hourly.isEmpty()) {
                    Text("Syncing hourly forecast…", color = cs.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
                } else {
                    Row(
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        w.hourly.forEach { hr ->
                            Column(
                                modifier = Modifier
                                    .widthIn(min = 76.dp)
                                    .clip(RoundedCornerShape(16.dp))
                                    .background(OStatPalette.wellBg())
                                    .padding(vertical = 12.dp, horizontal = 10.dp),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(8.dp)
                            ) {
                                Text(hr.hourLabel, color = cs.onSurfaceVariant, style = MaterialTheme.typography.labelMedium.copy(fontFamily = FontFamily.Monospace))
                                Icon(
                                    imageVector = weatherIconVector(hr.weatherCode, true),
                                    contentDescription = null,
                                    tint = weatherTintColor(hr.weatherCode, true),
                                    modifier = Modifier.size(24.dp)
                                )
                                Text(
                                    fmtTempPublic(hr.tempC, fahrenheit),
                                    color = cs.onSurface,
                                    style = MaterialTheme.typography.titleSmall.copy(fontFamily = FontFamily.Monospace)
                                )
                            }
                        }
                    }
                }
            }

            GlassCardBox("5-Day Forecast", w.city, theme) {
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
                                .clip(RoundedCornerShape(14.dp))
                                .background(OStatPalette.wellBg())
                                .padding(horizontal = 14.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            Text(
                                d.dayLabel,
                                color = cs.onSurface,
                                style = MaterialTheme.typography.titleSmall,
                                maxLines = 1,
                                modifier = Modifier.widthIn(min = 54.dp)
                            )
                            Icon(
                                imageVector = weatherIconVector(d.weatherCode, true),
                                contentDescription = null,
                                tint = weatherTintColor(d.weatherCode, true),
                                modifier = Modifier.size(22.dp)
                            )
                            Text(
                                fmtTempPublic(d.lowC, fahrenheit),
                                color = cs.onSurfaceVariant,
                                style = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace),
                                textAlign = TextAlign.End,
                                modifier = Modifier.widthIn(min = 38.dp)
                            )
                            val startFrac = ((d.lowC - minAll) / (maxAll - minAll)).toFloat().coerceIn(0f, 0.9f)
                            val endFrac = ((d.highC - minAll) / (maxAll - minAll)).toFloat().coerceIn(startFrac + 0.08f, 1f)
                            val wellCol = cs.surfaceContainerHighest
                            Canvas(Modifier.weight(1f).height(8.dp)) {
                                drawRoundRect(color = wellCol, size = size, cornerRadius = CornerRadius(4f, 4f))
                                val x0 = startFrac * size.width
                                val x1 = endFrac * size.width
                                drawRoundRect(
                                    brush = Brush.horizontalGradient(listOf(Color(0xFF5CAEE8), Color(0xFFEAB85E))),
                                    topLeft = Offset(x0, 0f),
                                    size = Size(max(8f, x1 - x0), size.height),
                                    cornerRadius = CornerRadius(4f, 4f)
                                )
                            }
                            Text(
                                fmtTempPublic(d.highC, fahrenheit),
                                color = cs.onSurface,
                                style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.SemiBold, fontFamily = FontFamily.Monospace),
                                textAlign = TextAlign.End,
                                modifier = Modifier.widthIn(min = 38.dp)
                            )
                        }
                    }
                }
            }
        }
    )
}

@Composable
private fun AtmoKpiTile(
    label: String,
    value: String,
    icon: ImageVector,
    tint: Color,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(16.dp))
            .background(OStatPalette.wellBg())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Icon(icon, contentDescription = null, tint = tint, modifier = Modifier.size(18.dp))
            Text(label, color = cs.onSurfaceVariant, style = MaterialTheme.typography.labelMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Text(
            value,
            color = cs.onSurface,
            style = MaterialTheme.typography.headlineSmall.copy(fontFamily = FontFamily.Monospace, fontFeatureSettings = "tnum"),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
    }
}

@Composable
private fun AstronomyBentoContent(
    t: MobileTelemetry,
    w: WeatherState,
    theme: GlassTheme,
) {
    val cs = MaterialTheme.colorScheme
    val p = ((t.moonPhase % 1.0) + 1.0) % 1.0
    val illuminationPct = ((1.0 - cos(2.0 * Math.PI * p)) * 50.0).toInt().coerceIn(0, 100)
    val lunarAgeDays = p * 29.53
    val daysToFull = if (p <= 0.5) (0.5 - p) * 29.53 else (1.5 - p) * 29.53
    val daysToNew = (1.0 - p) * 29.53
    val riseStr = w.sunrise.ifBlank { t.sunrise }
    val setStr = w.sunset.ifBlank { t.sunset }

    val cal = Calendar.getInstance()
    val nowMin = cal.get(Calendar.HOUR_OF_DAY) * 60 + cal.get(Calendar.MINUTE)
    val sunProg = ((nowMin - 420) / 660.0).coerceIn(0.0, 1.0).toFloat()

    val hmsFmt = remember { SimpleDateFormat("HH:mm:ss", Locale.getDefault()) }
    val fullDateFmt = remember { SimpleDateFormat("EEEE, MMMM d, yyyy", Locale.getDefault()) }
    val tzFormatters = remember {
        listOf(
            "UTC" to "UTC",
            "New York" to "America/New_York",
            "London" to "Europe/London",
            "Tokyo" to "Asia/Tokyo",
        ).map { (city, tzId) ->
            city to SimpleDateFormat("HH:mm", Locale.US).apply { timeZone = TimeZone.getTimeZone(tzId) }
        }
    }

    BentoRow(
        leftWeight = 0.95f,
        rightWeight = 1.05f,
        left = {
            GlassCardBox("Lunar Phase", "$illuminationPct% illuminated", theme) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(22.dp)
                ) {
                    Canvas(Modifier.size(128.dp)) {
                        val r = size.minDimension * 0.44f
                        val cx = size.width * 0.5f
                        val cy = size.height * 0.5f
                        drawCircle(Color(0xFFFAE69E).copy(alpha = 0.14f), r * 1.14f, Offset(cx, cy))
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
                        Text(t.moonName, color = cs.onSurface, style = MaterialTheme.typography.headlineSmall)
                        Text(
                            "$illuminationPct% Lit",
                            color = OStatPalette.warning(),
                            style = MaterialTheme.typography.titleMedium.copy(fontFamily = FontFamily.Monospace)
                        )
                        Text(
                            "Day ${"%.1f".format(lunarAgeDays)} of 29.5",
                            color = cs.onSurfaceVariant,
                            style = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace)
                        )
                    }
                }
                InfoRow("Cycle Progress", "${(p * 100).toInt()}%", theme)
                InfoRow("Next Full Moon", "in ${"%.1f".format(daysToFull)} days", theme)
                InfoRow("Next New Moon", "in ${"%.1f".format(daysToNew)} days", theme)
            }
        },
        right = {
            GlassCardBox("Solar Trajectory", w.city.ifBlank { "Local Horizon" }, theme) {
                val horizonCol = cs.outlineVariant
                Canvas(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(126.dp)
                        .clip(RoundedCornerShape(16.dp))
                        .background(OStatPalette.wellBg())
                ) {
                    val padX = 28.dp.toPx()
                    val horizonY = size.height * 0.78f
                    val arcW = max(20f, size.width - padX * 2f)
                    val arcPeak = size.height * 0.62f

                    drawLine(
                        color = horizonCol,
                        start = Offset(padX * 0.5f, horizonY),
                        end = Offset(size.width - padX * 0.5f, horizonY),
                        strokeWidth = 2f
                    )
                    val arc = Path()
                    val steps = 40
                    for (i in 0..steps) {
                        val f = i / steps.toFloat()
                        val x = padX + f * arcW
                        val y = horizonY - (sin(f * Math.PI).toFloat() * arcPeak)
                        if (i == 0) arc.moveTo(x, y) else arc.lineTo(x, y)
                    }
                    drawPath(arc, color = Color(0xFFEAB85E).copy(alpha = 0.55f), style = Stroke(3.dp.toPx(), cap = StrokeCap.Round))

                    val sx = padX + sunProg * arcW
                    val sy = horizonY - (sin(sunProg * Math.PI).toFloat() * arcPeak)
                    drawCircle(Color(0xFFEAB85E).copy(alpha = 0.25f), 18.dp.toPx(), Offset(sx, sy))
                    drawCircle(Color(0xFFEAB85E), 8.dp.toPx(), Offset(sx, sy))
                    drawCircle(Color.White, 3.5.dp.toPx(), Offset(sx, sy))
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Column {
                        Text("Sunrise", color = cs.onSurfaceVariant, style = MaterialTheme.typography.labelMedium)
                        Text(riseStr, color = OStatPalette.warning(), style = MaterialTheme.typography.titleMedium.copy(fontFamily = FontFamily.Monospace))
                    }
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        Text("Elevation", color = cs.onSurfaceVariant, style = MaterialTheme.typography.labelMedium)
                        Text("${(sin(sunProg * Math.PI) * 100).toInt()}%", color = cs.onSurface, style = MaterialTheme.typography.titleMedium.copy(fontFamily = FontFamily.Monospace))
                    }
                    Column(horizontalAlignment = Alignment.End) {
                        Text("Sunset", color = cs.onSurfaceVariant, style = MaterialTheme.typography.labelMedium)
                        Text(setStr, color = Color(0xFFE88C5A), style = MaterialTheme.typography.titleMedium.copy(fontFamily = FontFamily.Monospace))
                    }
                }
            }

            val now = Date()
            GlassCardBox("World Clocks", TimeZone.getDefault().getDisplayName(false, TimeZone.SHORT), theme) {
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(
                        hmsFmt.format(now),
                        color = cs.onSurface,
                        style = MaterialTheme.typography.displaySmall.copy(fontFamily = FontFamily.Monospace)
                    )
                    Text(
                        fullDateFmt.format(now),
                        color = cs.onSurfaceVariant,
                        style = MaterialTheme.typography.bodyMedium
                    )
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    tzFormatters.forEach { (city, fmt) ->
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(14.dp))
                                .background(OStatPalette.wellBg())
                                .padding(vertical = 12.dp, horizontal = 8.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            Text(city, color = cs.onSurfaceVariant, style = MaterialTheme.typography.labelMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text(fmt.format(now), color = cs.onSurface, style = MaterialTheme.typography.titleMedium.copy(fontFamily = FontFamily.Monospace), maxLines = 1)
                        }
                    }
                }
            }
        }
    )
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
