// Shared Cairo 2D Liquid Glass renderer for GNOME Shell (1:1 parity with macOS CoreGraphics)
import Cairo from 'cairo';

export const PALETTES = {
    LiquidGlassDark: {
        isLight: false,
        cls: 'ostat-theme-dark',
        text: [0.961, 0.961, 0.969, 0.98],
        muted: [0.557, 0.573, 0.620, 0.90],
        outline: [1.0, 1.0, 1.0, 0.14],
        well: [0.118, 0.129, 0.157, 0.55],
        grid: [1.0, 1.0, 1.0, 0.06],
        accent: [0.369, 0.573, 0.953, 1.0],
        cpuUser: [0.369, 0.573, 0.953, 1.0],
        cpuSys: [0.565, 0.612, 0.706, 1.0],
        pcore: [0.565, 0.612, 0.706, 1.0],
        ecore: [0.369, 0.573, 0.953, 1.0],
        gpu: [0.369, 0.573, 0.953, 1.0],
        memApp: [0.369, 0.573, 0.953, 1.0],
        memWired: [0.369, 0.573, 0.953, 0.62],
        memComp: [0.369, 0.573, 0.953, 0.34],
        diskRead: [0.369, 0.573, 0.953, 1.0],
        diskWrite: [0.565, 0.612, 0.706, 1.0],
        netUp: [0.565, 0.612, 0.706, 1.0],
        netDown: [0.369, 0.573, 0.953, 1.0],
        good: [0.302, 0.765, 0.541, 1.0],
        warn: [0.898, 0.663, 0.235, 1.0],
        crit: [0.898, 0.420, 0.435, 1.0],
        sun: [0.898, 0.663, 0.235, 1.0],
    },
    LiquidGlassLight: {
        isLight: true,
        cls: 'ostat-theme-light',
        text: [0.114, 0.114, 0.122, 0.98],
        muted: [0.431, 0.431, 0.451, 0.92],
        outline: [0.0, 0.0, 0.0, 0.12],
        well: [0.925, 0.929, 0.945, 0.72],
        grid: [0.0, 0.0, 0.0, 0.06],
        accent: [0.000, 0.400, 0.800, 1.0],
        cpuUser: [0.000, 0.400, 0.800, 1.0],
        cpuSys: [0.451, 0.494, 0.569, 1.0],
        pcore: [0.451, 0.494, 0.569, 1.0],
        ecore: [0.000, 0.400, 0.800, 1.0],
        gpu: [0.000, 0.400, 0.800, 1.0],
        memApp: [0.000, 0.400, 0.800, 1.0],
        memWired: [0.000, 0.400, 0.800, 0.58],
        memComp: [0.000, 0.400, 0.800, 0.30],
        diskRead: [0.000, 0.400, 0.800, 1.0],
        diskWrite: [0.451, 0.494, 0.569, 1.0],
        netUp: [0.451, 0.494, 0.569, 1.0],
        netDown: [0.000, 0.400, 0.800, 1.0],
        good: [0.157, 0.569, 0.365, 1.0],
        warn: [0.749, 0.490, 0.071, 1.0],
        crit: [0.800, 0.220, 0.267, 1.0],
        sun: [0.749, 0.490, 0.071, 1.0],
    },
    MidnightOled: {
        isLight: false,
        cls: 'ostat-theme-oled',
        text: [0.98, 0.99, 1.0, 0.98],
        muted: [0.56, 0.64, 0.74, 0.82],
        outline: [0.75, 0.95, 1.0, 0.32],
        well: [0.01, 0.02, 0.04, 0.65],
        grid: [1.0, 1.0, 1.0, 0.08],
        accent: [0.06, 0.88, 0.72, 1.0],
        cpuUser: [0.06, 0.88, 0.96, 1.0],
        cpuSys: [0.99, 0.28, 0.52, 1.0],
        pcore: [0.99, 0.28, 0.52, 1.0],
        ecore: [0.06, 0.88, 0.96, 1.0],
        gpu: [0.76, 0.42, 1.0, 1.0],
        memApp: [0.06, 0.82, 0.98, 1.0],
        memWired: [0.99, 0.28, 0.52, 1.0],
        memComp: [0.99, 0.78, 0.14, 1.0],
        diskRead: [0.99, 0.34, 0.58, 1.0],
        diskWrite: [0.06, 0.88, 0.96, 1.0],
        netUp: [0.99, 0.46, 0.28, 1.0],
        netDown: [0.06, 0.88, 0.96, 1.0],
        good: [0.06, 0.90, 0.62, 1.0],
        warn: [0.99, 0.78, 0.14, 1.0],
        crit: [0.99, 0.26, 0.42, 1.0],
        sun: [1.0, 0.82, 0.22, 1.0],
    },
    NordFrost: {
        isLight: false,
        cls: 'ostat-theme-nord',
        text: [0.93, 0.95, 0.98, 0.98],
        muted: [0.64, 0.72, 0.82, 0.82],
        outline: [0.85, 0.91, 0.96, 0.34],
        well: [0.10, 0.13, 0.19, 0.52],
        grid: [0.85, 0.91, 0.96, 0.09],
        accent: [0.53, 0.75, 0.82, 1.0],
        cpuUser: [0.53, 0.75, 0.82, 1.0],
        cpuSys: [0.75, 0.38, 0.44, 1.0],
        pcore: [0.75, 0.38, 0.44, 1.0],
        ecore: [0.53, 0.75, 0.82, 1.0],
        gpu: [0.71, 0.56, 0.68, 1.0],
        memApp: [0.53, 0.75, 0.82, 1.0],
        memWired: [0.75, 0.38, 0.44, 1.0],
        memComp: [0.92, 0.80, 0.55, 1.0],
        diskRead: [0.82, 0.53, 0.44, 1.0],
        diskWrite: [0.53, 0.75, 0.82, 1.0],
        netUp: [0.82, 0.53, 0.44, 1.0],
        netDown: [0.53, 0.75, 0.82, 1.0],
        good: [0.64, 0.75, 0.55, 1.0],
        warn: [0.92, 0.80, 0.55, 1.0],
        crit: [0.75, 0.38, 0.42, 1.0],
        sun: [0.92, 0.80, 0.55, 1.0],
    },
    SunsetGlass: {
        isLight: false,
        cls: 'ostat-theme-sunset',
        text: [0.99, 0.96, 0.94, 0.98],
        muted: [0.76, 0.64, 0.66, 0.84],
        outline: [1.0, 0.88, 0.82, 0.34],
        well: [0.08, 0.05, 0.08, 0.52],
        grid: [1.0, 0.90, 0.85, 0.09],
        accent: [0.98, 0.57, 0.24, 1.0],
        cpuUser: [0.98, 0.66, 0.28, 1.0],
        cpuSys: [0.96, 0.29, 0.44, 1.0],
        pcore: [0.96, 0.29, 0.44, 1.0],
        ecore: [0.98, 0.66, 0.28, 1.0],
        gpu: [0.86, 0.44, 0.86, 1.0],
        memApp: [0.98, 0.66, 0.28, 1.0],
        memWired: [0.96, 0.29, 0.44, 1.0],
        memComp: [0.98, 0.82, 0.34, 1.0],
        diskRead: [0.96, 0.34, 0.48, 1.0],
        diskWrite: [0.98, 0.72, 0.32, 1.0],
        netUp: [0.96, 0.34, 0.50, 1.0],
        netDown: [0.98, 0.70, 0.28, 1.0],
        good: [0.42, 0.82, 0.64, 1.0],
        warn: [0.98, 0.74, 0.24, 1.0],
        crit: [0.96, 0.26, 0.38, 1.0],
        sun: [1.0, 0.82, 0.30, 1.0],
    },
};

export function getPalette(themeId) {
    const p = PALETTES[themeId] || PALETTES.LiquidGlassDark;
    return {
        ...p,
        textPrimary: p.text,
        textMuted: p.muted,
        border: p.outline,
    };
}

export function formatBytes(bytes) {
    const b = Math.max(0, Number(bytes) || 0);
    if (b >= 1099511627776) return `${(b / 1099511627776).toFixed(2)} TB`;
    if (b >= 1073741824) return `${(b / 1073741824).toFixed(2)} GB`;
    if (b >= 1048576) return `${(b / 1048576).toFixed(1)} MB`;
    if (b >= 1024) return `${(b / 1024).toFixed(0)} KB`;
    return `${Math.round(b)} B`;
}

export function formatRate(bps) {
    const b = Math.max(0, Number(bps) || 0);
    if (b >= 1073741824) return `${(b / 1073741824).toFixed(1)} GB/s`;
    if (b >= 1048576) return `${(b / 1048576).toFixed(1)} MB/s`;
    if (b >= 1024) return `${(b / 1024).toFixed(0)} KB/s`;
    return `${Math.round(b)} B/s`;
}

export function formatTemp(c, fahrenheit) {
    if (c === null || c === undefined || Number.isNaN(c)) return '--°';
    const val = fahrenheit ? (c * 9) / 5 + 32 : c;
    return `${Math.round(val)}°`;
}

export function formatUptime(secs) {
    const s = Math.max(0, Math.floor(secs || 0));
    const d = Math.floor(s / 86400);
    const h = Math.floor((s % 86400) / 3600);
    const m = Math.floor((s % 3600) / 60);
    if (d > 0) return `${d}d ${h}h ${m}m`;
    if (h > 0) return `${h}h ${m}m`;
    return `${m}m`;
}

function setColor(cr, rgba, alphaMul = 1.0) {
    if (!rgba || rgba.length < 4) return;
    cr.setSourceRGBA(rgba[0], rgba[1], rgba[2], rgba[3] * alphaMul);
}

export function roundedRect(cr, x, y, w, h, r) {
    const rad = Math.min(r, w / 2, h / 2);
    cr.newSubPath();
    cr.arc(x + w - rad, y + rad, rad, -Math.PI / 2, 0);
    cr.arc(x + w - rad, y + h - rad, rad, 0, Math.PI / 2);
    cr.arc(x + rad, y + h - rad, rad, Math.PI / 2, Math.PI);
    cr.arc(x + rad, y + rad, rad, Math.PI, (3 * Math.PI) / 2);
    cr.closePath();
}
const roundRect = roundedRect;

function xBearingOf(ext) {
    return ext.xBearing ?? ext.x_bearing ?? 0;
}

export function drawRingGauge(cr, cx, cy, r, lw, frac, trackCol, fillCol) {
    cr.save();
    cr.setLineWidth(lw);
    cr.setLineCap(Cairo.LineCap.ROUND);
    setColor(cr, trackCol);
    cr.arc(cx, cy, r, 0, Math.PI * 2);
    cr.stroke();
    const f = Math.max(0, Math.min(1, frac || 0));
    if (f > 0.005) {
        setColor(cr, fillCol);
        cr.arc(cx, cy, r, -Math.PI / 2, -Math.PI / 2 + f * Math.PI * 2);
        cr.stroke();
    }
    cr.restore();
}

export function drawMultiSegmentRing(cr, cx, cy, r, lw, trackCol, segments) {
    cr.save();
    cr.setLineWidth(lw);
    cr.setLineCap(Cairo.LineCap.BUTT);
    setColor(cr, trackCol);
    cr.arc(cx, cy, r, 0, Math.PI * 2);
    cr.stroke();
    let start = -Math.PI / 2;
    for (const [frac, col] of segments) {
        const f = Math.max(0, Math.min(1, frac || 0));
        if (f <= 0.004) continue;
        setColor(cr, col);
        cr.arc(cx, cy, r, start, start + f * Math.PI * 2);
        cr.stroke();
        start += f * Math.PI * 2;
    }
    cr.restore();
}

function drawSmoothArea(cr, x0, y0, w, h, vals, maxVal, col, fillAlpha) {
    if (!vals || vals.length === 0 || maxVal <= 0) return;
    const pts = vals.length === 1
        ? [[x0, y0 + h - Math.min(1, Math.max(0, vals[0] / maxVal)) * (h - 4) - 2],
           [x0 + w, y0 + h - Math.min(1, Math.max(0, vals[0] / maxVal)) * (h - 4) - 2]]
        : vals.map((v, i) => [
            x0 + (i / (vals.length - 1)) * w,
            y0 + h - Math.min(1, Math.max(0, v / maxVal)) * (h - 4) - 2,
        ]);

    cr.save();
    cr.newPath();
    cr.moveTo(pts[0][0], y0 + h);
    cr.lineTo(pts[0][0], pts[0][1]);
    for (let i = 1; i < pts.length; i++) {
        const [px, py] = pts[i - 1];
        const [cx, cy] = pts[i];
        const mx = (px + cx) * 0.5;
        cr.curveTo(mx, py, mx, cy, cx, cy);
    }
    cr.lineTo(pts[pts.length - 1][0], y0 + h);
    cr.closePath();
    const grad = new Cairo.LinearGradient(0, y0, 0, y0 + h);
    grad.addColorStopRGBA(0, col[0], col[1], col[2], fillAlpha);
    grad.addColorStopRGBA(1, col[0], col[1], col[2], 0.0);
    cr.setSource(grad);
    cr.fill();

    cr.newPath();
    cr.moveTo(pts[0][0], pts[0][1]);
    for (let i = 1; i < pts.length; i++) {
        const [px, py] = pts[i - 1];
        const [cx, cy] = pts[i];
        const mx = (px + cx) * 0.5;
        cr.curveTo(mx, py, mx, cy, cx, cy);
    }
    setColor(cr, col);
    cr.setLineWidth(1.8);
    cr.setLineCap(Cairo.LineCap.ROUND);
    cr.stroke();
    cr.restore();
}

export function drawStackedHistogram(cr, w, h, series, pal, maxBars = 56, hoverIdx = -1) {
    cr.setLineWidth(0.5);
    setColor(cr, pal.grid);
    for (const f of [0.5, 1.0]) {
        const gy = h * f - (f === 1.0 ? 0.5 : 0);
        cr.moveTo(0, gy);
        cr.lineTo(w, gy);
        cr.stroke();
    }

    const slice = (series || []).slice(-maxBars);
    if (slice.length === 0) return;
    const totals = slice.map(([u, s]) => Math.min(100, Math.max(0, (u || 0) + (s || 0))));
    const sysVals = slice.map(([, s]) => Math.min(100, Math.max(0, s || 0)));
    drawSmoothArea(cr, 2, 2, w - 4, h - 4, totals, 100, pal.cpuUser, 0.22);
    if (sysVals.some(v => v > 1.5)) {
        drawSmoothArea(cr, 2, 2, w - 4, h - 4, sysVals, 100, [pal.cpuSys[0], pal.cpuSys[1], pal.cpuSys[2], 0.65], 0.08);
    }
    if (hoverIdx >= 0 && hoverIdx < slice.length) {
        const hx = 2 + (slice.length > 1 ? (hoverIdx / (slice.length - 1)) * (w - 4) : w - 4);
        setColor(cr, pal.accent, 0.7);
        cr.setLineWidth(1.0);
        cr.moveTo(hx, 2);
        cr.lineTo(hx, h - 2);
        cr.stroke();
    }
}

export function drawCenteredWaveform(cr, w, h, series, topCol, botCol, pal, maxBars = 56, hoverIdx = -1) {
    const midY = h * 0.5;
    cr.setLineWidth(0.5);
    setColor(cr, pal.grid);
    cr.moveTo(0, midY);
    cr.lineTo(w, midY);
    cr.stroke();

    const slice = (series || []).slice(-maxBars);
    if (slice.length === 0) return;
    let peak = 16384;
    for (const [a, b] of slice) {
        if (a > peak) peak = a;
        if (b > peak) peak = b;
    }
    const down = slice.map(([a]) => Math.max(0, a || 0));
    const up = slice.map(([, b]) => Math.max(0, b || 0));
    drawSmoothArea(cr, 2, 2, w - 4, h - 4, down, peak * 1.12, topCol, 0.20);
    if (up.some(v => v > 0)) {
        drawSmoothArea(cr, 2, 2, w - 4, h - 4, up, peak * 1.12, [botCol[0], botCol[1], botCol[2], 0.70], 0.06);
    }
}

export function drawSmoothAreaChart(cr, w, h, series, maxVal, col, pal, hoverIdx = -1) {
    roundedRect(cr, 0, 0, w, h, 5);
    setColor(cr, pal.well);
    cr.fill();

    const vals = series || [];
    if (vals.length < 2) return;
    const pad = 4;
    const innerW = w - pad * 2;
    const innerH = h - 8;
    const step = innerW / Math.max(1, vals.length - 1);

    cr.save();
    cr.moveTo(pad, h - 4);
    for (let i = 0; i < vals.length; i++) {
        const x = pad + i * step;
        const y = h - 4 - Math.min(1, Math.max(0, vals[i] / maxVal)) * innerH;
        cr.lineTo(x, y);
    }
    cr.lineTo(pad + (vals.length - 1) * step, h - 4);
    cr.closePath();
    const grad = new Cairo.LinearGradient(0, 4, 0, h - 4);
    grad.addColorStopRGBA(0, col[0], col[1], col[2], 0.36);
    grad.addColorStopRGBA(1, col[0], col[1], col[2], 0.03);
    cr.setSource(grad);
    cr.fill();

    cr.setLineWidth(1.6);
    setColor(cr, col);
    for (let i = 0; i < vals.length; i++) {
        const x = pad + i * step;
        const y = h - 4 - Math.min(1, Math.max(0, vals[i] / maxVal)) * innerH;
        if (i === 0) cr.moveTo(x, y);
        else cr.lineTo(x, y);
    }
    cr.stroke();

    if (hoverIdx >= 0 && hoverIdx < vals.length) {
        const hx = pad + hoverIdx * step;
        const hy = h - 4 - Math.min(1, Math.max(0, vals[hoverIdx] / maxVal)) * innerH;
        setColor(cr, col, 0.8);
        cr.setLineWidth(1.0);
        cr.moveTo(hx, 3);
        cr.lineTo(hx, h - 3);
        cr.stroke();
        setColor(cr, col);
        cr.arc(hx, hy, 3.2, 0, Math.PI * 2);
        cr.fill();
    }
    cr.restore();
}

export function drawCoreBars(cr, w, h, cores, pal, hoverIdx = -1) {
    roundedRect(cr, 0, 0, w, h, 5);
    setColor(cr, pal.well);
    cr.fill();
    const ordered = [
        ...(cores || []).filter(c => !c.is_efficiency),
        ...(cores || []).filter(c => c.is_efficiency),
    ];
    if (ordered.length === 0) return;
    const pad = 6;
    const slotW = (w - pad * 2) / ordered.length;
    const bw = Math.max(4, slotW - 3);
    const maxH = h - 18;
    for (let i = 0; i < ordered.length; i++) {
        const core = ordered[i];
        const x = pad + i * slotW;
        const col = core.is_efficiency ? pal.ecore : pal.pcore;
        const bh = Math.max(2, (Math.min(100, core.total_pct || 0) / 100) * maxH);
        roundedRect(cr, x, h - 14 - bh, bw, bh, 2);
        setColor(cr, col);
        cr.fill();
        if (i === hoverIdx) {
            roundedRect(cr, x - 1, 3, bw + 2, h - 17, 3);
            setColor(cr, pal.text, 0.65);
            cr.setLineWidth(1.0);
            cr.stroke();
        }
    }
}

// ---------------------------------------------------------------------------
// Top-Bar Composable Token Strip Renderer (exact 1:1 with macOS tokens.rs!)
// ---------------------------------------------------------------------------
export function tokenWidth(tok) {
    switch (tok) {
    case 'CpuLabel': case 'GpuLabel': case 'FpsLabel': case 'LoadLabel':
    case 'MemLabel': case 'DiskLabel': case 'NetLabel': case 'SensorLabel': case 'BatLabel':
        return 12;
    case 'CpuCores': return 46;
    case 'CpuHistory': case 'GpuHistory': case 'DiskHistory': case 'NetHistory': return 42;
    case 'CpuVertBar': case 'GpuVertBar': case 'MemVertBar': case 'DiskVertBar': return 10;
    case 'CpuPie': case 'GpuPie': case 'MemPie': case 'DiskPie':
    case 'CpuRing': case 'GpuRing': case 'MemRing': case 'DiskRing': return 18;
    case 'CpuHorizBar': case 'GpuHorizBar': case 'MemHorizBar': case 'DiskHorizBar': return 28;
    case 'MemPagesDots': case 'DiskActivityDots': case 'NetActivityDots': case 'NetStatusDot': return 11;
    case 'NetBandwidth': case 'DiskActivityRW': return 68;
    case 'MemUsedFree': case 'DiskSpaceUF': return 52;
    case 'WeatherIcon': case 'AstroPlanetIcon': case 'AstroMoonDisc': case 'NetIcon': return 18;
    case 'BatIcon': return 24;
    case 'Spacer': return 10;
    case 'TimeShort': return 38;
    case 'TimeAmPm': case 'TimeSeconds': return 58;
    case 'TimeDayTime': return 66;
    case 'TimeDateTime': return 88;
    default: return 32;
    }
}

export function measureTokenBar(tokens) {
    if (!tokens || tokens.length === 0) return 28;
    const gap = 5;
    let w = 6;
    for (let i = 0; i < tokens.length; i++) {
        w += tokenWidth(tokens[i]) + (i + 1 < tokens.length ? gap : 0);
    }
    return Math.max(24, Math.ceil(w + 6));
}

function drawStackedText(cr, x, y, top, bot, pal, textCol) {
    cr.selectFontFace('Sans', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
    cr.setFontSize(7.2);
    setColor(cr, textCol, 0.72);
    cr.moveTo(x + 1, y + 9.5);
    cr.showText(top);
    cr.selectFontFace('Monospace', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
    cr.setFontSize(10.2);
    setColor(cr, textCol);
    cr.moveTo(x, y + 20.5);
    cr.showText(bot);
}

export function drawTokenBar(cr, w, h, tokens, snap, hist, cfg, pal) {
    if (!snap || !tokens) return;
    const textCol = [0.96, 0.97, 1.0, 0.96]; // GNOME Top Bar is dark by default
    const outline = [1.0, 1.0, 1.0, 0.38];
    const y = Math.floor((h - 22) / 2);
    let x = 4;
    const gap = 5;

    const cpuPct = snap.cpu?.total_pct ?? 0;
    const gpuPct = snap.gpu?.primary_utilization_pct ?? 0;
    const memPress = snap.memory?.pressure_pct ?? 0;
    const diskPct = snap.disks?.volumes?.[0]?.used_pct ?? 0;

    for (const tok of tokens) {
        const tw = tokenWidth(tok);
        switch (tok) {
        case 'CpuLabelPct':
            drawStackedText(cr, x, y, 'CPU', `${Math.round(cpuPct)}%`, pal, textCol);
            break;
        case 'GpuLabelPct':
            drawStackedText(cr, x, y, 'GPU', `${Math.round(gpuPct)}%`, pal, textCol);
            break;
        case 'MemLabelPct':
            drawStackedText(cr, x, y, 'MEM', `${Math.round(memPress)}%`, pal, textCol);
            break;
        case 'DiskLabelPct':
            drawStackedText(cr, x, y, 'SSD', `${Math.round(diskPct)}%`, pal, textCol);
            break;
        case 'FpsLabelVal':
            drawStackedText(cr, x, y, 'FPS', '60', pal, textCol);
            break;
        case 'LoadLabelVal':
            drawStackedText(cr, x, y, 'LOA', (snap.cpu?.load_1m ?? 0).toFixed(1), pal, textCol);
            break;
        case 'SensorCpuLabelTemp':
            drawStackedText(cr, x, y, 'CPU', formatTemp(snap.sensors?.cpu_temp_c, cfg?.fahrenheit), pal, textCol);
            break;
        case 'SensorPowerWatts':
        case 'BatWatts': {
            const pw = snap.sensors?.total_power_watts;
            drawStackedText(cr, x, y, 'PWR', pw ? `${Math.round(pw)}W` : '--W', pal, textCol);
            break;
        }
        case 'BatLabelPct': {
            const b = snap.battery;
            const val = b?.present ? `${Math.round(b.percentage)}%` : 'AC';
            drawStackedText(cr, x, y, 'BAT', val, pal, textCol);
            break;
        }
        case 'CpuCores': {
            roundedRect(cr, x + 0.5, y + 3, 44, 16, 3);
            setColor(cr, outline);
            cr.setLineWidth(0.85);
            cr.stroke();
            const cores = [
                ...(snap.cpu?.cores || []).filter(c => !c.is_efficiency),
                ...(snap.cpu?.cores || []).filter(c => c.is_efficiency),
            ].slice(0, 20);
            const n = Math.max(1, cores.length);
            const bw = 40 / n;
            for (let i = 0; i < cores.length; i++) {
                const bh = Math.max(1.2, Math.min(13, (cores[i].total_pct / 100) * 13));
                setColor(cr, cores[i].is_efficiency ? pal.ecore : pal.pcore);
                cr.rectangle(x + 2.5 + i * bw, y + 17.5 - bh, Math.max(1.1, bw - 0.7), bh);
                cr.fill();
            }
            break;
        }
        case 'GpuHistory':
        case 'CpuHistory': {
            roundedRect(cr, x + 0.5, y + 3, 40, 16, 3);
            setColor(cr, outline);
            cr.setLineWidth(0.85);
            cr.stroke();
            const bars = 18;
            const bw = 37 / bars;
            if (tok === 'GpuHistory') {
                const g = (hist?.gpu || []).slice(-bars);
                const off = bars - g.length;
                for (let i = 0; i < g.length; i++) {
                    const bh = Math.max(1.2, (g[i] / 100) * 13);
                    setColor(cr, pal.gpu);
                    cr.rectangle(x + 2 + (off + i) * bw, y + 17.5 - bh, Math.max(1.1, bw - 0.5), bh);
                    cr.fill();
                }
            } else {
                const c = (hist?.cpu || []).slice(-bars);
                const off = bars - c.length;
                for (let i = 0; i < c.length; i++) {
                    const [u, s] = c[i];
                    const uh = Math.max(1.0, (u / 100) * 13);
                    const sh = (s / 100) * 13;
                    setColor(cr, pal.cpuUser);
                    cr.rectangle(x + 2 + (off + i) * bw, y + 17.5 - uh, Math.max(1.1, bw - 0.5), uh);
                    cr.fill();
                    if (sh > 0.5) {
                        setColor(cr, pal.cpuSys);
                        cr.rectangle(x + 2 + (off + i) * bw, y + 17.5 - uh - sh, Math.max(1.1, bw - 0.5), sh);
                        cr.fill();
                    }
                }
            }
            break;
        }
        case 'MemRing':
        case 'CpuRing':
        case 'GpuRing':
        case 'DiskRing': {
            const frac = tok === 'MemRing' ? memPress / 100 : tok === 'CpuRing' ? cpuPct / 100 : tok === 'GpuRing' ? gpuPct / 100 : diskPct / 100;
            const col = tok === 'MemRing' ? pal.memApp : tok === 'CpuRing' ? pal.cpuUser : tok === 'GpuRing' ? pal.gpu : pal.diskWrite;
            cr.setLineWidth(0.9);
            setColor(cr, outline);
            cr.arc(x + 9, y + 11, 7.2, 0, Math.PI * 2);
            cr.stroke();
            drawRingGauge(cr, x + 9, y + 11, 5.4, 2.3, Math.max(0.06, frac), [0, 0, 0, 0], col);
            break;
        }
        case 'MemPagesDots':
        case 'DiskActivityDots':
        case 'NetActivityDots': {
            const topOn = tok === 'MemPagesDots'
                ? (snap.memory?.pageins_per_sec ?? 0) > 2
                : tok === 'DiskActivityDots'
                    ? (snap.disks?.activity?.read_bytes_per_sec ?? 0) > 1024
                    : (snap.network?.total_tx_bytes_per_sec ?? 0) > 512;
            const botOn = tok === 'MemPagesDots'
                ? (snap.memory?.pageouts_per_sec ?? 0) > 0.5
                : tok === 'DiskActivityDots'
                    ? (snap.disks?.activity?.write_bytes_per_sec ?? 0) > 1024
                    : (snap.network?.total_rx_bytes_per_sec ?? 0) > 512;
            const topCol = tok === 'MemPagesDots' ? pal.memApp : pal.netUp;
            const botCol = tok === 'MemPagesDots' ? pal.memWired : pal.netDown;
            cr.arc(x + 5.5, y + 7, 2.8, 0, Math.PI * 2);
            if (topOn) { setColor(cr, topCol); cr.fill(); } else { setColor(cr, outline); cr.setLineWidth(0.85); cr.stroke(); }
            cr.arc(x + 5.5, y + 15.2, 2.8, 0, Math.PI * 2);
            if (botOn) { setColor(cr, botCol); cr.fill(); } else { setColor(cr, outline); cr.setLineWidth(0.85); cr.stroke(); }
            break;
        }
        case 'NetBandwidth':
        case 'DiskActivityRW': {
            const up = tok === 'NetBandwidth'
                ? formatRate(snap.network?.total_tx_bytes_per_sec)
                : formatRate(snap.disks?.activity?.read_bytes_per_sec);
            const dn = tok === 'NetBandwidth'
                ? formatRate(snap.network?.total_rx_bytes_per_sec)
                : formatRate(snap.disks?.activity?.write_bytes_per_sec);
            cr.selectFontFace('Monospace', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
            cr.setFontSize(8.4);
            setColor(cr, textCol);
            cr.moveTo(x, y + 9.5);
            cr.showText(`${tok === 'NetBandwidth' ? '↑' : 'R'} ${up}`);
            cr.moveTo(x, y + 19.5);
            cr.showText(`${tok === 'NetBandwidth' ? '↓' : 'W'} ${dn}`);
            break;
        }
        case 'WeatherIcon': {
            setColor(cr, pal.sun);
            cr.arc(x + 9, y + 11, 5.2, 0, Math.PI * 2);
            cr.fill();
            break;
        }
        case 'WeatherTemp': {
            cr.selectFontFace('Monospace', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
            cr.setFontSize(10.6);
            setColor(cr, textCol);
            cr.moveTo(x + 1, y + 15);
            cr.showText(snap.weather?.available ? formatTemp(snap.weather.temp_c, cfg?.fahrenheit) : '--°');
            break;
        }
        case 'AstroPlanetIcon': {
            setColor(cr, textCol);
            cr.arc(x + 9, y + 11, 4.4, 0, Math.PI * 2);
            cr.fill();
            cr.setLineWidth(1.3);
            cr.moveTo(x + 2, y + 14.5);
            cr.lineTo(x + 16, y + 7.5);
            cr.stroke();
            break;
        }
        case 'TimeShort':
        case 'TimeAmPm':
        case 'TimeSeconds':
        case 'TimeDayTime':
        case 'TimeDateTime': {
            const now = new Date();
            const hh = now.getHours();
            const mm = String(now.getMinutes()).padStart(2, '0');
            const ss = String(now.getSeconds()).padStart(2, '0');
            const h12 = hh % 12 || 12;
            const ampm = hh >= 12 ? 'PM' : 'AM';
            const lbl = tok === 'TimeSeconds'
                ? `${String(hh).padStart(2, '0')}:${mm}:${ss}`
                : tok === 'TimeAmPm'
                    ? `${h12}:${mm} ${ampm}`
                    : `${h12}:${mm}`;
            cr.selectFontFace('Sans', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
            cr.setFontSize(11.2);
            setColor(cr, textCol);
            cr.moveTo(x + 2, y + 15.5);
            cr.showText(lbl);
            break;
        }
        case 'Spacer':
            break;
        default: {
            cr.selectFontFace('Monospace', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
            cr.setFontSize(10.0);
            setColor(cr, textCol);
            cr.moveTo(x + 1, y + 15);
            cr.showText(`${Math.round(cpuPct)}%`);
            break;
        }
        }
        x += tw + gap;
    }
}

export function storageCatColor(cat, pal) {
    const s = (cat || '').toLowerCase();
    if (s.includes('system') && !s.includes('data')) return [0.46, 0.56, 0.98, 1.0];
    if (s.includes('app')) return [0.24, 0.66, 1.0, 1.0];
    if (s.includes('dev') || s.includes('db')) return [0.72, 0.46, 0.98, 1.0];
    if (s.includes('doc')) return pal.good || [0.28, 0.84, 0.58, 1.0];
    if (s.includes('media')) return pal.cpuSys || [0.96, 0.42, 0.64, 1.0];
    if (s.includes('cache') || s.includes('temp')) return pal.warn || [0.98, 0.68, 0.26, 1.0];
    if (s.includes('archive')) return [0.30, 0.82, 0.90, 1.0];
    return [0.60, 0.66, 0.78, 1.0];
}

export function drawStorageBreakdownBar(cr, w, h, breakdown, pal) {
    roundRect(cr, 0, 0, w, h, 4);
    setColor(cr, pal.well);
    cr.fill();
    if (!breakdown || !breakdown.categories || !breakdown.total_bytes) return;
    let x = 2;
    const usableW = Math.max(10, w - 4);
    for (const cat of breakdown.categories) {
        const bw = Math.max(3, (cat.pct / 100) * usableW - 1.5);
        if (x + bw > w - 2) break;
        roundRect(cr, x, 2, bw, Math.max(4, h - 4), 2.5);
        setColor(cr, storageCatColor(cat.label, pal));
        cr.fill();
        x += bw + 1.5;
    }
}

export function drawStorageTreemap(cr, w, h, rects, pal, selectedPath = null) {
    roundRect(cr, 0, 0, w, h, 6);
    setColor(cr, pal.well);
    cr.fill();
    if (!rects || rects.length === 0) {
        cr.selectFontFace('Sans', Cairo.FontSlant.NORMAL, Cairo.FontWeight.NORMAL);
        cr.setFontSize(10);
        setColor(cr, pal.textMuted);
        cr.moveTo(w * 0.22, h * 0.52);
        cr.showText('Click Scan to map disk space');
        return;
    }
    for (const r of rects) {
        const rx = r.x * w + 1;
        const ry = r.y * h + 1;
        const rw = Math.max(2, r.w * w - 2);
        const rh = Math.max(2, r.h * h - 2);
        const isSel = selectedPath && r.path === selectedPath;
        const col = storageCatColor(r.category, pal);
        roundRect(cr, rx, ry, rw, rh, 3);
        cr.setSourceRGBA(col[0], col[1], col[2], isSel ? 0.96 : 0.72);
        cr.fillPreserve();
        cr.setSourceRGBA(1, 1, 1, isSel ? 0.96 : 0.24);
        cr.setLineWidth(isSel ? 1.8 : 0.7);
        cr.stroke();

        if (rw >= 44 && rh >= 22) {
            cr.save();
            cr.rectangle(rx + 2, ry + 2, rw - 4, rh - 4);
            cr.clip();
            cr.selectFontFace('Sans', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
            cr.setFontSize(8.8);
            cr.setSourceRGBA(1, 1, 1, 0.96);
            cr.moveTo(rx + 4, ry + 12);
            cr.showText((r.name || '').slice(0, Math.max(4, Math.floor((rw - 8) / 5.5))));
            if (rh >= 32) {
                cr.selectFontFace('Monospace', Cairo.FontSlant.NORMAL, Cairo.FontWeight.NORMAL);
                cr.setFontSize(8.0);
                cr.setSourceRGBA(1, 1, 1, 0.82);
                cr.moveTo(rx + 4, ry + 23);
                cr.showText(formatBytes(r.bytes));
            }
            cr.restore();
        }
    }
}

export function drawSankeyDiagram(cr, w, h, flows, pal, opts = {}) {
    roundRect(cr, 0, 0, w, h, 6);
    setColor(cr, pal.well);
    cr.fill();
    if (!flows || flows.length === 0) {
        cr.selectFontFace('Sans', Cairo.FontSlant.NORMAL, Cairo.FontWeight.NORMAL);
        cr.setFontSize(10);
        setColor(cr, pal.textMuted);
        cr.moveTo(w * 0.20, h * 0.52);
        cr.showText(opts.emptyMsg || 'Click Scan to map live flows');
        return null;
    }

    const tagCol = tag => {
        if (tag === 'LISTEN' || tag === 'HTTPS') return pal.good || [0.28, 0.86, 0.56, 1];
        if (tag === 'ESTABLISHED' || tag === 'LAN' || tag === 'HTTP') return pal.cpuUser || [0.40, 0.56, 1.0, 1];
        if (tag === 'UDP' || tag === 'Database' || tag === 'SSH') return pal.warn || [0.98, 0.70, 0.26, 1];
        if (tag === 'LOCK') return pal.crit || [0.96, 0.34, 0.46, 1];
        if (tag === 'DNS') return pal.accent || [0.66, 0.54, 0.98, 1];
        if (tag === 'RX') return pal.netDown || [0.28, 0.86, 0.56, 1];
        if (tag === 'TX') return pal.netUp || [0.98, 0.62, 0.28, 1];
        return pal.accent || [0.66, 0.54, 0.98, 1];
    };

    const wide = w >= 380;
    const maxNodes = opts.maxNodes || (wide ? 10 : 7);
    const lChars = opts.leftChars || (wide ? 19 : 12);
    const rChars = opts.rightChars || (wide ? 21 : 13);

    const lMap = new Map();
    for (const f of flows) lMap.set(f.source, (lMap.get(f.source) || 0) + Math.max(1, f.weight));
    const leftNodes = [...lMap.entries()].sort((a, b) => b[1] - a[1]).slice(0, maxNodes);
    const lSet = new Set(leftNodes.map(x => x[0]));

    let active = flows.filter(f => lSet.has(f.source));
    const rMap = new Map();
    for (const f of active) rMap.set(f.target, (rMap.get(f.target) || 0) + Math.max(1, f.weight));
    const rightNodes = [...rMap.entries()].sort((a, b) => b[1] - a[1]).slice(0, maxNodes);
    const rSet = new Set(rightNodes.map(x => x[0]));
    active = active.filter(f => rSet.has(f.target));
    if (active.length === 0) return null;

    const lIdx = new Map(leftNodes.map((x, i) => [x[0], i]));
    const rIdx = new Map(rightNodes.map((x, i) => [x[0], i]));
    const padY = 8;
    const gap = 5;
    const availH = Math.max(30, h - padY * 2);

    const layoutCol = nodes => {
        const usable = Math.max(14, availH - gap * Math.max(0, nodes.length - 1));
        const tot = Math.max(1, nodes.reduce((s, x) => s + x[1], 0));
        let hs = nodes.map(x => Math.max(11, (x[1] / tot) * usable));
        const sum = hs.reduce((a, b) => a + b, 0);
        if (sum > usable) hs = hs.map(v => v * usable / sum);
        let cur = padY;
        return hs.map(v => {
            const p = [cur, cur + v];
            cur += v + gap;
            return p;
        });
    };

    const lPos = layoutCol(leftNodes);
    const rPos = layoutCol(rightNodes);
    const lCur = lPos.map(p => p[0]);
    const rCur = rPos.map(p => p[0]);

    const barW = wide ? 6 : 5;
    const lBarX = wide ? 128 : 88;
    const rBarX = w - (wide ? 138 : 98);
    const x0 = lBarX + barW + 1;
    const x1 = rBarX - 1;
    const mx = (x0 + x1) * 0.5;

    let hoveredNode = null;
    if (opts.hoverPos) {
        const [hx, hy] = opts.hoverPos;
        if (hx <= lBarX + barW + 14) {
            for (let i = 0; i < leftNodes.length; i++) {
                if (hy >= lPos[i][0] - 2 && hy <= lPos[i][1] + 2) {
                    hoveredNode = {isLeft: true, name: leftNodes[i][0], wt: leftNodes[i][1]};
                    break;
                }
            }
        } else if (hx >= rBarX - 14) {
            for (let i = 0; i < rightNodes.length; i++) {
                if (hy >= rPos[i][0] - 2 && hy <= rPos[i][1] + 2) {
                    hoveredNode = {isLeft: false, name: rightNodes[i][0], wt: rightNodes[i][1]};
                    break;
                }
            }
        }
    }

    for (const f of active) {
        const li = lIdx.get(f.source);
        const ri = rIdx.get(f.target);
        if (li === undefined || ri === undefined) continue;
        const wt = Math.max(1, f.weight);
        const lSpan = (lPos[li][1] - lPos[li][0]) * (wt / Math.max(1, leftNodes[li][1]));
        const rSpan = (rPos[ri][1] - rPos[ri][0]) * (wt / Math.max(1, rightNodes[ri][1]));
        const y0t = lCur[li];
        const y0b = Math.min(lPos[li][1], y0t + lSpan);
        lCur[li] = y0b;
        const y1t = rCur[ri];
        const y1b = Math.min(rPos[ri][1], y1t + rSpan);
        rCur[ri] = y1b;
        const col = tagCol(f.tag);
        const dim = hoveredNode && (hoveredNode.isLeft ? f.source !== hoveredNode.name : f.target !== hoveredNode.name);

        cr.newPath();
        cr.moveTo(x0, y0t);
        cr.curveTo(mx, y0t, mx, y1t, x1, y1t);
        cr.lineTo(x1, y1b);
        cr.curveTo(mx, y1b, mx, y0b, x0, y0b);
        cr.closePath();
        cr.setSourceRGBA(col[0], col[1], col[2], dim ? 0.12 : 0.44);
        cr.fill();

        cr.newPath();
        cr.moveTo(x0, y0t);
        cr.curveTo(mx, y0t, mx, y1t, x1, y1t);
        cr.setSourceRGBA(col[0], col[1], col[2], dim ? 0.22 : 0.85);
        cr.setLineWidth(0.9);
        cr.stroke();
    }

    const nodePalette = [pal.cpuUser, pal.good, pal.accent, pal.warn, pal.cpuSys];
    for (let i = 0; i < leftNodes.length; i++) {
        const [yt, yb] = lPos[i];
        const dim = hoveredNode && hoveredNode.isLeft && hoveredNode.name !== leftNodes[i][0];
        const nc = nodePalette[i % nodePalette.length];
        roundRect(cr, lBarX, yt, barW, Math.max(4, yb - yt), 2);
        cr.setSourceRGBA(nc[0], nc[1], nc[2], dim ? 0.32 : 1.0);
        cr.fill();
        cr.selectFontFace('Sans', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
        cr.setFontSize(wide ? 8.8 : 8.4);
        setColor(cr, dim ? pal.textMuted : pal.textPrimary);
        const lbl = leftNodes[i][0].slice(0, lChars);
        cr.moveTo(4, (yt + yb) * 0.5 + 3);
        cr.showText(lbl);
    }
    for (let i = 0; i < rightNodes.length; i++) {
        const [yt, yb] = rPos[i];
        const first = active.find(f => f.target === rightNodes[i][0]);
        const dim = hoveredNode && !hoveredNode.isLeft && hoveredNode.name !== rightNodes[i][0];
        const tc = tagCol(first?.tag);
        roundRect(cr, rBarX, yt, barW, Math.max(4, yb - yt), 2);
        cr.setSourceRGBA(tc[0], tc[1], tc[2], dim ? 0.32 : 1.0);
        cr.fill();
        cr.selectFontFace('Monospace', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
        cr.setFontSize(wide ? 8.4 : 8.0);
        setColor(cr, dim ? pal.textMuted : pal.textPrimary);
        const lbl = rightNodes[i][0].slice(0, rChars);
        cr.moveTo(rBarX + barW + 4, (yt + yb) * 0.5 + 3);
        cr.showText(lbl);
    }

    if (!hoveredNode) return null;
    const peers = active
        .filter(f => hoveredNode.isLeft ? f.source === hoveredNode.name : f.target === hoveredNode.name)
        .slice(0, 3)
        .map(f => hoveredNode.isLeft ? `${f.target} (${f.tag})` : `${f.source} (${f.tag})`);
    return `${hoveredNode.name} ${hoveredNode.isLeft ? '→' : '←'} ${peers.join(', ')} · wt ${hoveredNode.wt}`;
}

const WORLD_COASTLINES = [
    // North & Central America
    [[-166,60],[-162,70],[-140,70],[-124,69],[-104,69],[-94,63],[-82,63],[-78,53],[-64,59],[-55,52],[-60,46],[-66,44],[-70,42],[-74,40],[-76,35],[-81,31],[-80,25],[-82,25],[-83,29],[-89,30],[-97,26],[-97,21],[-95,18],[-90,21],[-87,21],[-88,16],[-83,15],[-83,10],[-78,8],[-80,9],[-85,10],[-89,13],[-93,15],[-100,17],[-105,20],[-109,24],[-112,24],[-111,29],[-117,32],[-121,35],[-124,41],[-124,48],[-130,54],[-138,59],[-151,60],[-160,56]],
    // Greenland
    [[-52,60],[-42,60],[-34,68],[-22,71],[-18,79],[-28,83],[-48,83],[-68,77],[-56,68]],
    // Cuba / Caribbean
    [[-84,22],[-79,23],[-74,20],[-77,20],[-82,22]],
    // South America
    [[-78,9],[-74,11],[-70,12],[-62,10],[-52,4],[-48,0],[-35,-6],[-38,-14],[-41,-22],[-48,-26],[-54,-34],[-58,-38],[-65,-43],[-68,-55],[-74,-52],[-75,-46],[-72,-35],[-71,-18],[-77,-12],[-81,-5],[-80,1],[-78,4]],
    // Iceland
    [[-24,64],[-14,64],[-14,66],[-23,66]],
    // UK & Ireland
    [[-6,50],[2,51],[1,53],[-2,56],[-2,58],[-6,58],[-6,54],[-5,51]],
    [[-10,52],[-6,52],[-6,55],[-9,55]],
    // Europe
    [[-9,37],[-9,43],[-2,43],[-4,48],[2,51],[8,54],[10,58],[5,61],[11,65],[18,70],[30,70],[42,66],[48,56],[40,47],[31,46],[29,41],[24,38],[22,37],[20,40],[14,45],[16,40],[18,40],[15,38],[12,42],[9,44],[5,43],[0,39],[-5,36]],
    // Africa
    [[-17,15],[-16,21],[-12,28],[-6,35],[3,37],[10,37],[11,33],[20,32],[32,31],[34,27],[43,12],[51,11],[45,2],[41,-2],[40,-15],[35,-24],[31,-30],[20,-35],[18,-33],[14,-22],[12,-6],[9,4],[2,6],[-8,5],[-15,11]],
    // Madagascar
    [[44,-25],[47,-25],[50,-14],[48,-12],[44,-20]],
    // Asia
    [[27,40],[36,41],[42,42],[48,45],[50,55],[60,64],[70,72],[105,76],[142,72],[175,66],[168,60],[162,55],[155,51],[141,53],[136,44],[130,40],[129,35],[126,37],[122,39],[119,34],[122,31],[120,23],[110,20],[108,12],[103,1],[100,8],[98,16],[94,16],[88,22],[80,10],[77,8],[72,21],[67,25],[56,26],[59,22],[52,16],[44,13],[36,28],[35,36]],
    // Japan
    [[130,31],[135,34],[140,35],[141,41],[145,44],[141,45],[139,40],[136,36],[131,34]],
    // Indonesia / Borneo / New Guinea
    [[96,5],[105,-6],[106,-7],[98,0]],
    [[109,1],[118,5],[118,-3],[111,-3]],
    [[132,-2],[141,-3],[148,-9],[144,-9],[136,-5]],
    // Australia
    [[114,-22],[122,-17],[130,-12],[136,-12],[137,-15],[142,-11],[146,-18],[153,-27],[150,-37],[141,-38],[136,-35],[129,-32],[122,-34],[115,-34]],
    // New Zealand
    [[167,-46],[171,-44],[174,-41],[178,-37],[173,-35],[172,-40],[168,-44]],
];

export function drawGeoRouteMap(cr, w, h, pins, pal, opts = {}) {
    const isLight = pal.cls === 'ostat-theme-light';
    cr.save();
    roundRect(cr, 0, 0, w, h, 8);
    cr.clip();

    // Ocean vertical gradient
    const bg = new Cairo.LinearGradient(0, 0, 0, h);
    if (isLight) {
        bg.addColorStopRGBA(0, 0.82, 0.89, 0.98, 0.94);
        bg.addColorStopRGBA(1, 0.75, 0.84, 0.96, 0.94);
    } else {
        bg.addColorStopRGBA(0, 0.04, 0.07, 0.16, 0.96);
        bg.addColorStopRGBA(1, 0.06, 0.10, 0.22, 0.96);
    }
    cr.setSource(bg);
    cr.rectangle(0, 0, w, h);
    cr.fill();

    const list = pins || [];
    let minLon = -180, maxLon = 180, minLat = -58, maxLat = 78;
    if (!opts.globalView && list.length === 1) {
        const p = list[0];
        minLon = Math.max(-180, p.lon - 38);
        maxLon = Math.min(180, p.lon + 38);
        minLat = Math.max(-58, p.lat - 20);
        maxLat = Math.min(78, p.lat + 20);
    } else if (!opts.globalView && list.length > 1) {
        const lons = list.map(p => p.lon);
        const lats = list.map(p => p.lat);
        const lo0 = Math.min(...lons), lo1 = Math.max(...lons);
        const la0 = Math.min(...lats), la1 = Math.max(...lats);
        const dLo = Math.max(24, (lo1 - lo0) * 0.28);
        const dLa = Math.max(14, (la1 - la0) * 0.32);
        minLon = Math.max(-180, lo0 - dLo);
        maxLon = Math.min(180, lo1 + dLo);
        minLat = Math.max(-58, la0 - dLa);
        maxLat = Math.min(78, la1 + dLa);
        if ((maxLon - minLon) < (maxLat - minLat) * 1.65) {
            const pad = ((maxLat - minLat) * 1.65 - (maxLon - minLon)) * 0.5;
            minLon = Math.max(-180, minLon - pad);
            maxLon = Math.min(180, maxLon + pad);
        }
    }

    const lonSpan = Math.max(1, maxLon - minLon);
    const latSpan = Math.max(1, maxLat - minLat);
    const proj = (lat, lon) => [
        ((lon - minLon) / lonSpan) * w,
        ((maxLat - lat) / latSpan) * h,
    ];

    // Subtle lat/lon graticule
    cr.setLineWidth(0.6);
    cr.setSourceRGBA(isLight ? 0.28 : 1, isLight ? 0.39 : 1, isLight ? 0.59 : 1, isLight ? 0.14 : 0.065);
    for (let lo = -150; lo <= 180; lo += 30) {
        if (lo >= minLon && lo <= maxLon) {
            const [gx] = proj(0, lo);
            cr.moveTo(gx, 0);
            cr.lineTo(gx, h);
        }
    }
    for (let la = -60; la <= 75; la += 15) {
        if (la >= minLat && la <= maxLat) {
            const [, gy] = proj(la, 0);
            cr.moveTo(0, gy);
            cr.lineTo(w, gy);
        }
    }
    cr.stroke();

    // Vector world coastline polygons
    const landFill = isLight ? [0.60, 0.72, 0.89, 0.72] : [0.15, 0.23, 0.40, 0.88];
    const landStroke = isLight ? [0.35, 0.50, 0.72, 0.70] : [0.36, 0.52, 0.82, 0.55];
    for (const poly of WORLD_COASTLINES) {
        cr.newPath();
        for (let i = 0; i < poly.length; i++) {
            const [px, py] = proj(poly[i][1], poly[i][0]);
            if (i === 0) cr.moveTo(px, py); else cr.lineTo(px, py);
        }
        cr.closePath();
        setColor(cr, landFill);
        cr.fillPreserve();
        setColor(cr, landStroke);
        cr.setLineWidth(0.95);
        cr.setLineJoin(Cairo.LineJoin.ROUND);
        cr.stroke();
    }

    // Glowing curved geodesic route arcs
    const pts = list.map(p => [...proj(p.lat, p.lon), p.label || '']);
    if (pts.length > 1) {
        cr.setLineCap(Cairo.LineCap.ROUND);
        for (let i = 0; i < pts.length - 1; i++) {
            const [x0, y0] = pts[i];
            const [x1, y1] = pts[i + 1];
            const dist = Math.hypot(x1 - x0, y1 - y0);
            if (dist < 2) continue;
            const mx = (x0 + x1) * 0.5;
            const my = (y0 + y1) * 0.5 - Math.min(36, dist * 0.22);
            cr.setSourceRGBA(0.22, 0.78, 0.91, 0.28);
            cr.setLineWidth(4.5);
            cr.moveTo(x0, y0);
            cr.curveTo(mx, my, mx, my, x1, y1);
            cr.stroke();
            setColor(cr, pal.good || [0.28, 0.86, 0.56, 0.95]);
            cr.setLineWidth(1.8);
            cr.moveTo(x0, y0);
            cr.curveTo(mx, my, mx, my, x1, y1);
            cr.stroke();
        }
    }

    // Multi-ring GPS pins + crisp dark-glass label pill
    for (let i = 0; i < pts.length; i++) {
        const [px, py, lbl] = pts[i];
        const col = i === pts.length - 1
            ? (pal.good || [0.28, 0.86, 0.56, 1])
            : (i === 0 ? [0.22, 0.78, 0.91, 1] : (pal.accent || [0.4, 0.56, 1.0, 1]));
        const isKey = i === 0 || i === pts.length - 1;
        cr.setSourceRGBA(col[0], col[1], col[2], 0.22);
        cr.arc(px, py, isKey ? 10 : 6.5, 0, Math.PI * 2);
        cr.fill();
        cr.setSourceRGBA(col[0], col[1], col[2], 0.44);
        cr.arc(px, py, isKey ? 6.2 : 4.2, 0, Math.PI * 2);
        cr.fill();
        cr.setSourceRGBA(1, 1, 1, 0.96);
        cr.arc(px, py, isKey ? 3.8 : 2.8, 0, Math.PI * 2);
        cr.fill();
        cr.setSourceRGBA(col[0], col[1], col[2], 1.0);
        cr.arc(px, py, isKey ? 2.4 : 1.8, 0, Math.PI * 2);
        cr.fill();

        if (isKey && lbl) {
            const text = String(lbl).slice(0, 18);
            cr.selectFontFace('Monospace', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
            cr.setFontSize(8.0);
            const ext = cr.textExtents(text);
            const pillW = ext.width + 10;
            const pillH = 14;
            const lx = Math.max(4, Math.min(w - pillW - 4, px + 8));
            const ly = Math.max(4, Math.min(h - pillH - 4, py - pillH * 0.5));
            roundRect(cr, lx, ly, pillW, pillH, 4);
            cr.setSourceRGBA(0.05, 0.08, 0.16, 0.86);
            cr.fill();
            roundRect(cr, lx, ly, pillW, pillH, 4);
            cr.setSourceRGBA(col[0], col[1], col[2], 0.65);
            cr.setLineWidth(0.75);
            cr.stroke();
            cr.setSourceRGBA(1, 1, 1, 0.96);
            cr.moveTo(lx + 5, ly + 10);
            cr.showText(text);
        }
    }

    // Subtle crisp inner map border
    roundRect(cr, 0.5, 0.5, w - 1, h - 1, 8);
    setColor(cr, pal.outline || [1, 1, 1, 0.16]);
    cr.setLineWidth(0.9);
    cr.stroke();
    cr.restore();
}

export function drawProgressBar(cr, w, h, frac, accent, leftLabel, rightLabel, animTick, pal) {
    const col = accent || pal.accent || [0.40, 0.56, 1.0, 1.0];
    // Crisp vector rotating arc spinner (zero Unicode font dependency!)
    const ang = ((animTick || 0) % 16) * (Math.PI * 2 / 16);
    cr.save();
    cr.setLineWidth(1.6);
    cr.setLineCap(Cairo.LineCap.ROUND);
    setColor(cr, pal.well || [0.08, 0.10, 0.16, 0.72]);
    cr.arc(6.5, 7.5, 4.2, 0, Math.PI * 2);
    cr.stroke();
    setColor(cr, col);
    cr.arc(6.5, 7.5, 4.2, ang, ang + Math.PI * 1.35);
    cr.stroke();
    cr.restore();

    cr.selectFontFace('Sans', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
    cr.setFontSize(8.6);
    setColor(cr, pal.text || pal.textPrimary);
    cr.moveTo(15, 11);
    cr.showText(String(leftLabel || 'Working...').slice(0, 38));

    if (rightLabel) {
        cr.selectFontFace('Monospace', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
        cr.setFontSize(8.3);
        const ext = cr.textExtents(String(rightLabel));
        setColor(cr, col);
        cr.moveTo(Math.max(15, w - ext.width - 2), 11);
        cr.showText(String(rightLabel));
    }

    const barH = 7;
    const barY = Math.max(17, h - barH - 2);
    const r = barH * 0.5;
    roundRect(cr, 0, barY, w, barH, r);
    setColor(cr, pal.well || [0.08, 0.10, 0.16, 0.72]);
    cr.fill();
    roundRect(cr, 0.4, barY + 0.4, w - 0.8, barH - 0.8, r);
    setColor(cr, pal.outline || [1, 1, 1, 0.18]);
    cr.setLineWidth(0.6);
    cr.stroke();

    if (frac != null && Number.isFinite(frac)) {
        const clamped = Math.max(0.0, Math.min(1.0, frac));
        const fillW = Math.max(barH, w * clamped);
        const grad = new Cairo.LinearGradient(0, barY, fillW, barY);
        grad.addColorStopRGBA(0, col[0], col[1], col[2], 0.72);
        grad.addColorStopRGBA(1, col[0], col[1], col[2], 1.0);
        roundRect(cr, 0, barY, fillW, barH, r);
        cr.setSource(grad);
        cr.fill();
        if (fillW > 12) {
            cr.setSourceRGBA(1, 1, 1, 0.75);
            cr.arc(fillW - r, barY + r, 2.0, 0, Math.PI * 2);
            cr.fill();
        }
    } else {
        const segW = Math.max(30, w * 0.32);
        const phase = ((animTick || 0) % 24) / 12.0;
        const norm = phase <= 1.0 ? phase : 2.0 - phase;
        const eased = 0.5 - 0.5 * Math.cos(norm * Math.PI);
        const sx = eased * (w - segW);
        const grad = new Cairo.LinearGradient(sx, barY, sx + segW, barY);
        grad.addColorStopRGBA(0, col[0], col[1], col[2], 0.32);
        grad.addColorStopRGBA(0.6, col[0], col[1], col[2], 0.95);
        grad.addColorStopRGBA(1, col[0], col[1], col[2], 0.45);
        roundRect(cr, sx, barY, segW, barH, r);
        cr.setSource(grad);
        cr.fill();
    }
}

export function drawHealthScoreRing(cr, w, h, score, status, pal) {
    const cx = w * 0.5;
    const cy = h * 0.5;
    const r = Math.min(w, h) * 0.41;
    const col = status === 'Critical'
        ? (pal.crit || [0.96, 0.34, 0.46, 1])
        : (status === 'Elevated' ? (pal.warn || [0.98, 0.70, 0.26, 1]) : (pal.good || [0.28, 0.86, 0.56, 1]));
    drawRingGauge(cr, cx, cy, r, 5.2, Math.max(0.04, Math.min(1, (score || 0) / 100)), pal.well, col);
    cr.selectFontFace('Monospace', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
    cr.setFontSize(13.0);
    const sText = `${Math.round(score || 0)}`;
    const se = cr.textExtents(sText);
    setColor(cr, pal.text);
    cr.moveTo(cx - se.width * 0.5 - xBearingOf(se), cy + 3);
    cr.showText(sText);

    cr.setFontSize(7.4);
    const sub = '/100';
    const sube = cr.textExtents(sub);
    setColor(cr, pal.muted);
    cr.moveTo(cx - sube.width * 0.5 - xBearingOf(sube), cy + 13);
    cr.showText(sub);
}

export function drawDualSpeedometers(cr, w, h, left, right, centerBadge, badgeCol, pal) {
    const cy = h * 0.5;
    const r = Math.min(36, h * 0.40);
    const cxL = w * 0.24;
    const cxR = w * 0.76;

    const drawOne = (cx, cfg) => {
        drawRingGauge(cr, cx, cy, r, 6.2, Math.max(0.03, Math.min(1, cfg.frac || 0)), pal.well, cfg.col);
        cr.selectFontFace('Sans', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
        cr.setFontSize(8.0);
        const te = cr.textExtents(cfg.title);
        setColor(cr, cfg.col);
        cr.moveTo(cx - te.width * 0.5 - xBearingOf(te), cy - 11);
        cr.showText(cfg.title);

        cr.selectFontFace('Monospace', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
        cr.setFontSize(14.0);
        const ve = cr.textExtents(cfg.value);
        setColor(cr, pal.text);
        cr.moveTo(cx - ve.width * 0.5 - xBearingOf(ve), cy + 5);
        cr.showText(cfg.value);

        cr.selectFontFace('Sans', Cairo.FontSlant.NORMAL, Cairo.FontWeight.NORMAL);
        cr.setFontSize(7.8);
        const ue = cr.textExtents(cfg.unit);
        setColor(cr, pal.muted);
        cr.moveTo(cx - ue.width * 0.5 - xBearingOf(ue), cy + 17);
        cr.showText(cfg.unit);
    };

    drawOne(cxL, left);
    drawOne(cxR, right);

    if (centerBadge) {
        const bcol = badgeCol || pal.accent;
        const bw = 48;
        const bh = 22;
        const bx = w * 0.5 - bw * 0.5;
        const by = cy - bh * 0.5;
        roundRect(cr, bx, by, bw, bh, bh * 0.5);
        cr.setSourceRGBA(bcol[0], bcol[1], bcol[2], 0.20);
        cr.fill();
        roundRect(cr, bx, by, bw, bh, bh * 0.5);
        cr.setSourceRGBA(bcol[0], bcol[1], bcol[2], 0.65);
        cr.setLineWidth(0.9);
        cr.stroke();
        cr.selectFontFace('Monospace', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
        cr.setFontSize(9.5);
        const be = cr.textExtents(centerBadge);
        setColor(cr, bcol);
        cr.moveTo(w * 0.5 - be.width * 0.5 - xBearingOf(be), cy + 3.5);
        cr.showText(centerBadge);
    }
}

export function drawDualAreaChart(cr, w, h, seriesA, colA, seriesB, colB, pal, emptyText) {
    roundRect(cr, 0, 0, w, h, 7);
    setColor(cr, pal.well);
    cr.fill();
    roundRect(cr, 0.4, 0.4, w - 0.8, h - 0.8, 7);
    setColor(cr, pal.border || [1, 1, 1, 0.14]);
    cr.setLineWidth(0.6);
    cr.stroke();

    const a = seriesA || [];
    const b = seriesB || [];
    if (a.length === 0 && b.length === 0) {
        cr.selectFontFace('Sans', Cairo.FontSlant.NORMAL, Cairo.FontWeight.NORMAL);
        cr.setFontSize(8.4);
        const msg = emptyText || 'Click Start to plot live throughput';
        const me = cr.textExtents(msg);
        setColor(cr, pal.textMuted);
        cr.moveTo(Math.max(8, (w - me.width) * 0.5), h * 0.54);
        cr.showText(msg);
        return;
    }

    const pmax = Math.max(10, ...a, ...b) * 1.15;
    const plotSeries = (vals, col, alphaTop) => {
        if (vals.length === 0) return;
        const pts = vals.length === 1
            ? [[2, h - 2 - (vals[0] / pmax) * (h - 6)], [w - 2, h - 2 - (vals[0] / pmax) * (h - 6)]]
            : vals.map((v, i) => [
                2 + (i / (vals.length - 1)) * (w - 4),
                h - 2 - Math.max(0.02, Math.min(1, v / pmax)) * (h - 6),
            ]);
        cr.save();
        roundRect(cr, 1, 1, w - 2, h - 2, 6);
        cr.clip();
        cr.newPath();
        cr.moveTo(pts[0][0], h);
        cr.lineTo(pts[0][0], pts[0][1]);
        for (let i = 1; i < pts.length; i++) {
            const mx = (pts[i - 1][0] + pts[i][0]) * 0.5;
            const my = (pts[i - 1][1] + pts[i][1]) * 0.5;
            cr.curveTo(pts[i - 1][0], pts[i - 1][1], mx, my, mx, my);
        }
        const last = pts[pts.length - 1];
        cr.lineTo(last[0], last[1]);
        cr.lineTo(last[0], h);
        cr.closePath();
        const grad = new Cairo.LinearGradient(0, 0, 0, h);
        grad.addColorStopRGBA(0, col[0], col[1], col[2], alphaTop);
        grad.addColorStopRGBA(1, col[0], col[1], col[2], 0.03);
        cr.setSource(grad);
        cr.fill();

        cr.newPath();
        cr.moveTo(pts[0][0], pts[0][1]);
        for (let i = 1; i < pts.length; i++) {
            const mx = (pts[i - 1][0] + pts[i][0]) * 0.5;
            const my = (pts[i - 1][1] + pts[i][1]) * 0.5;
            cr.curveTo(pts[i - 1][0], pts[i - 1][1], mx, my, mx, my);
        }
        cr.lineTo(last[0], last[1]);
        cr.setSourceRGBA(col[0], col[1], col[2], 0.96);
        cr.setLineWidth(1.8);
        cr.stroke();
        cr.restore();
    };

    plotSeries(a, colA, 0.34);
    plotSeries(b, colB, 0.26);

    const peakLbl = pmax >= 1000 ? `Peak ${(pmax / 1000).toFixed(1)} Gbps` : `Peak ${Math.round(pmax)} Mbps`;
    cr.selectFontFace('Monospace', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
    cr.setFontSize(7.8);
    const pe = cr.textExtents(peakLbl);
    const bw = pe.width + 10;
    const bh = 14;
    const bx = w - bw - 5;
    const by = h - bh - 5;
    roundRect(cr, bx, by, bw, bh, 4);
    cr.setSourceRGBA(0.05, 0.07, 0.12, 0.78);
    cr.fill();
    setColor(cr, pal.textPrimary);
    cr.moveTo(bx + 5, by + 10.2);
    cr.showText(peakLbl);
}

export function drawPingRttBars(cr, w, h, samples, pal) {
    roundRect(cr, 0, 0, w, h, 6);
    setColor(cr, pal.well);
    cr.fill();
    if (!samples || samples.length === 0) return;
    const show = samples.slice(-24);
    const mx = Math.max(1.0, ...show);
    const bw = Math.max(4, ((w - 12) / Math.max(1, show.length)) - 3);
    for (let i = 0; i < show.length; i++) {
        const ms = show[i];
        const bx = 6 + i * (bw + 3);
        const bh = Math.max(4, (ms / mx) * (h - 12));
        const col = ms < 40 ? pal.good : (ms < 120 ? pal.accent : pal.warn);
        roundRect(cr, bx, h - 4 - bh, bw, bh, 2.5);
        setColor(cr, col);
        cr.fill();
    }
}
