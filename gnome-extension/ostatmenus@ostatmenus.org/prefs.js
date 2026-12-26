// OStatMenus — 1:1 Liquid Glass Settings Studio for GNOME Shell 45/46/47/48 (GTK4 + Libadwaita + Cairo)
import Adw from 'gi://Adw';
import Gdk from 'gi://Gdk';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Gtk from 'gi://Gtk';

import {ExtensionPreferences} from 'resource:///org/gnome/Shell/Extensions/js/extensions/prefs.js';

import {
    drawCenteredWaveform,
    drawCoreBars,
    drawMultiSegmentRing,
    drawRingGauge,
    drawStackedHistogram,
    drawTokenBar,
    formatBytes,
    formatRate,
    formatTemp,
    formatUptime,
    getPalette,
    measureTokenBar,
} from './drawing.js';

const THEMES = [
    {id: 'LiquidGlassDark', label: 'Liquid Glass Dark'},
    {id: 'LiquidGlassLight', label: 'Liquid Glass Light'},
    {id: 'MidnightOled', label: 'Midnight OLED'},
    {id: 'NordFrost', label: 'Nord Frost'},
    {id: 'SunsetGlass', label: 'Sunset Glass'},
];

const TOKEN_LABELS = {
    CpuLabelPct: 'CPU %',
    CpuCores: 'Core Bars',
    CpuHistory: 'CPU Graph',
    CpuRing: 'CPU Ring',
    CpuPct: 'Compact %',
    FpsLabelVal: 'Display FPS',
    GpuHistory: 'GPU Graph',
    GpuLabelPct: 'GPU %',
    GpuRing: 'GPU Ring',
    LoadLabelVal: 'Load Avg',
    MemLabelPct: 'Memory %',
    MemRing: 'Memory Ring',
    MemPagesDots: 'Page Dots',
    MemUsedFree: 'Used / Free',
    MemPct: 'Compact %',
    DiskLabelPct: 'SSD Used %',
    DiskRing: 'Disk Ring',
    DiskHistory: 'Disk Graph',
    DiskActivityRW: 'Read / Write',
    DiskActivityDots: 'Activity Dots',
    NetBandwidth: 'Up / Down',
    NetHistory: 'Net Graph',
    NetActivityDots: 'Link Dots',
    NetPing: 'Ping ms',
    NetIcon: 'Network Icon',
    SensorCpuLabelTemp: 'CPU Temp',
    SensorPowerWatts: 'Power (W)',
    SensorFanRpm: 'Fan RPM',
    SensorTempVal: 'Temp Only',
    BatLabelPct: 'Battery %',
    BatIcon: 'Battery Icon',
    BatWatts: 'Power Draw',
    TimeShort: 'Time (24h)',
    TimeAmPm: 'Time (AM/PM)',
    TimeSeconds: 'With Seconds',
    TimeDayTime: 'Day & Time',
    WeatherIcon: 'Sky Icon',
    WeatherTemp: 'Temperature',
    AstroPlanetIcon: 'Moon Icon',
    AstroMoonDisc: 'Moon Disc',
    Spacer: 'Spacer',
};

const MODULES = [
    {id: 'general', icon: '⚙', title: 'General', cfgKey: null, tokensKey: null, catalog: [], defaults: []},
    {
        id: 'cpu', icon: '▦', title: 'CPU & GPU', cfgKey: 'show_cpu', tokensKey: 'cpu_tokens',
        catalog: ['CpuLabelPct', 'CpuCores', 'CpuHistory', 'CpuRing', 'CpuPct', 'FpsLabelVal', 'GpuHistory', 'GpuLabelPct', 'GpuRing', 'LoadLabelVal'],
        defaults: ['CpuLabelPct', 'CpuCores', 'FpsLabelVal', 'GpuHistory', 'GpuLabelPct'],
    },
    {
        id: 'memory', icon: '▤', title: 'Memory', cfgKey: 'show_memory', tokensKey: 'mem_tokens',
        catalog: ['MemLabelPct', 'MemRing', 'MemPagesDots', 'MemUsedFree', 'MemPct'],
        defaults: ['MemLabelPct', 'MemRing', 'MemPagesDots'],
    },
    {
        id: 'disks', icon: '⛁', title: 'Disks', cfgKey: 'show_disks', tokensKey: 'disk_tokens',
        catalog: ['DiskLabelPct', 'DiskRing', 'DiskHistory', 'DiskActivityRW', 'DiskActivityDots'],
        defaults: ['DiskLabelPct'],
    },
    {
        id: 'network', icon: '⇅', title: 'Network', cfgKey: 'show_network', tokensKey: 'net_tokens',
        catalog: ['NetBandwidth', 'NetHistory', 'NetActivityDots', 'NetPing', 'NetIcon'],
        defaults: ['NetBandwidth'],
    },
    {
        id: 'sensors', icon: '✿', title: 'Sensors', cfgKey: 'show_sensors', tokensKey: 'sensor_tokens',
        catalog: ['SensorCpuLabelTemp', 'SensorPowerWatts', 'SensorFanRpm', 'SensorTempVal'],
        defaults: ['SensorCpuLabelTemp'],
    },
    {
        id: 'battery', icon: '⏻', title: 'Battery & Power', cfgKey: 'show_battery', tokensKey: 'battery_tokens',
        catalog: ['BatLabelPct', 'BatIcon', 'BatWatts'],
        defaults: ['BatLabelPct'],
    },
    {
        id: 'weather', icon: '☁', title: 'Weather', cfgKey: 'show_weather', tokensKey: 'weather_tokens',
        catalog: ['WeatherIcon', 'WeatherTemp'],
        defaults: ['WeatherIcon', 'WeatherTemp'],
    },
    {
        id: 'astronomy', icon: '☽', title: 'Astronomy', cfgKey: 'show_astronomy', tokensKey: 'astronomy_tokens',
        catalog: ['AstroPlanetIcon', 'AstroMoonDisc'],
        defaults: ['AstroPlanetIcon'],
    },
    {
        id: 'clock', icon: '◷', title: 'Time', cfgKey: 'show_clock', tokensKey: 'clock_tokens',
        catalog: ['TimeShort', 'TimeAmPm', 'TimeSeconds', 'TimeDayTime'],
        defaults: ['TimeShort'],
    },
];

function configPath() {
    return `${GLib.get_home_dir()}/.config/ostatmenus/config.json`;
}

function findBinary() {
    const home = GLib.get_home_dir();
    for (const p of [`${home}/.local/bin/ostatmenus`, '/usr/local/bin/ostatmenus', '/usr/bin/ostatmenus']) {
        if (GLib.file_test(p, GLib.FileTest.IS_EXECUTABLE)) return p;
    }
    return GLib.find_program_in_path('ostatmenus') || 'ostatmenus';
}

function loadConfig() {
    try {
        const [ok, bytes] = GLib.file_get_contents(configPath());
        if (ok) return JSON.parse(new TextDecoder('utf-8').decode(bytes));
    } catch (_e) {}
    return {
        theme: 'LiquidGlassDark',
        fahrenheit: false,
        show_cpu: true, show_memory: true, show_disks: true, show_network: true,
        show_sensors: true, show_battery: true, show_clock: false,
        show_weather: true, show_astronomy: true, combined_mode: false,
        process_count: 5, update_interval_secs: 2, centered_waveforms: true,
        cpu_tokens: ['CpuLabelPct', 'CpuCores', 'FpsLabelVal', 'GpuHistory', 'GpuLabelPct'],
        mem_tokens: ['MemLabelPct', 'MemRing', 'MemPagesDots'],
        disk_tokens: ['DiskLabelPct'],
        net_tokens: ['NetBandwidth'],
        sensor_tokens: ['SensorCpuLabelTemp'],
        battery_tokens: ['BatLabelPct'],
        weather_tokens: ['WeatherIcon', 'WeatherTemp'],
        astronomy_tokens: ['AstroPlanetIcon'],
        clock_tokens: ['TimeShort'],
    };
}

function saveConfig(cfg) {
    const dir = `${GLib.get_home_dir()}/.config/ostatmenus`;
    GLib.mkdir_with_parents(dir, 0o755);
    GLib.file_set_contents(configPath(), JSON.stringify(cfg, null, 2));
}

function rgbaCss([r, g, b, a = 1]) {
    return `rgba(${Math.round(r * 255)}, ${Math.round(g * 255)}, ${Math.round(b * 255)}, ${a.toFixed(2)})`;
}

function buildStudioCss(themeId) {
    const pal = getPalette(themeId);
    const isLight = pal.isLight;
    const bgMain = isLight ? '#e8f0fc'
        : themeId === 'MidnightOled' ? '#07090f'
            : themeId === 'NordFrost' ? '#242b38'
                : themeId === 'SunsetGlass' ? '#241220' : '#101627';
    const bgMid = isLight ? '#f4f8ff'
        : themeId === 'MidnightOled' ? '#0c101a'
            : themeId === 'NordFrost' ? '#2e3748'
                : themeId === 'SunsetGlass' ? '#31192a' : '#161e35';
    const bgRail = isLight ? '#dce7f8'
        : themeId === 'MidnightOled' ? '#05070c'
            : themeId === 'NordFrost' ? '#1e2430'
                : themeId === 'SunsetGlass' ? '#1c0e19' : '#0c111f';
    const cardBg = isLight ? 'rgba(255,255,255,0.82)'
        : themeId === 'MidnightOled' ? 'rgba(18,22,34,0.92)'
            : 'rgba(25,33,56,0.78)';
    const borderCol = isLight ? 'rgba(30,50,90,0.14)' : 'rgba(190,214,255,0.16)';
    const fg = rgbaCss(pal.text);
    const muted = rgbaCss(pal.muted);
    const accent = rgbaCss(pal.accent);
    const pillBg = isLight ? 'rgba(20,40,80,0.08)' : 'rgba(255,255,255,0.08)';
    const pillActive = isLight ? 'rgba(41,107,235,0.20)' : 'rgba(98,142,255,0.34)';

    return `
    window.ostat-studio-win,
    window.ostat-studio-win preferencespage,
    window.ostat-studio-win scrolledwindow,
    window.ostat-studio-win viewport,
    window.ostat-studio-win clamp,
    window.ostat-studio-win preferencesgroup {
        background-color: ${bgMain};
        color: ${fg};
        padding: 0;
        margin: 0;
    }
    window.ostat-studio-win preferencesgroup > box {
        margin: 0;
        padding: 0;
    }
    window.ostat-studio-win headerbar {
        background-color: ${bgRail};
        color: ${fg};
        border-bottom: 1px solid ${borderCol};
        box-shadow: none;
        min-height: 40px;
    }
    window.ostat-studio-win headerbar .title {
        color: ${fg};
        font-weight: 700;
        font-size: 13px;
    }
    window.ostat-studio-win switch {
        background-color: ${pillBg};
        border: 1px solid ${borderCol};
    }
    window.ostat-studio-win switch:checked {
        background-color: ${accent};
        border-color: ${accent};
    }
    .ostat-rail {
        background-color: ${bgRail};
        border-right: 1px solid ${borderCol};
        padding: 10px 6px;
    }
    .ostat-rail-btn {
        min-width: 38px;
        min-height: 36px;
        border-radius: 10px;
        background: transparent;
        border: 1px solid transparent;
        color: ${muted};
        font-size: 15px;
        padding: 0;
        margin: 2px 0;
    }
    .ostat-rail-btn:hover {
        background-color: ${pillBg};
        color: ${fg};
    }
    .ostat-rail-btn-active {
        background-color: ${accent};
        color: #ffffff;
    }
    .ostat-center-pane {
        background-color: ${bgMid};
        border-right: 1px solid ${borderCol};
        padding: 14px;
    }
    .ostat-right-pane {
        background-color: ${bgMain};
        padding: 12px 16px;
    }
    .ostat-studio-title {
        font-size: 19px;
        font-weight: 800;
        color: ${fg};
    }
    .ostat-studio-heading {
        font-size: 12px;
        font-weight: 700;
        color: ${fg};
        margin-top: 4px;
    }
    .ostat-studio-sub {
        font-size: 11px;
        color: ${muted};
    }
    .ostat-bar-well {
        background-color: ${isLight ? 'rgba(20,30,55,0.08)' : 'rgba(7,10,18,0.68)'};
        border: 1px solid ${borderCol};
        border-radius: 12px;
        padding: 6px 10px;
    }
    .ostat-token-chip {
        background-color: ${pillBg};
        border: 1px solid ${borderCol};
        border-radius: 8px;
        padding: 2px 6px;
    }
    .ostat-token-chip:hover {
        background-color: rgba(242,92,147,0.22);
        border-color: rgba(242,92,147,0.65);
    }
    .ostat-add-btn {
        min-width: 28px;
        min-height: 28px;
        border-radius: 8px;
        background-color: ${pillActive};
        border: 1px solid ${accent};
        color: ${fg};
        font-weight: 800;
        padding: 0 8px;
    }
    .ostat-preview-card {
        background-color: ${cardBg};
        border: 1px solid ${borderCol};
        border-radius: 14px;
        padding: 12px 14px;
    }
    .ostat-sec-hdr {
        font-size: 11px;
        font-weight: 800;
        letter-spacing: 0.6px;
        color: ${accent};
    }
    .ostat-mono {
        font-family: monospace;
        font-size: 11px;
        font-weight: 700;
        color: ${fg};
    }
    .ostat-row-box {
        background-color: ${cardBg};
        border: 1px solid ${borderCol};
        border-radius: 9px;
        padding: 5px 10px;
    }
    .ostat-pill-btn {
        background-color: ${pillBg};
        border: 1px solid ${borderCol};
        border-radius: 8px;
        padding: 4px 10px;
        color: ${fg};
        font-size: 11px;
        font-weight: 600;
    }
    .ostat-pill-btn:hover {
        background-color: ${pillActive};
    }
    .ostat-pill-btn-active {
        background-color: ${pillActive};
        border: 1px solid ${accent};
        color: ${fg};
        font-weight: 700;
    }
    .ostat-picker-card {
        background-color: ${cardBg};
        border: 1px solid ${borderCol};
        border-radius: 10px;
        padding: 6px 8px;
    }
    .ostat-picker-card:hover {
        border-color: ${accent};
        background-color: ${pillActive};
    }
    `;
}

export default class OStatMenusPrefs extends ExtensionPreferences {
    fillPreferencesWindow(window) {
        window.set_default_size(980, 700);
        window.set_title('OpenStatMenus — Liquid Glass Studio');
        if (typeof window.set_search_enabled === 'function')
            window.set_search_enabled(false);
        window.add_css_class('ostat-studio-win');

        const cfg = loadConfig();
        let activeModId = 'cpu';
        let pickerOpen = false;
        let snapshot = null;
        const history = {cpu: [], gpu: [], memory_pressure: [], disk_io: [], network: []};

        const cssProvider = new Gtk.CssProvider();
        const display = Gdk.Display.get_default();
        if (display) {
            Gtk.StyleContext.add_provider_for_display(
                display,
                cssProvider,
                Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION
            );
        }
        const applyThemeCss = () => {
            cssProvider.load_from_string(buildStudioCss(cfg.theme || 'LiquidGlassDark'));
        };
        applyThemeCss();

        const fetchLiveSnapshot = () => {
            // 1. Prefer instant 60-sample synced telemetry shared by the live GNOME Shell extension
            try {
                const livePath = `${GLib.get_user_runtime_dir()}/ostatmenus-live.json`;
                const [ok, bytes] = GLib.file_get_contents(livePath);
                if (ok && bytes) {
                    const live = JSON.parse(new TextDecoder('utf-8').decode(bytes));
                    if (live?.snapshot) {
                        snapshot = live.snapshot;
                        if (live.history) {
                            history.cpu = live.history.cpu || history.cpu;
                            history.gpu = live.history.gpu || history.gpu;
                            history.memory_pressure = live.history.memory_pressure || history.memory_pressure;
                            history.disk_io = live.history.disk_io || history.disk_io;
                            history.network = live.history.network || history.network;
                        }
                        rebuildCenter();
                        return;
                    }
                }
            } catch (_e) {}

            // 2. Fallback to standalone pure-Rust CLI snapshot when extension is disabled
            try {
                const bin = findBinary();
                const proc = Gio.Subprocess.new(
                    [bin, 'snapshot', '--json'],
                    Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_SILENCE
                );
                proc.communicate_utf8_async(null, null, (p, res) => {
                    try {
                        const [, out] = p.communicate_utf8_finish(res);
                        if (!out) return;
                        snapshot = JSON.parse(out);
                        if (snapshot.cpu) {
                            history.cpu.push([snapshot.cpu.user_pct || 0, snapshot.cpu.system_pct || 0]);
                            if (history.cpu.length > 48) history.cpu.shift();
                        }
                        if (snapshot.memory) {
                            history.memory_pressure.push(snapshot.memory.pressure_pct || snapshot.memory.used_pct || 0);
                            if (history.memory_pressure.length > 48) history.memory_pressure.shift();
                        }
                        if (snapshot.disks?.activity) {
                            history.disk_io.push([snapshot.disks.activity.read_bytes_per_sec || 0, snapshot.disks.activity.write_bytes_per_sec || 0]);
                            if (history.disk_io.length > 48) history.disk_io.shift();
                        }
                        if (snapshot.network) {
                            history.network.push([snapshot.network.total_rx_bytes_per_sec || 0, snapshot.network.total_tx_bytes_per_sec || 0]);
                            if (history.network.length > 48) history.network.shift();
                        }
                        rebuildCenter();
                    } catch (_e) {}
                });
            } catch (_e) {}
        };

        // Main 3-Column Liquid Glass Studio Container
        const root = new Gtk.Box({orientation: Gtk.Orientation.HORIZONTAL, hexpand: true, vexpand: true});

        // 1. Left Icon Sidebar
        const rail = new Gtk.Box({orientation: Gtk.Orientation.VERTICAL, spacing: 2, css_classes: ['ostat-rail']});
        const railButtons = new Map();
        for (const m of MODULES) {
            const btn = new Gtk.Button({
                label: m.icon,
                tooltip_text: m.title,
                css_classes: ['ostat-rail-btn'],
            });
            btn.connect('clicked', () => {
                activeModId = m.id;
                pickerOpen = false;
                refreshAll();
            });
            railButtons.set(m.id, btn);
            rail.append(btn);
        }
        root.append(rail);

        // 2. Center Live Synced Preview Column
        const centerScroll = new Gtk.ScrolledWindow({
            hscrollbar_policy: Gtk.PolicyType.NEVER,
            vexpand: true,
            width_request: 390,
            css_classes: ['ostat-center-pane'],
        });
        const centerBox = new Gtk.Box({orientation: Gtk.Orientation.VERTICAL, spacing: 12});
        centerScroll.set_child(centerBox);
        root.append(centerScroll);

        // 3. Right Inspector Column
        const rightScroll = new Gtk.ScrolledWindow({
            hscrollbar_policy: Gtk.PolicyType.NEVER,
            hexpand: true,
            vexpand: true,
            css_classes: ['ostat-right-pane'],
        });
        const rightBox = new Gtk.Box({orientation: Gtk.Orientation.VERTICAL, spacing: 7});
        rightScroll.set_child(rightBox);
        root.append(rightScroll);

        const clearBox = box => {
            let child = box.get_first_child();
            while (child) {
                const next = child.get_next_sibling();
                box.remove(child);
                child = next;
            }
        };

        const makeCairoPreview = (w, h, drawFn) => {
            const area = new Gtk.DrawingArea({content_width: w, content_height: h});
            area.set_draw_func((_a, cr, aw, ah) => {
                drawFn(cr, aw, ah);
            });
            return area;
        };

        const rebuildCenter = () => {
            clearBox(centerBox);
            const mod = MODULES.find(m => m.id === activeModId) || MODULES[1];
            const pal = getPalette(cfg.theme || 'LiquidGlassDark');

            // Top Module Header + Switch
            const hdr = new Gtk.Box({orientation: Gtk.Orientation.HORIZONTAL, spacing: 10});
            if (mod.cfgKey) {
                const sw = new Gtk.Switch({active: !!cfg[mod.cfgKey], valign: Gtk.Align.CENTER});
                sw.connect('state-set', (_s, state) => {
                    cfg[mod.cfgKey] = state;
                    saveConfig(cfg);
                    return false;
                });
                hdr.append(sw);
            }
            hdr.append(new Gtk.Label({
                label: mod.title,
                xalign: 0,
                hexpand: true,
                css_classes: ['ostat-studio-title'],
            }));
            centerBox.append(hdr);

            // Composable Bar Well (for modules with tokens)
            if (mod.tokensKey) {
                const toks = cfg[mod.tokensKey] || [...mod.defaults];
                const well = new Gtk.Box({
                    orientation: Gtk.Orientation.HORIZONTAL,
                    spacing: 6,
                    css_classes: ['ostat-bar-well'],
                });
                const wellFlow = new Gtk.Box({orientation: Gtk.Orientation.HORIZONTAL, spacing: 5, hexpand: true});
                for (let idx = 0; idx < toks.length; idx++) {
                    const tok = toks[idx];
                    const chipBtn = new Gtk.Button({
                        tooltip_text: `${TOKEN_LABELS[tok] || tok} — Click to remove`,
                        css_classes: ['ostat-token-chip'],
                    });
                    const tw = Math.max(36, measureTokenBar([tok]));
                    chipBtn.set_child(makeCairoPreview(tw, 22, (cr, aw, ah) => {
                        if (snapshot) {
                            drawTokenBar(cr, aw, ah, [tok], snapshot, history, cfg, pal);
                        } else {
                            cr.setSourceRGBA(...pal.text);
                            cr.setFontSize(10);
                            cr.moveTo(4, 15);
                            cr.showText(TOKEN_LABELS[tok] || tok);
                        }
                    }));
                    chipBtn.connect('clicked', () => {
                        const arr = (cfg[mod.tokensKey] || []).slice();
                        arr.splice(idx, 1);
                        cfg[mod.tokensKey] = arr;
                        saveConfig(cfg);
                        refreshAll();
                    });
                    wellFlow.append(chipBtn);
                }
                well.append(wellFlow);
                const addBtn = new Gtk.Button({
                    label: pickerOpen ? '×' : '+',
                    tooltip_text: 'Add graphical indicator to top bar',
                    css_classes: ['ostat-add-btn'],
                });
                addBtn.connect('clicked', () => {
                    pickerOpen = !pickerOpen;
                    rebuildCenter();
                });
                well.append(addBtn);
                centerBox.append(well);

                // Graphical Scrollable Token Picker (1:1 with macOS & Windows!)
                if (pickerOpen) {
                    const pickCard = new Gtk.Box({
                        orientation: Gtk.Orientation.VERTICAL,
                        spacing: 8,
                        css_classes: ['ostat-preview-card'],
                    });
                    pickCard.append(new Gtk.Label({
                        label: `ADD TO ${mod.title.toUpperCase()} BAR`,
                        xalign: 0,
                        css_classes: ['ostat-sec-hdr'],
                    }));
                    const grid = new Gtk.FlowBox({
                        selection_mode: Gtk.SelectionMode.NONE,
                        max_children_per_line: 2,
                        row_spacing: 6,
                        column_spacing: 6,
                        homogeneous: true,
                    });
                    for (const tok of mod.catalog) {
                        const tile = new Gtk.Button({css_classes: ['ostat-picker-card']});
                        const tb = new Gtk.Box({orientation: Gtk.Orientation.VERTICAL, spacing: 4});
                        const tw = Math.max(44, measureTokenBar([tok]));
                        tb.append(makeCairoPreview(tw, 24, (cr, aw, ah) => {
                            if (snapshot) {
                                drawTokenBar(cr, aw, ah, [tok], snapshot, history, cfg, pal);
                            }
                        }));
                        tb.append(new Gtk.Label({
                            label: TOKEN_LABELS[tok] || tok,
                            css_classes: ['ostat-studio-sub'],
                        }));
                        tile.set_child(tb);
                        tile.connect('clicked', () => {
                            const arr = (cfg[mod.tokensKey] || []).slice();
                            arr.push(tok);
                            cfg[mod.tokensKey] = arr;
                            saveConfig(cfg);
                            refreshAll();
                        });
                        grid.append(tile);
                    }
                    pickCard.append(grid);
                    centerBox.append(pickCard);
                }
            }

            // 1:1 Live Synced Module Preview Card
            const preview = new Gtk.Box({
                orientation: Gtk.Orientation.VERTICAL,
                spacing: 10,
                css_classes: ['ostat-preview-card'],
            });
            const addKv = (k, v) => {
                const r = new Gtk.Box({orientation: Gtk.Orientation.HORIZONTAL});
                r.append(new Gtk.Label({label: k, xalign: 0, hexpand: true, css_classes: ['ostat-studio-sub']}));
                r.append(new Gtk.Label({label: v, xalign: 1, css_classes: ['ostat-mono']}));
                preview.append(r);
            };

            if (!snapshot) {
                preview.append(new Gtk.Label({label: 'SYNCING LIVE TELEMETRY...', xalign: 0, css_classes: ['ostat-sec-hdr']}));
            } else if (mod.id === 'general') {
                preview.append(new Gtk.Label({label: 'LIVE SYSTEM OVERVIEW', xalign: 0, css_classes: ['ostat-sec-hdr']}));
                addKv('CPU Usage', `${Math.round(snapshot.cpu.total_pct)}% (${snapshot.cpu.logical_cores} cores)`);
                addKv('Memory', `${formatBytes(snapshot.memory.used_bytes)} / ${formatBytes(snapshot.memory.total_bytes)}`);
                addKv('Network', `↓${formatRate(snapshot.network.total_rx_bytes_per_sec)}  ↑${formatRate(snapshot.network.total_tx_bytes_per_sec)}`);
                addKv('Uptime', formatUptime(snapshot.cpu.uptime_secs));
                addKv('Theme', THEMES.find(t => t.id === cfg.theme)?.label || cfg.theme);
            } else if (mod.id === 'cpu') {
                preview.append(new Gtk.Label({
                    label: `CPU & CORES   ·   ${Math.round(snapshot.cpu.total_pct)}%`,
                    xalign: 0,
                    css_classes: ['ostat-sec-hdr'],
                }));
                preview.append(makeCairoPreview(326, 76, (cr, aw, ah) => {
                    drawStackedHistogram(cr, aw, ah, history.cpu, pal, 48);
                }));
                addKv('User / System', `${snapshot.cpu.user_pct.toFixed(1)}%  ·  ${snapshot.cpu.system_pct.toFixed(1)}%`);
                if (snapshot.insights) {
                    addKv(`Health (${snapshot.insights.grade})`, `${snapshot.insights.health_score}/100 · ${snapshot.insights.bottleneck}`);
                }
                preview.append(makeCairoPreview(326, 48, (cr, aw, ah) => {
                    drawCoreBars(cr, aw, ah, snapshot.cpu.cores || [], pal);
                }));
                for (const p of (snapshot.processes?.top_cpu || []).slice(0, cfg.process_count || 5)) {
                    addKv(p.name, `${p.cpu_pct.toFixed(1)}%`);
                }
            } else if (mod.id === 'memory') {
                preview.append(new Gtk.Label({
                    label: `MEMORY   ·   ${Math.round(snapshot.memory.used_pct)}%`,
                    xalign: 0,
                    css_classes: ['ostat-sec-hdr'],
                }));
                preview.append(makeCairoPreview(326, 86, (cr, aw, ah) => {
                    const tot = Math.max(1, snapshot.memory.total_bytes);
                    drawMultiSegmentRing(cr, 56, ah / 2, 34, 7, [
                        {frac: snapshot.memory.app_bytes / tot, color: pal.memApp},
                        {frac: snapshot.memory.wired_bytes / tot, color: pal.memWired},
                        {frac: snapshot.memory.compressed_bytes / tot, color: pal.memComp},
                    ], pal);
                    drawRingGauge(cr, 180, ah / 2, 34, 7, snapshot.memory.pressure_pct / 100, pal.accent, pal);
                }));
                addKv('App / Wired', `${formatBytes(snapshot.memory.app_bytes)}  ·  ${formatBytes(snapshot.memory.wired_bytes)}`);
                addKv('Free / Total', `${formatBytes(snapshot.memory.free_bytes)}  /  ${formatBytes(snapshot.memory.total_bytes)}`);
            } else if (mod.id === 'disks') {
                preview.append(new Gtk.Label({label: 'DISK ACTIVITY & VOLUMES', xalign: 0, css_classes: ['ostat-sec-hdr']}));
                preview.append(makeCairoPreview(326, 72, (cr, aw, ah) => {
                    drawCenteredWaveform(cr, aw, ah, history.disk_io, pal.diskRead, pal.diskWrite, pal, 48);
                }));
                for (const v of (snapshot.disks?.volumes || []).slice(0, 4)) {
                    addKv(v.name, `${Math.round(v.used_pct)}% · ${formatBytes(v.free_bytes)} free`);
                }
            } else if (mod.id === 'network') {
                preview.append(new Gtk.Label({label: 'NETWORK THROUGHPUT', xalign: 0, css_classes: ['ostat-sec-hdr']}));
                preview.append(makeCairoPreview(326, 72, (cr, aw, ah) => {
                    drawCenteredWaveform(cr, aw, ah, history.network, pal.netDown, pal.netUp, pal, 48);
                }));
                addKv('Download / Upload', `↓${formatRate(snapshot.network.total_rx_bytes_per_sec)}  ↑${formatRate(snapshot.network.total_tx_bytes_per_sec)}`);
                const primary = (snapshot.network.interfaces || []).find(i => i.ipv4);
                if (primary) addKv(primary.name, primary.ipv4);
            } else if (mod.id === 'sensors') {
                preview.append(new Gtk.Label({label: 'TEMPERATURE & POWER', xalign: 0, css_classes: ['ostat-sec-hdr']}));
                const readings = snapshot.sensors?.temperatures || [];
                if (readings.length === 0) {
                    addKv('Hardware Sensors', 'Virtual / No hwmon sensors');
                } else {
                    for (const s of readings.slice(0, 6)) {
                        addKv(s.label, formatTemp(s.value, cfg.fahrenheit));
                    }
                }
            } else if (mod.id === 'battery') {
                preview.append(new Gtk.Label({label: 'BATTERY & POWER', xalign: 0, css_classes: ['ostat-sec-hdr']}));
                addKv('Source', snapshot.battery.present ? `${Math.round(snapshot.battery.percentage)}%` : 'AC Power');
                addKv('State', snapshot.battery.is_charging ? 'Charging' : 'On AC / Desktop');
            } else if (mod.id === 'weather') {
                preview.append(new Gtk.Label({label: 'LIVE WEATHER', xalign: 0, css_classes: ['ostat-sec-hdr']}));
                addKv('Location', snapshot.weather?.location_name || 'Auto');
                addKv('Current', snapshot.weather?.available ? `${formatTemp(snapshot.weather.temp_c, cfg.fahrenheit)} · ${snapshot.weather.condition}` : 'Syncing...');
            } else if (mod.id === 'astronomy') {
                preview.append(new Gtk.Label({label: 'ASTRONOMY & MOON', xalign: 0, css_classes: ['ostat-sec-hdr']}));
                addKv('Moon Phase', snapshot.astronomy?.moon_phase_name || '--');
                addKv('Sunrise / Sunset', `${snapshot.astronomy?.sunrise || '--'} / ${snapshot.astronomy?.sunset || '--'}`);
            } else {
                preview.append(new Gtk.Label({label: 'TIME & WORLD CLOCKS', xalign: 0, css_classes: ['ostat-sec-hdr']}));
                addKv('Local Time', new Date().toLocaleTimeString());
                addKv('Date', new Date().toDateString());
            }
            centerBox.append(preview);
        };

        const rebuildRight = () => {
            clearBox(rightBox);
            const mod = MODULES.find(m => m.id === activeModId) || MODULES[1];
            const pal = getPalette(cfg.theme || 'LiquidGlassDark');

            // Menu Colors Section
            rightBox.append(new Gtk.Label({label: 'Menu Colors', xalign: 0, css_classes: ['ostat-studio-heading']}));
            for (const [label, col] of [
                ['Section Header', pal.accent],
                ['Primary Accent', pal.cpuUser],
                ['Secondary / System', pal.cpuSys],
                ['Highlight / Thermal', pal.warn],
            ]) {
                const row = new Gtk.Box({orientation: Gtk.Orientation.HORIZONTAL, css_classes: ['ostat-row-box']});
                row.append(new Gtk.Label({label, xalign: 0, hexpand: true, css_classes: ['ostat-studio-sub']}));
                row.append(makeCairoPreview(26, 16, (cr, aw, ah) => {
                    cr.setSourceRGBA(...col);
                    cr.rectangle(0, 0, aw, ah);
                    cr.fill();
                }));
                rightBox.append(row);
            }

            // Menu Bar Composer Controls
            rightBox.append(new Gtk.Label({label: 'Menu Bar Composer', xalign: 0, css_classes: ['ostat-studio-heading']}));
            rightBox.append(new Gtk.Label({
                label: 'Click any item on the left to remove, + to add · Super+Click top bar to reorder.',
                xalign: 0,
                wrap: true,
                css_classes: ['ostat-studio-sub'],
            }));

            if (mod.tokensKey) {
                const countRow = new Gtk.Box({orientation: Gtk.Orientation.HORIZONTAL, spacing: 8});
                countRow.append(new Gtk.Label({
                    label: `Active Items: ${(cfg[mod.tokensKey] || []).length}`,
                    xalign: 0,
                    hexpand: true,
                    css_classes: ['ostat-studio-sub'],
                }));
                const resetBtn = new Gtk.Button({label: 'Reset Default', css_classes: ['ostat-pill-btn']});
                resetBtn.connect('clicked', () => {
                    cfg[mod.tokensKey] = [...mod.defaults];
                    saveConfig(cfg);
                    refreshAll();
                });
                countRow.append(resetBtn);
                rightBox.append(countRow);
            }

            // Temperature Scale (°C / °F)
            const tempRow = new Gtk.Box({orientation: Gtk.Orientation.HORIZONTAL, spacing: 8});
            tempRow.append(new Gtk.Label({label: 'Temperature Scale', xalign: 0, hexpand: true, css_classes: ['ostat-studio-sub']}));
            const btnC = new Gtk.Button({label: '°C', css_classes: ['ostat-pill-btn', !cfg.fahrenheit ? 'ostat-pill-btn-active' : 'ostat-pill-btn']});
            const btnF = new Gtk.Button({label: '°F', css_classes: ['ostat-pill-btn', cfg.fahrenheit ? 'ostat-pill-btn-active' : 'ostat-pill-btn']});
            btnC.connect('clicked', () => { cfg.fahrenheit = false; saveConfig(cfg); refreshAll(); });
            btnF.connect('clicked', () => { cfg.fahrenheit = true; saveConfig(cfg); refreshAll(); });
            tempRow.append(btnC);
            tempRow.append(btnF);
            rightBox.append(tempRow);

            // Activity Graph Style (Centered / Classic)
            const waveRow = new Gtk.Box({orientation: Gtk.Orientation.HORIZONTAL, spacing: 8});
            waveRow.append(new Gtk.Label({label: 'Activity Graph', xalign: 0, hexpand: true, css_classes: ['ostat-studio-sub']}));
            const btnCent = new Gtk.Button({label: 'Centered', css_classes: ['ostat-pill-btn', cfg.centered_waveforms !== false ? 'ostat-pill-btn-active' : 'ostat-pill-btn']});
            const btnClas = new Gtk.Button({label: 'Classic', css_classes: ['ostat-pill-btn', cfg.centered_waveforms === false ? 'ostat-pill-btn-active' : 'ostat-pill-btn']});
            btnCent.connect('clicked', () => { cfg.centered_waveforms = true; saveConfig(cfg); refreshAll(); });
            btnClas.connect('clicked', () => { cfg.centered_waveforms = false; saveConfig(cfg); refreshAll(); });
            waveRow.append(btnCent);
            waveRow.append(btnClas);
            rightBox.append(waveRow);

            // Combined Mode Toggle
            const combRow = new Gtk.Box({orientation: Gtk.Orientation.HORIZONTAL, spacing: 8});
            combRow.append(new Gtk.Label({label: 'Combined Single-Icon Mode', xalign: 0, hexpand: true, css_classes: ['ostat-studio-sub']}));
            const combSw = new Gtk.Switch({active: !!cfg.combined_mode, valign: Gtk.Align.CENTER});
            combSw.connect('state-set', (_s, state) => {
                cfg.combined_mode = state;
                saveConfig(cfg);
                return false;
            });
            combRow.append(combSw);
            rightBox.append(combRow);

            // Quick Theme Selector (5 Full-Width Liquid Glass Buttons!)
            rightBox.append(new Gtk.Label({label: 'Quick Theme', xalign: 0, css_classes: ['ostat-studio-heading']}));
            for (const th of THEMES) {
                const active = (cfg.theme || 'LiquidGlassDark') === th.id;
                const b = new Gtk.Button({
                    label: th.label,
                    hexpand: true,
                    css_classes: active ? ['ostat-pill-btn', 'ostat-pill-btn-active'] : ['ostat-pill-btn'],
                });
                b.connect('clicked', () => {
                    cfg.theme = th.id;
                    saveConfig(cfg);
                    applyThemeCss();
                    refreshAll();
                });
                rightBox.append(b);
            }
        };

        const refreshAll = () => {
            for (const [id, btn] of railButtons.entries()) {
                btn.set_css_classes(id === activeModId ? ['ostat-rail-btn', 'ostat-rail-btn-active'] : ['ostat-rail-btn']);
            }
            rebuildCenter();
            rebuildRight();
        };

        // Embed full-bleed 3-column Liquid Glass Studio cleanly inside Adw.PreferencesWindow
        root.set_size_request(940, 640);
        const page = new Adw.PreferencesPage();
        const group = new Adw.PreferencesGroup();
        group.add(root);
        page.add(group);
        window.add(page);

        // Remove Libadwaita's 600px clamp and inner margins so the 3-column Studio spans edge-to-edge
        const unclampTree = w => {
            let cur = w;
            while (cur) {
                if (cur instanceof Adw.Clamp) {
                    cur.set_maximum_size(4096);
                    cur.set_tightening_threshold(4096);
                    cur.set_margin_top(0);
                    cur.set_margin_bottom(0);
                    cur.set_margin_start(0);
                    cur.set_margin_end(0);
                }
                if (typeof cur.get_first_child === 'function') {
                    const first = cur.get_first_child();
                    if (first && cur !== root) unclampTree(first);
                }
                cur = typeof cur.get_next_sibling === 'function' ? cur.get_next_sibling() : null;
            }
        };
        unclampTree(page);

        refreshAll();
        fetchLiveSnapshot();
        const timerId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 2, () => {
            fetchLiveSnapshot();
            return GLib.SOURCE_CONTINUE;
        });
        window.connect('close-request', () => {
            if (timerId) GLib.source_remove(timerId);
            return false;
        });
    }
}
