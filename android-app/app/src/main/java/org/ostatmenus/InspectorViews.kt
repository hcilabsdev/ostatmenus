package org.ostatmenus

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.ConnectivityManager
import android.net.TrafficStats
import android.net.Uri
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.Settings
import android.telephony.TelephonyManager
import java.io.File
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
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
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import kotlin.math.max
import kotlin.math.min

data class PortRow(
    val pid: Int,
    val process: String,
    val protocol: String,
    val localAddr: String,
    val port: Int,
    val state: String,
)

data class LockFileRow(
    val pid: Int,
    val process: String,
    val path: String,
    val shortName: String,
    val category: String,
    val access: String,
    val isLocked: Boolean,
)

data class FlowRibbon(
    val source: String,
    val target: String,
    val weight: Int,
    val tag: String,
)

data class InspectorData(
    val scanMs: Long,
    val totalListening: Int,
    val totalActive: Int,
    val totalLocked: Int,
    val totalOpenWrite: Int,
    val ports: List<PortRow>,
    val files: List<LockFileRow>,
    val portFlows: List<FlowRibbon>,
    val fileFlows: List<FlowRibbon>,
)

data class StorageCatRow(
    val label: String,
    val bytes: Long,
    val pct: Double,
)

data class StorageBreakdownData(
    val volumeName: String,
    val totalBytes: Long,
    val usedBytes: Long,
    val freeBytes: Long,
    val categories: List<StorageCatRow>,
)

data class TreemapTile(
    val x: Double,
    val y: Double,
    val w: Double,
    val h: Double,
    val name: String,
    val path: String,
    val bytes: Long,
    val pct: Double,
    val category: String,
    val isDir: Boolean,
)

data class SpaceMapData(
    val rootPath: String,
    val scanMs: Long,
    val totalBytes: Long,
    val totalFiles: Int,
    val breakdown: StorageBreakdownData?,
    val rects: List<TreemapTile>,
    val largest: List<TreemapTile>,
)

fun parseInspectorJson(raw: String?): InspectorData? {
    if (raw.isNullOrBlank()) return null
    return try {
        val o = JSONObject(raw)
        val ports = mutableListOf<PortRow>()
        val pa = o.optJSONArray("ports")
        if (pa != null) {
            for (i in 0 until pa.length()) {
                val p = pa.getJSONObject(i)
                ports.add(
                    PortRow(
                        pid = p.optInt("pid"),
                        process = p.optString("process"),
                        protocol = p.optString("protocol"),
                        localAddr = p.optString("local_addr"),
                        port = p.optInt("port"),
                        state = p.optString("state"),
                    )
                )
            }
        }
        val files = mutableListOf<LockFileRow>()
        val fa = o.optJSONArray("files")
        if (fa != null) {
            for (i in 0 until fa.length()) {
                val f = fa.getJSONObject(i)
                files.add(
                    LockFileRow(
                        pid = f.optInt("pid"),
                        process = f.optString("process"),
                        path = f.optString("path"),
                        shortName = f.optString("short_name"),
                        category = f.optString("category"),
                        access = f.optString("access"),
                        isLocked = f.optBoolean("is_locked"),
                    )
                )
            }
        }
        fun parseFlows(key: String): List<FlowRibbon> {
            val out = mutableListOf<FlowRibbon>()
            val a = o.optJSONArray(key) ?: return out
            for (i in 0 until a.length()) {
                val r = a.getJSONObject(i)
                out.add(
                    FlowRibbon(
                        source = r.optString("source"),
                        target = r.optString("target"),
                        weight = max(1, r.optInt("weight", 1)),
                        tag = r.optString("tag"),
                    )
                )
            }
            return out
        }
        InspectorData(
            scanMs = o.optLong("scan_ms"),
            totalListening = o.optInt("total_listening_ports"),
            totalActive = o.optInt("total_active_ports"),
            totalLocked = o.optInt("total_locked_files"),
            totalOpenWrite = o.optInt("total_open_write_files"),
            ports = ports,
            files = files,
            portFlows = parseFlows("port_flows"),
            fileFlows = parseFlows("file_flows"),
        )
    } catch (_: Throwable) {
        null
    }
}

fun parseBreakdownObj(o: JSONObject?): StorageBreakdownData? {
    if (o == null) return null
    val cats = mutableListOf<StorageCatRow>()
    val a = o.optJSONArray("categories")
    if (a != null) {
        for (i in 0 until a.length()) {
            val c = a.getJSONObject(i)
            cats.add(StorageCatRow(c.optString("label"), c.optLong("bytes"), c.optDouble("pct")))
        }
    }
    return StorageBreakdownData(
        volumeName = o.optString("volume_name", "Internal Storage"),
        totalBytes = max(1L, o.optLong("total_bytes", 1L)),
        usedBytes = o.optLong("used_bytes"),
        freeBytes = o.optLong("free_bytes"),
        categories = cats,
    )
}

fun parseBreakdownJson(raw: String?): StorageBreakdownData? {
    if (raw.isNullOrBlank()) return null
    return try {
        parseBreakdownObj(JSONObject(raw))
    } catch (_: Throwable) {
        null
    }
}

fun parseSpaceMapJson(raw: String?): SpaceMapData? {
    if (raw.isNullOrBlank()) return null
    return try {
        val o = JSONObject(raw)
        val rects = mutableListOf<TreemapTile>()
        val ra = o.optJSONArray("rects")
        if (ra != null) {
            for (i in 0 until ra.length()) {
                val r = ra.getJSONObject(i)
                rects.add(
                    TreemapTile(
                        x = r.optDouble("x"),
                        y = r.optDouble("y"),
                        w = r.optDouble("w"),
                        h = r.optDouble("h"),
                        name = r.optString("name"),
                        path = r.optString("path"),
                        bytes = r.optLong("bytes"),
                        pct = r.optDouble("pct"),
                        category = r.optString("category"),
                        isDir = r.optBoolean("is_dir"),
                    )
                )
            }
        }
        val largest = mutableListOf<TreemapTile>()
        val la = o.optJSONArray("largest_items")
        if (la != null) {
            for (i in 0 until la.length()) {
                val r = la.getJSONObject(i)
                largest.add(
                    TreemapTile(
                        x = 0.0, y = 0.0, w = 0.0, h = 0.0,
                        name = r.optString("name"),
                        path = r.optString("path"),
                        bytes = r.optLong("bytes"),
                        pct = r.optDouble("pct"),
                        category = r.optString("category"),
                        isDir = r.optBoolean("is_dir"),
                    )
                )
            }
        }
        SpaceMapData(
            rootPath = o.optString("root_path"),
            scanMs = o.optLong("scan_ms"),
            totalBytes = o.optLong("total_bytes"),
            totalFiles = o.optInt("total_files"),
            breakdown = parseBreakdownObj(o.optJSONObject("breakdown")),
            rects = rects,
            largest = largest,
        )
    } catch (_: Throwable) {
        null
    }
}

private fun catColor(cat: String): Color {
    val s = cat.lowercase()
    return when {
        s.contains("system") && !s.contains("data") -> Color(0xFF7A8FFA)
        s.contains("app") -> Color(0xFF3DA8FF)
        s.contains("dev") || s.contains("db") -> Color(0xFFB875FA)
        s.contains("doc") -> Color(0xFF47D694)
        s.contains("media") -> Color(0xFFF56BA3)
        s.contains("cache") || s.contains("temp") -> Color(0xFFFAAD42)
        s.contains("archive") -> Color(0xFF4DD1E6)
        else -> Color(0xFF99A6BF)
    }
}

private fun tagColor(tag: String, theme: GlassTheme): Color = when (tag) {
    "LISTEN", "HTTPS" -> Color(0xFF47DB8F)
    "ESTABLISHED", "RX", "LAN" -> theme.accent
    "HTTP" -> Color(0xFF4DD1E6)
    "UDP", "Database", "SSH" -> Color(0xFFFAB342)
    "LOCK" -> Color(0xFFF55775)
    "DNS" -> Color(0xFFA88AFA)
    "RW", "TX" -> theme.secondary
    else -> Color(0xFFA88AFA)
}

@Composable
fun StorageBreakdownCard(br: StorageBreakdownData, theme: GlassTheme, onOpenSpaceMap: () -> Unit) {
    val ui = rememberUiTokens()
    GlassCardBox("STORAGE BREAKDOWN", "${fmtBytesPublic(br.usedBytes)} used", theme) {
        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height(if (ui.isTablet) 22.dp else 16.dp)
                .clip(RoundedCornerShape(8.dp))
                .background(Color.White.copy(alpha = if (theme.isLight) 0.35f else 0.10f))
        ) {
            var x = 2f
            val usable = max(10f, size.width - 4f)
            br.categories.forEach { c ->
                val bw = max(4f, (c.pct / 100.0).toFloat() * usable - 2f)
                if (x + bw <= size.width - 2f) {
                    drawRoundRect(
                        color = catColor(c.label),
                        topLeft = Offset(x, 2f),
                        size = Size(bw, max(4f, size.height - 4f)),
                        cornerRadius = CornerRadius(5f, 5f)
                    )
                    x += bw + 2f
                }
            }
        }
        br.categories.chunked(2).forEach { pair ->
            Row(Modifier.fillMaxWidth().padding(vertical = if (ui.isTablet) 3.dp else 0.dp), horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                pair.forEach { cat ->
                    Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically) {
                        Box(Modifier.size(if (ui.isTablet) 10.dp else 8.dp).clip(CircleShape).background(catColor(cat.label)))
                        Spacer(Modifier.width(8.dp))
                        Text(cat.label, color = theme.textPrimary, fontSize = ui.bodySp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                        Text(fmtBytesPublic(cat.bytes), color = theme.textSecondary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                    }
                }
                if (pair.size == 1) Spacer(Modifier.weight(1f))
            }
        }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(12.dp))
                .background(theme.accent.copy(alpha = 0.18f))
                .clickable(onClick = onOpenSpaceMap)
                .padding(horizontal = 14.dp, vertical = if (ui.isTablet) 12.dp else 9.dp)
        ) {
            Text(
                "Open Deep Storage Treemap (On-Demand) →",
                color = theme.accent,
                fontSize = ui.buttonSp,
                fontWeight = FontWeight.Bold,
            )
        }
    }
}

@Composable
fun SankeyDiagramCanvas(
    flows: List<FlowRibbon>,
    theme: GlassTheme,
    emptyMsg: String,
    allowDetailDialog: Boolean = true,
) {
    val ui = rememberUiTokens()
    var selectedNode by remember(flows) { mutableStateOf<String?>(null) }
    var showDetail by remember { mutableStateOf(false) }
    val leftTotals = remember(flows) {
        flows.groupBy { it.source }.mapValues { (_, v) -> v.sumOf { it.weight }.toDouble() }
            .entries.sortedByDescending { it.value }.take(7).map { it.key to it.value }
    }
    val leftSet = leftTotals.map { it.first }.toSet()
    val active0 = flows.filter { it.source in leftSet }
    val rightTotals = remember(flows) {
        active0.groupBy { it.target }.mapValues { (_, v) -> v.sumOf { it.weight }.toDouble() }
            .entries.sortedByDescending { it.value }.take(7).map { it.key to it.value }
    }
    val rightSet = rightTotals.map { it.first }.toSet()
    val active = active0.filter { it.target in rightSet }

    if (active.isEmpty()) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(if (ui.isTablet) 220.dp else 140.dp)
                .clip(RoundedCornerShape(12.dp))
                .background(Color.Black.copy(alpha = if (theme.isLight) 0.05f else 0.25f))
                .padding(18.dp),
            contentAlignment = Alignment.Center
        ) {
            Text(emptyMsg, color = theme.textSecondary, fontSize = ui.bodySp)
        }
        return
    }

    val nodeCols = listOf(theme.accent, Color(0xFF47DB8F), Color(0xFFB875FA), Color(0xFFFAAD42), theme.secondary, Color(0xFF4DD1E6))
    Column(verticalArrangement = Arrangement.spacedBy(if (ui.isTablet) 10.dp else 8.dp)) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(if (allowDetailDialog) (if (ui.isTablet) 280.dp else 216.dp) else 340.dp)
                .clip(RoundedCornerShape(12.dp))
                .background(Color.Black.copy(alpha = if (theme.isLight) 0.05f else 0.28f))
                .then(if (allowDetailDialog) Modifier.clickable { showDetail = true } else Modifier)
                .padding(if (ui.isTablet) 12.dp else 8.dp)
        ) {
            Row(Modifier.fillMaxSize()) {
                // Left Process Labels
                Column(
                    modifier = Modifier.weight(0.32f).fillMaxHeight(),
                    verticalArrangement = Arrangement.SpaceEvenly,
                    horizontalAlignment = Alignment.End
                ) {
                    leftTotals.forEach { (name, _) ->
                        val dim = selectedNode != null && selectedNode != name
                        Text(
                            name,
                            color = theme.textPrimary.copy(alpha = if (dim) 0.4f else 0.96f),
                            fontSize = if (ui.isTablet) 12.5.sp else 10.sp,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.padding(end = 8.dp)
                        )
                    }
                }
                // Smooth Cubic Bézier Ribbon Bay
                Canvas(modifier = Modifier.weight(0.34f).fillMaxHeight()) {
                    val padY = 8f
                    val gap = 6f
                    val availH = max(30f, size.height - padY * 2f)
                    fun col(nodes: List<Pair<String, Double>>): List<Pair<Float, Float>> {
                        val usable = max(14f, availH - gap * max(0, nodes.size - 1))
                        val tot = max(1.0, nodes.sumOf { it.second })
                        var hs = nodes.map { max(12f, (it.second / tot).toFloat() * usable) }
                        val s = hs.sum()
                        if (s > usable) hs = hs.map { it * usable / s }
                        var cur = padY
                        return hs.map { h ->
                            val r = cur to (cur + h)
                            cur += h + gap
                            r
                        }
                    }
                    val lPos = col(leftTotals)
                    val rPos = col(rightTotals)
                    val lIdx = leftTotals.withIndex().associate { it.value.first to it.index }
                    val rIdx = rightTotals.withIndex().associate { it.value.first to it.index }
                    val lCur = lPos.map { it.first }.toMutableList()
                    val rCur = rPos.map { it.first }.toMutableList()
                    val barW = 10f
                    val x0 = barW + 2f
                    val x1 = size.width - barW - 2f
                    val mx = (x0 + x1) * 0.5f

                    active.forEach { f ->
                        val li = lIdx[f.source] ?: return@forEach
                        val ri = rIdx[f.target] ?: return@forEach
                        val wt = f.weight.toDouble()
                        val lSpan = (lPos[li].second - lPos[li].first) * (wt / max(1.0, leftTotals[li].second)).toFloat()
                        val rSpan = (rPos[ri].second - rPos[ri].first) * (wt / max(1.0, rightTotals[ri].second)).toFloat()
                        val y0t = lCur[li]
                        val y0b = min(lPos[li].second, y0t + lSpan)
                        lCur[li] = y0b
                        val y1t = rCur[ri]
                        val y1b = min(rPos[ri].second, y1t + rSpan)
                        rCur[ri] = y1b

                        val focused = selectedNode == null || selectedNode == f.source || selectedNode == f.target
                        val col = tagColor(f.tag, theme)
                        val p = Path().apply {
                            moveTo(x0, y0t)
                            cubicTo(mx, y0t, mx, y1t, x1, y1t)
                            lineTo(x1, y1b)
                            cubicTo(mx, y1b, mx, y0b, x0, y0b)
                            close()
                        }
                        drawPath(p, color = col.copy(alpha = if (focused) 0.45f else 0.10f))
                        val edge = Path().apply {
                            moveTo(x0, y0t)
                            cubicTo(mx, y0t, mx, y1t, x1, y1t)
                        }
                        drawPath(edge, color = col.copy(alpha = if (focused) 0.85f else 0.18f), style = Stroke(1.5f))
                    }
                    leftTotals.forEachIndexed { i, (name, _) ->
                        val (yt, yb) = lPos[i]
                        val dim = selectedNode != null && selectedNode != name
                        drawRoundRect(
                            color = nodeCols[i % nodeCols.size].copy(alpha = if (dim) 0.35f else 1f),
                            topLeft = Offset(0f, yt),
                            size = Size(barW, max(6f, yb - yt)),
                            cornerRadius = CornerRadius(4f, 4f)
                        )
                    }
                    rightTotals.forEachIndexed { i, (name, _) ->
                        val (yt, yb) = rPos[i]
                        val tag = active.firstOrNull { it.target == name }?.tag ?: ""
                        val dim = selectedNode != null && selectedNode != name
                        drawRoundRect(
                            color = tagColor(tag, theme).copy(alpha = if (dim) 0.35f else 1f),
                            topLeft = Offset(size.width - barW, yt),
                            size = Size(barW, max(6f, yb - yt)),
                            cornerRadius = CornerRadius(4f, 4f)
                        )
                    }
                }
                // Right Port / File Labels
                Column(
                    modifier = Modifier.weight(0.34f).fillMaxHeight(),
                    verticalArrangement = Arrangement.SpaceEvenly,
                    horizontalAlignment = Alignment.Start
                ) {
                    rightTotals.forEach { (name, _) ->
                        val dim = selectedNode != null && selectedNode != name
                        Text(
                            name,
                            color = theme.textPrimary.copy(alpha = if (dim) 0.4f else 0.96f),
                            fontSize = if (ui.isTablet) 12.sp else 9.5.sp,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.padding(start = 8.dp)
                        )
                    }
                }
            }
        }
        // Filter chips + Click-to-Expand Detail pill
        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            if (allowDetailDialog) {
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(99.dp))
                        .background(theme.accent.copy(alpha = 0.22f))
                        .border(1.dp, theme.accent.copy(alpha = 0.55f), RoundedCornerShape(99.dp))
                        .clickable { showDetail = true }
                        .padding(horizontal = 10.dp, vertical = 4.dp)
                ) {
                    Text(
                        "⤢ Detail",
                        color = theme.textPrimary,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        softWrap = false,
                    )
                }
            }
            listOf<String?>(null).plus(leftTotals.map { it.first }).forEach { node ->
                val activeChip = selectedNode == node
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(99.dp))
                        .background(if (activeChip) theme.accent else Color.White.copy(alpha = 0.08f))
                        .clickable { selectedNode = if (activeChip) null else node }
                        .padding(horizontal = 10.dp, vertical = 4.dp)
                ) {
                    Text(
                        node ?: "All",
                        color = if (activeChip) Color.White else theme.textSecondary,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        softWrap = false,
                    )
                }
            }
        }
    }

    if (allowDetailDialog && showDetail) {
        Dialog(
            onDismissRequest = { showDetail = false },
            properties = DialogProperties(usePlatformDefaultWidth = false)
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth(0.95f)
                    .fillMaxHeight(0.86f)
                    .clip(RoundedCornerShape(20.dp))
                    .background(theme.bgTop)
                    .border(1.dp, theme.border, RoundedCornerShape(20.dp))
                    .padding(14.dp)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        "SANKEY FLOW DETAIL",
                        color = theme.textPrimary,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.weight(1f)
                    )
                    Text(
                        "${flows.size} flows",
                        color = theme.textSecondary,
                        fontSize = 11.sp,
                        fontFamily = FontFamily.Monospace,
                        modifier = Modifier.padding(end = 10.dp)
                    )
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(99.dp))
                            .background(Color.White.copy(alpha = 0.12f))
                            .clickable { showDetail = false }
                            .padding(horizontal = 12.dp, vertical = 5.dp)
                    ) {
                        Text("Done", color = theme.textPrimary, fontSize = 11.sp, fontWeight = FontWeight.Bold)
                    }
                }

                SankeyDiagramCanvas(
                    flows = flows,
                    theme = theme,
                    emptyMsg = emptyMsg,
                    allowDetailDialog = false,
                )

                Text(
                    "FLOW BREAKDOWN",
                    color = theme.textSecondary,
                    fontSize = 10.5.sp,
                    fontWeight = FontWeight.Bold
                )
                flows.take(30).forEach { f ->
                    val col = tagColor(f.tag, theme)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(8.dp))
                            .background(Color.White.copy(alpha = 0.05f))
                            .padding(horizontal = 10.dp, vertical = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        Text(
                            f.source,
                            color = theme.textPrimary,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(0.36f)
                        )
                        Text("→", color = theme.textSecondary, fontSize = 10.sp)
                        Text(
                            f.target,
                            color = theme.textPrimary,
                            fontSize = 10.5.sp,
                            fontFamily = FontFamily.Monospace,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(0.42f)
                        )
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(99.dp))
                                .background(col.copy(alpha = 0.18f))
                                .padding(horizontal = 6.dp, vertical = 2.dp)
                        ) {
                            Text(f.tag, color = col, fontSize = 9.sp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                        }
                        Text(
                            "×${f.weight}",
                            color = theme.textSecondary,
                            fontSize = 10.sp,
                            fontFamily = FontFamily.Monospace
                        )
                    }
                }
            }
        }
    }
}

private fun fmtNetBytes(b: Long): String {
    val v = b.toDouble().coerceAtLeast(0.0)
    return when {
        v >= 1_000_000_000.0 -> String.format("%.2f GB", v / 1_000_000_000.0)
        v >= 1_000_000.0 -> String.format("%.1f MB", v / 1_000_000.0)
        v >= 1_000.0 -> String.format("%.1f KB", v / 1_000.0)
        else -> "$b B"
    }
}

private fun fmtNetRate(bps: Double): String = "${fmtNetBytes(bps.toLong())}/s"

private fun JSONObject.optClean(key: String): String {
    if (isNull(key)) return ""
    val s = optString(key, "").trim()
    return if (s.equals("null", ignoreCase = true)) "" else s
}

private fun lanPortLabel(p: Int): String = when (p) {
    21 -> "FTP"
    22 -> "SSH"
    23 -> "Telnet"
    25 -> "SMTP"
    53 -> "DNS"
    80 -> "HTTP"
    139 -> "NetBIOS"
    443 -> "HTTPS"
    445 -> "SMB"
    548 -> "AFP"
    554 -> "RTSP"
    631 -> "IPP"
    3389 -> "RDP"
    5000 -> "UPnP/Web"
    5353 -> "mDNS"
    5900 -> "VNC"
    7000 -> "AirPlay"
    8008 -> "Cast"
    8009 -> "CastTLS"
    8080 -> "HTTP-Alt"
    8443 -> "HTTPS-Alt"
    9100 -> "Print"
    62078 -> "iOS Sync"
    else -> "TCP"
}

@Composable
private fun LanCapBadge(label: String, color: Color) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(5.dp))
            .background(color)
            .padding(horizontal = 5.dp, vertical = 2.dp),
        contentAlignment = Alignment.Center
    ) {
        Text(
            label,
            color = Color.White,
            fontSize = 9.sp,
            fontWeight = FontWeight.ExtraBold,
            fontFamily = FontFamily.Monospace,
            maxLines = 1,
            softWrap = false
        )
    }
}

@Composable
private fun PortScanLiveProgressBox(
    done: Int,
    total: Int,
    currentPort: Int,
    elapsedMs: Long,
    liveOpen: List<Pair<Int, String>>,
    theme: GlassTheme,
    onStop: () -> Unit,
) {
    val safeTot = max(1, total)
    val frac = (done.toFloat() / safeTot.toFloat()).coerceIn(0.02f, 1f)
    val pct = ((done * 100L) / safeTot).toInt().coerceIn(0, 100)
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(10.dp))
            .background(Color.White.copy(alpha = if (theme.isLight) 0.35f else 0.07f))
            .padding(9.dp),
        verticalArrangement = Arrangement.spacedBy(5.dp)
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(6.dp)
                .clip(RoundedCornerShape(3.dp))
                .background(Color.White.copy(alpha = 0.12f))
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth(frac)
                    .fillMaxHeight()
                    .clip(RoundedCornerShape(3.dp))
                    .background(Brush.horizontalGradient(listOf(Color(0xFFFAAD42), Color(0xFF38C77A))))
            )
        }
        Row(
            Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            Text(
                "Port ${if (currentPort > 0) currentPort else done} / $safeTot · ${"%.1f".format(elapsedMs / 1000.0)}s",
                color = theme.textPrimary,
                fontSize = 10.sp,
                fontFamily = FontFamily.Monospace,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f)
            )
            Text(
                "$pct% · ${liveOpen.size} open",
                color = Color(0xFF47DB8F),
                fontSize = 10.sp,
                fontFamily = FontFamily.Monospace,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
                softWrap = false
            )
        }
        if (liveOpen.isNotEmpty()) {
            Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                liveOpen.takeLast(12).forEach { (pn, svc) ->
                    Box(Modifier.clip(RoundedCornerShape(7.dp)).background(Color(0xFF38C77A).copy(alpha = 0.18f)).padding(horizontal = 6.dp, vertical = 2.dp)) {
                        Text(":$pn $svc", color = Color(0xFF47DB8F), fontSize = 9.5.sp, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                    }
                }
            }
        }
    }
}

@Composable
fun AndroidNetworkSection(t: MobileTelemetry, theme: GlassTheme, initialSubTab: Int = 0) {
    val ui = rememberUiTokens()
    var subTab by remember(initialSubTab) { mutableIntStateOf(initialSubTab.coerceIn(0, 5)) } // 0 Traffic, 1 Info, 2 LAN, 3 Tools, 4 Speed, 5 Ports
    var trafficSankeyMode by remember { mutableIntStateOf(0) } // 0 Hosts (Default), 1 Interfaces (Boot), 2 Live Rate, 3 Top Apps (24h)
    var hostTrafficFlows by remember { mutableStateOf<List<FlowRibbon>>(emptyList()) }
    var hostTrafficSource by remember { mutableStateOf("Active Hosts") }
    var hostTrafficRefreshGen by remember { mutableIntStateOf(0) }
    var appTrafficFlows by remember { mutableStateOf<List<FlowRibbon>>(emptyList()) }
    var inspector by remember { mutableStateOf<InspectorData?>(null) }
    var portsSource by remember { mutableStateOf("App Sandbox") }
    var portsEscMsg by remember { mutableStateOf<String?>(null) }
    val privGen by PowerPrivilegeBridge.privilegeGen
    var netInfoJson by remember { mutableStateOf<JSONObject?>(null) }
    var publicIpGeoJson by remember { mutableStateOf<JSONObject?>(null) }
    var loadingGeo by remember { mutableStateOf(false) }
    var selectedRouteHop by remember { mutableStateOf<String?>(null) }
    var lanMode by remember { mutableIntStateOf(0) }
    var lanSubnet by remember { mutableStateOf("") }
    var lanJson by remember { mutableStateOf<JSONObject?>(null) }
    var bonjourJson by remember { mutableStateOf<JSONObject?>(null) }
    var upnpJson by remember { mutableStateOf<JSONObject?>(null) }
    var lanScanning by remember { mutableStateOf(false) }
    var lanDone by remember { mutableIntStateOf(0) }
    var lanTotal by remember { mutableIntStateOf(254) }
    var lanFound by remember { mutableIntStateOf(0) }
    var lanCurrentIp by remember { mutableStateOf("") }
    var lanStage by remember { mutableStateOf("") }
    var lanElapsedMs by remember { mutableLongStateOf(0L) }
    var expandedHostIp by remember { mutableStateOf<String?>(null) }
    var expandedBonjourKey by remember { mutableStateOf<String?>(null) }
    var expandedUpnpKey by remember { mutableStateOf<String?>(null) }
    var hostFilter by remember { mutableStateOf("") }
    var hostPortScans by remember { mutableStateOf<Map<String, JSONObject>>(emptyMap()) }
    var hostScanningIp by remember { mutableStateOf<String?>(null) }
    var portScanMode by remember { mutableStateOf("common") } // "common" or "all"
    var portScanDone by remember { mutableIntStateOf(0) }
    var portScanTotal by remember { mutableIntStateOf(44) }
    var portScanCurrent by remember { mutableIntStateOf(0) }
    var portScanLiveOpen by remember { mutableStateOf<List<Pair<Int, String>>>(emptyList()) }
    var portScanElapsedMs by remember { mutableLongStateOf(0L) }
    var toolKind by remember { mutableIntStateOf(0) } // 0 Ping, 1 Route, 2 Ports, 3 Whois, 4 DNS, 5 MAC, 6 IPCalc
    var toolInput by remember { mutableStateOf("1.1.1.1") }
    var dnsType by remember { mutableStateOf("ALL") }
    var toolOutJson by remember { mutableStateOf<JSONObject?>(null) }
    var pingRunning by remember { mutableStateOf(false) }
    var pingProto by remember { mutableStateOf("ICMP") }
    var pingCount by remember { mutableIntStateOf(10) } // 0 = continuous
    var pingIntervalMs by remember { mutableIntStateOf(500) }
    var pingPayload by remember { mutableIntStateOf(56) }
    var pingDf by remember { mutableStateOf(false) }
    var pingPort by remember { mutableIntStateOf(443) }
    var pingLiveJson by remember { mutableStateOf<JSONObject?>(null) }
    var speedJson by remember { mutableStateOf<JSONObject?>(null) }
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val ctx = LocalContext.current

    fun enrichAndroidNetInfo(base: JSONObject) {
        try {
            val cm = ctx.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
            val active = cm?.activeNetwork
            val lp = active?.let { cm.getLinkProperties(it) }
            val conn = base.optJSONObject("connection")
            if (lp != null && conn != null) {
                val dns4 = org.json.JSONArray()
                val dns6 = org.json.JSONArray()
                lp.dnsServers.forEach { addr ->
                    val ha = addr.hostAddress ?: return@forEach
                    if (ha.contains(":")) dns6.put(ha) else dns4.put(ha)
                }
                if (dns4.length() > 0) conn.put("dns_servers_v4", dns4)
                if (dns6.length() > 0) conn.put("dns_servers_v6", dns6)
                lp.routes.forEach { rt ->
                    val gw = rt.gateway?.hostAddress ?: return@forEach
                    if (rt.isDefaultRoute) {
                        if (!gw.contains(":") && conn.optClean("default_gateway_v4").isBlank()) {
                            conn.put("default_gateway_v4", gw)
                        } else if (gw.contains(":") && gw != "::" && conn.optClean("default_gateway_v6").isBlank()) {
                            conn.put("default_gateway_v6", gw)
                        }
                    }
                }
                lp.httpProxy?.let { px ->
                    if (!px.host.isNullOrBlank()) conn.put("http_proxy", "${px.host}:${px.port}")
                }
            }
            val totRx = TrafficStats.getTotalRxBytes().coerceAtLeast(0L)
            val totTx = TrafficStats.getTotalTxBytes().coerceAtLeast(0L)
            val mobRx = TrafficStats.getMobileRxBytes().coerceAtLeast(0L)
            val mobTx = TrafficStats.getMobileTxBytes().coerceAtLeast(0L)
            val wifi = base.optJSONObject("wifi")
            if (wifi != null && wifi.optLong("rx_since_boot_bytes", 0L) == 0L && wifi.optLong("tx_since_boot_bytes", 0L) == 0L) {
                wifi.put("rx_since_boot_bytes", (totRx - mobRx).coerceAtLeast(0L))
                wifi.put("tx_since_boot_bytes", (totTx - mobTx).coerceAtLeast(0L))
            }
            val tm = ctx.getSystemService(Context.TELEPHONY_SERVICE) as? TelephonyManager
            val netType = runCatching {
                @Suppress("DEPRECATION")
                val nt = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) tm?.dataNetworkType else tm?.networkType
                when (nt) {
                    TelephonyManager.NETWORK_TYPE_NR -> "5G"
                    TelephonyManager.NETWORK_TYPE_LTE -> "LTE"
                    TelephonyManager.NETWORK_TYPE_HSPAP, TelephonyManager.NETWORK_TYPE_HSPA, TelephonyManager.NETWORK_TYPE_UMTS -> "3G"
                    TelephonyManager.NETWORK_TYPE_EDGE, TelephonyManager.NETWORK_TYPE_GPRS -> "2G"
                    else -> null
                }
            }.getOrNull()
            if (netType != null) {
                val sim = base.optJSONObject("data_sim") ?: JSONObject().also {
                    it.put("connected", true); it.put("interface", "rmnet"); base.put("data_sim", it)
                }
                sim.put("network_type", netType)
                if (sim.optLong("rx_since_boot_bytes", 0L) == 0L) sim.put("rx_since_boot_bytes", mobRx)
                if (sim.optLong("tx_since_boot_bytes", 0L) == 0L) sim.put("tx_since_boot_bytes", mobTx)
            }
        } catch (_: Throwable) {}
    }

    fun runInspect(elevated: Boolean = false) {
        if (busy) return
        if (elevated) {
            val (ready, msg) = PowerPrivilegeBridge.requestEscalation(ctx)
            portsEscMsg = msg
            if (!ready) return
        }
        busy = true
        scope.launch {
            val res = withContext(Dispatchers.IO) {
                val base = parseInspectorJson(OStatBridge.safeInspectJson())
                AndroidPowerTelemetry.scanElevatedInspector(ctx, base)
            }
            inspector = res.data
            portsSource = res.sourceLabel
            if (res.elevated) portsEscMsg = "Elevated via ${res.sourceLabel}"
            busy = false
        }
    }

    LaunchedEffect(privGen) {
        if (privGen > 0 && subTab == 5 && PowerPrivilegeBridge.activeBackend() != EscalationBackend.NONE) {
            runInspect(elevated = false)
        }
    }

    fun runPublicIpGeo(ip: String) {
        if (loadingGeo) return
        loadingGeo = true
        scope.launch {
            publicIpGeoJson = withContext(Dispatchers.IO) {
                OStatBridge.safeNetAnalyzerJson("geo", ip)?.let { runCatching { JSONObject(it) }.getOrNull() }
            }
            loadingGeo = false
        }
    }

    fun runNetInfo(fetchExt: Boolean = false) {
        if (busy) return
        busy = true
        scope.launch {
            val base = withContext(Dispatchers.IO) {
                OStatBridge.safeNetAnalyzerJson("info")?.let { runCatching { JSONObject(it) }.getOrNull() }
            }
            if (base != null) {
                enrichAndroidNetInfo(base)
                if (fetchExt) {
                    val ext = withContext(Dispatchers.IO) {
                        OStatBridge.safeNetAnalyzerJson("external_ip")?.let { runCatching { JSONObject(it) }.getOrNull() }
                    }
                    val conn = base.optJSONObject("connection")
                    if (conn != null && ext != null) {
                        if (!ext.isNull("ipv4")) conn.put("external_ipv4", ext.optString("ipv4"))
                        if (!ext.isNull("ipv6")) conn.put("external_ipv6", ext.optString("ipv6"))
                    }
                }
            }
            netInfoJson = base
            busy = false
        }
    }

    fun stopLan() {
        scope.launch(Dispatchers.IO) {
            OStatBridge.safeNetAnalyzerJson("lan_cancel")
        }
    }

    fun runLan() {
        if (lanScanning) {
            stopLan()
            return
        }
        if (busy) return
        busy = true
        lanScanning = true
        lanDone = 0
        lanTotal = if (lanMode == 0) 254 else 100
        lanFound = 0
        lanCurrentIp = ""
        lanStage = when (lanMode) {
            0 -> "Sweeping local /24 subnet…"
            1 -> "Listening for Bonjour / mDNS replies…"
            else -> "Discovering UPnP / SSDP & XML metadata…"
        }
        val tStart = System.currentTimeMillis()
        lanElapsedMs = 0L

        val pollJob = scope.launch {
            while (lanScanning) {
                lanElapsedMs = System.currentTimeMillis() - tStart
                if (lanMode == 0) {
                    val prog = withContext(Dispatchers.IO) {
                        OStatBridge.safeNetAnalyzerJson("lan_progress")?.let { runCatching { JSONObject(it) }.getOrNull() }
                    }
                    if (prog != null) {
                        lanDone = prog.optInt("done", lanDone)
                        lanTotal = max(1, prog.optInt("total", 254))
                        lanFound = prog.optInt("found", lanFound)
                        val cur = prog.optClean("current_ip")
                        if (cur.isNotBlank()) lanCurrentIp = cur
                        val stg = prog.optClean("stage")
                        if (stg.isNotBlank()) lanStage = stg
                    }
                } else {
                    val estTotal = if (lanMode == 1) 1600L else 1900L
                    lanTotal = 100
                    lanDone = ((lanElapsedMs * 95L) / estTotal).toInt().coerceIn(5, 95)
                }
                delay(140)
            }
        }

        scope.launch {
            val action = when (lanMode) { 0 -> "lan"; 1 -> "bonjour"; else -> "upnp" }
            val obj = withContext(Dispatchers.IO) {
                val mlock = if (lanMode == 1 || lanMode == 2) {
                    runCatching {
                        val wm = ctx.applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
                        wm?.createMulticastLock("ostatmenus_lan")?.apply {
                            setReferenceCounted(true)
                            acquire()
                        }
                    }.getOrNull()
                } else null
                try {
                    OStatBridge.safeNetAnalyzerJson(action, if (lanMode == 0) lanSubnet.trim() else "")?.let { runCatching { JSONObject(it) }.getOrNull() }
                } finally {
                    runCatching { if (mlock?.isHeld == true) mlock.release() }
                }
            }
            when (lanMode) {
                0 -> lanJson = obj
                1 -> bonjourJson = obj
                else -> upnpJson = obj
            }
            lanDone = lanTotal
            lanScanning = false
            pollJob.cancel()
            busy = false
        }
    }

    fun stopPortScan() {
        scope.launch(Dispatchers.IO) {
            OStatBridge.safeNetAnalyzerJson("port_cancel")
        }
    }

    fun runFullHostPortScan(ip: String, mode: String = "common", alsoUpdateTools: Boolean = false) {
        if (hostScanningIp != null) {
            stopPortScan()
            return
        }
        hostScanningIp = ip
        portScanDone = 0
        portScanTotal = if (mode == "all") 65535 else 44
        portScanCurrent = 0
        portScanLiveOpen = emptyList()
        val tStart = System.currentTimeMillis()
        portScanElapsedMs = 0L

        val pollJob = scope.launch {
            while (hostScanningIp != null) {
                portScanElapsedMs = System.currentTimeMillis() - tStart
                val prog = withContext(Dispatchers.IO) {
                    OStatBridge.safeNetAnalyzerJson("port_progress")?.let { runCatching { JSONObject(it) }.getOrNull() }
                }
                if (prog != null) {
                    portScanDone = prog.optInt("done", portScanDone)
                    portScanTotal = max(1, prog.optInt("total", portScanTotal))
                    portScanCurrent = prog.optInt("current_port", portScanCurrent)
                    val arr = prog.optJSONArray("open_ports")
                    if (arr != null) {
                        val live = mutableListOf<Pair<Int, String>>()
                        for (i in 0 until arr.length()) {
                            val po = arr.getJSONObject(i)
                            val pn = po.optInt("port")
                            if (pn > 0) live.add(pn to po.optClean("service").ifBlank { lanPortLabel(pn) })
                        }
                        portScanLiveOpen = live
                    }
                }
                delay(140)
            }
        }

        scope.launch {
            val res = withContext(Dispatchers.IO) {
                OStatBridge.safeNetAnalyzerJson("ports", ip, mode)?.let { runCatching { JSONObject(it) }.getOrNull() }
            }
            pollJob.cancel()
            if (res != null) {
                hostPortScans = hostPortScans + (ip to res)
                if (alsoUpdateTools) toolOutJson = res
            }
            portScanDone = portScanTotal
            hostScanningIp = null
        }
    }

    fun stopPing() {
        scope.launch(Dispatchers.IO) {
            OStatBridge.safeNetAnalyzerJson("ping_cancel")
        }
    }

    fun runProPing(target: String) {
        if (pingRunning) {
            stopPing()
            return
        }
        val clean = target.trim()
        if (clean.isEmpty()) return
        pingRunning = true
        val spec = "$pingCount|$pingProto|$pingIntervalMs|$pingPayload|${if (pingDf) 1 else 0}|$pingPort"

        val pollJob = scope.launch {
            while (pingRunning) {
                val prog = withContext(Dispatchers.IO) {
                    OStatBridge.safeNetAnalyzerJson("ping_progress")?.let { runCatching { JSONObject(it) }.getOrNull() }
                }
                if (prog != null && prog.optClean("host").isNotBlank()) {
                    pingLiveJson = prog
                    toolOutJson = prog
                }
                delay(150)
            }
        }

        scope.launch {
            val res = withContext(Dispatchers.IO) {
                OStatBridge.safeNetAnalyzerJson("ping", clean, spec)?.let { runCatching { JSONObject(it) }.getOrNull() }
            }
            pollJob.cancel()
            if (res != null) {
                pingLiveJson = res
                toolOutJson = res
            }
            pingRunning = false
        }
    }

    fun runTool() {
        if (toolKind == 0) {
            runProPing(toolInput)
            return
        }
        if (toolKind == 2) {
            if (toolInput.isBlank()) return
            runFullHostPortScan(toolInput.trim(), portScanMode, alsoUpdateTools = true)
            return
        }
        if (busy || toolInput.isBlank()) return
        busy = true
        scope.launch {
            val obj = withContext(Dispatchers.IO) {
                val raw = when (toolKind) {
                    0 -> OStatBridge.safeNetAnalyzerJson("ping", toolInput, "$pingCount|$pingProto|$pingIntervalMs|$pingPayload|${if (pingDf) 1 else 0}|$pingPort")
                    1 -> OStatBridge.safeNetAnalyzerJson("route", toolInput)
                    2 -> OStatBridge.safeNetAnalyzerJson("ports", toolInput, portScanMode)
                    3 -> OStatBridge.safeNetAnalyzerJson("whois", toolInput)
                    4 -> OStatBridge.safeNetAnalyzerJson("dns", toolInput, dnsType)
                    5 -> OStatBridge.safeNetAnalyzerJson("mac", toolInput)
                    else -> OStatBridge.safeNetAnalyzerJson("ipcalc", toolInput)
                }
                raw?.let { runCatching { JSONObject(it) }.getOrNull() }
            }
            toolOutJson = obj
            busy = false
        }
    }

    fun runSpeed() {
        if (busy) return
        busy = true
        scope.launch {
            speedJson = withContext(Dispatchers.IO) {
                OStatBridge.safeNetAnalyzerJson("speed")?.let { runCatching { JSONObject(it) }.getOrNull() }
            }
            busy = false
        }
    }

    val vpnStatus = remember(t.netRxBps, t.netTxBps, netInfoJson) {
        AndroidPowerTelemetry.detectAndroidVpn(ctx)
    }

    LaunchedEffect(initialSubTab) {
        if (initialSubTab == 1 && netInfoJson == null) runNetInfo()
        if (initialSubTab == 5 && inspector == null) runInspect()
    }

    Column(verticalArrangement = Arrangement.spacedBy(ui.sectionGap)) {
        if (vpnStatus.active) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(Color(0xFF1EB87D).copy(alpha = if (theme.isLight) 0.16f else 0.18f))
                    .border(1.dp, Color(0xFF2AD996).copy(alpha = 0.50f), RoundedCornerShape(14.dp))
                    .padding(horizontal = 14.dp, vertical = if (ui.isTablet) 12.dp else 9.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Text("🔒", fontSize = if (ui.isTablet) 20.sp else 16.sp)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(
                        "VPN ACTIVE · ${vpnStatus.protocol ?: "VPN"} (${vpnStatus.ifaceName ?: "tun0"})",
                        color = Color(0xFF2AD996),
                        fontSize = ui.bodySp,
                        fontWeight = FontWeight.ExtraBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Text(
                        "${vpnStatus.ipv4?.let { "Tunnel $it · " } ?: ""}WAN IP, DNS, Ping, Route & Speed traverse VPN; LAN uses physical Wi-Fi.",
                        color = theme.textSecondary,
                        fontSize = ui.captionSp,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }
        }
        Row(
            Modifier
                .fillMaxWidth()
                .then(if (!ui.isTablet) Modifier.horizontalScroll(rememberScrollState()) else Modifier),
            horizontalArrangement = Arrangement.spacedBy(if (ui.isTablet) 8.dp else 6.dp)
        ) {
            listOf(0 to "Traffic", 1 to "Info", 2 to "LAN", 3 to "Tools", 4 to "Speed", 5 to "Ports").forEach { (idx, lbl) ->
                val active = subTab == idx
                Box(
                    modifier = Modifier
                        .then(if (ui.isTablet) Modifier.weight(1f) else Modifier)
                        .clip(RoundedCornerShape(99.dp))
                        .background(if (active) theme.accent else Color.White.copy(alpha = if (theme.isLight) 0.35f else 0.08f))
                        .border(1.dp, if (active) theme.accent else theme.border.copy(alpha = 0.35f), RoundedCornerShape(99.dp))
                        .clickable {
                            subTab = idx
                            if (idx == 1 && netInfoJson == null) runNetInfo()
                            if (idx == 5 && inspector == null) runInspect()
                        }
                        .padding(horizontal = ui.pillPadH, vertical = ui.pillPadV),
                    contentAlignment = Alignment.Center
                ) {
                    Text(lbl, color = if (active) Color.White else theme.textPrimary, fontSize = ui.buttonSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                }
            }
        }

        when (subTab) {
            0 -> {
                LaunchedEffect(trafficSankeyMode, privGen, lanJson, netInfoJson, hostTrafficRefreshGen) {
                    if (trafficSankeyMode == 0) {
                        val (hf, src) = withContext(Dispatchers.IO) {
                            AndroidPowerTelemetry.collectHostTrafficFlows(
                                ctx = ctx,
                                t = t,
                                netInfoJson = netInfoJson,
                                lanJson = lanJson,
                                forceRefresh = hostTrafficRefreshGen > 0
                            )
                        }
                        hostTrafficFlows = hf
                        hostTrafficSource = src
                    } else if (trafficSankeyMode == 3) {
                        appTrafficFlows = withContext(Dispatchers.IO) {
                            AndroidPowerTelemetry.collectAppTrafficFlows(ctx)
                        }
                    }
                }
                val trafficFlows = remember(trafficSankeyMode, t.netRxBps, t.netTxBps, t.netTotalRx, t.netTotalTx, hostTrafficFlows, appTrafficFlows) {
                    when (trafficSankeyMode) {
                        0 -> hostTrafficFlows
                        1 -> AndroidPowerTelemetry.collectInterfaceTrafficFlows(t, liveRate = false)
                        2 -> AndroidPowerTelemetry.collectInterfaceTrafficFlows(t, liveRate = true)
                        else -> appTrafficFlows
                    }
                }
                BentoRow(
                    leftWeight = 0.95f,
                    rightWeight = 1.05f,
                    left = {
                        NetworkGlassCard(t, theme)
                        GlassCardBox("THROUGHPUT & SOCKETS", "Live Counters", theme) {
                            InfoRow("Download Rate", fmtNetRate(t.netRxBps), theme)
                            InfoRow("Upload Rate", fmtNetRate(t.netTxBps), theme)
                            InfoRow("Received Since Boot", fmtNetBytes(t.netTotalRx), theme)
                            InfoRow("Sent Since Boot", fmtNetBytes(t.netTotalTx), theme)
                            InfoRow("TCP Sockets", "${t.tcpEstablished} established · ${t.tcpListen} listen", theme)
                            InfoRow("UDP Sockets", "${t.udpSockets} active", theme)
                        }
                    },
                    right = {
                        GlassCardBox(
                            "TRAFFIC FLOW SANKEY",
                            when (trafficSankeyMode) {
                                0 -> hostTrafficSource
                                1 -> "Boot Volume"
                                2 -> "↓${fmtNetRate(t.netRxBps)} · ↑${fmtNetRate(t.netTxBps)}"
                                else -> "24h Per-App"
                            },
                            theme
                        ) {
                            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                                listOf(0 to "Hosts", 1 to "Ifaces", 2 to "Live", 3 to "Apps").forEach { (m, l) ->
                                    val act = trafficSankeyMode == m
                                    Box(
                                        Modifier.weight(1f).clip(RoundedCornerShape(99.dp))
                                            .background(if (act) theme.accent else Color.White.copy(alpha = 0.08f))
                                            .clickable { trafficSankeyMode = m }
                                            .padding(vertical = if (ui.isTablet) 8.dp else 6.dp),
                                        contentAlignment = Alignment.Center
                                    ) { Text(l, color = if (act) Color.White else theme.textPrimary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                }
                                if (trafficSankeyMode == 0) {
                                    Box(
                                        Modifier.clip(RoundedCornerShape(99.dp))
                                            .background(Color.White.copy(alpha = 0.10f))
                                            .clickable { hostTrafficRefreshGen++ }
                                            .padding(horizontal = 11.dp, vertical = if (ui.isTablet) 8.dp else 6.dp),
                                        contentAlignment = Alignment.Center
                                    ) { Text("↻", color = theme.textPrimary, fontSize = ui.buttonSp, fontWeight = FontWeight.Bold) }
                                }
                            }
                            if (trafficSankeyMode == 0 && BuildConfig.IS_POWER_EDITION && PowerPrivilegeBridge.activeBackend() == EscalationBackend.NONE) {
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(theme.accent.copy(alpha = 0.14f))
                                        .clickable {
                                            if (PowerPrivilegeBridge.isShizukuRunning()) {
                                                PowerPrivilegeBridge.requestEscalation(ctx)
                                            } else {
                                                hostTrafficRefreshGen++
                                            }
                                        }
                                        .padding(horizontal = 10.dp, vertical = 6.dp)
                                ) {
                                    Text(
                                        if (PowerPrivilegeBridge.isShizukuRunning()) {
                                            "Authorize Shizuku for Live App → Remote Host Flows →"
                                        } else {
                                            "Tip: Enable Shizuku / Root in Settings for Per-App Remote Hosts"
                                        },
                                        color = theme.accent,
                                        fontSize = ui.captionSp,
                                        fontWeight = FontWeight.SemiBold,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                }
                            }
                            if (trafficSankeyMode == 3 && BuildConfig.IS_POWER_EDITION && !AndroidPowerTelemetry.hasUsageAccess(ctx)) {
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(Color(0xFFFAAD42).copy(alpha = 0.16f))
                                        .clickable { AndroidPowerTelemetry.openUsageAccessSettings(ctx) }
                                        .padding(horizontal = 10.dp, vertical = 7.dp)
                                ) {
                                    Text(
                                        "Unlock Per-App Traffic Flow (Usage Access) →",
                                        color = Color(0xFFFAAD42),
                                        fontSize = ui.captionSp,
                                        fontWeight = FontWeight.Bold,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                }
                            }
                            SankeyDiagramCanvas(
                                flows = trafficFlows,
                                theme = theme,
                                emptyMsg = when (trafficSankeyMode) {
                                    0 -> "Scanning active network hosts…"
                                    3 -> "Grant Usage Access in Power Edition to map 24h per-app Download / Upload ribbons."
                                    else -> "Waiting for active network traffic…"
                                }
                            )
                            if (trafficSankeyMode == 0) {
                                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                    listOf(
                                        Color(0xFF47DB8F) to "HTTPS",
                                        theme.accent to "TCP / LAN",
                                        Color(0xFFA88AFA) to "DNS",
                                        Color(0xFFFAB342) to "UDP"
                                    ).forEach { (c, lbl) ->
                                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                                            Box(Modifier.size(8.dp).clip(CircleShape).background(c))
                                            Text(lbl, color = theme.textSecondary, fontSize = ui.captionSp, maxLines = 1, softWrap = false)
                                        }
                                    }
                                }
                            } else {
                                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                                        Box(Modifier.size(8.dp).clip(CircleShape).background(theme.accent))
                                        Text("↓ Download (RX)", color = theme.textSecondary, fontSize = ui.captionSp)
                                    }
                                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                                        Box(Modifier.size(8.dp).clip(CircleShape).background(theme.secondary))
                                        Text("↑ Upload (TX)", color = theme.textSecondary, fontSize = ui.captionSp)
                                    }
                                }
                            }
                        }
                    }
                )
            }
            1 -> {
                val conn = netInfoJson?.optJSONObject("connection")
                val wifi = netInfoJson?.optJSONObject("wifi")
                val sim = netInfoJson?.optJSONObject("data_sim")
                BentoRow(
                    leftWeight = 1f,
                    rightWeight = 1f,
                    left = {
                        GlassCardBox("CONNECTION", netInfoJson?.optString("timestamp") ?: "On-Demand", theme) {
                            Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                Box(
                                    Modifier.clip(RoundedCornerShape(99.dp)).background(theme.accent)
                                        .clickable { runNetInfo(fetchExt = true) }.padding(horizontal = ui.pillPadH, vertical = ui.pillPadV)
                                ) { Text(if (busy) "Loading…" else "↻ Refresh & Ext IP", color = Color.White, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                Box(
                                    Modifier.clip(RoundedCornerShape(99.dp)).background(Color.White.copy(alpha = 0.12f))
                                        .clickable { toolKind = 5; toolInput = wifi?.optString("bssid")?.takeIf { it.isNotBlank() } ?: "00:00:5e:00:53:01"; subTab = 3; runTool() }
                                        .padding(horizontal = 12.dp, vertical = ui.pillPadV)
                                ) { Text("MAC", color = theme.textPrimary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                Box(
                                    Modifier.clip(RoundedCornerShape(99.dp)).background(Color.White.copy(alpha = 0.12f))
                                        .clickable { toolKind = 6; toolInput = (wifi?.optString("ipv4")?.takeIf { it.isNotBlank() } ?: "198.51.100.10") + "/24"; subTab = 3; runTool() }
                                        .padding(horizontal = 12.dp, vertical = ui.pillPadV)
                                ) { Text("IP Calc", color = theme.textPrimary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                Box(
                                    Modifier.clip(RoundedCornerShape(99.dp)).background(Color.White.copy(alpha = 0.12f))
                                        .clickable {
                                            val rep = OStatBridge.safeNetAnalyzerJson("report")?.let { runCatching { JSONObject(it).optString("report") }.getOrNull() } ?: ""
                                            if (rep.isNotBlank()) {
                                                val sendIntent = Intent(Intent.ACTION_SEND).apply {
                                                    type = "text/plain"
                                                    putExtra(Intent.EXTRA_TEXT, rep)
                                                }
                                                ctx.startActivity(Intent.createChooser(sendIntent, "Share Network Report"))
                                            }
                                        }
                                        .padding(horizontal = 12.dp, vertical = ui.pillPadV)
                                ) { Text("Share", color = theme.accent, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                            }
                            if (conn != null) {
                                val dns4 = (0 until (conn.optJSONArray("dns_servers_v4")?.length() ?: 0))
                                    .mapNotNull { conn.optJSONArray("dns_servers_v4")?.optString(it) }.joinToString(", ").ifBlank { "N/A" }
                                val ext4 = conn.optClean("external_ipv4")
                                val ext6 = conn.optClean("external_ipv6")
                                InfoRow("Default Gateway IP", conn.optClean("default_gateway_v4").ifBlank { "N/A" }, theme)
                                InfoRow("DNS Server IP", dns4, theme)
                                Row(
                                    Modifier.fillMaxWidth().padding(vertical = 2.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                                ) {
                                    Text("External IPv4", color = theme.textSecondary, fontSize = ui.bodySp)
                                    Spacer(Modifier.weight(1f))
                                    if (ext4.isNotBlank()) {
                                        Box(
                                            modifier = Modifier
                                                .clip(RoundedCornerShape(99.dp))
                                                .background(theme.accent.copy(alpha = 0.20f))
                                                .clickable { runPublicIpGeo(ext4) }
                                                .padding(horizontal = 11.dp, vertical = 5.dp)
                                        ) {
                                            Text(
                                                if (loadingGeo) "$ext4 · Locating…" else "$ext4 📍",
                                                color = theme.accent,
                                                fontSize = ui.captionSp,
                                                fontWeight = FontWeight.Bold,
                                                fontFamily = FontFamily.Monospace,
                                                maxLines = 1,
                                                softWrap = false
                                            )
                                        }
                                    } else {
                                        Box(
                                            modifier = Modifier
                                                .clip(RoundedCornerShape(99.dp))
                                                .background(Color.White.copy(alpha = 0.10f))
                                                .clickable {
                                                    runNetInfo(fetchExt = true)
                                                    runPublicIpGeo("")
                                                }
                                                .padding(horizontal = 11.dp, vertical = 5.dp)
                                        ) {
                                            Text("Tap to Fetch & Locate 📍", color = theme.accent, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                        }
                                    }
                                }
                                if (ext6.isNotBlank()) {
                                    Row(
                                        Modifier.fillMaxWidth().padding(vertical = 2.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                                    ) {
                                        Text("External IPv6", color = theme.textSecondary, fontSize = ui.bodySp)
                                        Spacer(Modifier.weight(1f))
                                        Text(
                                            "$ext6 📍",
                                            color = theme.accent,
                                            fontSize = ui.captionSp,
                                            fontWeight = FontWeight.Bold,
                                            fontFamily = FontFamily.Monospace,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                            modifier = Modifier.clickable { runPublicIpGeo(ext6) }
                                        )
                                    }
                                }
                                InfoRow("Gateway IPv6", conn.optClean("default_gateway_v6").ifBlank { "N/A" }, theme)
                                InfoRow("HTTP Proxy", conn.optClean("http_proxy").ifBlank { "N/A" }, theme)
                            }
                        }
                        publicIpGeoJson?.let { geo ->
                            val gIp = geo.optClean("ip")
                            val gHost = geo.optClean("hostname")
                            val gCity = geo.optClean("city")
                            val gRegion = geo.optClean("region")
                            val gCountry = geo.optClean("country")
                            val gCc = geo.optClean("country_code")
                            val gIsp = geo.optClean("isp")
                            val gAsn = geo.optClean("asn")
                            val gTz = geo.optClean("timezone")
                            val locStr = listOf(gCity, gRegion, gCc.ifBlank { gCountry }).filter { it.isNotBlank() }.joinToString(", ")
                            GlassCardBox("PUBLIC IP · GPS & REVERSE DNS", gIp.ifBlank { "GeoIP" }, theme) {
                                if (!geo.isNull("lat") && !geo.isNull("lon")) {
                                    val lat = geo.optDouble("lat")
                                    val lon = geo.optDouble("lon")
                                    GeoRouteMapCanvas(
                                        pins = listOf(
                                            GeoMapPin(
                                                id = gIp,
                                                label = gHost.ifBlank { gIp },
                                                subtitle = locStr.ifBlank { gIsp.ifBlank { gIp } },
                                                lat = lat,
                                                lon = lon
                                            )
                                        ),
                                        selectedId = gIp,
                                        theme = theme
                                    )
                                    InfoRow("Coordinates", formatGpsCoord(lat, lon), theme)
                                }
                                if (gHost.isNotBlank()) InfoRow("Reverse DNS", gHost, theme)
                                if (locStr.isNotBlank()) InfoRow("Location", locStr, theme)
                                if (gIsp.isNotBlank()) InfoRow("ISP", gIsp, theme)
                                if (gAsn.isNotBlank()) InfoRow("ASN", gAsn, theme)
                                if (gTz.isNotBlank()) InfoRow("Timezone", gTz, theme)
                                val err = geo.optClean("error")
                                if (err.isNotBlank()) Text(err, color = Color(0xFFFAAD42), fontSize = ui.captionSp)
                            }
                        }
                    },
                    right = {
                        if (wifi != null) {
                            GlassCardBox("WI-FI INFORMATION", wifi.optClean("interface").ifBlank { "wlan0" }, theme) {
                                InfoRow("Connected", if (wifi.optBoolean("connected")) "Yes" else "No", theme)
                                InfoRow("IP Address", wifi.optClean("ipv4").ifBlank { "N/A" }, theme)
                                InfoRow("Subnet Mask", wifi.optClean("subnet_mask").ifBlank { "N/A" }, theme)
                                val v6s = wifi.optJSONArray("ipv6_addresses")
                                if (v6s != null && v6s.length() > 0) {
                                    InfoRow("IPv6", v6s.optString(0), theme)
                                }
                                InfoRow("Received Since Boot", fmtNetBytes(wifi.optLong("rx_since_boot_bytes")), theme)
                                InfoRow("Sent Since Boot", fmtNetBytes(wifi.optLong("tx_since_boot_bytes")), theme)
                            }
                        }
                        if (sim != null) {
                            GlassCardBox("DATA SIM INFORMATION", sim.optClean("network_type").ifBlank { sim.optClean("interface").ifBlank { "rmnet" } }, theme) {
                                InfoRow("Connected", if (sim.optBoolean("connected")) "Yes" else "No", theme)
                                val nt = sim.optClean("network_type")
                                if (nt.isNotBlank()) InfoRow("Network Type", nt, theme)
                                InfoRow("IP Address", sim.optClean("ipv4").ifBlank { "N/A" }, theme)
                                InfoRow("Received Since Boot", fmtNetBytes(sim.optLong("rx_since_boot_bytes")), theme)
                                InfoRow("Sent Since Boot", fmtNetBytes(sim.optLong("tx_since_boot_bytes")), theme)
                            }
                        } else {
                            GlassCardBox("INTERFACE SUMMARY", "Live Link", theme) {
                                InfoRow("VPN Tunnel", if (vpnStatus.active) "${vpnStatus.protocol ?: "Active"} (${vpnStatus.ifaceName ?: "tun0"})" else "Not Active", theme)
                                InfoRow("Total Received", fmtNetBytes(t.netTotalRx), theme)
                                InfoRow("Total Transmitted", fmtNetBytes(t.netTotalTx), theme)
                                InfoRow("Active Sockets", "TCP ${t.tcpEstablished} · UDP ${t.udpSockets}", theme)
                            }
                        }
                    }
                )
            }
            2 -> {
                val pct = if (lanTotal > 0) ((lanDone * 100) / lanTotal).coerceIn(0, 100) else 0
                GlassCardBox(
                    "LAN DISCOVERY · ON-DEMAND",
                    if (lanScanning) "$pct% · ${"%.1f".format(lanElapsedMs / 1000.0)}s" else "0% idle",
                    theme
                ) {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        listOf(0 to "Hosts", 1 to "Bonjour", 2 to "UPnP").forEach { (m, l) ->
                            val act = lanMode == m
                            Box(
                                Modifier.weight(1f).clip(RoundedCornerShape(99.dp))
                                    .background(if (act) theme.accent else Color.White.copy(alpha = 0.08f))
                                    .clickable { if (!lanScanning) lanMode = m }.padding(vertical = ui.pillPadV),
                                contentAlignment = Alignment.Center
                            ) { Text(l, color = if (act) Color.White else theme.textPrimary, fontSize = ui.buttonSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                        }
                        Box(
                            Modifier.clip(RoundedCornerShape(99.dp))
                                .background(if (lanScanning) Color(0xFFE55365) else Color(0xFF38C77A))
                                .clickable { runLan() }.padding(horizontal = ui.pillPadH, vertical = ui.pillPadV)
                        ) {
                            Text(
                                if (lanScanning) "■ Stop" else "↻ Scan",
                                color = Color.White,
                                fontSize = ui.buttonSp,
                                fontWeight = FontWeight.Bold,
                                maxLines = 1,
                                softWrap = false
                            )
                        }
                    }

                    // Custom LAN Range / CIDR input & quick-pick presets (Hosts mode)
                    if (lanMode == 0) {
                        OutlinedTextField(
                            value = lanSubnet,
                            onValueChange = { lanSubnet = it },
                            singleLine = true,
                            placeholder = {
                                Text(
                                    "Auto (/24) or CIDR / range (e.g. 10.0.0.0/24, 192.168.1.1-50)",
                                    color = theme.textSecondary,
                                    fontSize = ui.bodySp
                                )
                            },
                            textStyle = LocalTextStyle.current.copy(
                                color = theme.textPrimary,
                                fontSize = ui.valueSp,
                                fontFamily = FontFamily.Monospace
                            ),
                            modifier = Modifier.fillMaxWidth()
                        )
                        Row(
                            modifier = Modifier.horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            listOf(
                                "Auto" to "",
                                "192.168.1.0/24" to "192.168.1.0/24",
                                "192.168.0.0/24" to "192.168.0.0/24",
                                "10.0.0.0/24" to "10.0.0.0/24",
                                "172.16.0.0/24" to "172.16.0.0/24",
                            ).forEach { (lbl, valStr) ->
                                val active = lanSubnet.trim() == valStr
                                Box(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(99.dp))
                                        .background(if (active) theme.accent.copy(alpha = 0.30f) else Color.White.copy(alpha = 0.08f))
                                        .clickable { lanSubnet = valStr }
                                        .padding(horizontal = ui.pillPadH, vertical = ui.pillPadV)
                                ) {
                                    Text(
                                        lbl,
                                        color = if (active) theme.accent else theme.textPrimary,
                                        fontSize = ui.captionSp,
                                        fontWeight = FontWeight.SemiBold,
                                        fontFamily = FontFamily.Monospace,
                                        maxLines = 1,
                                        softWrap = false
                                    )
                                }
                            }
                        }
                    }

                    // Live Visual Progress Bar & Current IP / Left Counter while scanning
                    if (lanScanning) {
                        val frac = (lanDone.toFloat() / max(1, lanTotal).toFloat()).coerceIn(0.03f, 1f)
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .background(Color.White.copy(alpha = if (theme.isLight) 0.35f else 0.07f))
                                .padding(10.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(7.dp)
                                    .clip(RoundedCornerShape(4.dp))
                                    .background(Color.White.copy(alpha = 0.12f))
                            ) {
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth(frac)
                                        .fillMaxHeight()
                                        .clip(RoundedCornerShape(4.dp))
                                        .background(Brush.horizontalGradient(listOf(theme.accent, Color(0xFF38C77A))))
                                )
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp)
                            ) {
                                Text(
                                    if (lanMode == 0 && lanCurrentIp.isNotBlank()) "Current IP: $lanCurrentIp" else lanStage,
                                    color = theme.textPrimary,
                                    fontSize = 10.5.sp,
                                    fontFamily = FontFamily.Monospace,
                                    fontWeight = FontWeight.SemiBold,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f)
                                )
                                Text(
                                    if (lanMode == 0) "${max(0, lanTotal - lanDone)} left · $lanFound up" else "$pct%",
                                    color = theme.accent,
                                    fontSize = 10.5.sp,
                                    fontFamily = FontFamily.Monospace,
                                    fontWeight = FontWeight.Bold,
                                    maxLines = 1,
                                    softWrap = false
                                )
                            }
                        }
                    }
                    when (lanMode) {
                        0 -> {
                            val hostsArr = lanJson?.optJSONArray("hosts")
                            if (hostsArr != null && hostsArr.length() > 0) {
                                Text(
                                    "${lanJson?.optClean("subnet_cidr")} · ${hostsArr.length()} hosts (${lanJson?.optLong("scan_ms")} ms)",
                                    color = theme.accent,
                                    fontSize = 10.5.sp,
                                    fontFamily = FontFamily.Monospace,
                                    fontWeight = FontWeight.Bold
                                )
                                // Badge legend strip
                                Row(
                                    Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    listOf(
                                        Triple("G", "Gateway", Color(0xFFE55365)),
                                        Triple("S", "Self", Color(0xFFFAAD42)),
                                        Triple("W", "Web", Color(0xFF28B5D9)),
                                        Triple("B", "Bonjour", Color(0xFFB87A3D)),
                                        Triple("P", "Reachable", Color(0xFF38C77A)),
                                    ).forEach { (code, name, col) ->
                                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(3.dp)) {
                                            LanCapBadge(code, col)
                                            Text(name, color = theme.textSecondary, fontSize = 9.5.sp, maxLines = 1, softWrap = false)
                                        }
                                    }
                                }
                                if (hostsArr.length() > 6) {
                                    OutlinedTextField(
                                        value = hostFilter,
                                        onValueChange = { hostFilter = it },
                                        singleLine = true,
                                        placeholder = { Text("Filter hosts by IP, name, or vendor…", color = theme.textSecondary, fontSize = 11.sp) },
                                        modifier = Modifier.fillMaxWidth(),
                                        textStyle = LocalTextStyle.current.copy(color = theme.textPrimary, fontFamily = FontFamily.Monospace, fontSize = 11.5.sp)
                                    )
                                }
                                val q = hostFilter.trim().lowercase()
                                for (i in 0 until minOf(hostsArr.length(), 120)) {
                                    val h = hostsArr.getJSONObject(i)
                                    val ip = h.optClean("ip")
                                    val hostname = h.optClean("hostname")
                                    val title = hostname.ifBlank { ip }
                                    val vendor = h.optClean("vendor")
                                    val mac = h.optClean("mac")
                                    val isGw = h.optBoolean("is_gateway")
                                    val isSelf = h.optBoolean("is_self")
                                    val hasWeb = h.optBoolean("has_web")
                                    val hasBonjour = h.optBoolean("has_bonjour")
                                    val lat = if (!h.isNull("latency_ms")) h.optDouble("latency_ms", -1.0).takeIf { it >= 0.0 } else null

                                    if (q.isNotEmpty()) {
                                        val hay = "$title $ip $vendor $mac".lowercase()
                                        if (!hay.contains(q)) continue
                                    }

                                    // Collect initial + any inline full-port-scan open ports
                                    val openPortList = mutableListOf<Pair<Int, String>>()
                                    val seenPorts = HashSet<Int>()
                                    val fullScan = hostPortScans[ip]
                                    val fullPortsArr = fullScan?.optJSONArray("open_ports")
                                    if (fullPortsArr != null) {
                                        for (pi in 0 until fullPortsArr.length()) {
                                            val po = fullPortsArr.getJSONObject(pi)
                                            val pNum = po.optInt("port")
                                            if (pNum > 0 && seenPorts.add(pNum)) {
                                                val svc = po.optClean("service").ifBlank { lanPortLabel(pNum) }
                                                openPortList.add(pNum to svc)
                                            }
                                        }
                                    }
                                    val basePortsArr = h.optJSONArray("open_ports")
                                    if (basePortsArr != null) {
                                        for (pi in 0 until basePortsArr.length()) {
                                            val pNum = basePortsArr.optInt(pi)
                                            if (pNum > 0 && seenPorts.add(pNum)) {
                                                openPortList.add(pNum to lanPortLabel(pNum))
                                            }
                                        }
                                    }
                                    openPortList.sortBy { it.first }
                                    val hasSsh = seenPorts.contains(22)
                                    val hasSmb = seenPorts.contains(445) || seenPorts.contains(548)
                                    val hasWebEff = hasWeb || seenPorts.contains(80) || seenPorts.contains(443) || seenPorts.contains(8080) || seenPorts.contains(8443)
                                    val hasBonjourEff = hasBonjour || seenPorts.contains(5353) || seenPorts.contains(62078) || seenPorts.contains(7000)
                                    val expanded = expandedHostIp == ip

                                    Column(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clip(RoundedCornerShape(12.dp))
                                            .background(
                                                if (expanded) theme.accent.copy(alpha = if (theme.isLight) 0.14f else 0.16f)
                                                else Color.White.copy(alpha = if (theme.isLight) 0.35f else 0.05f)
                                            )
                                            .border(
                                                1.dp,
                                                if (expanded) theme.accent.copy(alpha = 0.55f) else Color.White.copy(alpha = 0.08f),
                                                RoundedCornerShape(12.dp)
                                            )
                                            .clickable { expandedHostIp = if (expanded) null else ip }
                                            .padding(horizontal = 10.dp, vertical = 9.dp),
                                        verticalArrangement = Arrangement.spacedBy(6.dp)
                                    ) {
                                        Row(
                                            Modifier.fillMaxWidth(),
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                                        ) {
                                            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                                Text(
                                                    title,
                                                    color = theme.textPrimary,
                                                    fontSize = 12.5.sp,
                                                    fontWeight = FontWeight.Bold,
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis
                                                )
                                                val subLine = listOfNotNull(
                                                    ip.takeIf { it.isNotBlank() },
                                                    vendor.takeIf { it.isNotBlank() }
                                                ).joinToString(" · ")
                                                Text(
                                                    subLine,
                                                    color = theme.textSecondary,
                                                    fontSize = 10.sp,
                                                    fontFamily = FontFamily.Monospace,
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis
                                                )
                                            }
                                            Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                                val topRight = mac.ifBlank { lat?.let { "${"%.1f".format(it)} ms" } ?: "" }
                                                if (topRight.isNotBlank()) {
                                                    Text(
                                                        topRight,
                                                        color = theme.textSecondary,
                                                        fontSize = 9.5.sp,
                                                        fontFamily = FontFamily.Monospace,
                                                        maxLines = 1,
                                                        softWrap = false
                                                    )
                                                }
                                                Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                                                    if (isGw) LanCapBadge("G", Color(0xFFE55365))
                                                    if (isSelf) LanCapBadge("S", Color(0xFFFAAD42))
                                                    if (hasWebEff) LanCapBadge("W", Color(0xFF28B5D9))
                                                    if (hasBonjourEff) LanCapBadge("B", Color(0xFFB87A3D))
                                                    if (hasSsh) LanCapBadge("SSH", Color(0xFF9B6BFA))
                                                    if (hasSmb) LanCapBadge("SMB", Color(0xFF668FFF))
                                                    if (lat != null || openPortList.isNotEmpty()) LanCapBadge("P", Color(0xFF38C77A))
                                                    Text(
                                                        if (expanded) "▾" else "▸",
                                                        color = theme.textSecondary,
                                                        fontSize = 11.sp,
                                                        fontWeight = FontWeight.Bold
                                                    )
                                                }
                                            }
                                        }

                                        if (expanded) {
                                            Box(
                                                Modifier.fillMaxWidth().height(1.dp)
                                                    .background(Color.White.copy(alpha = 0.10f))
                                            )
                                            InfoRow("IP Address", ip, theme)
                                            if (hostname.isNotBlank() && hostname != ip) InfoRow("Hostname", hostname, theme)
                                            if (mac.isNotBlank()) InfoRow("MAC Address", mac, theme)
                                            if (vendor.isNotBlank()) InfoRow("Vendor", vendor, theme)
                                            lat?.let { InfoRow("Latency", "${"%.1f".format(it)} ms", theme) }

                                            // Open Port Chips
                                            if (openPortList.isNotEmpty()) {
                                                Text(
                                                    if (fullScan != null) "OPEN PORTS (${openPortList.size} found · ${fullScan.optInt("scanned_count")} scanned)"
                                                    else "DETECTED PORTS (${openPortList.size})",
                                                    color = theme.accent,
                                                    fontSize = 9.5.sp,
                                                    fontWeight = FontWeight.Bold,
                                                    letterSpacing = 0.5.sp
                                                )
                                                Row(
                                                    Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                                    horizontalArrangement = Arrangement.spacedBy(5.dp)
                                                ) {
                                                    openPortList.forEach { (pNum, svc) ->
                                                        Box(
                                                            modifier = Modifier
                                                                .clip(RoundedCornerShape(8.dp))
                                                                .background(Color(0xFF38C77A).copy(alpha = 0.18f))
                                                                .padding(horizontal = 8.dp, vertical = 4.dp)
                                                        ) {
                                                            Text(
                                                                ":$pNum $svc",
                                                                color = Color(0xFF47DB8F),
                                                                fontSize = 10.sp,
                                                                fontFamily = FontFamily.Monospace,
                                                                fontWeight = FontWeight.Bold,
                                                                maxLines = 1,
                                                                softWrap = false
                                                            )
                                                        }
                                                    }
                                                }
                                            } else if (fullScan != null) {
                                                Text(
                                                    "Full scan complete (${fullScan.optInt("scanned_count")} ports · ${fullScan.optLong("scan_ms")} ms): 0 open TCP ports.",
                                                    color = theme.textSecondary,
                                                    fontSize = 10.sp
                                                )
                                            }

                                            // Inline Port Scan Progress Bar (live streaming open ports!)
                                            val scanningThis = hostScanningIp == ip
                                            if (scanningThis) {
                                                PortScanLiveProgressBox(
                                                    done = portScanDone,
                                                    total = portScanTotal,
                                                    currentPort = portScanCurrent,
                                                    elapsedMs = portScanElapsedMs,
                                                    liveOpen = portScanLiveOpen,
                                                    theme = theme,
                                                    onStop = { stopPortScan() }
                                                )
                                            }

                                            // Action buttons: Common (44) + All 65,535 + Ping / Route / DNS / MAC
                                            Row(
                                                Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                                            ) {
                                                Box(
                                                    modifier = Modifier
                                                        .clip(RoundedCornerShape(99.dp))
                                                        .background(if (scanningThis) Color(0xFFE55365) else Color(0xFF38C77A))
                                                        .clickable { runFullHostPortScan(ip, "common") }
                                                        .padding(horizontal = 10.dp, vertical = 6.dp)
                                                ) {
                                                    Text(
                                                        if (scanningThis) "■ Stop" else "⚡ Common (44)",
                                                        color = Color.White,
                                                        fontSize = 10.5.sp,
                                                        fontWeight = FontWeight.Bold,
                                                        maxLines = 1,
                                                        softWrap = false
                                                    )
                                                }
                                                if (!scanningThis) {
                                                    Box(
                                                        modifier = Modifier
                                                            .clip(RoundedCornerShape(99.dp))
                                                            .background(Color(0xFFFAAD42).copy(alpha = 0.24f))
                                                            .clickable { runFullHostPortScan(ip, "all") }
                                                            .padding(horizontal = 10.dp, vertical = 6.dp)
                                                    ) {
                                                        Text(
                                                            "🔥 All 65,535",
                                                            color = Color(0xFFFAAD42),
                                                            fontSize = 10.5.sp,
                                                            fontWeight = FontWeight.Bold,
                                                            maxLines = 1,
                                                            softWrap = false
                                                        )
                                                    }
                                                }
                                                Box(
                                                    modifier = Modifier
                                                        .clip(RoundedCornerShape(99.dp))
                                                        .background(theme.accent.copy(alpha = 0.22f))
                                                        .clickable {
                                                            toolKind = 0; toolInput = ip; subTab = 3; runTool()
                                                        }
                                                        .padding(horizontal = 10.dp, vertical = 6.dp)
                                                ) {
                                                    Text("Ping", color = theme.accent, fontSize = 10.5.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                                }
                                                Box(
                                                    modifier = Modifier
                                                        .clip(RoundedCornerShape(99.dp))
                                                        .background(theme.accent.copy(alpha = 0.22f))
                                                        .clickable {
                                                            toolKind = 1; toolInput = ip; subTab = 3; runTool()
                                                        }
                                                        .padding(horizontal = 10.dp, vertical = 6.dp)
                                                ) {
                                                    Text("Route", color = theme.accent, fontSize = 10.5.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                                }
                                                Box(
                                                    modifier = Modifier
                                                        .clip(RoundedCornerShape(99.dp))
                                                        .background(theme.accent.copy(alpha = 0.22f))
                                                        .clickable {
                                                            toolKind = 4; toolInput = hostname.ifBlank { ip }; subTab = 3; runTool()
                                                        }
                                                        .padding(horizontal = 10.dp, vertical = 6.dp)
                                                ) {
                                                    Text("DNS", color = theme.accent, fontSize = 10.5.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                                }
                                                if (mac.isNotBlank()) {
                                                    Box(
                                                        modifier = Modifier
                                                            .clip(RoundedCornerShape(99.dp))
                                                            .background(theme.accent.copy(alpha = 0.22f))
                                                            .clickable {
                                                                toolKind = 5; toolInput = mac; subTab = 3; runTool()
                                                            }
                                                            .padding(horizontal = 10.dp, vertical = 6.dp)
                                                    ) {
                                                        Text("MAC", color = theme.accent, fontSize = 10.5.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            } else if (!lanScanning) {
                                Text("Tap Scan to sweep your local /24 subnet, discover active hosts, resolve hostnames & OUI vendors, and probe common services.", color = theme.textSecondary, fontSize = ui.bodySp)
                                Row(
                                    Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    listOf(
                                        Triple("G", "Gateway", Color(0xFFE55365)),
                                        Triple("S", "Self", Color(0xFFFAAD42)),
                                        Triple("W", "Web", Color(0xFF28B5D9)),
                                        Triple("B", "Bonjour", Color(0xFFB87A3D)),
                                        Triple("P", "Reachable", Color(0xFF38C77A)),
                                    ).forEach { (code, name, col) ->
                                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                                            LanCapBadge(code, col)
                                            Text(name, color = theme.textSecondary, fontSize = ui.captionSp, maxLines = 1, softWrap = false)
                                        }
                                    }
                                }
                            }
                        }
                        1 -> {
                            val svcs = bonjourJson?.optJSONArray("services")
                            if (svcs != null && svcs.length() > 0) {
                                Text(
                                    "${svcs.length()} Bonjour / mDNS services (${bonjourJson?.optLong("scan_ms")} ms)",
                                    color = theme.accent,
                                    fontSize = 10.5.sp,
                                    fontFamily = FontFamily.Monospace,
                                    fontWeight = FontWeight.Bold
                                )
                                for (i in 0 until minOf(svcs.length(), 48)) {
                                    val s = svcs.getJSONObject(i)
                                    val stype = s.optClean("service_type")
                                    val desc = s.optClean("description")
                                    val instArr = s.optJSONArray("instances")
                                    val ipArr = s.optJSONArray("host_ips")
                                    val instances = (0 until (instArr?.length() ?: 0)).mapNotNull { instArr?.optString(it)?.takeIf { x -> x.isNotBlank() && x != "null" } }
                                    val ips = (0 until (ipArr?.length() ?: 0)).mapNotNull { ipArr?.optString(it)?.takeIf { x -> x.isNotBlank() && x != "null" } }
                                    val cnt = max(instances.size, ips.size)
                                    val isUdp = stype.contains("._udp")
                                    val expanded = expandedBonjourKey == stype

                                    Column(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clip(RoundedCornerShape(12.dp))
                                            .background(
                                                if (expanded) theme.accent.copy(alpha = if (theme.isLight) 0.14f else 0.16f)
                                                else Color.White.copy(alpha = if (theme.isLight) 0.35f else 0.05f)
                                            )
                                            .border(
                                                1.dp,
                                                if (expanded) theme.accent.copy(alpha = 0.55f) else Color.White.copy(alpha = 0.08f),
                                                RoundedCornerShape(12.dp)
                                            )
                                            .clickable { expandedBonjourKey = if (expanded) null else stype }
                                            .padding(horizontal = 10.dp, vertical = 9.dp),
                                        verticalArrangement = Arrangement.spacedBy(6.dp)
                                    ) {
                                        Row(
                                            Modifier.fillMaxWidth(),
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                                        ) {
                                            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                                Text(
                                                    stype,
                                                    color = theme.textPrimary,
                                                    fontSize = 12.sp,
                                                    fontWeight = FontWeight.Bold,
                                                    fontFamily = FontFamily.Monospace,
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis
                                                )
                                                Text(
                                                    desc,
                                                    color = theme.textSecondary,
                                                    fontSize = 10.sp,
                                                    maxLines = if (expanded) 3 else 1,
                                                    overflow = TextOverflow.Ellipsis
                                                )
                                            }
                                            Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                                                LanCapBadge(if (isUdp) "UDP" else "TCP", if (isUdp) Color(0xFFFAAD42) else Color(0xFF28B5D9))
                                                if (cnt > 0) LanCapBadge("$cnt", Color(0xFF38C77A))
                                                Text(if (expanded) "▾" else "▸", color = theme.textSecondary, fontSize = 11.sp, fontWeight = FontWeight.Bold)
                                            }
                                        }

                                        if (expanded) {
                                            Box(Modifier.fillMaxWidth().height(1.dp).background(Color.White.copy(alpha = 0.10f)))
                                            InfoRow("Service Type", stype, theme)
                                            InfoRow("Transport", if (isUdp) "UDP (mDNS 5353)" else "TCP (mDNS 5353)", theme)
                                            if (instances.isNotEmpty()) {
                                                Text("ADVERTISED INSTANCES (${instances.size})", color = theme.accent, fontSize = 9.5.sp, fontWeight = FontWeight.Bold, letterSpacing = 0.5.sp)
                                                instances.take(12).forEach { inst ->
                                                    Text("• $inst", color = theme.textPrimary, fontSize = 10.5.sp, fontFamily = FontFamily.Monospace, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                                }
                                            }
                                            val hostsDetailArr = s.optJSONArray("hosts")
                                            val hostDetails: List<JSONObject> = if (hostsDetailArr != null && hostsDetailArr.length() > 0) {
                                                (0 until hostsDetailArr.length()).map { hostsDetailArr.getJSONObject(it) }
                                            } else {
                                                ips.map { hip -> JSONObject().put("ip", hip) }
                                            }
                                            if (hostDetails.isNotEmpty()) {
                                                Text("HOST ADDRESSES (${hostDetails.size})", color = theme.accent, fontSize = 9.5.sp, fontWeight = FontWeight.Bold, letterSpacing = 0.5.sp)
                                                hostDetails.take(12).forEach { hd ->
                                                    val hip = hd.optClean("ip")
                                                    val hname = hd.optClean("hostname")
                                                    val hmac = hd.optClean("mac")
                                                    val hvendor = hd.optClean("vendor")
                                                    val hport = if (!hd.isNull("port")) hd.optInt("port", 0).takeIf { it > 0 } else null
                                                    val fullScan = hostPortScans[hip]
                                                    val scanningThis = hostScanningIp == hip
                                                    Column(
                                                        Modifier.fillMaxWidth()
                                                            .clip(RoundedCornerShape(8.dp))
                                                            .background(Color.White.copy(alpha = 0.05f))
                                                            .padding(8.dp),
                                                        verticalArrangement = Arrangement.spacedBy(5.dp)
                                                    ) {
                                                        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                                            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(1.dp)) {
                                                                Text(
                                                                    hname.ifBlank { hip },
                                                                    color = theme.textPrimary,
                                                                    fontSize = 11.5.sp,
                                                                    fontWeight = FontWeight.Bold,
                                                                    maxLines = 1,
                                                                    overflow = TextOverflow.Ellipsis
                                                                )
                                                                val meta = listOfNotNull(
                                                                    hip.takeIf { it.isNotBlank() },
                                                                    hvendor.takeIf { it.isNotBlank() }
                                                                ).joinToString(" · ")
                                                                Text(
                                                                    meta,
                                                                    color = theme.textSecondary,
                                                                    fontSize = 9.5.sp,
                                                                    fontFamily = FontFamily.Monospace,
                                                                    maxLines = 1,
                                                                    overflow = TextOverflow.Ellipsis
                                                                )
                                                            }
                                                            Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                                                if (hport != null) {
                                                                    LanCapBadge(":$hport", Color(0xFF28B5D9))
                                                                }
                                                                if (hmac.isNotBlank()) {
                                                                    Text(hmac, color = theme.textSecondary, fontSize = 9.sp, fontFamily = FontFamily.Monospace, maxLines = 1, softWrap = false)
                                                                }
                                                            }
                                                        }
                                                        val fpArr = fullScan?.optJSONArray("open_ports")
                                                        if (fpArr != null && fpArr.length() > 0) {
                                                            Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                                                                for (pi in 0 until fpArr.length()) {
                                                                    val po = fpArr.getJSONObject(pi)
                                                                    val pNum = po.optInt("port")
                                                                    val svc = po.optClean("service").ifBlank { lanPortLabel(pNum) }
                                                                    Box(Modifier.clip(RoundedCornerShape(7.dp)).background(Color(0xFF38C77A).copy(alpha = 0.18f)).padding(horizontal = 7.dp, vertical = 3.dp)) {
                                                                        Text(":$pNum $svc", color = Color(0xFF47DB8F), fontSize = 9.5.sp, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                                                    }
                                                                }
                                                            }
                                                        }
                                                        if (scanningThis) {
                                                            PortScanLiveProgressBox(
                                                                done = portScanDone,
                                                                total = portScanTotal,
                                                                currentPort = portScanCurrent,
                                                                elapsedMs = portScanElapsedMs,
                                                                liveOpen = portScanLiveOpen,
                                                                theme = theme,
                                                                onStop = { stopPortScan() }
                                                            )
                                                        }
                                                        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                                            Box(
                                                                Modifier.clip(RoundedCornerShape(99.dp))
                                                                    .background(if (scanningThis) Color(0xFFE55365) else Color(0xFF38C77A))
                                                                    .clickable { runFullHostPortScan(hip, "common") }.padding(horizontal = 9.dp, vertical = 5.dp)
                                                            ) { Text(if (scanningThis) "■ Stop" else "⚡ Common", color = Color.White, fontSize = 10.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                                            if (!scanningThis) {
                                                                Box(
                                                                    Modifier.clip(RoundedCornerShape(99.dp))
                                                                        .background(Color(0xFFFAAD42).copy(alpha = 0.24f))
                                                                        .clickable { runFullHostPortScan(hip, "all") }.padding(horizontal = 9.dp, vertical = 5.dp)
                                                                ) { Text("🔥 65k Ports", color = Color(0xFFFAAD42), fontSize = 10.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                                            }
                                                            Box(
                                                                Modifier.clip(RoundedCornerShape(99.dp)).background(theme.accent.copy(alpha = 0.22f))
                                                                    .clickable { toolKind = 0; toolInput = hip; subTab = 3; runTool() }.padding(horizontal = 9.dp, vertical = 5.dp)
                                                            ) { Text("Ping", color = theme.accent, fontSize = 10.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                                            Box(
                                                                Modifier.clip(RoundedCornerShape(99.dp)).background(theme.accent.copy(alpha = 0.22f))
                                                                    .clickable { toolKind = 1; toolInput = hip; subTab = 3; runTool() }.padding(horizontal = 9.dp, vertical = 5.dp)
                                                            ) { Text("Route", color = theme.accent, fontSize = 10.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                                            Box(
                                                                Modifier.clip(RoundedCornerShape(99.dp)).background(theme.accent.copy(alpha = 0.22f))
                                                                    .clickable { toolKind = 4; toolInput = hname.ifBlank { hip }; subTab = 3; runTool() }.padding(horizontal = 9.dp, vertical = 5.dp)
                                                            ) { Text("DNS", color = theme.accent, fontSize = 10.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                                            if (hmac.isNotBlank()) {
                                                                Box(
                                                                    Modifier.clip(RoundedCornerShape(99.dp)).background(theme.accent.copy(alpha = 0.22f))
                                                                        .clickable { toolKind = 5; toolInput = hmac; subTab = 3; runTool() }.padding(horizontal = 9.dp, vertical = 5.dp)
                                                                ) { Text("MAC", color = theme.accent, fontSize = 10.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                                            }
                                                        }
                                                    }
                                                }
                                            } else {
                                                Text("No responder IPs captured for this service type.", color = theme.textSecondary, fontSize = 10.sp)
                                            }
                                        }
                                    }
                                }
                            } else if (!lanScanning) {
                                Text("Tap Scan to discover Bonjour / mDNS services.", color = theme.textSecondary, fontSize = 11.sp)
                            }
                        }
                        else -> {
                            val devs = upnpJson?.optJSONArray("devices")
                            if (devs != null && devs.length() > 0) {
                                val seen = LinkedHashSet<String>()
                                val unique = mutableListOf<JSONObject>()
                                for (i in 0 until devs.length()) {
                                    val d = devs.getJSONObject(i)
                                    val name = d.optClean("friendly_name").ifBlank { d.optClean("ip") }
                                    val ip = d.optClean("ip")
                                    val model = d.optClean("model_name").ifBlank { d.optClean("manufacturer").ifBlank { "UPnP" } }
                                    val udn = d.optClean("udn")
                                    val key = if (udn.isNotBlank()) "$ip|$udn" else "$ip|$name|$model"
                                    if (seen.add(key)) unique.add(d)
                                }
                                Text(
                                    "${unique.size} UPnP / SSDP devices (${upnpJson?.optLong("scan_ms")} ms)",
                                    color = theme.accent,
                                    fontSize = 10.5.sp,
                                    fontFamily = FontFamily.Monospace,
                                    fontWeight = FontWeight.Bold
                                )
                                unique.take(30).forEach { d ->
                                    val name = d.optClean("friendly_name").ifBlank { d.optClean("ip") }
                                    val ip = d.optClean("ip")
                                    val mfr = d.optClean("manufacturer")
                                    val model = d.optClean("model_name")
                                    val modelNum = d.optClean("model_number")
                                    val modelDesc = d.optClean("model_description")
                                    val serial = d.optClean("serial_number")
                                    val devType = d.optClean("device_type")
                                    val udn = d.optClean("udn")
                                    val server = d.optClean("server")
                                    val locUrl = d.optClean("location_url")
                                    val svcArr = d.optJSONArray("services")
                                    val svcList = (0 until (svcArr?.length() ?: 0)).mapNotNull { idx ->
                                        svcArr?.optString(idx)?.takeIf { it.isNotBlank() && it != "null" }
                                    }
                                    val key = "$ip|${udn.ifBlank { name }}"
                                    val expanded = expandedUpnpKey == key
                                    val fullScan = hostPortScans[ip]
                                    val scanningThis = hostScanningIp == ip

                                    Column(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clip(RoundedCornerShape(12.dp))
                                            .background(
                                                if (expanded) theme.accent.copy(alpha = if (theme.isLight) 0.14f else 0.16f)
                                                else Color.White.copy(alpha = if (theme.isLight) 0.35f else 0.05f)
                                            )
                                            .border(
                                                1.dp,
                                                if (expanded) theme.accent.copy(alpha = 0.55f) else Color.White.copy(alpha = 0.08f),
                                                RoundedCornerShape(12.dp)
                                            )
                                            .clickable { expandedUpnpKey = if (expanded) null else key }
                                            .padding(horizontal = 10.dp, vertical = 9.dp),
                                        verticalArrangement = Arrangement.spacedBy(6.dp)
                                    ) {
                                        Row(
                                            Modifier.fillMaxWidth(),
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                                        ) {
                                            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                                Text(name, color = theme.textPrimary, fontSize = 12.5.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                                val sub = listOfNotNull(
                                                    ip.takeIf { it.isNotBlank() },
                                                    mfr.takeIf { it.isNotBlank() },
                                                    model.takeIf { it.isNotBlank() && it != mfr }
                                                ).joinToString(" · ")
                                                Text(sub, color = theme.textSecondary, fontSize = 10.sp, fontFamily = FontFamily.Monospace, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                            }
                                            Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                                                LanCapBadge("UPnP", Color(0xFF9B6BFA))
                                                if (svcList.isNotEmpty()) LanCapBadge("${svcList.size}s", Color(0xFF28B5D9))
                                                Text(if (expanded) "▾" else "▸", color = theme.textSecondary, fontSize = 11.sp, fontWeight = FontWeight.Bold)
                                            }
                                        }

                                        if (expanded) {
                                            Box(Modifier.fillMaxWidth().height(1.dp).background(Color.White.copy(alpha = 0.10f)))
                                            InfoRow("IP Address", ip, theme)
                                            if (mfr.isNotBlank()) InfoRow("Manufacturer", mfr, theme)
                                            if (model.isNotBlank()) InfoRow("Model Name", model, theme)
                                            if (modelNum.isNotBlank()) InfoRow("Model Number", modelNum, theme)
                                            if (modelDesc.isNotBlank()) InfoRow("Description", modelDesc, theme)
                                            if (devType.isNotBlank()) InfoRow("Device Type", devType.substringAfterLast("device:").ifBlank { devType }, theme)
                                            if (serial.isNotBlank()) InfoRow("Serial", serial, theme)
                                            if (udn.isNotBlank()) InfoRow("UDN", udn, theme)
                                            if (server.isNotBlank()) InfoRow("Server", server, theme)

                                            if (svcList.isNotEmpty()) {
                                                Text("UPNP SERVICES (${svcList.size})", color = theme.accent, fontSize = 9.5.sp, fontWeight = FontWeight.Bold, letterSpacing = 0.5.sp)
                                                Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                                                    svcList.forEach { sv ->
                                                        val shortSv = sv.split(":").let { parts -> if (parts.size >= 2) parts[parts.size - 2] else sv }
                                                        Box(Modifier.clip(RoundedCornerShape(8.dp)).background(Color(0xFF9B6BFA).copy(alpha = 0.20f)).padding(horizontal = 8.dp, vertical = 4.dp)) {
                                                            Text(shortSv, color = Color(0xFFCBB2FF), fontSize = 10.sp, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                                        }
                                                    }
                                                }
                                            }

                                            val fpArr = fullScan?.optJSONArray("open_ports")
                                            if (fpArr != null && fpArr.length() > 0) {
                                                Text("OPEN PORTS (${fpArr.length()} found · ${fullScan.optInt("scanned_count")} scanned)", color = theme.accent, fontSize = 9.5.sp, fontWeight = FontWeight.Bold, letterSpacing = 0.5.sp)
                                                Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                                                    for (pi in 0 until fpArr.length()) {
                                                        val po = fpArr.getJSONObject(pi)
                                                        val pNum = po.optInt("port")
                                                        val svc = po.optClean("service").ifBlank { lanPortLabel(pNum) }
                                                        Box(Modifier.clip(RoundedCornerShape(8.dp)).background(Color(0xFF38C77A).copy(alpha = 0.18f)).padding(horizontal = 8.dp, vertical = 4.dp)) {
                                                            Text(":$pNum $svc", color = Color(0xFF47DB8F), fontSize = 10.sp, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                                        }
                                                    }
                                                }
                                            }

                                            if (scanningThis) {
                                                PortScanLiveProgressBox(
                                                    done = portScanDone,
                                                    total = portScanTotal,
                                                    currentPort = portScanCurrent,
                                                    elapsedMs = portScanElapsedMs,
                                                    liveOpen = portScanLiveOpen,
                                                    theme = theme,
                                                    onStop = { stopPortScan() }
                                                )
                                            }
                                            Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                                if (ip.isNotBlank()) {
                                                    Box(
                                                        Modifier.clip(RoundedCornerShape(99.dp))
                                                            .background(if (scanningThis) Color(0xFFE55365) else Color(0xFF38C77A))
                                                            .clickable { runFullHostPortScan(ip, "common") }.padding(horizontal = 10.dp, vertical = 6.dp)
                                                    ) { Text(if (scanningThis) "■ Stop" else "⚡ Common (44)", color = Color.White, fontSize = 10.5.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                                    if (!scanningThis) {
                                                        Box(
                                                            Modifier.clip(RoundedCornerShape(99.dp))
                                                                .background(Color(0xFFFAAD42).copy(alpha = 0.24f))
                                                                .clickable { runFullHostPortScan(ip, "all") }.padding(horizontal = 10.dp, vertical = 6.dp)
                                                        ) { Text("🔥 All 65,535", color = Color(0xFFFAAD42), fontSize = 10.5.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                                    }
                                                    Box(
                                                        Modifier.clip(RoundedCornerShape(99.dp)).background(theme.accent.copy(alpha = 0.22f))
                                                            .clickable { toolKind = 0; toolInput = ip; subTab = 3; runTool() }.padding(horizontal = 10.dp, vertical = 6.dp)
                                                    ) { Text("Ping", color = theme.accent, fontSize = 10.5.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                                    Box(
                                                        Modifier.clip(RoundedCornerShape(99.dp)).background(theme.accent.copy(alpha = 0.22f))
                                                            .clickable { toolKind = 1; toolInput = ip; subTab = 3; runTool() }.padding(horizontal = 10.dp, vertical = 6.dp)
                                                    ) { Text("Route", color = theme.accent, fontSize = 10.5.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                                }
                                                if (locUrl.startsWith("http")) {
                                                    Box(
                                                        Modifier.clip(RoundedCornerShape(99.dp)).background(Color.White.copy(alpha = 0.12f))
                                                            .clickable {
                                                                runCatching { ctx.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(locUrl)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
                                                            }.padding(horizontal = 10.dp, vertical = 6.dp)
                                                    ) { Text("XML ↗", color = theme.textPrimary, fontSize = 10.5.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                                }
                                            }
                                        }
                                    }
                                }
                            } else if (!lanScanning) {
                                Text("Tap Scan to discover UPnP / SSDP smart TVs & routers.", color = theme.textSecondary, fontSize = 11.sp)
                            }
                        }
                    }
                }
            }
            3 -> {
                GlassCardBox("NETWORK QUERY TOOLS", if (busy) "Running…" else "On-Demand", theme) {
                    Row(
                        Modifier.fillMaxWidth().then(if (!ui.isTablet) Modifier.horizontalScroll(rememberScrollState()) else Modifier),
                        horizontalArrangement = Arrangement.spacedBy(if (ui.isTablet) 8.dp else 5.dp)
                    ) {
                        listOf(0 to "Ping", 1 to "Route", 2 to "Ports", 3 to "Whois", 4 to "DNS", 5 to "MAC", 6 to "IP Calc").forEach { (k, l) ->
                            val act = toolKind == k
                            Box(
                                Modifier
                                    .then(if (ui.isTablet) Modifier.weight(1f) else Modifier)
                                    .clip(RoundedCornerShape(99.dp))
                                    .background(if (act) theme.accent else Color.White.copy(alpha = 0.08f))
                                    .clickable {
                                        toolKind = k
                                        if (k == 5 && !toolInput.contains(":")) toolInput = "00:00:5e:00:53:01"
                                        if (k == 6 && !toolInput.contains("/")) toolInput = "198.51.100.10/24"
                                    }.padding(horizontal = ui.pillPadH, vertical = ui.pillPadV),
                                contentAlignment = Alignment.Center
                            ) { Text(l, color = if (act) Color.White else theme.textPrimary, fontSize = ui.buttonSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                        }
                    }
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                        OutlinedTextField(
                            value = toolInput,
                            onValueChange = { toolInput = it },
                            singleLine = true,
                            modifier = Modifier.weight(1f),
                            textStyle = LocalTextStyle.current.copy(color = theme.textPrimary, fontFamily = FontFamily.Monospace, fontSize = ui.valueSp)
                        )
                        val isStoppable = (toolKind == 0 && pingRunning) || (toolKind == 2 && hostScanningIp != null)
                        Box(
                            Modifier.clip(RoundedCornerShape(99.dp))
                                .background(if (isStoppable) Color(0xFFE55365) else theme.accent)
                                .clickable { runTool() }.padding(horizontal = if (ui.isTablet) 24.dp else 14.dp, vertical = if (ui.isTablet) 14.dp else 10.dp)
                        ) {
                            Text(
                                if (isStoppable) "■ Stop" else if (busy) "…" else "▶ Run",
                                color = Color.White,
                                fontSize = ui.buttonSp,
                                fontWeight = FontWeight.Bold,
                                maxLines = 1,
                                softWrap = false
                            )
                        }
                    }
                    // Pro Ping Controls (Protocol, Count/Continuous, Interval, Payload/DF or Port)
                    if (toolKind == 0) {
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                listOf("ICMP", "TCP", "UDP").forEach { pr ->
                                    val act = pingProto == pr
                                    Box(
                                        Modifier.weight(1f).clip(RoundedCornerShape(99.dp))
                                            .background(if (act) theme.accent else Color.White.copy(alpha = 0.08f))
                                            .clickable { if (!pingRunning) pingProto = pr }
                                            .padding(vertical = ui.pillPadV),
                                        contentAlignment = Alignment.Center
                                    ) { Text(pr, color = if (act) Color.White else theme.textPrimary, fontSize = ui.buttonSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                }
                            }
                            Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                                listOf(4 to "4x", 10 to "10x", 20 to "20x", 0 to "∞ Live").forEach { (c, l) ->
                                    val act = pingCount == c
                                    Box(
                                        Modifier.clip(RoundedCornerShape(99.dp))
                                            .background(if (act) Color(0xFF38C77A) else Color.White.copy(alpha = 0.08f))
                                            .clickable { if (!pingRunning) pingCount = c }
                                            .padding(horizontal = ui.pillPadH, vertical = ui.pillPadV)
                                    ) { Text(l, color = if (act) Color.White else theme.textSecondary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                }
                                listOf(200 to "0.2s", 500 to "0.5s", 1000 to "1s").forEach { (ms, l) ->
                                    val act = pingIntervalMs == ms
                                    Box(
                                        Modifier.clip(RoundedCornerShape(99.dp))
                                            .background(if (act) theme.accent.copy(alpha = 0.28f) else Color.White.copy(alpha = 0.06f))
                                            .clickable { if (!pingRunning) pingIntervalMs = ms }
                                            .padding(horizontal = ui.pillPadH, vertical = ui.pillPadV)
                                    ) { Text(l, color = if (act) theme.accent else theme.textSecondary, fontSize = ui.captionSp, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                }
                            }
                            Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                                if (pingProto == "ICMP") {
                                    listOf(56 to "56B", 512 to "512B", 1472 to "1472B MTU").forEach { (sz, l) ->
                                        val act = pingPayload == sz
                                        Box(
                                            Modifier.clip(RoundedCornerShape(99.dp))
                                                .background(if (act) theme.accent.copy(alpha = 0.28f) else Color.White.copy(alpha = 0.06f))
                                                .clickable { if (!pingRunning) pingPayload = sz }
                                                .padding(horizontal = ui.pillPadH, vertical = ui.pillPadV)
                                        ) { Text(l, color = if (act) theme.accent else theme.textSecondary, fontSize = ui.captionSp, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                    }
                                    Box(
                                        Modifier.clip(RoundedCornerShape(99.dp))
                                            .background(if (pingDf) Color(0xFFFAAD42).copy(alpha = 0.28f) else Color.White.copy(alpha = 0.06f))
                                            .clickable { if (!pingRunning) pingDf = !pingDf }
                                            .padding(horizontal = ui.pillPadH, vertical = ui.pillPadV)
                                    ) { Text(if (pingDf) "DF: ON" else "DF: OFF", color = if (pingDf) Color(0xFFFAAD42) else theme.textSecondary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                } else {
                                    listOf(443, 80, 53, 22, 8080).forEach { pt ->
                                        val act = pingPort == pt
                                        Box(
                                            Modifier.clip(RoundedCornerShape(99.dp))
                                                .background(if (act) theme.accent.copy(alpha = 0.28f) else Color.White.copy(alpha = 0.06f))
                                                .clickable { if (!pingRunning) pingPort = pt }
                                                .padding(horizontal = ui.pillPadH, vertical = ui.pillPadV)
                                        ) { Text(":$pt", color = if (act) theme.accent else theme.textSecondary, fontSize = ui.captionSp, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                    }
                                }
                            }
                        }
                    }
                    // Quick target presets when idle
                    if (toolOutJson == null && toolKind in listOf(0, 1, 2, 3, 4)) {
                        Row(
                            Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text("Quick Targets:", color = theme.textSecondary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold)
                            listOf("1.1.1.1", "8.8.8.8", "cloudflare.com", "github.com").forEach { target ->
                                Box(
                                    Modifier.clip(RoundedCornerShape(99.dp))
                                        .background(Color.White.copy(alpha = 0.08f))
                                        .clickable { toolInput = target; runTool() }
                                        .padding(horizontal = 12.dp, vertical = 6.dp)
                                ) {
                                    Text(target, color = theme.accent, fontSize = ui.captionSp, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold)
                                }
                            }
                        }
                    }
                    if (toolKind == 2) {
                        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            listOf("common" to "Common (44)", "all" to "All 65,535 Ports").forEach { (mode, lbl) ->
                                val act = portScanMode == mode
                                Box(
                                    Modifier.weight(1f).clip(RoundedCornerShape(99.dp))
                                        .background(if (act) theme.accent else Color.White.copy(alpha = 0.08f))
                                        .clickable { if (hostScanningIp == null) portScanMode = mode }
                                        .padding(vertical = 6.dp),
                                    contentAlignment = Alignment.Center
                                ) { Text(lbl, color = if (act) Color.White else theme.textPrimary, fontSize = 10.5.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                            }
                        }
                        if (hostScanningIp != null) {
                            PortScanLiveProgressBox(
                                done = portScanDone,
                                total = portScanTotal,
                                currentPort = portScanCurrent,
                                elapsedMs = portScanElapsedMs,
                                liveOpen = portScanLiveOpen,
                                theme = theme,
                                onStop = { stopPortScan() }
                            )
                        }
                    }
                    if (toolKind == 4) {
                        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                            listOf("ALL", "A", "AAAA", "CNAME", "MX", "NS", "TXT", "CAA", "SOA").forEach { rt ->
                                val act = dnsType == rt
                                Box(
                                    Modifier.clip(RoundedCornerShape(99.dp))
                                        .background(if (act) theme.accent else Color.White.copy(alpha = 0.08f))
                                        .clickable { dnsType = rt }.padding(horizontal = 8.dp, vertical = 4.dp)
                                ) { Text(rt, color = if (act) Color.White else theme.textSecondary, fontSize = 10.sp, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold) }
                            }
                        }
                    }
                    toolOutJson?.let { res ->
                        when (toolKind) {
                            0 -> {
                                val pRes = pingLiveJson ?: res
                                val pIp = pRes.optClean("resolved_ip").ifBlank { "—" }
                                val pHost = pRes.optClean("hostname")
                                val pGrade = pRes.optClean("quality_grade").ifBlank { "Ready" }
                                val pMethod = pRes.optClean("method").ifBlank { pingProto }
                                val pSent = pRes.optInt("sent")
                                val pRecv = pRes.optInt("received")
                                val pLoss = pRes.optDouble("loss_pct", 0.0)
                                val pAvg = if (!pRes.isNull("avg_ms")) pRes.optDouble("avg_ms") else null
                                val pMin = if (!pRes.isNull("min_ms")) pRes.optDouble("min_ms") else null
                                val pMax = if (!pRes.isNull("max_ms")) pRes.optDouble("max_ms") else null
                                val pJit = if (!pRes.isNull("jitter_ms")) pRes.optDouble("jitter_ms") else null
                                val pMed = if (!pRes.isNull("median_ms")) pRes.optDouble("median_ms") else null
                                val pP95 = if (!pRes.isNull("p95_ms")) pRes.optDouble("p95_ms") else null
                                val pStd = if (!pRes.isNull("stddev_ms")) pRes.optDouble("stddev_ms") else null
                                val pTtl = if (!pRes.isNull("last_ttl")) pRes.optInt("last_ttl", -1).takeIf { it >= 0 } else null
                                val gradeCol = when (pGrade) {
                                    "Excellent" -> Color(0xFF47DB8F)
                                    "Good" -> Color(0xFF28B5D9)
                                    "Fair" -> Color(0xFFFAAD42)
                                    else -> Color(0xFFE55365)
                                }

                                // Resolved IP + Reverse DNS + Quality Grade + TTL Header
                                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                    Column(Modifier.weight(1f)) {
                                        Text(
                                            if (pHost.isNotBlank() && pHost != pIp) "$pIp · $pHost" else pIp,
                                            color = theme.textPrimary,
                                            fontSize = 11.5.sp,
                                            fontWeight = FontWeight.Bold,
                                            fontFamily = FontFamily.Monospace,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis
                                        )
                                        Text(
                                            "$pMethod · $pRecv/$pSent pkts (${"%.1f".format(pLoss)}% loss)",
                                            color = theme.textSecondary,
                                            fontSize = 10.sp,
                                            fontFamily = FontFamily.Monospace
                                        )
                                    }
                                    if (pTtl != null) LanCapBadge("TTL $pTtl", Color(0xFF668FFF))
                                    LanCapBadge(if (pingRunning) "LIVE" else pGrade, if (pingRunning) Color(0xFF38C77A) else gradeCol)
                                }

                                // Live Streaming Latency Waveform + Color-Coded Bar Chart
                                val pktsArr = pRes.optJSONArray("packets")
                                val pktList = (0 until (pktsArr?.length() ?: 0)).map { pktsArr!!.getJSONObject(it) }
                                if (pktList.isNotEmpty()) {
                                    val visible = pktList.takeLast(32)
                                    val peakMs = max(10.0, visible.mapNotNull { if (!it.isNull("latency_ms")) it.optDouble("latency_ms") else null }.maxOrNull() ?: 10.0) * 1.15
                                    Canvas(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .height(92.dp)
                                            .clip(RoundedCornerShape(10.dp))
                                            .background(Color.Black.copy(alpha = if (theme.isLight) 0.06f else 0.30f))
                                            .padding(horizontal = 8.dp, vertical = 8.dp)
                                    ) {
                                        val w = size.width
                                        val h = size.height
                                        val n = max(1, visible.size)
                                        val slot = w / max(8, n)
                                        val bw = max(3f, slot * 0.56f)
                                        val off = max(0, max(8, n) - n)

                                        // Average RTT horizontal guide line
                                        if (pAvg != null) {
                                            val avgY = h - ((pAvg / peakMs).coerceIn(0.0, 1.0).toFloat() * h)
                                            drawLine(
                                                color = Color.White.copy(alpha = 0.25f),
                                                start = Offset(0f, avgY),
                                                end = Offset(w, avgY),
                                                strokeWidth = 1.2f
                                            )
                                        }

                                        val linePath = Path()
                                        var started = false
                                        visible.forEachIndexed { idx, pk ->
                                            val cx = (off + idx) * slot + slot * 0.5f
                                            if (!pk.isNull("latency_ms")) {
                                                val ms = pk.optDouble("latency_ms")
                                                val bh = max(4f, ((ms / peakMs).coerceIn(0.0, 1.0).toFloat() * h))
                                                val col = when {
                                                    ms < 30.0 -> Color(0xFF47DB8F)
                                                    ms < 80.0 -> Color(0xFF28B5D9)
                                                    ms < 150.0 -> Color(0xFFFAAD42)
                                                    else -> Color(0xFFE55365)
                                                }
                                                drawRoundRect(
                                                    color = col.copy(alpha = 0.55f),
                                                    topLeft = Offset(cx - bw * 0.5f, h - bh),
                                                    size = Size(bw, bh),
                                                    cornerRadius = CornerRadius(3f, 3f)
                                                )
                                                val py = h - bh
                                                if (!started) { linePath.moveTo(cx, py); started = true } else linePath.lineTo(cx, py)
                                                drawCircle(Color.White, radius = 2.4f, center = Offset(cx, py))
                                            } else {
                                                // Packet loss red marker bar
                                                drawRoundRect(
                                                    color = Color(0xFFE55365).copy(alpha = 0.85f),
                                                    topLeft = Offset(cx - bw * 0.35f, h - 14f),
                                                    size = Size(bw * 0.7f, 14f),
                                                    cornerRadius = CornerRadius(2f, 2f)
                                                )
                                                started = false
                                            }
                                        }
                                        if (visible.size > 1) {
                                            drawPath(linePath, color = theme.accent, style = Stroke(width = 2f))
                                        }
                                    }
                                }

                                // Pro Statistical Breakdown
                                InfoRow("Avg / Median (p50)", "${pAvg?.let { "%.2f".format(it) } ?: "—"} / ${pMed?.let { "%.2f".format(it) } ?: "—"} ms", theme)
                                InfoRow("Min / Max / p95", "${pMin?.let { "%.1f".format(it) } ?: "—"} / ${pMax?.let { "%.1f".format(it) } ?: "—"} / ${pP95?.let { "%.1f".format(it) } ?: "—"} ms", theme)
                                InfoRow("Jitter / StdDev (σ)", "±${pJit?.let { "%.2f".format(it) } ?: "—"} / ${pStd?.let { "%.2f".format(it) } ?: "—"} ms", theme)

                                // Live Per-Packet Log (newest first)
                                if (pktList.isNotEmpty()) {
                                    Text("PACKET LOG (LATEST)", color = theme.accent, fontSize = 9.5.sp, fontWeight = FontWeight.Bold, letterSpacing = 0.5.sp)
                                    pktList.asReversed().take(10).forEach { pk ->
                                        val seq = pk.optInt("seq")
                                        val ttl = if (!pk.isNull("ttl")) "ttl=${pk.optInt("ttl")}" else ""
                                        val bts = pk.optInt("bytes").takeIf { it > 0 }?.let { "${it}B" } ?: ""
                                        val st = pk.optClean("status")
                                        val left = listOf("#$seq", bts, ttl).filter { it.isNotBlank() }.joinToString(" · ")
                                        val right = if (!pk.isNull("latency_ms")) "${"%.2f".format(pk.optDouble("latency_ms"))} ms" else st.ifBlank { "Timeout" }
                                        Row(Modifier.fillMaxWidth().padding(vertical = 1.dp), verticalAlignment = Alignment.CenterVertically) {
                                            Text(left, color = theme.textSecondary, fontSize = 10.sp, fontFamily = FontFamily.Monospace, modifier = Modifier.weight(1f))
                                            Text(
                                                right,
                                                color = if (pk.isNull("latency_ms")) Color(0xFFE55365) else Color(0xFF47DB8F),
                                                fontSize = 10.5.sp,
                                                fontWeight = FontWeight.Bold,
                                                fontFamily = FontFamily.Monospace
                                            )
                                        }
                                    }
                                }
                            }
                            1 -> {
                                val hops = res.optJSONArray("hops")
                                val hopObjs = (0 until (hops?.length() ?: 0)).map { hops!!.getJSONObject(it) }
                                val pins = hopObjs.mapNotNull { h ->
                                    if (!h.isNull("lat") && !h.isNull("lon")) {
                                        val num = h.optInt("hop")
                                        val ip = h.optClean("ip")
                                        val host = h.optClean("hostname")
                                        val loc = listOf(h.optClean("city"), h.optClean("country_code")).filter { it.isNotBlank() }.joinToString(", ")
                                        GeoMapPin(
                                            id = "$num:$ip",
                                            label = "#$num · ${host.ifBlank { ip }}",
                                            subtitle = loc.ifBlank { h.optClean("isp").ifBlank { ip } },
                                            lat = h.optDouble("lat"),
                                            lon = h.optDouble("lon"),
                                            hopNum = num
                                        )
                                    } else null
                                }
                                Text(
                                    "${hopObjs.size} hops · ${res.optLong("elapsed_ms")} ms · ${pins.size} GPS geolocated",
                                    color = theme.accent,
                                    fontSize = 10.5.sp,
                                    fontFamily = FontFamily.Monospace,
                                    fontWeight = FontWeight.Bold
                                )
                                if (pins.isNotEmpty()) {
                                    GeoRouteMapCanvas(
                                        pins = pins,
                                        selectedId = selectedRouteHop,
                                        theme = theme,
                                        onSelectPin = { selectedRouteHop = it.id }
                                    )
                                }
                                hopObjs.forEach { h ->
                                    val num = h.optInt("hop")
                                    val ip = h.optClean("ip").ifBlank { "*" }
                                    val key = "$num:$ip"
                                    val host = h.optClean("hostname")
                                    val isPriv = h.optBoolean("is_private")
                                    val latVal = if (!h.isNull("lat")) h.optDouble("lat") else null
                                    val lonVal = if (!h.isNull("lon")) h.optDouble("lon") else null
                                    val loc = listOf(h.optClean("city"), h.optClean("region"), h.optClean("country_code"))
                                        .filter { it.isNotBlank() }.joinToString(", ")
                                    val isp = h.optClean("isp")
                                    val msTxt = if (h.isNull("latency_ms")) "*" else "${String.format("%.1f", h.optDouble("latency_ms"))} ms"
                                    val sel = selectedRouteHop == key
                                    Column(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clip(RoundedCornerShape(10.dp))
                                            .background(if (sel) Color(0xFFFAAD42).copy(alpha = 0.14f) else Color.White.copy(alpha = 0.04f))
                                            .clickable { if (latVal != null && lonVal != null) selectedRouteHop = key }
                                            .padding(horizontal = 9.dp, vertical = 6.dp),
                                        verticalArrangement = Arrangement.spacedBy(2.dp)
                                    ) {
                                        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                                            Text("#$num", color = if (sel) Color(0xFFFAAD42) else theme.accent, fontSize = 11.sp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace, modifier = Modifier.width(30.dp))
                                            Text(ip, color = theme.textPrimary, fontSize = 11.5.sp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                                            Text(msTxt, color = theme.textSecondary, fontSize = 10.5.sp, fontFamily = FontFamily.Monospace, maxLines = 1, softWrap = false)
                                        }
                                        if (host.isNotBlank() && host != ip) {
                                            Text(host, color = theme.textSecondary, fontSize = 9.5.sp, fontFamily = FontFamily.Monospace, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                        }
                                        val geoLine = when {
                                            loc.isNotBlank() && isp.isNotBlank() -> "📍 $loc · $isp"
                                            loc.isNotBlank() -> "📍 $loc"
                                            isPriv -> "Local / Private Network"
                                            else -> ""
                                        }
                                        if (geoLine.isNotBlank()) {
                                            Text(geoLine, color = if (loc.isNotBlank()) Color(0xFF47DB8F) else theme.textSecondary, fontSize = 9.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                        }
                                        if (sel && latVal != null && lonVal != null) {
                                            Text(formatGpsCoord(latVal, lonVal), color = Color(0xFFFAAD42), fontSize = 9.5.sp, fontFamily = FontFamily.Monospace)
                                        }
                                    }
                                }
                                val note = res.optClean("note")
                                if (note.isNotBlank()) {
                                    Text(note, color = theme.textSecondary, fontSize = 10.sp)
                                }
                            }
                            2 -> {
                                val ps = res.optJSONArray("open_ports")
                                InfoRow("Scanned", "${res.optInt("scanned_count")} ports (${res.optLong("scan_ms")} ms)", theme)
                                if (ps != null) for (i in 0 until ps.length()) {
                                    val sp = ps.getJSONObject(i)
                                    InfoRow(":${sp.optInt("port")} ${sp.optString("service")}", "${String.format("%.1f", sp.optDouble("latency_ms"))} ms", theme)
                                }
                            }
                            3 -> {
                                val ls = res.optJSONArray("lines")
                                if (ls != null) for (i in 0 until minOf(ls.length(), 14)) {
                                    Text(ls.optString(i), color = theme.textPrimary, fontSize = 10.sp, fontFamily = FontFamily.Monospace)
                                }
                            }
                            4 -> {
                                InfoRow("Server · Time", "${res.optString("server")} · ${res.optLong("query_ms")} ms", theme)
                                val recs = res.optJSONArray("records")
                                if (recs != null) for (i in 0 until minOf(recs.length(), 16)) {
                                    val r = recs.getJSONObject(i)
                                    InfoRow("${r.optString("rtype")} (${r.optInt("ttl")}s)", r.optString("value"), theme)
                                }
                            }
                            5 -> {
                                InfoRow("Vendor", res.optString("vendor"), theme)
                                InfoRow("Registry", res.optString("registry"), theme)
                                InfoRow("Type · Admin", "${res.optString("mac_type")} · ${res.optString("administration")}", theme)
                                InfoRow("SLAP Quadrant", res.optString("slap_quadrant"), theme)
                                InfoRow("Known Use", res.optString("known_use"), theme)
                                InfoRow("Multicast Group", res.optString("multicast_group"), theme)
                                InfoRow("IPv6 Link-Local", res.optString("ipv6_link_local"), theme)
                            }
                            else -> {
                                InfoRow("Network", res.optString("network_cidr"), theme)
                                InfoRow("Mask / Wildcard", "${res.optString("subnet_mask")} / ${res.optString("wildcard_mask")}", theme)
                                InfoRow("Range", "${res.optString("first_host")} – ${res.optString("last_host")}", theme)
                                InfoRow("Usable / Total", "${res.optString("usable_hosts")} / ${res.optString("total_addresses")}", theme)
                                InfoRow("Type / Block", "${res.optString("address_type")} · ${res.optString("registry_block")}", theme)
                                InfoRow("Hex / Dec", "${res.optString("hexadecimal")} · ${res.optString("decimal")}", theme)
                                InfoRow("Reverse DNS", res.optString("reverse_dns"), theme)
                                if (!res.optBoolean("is_ipv6")) {
                                    InfoRow("IPv4-Mapped", res.optString("ipv4_mapped"), theme)
                                    InfoRow("6to4 · NAT64", "${res.optString("six_to_four")} · ${res.optString("nat64")}", theme)
                                }
                                val subs = res.optJSONArray("subnets")
                                if (subs != null && subs.length() > 0) {
                                    InfoRow("Subnets (/${res.optInt("subnet_split_prefix")})", "${res.optString("subnet_count")} total", theme)
                                    for (i in 0 until minOf(subs.length(), 4)) {
                                        val s = subs.getJSONObject(i)
                                        InfoRow(s.optString("cidr"), s.optString("range"), theme)
                                    }
                                }
                            }
                        }
                    }
                }
            }
            4 -> {
                AndroidUnifiedSpeedStudio(
                    speedJson = speedJson,
                    isRunningInternet = busy,
                    onRunInternet = { runSpeed() },
                    gatewayIp = netInfoJson?.optJSONObject("connection")?.optString("default_gateway_v4", "")?.takeIf { it.isNotBlank() && it != "null" },
                    lanHostIps = buildList {
                        val arr = lanJson?.optJSONArray("hosts")
                        if (arr != null) {
                            for (i in 0 until min(arr.length(), 6)) {
                                val h = arr.optJSONObject(i) ?: continue
                                if (!h.optBoolean("is_self", false)) {
                                    val ip = h.optString("ip", "")
                                    val nm = h.optString("hostname", "").takeIf { it.isNotBlank() && it != "null" } ?: ip
                                    if (ip.isNotBlank()) add(nm to ip)
                                }
                            }
                        }
                    },
                    theme = theme,
                )
            }
            else -> {
                BentoRow(
                    leftWeight = 1.1f,
                    rightWeight = 0.9f,
                    left = {
                        GlassCardBox(
                            "OPEN PORTS · ON-DEMAND",
                            inspector?.let { "${it.scanMs} ms · $portsSource" } ?: "Idle",
                            theme
                        ) {
                            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                Text(
                                    inspector?.let { "${it.totalListening} LISTEN · ${it.totalActive} ACTIVE" } ?: "Zero idle polling",
                                    color = theme.textPrimary,
                                    fontSize = ui.bodySp,
                                    fontFamily = FontFamily.Monospace,
                                    fontWeight = FontWeight.Bold,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f)
                                )
                                if (BuildConfig.IS_POWER_EDITION) {
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(99.dp))
                                            .background(Color(0xFFFAAD42).copy(alpha = 0.22f))
                                            .clickable { runInspect(elevated = true) }
                                            .padding(horizontal = ui.pillPadH, vertical = ui.pillPadV)
                                    ) {
                                        Text("⚡ Escalate", color = Color(0xFFFAAD42), fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                    }
                                }
                                Box(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(99.dp))
                                        .background(theme.accent)
                                        .clickable { runInspect(elevated = false) }
                                        .padding(horizontal = ui.pillPadH, vertical = ui.pillPadV)
                                ) {
                                    Text(if (busy) "Scanning…" else "↻ Scan", color = Color.White, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                }
                            }
                            portsEscMsg?.let { msg ->
                                Text(msg, color = Color(0xFFFAAD42), fontSize = ui.captionSp)
                            }
                            SankeyDiagramCanvas(
                                flows = inspector?.portFlows ?: emptyList(),
                                theme = theme,
                                emptyMsg = if (inspector != null) {
                                    if (BuildConfig.IS_POWER_EDITION) {
                                        "Android SELinux restricts /proc/net/tcp. Tap ⚡ Escalate (Shizuku or Root) to view all device ports."
                                    } else {
                                        "Android SELinux restricts /proc/net/tcp for non-root apps (0 app sockets open)."
                                    }
                                } else {
                                    "Tap Scan to map open sockets & processes."
                                }
                            )
                        }
                    },
                    right = {
                        GlassCardBox(
                            "SOCKET TABLE",
                            "${inspector?.ports?.size ?: 0} entries",
                            theme
                        ) {
                            val list = inspector?.ports ?: emptyList()
                            if (list.isEmpty()) {
                                InfoRow("Inspection Scope", portsSource, theme)
                                InfoRow("Listening Ports", "${inspector?.totalListening ?: 0}", theme)
                                InfoRow("Active Connections", "${inspector?.totalActive ?: 0}", theme)
                                Text(
                                    if (BuildConfig.IS_POWER_EDITION)
                                        "Tap ⚡ Escalate via Shizuku or Root to inspect device-wide listening & established sockets."
                                    else
                                        "Google Play Store Edition runs cleanly inside the Android sandbox and inspects only app-visible sockets.",
                                    color = theme.textSecondary,
                                    fontSize = ui.bodySp
                                )
                            } else {
                                list.take(20).forEach { p ->
                                    InfoRow(":${p.port} ${p.protocol} · ${p.process}", p.state, theme)
                                }
                            }
                        }
                    }
                )
            }
        }
    }
}

@Composable
fun AndroidStorageSection(t: MobileTelemetry, theme: GlassTheme, initialSubTab: Int = 0) {
    val ui = rememberUiTokens()
    var subTab by remember(initialSubTab) { mutableIntStateOf(initialSubTab.coerceIn(0, 3)) }
    var breakdown by remember { mutableStateOf<StorageBreakdownData?>(null) }
    var spaceMap by remember { mutableStateOf<SpaceMapData?>(null) }
    var selectedTile by remember { mutableStateOf<TreemapTile?>(null) }
    var navStack by remember { mutableStateOf<List<String>>(emptyList()) }
    var inspector by remember { mutableStateOf<InspectorData?>(null) }
    var locksSource by remember { mutableStateOf("App Sandbox") }
    var locksEscMsg by remember { mutableStateOf<String?>(null) }
    val privGen by PowerPrivilegeBridge.privilegeGen
    var scanning by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val ctx = LocalContext.current
    var hasAllFiles by remember {
        mutableStateOf(Build.VERSION.SDK_INT < Build.VERSION_CODES.R || Environment.isExternalStorageManager())
    }

    LaunchedEffect(Unit) {
        breakdown = withContext(Dispatchers.IO) {
            AndroidPowerTelemetry.collectRealStorageBreakdown(
                ctx, t.storageTotalBytes, t.storageUsedBytes, t.storageFreeBytes
            ) ?: parseBreakdownJson(OStatBridge.safeStorageBreakdownJson())
        }
    }

    fun scanSpace(root: String = "", pushCurrent: Boolean = false) {
        if (scanning) return
        hasAllFiles = Build.VERSION.SDK_INT < Build.VERSION_CODES.R || Environment.isExternalStorageManager()
        if (pushCurrent && spaceMap != null) navStack = navStack + spaceMap!!.rootPath
        if (root.isEmpty()) navStack = emptyList()
        scanning = true
        scope.launch {
            val sm = withContext(Dispatchers.IO) {
                val target = when {
                    root.isNotBlank() -> root
                    hasAllFiles -> "/storage/emulated/0"
                    else -> "/system"
                }
                var parsed = parseSpaceMapJson(OStatBridge.safeSpaceMapJson(target))
                if (parsed == null || (parsed.totalFiles == 0 && root.isEmpty())) {
                    parsed = parseSpaceMapJson(OStatBridge.safeSpaceMapJson("/system"))
                }
                if (parsed == null || (parsed.totalFiles == 0 && root.isEmpty())) {
                    parsed = parseSpaceMapJson(OStatBridge.safeSpaceMapJson(ctx.dataDir.absolutePath))
                }
                parsed
            }
            spaceMap = sm
            if (sm?.breakdown != null) breakdown = sm.breakdown
            selectedTile = null
            scanning = false
        }
    }

    fun scanLocks(elevated: Boolean = false) {
        if (scanning) return
        hasAllFiles = AndroidPowerTelemetry.hasAllFilesAccess()
        if (elevated) {
            val (ready, msg) = PowerPrivilegeBridge.requestEscalation(ctx)
            locksEscMsg = msg
            if (!ready && !hasAllFiles) return
        }
        scanning = true
        scope.launch {
            val res = withContext(Dispatchers.IO) {
                val base = parseInspectorJson(OStatBridge.safeInspectJson())
                AndroidPowerTelemetry.scanElevatedInspector(ctx, base)
            }
            inspector = res.data
            locksSource = res.sourceLabel
            if (res.elevated) locksEscMsg = "Elevated via ${res.sourceLabel}"
            scanning = false
        }
    }

    LaunchedEffect(privGen) {
        if (privGen > 0 && subTab == 2 && PowerPrivilegeBridge.activeBackend() != EscalationBackend.NONE) {
            scanLocks(elevated = false)
        }
    }

    LaunchedEffect(initialSubTab) {
        if (initialSubTab == 1 && spaceMap == null) scanSpace()
        if (initialSubTab == 2 && inspector == null) scanLocks()
    }

    Column(verticalArrangement = Arrangement.spacedBy(ui.sectionGap)) {
        Row(
            Modifier
                .fillMaxWidth()
                .then(if (!ui.isTablet) Modifier.horizontalScroll(rememberScrollState()) else Modifier),
            horizontalArrangement = Arrangement.spacedBy(if (ui.isTablet) 10.dp else 6.dp)
        ) {
            listOf(0 to "Overview", 1 to "Space Map", 2 to "File Locks", 3 to "Speed Test").forEach { (idx, lbl) ->
                val active = subTab == idx
                Box(
                    modifier = Modifier
                        .then(if (ui.isTablet) Modifier.weight(1f) else Modifier)
                        .clip(RoundedCornerShape(99.dp))
                        .background(if (active) theme.accent else Color.White.copy(alpha = if (theme.isLight) 0.35f else 0.08f))
                        .border(1.dp, if (active) theme.accent else theme.border.copy(alpha = 0.35f), RoundedCornerShape(99.dp))
                        .clickable {
                            subTab = idx
                            if (idx == 1 && spaceMap == null) scanSpace()
                            if (idx == 2 && inspector == null) scanLocks()
                        }
                        .padding(horizontal = ui.pillPadH, vertical = ui.pillPadV),
                    contentAlignment = Alignment.Center
                ) {
                    Text(lbl, color = if (active) Color.White else theme.textPrimary, fontSize = ui.buttonSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                }
            }
        }

        when (subTab) {
            0 -> {
                BentoRow(
                    leftWeight = 1f,
                    rightWeight = 1f,
                    left = {
                        StorageGlassCard(t, theme)
                        GlassCardBox("STORAGE HEALTH", "${BuildConfig.EDITION_NAME} Ed.", theme) {
                            InfoRow("Filesystem", "UFS / F2FS Encrypted", theme)
                            InfoRow("Status", "Healthy", theme)
                            InfoRow("Mode", if (BuildConfig.IS_POWER_EDITION) "Power (Direct / Sideload)" else "Store (Google Play)", theme)
                            InfoRow("Free Capacity", fmtBytesPublic(t.storageFreeBytes), theme)
                        }
                    },
                    right = {
                        val br = breakdown
                        if (br != null) {
                            StorageBreakdownCard(br, theme) {
                                subTab = 1
                                if (spaceMap == null) scanSpace()
                            }
                        } else {
                            GlassCardBox("STORAGE BREAKDOWN", "Analyzing…", theme) {
                                Text("Computing storage category breakdown…", color = theme.textSecondary, fontSize = ui.bodySp)
                            }
                        }
                    }
                )
            }
            1 -> {
                BentoRow(
                    leftWeight = 1.25f,
                    rightWeight = 0.75f,
                    left = {
                        GlassCardBox(
                            "SPACE MAP · ON-DEMAND",
                            spaceMap?.let { "${it.scanMs} ms · 0% idle" } ?: "Idle",
                            theme
                        ) {
                            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                if (navStack.isNotEmpty()) {
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(99.dp))
                                            .background(Color.White.copy(alpha = 0.12f))
                                            .clickable {
                                                val prev = navStack.last()
                                                navStack = navStack.dropLast(1)
                                                scanSpace(prev, false)
                                            }
                                            .padding(horizontal = 12.dp, vertical = 7.dp)
                                    ) {
                                        Text("↑ Up", color = theme.textPrimary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold)
                                    }
                                }
                                Text(
                                    spaceMap?.let { "${fmtBytesPublic(it.totalBytes)} · ${it.totalFiles} files" } ?: "Tap Scan",
                                    color = theme.textPrimary,
                                    fontSize = ui.bodySp,
                                    fontFamily = FontFamily.Monospace,
                                    modifier = Modifier.weight(1f)
                                )
                                Box(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(99.dp))
                                        .background(theme.accent)
                                        .clickable { scanSpace(spaceMap?.rootPath ?: "", false) }
                                        .padding(horizontal = ui.pillPadH, vertical = ui.pillPadV)
                                ) {
                                    Text(if (scanning) "Scanning…" else "↻ Scan", color = Color.White, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                }
                            }

                            Row(
                                Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                if (BuildConfig.IS_POWER_EDITION && !hasAllFiles && Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(99.dp))
                                            .background(Color(0xFFFAAD42).copy(alpha = 0.22f))
                                            .clickable {
                                                runCatching {
                                                    val intent = Intent(
                                                        Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                                                        Uri.parse("package:${ctx.packageName}")
                                                    )
                                                    ctx.startActivity(intent)
                                                }.onFailure {
                                                    runCatching { ctx.startActivity(Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION)) }
                                                }
                                            }
                                            .padding(horizontal = 12.dp, vertical = 6.dp)
                                    ) {
                                        Text("Unlock Full /sdcard →", color = Color(0xFFFAAD42), fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                    }
                                }
                                if (hasAllFiles) {
                                    val act = spaceMap?.rootPath?.startsWith("/storage/emulated/0") == true
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(99.dp))
                                            .background(if (act) theme.accent else Color.White.copy(alpha = 0.10f))
                                            .clickable { scanSpace("/storage/emulated/0", false) }
                                            .padding(horizontal = 12.dp, vertical = 6.dp)
                                    ) { Text("Internal", color = if (act) Color.White else theme.textPrimary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                }
                                listOf("/system" to "System", "/product" to "Product", ctx.dataDir.absolutePath to "App Data").forEach { (path, lbl) ->
                                    val act = spaceMap?.rootPath == path
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(99.dp))
                                            .background(if (act) theme.accent else Color.White.copy(alpha = 0.10f))
                                            .clickable { scanSpace(path, false) }
                                            .padding(horizontal = 12.dp, vertical = 6.dp)
                                    ) { Text(lbl, color = if (act) Color.White else theme.textPrimary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                                }
                            }

                            var copiedToast by remember { mutableStateOf<String?>(null) }
                            fun copyPath(p: String) {
                                val cm = ctx.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                                cm?.setPrimaryClip(ClipData.newPlainText("path", p))
                                copiedToast = "Copied"
                            }
                            fun openContainingFolderInFiles(path: String, isDir: Boolean) {
                                val dirPath = if (isDir) path else (File(path).parent ?: path)
                                val extRoot = Environment.getExternalStorageDirectory().absolutePath.trimEnd('/')
                                val rel = when {
                                    dirPath == extRoot || dirPath == "/storage/emulated/0" -> ""
                                    dirPath.startsWith("$extRoot/") -> dirPath.removePrefix("$extRoot/")
                                    dirPath.startsWith("/storage/emulated/0/") -> dirPath.removePrefix("/storage/emulated/0/")
                                    else -> null
                                }
                                if (rel != null) {
                                    val docId = "primary:$rel"
                                    val docUri = DocumentsContract.buildDocumentUri("com.android.externalstorage.documents", docId)
                                    val opened = runCatching {
                                        val intent = Intent(Intent.ACTION_VIEW).apply {
                                            setDataAndType(docUri, DocumentsContract.Document.MIME_TYPE_DIR)
                                            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_GRANT_READ_URI_PERMISSION)
                                        }
                                        ctx.startActivity(intent)
                                        true
                                    }.getOrDefault(false)
                                    if (opened) return

                                    val openedTree = runCatching {
                                        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).apply {
                                            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                                                putExtra(DocumentsContract.EXTRA_INITIAL_URI, docUri)
                                            }
                                            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                                        }
                                        ctx.startActivity(intent)
                                        true
                                    }.getOrDefault(false)
                                    if (openedTree) return
                                }
                                val fallbackOk = runCatching {
                                    val docUri = DocumentsContract.buildDocumentUri("com.android.externalstorage.documents", "primary:")
                                    val intent = Intent(Intent.ACTION_VIEW).apply {
                                        setDataAndType(docUri, DocumentsContract.Document.MIME_TYPE_DIR)
                                        addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                                    }
                                    ctx.startActivity(intent)
                                    true
                                }.getOrDefault(false)
                                if (!fallbackOk) copyPath(dirPath)
                            }

                            spaceMap?.rootPath?.takeIf { it.isNotBlank() }?.let { rp ->
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                                ) {
                                    Text(
                                        rp,
                                        color = theme.textSecondary,
                                        fontSize = ui.captionSp,
                                        fontFamily = FontFamily.Monospace,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                        modifier = Modifier.weight(1f)
                                    )
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(99.dp))
                                            .background(Color(0xFF42DB8F).copy(alpha = 0.22f))
                                            .clickable { openContainingFolderInFiles(rp, true) }
                                            .padding(horizontal = 10.dp, vertical = 5.dp)
                                    ) {
                                        Text("Open Files", color = Color(0xFF42DB8F), fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                    }
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(99.dp))
                                            .background(Color.White.copy(alpha = 0.10f))
                                            .clickable { copyPath(rp) }
                                            .padding(horizontal = 10.dp, vertical = 5.dp)
                                    ) {
                                        Text(copiedToast ?: "Copy", color = theme.textPrimary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                    }
                                }
                            }

                            selectedTile?.let { sel ->
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(12.dp))
                                        .background(Color.White.copy(alpha = if (theme.isLight) 0.45f else 0.10f))
                                        .padding(12.dp),
                                    verticalArrangement = Arrangement.spacedBy(6.dp)
                                ) {
                                    Text(sel.name, color = theme.textPrimary, fontSize = ui.bodySp, fontWeight = FontWeight.Bold, maxLines = 2)
                                    Text(
                                        "${fmtBytesPublic(sel.bytes)} · ${"%.1f".format(sel.pct)}% · ${sel.category}",
                                        color = theme.accent,
                                        fontSize = ui.captionSp,
                                        fontFamily = FontFamily.Monospace
                                    )
                                    Text(
                                        sel.path,
                                        color = theme.textSecondary,
                                        fontSize = ui.captionSp,
                                        fontFamily = FontFamily.Monospace,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                        if (sel.isDir) {
                                            Box(
                                                modifier = Modifier
                                                    .clip(RoundedCornerShape(99.dp))
                                                    .background(theme.accent)
                                                    .clickable { scanSpace(sel.path, true) }
                                                    .padding(horizontal = 12.dp, vertical = 6.dp)
                                            ) {
                                                Text("▸ Drill In", color = Color.White, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                            }
                                        }
                                        Box(
                                            modifier = Modifier
                                                .clip(RoundedCornerShape(99.dp))
                                                .background(Color(0xFF42DB8F).copy(alpha = 0.24f))
                                                .clickable { openContainingFolderInFiles(sel.path, sel.isDir) }
                                                .padding(horizontal = 12.dp, vertical = 6.dp)
                                        ) {
                                            Text("Open Files", color = Color(0xFF42DB8F), fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                        }
                                        Box(
                                            modifier = Modifier
                                                .clip(RoundedCornerShape(99.dp))
                                                .background(Color.White.copy(alpha = 0.12f))
                                                .clickable { copyPath(sel.path) }
                                                .padding(horizontal = 12.dp, vertical = 6.dp)
                                        ) {
                                            Text("Copy Path", color = theme.textPrimary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                        }
                                    }
                                }
                            }

                            val tiles = spaceMap?.rects ?: emptyList()
                            Canvas(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(if (ui.isTablet) 360.dp else 230.dp)
                                    .clip(RoundedCornerShape(14.dp))
                                    .background(Color.Black.copy(alpha = if (theme.isLight) 0.08f else 0.34f))
                                    .pointerInput(tiles) {
                                        detectTapGestures { pos ->
                                            val nx = pos.x / max(1f, size.width.toFloat())
                                            val ny = pos.y / max(1f, size.height.toFloat())
                                            val hit = tiles.firstOrNull {
                                                nx >= it.x && nx <= it.x + it.w && ny >= it.y && ny <= it.y + it.h
                                            }
                                            if (hit != null && selectedTile?.path == hit.path) {
                                                openContainingFolderInFiles(hit.path, hit.isDir)
                                            } else {
                                                selectedTile = hit
                                            }
                                        }
                                    }
                            ) {
                                tiles.forEach { r ->
                                    val rx = (r.x * size.width).toFloat() + 2f
                                    val ry = (r.y * size.height).toFloat() + 2f
                                    val rw = max(3f, (r.w * size.width).toFloat() - 4f)
                                    val rh = max(3f, (r.h * size.height).toFloat() - 4f)
                                    val base = catColor(r.category)
                                    val isSel = selectedTile?.path == r.path && selectedTile?.bytes == r.bytes
                                    drawRoundRect(
                                        brush = Brush.linearGradient(
                                            listOf(base.copy(alpha = if (isSel) 0.98f else 0.84f), base.copy(alpha = 0.50f)),
                                            start = Offset(rx, ry),
                                            end = Offset(rx + rw, ry + rh)
                                        ),
                                        topLeft = Offset(rx, ry),
                                        size = Size(rw, rh),
                                        cornerRadius = CornerRadius(6f, 6f)
                                    )
                                    drawRoundRect(
                                        color = if (isSel) Color.White else Color.White.copy(alpha = 0.25f),
                                        topLeft = Offset(rx, ry),
                                        size = Size(rw, rh),
                                        cornerRadius = CornerRadius(6f, 6f),
                                        style = Stroke(if (isSel) 3f else 1f)
                                    )
                                    if (rw >= 135f && rh >= 58f) {
                                        val nc = drawContext.canvas.nativeCanvas
                                        val titlePaint = android.graphics.Paint().apply {
                                            color = android.graphics.Color.WHITE
                                            textSize = if (rw >= 220f) 28f else 22f
                                            isAntiAlias = true
                                            typeface = android.graphics.Typeface.DEFAULT_BOLD
                                        }
                                        val subPaint = android.graphics.Paint().apply {
                                            color = android.graphics.Color.argb(215, 240, 246, 255)
                                            textSize = if (rw >= 220f) 22f else 18f
                                            isAntiAlias = true
                                            typeface = android.graphics.Typeface.MONOSPACE
                                        }
                                        val maxChars = max(4, ((rw - 24f) / (titlePaint.textSize * 0.6f)).toInt())
                                        val labelTxt = if (r.name.length > maxChars) r.name.take(maxChars - 1) + "…" else r.name
                                        nc.drawText(labelTxt, rx + 14f, ry + titlePaint.textSize + 10f, titlePaint)
                                        if (rh >= 86f) {
                                            nc.drawText(fmtBytesPublic(r.bytes), rx + 14f, ry + titlePaint.textSize + subPaint.textSize + 18f, subPaint)
                                        }
                                    }
                                }
                            }
                        }
                    },
                    right = {
                        GlassCardBox(
                            "LARGEST ITEMS",
                            spaceMap?.let { "${it.largest.size} entries" } ?: "Tap Scan",
                            theme
                        ) {
                            val largest = spaceMap?.largest ?: emptyList()
                            if (largest.isEmpty()) {
                                Text("Tap Scan to inspect the largest folders and files on this volume.", color = theme.textSecondary, fontSize = ui.bodySp)
                            } else {
                                largest.take(12).forEach { it ->
                                    InfoRow("${if (it.isDir) "▸ " else ""}${it.name}", fmtBytesPublic(it.bytes), theme)
                                }
                            }
                        }
                    }
                )
            }
            2 -> {
                BentoRow(
                    leftWeight = 1.1f,
                    rightWeight = 0.9f,
                    left = {
                        GlassCardBox(
                            "FILE LOCKS · ON-DEMAND",
                            inspector?.let { "${it.scanMs} ms · $locksSource" } ?: "Idle",
                            theme
                        ) {
                            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                Text(
                                    inspector?.let { "${it.totalLocked} LOCKS · ${it.totalOpenWrite} FDS" } ?: "Zero idle polling",
                                    color = theme.textPrimary,
                                    fontSize = ui.bodySp,
                                    fontFamily = FontFamily.Monospace,
                                    fontWeight = FontWeight.Bold,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f)
                                )
                                if (BuildConfig.IS_POWER_EDITION) {
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(99.dp))
                                            .background(Color(0xFFFAAD42).copy(alpha = 0.22f))
                                            .clickable { scanLocks(elevated = true) }
                                            .padding(horizontal = ui.pillPadH, vertical = ui.pillPadV)
                                    ) {
                                        Text("⚡ Escalate", color = Color(0xFFFAAD42), fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                    }
                                }
                                Box(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(99.dp))
                                        .background(theme.accent)
                                        .clickable { scanLocks(elevated = false) }
                                        .padding(horizontal = ui.pillPadH, vertical = ui.pillPadV)
                                ) {
                                    Text(if (scanning) "Scanning…" else "↻ Scan", color = Color.White, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                }
                            }
                            if (BuildConfig.IS_POWER_EDITION && PowerPrivilegeBridge.activeBackend() == EscalationBackend.NONE) {
                                Row(
                                    Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                                ) {
                                    if (!hasAllFiles && Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                                        Box(
                                            modifier = Modifier
                                                .clip(RoundedCornerShape(99.dp))
                                                .background(Color(0xFFFAAD42).copy(alpha = 0.16f))
                                                .clickable { AndroidPowerTelemetry.openAllFilesSettings(ctx) }
                                                .padding(horizontal = 12.dp, vertical = 6.dp)
                                        ) {
                                            Text("Unlock /sdcard Locks →", color = Color(0xFFFAAD42), fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                                        }
                                    }
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(99.dp))
                                            .background(theme.accent.copy(alpha = 0.16f))
                                            .clickable { PowerPrivilegeBridge.openShizukuPage(ctx) }
                                            .padding(horizontal = 12.dp, vertical = 6.dp)
                                    ) {
                                        Text(
                                            if (PowerPrivilegeBridge.isShizukuRunning()) "Authorize Shizuku →" else "Setup Shizuku (No Root) →",
                                            color = theme.accent,
                                            fontSize = ui.captionSp,
                                            fontWeight = FontWeight.Bold,
                                            maxLines = 1,
                                            softWrap = false
                                        )
                                    }
                                }
                            }
                            locksEscMsg?.let { msg ->
                                Text(msg, color = Color(0xFFFAAD42), fontSize = ui.captionSp)
                            }
                            SankeyDiagramCanvas(
                                flows = inspector?.fileFlows ?: emptyList(),
                                theme = theme,
                                emptyMsg = "Tap Scan to map locked & open files visible in this scope."
                            )
                        }
                    },
                    right = {
                        GlassCardBox(
                            "OPEN & LOCKED DESCRIPTORS",
                            "${inspector?.files?.size ?: 0} files",
                            theme
                        ) {
                            val flist = inspector?.files ?: emptyList()
                            if (flist.isEmpty()) {
                                InfoRow("Inspection Scope", locksSource, theme)
                                InfoRow("Active Locks", "${inspector?.totalLocked ?: 0}", theme)
                                InfoRow("Open Write FDs", "${inspector?.totalOpenWrite ?: 0}", theme)
                                Text(
                                    "On-demand inspection uses zero background polling.",
                                    color = theme.textSecondary,
                                    fontSize = ui.bodySp
                                )
                            } else {
                                flist.take(18).forEach { f ->
                                    InfoRow("${f.process} · ${f.shortName}", if (f.isLocked) "LOCK" else f.access, theme)
                                }
                            }
                        }
                    }
                )
            }
            3 -> {
                AndroidDiskSpeedTestSection(theme)
            }
        }
    }
}

@Composable
fun FirstFiveMinutesTriageCard(theme: GlassTheme) {
    val ui = rememberUiTokens()
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    var report by remember { mutableStateOf<JSONObject?>(null) }
    var running by remember { mutableStateOf(false) }
    var expandedStep by remember { mutableIntStateOf(-1) }

    val trailing = when {
        running -> "Running…"
        report != null -> "${report!!.optString("overall_status", "OK")} · ${report!!.optInt("health_score", 100)}/100"
        else -> "On-Demand"
    }

    GlassCardBox("FIRST 5 MINUTES · NETFLIX PLAYBOOK", trailing, theme) {
        Row(
            Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(
                    report?.optString("primary_bottleneck", "Netflix 10-Step USE Triage") ?: "Netflix 10-Step USE Triage",
                    color = theme.textPrimary,
                    fontSize = if (ui.isTablet) 18.sp else 13.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                Text(
                    report?.optString("summary", "")?.takeIf { it.isNotBlank() }
                        ?: "Runs uptime, dmesg, vmstat, mpstat, pidstat, iostat, free, sar & top cleanly on demand.",
                    color = theme.textSecondary,
                    fontSize = ui.bodySp,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis
                )
            }
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(99.dp))
                    .background(theme.accent)
                    .clickable(enabled = !running) {
                        running = true
                        scope.launch {
                            report = withContext(Dispatchers.IO) {
                                AndroidPowerTelemetry.runEnrichedFirstFiveMinutes(ctx)
                            }
                            running = false
                        }
                    }
                    .padding(horizontal = ui.pillPadH, vertical = ui.pillPadV)
            ) {
                Text(
                    if (running) "Running…" else if (report == null) "▶ Run 60s" else "↻ Re-run",
                    color = Color.White,
                    fontSize = ui.buttonSp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    softWrap = false
                )
            }
        }

        val checks = report?.optJSONArray("checks")
        if (checks == null) {
            val previewSteps = listOf(
                "1. uptime" to "Load averages & saturation",
                "2. dmesg" to "Kernel & thermal events",
                "3. vmstat" to "Run queue & context switches",
                "4. mpstat" to "Per-core CPU imbalance",
                "5. pidstat" to "Top CPU-burning tasks",
                "6. iostat" to "Storage queue & latency",
                "7. free -m" to "RAM, buffers & ZRAM swap",
                "8. sar -n DEV" to "Interface throughput & drops",
                "9. sar -n TCP" to "TCP sockets & retransmits",
                "10. top" to "Combined bottleneck verdict",
            )
            Spacer(Modifier.height(4.dp))
            val cols = if (ui.isTablet) 2 else 1
            previewSteps.chunked(cols).forEach { rowPair ->
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    rowPair.forEach { (cmdName, desc) ->
                        Row(
                            modifier = Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(12.dp))
                                .background(Color.White.copy(alpha = if (theme.isLight) 0.35f else 0.05f))
                                .padding(horizontal = 12.dp, vertical = if (ui.isTablet) 10.dp else 7.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            Box(
                                Modifier.clip(RoundedCornerShape(6.dp)).background(theme.accent.copy(alpha = 0.16f)).padding(horizontal = 8.dp, vertical = 3.dp)
                            ) { Text("READY", color = theme.accent, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace) }
                            Column(Modifier.weight(1f)) {
                                Text(cmdName, color = theme.textPrimary, fontSize = ui.bodySp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace, maxLines = 1)
                                Text(desc, color = theme.textSecondary, fontSize = ui.captionSp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            }
                        }
                    }
                    if (rowPair.size == 1 && cols == 2) Spacer(Modifier.weight(1f))
                }
            }
        } else {
            Spacer(Modifier.height(6.dp))
            for (i in 0 until checks.length()) {
                val chk = checks.optJSONObject(i) ?: continue
                val step = chk.optInt("step", i + 1)
                val status = chk.optString("status", "OK")
                val cmd = chk.optString("command", "")
                val headline = chk.optString("headline", "")
                val insight = chk.optString("insight", "")
                val scopeNote = chk.optString("scope_note", "").takeIf { it.isNotBlank() && it != "null" }
                val isOpen = expandedStep == step
                val badgeCol = when (status) {
                    "CRIT" -> Color(0xFFF55C7A)
                    "WARN" -> Color(0xFFFCBE48)
                    "LIMITED" -> theme.textSecondary
                    else -> Color(0xFF47D6A3)
                }
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 3.dp)
                        .clip(RoundedCornerShape(12.dp))
                        .background(Color.White.copy(alpha = if (isOpen) 0.09f else 0.04f))
                        .clickable { expandedStep = if (isOpen) -1 else step }
                        .padding(horizontal = 12.dp, vertical = if (ui.isTablet) 10.dp else 7.dp),
                    verticalArrangement = Arrangement.spacedBy(5.dp)
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(6.dp))
                                .background(badgeCol.copy(alpha = 0.2f))
                                .padding(horizontal = 8.dp, vertical = 3.dp)
                        ) {
                            Text(status, color = badgeCol, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace, maxLines = 1, softWrap = false)
                        }
                        Column(Modifier.weight(1f)) {
                            Text("$step. $cmd", color = theme.textPrimary, fontSize = ui.bodySp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace, maxLines = 1)
                            Text(headline, color = theme.textSecondary, fontSize = ui.captionSp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                        Text(if (isOpen) "▲" else "▼", color = theme.textSecondary, fontSize = ui.captionSp)
                    }
                    if (isOpen) {
                        val mets = chk.optJSONArray("metrics")
                        if (mets != null) {
                            for (mi in 0 until mets.length()) {
                                val mo = mets.optJSONObject(mi) ?: continue
                                InfoRow(mo.optString("key"), mo.optString("value"), theme)
                            }
                        }
                        if (insight.isNotBlank()) {
                            Text(insight, color = theme.accent, fontSize = ui.bodySp)
                        }
                        if (scopeNote != null) {
                            Text("Scope: $scopeNote", color = theme.textSecondary, fontSize = ui.captionSp)
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun AndroidDiskSpeedTestSection(theme: GlassTheme) {
    val ui = rememberUiTokens()
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    val volumes = remember { AndroidPowerTelemetry.listWritableBenchVolumes(ctx) }
    var volIdx by remember { mutableIntStateOf(0) }
    var mode by remember { mutableStateOf("sequential") }
    var sizeMb by remember { mutableIntStateOf(128) }
    var directIo by remember { mutableStateOf(true) }
    var running by remember { mutableStateOf(false) }
    var progress by remember { mutableStateOf<JSONObject?>(null) }
    var result by remember { mutableStateOf<JSONObject?>(null) }

    val writeCol = Color(0xFFFCBE48)
    val readCol = Color(0xFF47D6A3)
    val liveWrite = if (running) (progress?.optDouble("current_write_mb_s", 0.0) ?: 0.0) else (result?.optDouble("write_mb_s", 0.0) ?: 0.0)
    val liveRead = if (running) (progress?.optDouble("current_read_mb_s", 0.0) ?: 0.0) else (result?.optDouble("read_mb_s", 0.0) ?: 0.0)
    val maxGauge = if (mode == "random") 400.0 else 3000.0

    BentoRow(
        leftWeight = 0.95f,
        rightWeight = 1.05f,
        left = {
            GlassCardBox(
                "DISK SPEED TEST · STORAGE BENCHMARK",
                if (running) "${progress?.optDouble("pct", 0.0)?.toInt() ?: 0}% ${progress?.optString("phase", "")}" else (result?.optString("grade")?.let { "Grade $it" } ?: "Ready"),
                theme
            ) {
                Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    volumes.forEachIndexed { idx, (lbl, _) ->
                        val active = volIdx == idx
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(99.dp))
                                .background(if (active) theme.accent else Color.White.copy(alpha = 0.08f))
                                .clickable { volIdx = idx }
                                .padding(horizontal = ui.pillPadH, vertical = ui.pillPadV)
                        ) {
                            Text(lbl, color = if (active) Color.White else theme.textPrimary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                        }
                    }
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf("sequential" to "Seq 1MB", "random" to "Rand 4K", "mixed" to "Mixed 70/30").forEach { (mk, ml) ->
                        val active = mode == mk
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(99.dp))
                                .background(if (active) theme.accent else Color.White.copy(alpha = 0.08f))
                                .clickable { mode = mk }
                                .padding(vertical = ui.pillPadV),
                            contentAlignment = Alignment.Center
                        ) {
                            Text(ml, color = if (active) Color.White else theme.textPrimary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                        }
                    }
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf(64, 128, 256, 512).forEach { sz ->
                        val active = sizeMb == sz
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(99.dp))
                                .background(if (active) theme.accent.copy(alpha = 0.85f) else Color.White.copy(alpha = 0.07f))
                                .clickable { sizeMb = sz }
                                .padding(vertical = ui.pillPadV),
                            contentAlignment = Alignment.Center
                        ) {
                            Text("${sz}M", color = if (active) Color.White else theme.textPrimary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                        }
                    }
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(99.dp))
                            .background(if (directIo) readCol.copy(alpha = 0.25f) else Color.White.copy(alpha = 0.08f))
                            .clickable { directIo = !directIo }
                            .padding(horizontal = 12.dp, vertical = ui.pillPadV)
                    ) {
                        Text(if (directIo) "Sync ✓" else "Cached", color = if (directIo) readCol else theme.textSecondary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                    }
                }
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(99.dp))
                        .background(if (running) Color(0xFFF55C7A) else readCol)
                        .clickable {
                            if (running) {
                                OStatBridge.safeDiskBenchCancel()
                            } else {
                                running = true
                                val targetPath = volumes.getOrNull(volIdx)?.second ?: ctx.cacheDir.absolutePath
                                val blk = when (mode) { "random" -> 4; "mixed" -> 64; else -> 1024 }
                                val pollJob = scope.launch {
                                    while (running) {
                                        delay(120)
                                        val pStr = withContext(Dispatchers.IO) { OStatBridge.safeDiskBenchProgressJson() }
                                        if (pStr != null) progress = runCatching { JSONObject(pStr) }.getOrNull()
                                    }
                                }
                                scope.launch {
                                    val raw = withContext(Dispatchers.IO) {
                                        OStatBridge.safeDiskBenchJson(targetPath, mode, sizeMb, blk, directIo)
                                    }
                                    pollJob.cancel()
                                    if (raw != null) result = runCatching { JSONObject(raw) }.getOrNull()
                                    running = false
                                }
                            }
                        }
                        .padding(vertical = if (ui.isTablet) 14.dp else 10.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        if (running) "■ Stop Speed Test (${progress?.optDouble("pct", 0.0)?.toInt() ?: 0}%)" else "▶ Start Disk Speed Test",
                        color = Color.White,
                        fontSize = if (ui.isTablet) 15.sp else 13.sp,
                        fontWeight = FontWeight.Bold
                    )
                }
            }
            val fmts = result?.optJSONArray("formats")
            if (fmts != null && fmts.length() > 0) {
                GlassCardBox("WILL IT WORK? · PRO VIDEO MATRIX", "W · R", theme) {
                    for (i in 0 until fmts.length()) {
                        val f = fmts.optJSONObject(i) ?: continue
                        val wOk = f.optBoolean("write_ok", false)
                        val rOk = f.optBoolean("read_ok", false)
                        Row(Modifier.fillMaxWidth().padding(vertical = 3.dp), verticalAlignment = Alignment.CenterVertically) {
                            Text(f.optString("label"), color = theme.textPrimary, fontSize = ui.bodySp, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text(if (wOk) "✓ W" else "✕ W", color = if (wOk) readCol else Color(0xFFF55C7A), fontSize = ui.captionSp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                            Spacer(Modifier.width(14.dp))
                            Text(if (rOk) "✓ R" else "✕ R", color = if (rOk) readCol else Color(0xFFF55C7A), fontSize = ui.captionSp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                        }
                    }
                }
            }
        },
        right = {
            GlassCardBox("WRITE & READ SPEEDOMETERS", result?.optString("grade")?.let { "Grade $it" } ?: "MB/s", theme) {
                Row(Modifier.fillMaxWidth().padding(vertical = if (ui.isTablet) 10.dp else 4.dp), horizontalArrangement = Arrangement.SpaceEvenly) {
                    RingGaugeBox((liveWrite / maxGauge).coerceIn(0.03, 1.0), "WRITE MB/s", "%.0f".format(liveWrite), writeCol, theme, ui.ringSpeed)
                    RingGaugeBox((liveRead / maxGauge).coerceIn(0.03, 1.0), "READ MB/s", "%.0f".format(liveRead), readCol, theme, ui.ringSpeed)
                }
                val res = result
                if (res != null) {
                    InfoRow("Write / Read IOPS", "${"%.0f".format(res.optDouble("write_iops", 0.0))} · ${"%.0f".format(res.optDouble("read_iops", 0.0))}", theme)
                    InfoRow("Latency (avg / p95)", "${"%.2f".format(res.optDouble("read_latency_ms", 0.0))} ms · ${"%.2f".format(res.optDouble("p95_latency_ms", 0.0))} ms", theme)
                    val err = res.optString("error", "").takeIf { it.isNotBlank() && it != "null" }
                    if (err != null) Text(err, color = Color(0xFFF55C7A), fontSize = ui.captionSp)
                } else {
                    InfoRow("Block Size", "${when (mode) { "random" -> 4; "mixed" -> 64; else -> 1024 }} KB ($mode)", theme)
                    InfoRow("Payload", "$sizeMb MB · ${if (directIo) "fsync / Direct" else "OS Page Cache"}", theme)
                }
            }
        }
    )
}

@Composable
fun AndroidUnifiedSpeedStudio(
    speedJson: JSONObject?,
    isRunningInternet: Boolean,
    onRunInternet: () -> Unit,
    gatewayIp: String?,
    lanHostIps: List<Pair<String, String>>,
    theme: GlassTheme,
) {
    val scope = rememberCoroutineScope()
    var testMode by remember { mutableIntStateOf(0) } // 0 = Internet, 1 = LAN / iPerf3
    var host by remember { mutableStateOf(gatewayIp ?: "127.0.0.1") }
    var port by remember { mutableStateOf("5201") }
    var iperfMode by remember { mutableStateOf("both") } // both | download | upload
    var parallel by remember { mutableIntStateOf(2) }
    var isRunningIperf by remember { mutableStateOf(false) }
    var iperfProg by remember { mutableStateOf<JSONObject?>(null) }
    var iperfRes by remember { mutableStateOf<JSONObject?>(null) }
    var internetProg by remember { mutableStateOf<JSONObject?>(null) }
    var serverOn by remember { mutableStateOf(false) }

    LaunchedEffect(isRunningInternet) {
        if (!isRunningInternet) {
            internetProg = null
            return@LaunchedEffect
        }
        while (isRunningInternet) {
            delay(200)
            val pStr = withContext(Dispatchers.IO) { OStatBridge.safeNetAnalyzerJson("speed_progress") }
            if (pStr != null) internetProg = runCatching { JSONObject(pStr) }.getOrNull()
        }
    }

    val isLan = testMode == 1
    val isRunning = if (isLan) isRunningIperf else isRunningInternet
    val dlCol = Color(0xFF42DB8F)
    val ulCol = Color(0xFFF56680)

    fun jsonDoubleList(obj: JSONObject?, key: String): List<Double> {
        val arr = obj?.optJSONArray(key) ?: return emptyList()
        return buildList { for (i in 0 until arr.length()) add(arr.optDouble(i, 0.0)) }
    }

    val activeDlMbps: Double? = if (isLan) {
        val src = if (isRunningIperf) iperfProg else iperfRes
        if (src != null && !src.isNull("download_mbps")) src.optDouble("download_mbps") else null
    } else if (isRunningInternet) {
        internetProg?.optDouble("current_down_mbps", 0.0)?.takeIf { it > 0.0 }
    } else {
        if (speedJson != null && !speedJson.isNull("download_mbps")) speedJson.optDouble("download_mbps") else null
    }
    val activeUlMbps: Double? = if (isLan) {
        val src = if (isRunningIperf) iperfProg else iperfRes
        if (src != null && !src.isNull("upload_mbps")) src.optDouble("upload_mbps") else null
    } else if (isRunningInternet) {
        internetProg?.optDouble("current_up_mbps", 0.0)?.takeIf { it > 0.0 }
    } else {
        if (speedJson != null && !speedJson.isNull("upload_mbps")) speedJson.optDouble("upload_mbps") else null
    }
    val activeDlSamples = if (isLan) {
        jsonDoubleList(if (isRunningIperf) iperfProg else iperfRes, "download_samples_mbps")
    } else {
        jsonDoubleList(if (isRunningInternet) internetProg else speedJson, "download_samples_mbps")
    }
    val activeUlSamples = if (isLan) {
        jsonDoubleList(if (isRunningIperf) iperfProg else iperfRes, "upload_samples_mbps")
    } else {
        jsonDoubleList(if (isRunningInternet) internetProg else speedJson, "upload_samples_mbps")
    }
    val activeLatency: Double? = if (isLan) {
        val src = if (isRunningIperf) iperfProg else iperfRes
        if (src != null && !src.isNull("latency_ms")) src.optDouble("latency_ms") else null
    } else {
        val src = if (isRunningInternet) internetProg else speedJson
        if (src != null && !src.isNull("latency_ms")) src.optDouble("latency_ms") else null
    }
    val activeGrade = if (isLan) {
        iperfRes?.optString("grade")?.takeIf { it.isNotBlank() && it != "—" } ?: if (isRunningIperf) "LIVE" else "—"
    } else if (isRunningInternet) {
        "LIVE"
    } else {
        val d = activeDlMbps ?: 0.0
        when { d >= 500 -> "S+"; d >= 200 -> "A+"; d >= 80 -> "A"; d >= 25 -> "B"; d > 0 -> "C"; else -> "—" }
    }
    val activeError = if (isLan) {
        iperfRes?.optString("error", "")?.takeIf { it.isNotBlank() && it != "null" }
    } else {
        speedJson?.optString("error", "")?.takeIf { it.isNotBlank() && it != "null" }
    }
    val ui = rememberUiTokens()
    val gaugeScale = max(if (isLan) 1000.0 else 500.0, max(activeDlMbps ?: 0.0, activeUlMbps ?: 0.0) * 1.15)

    BentoRow(
        leftWeight = 1f,
        rightWeight = 1f,
        left = {
            // 1. Unified Mode Switcher & Test Controls
            GlassCardBox(
                if (isLan) "SPEED TEST · LAN / IPERF3" else "SPEED TEST · INTERNET",
                if (isRunning) (if (isLan) "${iperfProg?.optDouble("pct", 0.0)?.toInt() ?: 0}% ${iperfProg?.optString("phase", "")}" else "${internetProg?.optDouble("pct", 0.0)?.toInt() ?: 0}% ${internetProg?.optString("phase", "testing")}")
                else (if (isLan) "$host:$port" else (speedJson?.optString("server")?.takeIf { it.isNotBlank() } ?: "Cloudflare 4x TCP · 8s")),
                theme
            ) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf(0 to "🌐 Internet", 1 to "⚡ LAN / iPerf3").forEach { (idx, lbl) ->
                        val active = testMode == idx
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(99.dp))
                                .background(if (active) theme.accent else Color.White.copy(alpha = if (theme.isLight) 0.35f else 0.08f))
                                .clickable {
                                    testMode = idx
                                    if (idx == 1 && host == "127.0.0.1" && !gatewayIp.isNullOrBlank()) host = gatewayIp
                                }
                                .padding(vertical = ui.pillPadV),
                            contentAlignment = Alignment.Center
                        ) {
                            Text(lbl, color = if (active) Color.White else theme.textPrimary, fontSize = ui.buttonSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                        }
                    }
                }

                if (isLan) {
                    Spacer(Modifier.height(4.dp))
                    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(99.dp))
                                .background(if (host == "127.0.0.1") theme.accent.copy(alpha = 0.28f) else Color.White.copy(alpha = 0.08f))
                                .clickable {
                                    host = "127.0.0.1"
                                    if (!serverOn) {
                                        scope.launch {
                                            val r = withContext(Dispatchers.IO) { OStatBridge.safeNetAnalyzerJson("iperf3_server_start", port.ifEmpty { "5201" }) }
                                            serverOn = r?.let { runCatching { JSONObject(it).optBoolean("running", true) }.getOrDefault(true) } ?: true
                                        }
                                    }
                                }
                                .padding(horizontal = 11.dp, vertical = 6.dp)
                        ) { Text("Self-Test (Local)", color = theme.textPrimary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                        if (!gatewayIp.isNullOrBlank()) {
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(99.dp))
                                    .background(if (host == gatewayIp) theme.accent.copy(alpha = 0.28f) else Color.White.copy(alpha = 0.08f))
                                    .clickable { host = gatewayIp }
                                    .padding(horizontal = 11.dp, vertical = 6.dp)
                            ) { Text("GW $gatewayIp", color = theme.textPrimary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace, maxLines = 1, softWrap = false) }
                        }
                        lanHostIps.forEach { (nm, ip) ->
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(99.dp))
                                    .background(if (host == ip) theme.accent.copy(alpha = 0.28f) else Color.White.copy(alpha = 0.08f))
                                    .clickable { host = ip }
                                    .padding(horizontal = 11.dp, vertical = 6.dp)
                            ) { Text(nm.take(16), color = theme.textPrimary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                        }
                    }
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        OutlinedTextField(
                            value = host,
                            onValueChange = { host = it },
                            singleLine = true,
                            placeholder = { Text("Host / LAN IP", fontSize = ui.captionSp) },
                            textStyle = LocalTextStyle.current.copy(color = theme.textPrimary, fontSize = ui.bodySp, fontFamily = FontFamily.Monospace),
                            modifier = Modifier.weight(1f)
                        )
                        OutlinedTextField(
                            value = port,
                            onValueChange = { port = it.filter { c -> c.isDigit() }.take(5) },
                            singleLine = true,
                            textStyle = LocalTextStyle.current.copy(color = theme.textPrimary, fontSize = ui.bodySp, fontFamily = FontFamily.Monospace),
                            modifier = Modifier.width(if (ui.isTablet) 84.dp else 68.dp)
                        )
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(99.dp))
                                .background(if (serverOn) dlCol.copy(alpha = 0.26f) else Color.White.copy(alpha = 0.10f))
                                .clickable {
                                    val stop = serverOn
                                    scope.launch {
                                        val raw = withContext(Dispatchers.IO) {
                                            OStatBridge.safeNetAnalyzerJson(if (stop) "iperf3_server_stop" else "iperf3_server_start", port.ifEmpty { "5201" })
                                        }
                                        serverOn = raw?.let { runCatching { JSONObject(it).optBoolean("running", !stop) }.getOrDefault(!stop) } ?: !stop
                                    }
                                }
                                .padding(horizontal = 12.dp, vertical = 12.dp)
                        ) { Text(if (serverOn) "● Srv" else "Host Srv", color = if (serverOn) dlCol else theme.textPrimary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                    }
                    if (serverOn) {
                        Text("Peer iPerf3 Server listening on :${port.ifEmpty { "5201" }} (compatible with iperf3 -c)", color = dlCol, fontSize = ui.captionSp, fontFamily = FontFamily.Monospace)
                    }
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        listOf("both" to "Both ↓↑", "download" to "-R Rev ↓", "upload" to "↑ Send").forEach { (mk, ml) ->
                            val active = iperfMode == mk
                            Box(
                                modifier = Modifier
                                    .weight(1f)
                                    .clip(RoundedCornerShape(99.dp))
                                    .background(if (active) theme.accent else Color.White.copy(alpha = 0.08f))
                                    .clickable { iperfMode = mk }
                                    .padding(vertical = ui.pillPadV),
                                contentAlignment = Alignment.Center
                            ) { Text(ml, color = if (active) Color.White else theme.textPrimary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false) }
                        }
                        listOf(1, 2, 4).forEach { p ->
                            val active = parallel == p
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(99.dp))
                                    .background(if (active) theme.accent.copy(alpha = 0.85f) else Color.White.copy(alpha = 0.08f))
                                    .clickable { parallel = p }
                                    .padding(horizontal = 11.dp, vertical = ui.pillPadV)
                            ) { Text("${p}P", color = if (active) Color.White else theme.textPrimary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace) }
                        }
                    }
                }

                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(99.dp))
                        .background(if (isRunning) ulCol else dlCol)
                        .clickable {
                            if (isLan) {
                                if (isRunningIperf) {
                                    scope.launch(Dispatchers.IO) { OStatBridge.safeNetAnalyzerJson("iperf3_cancel") }
                                } else {
                                    isRunningIperf = true
                                    iperfProg = null
                                    val pollJob = scope.launch {
                                        while (isRunningIperf) {
                                            delay(180)
                                            val pStr = withContext(Dispatchers.IO) { OStatBridge.safeNetAnalyzerJson("iperf3_progress") }
                                            if (pStr != null) iperfProg = runCatching { JSONObject(pStr) }.getOrNull()
                                        }
                                    }
                                    scope.launch {
                                        val raw = withContext(Dispatchers.IO) {
                                            OStatBridge.safeNetAnalyzerJson("iperf3", host.trim().ifEmpty { "127.0.0.1" }, "4|$parallel|$iperfMode", port.ifEmpty { "5201" })
                                        }
                                        pollJob.cancel()
                                        if (raw != null) iperfRes = runCatching { JSONObject(raw) }.getOrNull()
                                        isRunningIperf = false
                                    }
                                }
                            } else {
                                if (isRunningInternet) {
                                    scope.launch(Dispatchers.IO) { OStatBridge.safeNetAnalyzerJson("speed_cancel") }
                                } else {
                                    onRunInternet()
                                }
                            }
                        }
                        .padding(vertical = if (ui.isTablet) 14.dp else 10.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        if (isRunning) (if (isLan) "■ Stop iPerf3 (${iperfProg?.optDouble("pct", 0.0)?.toInt() ?: 0}% · ${iperfProg?.optString("phase", "")})" else "■ Stop Speed Test (${internetProg?.optDouble("pct", 0.0)?.toInt() ?: 0}% · ${internetProg?.optString("phase", "starting")})")
                        else (if (isLan) "⚡ Start iPerf3 Speed Test" else "▶ Start Internet Speed Test"),
                        color = Color.White,
                        fontSize = if (ui.isTablet) 15.sp else 13.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        softWrap = false
                    )
                }
                if (activeError != null) {
                    Text(activeError, color = Color(0xFFFAAD42), fontSize = ui.captionSp)
                }
            }

            // 2. Unified Live Dual Speedometer Ring Gauges
            GlassCardBox(
                if (isLan) "LAN / IPERF3 SPEEDOMETERS" else "INTERNET SPEEDOMETERS",
                "Grade $activeGrade",
                theme
            ) {
                Row(Modifier.fillMaxWidth().padding(vertical = if (ui.isTablet) 8.dp else 2.dp), horizontalArrangement = Arrangement.SpaceEvenly) {
                    RingGaugeBox(
                        ((activeDlMbps ?: 0.0) / gaugeScale).coerceIn(0.03, 1.0),
                        "↓ DOWN Mbps",
                        activeDlMbps?.let { if (it >= 100) "%.0f".format(it) else "%.1f".format(it) } ?: "—",
                        dlCol,
                        theme,
                        ui.ringSpeed
                    )
                    RingGaugeBox(
                        ((activeUlMbps ?: 0.0) / gaugeScale).coerceIn(0.03, 1.0),
                        "↑ UP Mbps",
                        activeUlMbps?.let { if (it >= 100) "%.0f".format(it) else "%.1f".format(it) } ?: "—",
                        ulCol,
                        theme,
                        ui.ringSpeed
                    )
                }
                InfoRow("Latency", activeLatency?.let { "%.1f ms".format(it) } ?: "—", theme)
                if (isLan) {
                    val xb = (if (isRunningIperf) iperfProg else iperfRes)?.optLong("bytes_transferred", 0L) ?: 0L
                    InfoRow("Streams · Data", "${parallel}P · ${fmtBytesPublic(xb)}", theme)
                } else {
                    val jit = if (speedJson != null && !speedJson.isNull("jitter_ms")) "%.1f ms".format(speedJson.optDouble("jitter_ms")) else "—"
                    InfoRow("Jitter · Grade", "$jit · $activeGrade", theme)
                }
            }
        },
        right = {
            // 3. Unified Live Updating Gradient Area Throughput Charts
            SpeedThroughputChartCard(
                title = if (isLan) "IPERF3 DOWNLOAD THROUGHPUT" else "INTERNET DOWNLOAD THROUGHPUT",
                mbps = activeDlMbps,
                samples = activeDlSamples,
                tint = dlCol,
                theme = theme,
            )
            SpeedThroughputChartCard(
                title = if (isLan) "IPERF3 UPLOAD THROUGHPUT" else "INTERNET UPLOAD THROUGHPUT",
                mbps = activeUlMbps,
                samples = activeUlSamples,
                tint = ulCol,
                theme = theme,
            )
        }
    )
}

@Composable
fun SpeedThroughputChartCard(
    title: String,
    mbps: Double?,
    samples: List<Double>,
    tint: Color,
    theme: GlassTheme,
) {
    val ui = rememberUiTokens()
    val peak = samples.maxOrNull() ?: 0.0
    GlassCardBox(
        title,
        mbps?.let { "%.1f Mbps".format(it) } ?: "Idle",
        theme
    ) {
        val mx = max(10.0, peak * 1.18)
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(if (ui.isTablet) 148.dp else 92.dp)
                .clip(RoundedCornerShape(12.dp))
                .background(Color.Black.copy(alpha = if (theme.isLight) 0.05f else 0.25f)),
            contentAlignment = Alignment.Center
        ) {
            if (samples.size >= 2) {
                Canvas(Modifier.fillMaxSize().padding(horizontal = 6.dp, vertical = 8.dp)) {
                    val w = size.width
                    val h = size.height
                    for (g in 1..3) {
                        val gy = h * g / 4f
                        drawLine(Color.White.copy(alpha = 0.08f), Offset(0f, gy), Offset(w, gy), strokeWidth = 1f)
                    }
                    val stepX = w / (samples.size - 1).toFloat()
                    val area = Path()
                    val stroke = Path()
                    samples.forEachIndexed { idx, v ->
                        val x = idx * stepX
                        val y = h * (1f - (v / mx).coerceIn(0.0, 1.0).toFloat())
                        if (idx == 0) {
                            area.moveTo(0f, h)
                            area.lineTo(x, y)
                            stroke.moveTo(x, y)
                        } else {
                            area.lineTo(x, y)
                            stroke.lineTo(x, y)
                        }
                    }
                    area.lineTo(w, h)
                    area.close()
                    drawPath(area, Brush.verticalGradient(listOf(tint.copy(alpha = 0.36f), tint.copy(alpha = 0.02f))))
                    drawPath(stroke, tint, style = Stroke(width = 2.6.dp.toPx()))
                    val ly = h * (1f - (samples.last() / mx).coerceIn(0.0, 1.0).toFloat())
                    drawCircle(tint, radius = 4.5.dp.toPx(), center = Offset(w, ly))
                }
            } else {
                Text("Start test to plot live throughput samples", color = theme.textSecondary, fontSize = ui.bodySp)
            }
        }
        Row(Modifier.fillMaxWidth().padding(top = 4.dp), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(
                mbps?.let { "Avg %.1f Mbps".format(it) } ?: "0 Mbps",
                color = tint,
                fontSize = ui.captionSp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace
            )
            Text(
                if (peak > 0) "Peak %.1f Mbps · %s".format(peak, fmtNetRate((mbps ?: 0.0) * 125_000.0)) else "0 B/s",
                color = theme.textSecondary,
                fontSize = ui.captionSp,
                fontFamily = FontFamily.Monospace
            )
        }
    }
}

fun fmtBytesPublic(b: Long): String {
    val d = b.toDouble()
    return when {
        d >= 1e12 -> "%.2f TB".format(d / 1e12)
        d >= 1e9 -> "%.2f GB".format(d / 1e9)
        d >= 1e6 -> "%.1f MB".format(d / 1e6)
        d >= 1e3 -> "%.0f KB".format(d / 1e3)
        else -> "$b B"
    }
}

private fun fmtCpuTimeSec(secs: Double): String {
    val s = max(0, secs.toInt())
    return when {
        s >= 3600 -> "${s / 3600}h${"%02d".format((s % 3600) / 60)}m"
        s >= 60 -> "${s / 60}m${"%02d".format(s % 60)}s"
        else -> "${"%.1f".format(max(0.0, secs))}s"
    }
}

@Composable
fun ActivityMonitorGlassCard(t: MobileTelemetry, theme: GlassTheme) {
    val ui = rememberUiTokens()
    val ctx = LocalContext.current
    var sortIdx by remember { mutableIntStateOf(0) } // 0 = CPU/Act, 1 = Size, 2 = Threads/State, 3 = Time
    val isUsageMode = t.processMode == "usage"
    val isRootMode = t.processMode == "root"
    val sorted = remember(t.processes, sortIdx) {
        when (sortIdx) {
            1 -> t.processes.sortedByDescending { it.memoryBytes }
            2 -> t.processes.sortedByDescending { it.threads }
            3 -> t.processes.sortedByDescending { it.cpuTimeSecs }
            else -> t.processes.sortedByDescending { it.cpuPct }
        }
    }
    val trailingBadge = when (t.processMode) {
        "root" -> "${t.totalProcesses} PIDs · Root"
        "shizuku" -> "${t.totalProcesses} PIDs · Shizuku"
        "usage" -> "${t.totalProcesses} apps · Usage"
        else -> "${t.totalProcesses} procs · ${t.totalThreads} thr"
    }
    var cpuEscMsg by remember { mutableStateOf<String?>(null) }
    GlassCardBox(
        "ACTIVITY MONITOR",
        trailingBadge,
        theme
    ) {
        if (BuildConfig.IS_POWER_EDITION && t.processMode != "root" && t.processMode != "shizuku") {
            Row(
                Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                if (t.processMode == "sandbox") {
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(99.dp))
                            .background(Color(0xFFFAAD42).copy(alpha = 0.20f))
                            .clickable { AndroidPowerTelemetry.openUsageAccessSettings(ctx) }
                            .padding(horizontal = 10.dp, vertical = 6.dp)
                    ) {
                        Text("Unlock Usage Access →", color = Color(0xFFFAAD42), fontSize = 10.5.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                    }
                }
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(99.dp))
                        .background(theme.accent.copy(alpha = 0.18f))
                        .clickable {
                            val (_, msg) = PowerPrivilegeBridge.requestEscalation(ctx)
                            cpuEscMsg = msg
                        }
                        .padding(horizontal = 10.dp, vertical = 6.dp)
                ) {
                    Text(
                        if (PowerPrivilegeBridge.isShizukuRunning()) "⚡ Authorize Shizuku" else "⚡ Escalate (Root / Shizuku)",
                        color = theme.accent,
                        fontSize = 10.5.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        softWrap = false
                    )
                }
            }
            cpuEscMsg?.let { msg ->
                Text(msg, color = Color(0xFFFAAD42), fontSize = 10.sp)
            }
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            val labels = if (isUsageMode) {
                listOf(0 to "Activity", 1 to "Size", 2 to "State", 3 to "FG Time")
            } else {
                listOf(0 to "CPU %", 1 to "Size", 2 to "Threads", 3 to "Time")
            }
            labels.forEach { (idx, lbl) ->
                val active = sortIdx == idx
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(99.dp))
                        .background(if (active) theme.accent else Color.White.copy(alpha = 0.08f))
                        .clickable { sortIdx = idx }
                        .padding(vertical = ui.pillPadV),
                    contentAlignment = Alignment.Center
                ) {
                    Text(lbl, color = if (active) Color.White else theme.textSecondary, fontSize = ui.buttonSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                }
            }
        }
        if (sorted.isEmpty()) {
            Text(
                "Process table reflects processes visible to the app sandbox.",
                color = theme.textSecondary,
                fontSize = ui.bodySp
            )
        } else {
            val colCpuW = if (ui.isTablet) 76.dp else 46.dp
            val colSizeW = if (ui.isTablet) 96.dp else 66.dp
            val colTimeW = if (ui.isTablet) 76.dp else 48.dp
            Row(Modifier.fillMaxWidth().padding(vertical = 3.dp)) {
                Text(
                    if (isUsageMode) "APP (UID · STATE)" else "PROCESS (PID · THR)",
                    color = theme.textSecondary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, modifier = Modifier.weight(1f)
                )
                Text(
                    if (isUsageMode) "ACT%" else "CPU%",
                    color = theme.textSecondary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace, modifier = Modifier.width(colCpuW)
                )
                Text("SIZE", color = theme.textSecondary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace, modifier = Modifier.width(colSizeW))
                Text(
                    if (isUsageMode) "FG" else "TIME",
                    color = theme.textSecondary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace, modifier = Modifier.width(colTimeW)
                )
            }
            sorted.take(20).forEach { p ->
                Row(
                    modifier = Modifier.fillMaxWidth().padding(vertical = if (ui.isTablet) 5.dp else 2.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column(Modifier.weight(1f)) {
                        Text(p.name, color = theme.textPrimary, fontSize = ui.bodySp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        val sub = if (isUsageMode && !p.name.contains("(Live)")) {
                            "UID ${p.pid} · ${p.state}"
                        } else {
                            "PID ${p.pid} · ${p.threads}t · ${p.state}"
                        }
                        Text(sub, color = theme.textSecondary, fontSize = ui.captionSp, fontFamily = FontFamily.Monospace, maxLines = 1)
                    }
                    Text("${"%.1f".format(p.cpuPct)}%", color = if (p.cpuPct >= 20.0) Color(0xFFFAAD42) else theme.accent, fontSize = ui.valueSp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace, maxLines = 1, softWrap = false, modifier = Modifier.width(colCpuW))
                    Text(if (p.memoryBytes > 0L) fmtBytesPublic(p.memoryBytes) else "—", color = theme.textPrimary, fontSize = ui.valueSp, fontFamily = FontFamily.Monospace, maxLines = 1, softWrap = false, modifier = Modifier.width(colSizeW))
                    Text(fmtCpuTimeSec(p.cpuTimeSecs), color = theme.textSecondary, fontSize = ui.valueSp, fontFamily = FontFamily.Monospace, maxLines = 1, softWrap = false, modifier = Modifier.width(colTimeW))
                }
            }
        }
        if (isRootMode || t.processMode == "shizuku") {
            Text(
                if (isRootMode) "Elevated Root mode: kernel-wide /proc process table active."
                else "Elevated Shizuku mode: ADB shell all-PID process table active.",
                color = Color(0xFF47DB8F),
                fontSize = 9.5.sp
            )
        }
    }
}

@Composable
fun PowerPrivilegesCard(theme: GlassTheme) {
    val ctx = LocalContext.current
    val gen by PowerPrivilegeBridge.privilegeGen
    var refreshTick by remember { mutableIntStateOf(0) }
    val backend = remember(gen, refreshTick) { PowerPrivilegeBridge.activeBackend() }
    val shizukuRunning = remember(gen, refreshTick) { PowerPrivilegeBridge.isShizukuRunning() }
    val usageGranted = remember(gen, refreshTick) { AndroidPowerTelemetry.hasUsageAccess(ctx) }
    val allFilesGranted = remember(gen, refreshTick) { AndroidPowerTelemetry.hasAllFilesAccess() }
    var statusMsg by remember { mutableStateOf<String?>(null) }

    @Composable
    fun PrivRow(title: String, subtitle: String, granted: Boolean, actionLabel: String, onAction: () -> Unit) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Column(Modifier.weight(1f)) {
                Text(title, color = theme.textPrimary, fontSize = 12.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(subtitle, color = theme.textSecondary, fontSize = 9.5.sp, maxLines = 2)
            }
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(99.dp))
                    .background(if (granted) Color(0xFF38C77A).copy(alpha = 0.20f) else theme.accent.copy(alpha = 0.22f))
                    .clickable {
                        onAction()
                        refreshTick++
                    }
                    .padding(horizontal = 10.dp, vertical = 5.dp)
            ) {
                Text(
                    if (granted) "Active ✓" else actionLabel,
                    color = if (granted) Color(0xFF47DB8F) else theme.accent,
                    fontSize = 10.5.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    softWrap = false
                )
            }
        }
    }

    GlassCardBox("POWER PRIVILEGES", backend.label, theme) {
        PrivRow(
            title = "Shizuku / Root (ADB Shell)",
            subtitle = "Unlocks all-PID processes, /proc/net open ports & lsof file locks without root.",
            granted = backend != EscalationBackend.NONE,
            actionLabel = if (shizukuRunning) "Authorize →" else "Setup →"
        ) {
            val (_, msg) = PowerPrivilegeBridge.requestEscalation(ctx)
            statusMsg = msg
            if (!shizukuRunning && !PowerPrivilegeBridge.isRootPresent()) {
                PowerPrivilegeBridge.openShizukuPage(ctx)
            }
        }
        PrivRow(
            title = "Usage Access",
            subtitle = "Lists all active/recent apps & real per-app storage sizes.",
            granted = usageGranted,
            actionLabel = "Enable →"
        ) {
            AndroidPowerTelemetry.openUsageAccessSettings(ctx)
        }
        PrivRow(
            title = "All Files Access (/sdcard)",
            subtitle = "Unlocks full internal storage treemap & shared-storage lock scan.",
            granted = allFilesGranted,
            actionLabel = "Enable →"
        ) {
            AndroidPowerTelemetry.openAllFilesSettings(ctx)
        }
        statusMsg?.let { Text(it, color = Color(0xFFFAAD42), fontSize = 10.sp) }
    }
}

@Composable
fun AndroidMemorySection(t: MobileTelemetry, theme: GlassTheme) {
    val ui = rememberUiTokens()
    val ctx = LocalContext.current
    val total = max(1L, t.memTotalBytes).toDouble()
    val avail = max(0L, t.memTotalBytes - t.memUsedBytes)
    val pressColor = when (t.memPressureLevel) {
        "Critical" -> Color(0xFFF55770)
        "Warning" -> Color(0xFFFAAD42)
        else -> Color(0xFF47D6A3)
    }
    var memEscMsg by remember { mutableStateOf<String?>(null) }

    BentoRow(
        leftWeight = 1.08f,
        rightWeight = 0.92f,
        left = {
            // 1. Overview Ring + Composition Bar + Live Memory History
            GlassCardBox("MEMORY & PRESSURE", "${t.memPct.toInt()}% · ${t.memPressureLevel}", theme) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(if (ui.isTablet) 20.dp else 16.dp)
                ) {
                    RingGaugeBox(
                        frac = t.memPct / 100.0,
                        label = "RAM",
                        value = "${t.memPct.toInt()}%",
                        tint = pressColor,
                        theme = theme,
                        sizeDp = if (ui.isTablet) 118 else 76
                    )
                    Column(verticalArrangement = Arrangement.spacedBy(4.dp), modifier = Modifier.weight(1f)) {
                        InfoRow("Used / Total", "${fmtBytesPublic(t.memUsedBytes)} / ${fmtBytesPublic(t.memTotalBytes)}", theme)
                        InfoRow("Available", fmtBytesPublic(avail), theme)
                        InfoRow("Pressure", "${"%.0f".format(t.memPressurePct)}% (${t.memPressureLevel})", theme)
                        if (t.memThresholdBytes > 0L) {
                            InfoRow("LMK Threshold", "${fmtBytesPublic(t.memThresholdBytes)} · ${if (t.memLowMemory) "Low" else "OK"}", theme)
                        }
                    }
                }

                // Segmented Memory Composition Bar
                val segs = listOf(
                    Triple("App", t.memAppBytes, theme.accent),
                    Triple("Kernel / Wired", t.memWiredBytes, theme.secondary),
                    Triple("Cache / Buf", t.memCachedBytes, Color(0xFF47D6A3)),
                    Triple("Compressed", t.memCompressedBytes, Color(0xFFFAAD42)),
                ).filter { it.second > 0L }
                val segSum = max(total, segs.sumOf { it.second }.toDouble())

                Canvas(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(if (ui.isTablet) 18.dp else 14.dp)
                        .clip(RoundedCornerShape(7.dp))
                        .background(Color.White.copy(alpha = if (theme.isLight) 0.35f else 0.10f))
                ) {
                    var x = 2f
                    val usable = max(10f, size.width - 4f)
                    segs.forEach { (_, bytes, col) ->
                        val bw = max(3f, (bytes / segSum).toFloat() * usable - 2f)
                        if (x + bw <= size.width - 2f) {
                            drawRoundRect(
                                color = col,
                                topLeft = Offset(x, 2f),
                                size = Size(bw, max(4f, size.height - 4f)),
                                cornerRadius = CornerRadius(4f, 4f)
                            )
                            x += bw + 2f
                        }
                    }
                }

                segs.chunked(2).forEach { pair ->
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                        pair.forEach { (lbl, bytes, col) ->
                            Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically) {
                                Box(Modifier.size(if (ui.isTablet) 10.dp else 8.dp).clip(CircleShape).background(col))
                                Spacer(Modifier.width(7.dp))
                                Text(lbl, color = theme.textPrimary, fontSize = ui.bodySp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                                Text(fmtBytesPublic(bytes), color = theme.textSecondary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                            }
                        }
                        if (pair.size == 1) Spacer(Modifier.weight(1f))
                    }
                }

                // Live 48-sample Memory History Stacked Graph
                Canvas(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(if (ui.isTablet) 128.dp else 74.dp)
                        .clip(RoundedCornerShape(12.dp))
                        .background(Color.Black.copy(alpha = if (theme.isLight) 0.06f else 0.28f))
                        .padding(8.dp)
                ) {
                    val bars = 48
                    val slot = size.width / bars
                    val bw = max(2f, slot - 2f)
                    val data = t.memSeries.takeLast(bars)
                    val offset = max(0, bars - data.size)
                    data.forEachIndexed { idx, (appP, wiredP) ->
                        val x = (offset + idx) * slot
                        val ah = ((appP.coerceIn(0.0, 100.0) / 100.0) * size.height).toFloat()
                        val wh = ((wiredP.coerceIn(0.0, 100.0 - appP) / 100.0) * size.height).toFloat()
                        if (ah > 1f) {
                            drawRoundRect(theme.accent, Offset(x, size.height - ah), Size(bw, ah), CornerRadius(3f, 3f))
                        }
                        if (wh > 1f) {
                            drawRoundRect(theme.secondary, Offset(x, size.height - ah - wh), Size(bw, wh), CornerRadius(3f, 3f))
                        }
                    }
                }
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Text("● App ${"%.0f".format(t.memAppBytes * 100.0 / total)}%", color = theme.accent, fontSize = ui.captionSp, fontWeight = FontWeight.SemiBold, fontFamily = FontFamily.Monospace, maxLines = 1, softWrap = false)
                    Spacer(Modifier.weight(1f))
                    Text("● Kernel ${"%.0f".format(t.memWiredBytes * 100.0 / total)}%", color = theme.secondary, fontSize = ui.captionSp, fontWeight = FontWeight.SemiBold, fontFamily = FontFamily.Monospace, maxLines = 1, softWrap = false)
                    Spacer(Modifier.weight(1f))
                    Text("● Cache ${"%.0f".format(t.memCachedBytes * 100.0 / total)}%", color = Color(0xFF47D6A3), fontSize = ui.captionSp, fontWeight = FontWeight.SemiBold, fontFamily = FontFamily.Monospace, maxLines = 1, softWrap = false)
                }
            }

            // 3. Swap / ZRAM & Paging Activity
            val swapPct = if (t.memSwapTotalBytes > 0L) (t.memSwapUsedBytes * 100.0 / t.memSwapTotalBytes).coerceIn(0.0, 100.0) else 0.0
            GlassCardBox(
                "SWAP / ZRAM & PAGING",
                if (t.memSwapTotalBytes > 0L) "${swapPct.toInt()}% used" else "No Swap",
                theme
            ) {
                if (t.memSwapTotalBytes > 0L) {
                    Canvas(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(if (ui.isTablet) 14.dp else 10.dp)
                            .clip(RoundedCornerShape(6.dp))
                            .background(Color.White.copy(alpha = if (theme.isLight) 0.35f else 0.10f))
                    ) {
                        val fillW = max(4f, (swapPct / 100.0).toFloat() * size.width)
                        drawRoundRect(
                            color = if (swapPct >= 80.0) Color(0xFFF55770) else Color(0xFFFAAD42),
                            topLeft = Offset.Zero,
                            size = Size(fillW, size.height),
                            cornerRadius = CornerRadius(6f, 6f)
                        )
                    }
                    InfoRow("Swap / ZRAM Used", fmtBytesPublic(t.memSwapUsedBytes), theme)
                    InfoRow("Swap Free", fmtBytesPublic(t.memSwapFreeBytes), theme)
                    InfoRow("Swap Capacity", fmtBytesPublic(t.memSwapTotalBytes), theme)
                }
                InfoRow("Pageins / sec", "${"%.1f".format(t.memPageinsPerSec)} KB/s", theme)
                InfoRow("Pageouts / sec", "${"%.1f".format(t.memPageoutsPerSec)} KB/s", theme)
                if (t.memPageinsTotal > 0L || t.memPageoutsTotal > 0L) {
                    InfoRow("Boot Paging (In / Out)", "${fmtBytesPublic(t.memPageinsTotal * 1024L)} / ${fmtBytesPublic(t.memPageoutsTotal * 1024L)}", theme)
                }
            }
        },
        right = {
            // 2. Detailed Kernel Breakdown (/proc/meminfo)
            GlassCardBox("MEMORY BREAKDOWN", "/proc/meminfo", theme) {
                InfoRow("App Memory (Anon)", fmtBytesPublic(t.memAppBytes), theme)
                InfoRow("Kernel / Wired (Slab)", fmtBytesPublic(t.memWiredBytes), theme)
                InfoRow("Page Cache & Buffers", fmtBytesPublic(t.memCachedBytes), theme)
                if (t.memCompressedBytes > 0L) {
                    InfoRow("Compressed (Zswap)", fmtBytesPublic(t.memCompressedBytes), theme)
                }
                InfoRow("Available RAM", fmtBytesPublic(avail), theme)
                InfoRow("Physical Capacity", fmtBytesPublic(t.memTotalBytes), theme)
            }

            // 4. Top Memory Consumers (Apps / Processes)
            val topMem = remember(t.processes) {
                t.processes.filter { it.memoryBytes > 0L }.sortedByDescending { it.memoryBytes }.take(14)
            }
            val maxMemRow = max(1L, topMem.firstOrNull()?.memoryBytes ?: 1L).toDouble()
            val isUsage = t.processMode == "usage"
            val modeLbl = when (t.processMode) {
                "root" -> "Root · RSS"
                "shizuku" -> "Shizuku · RSS"
                "usage" -> "Usage · Footprint"
                else -> "App Sandbox"
            }
            GlassCardBox("TOP MEMORY CONSUMERS", modeLbl, theme) {
                if (BuildConfig.IS_POWER_EDITION && t.processMode != "root" && t.processMode != "shizuku") {
                    Row(
                        Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        if (t.processMode == "sandbox") {
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(99.dp))
                                    .background(Color(0xFFFAAD42).copy(alpha = 0.20f))
                                    .clickable { AndroidPowerTelemetry.openUsageAccessSettings(ctx) }
                                    .padding(horizontal = 12.dp, vertical = 6.dp)
                            ) {
                                Text("Unlock Usage Access →", color = Color(0xFFFAAD42), fontSize = ui.captionSp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                            }
                        }
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(99.dp))
                                .background(theme.accent.copy(alpha = 0.18f))
                                .clickable {
                                    val (_, msg) = PowerPrivilegeBridge.requestEscalation(ctx)
                                    memEscMsg = msg
                                }
                                .padding(horizontal = 12.dp, vertical = 6.dp)
                        ) {
                            Text(
                                if (PowerPrivilegeBridge.isShizukuRunning()) "⚡ Authorize Shizuku" else "⚡ Escalate (Root / Shizuku)",
                                color = theme.accent,
                                fontSize = ui.captionSp,
                                fontWeight = FontWeight.Bold,
                                maxLines = 1,
                                softWrap = false
                            )
                        }
                    }
                    memEscMsg?.let { Text(it, color = Color(0xFFFAAD42), fontSize = ui.captionSp) }
                }
                if (topMem.isEmpty()) {
                    Text("Memory breakdown reflects processes visible to the current privilege tier.", color = theme.textSecondary, fontSize = ui.bodySp)
                } else {
                    topMem.forEach { p ->
                        val frac = (p.memoryBytes.toDouble() / maxMemRow).coerceIn(0.05, 1.0).toFloat()
                        Column(Modifier.fillMaxWidth().padding(vertical = if (ui.isTablet) 4.dp else 2.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                                Text(
                                    p.name,
                                    color = theme.textPrimary,
                                    fontSize = ui.bodySp,
                                    fontWeight = FontWeight.SemiBold,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f)
                                )
                                Text(
                                    if (isUsage && !p.name.contains("(Live)")) "UID ${p.pid} · " else "PID ${p.pid} · ",
                                    color = theme.textSecondary,
                                    fontSize = ui.captionSp,
                                    fontFamily = FontFamily.Monospace
                                )
                                Text(
                                    fmtBytesPublic(p.memoryBytes),
                                    color = theme.accent,
                                    fontSize = ui.valueSp,
                                    fontWeight = FontWeight.Bold,
                                    fontFamily = FontFamily.Monospace
                                )
                            }
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(if (ui.isTablet) 7.dp else 5.dp)
                                    .clip(RoundedCornerShape(4.dp))
                                    .background(Color.White.copy(alpha = if (theme.isLight) 0.25f else 0.08f))
                            ) {
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth(frac)
                                        .fillMaxHeight()
                                        .clip(RoundedCornerShape(4.dp))
                                        .background(Brush.horizontalGradient(listOf(theme.accent, theme.secondary)))
                                )
                            }
                        }
                    }
                }
            }
        }
    )
}

@Composable
fun SystemBenchmarkGlassCard(theme: GlassTheme) {
    val ui = rememberUiTokens()
    val scope = rememberCoroutineScope()
    var running by remember { mutableStateOf(false) }
    var progress by remember { mutableStateOf<JSONObject?>(null) }
    var result by remember { mutableStateOf<JSONObject?>(null) }

    val trailing = when {
        running -> "RUNNING"
        result != null -> "Grade ${result?.optString("grade", "-")}"
        else -> "CPU · MEM · GPU"
    }

    GlassCardBox("COMPUTE BENCHMARK", trailing, theme) {
        Column(verticalArrangement = Arrangement.spacedBy(if (ui.isTablet) 14.dp else 10.dp)) {
            Text(
                "On-demand Single-Core CPU, Multi-Core CPU, STREAM Memory Bandwidth/Latency, and FP32 Compute workloads.",
                color = theme.textSecondary,
                fontSize = ui.bodySp,
            )

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(if (running) Color(0xFFEB4D6B) else theme.accent)
                    .clickable {
                        if (running) {
                            OStatBridge.safeSysBenchCancel()
                        } else {
                            running = true
                            scope.launch {
                                val pollJob = launch {
                                    while (running) {
                                        val pStr = withContext(Dispatchers.IO) { OStatBridge.safeSysBenchProgressJson() }
                                        if (!pStr.isNullOrBlank()) {
                                            runCatching { JSONObject(pStr) }.getOrNull()?.let { progress = it }
                                        }
                                        delay(140)
                                    }
                                }
                                val raw = withContext(Dispatchers.IO) { OStatBridge.safeSysBenchJson() }
                                running = false
                                pollJob.cancel()
                                if (!raw.isNullOrBlank()) {
                                    runCatching { JSONObject(raw) }.getOrNull()?.let { result = it }
                                }
                            }
                        }
                    }
                    .padding(vertical = if (ui.isTablet) 14.dp else 11.dp),
                contentAlignment = Alignment.Center
            ) {
                Text(
                    if (running) "■ Stop Benchmark" else if (result == null) "▶ Run Compute Benchmark" else "▶ Re-Run Compute Benchmark",
                    color = Color.White,
                    fontSize = if (ui.isTablet) 15.sp else 13.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                )
            }

            if (running) {
                val pct = (progress?.optDouble("pct", 5.0) ?: 5.0).toFloat().coerceIn(2f, 100f)
                val sub = progress?.optString("subtest", "Warming up kernels…") ?: "Warming up kernels…"
                Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                        Text(sub, color = theme.accent, fontSize = ui.bodySp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                        Text("${pct.toInt()}%", color = theme.textPrimary, fontSize = ui.bodySp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                    }
                    Box(
                        Modifier.fillMaxWidth().height(if (ui.isTablet) 9.dp else 6.dp).clip(RoundedCornerShape(4.dp))
                            .background(Color.White.copy(alpha = 0.10f))
                    ) {
                        Box(
                            Modifier.fillMaxWidth(pct / 100f).fillMaxHeight().clip(RoundedCornerShape(4.dp))
                                .background(Brush.horizontalGradient(listOf(theme.accent, theme.secondary)))
                        )
                    }
                }
            }

            if (result == null && !running) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    SysBenchTile("SINGLE-CORE", "—", "1T Integer & Crypto · arm64", theme.accent, theme, Modifier.weight(1f))
                    SysBenchTile("MULTI-CORE", "—", "All-Core Parallel Scaling", theme.secondary, theme, Modifier.weight(1f))
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    SysBenchTile("MEMORY STREAM", "—", "RAM Bandwidth GB/s & Latency ns", Color(0xFFF5BC47), theme, Modifier.weight(1f))
                    SysBenchTile("GPU / COMPUTE", "—", "FP32 Vector Throughput GFLOP/s", Color(0xFF42DB8F), theme, Modifier.weight(1f))
                }
            }

            result?.let { r ->
                val sc = r.optInt("single_core_score", 0)
                val mc = r.optInt("multi_core_score", 0)
                val scale = r.optDouble("scaling_ratio", 1.0)
                val mem = r.optInt("memory_score", 0)
                val bw = r.optDouble("memory_bandwidth_gb_s", 0.0)
                val lat = r.optDouble("memory_latency_ns", 0.0)
                val gpu = r.optInt("gpu_score", 0)
                val gflops = r.optDouble("gpu_gflops", 0.0)
                val comp = r.optInt("composite_score", 0)
                val cores = r.optInt("logical_cores", 0)
                val elapsedMs = r.optLong("elapsed_ms", 0L)

                val gpuRate = if (gflops >= 1000.0) "${"%.2f".format(gflops / 1000.0)} TFLOP/s" else "${"%.1f".format(gflops)} GFLOP/s"
                val prevComp = if (r.has("previous_composite") && !r.isNull("previous_composite")) r.optInt("previous_composite", 0) else 0
                val deltaStr = if (r.has("delta_pct") && !r.isNull("delta_pct")) {
                    val d = r.optDouble("delta_pct", 0.0)
                    " (${if (d >= 0) "+" else ""}${"%.1f".format(d)}%)"
                } else ""

                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    SysBenchTile("SINGLE-CORE", "$sc", "1T · ${r.optString("arch", "arm64")}", theme.accent, theme, Modifier.weight(1f))
                    SysBenchTile("MULTI-CORE", "$mc", "${cores}T · ${"%.2f".format(scale)}x", theme.secondary, theme, Modifier.weight(1f))
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    SysBenchTile("MEMORY", "$mem", "${"%.1f".format(bw)} GB/s · ${"%.1f".format(lat)} ns", Color(0xFFF5BC47), theme, Modifier.weight(1f))
                    SysBenchTile("GPU / COMPUTE", "$gpu", gpuRate, Color(0xFF42DB8F), theme, Modifier.weight(1f))
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text("Composite $comp$deltaStr · ${r.optString("gpu_backend", "FP32 Compute")}", color = theme.textSecondary, fontSize = ui.captionSp, fontFamily = FontFamily.Monospace)
                    Text("${"%.2f".format(elapsedMs / 1000.0)}s", color = theme.textSecondary, fontSize = ui.captionSp, fontFamily = FontFamily.Monospace)
                }

                val tiers = buildList {
                    add(Triple("This Run", comp, theme.accent))
                    if (prevComp > 0) add(Triple("Previous Run", prevComp, theme.secondary))
                    add(Triple("Workstation Tier", 12000, Color(0xFF42DB8F)))
                    add(Triple("Pro Laptop Tier", 6500, Color(0xFFF5BC47)))
                    add(Triple("Ultrabook Tier", 2800, theme.textSecondary))
                }
                val maxTier = tiers.maxOf { it.second }.coerceAtLeast(1)
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text("SCORE COMPARISON", color = theme.textSecondary, fontSize = ui.captionSp, fontWeight = FontWeight.Bold)
                    tiers.forEach { (lbl, valScore, tint) ->
                        Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                                Text(lbl, color = if (lbl == "This Run") theme.textPrimary else theme.textSecondary, fontSize = ui.bodySp)
                                Text("$valScore", color = tint, fontSize = ui.valueSp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                            }
                            Box(Modifier.fillMaxWidth().height(if (ui.isTablet) 7.dp else 4.dp).clip(RoundedCornerShape(3.dp)).background(Color.White.copy(alpha = 0.08f))) {
                                Box(Modifier.fillMaxWidth((valScore.toFloat() / maxTier.toFloat()).coerceIn(0.03f, 1f)).fillMaxHeight().clip(RoundedCornerShape(3.dp)).background(tint))
                            }
                        }
                    }
                }

                val subs = r.optJSONArray("subtests")
                if (subs != null && subs.length() > 0) {
                    var maxS = 1
                    for (i in 0 until subs.length()) {
                        maxS = maxOf(maxS, subs.getJSONObject(i).optInt("score", 1))
                    }
                    Column(verticalArrangement = Arrangement.spacedBy(7.dp)) {
                        for (i in 0 until subs.length()) {
                            val st = subs.getJSONObject(i)
                            val stScore = st.optInt("score", 0)
                            val cat = st.optString("category", "")
                            val tint = when (cat) {
                                "CPU Single" -> theme.accent
                                "CPU Multi" -> theme.secondary
                                "Memory" -> Color(0xFFF5BC47)
                                else -> Color(0xFF42DB8F)
                            }
                            Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                                    Text(st.optString("name", ""), color = theme.textPrimary, fontSize = ui.bodySp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                                    Text(
                                        "${"%.1f".format(st.optDouble("metric_value", 0.0))} ${st.optString("metric_unit", "")} · $stScore",
                                        color = tint,
                                        fontSize = ui.captionSp,
                                        fontWeight = FontWeight.Bold,
                                        fontFamily = FontFamily.Monospace
                                    )
                                }
                                Box(Modifier.fillMaxWidth().height(if (ui.isTablet) 6.dp else 4.dp).clip(RoundedCornerShape(3.dp)).background(Color.White.copy(alpha = 0.08f))) {
                                    Box(Modifier.fillMaxWidth((stScore.toFloat() / maxS.toFloat()).coerceIn(0.03f, 1f)).fillMaxHeight().clip(RoundedCornerShape(3.dp)).background(tint))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SysBenchTile(label: String, score: String, detail: String, tint: Color, theme: GlassTheme, modifier: Modifier = Modifier) {
    val ui = rememberUiTokens()
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(14.dp))
            .background(Color.White.copy(alpha = if (theme.isLight) 0.45f else 0.06f))
            .border(1.dp, tint.copy(alpha = 0.30f), RoundedCornerShape(14.dp))
            .padding(if (ui.isTablet) 14.dp else 10.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        Text(label, color = tint, fontSize = if (ui.isTablet) 11.5.sp else 9.sp, fontWeight = FontWeight.ExtraBold, maxLines = 1)
        Text(score, color = theme.textPrimary, fontSize = if (ui.isTablet) 30.sp else 20.sp, fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace, maxLines = 1)
        Text(detail, color = theme.textSecondary, fontSize = if (ui.isTablet) 12.sp else 9.5.sp, fontFamily = FontFamily.Monospace, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}
