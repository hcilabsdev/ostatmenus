// Shared Cairo 2D Liquid Glass renderer for GNOME Shell (1:1 parity with macOS CoreGraphics)
import Cairo from 'cairo';

export const PALETTES = {
    LiquidGlassDark: {
        isLight: false,
        cls: 'ostat-theme-dark',
        text: [0.98, 0.99, 1.0, 0.98],
        muted: [0.68, 0.74, 0.88, 0.78],
        outline: [0.82, 0.88, 1.0, 0.38],
        well: [0.02, 0.03, 0.06, 0.48],
        grid: [1.0, 1.0, 1.0, 0.09],
        accent: [0.42, 0.56, 1.0, 1.0],
        cpuUser: [0.40, 0.56, 1.0, 1.0],
        cpuSys: [0.92, 0.40, 0.62, 1.0],
        pcore: [0.92, 0.40, 0.62, 1.0],
        ecore: [0.40, 0.56, 1.0, 1.0],
        gpu: [0.42, 0.56, 1.0, 1.0],
        memApp: [0.40, 0.56, 1.0, 1.0],
        memWired: [0.92, 0.40, 0.62, 1.0],
        memComp: [0.96, 0.80, 0.28, 1.0],
        diskRead: [0.92, 0.40, 0.62, 1.0],
        diskWrite: [0.40, 0.56, 1.0, 1.0],
        netUp: [0.92, 0.40, 0.62, 1.0],
        netDown: [0.40, 0.56, 1.0, 1.0],
        good: [0.32, 0.86, 0.54, 1.0],
        warn: [0.96, 0.78, 0.24, 1.0],
        crit: [0.96, 0.34, 0.44, 1.0],
        sun: [0.99, 0.82, 0.30, 1.0],
    },
    LiquidGlassLight: {
        isLight: true,
        cls: 'ostat-theme-light',
        text: [0.09, 0.11, 0.16, 0.96],
        muted: [0.32, 0.38, 0.48, 0.82],
        outline: [0.12, 0.16, 0.24, 0.34],
        well: [0.82, 0.87, 0.95, 0.48],
        grid: [0.08, 0.12, 0.20, 0.10],
        accent: [0.02, 0.52, 0.84, 1.0],
        cpuUser: [0.02, 0.52, 0.84, 1.0],
        cpuSys: [0.88, 0.22, 0.38, 1.0],
        pcore: [0.88, 0.22, 0.38, 1.0],
        ecore: [0.02, 0.52, 0.84, 1.0],
        gpu: [0.49, 0.24, 0.93, 1.0],
        memApp: [0.02, 0.52, 0.84, 1.0],
        memWired: [0.88, 0.22, 0.38, 1.0],
        memComp: [0.85, 0.52, 0.04, 1.0],
        diskRead: [0.88, 0.24, 0.40, 1.0],
        diskWrite: [0.02, 0.52, 0.84, 1.0],
        netUp: [0.88, 0.28, 0.38, 1.0],
        netDown: [0.02, 0.52, 0.84, 1.0],
        good: [0.05, 0.65, 0.46, 1.0],
        warn: [0.85, 0.50, 0.04, 1.0],
        crit: [0.86, 0.18, 0.26, 1.0],
        sun: [0.92, 0.58, 0.04, 1.0],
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
    return PALETTES[themeId] || PALETTES.LiquidGlassDark;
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

export function drawStackedHistogram(cr, w, h, series, pal, maxBars = 56, hoverIdx = -1) {
    roundedRect(cr, 0, 0, w, h, 5);
    setColor(cr, pal.well);
    cr.fill();

    // Subtle gridlines
    cr.setLineWidth(0.6);
    setColor(cr, pal.grid);
    for (const f of [0.33, 0.66]) {
        const gy = h * (1 - f);
        cr.moveTo(2, gy);
        cr.lineTo(w - 2, gy);
        cr.stroke();
    }

    const slice = (series || []).slice(-maxBars);
    const pad = 4;
    const innerW = w - pad * 2;
    const innerH = h - 6;
    const slotW = innerW / maxBars;
    const bw = Math.max(1.5, slotW - 1.1);
    const offset = maxBars - slice.length;

    for (let i = 0; i < slice.length; i++) {
        const [u, s] = slice[i];
        const x = pad + (offset + i) * slotW;
        const uh = Math.min(1, Math.max(0, u / 100)) * innerH;
        const sh = Math.min(1 - uh / innerH, Math.max(0, s / 100)) * innerH;
        if (uh > 0.5) {
            setColor(cr, pal.cpuUser);
            cr.rectangle(x, h - 3 - uh, bw, uh);
            cr.fill();
        }
        if (sh > 0.5) {
            setColor(cr, pal.cpuSys);
            cr.rectangle(x, h - 3 - uh - sh, bw, sh);
            cr.fill();
        }
        if (i === hoverIdx) {
            setColor(cr, pal.accent);
            cr.setLineWidth(1.1);
            cr.moveTo(x + bw * 0.5, 2);
            cr.lineTo(x + bw * 0.5, h - 2);
            cr.stroke();
        }
    }
}

export function drawCenteredWaveform(cr, w, h, series, topCol, botCol, pal, maxBars = 56, hoverIdx = -1) {
    roundedRect(cr, 0, 0, w, h, 5);
    setColor(cr, pal.well);
    cr.fill();

    const midY = h * 0.5;
    cr.setLineWidth(0.7);
    setColor(cr, pal.grid, 1.5);
    cr.moveTo(2, midY);
    cr.lineTo(w - 2, midY);
    cr.stroke();

    const slice = (series || []).slice(-maxBars);
    let peak = 16384;
    for (const [a, b] of slice) {
        if (a > peak) peak = a;
        if (b > peak) peak = b;
    }

    const pad = 4;
    const slotW = (w - pad * 2) / maxBars;
    const bw = Math.max(1.5, slotW - 1.1);
    const halfH = midY - 3;
    const offset = maxBars - slice.length;

    for (let i = 0; i < slice.length; i++) {
        const [topVal, botVal] = slice[i];
        const x = pad + (offset + i) * slotW;
        const th = Math.min(1, topVal / peak) * halfH;
        const bh = Math.min(1, botVal / peak) * halfH;
        if (th > 0.5) {
            setColor(cr, topCol);
            cr.rectangle(x, midY - th, bw, th);
            cr.fill();
        }
        if (bh > 0.5) {
            setColor(cr, botCol);
            cr.rectangle(x, midY, bw, bh);
            cr.fill();
        }
        if (i === hoverIdx) {
            setColor(cr, pal.accent);
            cr.setLineWidth(1.1);
            cr.moveTo(x + bw * 0.5, 2);
            cr.lineTo(x + bw * 0.5, h - 2);
            cr.stroke();
        }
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
