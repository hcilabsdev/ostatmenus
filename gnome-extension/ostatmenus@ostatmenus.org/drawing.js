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

export function drawStorageTreemap(cr, w, h, rects, pal) {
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
        const col = storageCatColor(r.category, pal);
        roundRect(cr, rx, ry, rw, rh, 3);
        cr.setSourceRGBA(col[0], col[1], col[2], 0.72);
        cr.fillPreserve();
        cr.setSourceRGBA(1, 1, 1, 0.24);
        cr.setLineWidth(0.7);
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

export function drawSankeyDiagram(cr, w, h, flows, pal) {
    roundRect(cr, 0, 0, w, h, 6);
    setColor(cr, pal.well);
    cr.fill();
    if (!flows || flows.length === 0) {
        cr.selectFontFace('Sans', Cairo.FontSlant.NORMAL, Cairo.FontWeight.NORMAL);
        cr.setFontSize(10);
        setColor(cr, pal.textMuted);
        cr.moveTo(w * 0.20, h * 0.52);
        cr.showText('Click Scan to map live flows');
        return;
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

    const lMap = new Map();
    for (const f of flows) lMap.set(f.source, (lMap.get(f.source) || 0) + Math.max(1, f.weight));
    const leftNodes = [...lMap.entries()].sort((a, b) => b[1] - a[1]).slice(0, 7);
    const lSet = new Set(leftNodes.map(x => x[0]));

    let active = flows.filter(f => lSet.has(f.source));
    const rMap = new Map();
    for (const f of active) rMap.set(f.target, (rMap.get(f.target) || 0) + Math.max(1, f.weight));
    const rightNodes = [...rMap.entries()].sort((a, b) => b[1] - a[1]).slice(0, 7);
    const rSet = new Set(rightNodes.map(x => x[0]));
    active = active.filter(f => rSet.has(f.target));
    if (active.length === 0) return;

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

    const barW = 5;
    const lBarX = 88;
    const rBarX = w - 98;
    const x0 = lBarX + barW + 1;
    const x1 = rBarX - 1;
    const mx = (x0 + x1) * 0.5;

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

        cr.newPath();
        cr.moveTo(x0, y0t);
        cr.curveTo(mx, y0t, mx, y1t, x1, y1t);
        cr.lineTo(x1, y1b);
        cr.curveTo(mx, y1b, mx, y0b, x0, y0b);
        cr.closePath();
        cr.setSourceRGBA(col[0], col[1], col[2], 0.44);
        cr.fill();

        cr.newPath();
        cr.moveTo(x0, y0t);
        cr.curveTo(mx, y0t, mx, y1t, x1, y1t);
        cr.setSourceRGBA(col[0], col[1], col[2], 0.85);
        cr.setLineWidth(0.9);
        cr.stroke();
    }

    const nodePalette = [pal.cpuUser, pal.good, pal.accent, pal.warn, pal.cpuSys];
    for (let i = 0; i < leftNodes.length; i++) {
        const [yt, yb] = lPos[i];
        roundRect(cr, lBarX, yt, barW, Math.max(4, yb - yt), 2);
        setColor(cr, nodePalette[i % nodePalette.length]);
        cr.fill();
        cr.selectFontFace('Sans', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
        cr.setFontSize(8.4);
        setColor(cr, pal.textPrimary);
        const lbl = leftNodes[i][0].slice(0, 12);
        cr.moveTo(4, (yt + yb) * 0.5 + 3);
        cr.showText(lbl);
    }
    for (let i = 0; i < rightNodes.length; i++) {
        const [yt, yb] = rPos[i];
        const first = active.find(f => f.target === rightNodes[i][0]);
        roundRect(cr, rBarX, yt, barW, Math.max(4, yb - yt), 2);
        setColor(cr, tagCol(first?.tag));
        cr.fill();
        cr.selectFontFace('Monospace', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
        cr.setFontSize(8.0);
        setColor(cr, pal.textPrimary);
        const lbl = rightNodes[i][0].slice(0, 13);
        cr.moveTo(rBarX + barW + 4, (yt + yb) * 0.5 + 3);
        cr.showText(lbl);
    }
}

export function drawGeoRouteMap(cr, w, h, pins, pal) {
    roundRect(cr, 0, 0, w, h, 6);
    setColor(cr, pal.well);
    cr.fill();

    // Subtle lat/lon graticule
    cr.setLineWidth(0.6);
    setColor(cr, pal.grid || [1, 1, 1, 0.12]);
    for (let i = 1; i < 4; i++) {
        cr.moveTo(2, (h * i) / 4);
        cr.lineTo(w - 2, (h * i) / 4);
    }
    for (let i = 1; i < 6; i++) {
        cr.moveTo((w * i) / 6, 2);
        cr.lineTo((w * i) / 6, h - 2);
    }
    cr.stroke();

    const proj = (lat, lon) => [
        ((Math.max(-180, Math.min(180, lon)) + 180) / 360) * w,
        ((85 - Math.max(-85, Math.min(85, lat))) / 170) * h,
    ];

    // Stylized landmass silhouettes
    const land = pal.textMuted ? [...pal.textMuted.slice(0, 3), 0.22] : [0.6, 0.65, 0.75, 0.22];
    setColor(cr, land);
    const continents = [
        [-130, 18, -62, 66], [-82, -52, -36, 12], [-10, 36, 42, 68],
        [-18, -34, 48, 34], [42, 8, 145, 68], [112, -40, 154, -12],
    ];
    for (const [lon0, lat0, lon1, lat1] of continents) {
        const [x0, y1] = proj(lat0, lon0);
        const [x1, y0] = proj(lat1, lon1);
        roundRect(cr, x0, y0, Math.max(4, x1 - x0), Math.max(4, y1 - y0), 3);
        cr.fill();
    }

    const pts = (pins || []).map(p => [...proj(p.lat, p.lon), p.label || '']);
    if (pts.length > 1) {
        setColor(cr, pal.accent || [0.4, 0.56, 1.0, 0.9]);
        cr.setLineWidth(1.5);
        for (let i = 0; i < pts.length - 1; i++) {
            const [x0, y0] = pts[i];
            const [x1, y1] = pts[i + 1];
            const mx = (x0 + x1) * 0.5;
            const my = (y0 + y1) * 0.5 - 10;
            cr.moveTo(x0, y0);
            cr.curveTo(mx, my, mx, my, x1, y1);
            cr.stroke();
        }
    }

    for (let i = 0; i < pts.length; i++) {
        const [px, py, lbl] = pts[i];
        const col = i === pts.length - 1 ? (pal.good || [0.28, 0.86, 0.56, 1]) : (pal.accent || [0.4, 0.56, 1.0, 1]);
        cr.setSourceRGBA(col[0], col[1], col[2], 0.28);
        cr.arc(px, py, 5.5, 0, Math.PI * 2);
        cr.fill();
        cr.setSourceRGBA(col[0], col[1], col[2], 1.0);
        cr.arc(px, py, 2.8, 0, Math.PI * 2);
        cr.fill();
        if (i === 0 || i === pts.length - 1) {
            cr.selectFontFace('Monospace', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
            cr.setFontSize(8.0);
            setColor(cr, pal.textPrimary || [1, 1, 1, 0.95]);
            cr.moveTo(Math.min(px + 5, w - 74), Math.max(10, py + 3));
            cr.showText(String(lbl).slice(0, 14));
        }
    }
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
