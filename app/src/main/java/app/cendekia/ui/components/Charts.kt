@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@file:Suppress("Deprecation", "UnusedImport")

package app.cendekia.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import kotlin.math.cos
import kotlin.math.sin

/** Line chart of (year, value) pairs with min/max labels. No chart library. */
@Composable
fun LineChart(points: List<Pair<Int, Double?>>, modifier: Modifier = Modifier) {
    val color = MaterialTheme.colorScheme.primary
    val grid = MaterialTheme.colorScheme.outline.copy(alpha = 0.25f)
    val valid = points.filter { it.second != null }
    if (valid.size < 2) {
        Box(modifier, contentAlignment = Alignment.Center) { Text("—", color = MaterialTheme.colorScheme.outline) }
        return
    }
    val minV = valid.minOf { it.second!! }
    val maxV = valid.maxOf { it.second!! }
    val minY = minV - (maxV - minV).coerceAtLeast(1e-9) * 0.1
    val maxY = maxV + (maxV - minV).coerceAtLeast(1e-9) * 0.1
    val years = valid.map { it.first }
    val minX = years.min()
    val maxX = years.max().coerceAtLeast(minX + 1)
    Canvas(modifier) {
        val pad = 28f
        val w = size.width - pad * 2
        val h = size.height - pad * 2
        for (i in 0..3) {
            val y = pad + h * i / 3f
            drawLine(grid, Offset(pad, y), Offset(pad + w, y), strokeWidth = 1f)
        }
        val path = Path()
        valid.forEachIndexed { index, (year, value) ->
            val x = pad + w * (year - minX).toFloat() / (maxX - minX)
            val y = pad + h * (1f - ((value!! - minY) / (maxY - minY)).toFloat())
            if (index == 0) path.moveTo(x, y) else path.lineTo(x, y)
            drawCircle(color, radius = 3.5f, center = Offset(x, y))
        }
        drawPath(path, color, style = androidx.compose.ui.graphics.drawscope.Stroke(width = 4f))
        val yPaint = android.graphics.Paint().apply { textSize = 24f; this.color = android.graphics.Color.GRAY }
        val xLeftPaint = android.graphics.Paint().apply { textSize = 22f; this.color = android.graphics.Color.GRAY }
        val xRightPaint = android.graphics.Paint().apply {
            textSize = 22f
            this.color = android.graphics.Color.GRAY
            textAlign = android.graphics.Paint.Align.RIGHT
        }
        drawContext.canvas.nativeCanvas.drawText("%.2f".format(maxV), pad, pad - 6f, yPaint)
        drawContext.canvas.nativeCanvas.drawText("%.2f".format(minV), pad, pad + h - 4f, yPaint)
        drawContext.canvas.nativeCanvas.drawText(minX.toString(), pad, size.height - 4f, xLeftPaint)
        drawContext.canvas.nativeCanvas.drawText(maxX.toString(), size.width - pad, size.height - 4f, xRightPaint)
    }
}

/** Simple force-free circular graph layout, deterministic. */
@Composable
fun GraphCanvas(nodes: List<Pair<String, String>>, edges: List<Pair<String, String>>, modifier: Modifier = Modifier) {
    val nodeColor = MaterialTheme.colorScheme.secondary
    val edgeColor = MaterialTheme.colorScheme.outline.copy(alpha = 0.4f)
    val centerColor = MaterialTheme.colorScheme.tertiary
    if (nodes.isEmpty()) {
        Box(modifier, contentAlignment = Alignment.Center) { Text("—", color = MaterialTheme.colorScheme.outline) }
        return
    }
    val positions = remember(nodes) {
        val map = HashMap<String, Offset>()
        val n = nodes.size
        if (n == 1) {
            map[nodes[0].first] = Offset(0.5f, 0.5f)
        } else {
            nodes.forEachIndexed { i, (id, _) ->
                val angle = (2.0 * Math.PI * i / n).toFloat()
                map[id] = Offset(0.5f + 0.38f * cos(angle), 0.5f + 0.38f * sin(angle))
            }
            val first = nodes[0].first
            if (map.containsKey(first)) map[first] = Offset(0.5f, 0.5f)
        }
        map
    }
    var selected by remember { mutableStateOf<String?>(null) }
    Box(modifier) {
        Canvas(
            Modifier.fillMaxWidth().height(240.dp).pointerInput(nodes) {
                detectTapGestures { tap ->
                    val nearest = positions.entries.minByOrNull { (_, p) ->
                        val dx = p.x * size.width - tap.x
                        val dy = p.y * size.height - tap.y
                        dx * dx + dy * dy
                    }
                    selected = nearest?.key
                }
            },
        ) {
            edges.forEach { (from, to) ->
                val a = positions[from] ?: return@forEach
                val b = positions[to] ?: return@forEach
                drawLine(edgeColor, Offset(a.x * size.width, a.y * size.height), Offset(b.x * size.width, b.y * size.height), strokeWidth = 2f)
            }
            nodes.forEachIndexed { i, (id, _) ->
                val p = positions[id] ?: return@forEachIndexed
                val radius = if (i == 0) 9f else 6f
                val color = if (i == 0) centerColor else nodeColor
                drawCircle(color, radius = radius, center = Offset(p.x * size.width, p.y * size.height))
                if (id == selected) {
                    drawCircle(Color.Black.copy(alpha = 0.2f), radius = radius + 5f, center = Offset(p.x * size.width, p.y * size.height))
                }
            }
        }
        selected?.let { id ->
            val label = nodes.firstOrNull { it.first == id }?.second
            if (label != null) {
                Box(Modifier.align(Alignment.BottomCenter).padding(8.dp)) {
                    Text(label, style = MaterialTheme.typography.labelSmall, maxLines = 2)
                }
            }
        }
    }
}
