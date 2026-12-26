package org.ostatmenus

import android.app.AppOpsManager
import android.app.usage.StorageStatsManager
import android.app.usage.UsageStatsManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Process
import android.os.SystemClock
import android.os.storage.StorageManager
import android.provider.Settings
import java.io.File
import kotlin.math.max

data class PowerProcessResult(
    val rows: List<ProcessRow>,
    val totalCount: Int,
    val totalThreads: Int,
    val mode: String, // "root", "usage", "sandbox"
)

object AndroidPowerTelemetry {
    private val rootPresent: Boolean by lazy {
        if (!BuildConfig.IS_POWER_EDITION) false
        else listOf("/system/xbin/su", "/system/bin/su", "/sbin/su", "/su/bin/su", "/data/local/su")
            .any { runCatching { File(it).exists() }.getOrDefault(false) }
    }

    @Volatile private var cachedUsageMs: Long = 0L
    @Volatile private var cachedUsageRows: List<ProcessRow> = emptyList()

    @Volatile private var cachedStorageMs: Long = 0L
    @Volatile private var cachedStorageBreakdown: StorageBreakdownData? = null

    fun isRootAvailable(): Boolean = rootPresent

    fun hasUsageAccess(ctx: Context): Boolean {
        if (!BuildConfig.IS_POWER_EDITION) return false
        return runCatching {
            val appOps = ctx.getSystemService(Context.APP_OPS_SERVICE) as AppOpsManager
            val mode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                appOps.unsafeCheckOpNoThrow(
                    AppOpsManager.OPSTR_GET_USAGE_STATS,
                    Process.myUid(),
                    ctx.packageName
                )
            } else {
                @Suppress("DEPRECATION")
                appOps.checkOpNoThrow(
                    AppOpsManager.OPSTR_GET_USAGE_STATS,
                    Process.myUid(),
                    ctx.packageName
                )
            }
            mode == AppOpsManager.MODE_ALLOWED
        }.getOrDefault(false)
    }

    fun openUsageAccessSettings(ctx: Context) {
        runCatching {
            val intent = Intent(
                Settings.ACTION_USAGE_ACCESS_SETTINGS,
                Uri.parse("package:${ctx.packageName}")
            ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            ctx.startActivity(intent)
        }.onFailure {
            runCatching {
                ctx.startActivity(
                    Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS)
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                )
            }
        }
    }

    fun collectProcesses(
        ctx: Context,
        rustSelfRows: List<ProcessRow>,
        rustTotalProcs: Int,
        rustTotalThreads: Int
    ): PowerProcessResult {
        // 1. Rooted Android Power Edition: full system-wide ps -A
        if (BuildConfig.IS_POWER_EDITION && rootPresent) {
            val rootRows = queryRootProcesses()
            if (rootRows.isNotEmpty()) {
                return PowerProcessResult(
                    rows = rootRows,
                    totalCount = rootRows.size,
                    totalThreads = rootRows.sumOf { max(1, it.threads) },
                    mode = "root"
                )
            }
        }

        // 2. Non-rooted Android Power Edition with Usage Access:
        // Combine live Rust self-process + all active/recent apps via UsageStatsManager & StorageStatsManager
        if (BuildConfig.IS_POWER_EDITION && hasUsageAccess(ctx)) {
            val nowMono = SystemClock.elapsedRealtime()
            val usageRows = if (nowMono - cachedUsageMs > 6000L || cachedUsageRows.isEmpty()) {
                val fresh = queryUsageApps(ctx)
                cachedUsageRows = fresh
                cachedUsageMs = nowMono
                fresh
            } else {
                cachedUsageRows
            }
            if (usageRows.isNotEmpty()) {
                val selfPkg = ctx.packageName
                val selfRow = rustSelfRows.firstOrNull()
                val merged = mutableListOf<ProcessRow>()
                if (selfRow != null) {
                    merged.add(selfRow.copy(name = "OpenStatMenus (Live)"))
                }
                usageRows.forEach { row ->
                    if (row.name != selfPkg && !row.name.equals("OpenStatMenus", ignoreCase = true)) {
                        merged.add(row)
                    }
                }
                return PowerProcessResult(
                    rows = merged,
                    totalCount = merged.size,
                    totalThreads = max(rustTotalThreads, merged.sumOf { max(1, it.threads) }),
                    mode = "usage"
                )
            }
        }

        // 3. Default App Sandbox (Store Edition or before granting Usage Access)
        return PowerProcessResult(
            rows = rustSelfRows,
            totalCount = max(rustTotalProcs, rustSelfRows.size),
            totalThreads = rustTotalThreads,
            mode = "sandbox"
        )
    }

    private fun queryRootProcesses(): List<ProcessRow> {
        return runCatching {
            val proc = Runtime.getRuntime().exec(
                arrayOf("su", "-c", "ps -A -o PID,PCPU,RSS,VSZ,NLWP,TIME,S,NAME")
            )
            val lines = proc.inputStream.bufferedReader().readLines()
            proc.waitFor()
            if (lines.size <= 1) return emptyList()
            val out = mutableListOf<ProcessRow>()
            for (line in lines.drop(1)) {
                val cols = line.trim().split(Regex("\\s+"), limit = 8)
                if (cols.size < 8) continue
                val pid = cols[0].toIntOrNull() ?: continue
                val cpu = cols[1].toDoubleOrNull() ?: 0.0
                val rssBytes = (cols[2].toLongOrNull() ?: 0L) * 1024L
                val vszBytes = (cols[3].toLongOrNull() ?: 0L) * 1024L
                val threads = cols[4].toIntOrNull() ?: 1
                val timeSec = parsePsTime(cols[5])
                val state = when (cols[6].firstOrNull()) {
                    'R' -> "Running"
                    'S' -> "Sleeping"
                    'D' -> "Disk Wait"
                    'Z' -> "Zombie"
                    else -> cols[6]
                }
                val name = cols[7].substringAfterLast('/')
                out.add(
                    ProcessRow(
                        pid = pid,
                        name = name,
                        cpuPct = cpu,
                        memoryBytes = rssBytes,
                        virtualBytes = vszBytes,
                        threads = threads,
                        cpuTimeSecs = timeSec,
                        state = state
                    )
                )
            }
            out.sortedByDescending { it.cpuPct * 100.0 + it.memoryBytes / 1e7 }.take(60)
        }.getOrDefault(emptyList())
    }

    private fun parsePsTime(s: String): Double {
        val parts = s.split(":")
        return when (parts.size) {
            3 -> (parts[0].toDoubleOrNull() ?: 0.0) * 3600.0 +
                (parts[1].toDoubleOrNull() ?: 0.0) * 60.0 +
                (parts[2].toDoubleOrNull() ?: 0.0)
            2 -> (parts[0].toDoubleOrNull() ?: 0.0) * 60.0 +
                (parts[1].toDoubleOrNull() ?: 0.0)
            else -> s.toDoubleOrNull() ?: 0.0
        }
    }

    private fun queryUsageApps(ctx: Context): List<ProcessRow> {
        return runCatching {
            val usm = ctx.getSystemService(Context.USAGE_STATS_SERVICE) as UsageStatsManager
            val ssm = ctx.getSystemService(Context.STORAGE_STATS_SERVICE) as StorageStatsManager
            val pm = ctx.packageManager
            val now = System.currentTimeMillis()
            val stats = usm.queryUsageStats(
                UsageStatsManager.INTERVAL_DAILY,
                now - 24L * 3600L * 1000L,
                now
            ) ?: return emptyList()

            // Deduplicate packages keeping the entry with max foreground time & latest lastTimeUsed
            val byPkg = LinkedHashMap<String, Pair<Long, Long>>() // pkg -> (fgMs, lastUsedMs)
            stats.forEach { st ->
                val pkg = st.packageName ?: return@forEach
                val fg = st.totalTimeInForeground
                val last = st.lastTimeUsed
                if (fg <= 0L && last <= 0L) return@forEach
                val prev = byPkg[pkg]
                if (prev == null) {
                    byPkg[pkg] = fg to last
                } else {
                    byPkg[pkg] = max(prev.first, fg) to max(prev.second, last)
                }
            }

            val totalFgMs = max(1L, byPkg.values.sumOf { it.first })
            val userHandle = Process.myUserHandle()
            val out = mutableListOf<ProcessRow>()

            byPkg.entries
                .sortedByDescending { it.value.first * 2L + if (now - it.value.second < 180_000L) 3_600_000L else 0L }
                .take(40)
                .forEach { (pkg, pair) ->
                    val (fgMs, lastUsed) = pair
                    val appInfo = runCatching {
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                            pm.getApplicationInfo(pkg, PackageManager.ApplicationInfoFlags.of(0))
                        } else {
                            @Suppress("DEPRECATION")
                            pm.getApplicationInfo(pkg, 0)
                        }
                    }.getOrNull()
                    val label = appInfo?.let {
                        runCatching { pm.getApplicationLabel(it).toString() }.getOrNull()
                    }?.takeIf { it.isNotBlank() } ?: pkg.substringAfterLast('.')
                    val uid = appInfo?.uid ?: 0

                    val sizeBytes = runCatching {
                        val ss = ssm.queryStatsForPackage(StorageManager.UUID_DEFAULT, pkg, userHandle)
                        ss.appBytes + ss.dataBytes + ss.cacheBytes
                    }.getOrDefault(0L)

                    val ageMs = max(0L, now - lastUsed)
                    val state = when {
                        ageMs < 3L * 60L * 1000L -> "Active"
                        ageMs < 60L * 60L * 1000L -> "Recent"
                        else -> "Cached"
                    }
                    val sharePct = (fgMs.toDouble() * 100.0 / totalFgMs.toDouble()).coerceIn(0.0, 100.0)
                    out.add(
                        ProcessRow(
                            pid = uid,
                            name = label,
                            cpuPct = sharePct,
                            memoryBytes = sizeBytes,
                            virtualBytes = 0L,
                            threads = if (state == "Active") 8 else 1,
                            cpuTimeSecs = fgMs / 1000.0,
                            state = state
                        )
                    )
                }
            out
        }.getOrDefault(emptyList())
    }

    /**
     * When Usage Access is granted in Power Edition, computes REAL measured per-app
     * Apps / App Data / App Caches totals across every installed package via StorageStatsManager.
     */
    fun collectRealStorageBreakdown(
        ctx: Context,
        totalBytes: Long,
        usedBytes: Long,
        freeBytes: Long
    ): StorageBreakdownData? {
        if (!BuildConfig.IS_POWER_EDITION || !hasUsageAccess(ctx)) return null
        val nowMono = SystemClock.elapsedRealtime()
        cachedStorageBreakdown?.let {
            if (nowMono - cachedStorageMs < 30_000L) return it
        }
        return runCatching {
            val ssm = ctx.getSystemService(Context.STORAGE_STATS_SERVICE) as StorageStatsManager
            val pm = ctx.packageManager
            val userHandle = Process.myUserHandle()
            val apps = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                pm.getInstalledApplications(PackageManager.ApplicationInfoFlags.of(0))
            } else {
                @Suppress("DEPRECATION")
                pm.getInstalledApplications(0)
            }
            var appBin = 0L
            var appData = 0L
            var appCache = 0L
            for (ai in apps) {
                val ss = runCatching {
                    ssm.queryStatsForPackage(StorageManager.UUID_DEFAULT, ai.packageName, userHandle)
                }.getOrNull() ?: continue
                appBin += ss.appBytes
                appData += ss.dataBytes
                appCache += ss.cacheBytes
            }
            if (appBin + appData + appCache <= 0L) return null
            val accounted = appBin + appData + appCache
            val remaining = max(0L, usedBytes - accounted)
            val osBytes = minOf(remaining, (usedBytes * 22L) / 100L)
            val mediaOther = max(0L, remaining - osBytes)
            val denom = max(1L, totalBytes).toDouble()
            val cats = listOf(
                StorageCatRow("Apps", appBin, appBin * 100.0 / denom),
                StorageCatRow("App Data", appData, appData * 100.0 / denom),
                StorageCatRow("Media & Other", mediaOther, mediaOther * 100.0 / denom),
                StorageCatRow("Android OS", osBytes, osBytes * 100.0 / denom),
                StorageCatRow("Caches", appCache, appCache * 100.0 / denom),
            ).filter { it.bytes > 0L }.sortedByDescending { it.bytes }
            val result = StorageBreakdownData(
                volumeName = "Internal Storage",
                totalBytes = totalBytes,
                usedBytes = usedBytes,
                freeBytes = freeBytes,
                categories = cats
            )
            cachedStorageBreakdown = result
            cachedStorageMs = nowMono
            result
        }.getOrNull()
    }
}
