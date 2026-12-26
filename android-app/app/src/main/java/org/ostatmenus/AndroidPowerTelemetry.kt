package org.ostatmenus

import android.app.AppOpsManager
import android.app.usage.NetworkStats
import android.app.usage.NetworkStatsManager
import android.app.usage.StorageStatsManager
import android.app.usage.UsageStatsManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.TrafficStats
import android.net.Uri
import android.os.Build
import android.os.Environment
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
    val mode: String, // "root", "shizuku", "usage", "sandbox"
)

data class ElevatedInspectorResult(
    val data: InspectorData,
    val sourceLabel: String,
    val elevated: Boolean,
)

object AndroidPowerTelemetry {
    @Volatile private var cachedUsageMs: Long = 0L
    @Volatile private var cachedUsageRows: List<ProcessRow> = emptyList()

    @Volatile private var cachedStorageMs: Long = 0L
    @Volatile private var cachedStorageBreakdown: StorageBreakdownData? = null

    @Volatile private var cachedAppTrafficMs: Long = 0L
    @Volatile private var cachedAppTrafficFlows: List<FlowRibbon> = emptyList()

    fun isRootAvailable(): Boolean = PowerPrivilegeBridge.isRootPresent()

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

    fun openAllFilesSettings(ctx: Context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return
        runCatching {
            val intent = Intent(
                Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                Uri.parse("package:${ctx.packageName}")
            ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            ctx.startActivity(intent)
        }.onFailure {
            runCatching {
                ctx.startActivity(
                    Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION)
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                )
            }
        }
    }

    fun hasAllFilesAccess(): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.R || Environment.isExternalStorageManager()

    fun collectProcesses(
        ctx: Context,
        rustSelfRows: List<ProcessRow>,
        rustTotalProcs: Int,
        rustTotalThreads: Int
    ): PowerProcessResult {
        // 1. Root (su) or Shizuku (ADB shell uid=2000): full system-wide toybox ps -A
        val backend = PowerPrivilegeBridge.activeBackend()
        if (BuildConfig.IS_POWER_EDITION && backend != EscalationBackend.NONE) {
            val elevRows = queryElevatedProcesses()
            if (elevRows.isNotEmpty()) {
                return PowerProcessResult(
                    rows = elevRows,
                    totalCount = elevRows.size,
                    totalThreads = max(rustTotalThreads, elevRows.size),
                    mode = if (backend == EscalationBackend.ROOT) "root" else "shizuku"
                )
            }
        }

        // 2. Non-rooted Power Edition with Usage Access:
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

    private fun queryElevatedProcesses(): List<ProcessRow> {
        val lines = PowerPrivilegeBridge.execElevated(
            "ps -A -o PID,PCPU,RSS,VSZ,TIME,S,NAME"
        ) ?: return emptyList()
        if (lines.size <= 1) return emptyList()
        val out = mutableListOf<ProcessRow>()
        for (line in lines.drop(1)) {
            val cols = line.trim().split(Regex("\\s+"), limit = 7)
            if (cols.size < 7) continue
            val pid = cols[0].toIntOrNull() ?: continue
            val cpu = cols[1].toDoubleOrNull() ?: 0.0
            val rssBytes = (cols[2].toLongOrNull() ?: 0L) * 1024L
            val vszBytes = (cols[3].toLongOrNull() ?: 0L) * 1024L
            val timeSec = parsePsTime(cols[4])
            val state = when (cols[5].firstOrNull()) {
                'R' -> "Running"
                'S' -> "Sleeping"
                'D' -> "Disk Wait"
                'I' -> "Idle"
                'Z' -> "Zombie"
                else -> cols[5]
            }
            val name = cols[6].substringAfterLast('/')
            out.add(
                ProcessRow(
                    pid = pid,
                    name = name,
                    cpuPct = cpu,
                    memoryBytes = rssBytes,
                    virtualBytes = vszBytes,
                    threads = 1,
                    cpuTimeSecs = timeSec,
                    state = state
                )
            )
        }
        return out.sortedByDescending { it.cpuPct * 100.0 + it.memoryBytes / 1e7 }.take(60)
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

    /**
     * Elevated on-demand scan for Open Ports & File Locks in Power Edition:
     * - If Root (`su`) or Shizuku (ADB shell `uid=2000`) is active: reads system-wide
     *   `/proc/net/{tcp,tcp6,udp,udp6}` (mapped via PackageManager UID lookup!),
     *   `/proc/locks` (root), and `lsof` open FDs across accessible processes.
     * - If `MANAGE_EXTERNAL_STORAGE` (All Files Access) is granted: also scans `/storage/emulated/0`
     *   for active `.lock` / `.lck` / `-wal` / `-shm` / `-journal` / `.db` lock & database artifacts.
     */
    fun scanElevatedInspector(ctx: Context, base: InspectorData?): ElevatedInspectorResult {
        val t0 = SystemClock.elapsedRealtime()
        val ports = (base?.ports ?: emptyList()).toMutableList()
        val files = (base?.files ?: emptyList()).toMutableList()
        val backend = PowerPrivilegeBridge.activeBackend()
        var elevated = false
        val sources = mutableListOf<String>()

        if (BuildConfig.IS_POWER_EDITION && backend != EscalationBackend.NONE) {
            elevated = true
            sources.add(backend.label)
            val pm = ctx.packageManager
            val uidNameCache = HashMap<Int, String>()
            fun uidToName(uid: Int): String = uidNameCache.getOrPut(uid) {
                when (uid) {
                    0 -> "root"
                    1000 -> "system_server"
                    1001 -> "radio"
                    1010 -> "wifi"
                    1027 -> "nfc"
                    2000 -> "adb/shell"
                    else -> runCatching {
                        val pkgs = pm.getPackagesForUid(uid)
                        val pkg = pkgs?.firstOrNull()
                        if (pkg != null) {
                            val ai = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                                pm.getApplicationInfo(pkg, PackageManager.ApplicationInfoFlags.of(0))
                            } else {
                                @Suppress("DEPRECATION")
                                pm.getApplicationInfo(pkg, 0)
                            }
                            pm.getApplicationLabel(ai).toString().takeIf { it.isNotBlank() }
                                ?: pkg.substringAfterLast('.')
                        } else "uid:$uid"
                    }.getOrDefault("uid:$uid")
                }
            }

            // 1. System-wide sockets from /proc/net/{tcp,tcp6,udp,udp6}
            val sockOut = PowerPrivilegeBridge.execElevated(
                "echo __TCP__; cat /proc/net/tcp 2>/dev/null; " +
                    "echo __TCP6__; cat /proc/net/tcp6 2>/dev/null; " +
                    "echo __UDP__; cat /proc/net/udp 2>/dev/null; " +
                    "echo __UDP6__; cat /proc/net/udp6 2>/dev/null"
            ) ?: emptyList()
            var proto = "TCP"
            for (raw in sockOut) {
                val line = raw.trim()
                when (line) {
                    "__TCP__" -> { proto = "TCP"; continue }
                    "__TCP6__" -> { proto = "TCP6"; continue }
                    "__UDP__" -> { proto = "UDP"; continue }
                    "__UDP6__" -> { proto = "UDP6"; continue }
                }
                if (line.isEmpty() || line.startsWith("sl")) continue
                val toks = line.split(Regex("\\s+"))
                if (toks.size < 10) continue
                val localParts = toks[1].split(":")
                if (localParts.size != 2) continue
                val port = localParts[1].toIntOrNull(16) ?: continue
                if (port == 0) continue
                val stHex = toks[3]
                val state = when {
                    proto.startsWith("UDP") -> if (stHex == "01") "ESTABLISHED" else "UDP"
                    stHex == "0A" -> "LISTEN"
                    stHex == "01" -> "ESTABLISHED"
                    stHex == "08" -> "CLOSE_WAIT"
                    stHex == "06" -> "TIME_WAIT"
                    else -> continue
                }
                val uid = toks[7].toIntOrNull() ?: 0
                val procName = uidToName(uid)
                val ipStr = decodeProcHexIp(localParts[0])
                ports.add(
                    PortRow(
                        pid = uid,
                        process = procName,
                        protocol = proto,
                        localAddr = ipStr,
                        port = port,
                        state = state
                    )
                )
            }

            // 2. System-wide /proc/locks (root) + lsof open descriptors (root & Shizuku)
            val lockOut = PowerPrivilegeBridge.execElevated(
                "echo __LOCKS__; cat /proc/locks 2>/dev/null; " +
                    "echo __LSOF__; lsof 2>/dev/null | grep -v 'Permission denied' | head -n 160"
            ) ?: emptyList()
            var sec = ""
            val lockedPids = HashSet<Int>()
            for (raw in lockOut) {
                val line = raw.trim()
                if (line == "__LOCKS__") { sec = "LOCKS"; continue }
                if (line == "__LSOF__") { sec = "LSOF"; continue }
                if (line.isEmpty()) continue
                if (sec == "LOCKS") {
                    // Example: 1: POSIX ADVISORY WRITE 1234 fd:01:98765 0 EOF
                    val toks = line.split(Regex("\\s+"))
                    if (toks.size >= 6) {
                        val lockKind = toks[1]
                        val access = toks[3]
                        val pid = toks[4].toIntOrNull() ?: 0
                        if (pid > 0) lockedPids.add(pid)
                        val inode = toks[5]
                        files.add(
                            LockFileRow(
                                pid = pid,
                                process = "PID $pid",
                                path = "$lockKind:$inode",
                                shortName = "$lockKind ($inode)",
                                category = "Lock",
                                access = access,
                                isLocked = true
                            )
                        )
                    }
                } else if (sec == "LSOF") {
                    if (line.startsWith("COMMAND")) continue
                    val toks = line.split(Regex("\\s+"), limit = 9)
                    if (toks.size < 9) continue
                    val cmdName = toks[0]
                    val pid = toks[1].toIntOrNull() ?: 0
                    val fd = toks[3]
                    val type = toks[4]
                    val path = toks[8]
                    if (type != "REG" && type != "CHR") continue
                    if (path.startsWith("/system/") && fd == "mem") continue
                    val short = path.substringAfterLast('/').ifBlank { path }
                    val isLk = pid in lockedPids || short.endsWith(".lock") || short.endsWith(".lck") ||
                        short.endsWith("-wal") || short.endsWith("-shm") || short.endsWith(".db")
                    val cat = when {
                        isLk -> "Lock"
                        path.endsWith(".sqlite") || path.endsWith(".db") -> "Database"
                        path.startsWith("/dev/") -> "Device"
                        else -> "Open File"
                    }
                    files.add(
                        LockFileRow(
                            pid = pid,
                            process = cmdName,
                            path = path,
                            shortName = short,
                            category = cat,
                            access = if (fd.endsWith("w") || fd.endsWith("u")) "RW" else "R",
                            isLocked = isLk
                        )
                    )
                }
            }
        }

        // 3. Shared storage active lock/WAL/DB scan when All Files Access is granted (no root needed!)
        if (BuildConfig.IS_POWER_EDITION && hasAllFilesAccess()) {
            val found = scanSharedStorageLocks()
            if (found.isNotEmpty()) {
                files.addAll(found)
                sources.add("Shared Storage")
            }
        }

        // Deduplicate & sort
        val dedupPorts = ports.distinctBy { "${it.pid}|${it.protocol}|${it.port}|${it.state}" }
            .sortedWith(compareBy<PortRow>({ if (it.state == "LISTEN") 0 else if (it.state == "ESTABLISHED") 1 else 2 }, { it.port }))
            .take(60)
        val dedupFiles = files.distinctBy { "${it.pid}|${it.path}" }
            .sortedWith(compareByDescending<LockFileRow> { it.isLocked }.thenBy { it.process })
            .take(60)

        // Build Sankey flows
        val portFlowMap = LinkedHashMap<Triple<String, String, String>, Int>()
        dedupPorts.forEach { p ->
            val key = Triple(p.process, ":${p.port} ${p.protocol}", p.state)
            portFlowMap[key] = (portFlowMap[key] ?: 0) + 1
        }
        val portFlows = portFlowMap.entries.map { (k, w) ->
            FlowRibbon(source = k.first, target = k.second, weight = w, tag = k.third)
        }.sortedByDescending { it.weight }.take(16)

        val fileFlowMap = LinkedHashMap<Triple<String, String, String>, Int>()
        dedupFiles.forEach { f ->
            val tag = if (f.isLocked) "LOCK" else if (f.category == "Database") "Database" else f.access
            val key = Triple(f.process, f.shortName, tag)
            fileFlowMap[key] = (fileFlowMap[key] ?: 0) + 1
        }
        val fileFlows = fileFlowMap.entries.map { (k, w) ->
            FlowRibbon(source = k.first, target = k.second, weight = w, tag = k.third)
        }.sortedByDescending { it.weight }.take(16)

        val elapsed = max(base?.scanMs ?: 0L, SystemClock.elapsedRealtime() - t0)
        val data = InspectorData(
            scanMs = elapsed,
            totalListening = dedupPorts.count { it.state == "LISTEN" },
            totalActive = dedupPorts.size,
            totalLocked = dedupFiles.count { it.isLocked },
            totalOpenWrite = dedupFiles.size,
            ports = dedupPorts,
            files = dedupFiles,
            portFlows = if (portFlows.isNotEmpty()) portFlows else (base?.portFlows ?: emptyList()),
            fileFlows = if (fileFlows.isNotEmpty()) fileFlows else (base?.fileFlows ?: emptyList())
        )
        return ElevatedInspectorResult(
            data = data,
            sourceLabel = if (sources.isEmpty()) "App Sandbox" else sources.joinToString(" + "),
            elevated = elevated
        )
    }

    private fun decodeProcHexIp(hex: String): String {
        if (hex.length == 8) {
            val v = hex.toLongOrNull(16) ?: return hex
            return "${v and 0xFF}.${(v shr 8) and 0xFF}.${(v shr 16) and 0xFF}.${(v shr 24) and 0xFF}"
        }
        if (hex.length == 32 && hex.startsWith("0000000000000000FFFF0000", ignoreCase = true)) {
            return decodeProcHexIp(hex.substring(24))
        }
        return if (hex.all { it == '0' }) "::" else "IPv6"
    }

    private fun scanSharedStorageLocks(): List<LockFileRow> {
        val root = File("/storage/emulated/0")
        if (!root.exists() || !root.canRead()) return emptyList()
        val out = mutableListOf<LockFileRow>()
        val deadline = SystemClock.elapsedRealtime() + 450L
        val queue = ArrayDeque<Pair<File, Int>>()
        queue.add(root to 0)
        var visited = 0
        while (queue.isNotEmpty() && visited < 4000 && SystemClock.elapsedRealtime() < deadline) {
            val (dir, depth) = queue.removeFirst()
            if (depth > 4) continue
            val children = dir.listFiles() ?: continue
            for (f in children) {
                visited++
                if (visited >= 4000) break
                if (f.isDirectory) {
                    if (depth < 4 && f.name != "DCIM" && f.name != "Pictures" && f.name != "Movies") {
                        queue.add(f to (depth + 1))
                    }
                } else {
                    val n = f.name.lowercase()
                    val isLk = n.endsWith(".lock") || n.endsWith(".lck") ||
                        n.endsWith("-wal") || n.endsWith("-shm") || n.endsWith("-journal")
                    val isDb = n.endsWith(".db") || n.endsWith(".sqlite") || n.endsWith(".sqlite3")
                    if (isLk || isDb) {
                        val relOwner = f.parentFile?.name?.takeIf { it.isNotBlank() } ?: "storage"
                        out.add(
                            LockFileRow(
                                pid = 0,
                                process = relOwner,
                                path = f.absolutePath,
                                shortName = f.name,
                                category = if (isLk) "Lock" else "Database",
                                access = if (isLk) "LOCK" else "RW",
                                isLocked = isLk
                            )
                        )
                        if (out.size >= 24) return out
                    }
                }
            }
        }
        return out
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

            val byPkg = LinkedHashMap<String, Pair<Long, Long>>()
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

    /**
     * Builds real interface-level Traffic Sankey flows from Android TrafficStats
     * (Wi-Fi vs Cellular boot counters, or live instantaneous RX/TX rates).
     */
    fun collectInterfaceTrafficFlows(t: MobileTelemetry, liveRate: Boolean): List<FlowRibbon> {
        val flows = mutableListOf<FlowRibbon>()
        if (liveRate) {
            val rxK = max(0, (t.netRxBps / 1024.0).toInt())
            val txK = max(0, (t.netTxBps / 1024.0).toInt())
            val rxW = if (t.netRxBps > 0.0) max(1, rxK) else 0
            val txW = if (t.netTxBps > 0.0) max(1, txK) else 0
            if (rxW > 0) flows.add(FlowRibbon("Active Link", "↓ Download", rxW, "RX"))
            if (txW > 0) flows.add(FlowRibbon("Active Link", "↑ Upload", txW, "TX"))
            if (flows.isEmpty()) {
                val totRx = max(1, (t.netTotalRx / (1024L * 1024L)).toInt())
                val totTx = max(1, (t.netTotalTx / (1024L * 1024L)).toInt())
                flows.add(FlowRibbon("Active Link", "↓ Download", totRx, "RX"))
                flows.add(FlowRibbon("Active Link", "↑ Upload", totTx, "TX"))
            }
            return flows
        }

        val totRx = TrafficStats.getTotalRxBytes().coerceAtLeast(0L)
        val totTx = TrafficStats.getTotalTxBytes().coerceAtLeast(0L)
        val mobRx = TrafficStats.getMobileRxBytes().coerceAtLeast(0L)
        val mobTx = TrafficStats.getMobileTxBytes().coerceAtLeast(0L)
        val wifiRx = (totRx - mobRx).coerceAtLeast(0L)
        val wifiTx = (totTx - mobTx).coerceAtLeast(0L)

        fun toWeight(bytes: Long): Int = ((bytes / 1024L).coerceAtMost(Int.MAX_VALUE.toLong())).toInt()

        if (wifiRx > 0L) flows.add(FlowRibbon("Wi-Fi", "↓ Download", max(1, toWeight(wifiRx)), "RX"))
        if (wifiTx > 0L) flows.add(FlowRibbon("Wi-Fi", "↑ Upload", max(1, toWeight(wifiTx)), "TX"))
        if (mobRx > 0L) flows.add(FlowRibbon("Cellular", "↓ Download", max(1, toWeight(mobRx)), "RX"))
        if (mobTx > 0L) flows.add(FlowRibbon("Cellular", "↑ Upload", max(1, toWeight(mobTx)), "TX"))
        return flows
    }

    /**
     * When Usage Access is granted in Power Edition, queries NetworkStatsManager for exact
     * per-app RX & TX bytes over the last 24 hours across Wi-Fi & Mobile (zero root required!).
     */
    fun collectAppTrafficFlows(ctx: Context): List<FlowRibbon> {
        if (!BuildConfig.IS_POWER_EDITION || !hasUsageAccess(ctx)) return emptyList()
        val nowMono = SystemClock.elapsedRealtime()
        if (nowMono - cachedAppTrafficMs < 15_000L && cachedAppTrafficFlows.isNotEmpty()) {
            return cachedAppTrafficFlows
        }
        return runCatching {
            val nsm = ctx.getSystemService(Context.NETWORK_STATS_SERVICE) as NetworkStatsManager
            val pm = ctx.packageManager
            val now = System.currentTimeMillis()
            val start = now - 24L * 3600L * 1000L
            val byUid = HashMap<Int, Pair<Long, Long>>() // uid -> (rx, tx)

            @Suppress("DEPRECATION")
            val types = listOf(ConnectivityManager.TYPE_WIFI, ConnectivityManager.TYPE_MOBILE)
            for (nt in types) {
                runCatching {
                    val ns = nsm.querySummary(nt, null, start, now)
                    val bucket = NetworkStats.Bucket()
                    while (ns.hasNextBucket()) {
                        ns.getNextBucket(bucket)
                        val uid = bucket.uid
                        if (uid < 0) continue
                        val prev = byUid[uid] ?: (0L to 0L)
                        byUid[uid] = (prev.first + bucket.rxBytes) to (prev.second + bucket.txBytes)
                    }
                    ns.close()
                }
            }

            fun uidLabel(uid: Int): String = when (uid) {
                NetworkStats.Bucket.UID_REMOVED -> "Removed Apps"
                NetworkStats.Bucket.UID_TETHERING -> "Hotspot / Tether"
                0 -> "Android Kernel"
                1000 -> "Android System"
                else -> runCatching {
                    val pkg = pm.getPackagesForUid(uid)?.firstOrNull()
                    if (pkg != null) {
                        val ai = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                            pm.getApplicationInfo(pkg, PackageManager.ApplicationInfoFlags.of(0))
                        } else {
                            @Suppress("DEPRECATION")
                            pm.getApplicationInfo(pkg, 0)
                        }
                        pm.getApplicationLabel(ai).toString().takeIf { it.isNotBlank() } ?: pkg.substringAfterLast('.')
                    } else "UID $uid"
                }.getOrDefault("UID $uid")
            }

            val top = byUid.entries
                .filter { it.value.first + it.value.second > 4096L }
                .sortedByDescending { it.value.first + it.value.second }
                .take(7)

            val out = mutableListOf<FlowRibbon>()
            for ((uid, pair) in top) {
                val name = uidLabel(uid)
                val rxKb = (pair.first / 1024L).coerceAtMost(Int.MAX_VALUE.toLong()).toInt()
                val txKb = (pair.second / 1024L).coerceAtMost(Int.MAX_VALUE.toLong()).toInt()
                if (rxKb > 0) out.add(FlowRibbon(name, "↓ Download", rxKb, "RX"))
                if (txKb > 0) out.add(FlowRibbon(name, "↑ Upload", txKb, "TX"))
            }
            cachedAppTrafficFlows = out
            cachedAppTrafficMs = nowMono
            out
        }.getOrDefault(emptyList())
    }
}
