package org.ostatmenus

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

data class GeoMapPin(
    val id: String,
    val label: String,
    val subtitle: String,
    val lat: Double,
    val lon: Double,
    val hopNum: Int? = null,
)

// Simplified high-clarity vector continent outlines (lon, lat) in degrees
private val WORLD_CONTINENTS: List<List<Pair<Double, Double>>> = listOf(
    // North America
    listOf(
        -166.0 to 60.0, -162.0 to 70.0, -135.0 to 69.0, -110.0 to 70.0, -82.0 to 63.0,
        -60.0 to 53.0, -66.0 to 44.0, -76.0 to 35.0, -81.0 to 25.0, -83.0 to 30.0,
        -97.0 to 26.0, -96.0 to 19.0, -87.0 to 21.0, -83.0 to 10.0, -78.0 to 8.0,
        -85.0 to 10.0, -93.0 to 15.0, -105.0 to 20.0, -112.0 to 24.0, -117.0 to 32.0,
        -124.0 to 41.0, -125.0 to 49.0, -138.0 to 59.0, -152.0 to 60.0
    ),
    // Greenland
    listOf(
        -52.0 to 60.0, -42.0 to 60.0, -22.0 to 71.0, -20.0 to 81.0, -45.0 to 83.0, -68.0 to 77.0, -56.0 to 68.0
    ),
    // South America
    listOf(
        -78.0 to 9.0, -70.0 to 12.0, -52.0 to 4.0, -35.0 to -6.0, -39.0 to -18.0,
        -48.0 to -26.0, -58.0 to -38.0, -68.0 to -55.0, -75.0 to -48.0, -72.0 to -32.0,
        -71.0 to -18.0, -81.0 to -5.0, -78.0 to 3.0
    ),
    // Europe
    listOf(
        -9.0 to 37.0, -9.0 to 43.0, -2.0 to 43.0, -4.0 to 48.0, 2.0 to 51.0,
        9.0 to 54.0, 10.0 to 58.0, 5.0 to 61.0, 18.0 to 70.0, 30.0 to 70.0,
        42.0 to 66.0, 48.0 to 56.0, 40.0 to 47.0, 29.0 to 41.0, 23.0 to 37.0,
        16.0 to 40.0, 12.0 to 44.0, 5.0 to 43.0, -5.0 to 36.0
    ),
    // UK / Ireland
    listOf(-6.0 to 50.0, 2.0 to 51.0, 0.0 to 58.0, -6.0 to 57.0),
    // Africa
    listOf(
        -17.0 to 15.0, -6.0 to 35.0, 10.0 to 37.0, 33.0 to 31.0, 43.0 to 12.0,
        51.0 to 11.0, 41.0 to -2.0, 40.0 to -15.0, 33.0 to -26.0, 20.0 to -35.0,
        14.0 to -22.0, 9.0 to 4.0, -8.0 to 5.0
    ),
    // Asia
    listOf(
        28.0 to 41.0, 42.0 to 42.0, 50.0 to 55.0, 68.0 to 70.0, 105.0 to 75.0,
        142.0 to 72.0, 175.0 to 66.0, 162.0 to 55.0, 141.0 to 53.0, 130.0 to 42.0,
        122.0 to 38.0, 121.0 to 23.0, 108.0 to 15.0, 103.0 to 2.0, 97.0 to 16.0,
        88.0 to 22.0, 77.0 to 8.0, 68.0 to 23.0, 56.0 to 26.0, 48.0 to 30.0,
        36.0 to 36.0
    ),
    // Japan
    listOf(130.0 to 31.0, 140.0 to 35.0, 145.0 to 44.0, 140.0 to 42.0, 136.0 to 36.0),
    // Australia
    listOf(
        114.0 to -22.0, 129.0 to -14.0, 142.0 to -11.0, 153.0 to -27.0,
        149.0 to -37.0, 136.0 to -35.0, 115.0 to -34.0
    ),
    // New Zealand
    listOf(167.0 to -46.0, 174.0 to -41.0, 178.0 to -37.0, 173.0 to -35.0, 171.0 to -43.0)
)

fun formatGpsCoord(lat: Double, lon: Double): String {
    val ns = if (lat >= 0) "N" else "S"
    val ew = if (lon >= 0) "E" else "W"
    return "${"%.4f".format(abs(lat))}° $ns, ${"%.4f".format(abs(lon))}° $ew"
}

@Composable
fun GeoRouteMapCanvas(
    pins: List<GeoMapPin>,
    selectedId: String?,
    theme: GlassTheme,
    onSelectPin: ((GeoMapPin) -> Unit)? = null,
) {
    if (pins.isEmpty()) return
    var globalView by remember(pins.size) { mutableStateOf(false) }
    val ctx = LocalContext.current

    // Compute viewport bounds in lon/lat degrees
    val (minLon, maxLon, minLat, maxLat) = remember(pins, globalView) {
        if (globalView) {
            listOf(-180.0, 180.0, -58.0, 78.0)
        } else if (pins.size == 1) {
            val p = pins[0]
            val loMin = (p.lon - 36.0).coerceAtLeast(-180.0)
            val loMax = (p.lon + 36.0).coerceAtMost(180.0)
            val laMin = (p.lat - 20.0).coerceAtLeast(-58.0)
            val laMax = (p.lat + 20.0).coerceAtMost(78.0)
            listOf(loMin, loMax, laMin, laMax)
        } else {
            var loMin = pins.minOf { it.lon }
            var loMax = pins.maxOf { it.lon }
            var laMin = pins.minOf { it.lat }
            var laMax = pins.maxOf { it.lat }
            val dLo = max(24.0, (loMax - loMin) * 0.28)
            val dLa = max(14.0, (laMax - laMin) * 0.32)
            loMin = (loMin - dLo).coerceAtLeast(-180.0)
            loMax = (loMax + dLo).coerceAtMost(180.0)
            laMin = (laMin - dLa).coerceAtLeast(-58.0)
            laMax = (laMax + dLa).coerceAtMost(78.0)
            // Keep aspect ratio reasonable (~1.9 : 1)
            val spanLo = loMax - loMin
            val spanLa = laMax - laMin
            if (spanLo < spanLa * 1.6) {
                val pad = (spanLa * 1.6 - spanLo) * 0.5
                loMin = (loMin - pad).coerceAtLeast(-180.0)
                loMax = (loMax + pad).coerceAtMost(180.0)
            }
            listOf(loMin, loMax, laMin, laMax)
        }
    }

    val activePin = pins.firstOrNull { it.id == selectedId } ?: pins.last()
    val isTablet = LocalIsTablet.current

    Column(verticalArrangement = Arrangement.spacedBy(if (isTablet) 10.dp else 6.dp)) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(if (isTablet) 256.dp else 188.dp)
                .clip(RoundedCornerShape(14.dp))
                .background(
                    Brush.verticalGradient(
                        if (theme.isLight) listOf(Color(0xFFD6E5FA), Color(0xFFC3D7F5))
                        else listOf(Color(0xFF0A1228), Color(0xFF101936))
                    )
                )
                .border(1.dp, theme.border, RoundedCornerShape(14.dp))
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                val w = size.width
                val h = size.height
                val lonSpan = max(1.0, maxLon - minLon)
                val latSpan = max(1.0, maxLat - minLat)

                fun proj(lon: Double, lat: Double): Offset {
                    val x = ((lon - minLon) / lonSpan).toFloat() * w
                    val y = ((maxLat - lat) / latSpan).toFloat() * h
                    return Offset(x, y)
                }

                // Subtle lat/lon graticule grid
                val gridColor = if (theme.isLight) Color(0xFF476496).copy(alpha = 0.14f) else Color.White.copy(alpha = 0.06f)
                for (lon in -150..180 step 30) {
                    if (lon.toDouble() in minLon..maxLon) {
                        val x = proj(lon.toDouble(), 0.0).x
                        drawLine(gridColor, Offset(x, 0f), Offset(x, h), 1f)
                    }
                }
                for (lat in -60..75 step 15) {
                    if (lat.toDouble() in minLat..maxLat) {
                        val y = proj(0.0, lat.toDouble()).y
                        drawLine(gridColor, Offset(0f, y), Offset(w, y), 1f)
                    }
                }

                // Vector continents
                val landFill = if (theme.isLight) Color(0xFF9EB9E3).copy(alpha = 0.65f) else Color(0xFF223359).copy(alpha = 0.82f)
                val landStroke = if (theme.isLight) Color(0xFF5D7EB3).copy(alpha = 0.65f) else Color(0xFF577BC2).copy(alpha = 0.45f)
                WORLD_CONTINENTS.forEach { poly ->
                    val path = Path()
                    poly.forEachIndexed { i, (lo, la) ->
                        val pt = proj(lo, la)
                        if (i == 0) path.moveTo(pt.x, pt.y) else path.lineTo(pt.x, pt.y)
                    }
                    path.close()
                    drawPath(path, color = landFill)
                    drawPath(path, color = landStroke, style = Stroke(width = 1.2f))
                }

                // Glowing curved geodesic route arcs between consecutive hops
                for (i in 0 until pins.size - 1) {
                    val a = proj(pins[i].lon, pins[i].lat)
                    val b = proj(pins[i + 1].lon, pins[i + 1].lat)
                    val dist = kotlin.math.hypot((b.x - a.x).toDouble(), (b.y - a.y).toDouble()).toFloat()
                    if (dist < 2f) continue
                    val midX = (a.x + b.x) * 0.5f
                    val lift = min(44f, dist * 0.22f)
                    val midY = (a.y + b.y) * 0.5f - lift
                    val arc = Path().apply {
                        moveTo(a.x, a.y)
                        quadraticTo(midX, midY, b.x, b.y)
                    }
                    drawPath(arc, color = Color(0xFF38C7E8).copy(alpha = 0.26f), style = Stroke(width = 6f, cap = StrokeCap.Round))
                    drawPath(
                        arc,
                        brush = Brush.linearGradient(listOf(theme.accent, Color(0xFF47DB8F)), start = a, end = b),
                        style = Stroke(width = 2.4f, cap = StrokeCap.Round)
                    )
                }

                // Draw GPS pins (origin = cyan, mid = accent, dest = emerald, selected = amber halo)
                pins.forEachIndexed { idx, pin ->
                    val pt = proj(pin.lon, pin.lat)
                    val isSel = pin.id == activePin.id
                    val pinColor = when {
                        isSel -> Color(0xFFFAAD42)
                        idx == 0 -> Color(0xFF38C7E8)
                        idx == pins.lastIndex -> Color(0xFF47DB8F)
                        else -> theme.accent
                    }
                    if (isSel || pins.size == 1) {
                        drawCircle(pinColor.copy(alpha = 0.22f), radius = 16f, center = pt)
                        drawCircle(pinColor.copy(alpha = 0.45f), radius = 10f, center = pt)
                    } else {
                        drawCircle(pinColor.copy(alpha = 0.28f), radius = 9f, center = pt)
                    }
                    drawCircle(Color.White, radius = if (isSel) 5.5f else 4.2f, center = pt)
                    drawCircle(pinColor, radius = if (isSel) 3.8f else 2.8f, center = pt)
                }
            }

            // Top-right Zoom / Global toggle pill
            Box(
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(8.dp)
                    .clip(RoundedCornerShape(99.dp))
                    .background(Color.Black.copy(alpha = 0.55f))
                    .clickable { globalView = !globalView }
                    .padding(horizontal = 9.dp, vertical = 4.dp)
            ) {
                Text(
                    if (globalView) "⊕ Focus" else "🌐 World",
                    color = Color.White,
                    fontSize = if (isTablet) 12.5.sp else 10.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    softWrap = false
                )
            }

            // Bottom-left active pin GPS HUD overlay
            Row(
                modifier = Modifier
                    .align(Alignment.BottomStart)
                    .fillMaxWidth()
                    .background(Color.Black.copy(alpha = 0.56f))
                    .padding(horizontal = if (isTablet) 14.dp else 10.dp, vertical = if (isTablet) 9.dp else 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Column(Modifier.weight(1f)) {
                    Text(
                        activePin.label,
                        color = Color.White,
                        fontSize = if (isTablet) 13.5.sp else 10.5.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Text(
                        "${activePin.subtitle} · ${formatGpsCoord(activePin.lat, activePin.lon)}",
                        color = Color(0xFFB8CEFA),
                        fontSize = if (isTablet) 12.sp else 9.5.sp,
                        fontFamily = FontFamily.Monospace,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(99.dp))
                        .background(theme.accent)
                        .clickable {
                            val q = Uri.encode("${activePin.lat},${activePin.lon}(${activePin.label})")
                            val uri = Uri.parse("geo:${activePin.lat},${activePin.lon}?q=$q")
                            runCatching {
                                ctx.startActivity(Intent(Intent.ACTION_VIEW, uri).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                            }
                        }
                        .padding(horizontal = if (isTablet) 12.dp else 8.dp, vertical = if (isTablet) 6.dp else 4.dp)
                ) {
                    Text("Maps ↗", color = Color.White, fontSize = if (isTablet) 12.sp else 9.5.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                }
            }
        }

        // Pin selector chips when multiple geolocated hops exist
        if (pins.size > 1 && onSelectPin != null) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(5.dp)
            ) {
                pins.take(6).forEach { pin ->
                    val act = pin.id == activePin.id
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(99.dp))
                            .background(if (act) Color(0xFFFAAD42).copy(alpha = 0.25f) else Color.White.copy(alpha = 0.08f))
                            .clickable { onSelectPin(pin) }
                            .padding(horizontal = 8.dp, vertical = 3.dp)
                    ) {
                        Text(
                            pin.hopNum?.let { "#$it" } ?: pin.label.take(10),
                            color = if (act) Color(0xFFFAAD42) else theme.textSecondary,
                            fontSize = 9.5.sp,
                            fontFamily = FontFamily.Monospace,
                            fontWeight = FontWeight.Bold,
                            maxLines = 1,
                            softWrap = false
                        )
                    }
                }
            }
        }
    }
}
