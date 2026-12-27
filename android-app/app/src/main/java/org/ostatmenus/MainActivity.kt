package org.ostatmenus

import android.app.ActivityManager
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Color as AndroidColor
import android.net.TrafficStats
import android.os.BatteryManager
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.os.PowerManager
import android.os.StatFs
import android.os.SystemClock
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.pager.VerticalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.text.SimpleDateFormat
import java.util.*
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

// ---------------------------------------------------------------------------
// Themes & Telemetry Models
// ---------------------------------------------------------------------------

enum class GlassTheme(
    val label: String,
    val isLight: Boolean,
    val bgTop: Color,
    val bgBot: Color,
    val accent: Color,
    val secondary: Color,
    val cardBg: Color,
    val border: Color,
    val textPrimary: Color,
    val textSecondary: Color,
) {
    LiquidGlassDark(
        "Liquid Glass Dark", false,
        Color(0xFF0D1224), Color(0xFF170F29),
        Color(0xFF668FFF), Color(0xFFEB669E),
        Color(0x90161C30), Color(0x38D6E6FF),
        Color(0xFFFCFDFF), Color(0xFFB5C4E0),
    ),
    LiquidGlassLight(
        "Liquid Glass Light", true,
        Color(0xFFE3EDFC), Color(0xFFF0F2FC),
        Color(0xFF296BEB), Color(0xFFE04D87),
        Color(0xB8FFFFFF), Color(0xCCFFFFFF),
        Color(0xFF141A29), Color(0xFF52617A),
    ),
    MidnightOled(
        "Midnight OLED", false,
        Color(0xFF030308), Color(0xFF080A12),
        Color(0xFF668FFF), Color(0xFFEB669E),
        Color(0xA60B0E17), Color(0x30C8DCFF),
        Color(0xFFFFFFFF), Color(0xFFA0AEC8),
    ),
    NordFrost(
        "Nord Frost", false,
        Color(0xFF1C2636), Color(0xFF263345),
        Color(0xFF88C0D0), Color(0xFFBF616A),
        Color(0x902E3440), Color(0x4088C0D0),
        Color(0xFFECEFF4), Color(0xFFD8DEE9),
    ),
    SunsetGlass(
        "Sunset Glass", false,
        Color(0xFF260F21), Color(0xFF140D29),
        Color(0xFFFA8F5C), Color(0xFFF55C94),
        Color(0x90291426), Color(0x40FFB08C),
        Color(0xFFFFF8F2), Color(0xFFE3B8C8),
    )
}

data class InsightRow(
    val severity: String,
    val category: String,
    val title: String,
    val detail: String,
)

data class ProcessRow(
    val pid: Int,
    val name: String,
    val cpuPct: Double,
    val memoryBytes: Long,
    val virtualBytes: Long,
    val threads: Int,
    val cpuTimeSecs: Double,
    val state: String,
)

data class MobileTelemetry(
    val cpuTotalPct: Double = 0.0,
    val cpuUserPct: Double = 0.0,
    val cpuSysPct: Double = 0.0,
    val cpuCores: Int = Runtime.getRuntime().availableProcessors(),
    val cpuFreqMhz: Double? = null,
    val coreValues: List<Double> = emptyList(),
    val memUsedBytes: Long = 0L,
    val memTotalBytes: Long = 1L,
    val memPct: Double = 0.0,
    val memAppBytes: Long = 0L,
    val memWiredBytes: Long = 0L,
    val memCachedBytes: Long = 0L,
    val memCompressedBytes: Long = 0L,
    val memSwapUsedBytes: Long = 0L,
    val memSwapTotalBytes: Long = 0L,
    val memSwapFreeBytes: Long = 0L,
    val memPressurePct: Double = 0.0,
    val memPressureLevel: String = "Normal",
    val memPageinsPerSec: Double = 0.0,
    val memPageoutsPerSec: Double = 0.0,
    val memPageinsTotal: Long = 0L,
    val memPageoutsTotal: Long = 0L,
    val memThresholdBytes: Long = 0L,
    val memLowMemory: Boolean = false,
    val memSeries: List<Pair<Double, Double>> = emptyList(),
    val storageUsedBytes: Long = 0L,
    val storageTotalBytes: Long = 1L,
    val storageFreeBytes: Long = 0L,
    val storagePct: Double = 0.0,
    val netRxBps: Double = 0.0,
    val netTxBps: Double = 0.0,
    val netTotalRx: Long = 0L,
    val netTotalTx: Long = 0L,
    val tcpEstablished: Int = 0,
    val tcpListen: Int = 0,
    val udpSockets: Int = 0,
    val batteryPct: Double = 100.0,
    val batteryCharging: Boolean = false,
    val batteryTempC: Double = 28.0,
    val batteryHealthLabel: String = "Good",
    val batteryVoltageV: Double = 0.0,
    val batteryTech: String = "Li-ion",
    val batteryCycles: Int? = null,
    val batteryHealthPct: Double? = null,
    val thermalStatus: String = "Nominal",
    val thermalFrac: Double = 0.25,
    val uptimeSecs: Long = 0L,
    val moonPhase: Double = 0.5,
    val moonName: String = "Full Moon",
    val sunrise: String = "--",
    val sunset: String = "--",
    val healthScore: Int = 100,
    val healthGrade: String = "Optimal",
    val bottleneck: String = "Balanced",
    val insights: List<InsightRow> = emptyList(),
    val cpuSeries: List<Pair<Double, Double>> = emptyList(),
    val netSeries: List<Pair<Double, Double>> = emptyList(),
    val totalProcesses: Int = 0,
    val totalThreads: Int = 0,
    val processes: List<ProcessRow> = emptyList(),
    val processMode: String = "sandbox",
    val rustEngineActive: Boolean = false,
)

data class WeatherState(
    val available: Boolean = false,
    val city: String = "Local",
    val tempC: Double = 0.0,
    val condition: String = "Loading...",
    val highC: Double = 0.0,
    val lowC: Double = 0.0,
    val humidity: Int = 0,
)

enum class NavTab(val title: String) {
    Overview("Overview"),
    Cpu("CPU"),
    Memory("Memory"),
    Storage("Storage"),
    Network("Network"),
    Thermal("Thermal"),
    Power("Power"),
    Weather("Weather"),
    Astronomy("Sky"),
    Settings("Settings")
}

// ---------------------------------------------------------------------------
// Activity
// ---------------------------------------------------------------------------

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(AndroidColor.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(AndroidColor.TRANSPARENT)
        )
        OStatBridge.safeInit(filesDir.absolutePath + "/history.sqlite")
        PowerPrivilegeBridge.registerListeners()
        setContent {
            OStatMenusAndroidApp(this)
        }
    }

    override fun onDestroy() {
        PowerPrivilegeBridge.unregisterListeners()
        super.onDestroy()
    }
}

@Composable
fun OStatMenusAndroidApp(activity: ComponentActivity) {
    val context: Context = activity
    var theme by remember { mutableStateOf(GlassTheme.LiquidGlassDark) }
    var fahrenheit by remember { mutableStateOf(false) }
    var tab by remember { mutableStateOf(NavTab.Overview) }
    var timeframe by remember { mutableStateOf("Live") }
    var telemetry by remember { mutableStateOf(MobileTelemetry()) }
    var weather by remember { mutableStateOf(WeatherState()) }

    SideEffect {
        val barStyle = if (theme.isLight) {
            SystemBarStyle.light(AndroidColor.TRANSPARENT, AndroidColor.TRANSPARENT)
        } else {
            SystemBarStyle.dark(AndroidColor.TRANSPARENT)
        }
        activity.enableEdgeToEdge(statusBarStyle = barStyle, navigationBarStyle = barStyle)
    }

    val cpuHist = remember { mutableStateListOf<Pair<Double, Double>>() }
    val memHist = remember { mutableStateListOf<Pair<Double, Double>>() }
    val netHist = remember { mutableStateListOf<Pair<Double, Double>>() }
    var prevRx by remember { mutableLongStateOf(TrafficStats.getTotalRxBytes().coerceAtLeast(0)) }
    var prevTx by remember { mutableLongStateOf(TrafficStats.getTotalTxBytes().coerceAtLeast(0)) }
    var prevMs by remember { mutableLongStateOf(SystemClock.elapsedRealtime()) }

    // Live 2s telemetry loop combining Rust JNI engine + Android hardware APIs
    LaunchedEffect(Unit) {
        while (true) {
            val snap = withContext(Dispatchers.IO) {
                val nowMs = SystemClock.elapsedRealtime()
                val dt = max(0.25, (nowMs - prevMs) / 1000.0)
                val rxNow = TrafficStats.getTotalRxBytes().coerceAtLeast(0)
                val txNow = TrafficStats.getTotalTxBytes().coerceAtLeast(0)
                val rxBps = max(0.0, (rxNow - prevRx) / dt)
                val txBps = max(0.0, (txNow - prevTx) / dt)
                prevRx = rxNow; prevTx = txNow; prevMs = nowMs

                // Native Android Memory / Storage / Battery / Thermal
                val am = context.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
                val mi = ActivityManager.MemoryInfo()
                am.getMemoryInfo(mi)
                val memTot = max(1L, mi.totalMem)
                val memUsed = max(0L, memTot - mi.availMem)
                val memThresh = mi.threshold.coerceAtLeast(0L)
                val memLow = mi.lowMemory

                val statFs = StatFs(Environment.getDataDirectory().path)
                val sTot = max(1L, statFs.totalBytes)
                val sFree = statFs.availableBytes
                val sUsed = max(0L, sTot - sFree)

                val batIntent = context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
                val lvl = batIntent?.getIntExtra(BatteryManager.EXTRA_LEVEL, 100) ?: 100
                val sc = batIntent?.getIntExtra(BatteryManager.EXTRA_SCALE, 100) ?: 100
                val batPct = (lvl * 100.0 / max(1, sc)).coerceIn(0.0, 100.0)
                val batStatus = batIntent?.getIntExtra(BatteryManager.EXTRA_STATUS, -1) ?: -1
                val charging = batStatus == BatteryManager.BATTERY_STATUS_CHARGING ||
                    batStatus == BatteryManager.BATTERY_STATUS_FULL
                val batTempC = (batIntent?.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 280) ?: 280) / 10.0
                val batVoltageV = (batIntent?.getIntExtra(BatteryManager.EXTRA_VOLTAGE, 0) ?: 0) / 1000.0
                val batTech = batIntent?.getStringExtra(BatteryManager.EXTRA_TECHNOLOGY) ?: "Li-ion"
                val batHealthLbl = when (batIntent?.getIntExtra(BatteryManager.EXTRA_HEALTH, BatteryManager.BATTERY_HEALTH_GOOD)) {
                    BatteryManager.BATTERY_HEALTH_GOOD -> "Good"
                    BatteryManager.BATTERY_HEALTH_OVERHEAT -> "Overheat"
                    BatteryManager.BATTERY_HEALTH_DEAD -> "Dead"
                    BatteryManager.BATTERY_HEALTH_OVER_VOLTAGE -> "Over Voltage"
                    BatteryManager.BATTERY_HEALTH_COLD -> "Cold"
                    else -> "Good"
                }
                var batCycles: Int? = if (Build.VERSION.SDK_INT >= 34) {
                    val c = batIntent?.getIntExtra("android.os.extra.CYCLE_COUNT", -1) ?: -1
                    if (c >= 0) c else null
                } else null
                var batHealthPct: Double? = null

                val pm = context.getSystemService(Context.POWER_SERVICE) as PowerManager
                val (thermLabel, thermFrac) = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    when (pm.currentThermalStatus) {
                        PowerManager.THERMAL_STATUS_NONE -> "Nominal" to 0.22
                        PowerManager.THERMAL_STATUS_LIGHT -> "Light" to 0.40
                        PowerManager.THERMAL_STATUS_MODERATE -> "Moderate" to 0.60
                        PowerManager.THERMAL_STATUS_SEVERE -> "Severe" to 0.80
                        else -> "Critical" to 0.96
                    }
                } else {
                    "Nominal" to 0.25
                }

                // Pure-Rust JNI snapshot enrichment
                var cpuTot = 0.0
                var cpuU = 0.0
                var cpuS = 0.0
                var cpuFreq: Double? = null
                var cores = emptyList<Double>()
                var moonPhase = 0.5
                var moonName = "Full Moon"
                var sunrise = "--"
                var sunset = "--"
                var tcpEst = 0
                var tcpLis = 0
                var udpCnt = 0
                var hScore = 100
                var hGrade = "Optimal"
                var bottleneck = "Balanced"
                var insList = emptyList<InsightRow>()
                var totalProcs = 0
                var totalThrs = 0
                var procRows = emptyList<ProcessRow>()
                var memApp = 0L
                var memWired = 0L
                var memCached = 0L
                var memComp = 0L
                var memSwapUsed = 0L
                var memSwapTot = 0L
                var memSwapFree = 0L
                var memPressPct = (memUsed * 100.0 / memTot) * 0.72
                var memPressLvl = if (memPressPct >= 85.0) "Critical" else if (memPressPct >= 65.0) "Warning" else "Normal"
                var memPginRate = 0.0
                var memPgoutRate = 0.0
                var memPginTot = 0L
                var memPgoutTot = 0L
                val rawJson = OStatBridge.safeSampleJson()
                if (rawJson != null) {
                    try {
                        val root = JSONObject(rawJson)
                        val s = root.optJSONObject("snapshot")
                        val memObj = s?.optJSONObject("memory")
                        if (memObj != null) {
                            memApp = memObj.optLong("app_bytes", 0L)
                            memWired = memObj.optLong("wired_bytes", 0L)
                            memCached = memObj.optLong("cached_files_bytes", 0L)
                            memComp = memObj.optLong("compressed_bytes", 0L)
                            memSwapUsed = memObj.optLong("swap_used_bytes", 0L)
                            memSwapTot = memObj.optLong("swap_total_bytes", 0L)
                            memSwapFree = memObj.optLong("swap_free_bytes", 0L)
                            memPressPct = memObj.optDouble("pressure_pct", memPressPct)
                            memPressLvl = memObj.optString("pressure_level", memPressLvl).ifBlank { memPressLvl }
                            memPginRate = memObj.optDouble("pageins_per_sec", 0.0)
                            memPgoutRate = memObj.optDouble("pageouts_per_sec", 0.0)
                            memPginTot = memObj.optLong("pageins", 0L)
                            memPgoutTot = memObj.optLong("pageouts", 0L)
                        }
                        val cpu = s?.optJSONObject("cpu")
                        if (cpu != null) {
                            cpuTot = cpu.optDouble("total_pct", 0.0)
                            cpuU = cpu.optDouble("user_pct", 0.0)
                            cpuS = cpu.optDouble("system_pct", 0.0)
                            if (!cpu.isNull("frequency_mhz")) {
                                cpuFreq = cpu.optDouble("frequency_mhz", 0.0).takeIf { it > 100.0 }
                            }
                            val arr = cpu.optJSONArray("cores")
                            if (arr != null) {
                                cores = (0 until arr.length()).map {
                                    arr.getJSONObject(it).optDouble("total_pct", 0.0)
                                }
                            }
                        }
                        val procsObj = s?.optJSONObject("processes")
                        if (procsObj != null) {
                            totalProcs = procsObj.optInt("total_processes", 0)
                            totalThrs = procsObj.optInt("total_threads", 0)
                            val pArr = procsObj.optJSONArray("top_cpu")
                            if (pArr != null) {
                                procRows = (0 until pArr.length()).map { idx ->
                                    val po = pArr.getJSONObject(idx)
                                    ProcessRow(
                                        pid = po.optInt("pid"),
                                        name = po.optString("name"),
                                        cpuPct = po.optDouble("cpu_pct"),
                                        memoryBytes = po.optLong("memory_bytes"),
                                        virtualBytes = po.optLong("virtual_bytes"),
                                        threads = po.optInt("threads", 1),
                                        cpuTimeSecs = po.optDouble("cpu_time_secs"),
                                        state = po.optString("state", "Running"),
                                    )
                                }
                            }
                        }
                        val netObj = s?.optJSONObject("network")?.optJSONObject("sockets")
                        if (netObj != null) {
                            tcpEst = netObj.optInt("tcp_established", 0)
                            tcpLis = netObj.optInt("tcp_listen", 0)
                            udpCnt = netObj.optInt("udp_sockets", 0)
                        }
                        val astro = s?.optJSONObject("astronomy")
                        if (astro != null) {
                            moonPhase = astro.optDouble("moon_phase", 0.5)
                            moonName = astro.optString("moon_phase_name", "Moon")
                            sunrise = astro.optString("sunrise", "--")
                            sunset = astro.optString("sunset", "--")
                        }
                        val insObj = s?.optJSONObject("insights")
                        if (insObj != null) {
                            hScore = insObj.optInt("health_score", 100)
                            hGrade = insObj.optString("grade", "Optimal")
                            bottleneck = insObj.optString("bottleneck", "Balanced")
                            val farr = insObj.optJSONArray("findings")
                            if (farr != null) {
                                insList = (0 until farr.length()).map { idx ->
                                    val o = farr.getJSONObject(idx)
                                    InsightRow(
                                        severity = o.optString("severity", "Info"),
                                        category = o.optString("category", "System"),
                                        title = o.optString("title", ""),
                                        detail = o.optString("detail", ""),
                                    )
                                }
                            }
                        }
                    } catch (_: Throwable) {}
                }

                val powerProcs = AndroidPowerTelemetry.collectProcesses(
                    ctx = context,
                    rustSelfRows = procRows,
                    rustTotalProcs = totalProcs,
                    rustTotalThreads = totalThrs
                )

                MobileTelemetry(
                    cpuTotalPct = cpuTot,
                    cpuUserPct = cpuU,
                    cpuSysPct = cpuS,
                    cpuFreqMhz = cpuFreq,
                    coreValues = cores,
                    memUsedBytes = memUsed,
                    memTotalBytes = memTot,
                    memPct = memUsed * 100.0 / memTot,
                    memAppBytes = if (memApp > 0L) memApp else max(0L, memUsed - memWired),
                    memWiredBytes = memWired,
                    memCachedBytes = memCached,
                    memCompressedBytes = memComp,
                    memSwapUsedBytes = memSwapUsed,
                    memSwapTotalBytes = memSwapTot,
                    memSwapFreeBytes = memSwapFree,
                    memPressurePct = memPressPct,
                    memPressureLevel = memPressLvl,
                    memPageinsPerSec = memPginRate,
                    memPageoutsPerSec = memPgoutRate,
                    memPageinsTotal = memPginTot,
                    memPageoutsTotal = memPgoutTot,
                    memThresholdBytes = memThresh,
                    memLowMemory = memLow,
                    storageUsedBytes = sUsed,
                    storageTotalBytes = sTot,
                    storageFreeBytes = sFree,
                    storagePct = sUsed * 100.0 / sTot,
                    netRxBps = rxBps,
                    netTxBps = txBps,
                    netTotalRx = rxNow,
                    netTotalTx = txNow,
                    tcpEstablished = tcpEst,
                    tcpListen = tcpLis,
                    udpSockets = udpCnt,
                    batteryPct = batPct,
                    batteryCharging = charging,
                    batteryTempC = batTempC,
                    batteryHealthLabel = batHealthLbl,
                    batteryVoltageV = batVoltageV,
                    batteryTech = batTech,
                    batteryCycles = batCycles,
                    batteryHealthPct = batHealthPct,
                    thermalStatus = thermLabel,
                    thermalFrac = thermFrac,
                    uptimeSecs = SystemClock.elapsedRealtime() / 1000L,
                    moonPhase = moonPhase,
                    moonName = moonName,
                    sunrise = sunrise,
                    sunset = sunset,
                    healthScore = hScore,
                    healthGrade = hGrade,
                    bottleneck = bottleneck,
                    insights = insList,
                    totalProcesses = powerProcs.totalCount,
                    totalThreads = powerProcs.totalThreads,
                    processes = powerProcs.rows,
                    processMode = powerProcs.mode,
                    rustEngineActive = OStatBridge.isNativeLoaded,
                )
            }
            if (cpuHist.size >= 48) cpuHist.removeAt(0)
            cpuHist.add(snap.cpuUserPct to snap.cpuSysPct)
            if (memHist.size >= 48) memHist.removeAt(0)
            val appPct = (snap.memAppBytes * 100.0 / max(1L, snap.memTotalBytes)).coerceIn(0.0, 100.0)
            val wiredPct = (snap.memWiredBytes * 100.0 / max(1L, snap.memTotalBytes)).coerceIn(0.0, 100.0 - appPct)
            memHist.add(appPct to wiredPct)
            if (netHist.size >= 48) netHist.removeAt(0)
            netHist.add(snap.netRxBps to snap.netTxBps)
            telemetry = snap.copy(
                cpuSeries = cpuHist.toList(),
                memSeries = memHist.toList(),
                netSeries = netHist.toList()
            )
            delay(2000)
        }
    }

    // Background Open-Meteo weather fetch
    LaunchedEffect(Unit) {
        weather = withContext(Dispatchers.IO) { fetchAndroidWeather() }
    }

    val cfg = LocalConfiguration.current
    val screenWidthDp = cfg.screenWidthDp
    val isWatch = cfg.isScreenRound || screenWidthDp < 300
    val isTablet = !isWatch && screenWidthDp >= 700
    val overviewCols = when {
        screenWidthDp >= 1120 -> 3
        isTablet -> 2
        else -> 1
    }

    if (isWatch) {
        WearOsWatchDashboard(
            telemetry = telemetry,
            weather = weather,
            theme = theme,
            fahrenheit = fahrenheit,
            onCycleTheme = {
                val all = GlassTheme.entries
                theme = all[(all.indexOf(theme) + 1) % all.size]
            },
            onToggleUnit = { fahrenheit = !fahrenheit }
        )
        return
    }

    val ctx = androidx.compose.ui.platform.LocalContext.current
    val vpnStatus = remember(telemetry.netRxBps, telemetry.netTxBps, telemetry.netTotalRx) {
        AndroidPowerTelemetry.detectAndroidVpn(ctx)
    }

    val statusStrip: @Composable () -> Unit = {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(99.dp))
                .background(theme.cardBg)
                .border(1.dp, theme.border, RoundedCornerShape(99.dp))
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 12.dp, vertical = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(7.dp)
        ) {
            TickerChip("CPU", "${telemetry.cpuTotalPct.toInt()}%", tab == NavTab.Cpu, theme) { tab = NavTab.Cpu }
            TickerChip("MEM", "${telemetry.memPct.toInt()}%", tab == NavTab.Memory, theme) { tab = NavTab.Memory }
            TickerChip("SSD", "${telemetry.storagePct.toInt()}%", tab == NavTab.Storage, theme) { tab = NavTab.Storage }
            TickerChip("NET", "↓${fmtRate(telemetry.netRxBps)}", tab == NavTab.Network, theme) { tab = NavTab.Network }
            if (vpnStatus.active) {
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(99.dp))
                        .background(Color(0xFF2AD996).copy(alpha = 0.22f))
                        .border(1.dp, Color(0xFF2AD996).copy(alpha = 0.55f), RoundedCornerShape(99.dp))
                        .clickable { tab = NavTab.Network }
                        .padding(horizontal = 9.dp, vertical = 4.dp)
                ) {
                    Text(
                        "🔒 VPN · ${(vpnStatus.ifaceName ?: "ON").uppercase()}",
                        color = Color(0xFF2AD996),
                        fontSize = 10.sp,
                        fontWeight = FontWeight.ExtraBold,
                        fontFamily = FontFamily.Monospace,
                        maxLines = 1,
                        softWrap = false
                    )
                }
            }
            TickerChip("BAT", "${telemetry.batteryPct.toInt()}%", tab == NavTab.Power, theme) { tab = NavTab.Power }
            if (weather.available) {
                TickerChip(weather.city, fmtTemp(weather.tempC, fahrenheit), tab == NavTab.Weather, theme) { tab = NavTab.Weather }
            }
        }
    }

    val mainContent: @Composable () -> Unit = {
        when (tab) {
            NavTab.Overview -> {
                LazyVerticalGrid(
                    columns = GridCells.Fixed(overviewCols),
                    contentPadding = PaddingValues(14.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    item { InsightsGlassCard(telemetry, theme) }
                    item { FirstFiveMinutesTriageCard(theme) }
                    item { CpuGlassCard(telemetry, theme, timeframe, { timeframe = it }) { tab = NavTab.Cpu } }
                    item { MemoryGlassCard(telemetry, theme) { tab = NavTab.Memory } }
                    item { StorageGlassCard(telemetry, theme) { tab = NavTab.Storage } }
                    item { NetworkGlassCard(telemetry, theme) { tab = NavTab.Network } }
                    item { ThermalPowerGlassCard(telemetry, theme, fahrenheit) { tab = NavTab.Power } }
                    item { WeatherAstroGlassCard(telemetry, weather, theme, fahrenheit) { tab = NavTab.Weather } }
                }
            }
            NavTab.Settings -> {
                if (isTablet) {
                    Row(
                        modifier = Modifier
                            .fillMaxSize()
                            .verticalScroll(rememberScrollState())
                            .padding(14.dp),
                        horizontalArrangement = Arrangement.spacedBy(14.dp)
                    ) {
                        Box(Modifier.weight(1f)) {
                            GlassCardBox("LIQUID GLASS THEME", theme.label, theme) {
                                GlassTheme.entries.forEach { th ->
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clip(RoundedCornerShape(10.dp))
                                            .clickable { theme = th }
                                            .padding(vertical = 8.dp, horizontal = 6.dp),
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        Box(Modifier.size(12.dp).clip(CircleShape).background(th.accent))
                                        Spacer(Modifier.width(6.dp))
                                        Box(Modifier.size(12.dp).clip(CircleShape).background(th.secondary))
                                        Spacer(Modifier.width(10.dp))
                                        Text(th.label, color = theme.textPrimary, fontSize = 14.sp)
                                        Spacer(Modifier.weight(1f))
                                        if (theme == th) {
                                            Text("✓", color = theme.accent, fontWeight = FontWeight.Bold)
                                        }
                                    }
                                }
                            }
                        }
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                            if (BuildConfig.IS_POWER_EDITION) {
                                PowerPrivilegesCard(theme)
                            }
                            GlassCardBox("PREFERENCES", "Apache-2.0", theme) {
                                LanguageSelectorRow(theme)
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    Text("Use Fahrenheit (°F)", color = theme.textPrimary, fontSize = 14.sp)
                                    Spacer(Modifier.weight(1f))
                                    Switch(checked = fahrenheit, onCheckedChange = { fahrenheit = it })
                                }
                                InfoRow("Edition", "${BuildConfig.EDITION_NAME} Edition (${if (BuildConfig.IS_POWER_EDITION) "Sideload / Direct" else "Google Play"})", theme)
                                InfoRow("Rust JNI Core", if (telemetry.rustEngineActive) "Active (ostat_mobile)" else "Android Native", theme)
                                InfoRow("Device", "${Build.MANUFACTURER} ${Build.MODEL}", theme)
                                InfoRow("Android", "API ${Build.VERSION.SDK_INT} (${Build.VERSION.RELEASE})", theme)
                            }
                        }
                    }
                } else {
                    Column(
                        modifier = Modifier.verticalScroll(rememberScrollState()).padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        if (BuildConfig.IS_POWER_EDITION) {
                            PowerPrivilegesCard(theme)
                        }
                        GlassCardBox("LIQUID GLASS THEME", theme.label, theme) {
                            GlassTheme.entries.forEach { th ->
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(10.dp))
                                        .clickable { theme = th }
                                        .padding(vertical = 8.dp, horizontal = 6.dp),
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    Box(Modifier.size(12.dp).clip(CircleShape).background(th.accent))
                                    Spacer(Modifier.width(6.dp))
                                    Box(Modifier.size(12.dp).clip(CircleShape).background(th.secondary))
                                    Spacer(Modifier.width(10.dp))
                                    Text(th.label, color = theme.textPrimary, fontSize = 14.sp)
                                    Spacer(Modifier.weight(1f))
                                    if (theme == th) {
                                        Text("✓", color = theme.accent, fontWeight = FontWeight.Bold)
                                    }
                                }
                            }
                        }
                        GlassCardBox("PREFERENCES", "Apache-2.0", theme) {
                            LanguageSelectorRow(theme)
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text("Use Fahrenheit (°F)", color = theme.textPrimary, fontSize = 14.sp)
                                Spacer(Modifier.weight(1f))
                                Switch(checked = fahrenheit, onCheckedChange = { fahrenheit = it })
                            }
                            InfoRow("Edition", "${BuildConfig.EDITION_NAME} Edition (${if (BuildConfig.IS_POWER_EDITION) "Sideload / Direct" else "Google Play"})", theme)
                                InfoRow("Rust JNI Core", if (telemetry.rustEngineActive) "Active (ostat_mobile)" else "Android Native", theme)
                            InfoRow("Device", "${Build.MANUFACTURER} ${Build.MODEL}", theme)
                            InfoRow("Android", "API ${Build.VERSION.SDK_INT} (${Build.VERSION.RELEASE})", theme)
                        }
                    }
                }
            }
            NavTab.Cpu -> {
                if (isTablet) {
                    Row(
                        modifier = Modifier
                            .fillMaxSize()
                            .verticalScroll(rememberScrollState())
                            .padding(14.dp),
                        horizontalArrangement = Arrangement.spacedBy(14.dp)
                    ) {
                        Column(Modifier.weight(1.1f), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                            CpuGlassCard(telemetry, theme, timeframe, { timeframe = it })
                            PerCoreGlassCard(telemetry, theme)
                            SystemBenchmarkGlassCard(theme)
                            FirstFiveMinutesTriageCard(theme)
                        }
                        Box(Modifier.weight(0.9f)) {
                            ActivityMonitorGlassCard(telemetry, theme)
                        }
                    }
                } else {
                    Column(
                        modifier = Modifier.verticalScroll(rememberScrollState()).padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        CpuGlassCard(telemetry, theme, timeframe, { timeframe = it })
                        PerCoreGlassCard(telemetry, theme)
                        SystemBenchmarkGlassCard(theme)
                        FirstFiveMinutesTriageCard(theme)
                        ActivityMonitorGlassCard(telemetry, theme)
                    }
                }
            }
            else -> {
                Column(
                    modifier = Modifier
                        .verticalScroll(rememberScrollState())
                        .padding(14.dp)
                        .widthIn(max = 760.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    when (tab) {
                        NavTab.Memory -> AndroidMemorySection(telemetry, theme)
                        NavTab.Storage -> AndroidStorageSection(telemetry, theme)
                        NavTab.Network -> AndroidNetworkSection(telemetry, theme)
                        NavTab.Thermal, NavTab.Power -> ThermalPowerGlassCard(telemetry, theme, fahrenheit)
                        NavTab.Weather, NavTab.Astronomy -> WeatherAstroGlassCard(telemetry, weather, theme, fahrenheit)
                        else -> CpuGlassCard(telemetry, theme, timeframe, { timeframe = it })
                    }
                }
            }
        }
    }

    if (isTablet) {
        // Pixel Tablet / Large-Screen Split-Sidebar Liquid Glass Layout
        Row(
            modifier = Modifier
                .fillMaxSize()
                .background(Brush.verticalGradient(listOf(theme.bgTop, theme.bgBot)))
                .statusBarsPadding()
                .navigationBarsPadding()
                .padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            // Left Persistent Liquid Glass Sidebar
            Column(
                modifier = Modifier
                    .width(216.dp)
                    .fillMaxHeight()
                    .clip(RoundedCornerShape(22.dp))
                    .background(theme.cardBg)
                    .border(1.dp, theme.border, RoundedCornerShape(22.dp))
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp)
            ) {
                Text(
                    "OpenStatMenus",
                    color = theme.textPrimary,
                    fontSize = 20.sp,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp)
                )
                Text(
                    Build.MODEL,
                    color = theme.textSecondary,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                    maxLines = 1,
                    modifier = Modifier.padding(horizontal = 8.dp)
                )
                Spacer(Modifier.height(10.dp))
                Column(
                    modifier = Modifier.weight(1f).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    NavTab.entries.forEach { item ->
                        val active = tab == item
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(12.dp))
                                .background(if (active) theme.accent else Color.Transparent)
                                .clickable { tab = item }
                                .padding(horizontal = 12.dp, vertical = 9.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            Box(
                                Modifier
                                    .size(7.dp)
                                    .clip(CircleShape)
                                    .background(if (active) Color.White else theme.accent.copy(alpha = 0.7f))
                            )
                            Text(
                                item.title,
                                color = if (active) Color.White else theme.textSecondary,
                                fontSize = 13.sp,
                                fontWeight = if (active) FontWeight.Bold else FontWeight.Medium
                            )
                        }
                    }
                }
                Spacer(Modifier.height(6.dp))
                Text(
                    if (telemetry.rustEngineActive) "● Rust JNI Core" else "● Android Native",
                    color = Color(0xFF47D6A3),
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp)
                )
            }

            // Right Primary Telemetry Workspace
            Column(modifier = Modifier.weight(1f).fillMaxHeight()) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 14.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        tab.title,
                        color = theme.textPrimary,
                        fontSize = 24.sp,
                        fontWeight = FontWeight.Bold
                    )
                    Spacer(Modifier.width(16.dp))
                    Box(Modifier.weight(1f)) { statusStrip() }
                }
                Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
                    mainContent()
                }
            }
        }
    } else {
        // Phone Compact Liquid Glass Layout
        Column(
            modifier = Modifier
                .fillMaxSize()
                .background(Brush.verticalGradient(listOf(theme.bgTop, theme.bgBot)))
                .statusBarsPadding()
                .navigationBarsPadding()
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    "OpenStatMenus",
                    color = theme.textPrimary,
                    fontSize = 20.sp,
                    fontWeight = FontWeight.Bold
                )
                Spacer(Modifier.weight(1f))
                Text(
                    Build.MODEL,
                    color = theme.textSecondary,
                    fontSize = 12.sp,
                    fontFamily = FontFamily.Monospace
                )
            }

            Box(modifier = Modifier.padding(horizontal = 12.dp)) { statusStrip() }

            Spacer(Modifier.height(10.dp))

            Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
                mainContent()
            }

            // Bottom Liquid Glass Navigation Pill
            Row(
                modifier = Modifier
                    .padding(horizontal = 12.dp, vertical = 8.dp)
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(99.dp))
                    .background(theme.cardBg)
                    .border(1.dp, theme.border, RoundedCornerShape(99.dp))
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 8.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                NavTab.entries.forEach { item ->
                    val active = tab == item
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(99.dp))
                            .background(if (active) theme.accent else Color.Transparent)
                            .clickable { tab = item }
                            .padding(horizontal = 14.dp, vertical = 7.dp)
                    ) {
                        Text(
                            item.title,
                            color = if (active) Color.White else theme.textSecondary,
                            fontSize = 12.sp,
                            fontWeight = if (active) FontWeight.Bold else FontWeight.Medium
                        )
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Wear OS / Pixel Watch Circular Liquid Glass UI
// ---------------------------------------------------------------------------

@Composable
fun WearOsWatchDashboard(
    telemetry: MobileTelemetry,
    weather: WeatherState,
    theme: GlassTheme,
    fahrenheit: Boolean,
    onCycleTheme: () -> Unit,
    onToggleUnit: () -> Unit,
) {
    val pagerState = rememberPagerState(pageCount = { 7 })
    var wearNetInfo by remember { mutableStateOf<JSONObject?>(null) }
    var wearPingMs by remember { mutableStateOf<String?>(null) }
    var wearTriage by remember { mutableStateOf<String?>(null) }
    var wearBench by remember { mutableStateOf<String?>(null) }
    val wearCtx = LocalContext.current
    val scope = rememberCoroutineScope()
    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Brush.radialGradient(listOf(theme.bgBot, theme.bgTop, Color(0xFF05070E))))
    ) {
        VerticalPager(
            state = pagerState,
            modifier = Modifier.fillMaxSize()
        ) { page ->
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(horizontal = 22.dp, vertical = 18.dp),
                contentAlignment = Alignment.Center
            ) {
                when (page) {
                    // Page 0: Circular Hero Triple Concentric Telemetry Rings
                    0 -> {
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            Text(
                                SimpleDateFormat("HH:mm", Locale.getDefault()).format(Date()),
                                color = theme.textSecondary,
                                fontSize = 11.sp,
                                fontWeight = FontWeight.Bold,
                                fontFamily = FontFamily.Monospace
                            )
                            Box(modifier = Modifier.size(124.dp), contentAlignment = Alignment.Center) {
                                Canvas(Modifier.fillMaxSize()) {
                                    val w1 = 9.dp.toPx()
                                    val w2 = 8.dp.toPx()
                                    val w3 = 7.dp.toPx()
                                    val track = Color.White.copy(alpha = 0.12f)
                                    // Outer CPU Ring
                                    drawArc(track, 0f, 360f, false, style = Stroke(w1, cap = StrokeCap.Round))
                                    drawArc(
                                        theme.accent, -90f,
                                        (telemetry.cpuTotalPct.coerceIn(2.0, 100.0) / 100.0 * 360.0).toFloat(),
                                        false, style = Stroke(w1, cap = StrokeCap.Round)
                                    )
                                    // Middle Memory Ring
                                    val pad2 = 13.dp.toPx()
                                    val sz2 = Size(size.width - pad2 * 2, size.height - pad2 * 2)
                                    drawArc(track, 0f, 360f, false, Offset(pad2, pad2), sz2, style = Stroke(w2, cap = StrokeCap.Round))
                                    drawArc(
                                        theme.secondary, -90f,
                                        (telemetry.memPct.coerceIn(2.0, 100.0) / 100.0 * 360.0).toFloat(),
                                        false, Offset(pad2, pad2), sz2, style = Stroke(w2, cap = StrokeCap.Round)
                                    )
                                    // Inner Battery Ring
                                    val pad3 = 25.dp.toPx()
                                    val sz3 = Size(size.width - pad3 * 2, size.height - pad3 * 2)
                                    drawArc(track, 0f, 360f, false, Offset(pad3, pad3), sz3, style = Stroke(w3, cap = StrokeCap.Round))
                                    drawArc(
                                        Color(0xFF47D6A3), -90f,
                                        (telemetry.batteryPct.coerceIn(2.0, 100.0) / 100.0 * 360.0).toFloat(),
                                        false, Offset(pad3, pad3), sz3, style = Stroke(w3, cap = StrokeCap.Round)
                                    )
                                }
                                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                                    Text(
                                        "${telemetry.cpuTotalPct.toInt()}%",
                                        color = theme.textPrimary,
                                        fontSize = 16.sp,
                                        fontWeight = FontWeight.Bold,
                                        fontFamily = FontFamily.Monospace
                                    )
                                    Text("CPU", color = theme.textSecondary, fontSize = 8.sp, fontWeight = FontWeight.Bold)
                                }
                            }
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                Text("♥ ${telemetry.healthScore}", color = Color(0xFF47D6A3), fontSize = 10.sp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                                Text("·", color = theme.textSecondary, fontSize = 10.sp)
                                Text("M ${telemetry.memPct.toInt()}%", color = theme.secondary, fontSize = 10.sp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                                Text("·", color = theme.textSecondary, fontSize = 10.sp)
                                Text("B ${telemetry.batteryPct.toInt()}%", color = Color(0xFF47D6A3), fontSize = 10.sp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                            }
                        }
                    }
                    // Page 1: System Health Score & Live Bottleneck Insights
                    1 -> {
                        val hCol = if (telemetry.healthScore >= 80) Color(0xFF47D6A3) else if (telemetry.healthScore >= 58) Color(0xFFFCBE48) else Color(0xFFF55C7A)
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(5.dp),
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp)
                        ) {
                            Text("HEALTH · ${telemetry.healthGrade}", color = hCol, fontSize = 10.sp, fontWeight = FontWeight.Bold)
                            RingGaugeBox(telemetry.healthScore / 100.0, "/100", "${telemetry.healthScore}", hCol, theme, 78)
                            Text(telemetry.bottleneck, color = theme.textPrimary, fontSize = 11.sp, fontWeight = FontWeight.Bold, maxLines = 1)
                            telemetry.insights.firstOrNull()?.let { f ->
                                Text(f.title, color = theme.textSecondary, fontSize = 9.sp, maxLines = 1)
                            }
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(99.dp))
                                    .background(theme.accent.copy(alpha = 0.25f))
                                    .clickable {
                                        wearTriage = "Running…"
                                        scope.launch {
                                            val rep = withContext(Dispatchers.IO) { AndroidPowerTelemetry.runEnrichedFirstFiveMinutes(wearCtx) }
                                            wearTriage = rep?.let { "5m: ${it.optString("overall_status")} ${it.optInt("health_score")}" } ?: "5m Ready"
                                        }
                                    }
                                    .padding(horizontal = 8.dp, vertical = 3.dp)
                            ) {
                                Text(wearTriage ?: "▶ 5-Min Triage", color = theme.textPrimary, fontSize = 9.sp, fontWeight = FontWeight.Bold)
                            }
                        }
                    }
                    // Page 2: Live CPU Stacked Histogram + Activity Monitor Top Process
                    2 -> {
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Text("CPU · ${telemetry.cpuTotalPct.toInt()}%", color = theme.accent, fontSize = 12.sp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                            Canvas(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(64.dp)
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(Color.Black.copy(alpha = 0.35f))
                                    .padding(5.dp)
                            ) {
                                val bars = 24
                                val slot = size.width / bars
                                val bw = max(2f, slot - 2f)
                                val data = telemetry.cpuSeries.takeLast(bars)
                                val off = max(0, bars - data.size)
                                data.forEachIndexed { idx, (u, s) ->
                                    val x = (off + idx) * slot
                                    val uh = ((u.coerceIn(0.0, 100.0) / 100.0) * size.height).toFloat()
                                    val sh = ((s.coerceIn(0.0, 100.0 - u) / 100.0) * size.height).toFloat()
                                    if (uh > 1f) drawRoundRect(theme.accent, Offset(x, size.height - uh), Size(bw, uh), CornerRadius(2f, 2f))
                                    if (sh > 1f) drawRoundRect(theme.secondary, Offset(x, size.height - uh - sh), Size(bw, sh), CornerRadius(2f, 2f))
                                }
                            }
                            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                Text("U ${telemetry.cpuUserPct.toInt()}%", color = theme.accent, fontSize = 10.sp, fontFamily = FontFamily.Monospace)
                                Text("S ${telemetry.cpuSysPct.toInt()}%", color = theme.secondary, fontSize = 10.sp, fontFamily = FontFamily.Monospace)
                                Text("${telemetry.cpuCores}C", color = theme.textSecondary, fontSize = 10.sp, fontFamily = FontFamily.Monospace)
                            }
                            telemetry.processes.firstOrNull()?.let { p ->
                                Text("${p.name.take(12)} ${String.format("%.0f%%", p.cpuPct)} · ${fmtBytes(p.memoryBytes)}", color = theme.textSecondary, fontSize = 9.sp, fontFamily = FontFamily.Monospace, maxLines = 1)
                            }
                        }
                    }
                    // Page 3: Memory & Storage Rings
                    3 -> {
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Text("MEMORY & SSD", color = theme.accent, fontSize = 10.sp, fontWeight = FontWeight.Bold)
                            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                RingGaugeBox(telemetry.memPct / 100.0, "RAM", "${telemetry.memPct.toInt()}%", theme.accent, theme, 66)
                                RingGaugeBox(telemetry.storagePct / 100.0, "SSD", "${telemetry.storagePct.toInt()}%", Color(0xFF47D6A3), theme, 66)
                            }
                            Text(
                                "${fmtBytes(telemetry.memUsedBytes)} / ${fmtBytes(telemetry.memTotalBytes)}",
                                color = theme.textSecondary,
                                fontSize = 9.sp,
                                fontFamily = FontFamily.Monospace
                            )
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(99.dp))
                                    .background(Color(0xFF47D6A3).copy(alpha = 0.24f))
                                    .clickable {
                                        wearBench = "Testing…"
                                        scope.launch {
                                            val raw = withContext(Dispatchers.IO) { OStatBridge.safeDiskBenchJson(wearCtx.cacheDir.absolutePath, "sequential", 32, 1024, true) }
                                            val obj = raw?.let { runCatching { JSONObject(it) }.getOrNull() }
                                            wearBench = obj?.let { "W ${"%.0f".format(it.optDouble("write_mb_s"))} · R ${"%.0f".format(it.optDouble("read_mb_s"))} MB/s" } ?: "Bench Ready"
                                        }
                                    }
                                    .padding(horizontal = 8.dp, vertical = 3.dp)
                            ) {
                                Text(wearBench ?: "▶ Disk Speed Test", color = theme.textPrimary, fontSize = 9.sp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                            }
                        }
                    }
                    // Page 4: Thermal & Battery Cell Health
                    4 -> {
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(5.dp),
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp)
                        ) {
                            Text("POWER & HEALTH", color = theme.accent, fontSize = 10.sp, fontWeight = FontWeight.Bold)
                            InfoRow("Battery", "${telemetry.batteryPct.toInt()}% (${if (telemetry.batteryCharging) "CHG" else "BAT"})", theme)
                            InfoRow("Health", telemetry.batteryHealthLabel, theme)
                            telemetry.batteryCycles?.let { InfoRow("Cycles", "$it", theme) }
                            InfoRow("Thermal", "${telemetry.thermalStatus} · ${fmtTemp(telemetry.batteryTempC, fahrenheit)}", theme)
                        }
                    }
                    // Page 5: Network Analyzer Quick Glance (On-Demand)
                    5 -> {
                        LaunchedEffect(Unit) {
                            if (wearNetInfo == null) {
                                wearNetInfo = withContext(Dispatchers.IO) {
                                    OStatBridge.safeNetAnalyzerJson("info")?.let { runCatching { JSONObject(it) }.getOrNull() }
                                }
                            }
                        }
                        val conn = wearNetInfo?.optJSONObject("connection")
                        val wifi = wearNetInfo?.optJSONObject("wifi")
                        fun cleanStr(o: JSONObject?, k: String): String =
                            if (o == null || o.isNull(k)) "—" else o.optString(k, "").takeIf { it.isNotBlank() && it != "null" } ?: "—"
                        val wearCtx = androidx.compose.ui.platform.LocalContext.current
                        val wearVpn = AndroidPowerTelemetry.detectAndroidVpn(wearCtx)
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp)
                        ) {
                            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                                Text(if (wearVpn.active) "🔒 VPN · NET" else "NET & HOSTS", color = if (wearVpn.active) Color(0xFF2AD996) else theme.accent, fontSize = 9.5.sp, fontWeight = FontWeight.Bold)
                                Box(
                                    Modifier.clip(RoundedCornerShape(99.dp)).background(theme.accent)
                                        .clickable {
                                            wearPingMs = "…"
                                            scope.launch {
                                                val p = withContext(Dispatchers.IO) {
                                                    OStatBridge.safeNetAnalyzerJson("ping", "1.1.1.1", "4|ICMP|300|56|0|443")?.let { runCatching { JSONObject(it) }.getOrNull() }
                                                }
                                                wearPingMs = p?.let {
                                                    if (it.isNull("avg_ms")) "Err" else {
                                                        val gr = cleanStr(it, "quality_grade").takeIf { g -> g != "—" } ?: ""
                                                        "${String.format("%.0f", it.optDouble("avg_ms"))}ms ${gr.take(4)}".trim()
                                                    }
                                                } ?: "—"
                                            }
                                        }.padding(horizontal = 7.dp, vertical = 2.dp)
                                ) { Text(wearPingMs ?: "Ping", color = Color.White, fontSize = 9.sp, fontWeight = FontWeight.Bold) }
                            }
                            InfoRow("↓ / ↑", "${fmtRate(telemetry.netRxBps)} / ${fmtRate(telemetry.netTxBps)}", theme)
                            InfoRow("GW", cleanStr(conn, "default_gateway_v4"), theme)
                            InfoRow("IP", cleanStr(wifi, "ipv4"), theme)
                            InfoRow("Boot RX", fmtBytes(wifi?.optLong("rx_since_boot_bytes") ?: 0L), theme)
                        }
                    }
                    // Page 6: Weather, Moon & Quick Theme Toggle
                    else -> {
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            Text(if (weather.available) weather.city else "WEATHER & SKY", color = theme.accent, fontSize = 10.sp, fontWeight = FontWeight.Bold)
                            Text(
                                if (weather.available) "${fmtTemp(weather.tempC, fahrenheit)} · ${weather.condition}" else telemetry.moonName,
                                color = theme.textPrimary,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Bold
                            )
                            Text("${telemetry.sunrise} / ${telemetry.sunset}", color = theme.textSecondary, fontSize = 10.sp, fontFamily = FontFamily.Monospace)
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                Box(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(99.dp))
                                        .background(theme.accent.copy(alpha = 0.25f))
                                        .clickable(onClick = onCycleTheme)
                                        .padding(horizontal = 10.dp, vertical = 4.dp)
                                ) {
                                    Text("Theme", color = theme.textPrimary, fontSize = 10.sp, fontWeight = FontWeight.Bold)
                                }
                                Box(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(99.dp))
                                        .background(Color.White.copy(alpha = 0.12f))
                                        .clickable(onClick = onToggleUnit)
                                        .padding(horizontal = 10.dp, vertical = 4.dp)
                                ) {
                                    Text(if (fahrenheit) "°F" else "°C", color = theme.textPrimary, fontSize = 10.sp, fontWeight = FontWeight.Bold)
                                }
                            }
                        }
                    }
                }
            }
        }

        // Right-edge Wear OS circular page indicator dots
        Column(
            modifier = Modifier
                .align(Alignment.CenterEnd)
                .padding(end = 6.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp)
        ) {
            repeat(7) { idx ->
                Box(
                    Modifier
                        .size(if (pagerState.currentPage == idx) 5.dp else 3.5.dp)
                        .clip(CircleShape)
                        .background(if (pagerState.currentPage == idx) theme.accent else Color.White.copy(alpha = 0.28f))
                )
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Liquid Glass Cards & Custom Canvas Charts
// ---------------------------------------------------------------------------

@Composable
fun GlassCardBox(
    title: String,
    trailing: String,
    theme: GlassTheme,
    onClick: (() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit
) {
    val baseMod = Modifier
        .fillMaxWidth()
        .clip(RoundedCornerShape(18.dp))
        .background(theme.cardBg)
        .border(1.dp, theme.border, RoundedCornerShape(18.dp))
    val clickMod = if (onClick != null) baseMod.clickable(onClick = onClick) else baseMod
    Column(
        modifier = clickMod.padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        Row(
            Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Text(
                title,
                color = theme.accent,
                fontSize = 11.sp,
                fontWeight = FontWeight.Bold,
                letterSpacing = 0.8.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f)
            )
            Text(
                trailing,
                color = theme.textPrimary,
                fontSize = 11.5.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace,
                maxLines = 1,
                softWrap = false
            )
        }
        content()
    }
}

@Composable
fun TickerChip(label: String, value: String, active: Boolean, theme: GlassTheme, onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(99.dp))
            .background(
                if (active) theme.accent.copy(alpha = 0.28f)
                else if (theme.isLight) Color.Black.copy(alpha = 0.05f) else Color.White.copy(alpha = 0.06f)
            )
            .border(1.dp, if (active) theme.accent else Color.Transparent, RoundedCornerShape(99.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 9.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        Text(label, color = theme.textSecondary, fontSize = 10.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
        Text(value, color = theme.textPrimary, fontSize = 11.sp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace, maxLines = 1, softWrap = false)
    }
}

@Composable
fun RingGaugeBox(frac: Double, label: String, value: String, tint: Color, theme: GlassTheme, sizeDp: Int = 72) {
    Box(modifier = Modifier.size(sizeDp.dp), contentAlignment = Alignment.Center) {
        Canvas(Modifier.fillMaxSize()) {
            val stroke = Stroke(width = (if (sizeDp >= 64) 7 else 6).dp.toPx(), cap = StrokeCap.Round)
            val track = if (theme.isLight) Color.Black.copy(alpha = 0.09f) else Color.White.copy(alpha = 0.12f)
            drawArc(track, 0f, 360f, false, style = stroke)
            drawArc(tint, -90f, (frac.coerceIn(0.0, 1.0) * 360.0).toFloat(), false, style = stroke)
        }
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Text(value, color = theme.textPrimary, fontSize = (if (sizeDp >= 64) 13 else 12).sp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace, maxLines = 1)
            if (label.isNotEmpty()) {
                Text(label, color = theme.textSecondary, fontSize = 9.sp, maxLines = 1)
            }
        }
    }
}

@Composable
fun CpuGlassCard(
    t: MobileTelemetry,
    theme: GlassTheme,
    timeframe: String = "Live",
    onTimeframe: (String) -> Unit = {},
    onClick: (() -> Unit)? = null
) {
    GlassCardBox("CPU & CORES", "${t.cpuTotalPct.toInt()}% · ${t.cpuCores} Cores", theme, onClick) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf("Live", "1h", "24h", "7d", "30d").forEach { tf ->
                val active = timeframe == tf
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(99.dp))
                        .background(
                            if (active) theme.accent
                            else if (theme.isLight) Color.Black.copy(alpha = 0.06f) else Color.White.copy(alpha = 0.08f)
                        )
                        .clickable { onTimeframe(tf) }
                        .padding(horizontal = 10.dp, vertical = 4.dp)
                ) {
                    Text(
                        tf,
                        color = if (active) Color.White else theme.textSecondary,
                        fontSize = 10.sp,
                        fontWeight = if (active) FontWeight.Bold else FontWeight.Medium
                    )
                }
            }
        }
        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height(82.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(Color.Black.copy(alpha = if (theme.isLight) 0.06f else 0.28f))
                .padding(6.dp)
        ) {
            val bars = 48
            val slot = size.width / bars
            val bw = max(2f, slot - 2f)
            val data = t.cpuSeries.takeLast(bars)
            val offset = max(0, bars - data.size)
            data.forEachIndexed { idx, (u, s) ->
                val x = (offset + idx) * slot
                val uh = ((u.coerceIn(0.0, 100.0) / 100.0) * size.height).toFloat()
                val sh = ((s.coerceIn(0.0, 100.0 - u) / 100.0) * size.height).toFloat()
                if (uh > 1f) {
                    drawRoundRect(theme.accent, Offset(x, size.height - uh), Size(bw, uh), CornerRadius(2f, 2f))
                }
                if (sh > 1f) {
                    drawRoundRect(theme.secondary, Offset(x, size.height - uh - sh), Size(bw, sh), CornerRadius(2f, 2f))
                }
            }
        }
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text("● User ${"%.1f".format(t.cpuUserPct)}%", color = theme.accent, fontSize = 11.sp, fontFamily = FontFamily.Monospace, maxLines = 1, softWrap = false)
            Spacer(Modifier.weight(1f))
            Text("● Sys ${"%.1f".format(t.cpuSysPct)}%", color = theme.secondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace, maxLines = 1, softWrap = false)
            Spacer(Modifier.weight(1f))
            Text("Up ${fmtUptime(t.uptimeSecs)}", color = theme.textSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace, maxLines = 1, softWrap = false)
        }
    }
}

@Composable
fun PerCoreGlassCard(t: MobileTelemetry, theme: GlassTheme) {
    val values = if (t.coreValues.isNotEmpty()) t.coreValues else List(t.cpuCores) { t.cpuTotalPct }
    val cols = when {
        values.size <= 4 -> 2
        values.size == 6 -> 3
        else -> 4
    }
    GlassCardBox("PER-CORE ACTIVITY", "${values.size} Cores", theme) {
        values.withIndex().toList().chunked(cols).forEach { rowItems ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceEvenly
            ) {
                rowItems.forEach { (idx, pct) ->
                    val tint = if (pct >= 50.0 || idx < (values.size / 2).coerceAtLeast(1)) theme.secondary else theme.accent
                    RingGaugeBox(
                        frac = pct / 100.0,
                        label = "C$idx",
                        value = "${pct.toInt()}%",
                        tint = tint,
                        theme = theme,
                        sizeDp = 64
                    )
                }
            }
        }
    }
}

@Composable
fun InsightsGlassCard(t: MobileTelemetry, theme: GlassTheme) {
    val ringCol = when {
        t.healthScore >= 80 -> Color(0xFF47D6A3)
        t.healthScore >= 58 -> Color(0xFFFACA48)
        else -> Color(0xFFF55770)
    }
    GlassCardBox("SYSTEM HEALTH & INSIGHTS", t.healthGrade, theme) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            RingGaugeBox(t.healthScore / 100.0, "HEALTH", "${t.healthScore}", ringCol, theme)
            Column(verticalArrangement = Arrangement.spacedBy(4.dp), modifier = Modifier.weight(1f)) {
                InfoRow("Constraint", t.bottleneck, theme)
                t.cpuFreqMhz?.let { mhz ->
                    InfoRow("CPU Clock", String.format(Locale.US, "%.2f GHz", mhz / 1000.0), theme)
                }
                if (t.tcpEstablished > 0 || t.tcpListen > 0) {
                    InfoRow("Sockets", "TCP ${t.tcpEstablished}/${t.tcpListen} · UDP ${t.udpSockets}", theme)
                }
                t.insights.firstOrNull()?.let { f ->
                    Text(
                        "● ${f.title}",
                        color = theme.textPrimary,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1
                    )
                    Text(
                        f.detail,
                        color = theme.textSecondary,
                        fontSize = 10.sp,
                        maxLines = 2
                    )
                }
            }
        }
    }
}

@Composable
fun MemoryGlassCard(t: MobileTelemetry, theme: GlassTheme, onClick: (() -> Unit)? = null) {
    GlassCardBox("MEMORY", "${fmtBytes(t.memUsedBytes)} / ${fmtBytes(t.memTotalBytes)}", theme, onClick) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            RingGaugeBox(t.memPct / 100.0, "RAM", "${t.memPct.toInt()}%", theme.accent, theme)
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                InfoRow("Used", fmtBytes(t.memUsedBytes), theme)
                InfoRow("Available", fmtBytes(max(0L, t.memTotalBytes - t.memUsedBytes)), theme)
                InfoRow("Total", fmtBytes(t.memTotalBytes), theme)
            }
        }
    }
}

@Composable
fun StorageGlassCard(t: MobileTelemetry, theme: GlassTheme, onClick: (() -> Unit)? = null) {
    GlassCardBox("STORAGE", "${t.storagePct.toInt()}% Used", theme, onClick) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            RingGaugeBox(t.storagePct / 100.0, "SSD", "${t.storagePct.toInt()}%", Color(0xFF47D6A3), theme)
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                InfoRow("Free", fmtBytes(t.storageFreeBytes), theme)
                InfoRow("Used", fmtBytes(t.storageUsedBytes), theme)
                InfoRow("Capacity", fmtBytes(t.storageTotalBytes), theme)
            }
        }
    }
}

@Composable
fun NetworkGlassCard(t: MobileTelemetry, theme: GlassTheme, onClick: (() -> Unit)? = null) {
    GlassCardBox("NETWORK", "↓${fmtRate(t.netRxBps)}  ↑${fmtRate(t.netTxBps)}", theme, onClick) {
        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height(70.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(Color.Black.copy(alpha = if (theme.isLight) 0.06f else 0.28f))
                .padding(6.dp)
        ) {
            val midY = size.height * 0.5f
            drawLine(Color.White.copy(alpha = 0.16f), Offset(0f, midY), Offset(size.width, midY), 1f)
            val data = t.netSeries.takeLast(48)
            val peak = max(1024.0, data.flatMap { listOf(it.first, it.second) }.maxOrNull() ?: 1024.0)
            val slot = size.width / 48f
            val bw = max(2f, slot - 2f)
            val offset = max(0, 48 - data.size)
            data.forEachIndexed { idx, (rx, tx) ->
                val x = (offset + idx) * slot
                val rh = (min(1.0, rx / peak) * (midY - 2f)).toFloat()
                val th = (min(1.0, tx / peak) * (midY - 2f)).toFloat()
                if (rh > 1f) drawRoundRect(theme.accent, Offset(x, midY - rh), Size(bw, rh), CornerRadius(2f, 2f))
                if (th > 1f) drawRoundRect(theme.secondary, Offset(x, midY + 1f), Size(bw, th), CornerRadius(2f, 2f))
            }
        }
        Row(Modifier.fillMaxWidth()) {
            Text("Total ↓ ${fmtBytes(t.netTotalRx)}", color = theme.textSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
            Spacer(Modifier.weight(1f))
            Text("Total ↑ ${fmtBytes(t.netTotalTx)}", color = theme.textSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        }
    }
}

@Composable
fun ThermalPowerGlassCard(t: MobileTelemetry, theme: GlassTheme, fahrenheit: Boolean, onClick: (() -> Unit)? = null) {
    GlassCardBox("POWER & THERMAL", "${t.thermalStatus} · ${fmtTemp(t.batteryTempC, fahrenheit)}", theme, onClick) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            RingGaugeBox(
                t.batteryPct / 100.0,
                if (t.batteryCharging) "CHG" else "BAT",
                "${t.batteryPct.toInt()}%",
                if (t.batteryPct < 20) Color(0xFFF55770) else Color(0xFF52DB8A),
                theme
            )
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                InfoRow("Thermal State", t.thermalStatus, theme)
                InfoRow("Battery Health", t.batteryHealthPct?.let { "${it.toInt()}% (${t.batteryHealthLabel})" } ?: t.batteryHealthLabel, theme)
                t.batteryCycles?.let { InfoRow("Cycle Count", "$it cycles", theme) }
                InfoRow("Battery Temp", fmtTemp(t.batteryTempC, fahrenheit), theme)
                if (t.batteryVoltageV > 0.5) {
                    InfoRow("Voltage · Tech", "${"%.2f".format(t.batteryVoltageV)}V · ${t.batteryTech}", theme)
                }
                InfoRow("Status", if (t.batteryCharging) "Charging / AC" else "Discharging", theme)
            }
        }
    }
}

@Composable
fun WeatherAstroGlassCard(t: MobileTelemetry, w: WeatherState, theme: GlassTheme, fahrenheit: Boolean, onClick: (() -> Unit)? = null) {
    GlassCardBox("WEATHER & SKY", "${w.city} · ${t.moonName}", theme, onClick) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            Canvas(Modifier.size(52.dp)) {
                val r = size.minDimension * 0.45f
                val cx = size.width * 0.5f
                val cy = size.height * 0.5f
                drawCircle(Color(0xFF23283D), r, Offset(cx, cy))
                val p = ((t.moonPhase % 1.0) + 1.0) % 1.0
                val cosP = cos(2.0 * Math.PI * p)
                val steps = r.toInt().coerceAtLeast(10)
                for (i in -steps..steps) {
                    val dy = (i.toDouble() / steps) * r
                    val hw = sqrt(max(0.0, r * r - dy * dy))
                    val tx = hw * cosP
                    val lx = if (p < 0.5) cx + tx else cx - hw
                    val rx = if (p < 0.5) cx + hw else cx - tx
                    if (rx > lx) {
                        drawRect(Color(0xFFFAE69E), Offset(lx.toFloat(), (cy + dy).toFloat()), Size((rx - lx).toFloat(), 1.5f))
                    }
                }
            }
            Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Text(
                    if (w.available) "${fmtTemp(w.tempC, fahrenheit)} · ${w.condition}" else "Weather syncing...",
                    color = theme.textPrimary, fontSize = 15.sp, fontWeight = FontWeight.Bold
                )
                InfoRow("Sunrise / Sunset", "${t.sunrise} / ${t.sunset}", theme)
                InfoRow("Local Time", SimpleDateFormat("HH:mm:ss", Locale.getDefault()).format(Date()), theme)
            }
        }
    }
}

@Composable
fun InfoRow(k: String, v: String, theme: GlassTheme) {
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.Top
    ) {
        Text(
            k,
            color = theme.textSecondary,
            fontSize = 11.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.widthIn(max = 165.dp)
        )
        Text(
            v,
            color = theme.textPrimary,
            fontSize = 11.sp,
            fontWeight = FontWeight.Bold,
            fontFamily = FontFamily.Monospace,
            textAlign = TextAlign.End,
            modifier = Modifier.weight(1f)
        )
    }
}

private fun fmtBytes(b: Long): String {
    val d = b.toDouble()
    return when {
        d >= 1e12 -> "%.2f TB".format(d / 1e12)
        d >= 1e9 -> "%.2f GB".format(d / 1e9)
        d >= 1e6 -> "%.1f MB".format(d / 1e6)
        d >= 1e3 -> "%.0f KB".format(d / 1e3)
        else -> "$b B"
    }
}

private fun fmtRate(bps: Double): String = when {
    bps >= 1e9 -> "%.1f GB/s".format(bps / 1e9)
    bps >= 1e6 -> "%.1f MB/s".format(bps / 1e6)
    bps >= 1e3 -> "%.0f KB/s".format(bps / 1e3)
    else -> "%.0f B/s".format(bps)
}

private fun fmtTemp(c: Double, f: Boolean): String =
    if (f) "${(c * 9.0 / 5.0 + 32.0).toInt()}°F" else "${c.toInt()}°C"

private fun fmtUptime(s: Long): String {
    val h = s / 3600
    val m = (s % 3600) / 60
    return if (h > 0) "${h}h ${m}m" else "${m}m ${s % 60}s"
}

private fun fetchAndroidWeather(): WeatherState {
    return try {
        val ipConn = URL("https://ipwho.is/").openConnection() as HttpURLConnection
        ipConn.connectTimeout = 5000; ipConn.readTimeout = 5000
        val ipObj = JSONObject(ipConn.inputStream.bufferedReader().readText())
        val city = ipObj.optString("city", "Local")
        val lat = ipObj.optDouble("latitude", 37.323)
        val lon = ipObj.optDouble("longitude", -122.032)

        val wUrl = "https://api.open-meteo.com/v1/forecast?latitude=$lat&longitude=$lon&current=temperature_2m,relative_humidity_2m,weather_code&daily=temperature_2m_max,temperature_2m_min&forecast_days=1&timezone=auto"
        val wConn = URL(wUrl).openConnection() as HttpURLConnection
        wConn.connectTimeout = 5000; wConn.readTimeout = 5000
        val root = JSONObject(wConn.inputStream.bufferedReader().readText())
        val cur = root.getJSONObject("current")
        val daily = root.getJSONObject("daily")
        val code = cur.optInt("weather_code", 0)
        val cond = when (code) {
            0 -> "Clear Sky"
            1, 2 -> "Partly Cloudy"
            3 -> "Overcast"
            in 51..67, in 80..82 -> "Rain"
            in 71..77 -> "Snow"
            in 95..99 -> "Thunderstorm"
            else -> "Cloudy"
        }
        WeatherState(
            available = true,
            city = city,
            tempC = cur.optDouble("temperature_2m", 0.0),
            condition = cond,
            highC = daily.getJSONArray("temperature_2m_max").optDouble(0, 0.0),
            lowC = daily.getJSONArray("temperature_2m_min").optDouble(0, 0.0),
            humidity = cur.optInt("relative_humidity_2m", 0),
        )
    } catch (_: Throwable) {
        WeatherState()
    }
}

@Composable
private fun LanguageSelectorRow(theme: GlassTheme) {
    val ctx = LocalContext.current
    val prefs = remember { ctx.getSharedPreferences("ostatmenus", Context.MODE_PRIVATE) }
    val langs = remember {
        listOf(
            "auto" to "Auto", "en" to "English", "es" to "Español", "pt" to "Português",
            "fr" to "Français", "de" to "Deutsch", "ja" to "日本語", "zh-CN" to "简体中文",
            "ko" to "한국어", "it" to "Italiano", "nl" to "Nederlands", "pl" to "Polski", "ru" to "Русский"
        )
    }
    var selected by remember { mutableStateOf(prefs.getString("language", "auto") ?: "auto") }
    var activeLabel by remember { mutableStateOf("Language") }
    LaunchedEffect(selected) {
        val code = if (selected == "auto") java.util.Locale.getDefault().toLanguageTag() else selected
        val raw = OStatBridge.safeI18nJson(code)
        if (!raw.isNullOrBlank()) {
            runCatching {
                val obj = JSONObject(raw)
                val strs = obj.optJSONObject("strings")
                activeLabel = strs?.optString("settings.language", "Language") ?: "Language"
            }
        }
    }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(activeLabel, color = theme.textPrimary, fontSize = 13.5.sp, fontWeight = FontWeight.SemiBold)
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            langs.forEach { (code, name) ->
                val isSel = selected == code
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(99.dp))
                        .background(if (isSel) theme.accent else Color.White.copy(alpha = 0.08f))
                        .clickable {
                            selected = code
                            prefs.edit().putString("language", code).apply()
                        }
                        .padding(horizontal = 10.dp, vertical = 5.dp)
                ) {
                    Text(
                        name,
                        color = if (isSel) Color.White else theme.textPrimary,
                        fontSize = 11.5.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        softWrap = false
                    )
                }
            }
        }
    }
}
