// OStatMenus — Native GNOME Shell 45/46/47/48 Liquid Glass Extension
// Powered by the pure-Rust `ostatmenus daemon` backend.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Meta from 'gi://Meta';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

import {
    drawCenteredWaveform,
    drawCoreBars,
    drawMultiSegmentRing,
    drawRingGauge,
    drawSankeyDiagram,
    drawGeoRouteMap,
    drawSmoothAreaChart,
    drawStackedHistogram,
    drawStorageBreakdownBar,
    drawStorageTreemap,
    drawTokenBar,
    formatBytes,
    formatRate,
    formatTemp,
    formatUptime,
    getPalette,
    measureTokenBar,
} from './drawing.js';

const MODULE_META = [
    {id: 'sensors', cfgKey: 'show_sensors', tokensKey: 'sensor_tokens', title: 'Sensors'},
    {id: 'network', cfgKey: 'show_network', tokensKey: 'net_tokens', title: 'Network'},
    {id: 'disks', cfgKey: 'show_disks', tokensKey: 'disk_tokens', title: 'Disks'},
    {id: 'cpu', cfgKey: 'show_cpu', tokensKey: 'cpu_tokens', title: 'CPU & GPU'},
    {id: 'memory', cfgKey: 'show_memory', tokensKey: 'mem_tokens', title: 'Memory'},
    {id: 'battery', cfgKey: 'show_battery', tokensKey: 'battery_tokens', title: 'Power'},
    {id: 'weather', cfgKey: 'show_weather', tokensKey: 'weather_tokens', title: 'Weather'},
    {id: 'astronomy', cfgKey: 'show_astronomy', tokensKey: 'astronomy_tokens', title: 'Astronomy'},
    {id: 'clock', cfgKey: 'show_clock', tokensKey: 'clock_tokens', title: 'Time'},
];

function findDaemonBinary() {
    const home = GLib.get_home_dir();
    const candidates = [
        `${home}/.local/bin/ostatmenus`,
        '/usr/local/bin/ostatmenus',
        '/usr/bin/ostatmenus',
        `${home}/dev/ostatmenus/target/release/ostatmenus`,
    ];
    for (const p of candidates) {
        if (GLib.file_test(p, GLib.FileTest.IS_EXECUTABLE)) return p;
    }
    return GLib.find_program_in_path('ostatmenus') || 'ostatmenus';
}

const OStatIndicator = GObject.registerClass(
class OStatIndicator extends PanelMenu.Button {
    _init(ext, mod) {
        super._init(0.5, `OStatMenus-${mod.id}`, false);
        this._ext = ext;
        this._mod = mod;
        this._range = 'Live';

        this.add_style_class_name('ostat-panel-btn');
        this._barCanvas = new St.DrawingArea({
            reactive: false,
            height: 24,
            width: 64,
        });
        this._barCanvas.connect('repaint', area => {
            const cr = area.get_context();
            const [w, h] = area.get_surface_size();
            const st = this._ext.state;
            if (st.snapshot && st.config) {
                const toks = st.config[this._mod.tokensKey] || [];
                drawTokenBar(cr, w, h, toks, st.snapshot, st.history, st.config, getPalette(st.config.theme));
            }
            cr.$dispose();
        });
        this.add_child(this._barCanvas);

        // Style popup menu for Liquid Glass
        this.menu.actor.add_style_class_name('ostat-popup-menu');
        const item = new PopupMenu.PopupBaseMenuItem({reactive: false, can_focus: false});
        this._shell = new St.BoxLayout({
            vertical: true,
            width: 340,
            style_class: 'ostat-glass-shell',
        });
        item.add_child(this._shell);
        this.menu.addMenuItem(item);

        this.menu.connect('open-state-changed', (_m, open) => {
            if (open) {
                this.rebuildPopup();
            } else {
                this._ext.hideFlyout();
            }
        });

        // Super+Click (or Middle-Click) cycles module position in the GNOME top bar!
        this.connect('button-press-event', (_actor, ev) => {
            const state = ev.get_state();
            const btn = ev.get_button();
            const superHeld = (state & Clutter.ModifierType.MOD4_MASK) !== 0
                || (state & Clutter.ModifierType.SUPER_MASK) !== 0;
            if (superHeld || btn === 2) {
                this._ext.shiftModuleOrder(this._mod.id, btn === 3 ? -1 : 1);
                return Clutter.EVENT_STOP;
            }
            return Clutter.EVENT_PROPAGATE;
        });
    }

    refreshBar() {
        const st = this._ext.state;
        if (!st.snapshot || !st.config) return;
        const toks = st.config[this._mod.tokensKey] || [];
        const w = measureTokenBar(toks);
        if (this._barCanvas.width !== w) this._barCanvas.set_width(w);
        this._barCanvas.queue_repaint();
        if (this.menu.isOpen) {
            this.rebuildPopup();
        }
    }

    rebuildPopup() {
        this._ext.buildPanelContents(this._shell, this._mod.id, {
            detached: false,
            range: this._range,
            onRangeChange: r => {
                this._range = r;
                this._ext.requestHistoryForModule(this._mod.id, r);
                GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
                    if (this.menu?.isOpen) this.rebuildPopup();
                    return GLib.SOURCE_REMOVE;
                });
            },
            onDetach: () => {
                const [ax, ay] = this.menu.actor.get_transformed_position();
                this.menu.close();
                this._ext.spawnDetachedWidget(this._mod.id, ax - 12, ay + 12, this._range);
            },
            anchorActor: this.menu.actor,
        });
    }
});

export default class OStatMenusExtension extends Extension {
    enable() {
        this.state = {
            snapshot: null,
            history: null,
            config: null,
            sqlSeries: {},
        };
        this._indicators = new Map();
        this._detached = [];
        this._flyout = null;
        this._flyoutMeta = null;
        this._moduleOrder = MODULE_META.map(m => m.id);
        this._cancellable = new Gio.Cancellable();
        this._proc = null;
        this._stdin = null;

        this._startDaemon();
    }

    disable() {
        this.hideFlyout(true);
        for (const w of this._detached) {
            try { w.actor.destroy(); } catch (_e) {}
        }
        this._detached = [];
        for (const ind of this._indicators.values()) {
            try { ind.destroy(); } catch (_e) {}
        }
        this._indicators.clear();
        if (this._cancellable) {
            this._cancellable.cancel();
            this._cancellable = null;
        }
        if (this._proc) {
            try { this._proc.force_exit(); } catch (_e) {}
            this._proc = null;
        }
        this._stdin = null;
    }

    _startDaemon() {
        const bin = findDaemonBinary();
        try {
            const launcher = new Gio.SubprocessLauncher({
                flags: Gio.SubprocessFlags.STDIN_PIPE | Gio.SubprocessFlags.STDOUT_PIPE,
            });
            this._proc = launcher.spawnv([bin, 'daemon']);
            this._stdin = new Gio.DataOutputStream({
                base_stream: this._proc.get_stdin_pipe(),
            });
            const stdout = new Gio.DataInputStream({
                base_stream: this._proc.get_stdout_pipe(),
            });
            this._readLoop(stdout);
        } catch (e) {
            logError(e, 'OStatMenus: failed to spawn Rust daemon');
        }
    }

    _readLoop(stream) {
        stream.read_line_async(GLib.PRIORITY_DEFAULT, this._cancellable, (src, res) => {
            try {
                const [lineBytes] = src.read_line_finish(res);
                if (!lineBytes) return;
                const line = new TextDecoder('utf-8').decode(lineBytes);
                if (line.trim().length > 0) {
                    this._handleMessage(JSON.parse(line));
                }
                this._readLoop(src);
            } catch (_e) {
                // Cancelled on disable or daemon restarted
            }
        });
    }

    sendCommand(obj) {
        if (!this._stdin) return;
        try {
            this._stdin.put_string(`${JSON.stringify(obj)}\n`, null);
            this._stdin.flush(null);
        } catch (_e) {}
    }

    requestHistoryForModule(modId, range) {
        if (range === 'Live') return;
        const metricMap = {
            cpu: 'cpu', memory: 'memory', disks: 'disk',
            network: 'network', sensors: 'temp', battery: 'battery',
        };
        const metric = metricMap[modId];
        if (metric) {
            this.sendCommand({cmd: 'history', metric, range, buckets: 96});
        }
    }

    _handleMessage(msg) {
        if (msg.type === 'history') {
            this.state.sqlSeries[`${msg.metric}:${msg.range}`] = msg.series || [];
            if (this._flyout && this._flyoutMeta) this._redrawFlyout();
            return;
        }
        if (msg.type === 'inspector') {
            this.state.inspector = msg.data || null;
            this._refreshOpenPanelsIdle();
            return;
        }
        if (msg.type === 'storage_breakdown') {
            this.state.storageBreakdown = msg.data || null;
            this._refreshOpenPanelsIdle();
            return;
        }
        if (msg.type === 'space_map') {
            this.state.spaceMap = msg.data || null;
            if (msg.data?.breakdown) this.state.storageBreakdown = msg.data.breakdown;
            this._refreshOpenPanelsIdle();
            return;
        }
        if (msg.type === 'traffic_host_flows') {
            this.state.trafficHostFlows = msg.flows || [];
            this._refreshOpenPanelsIdle();
            return;
        }
        if (msg.type === 'triage') {
            this.state.triageReport = msg.data || null;
            this.state.triageRunning = false;
            this._refreshOpenPanelsIdle();
            return;
        }
        if (msg.type === 'disk_bench') {
            this.state.diskBenchResult = msg.data || null;
            this.state.diskBenchRunning = false;
            this._refreshOpenPanelsIdle();
            return;
        }
        if (msg.type === 'disk_bench_progress') {
            this.state.diskBenchProgress = msg.data || null;
            this._refreshOpenPanelsIdle();
            return;
        }
        if (msg.type === 'net_analyzer') {
            if (msg.action === 'info') this.state.netInfo = msg.data || null;
            else if (msg.action === 'external_ip' && this.state.netInfo?.connection) {
                if (msg.data?.ipv4) this.state.netInfo.connection.external_ipv4 = msg.data.ipv4;
                if (msg.data?.ipv6) this.state.netInfo.connection.external_ipv6 = msg.data.ipv6;
            } else if (msg.action === 'geo') this.state.publicIpGeo = msg.data || null;
            else if (msg.action === 'lan_progress') this.state.lanProgress = msg.data || null;
            else if (msg.action === 'port_progress') this.state.portProgress = msg.data || null;
            else if (msg.action === 'ping_progress') this.state.pingProgress = msg.data || null;
            else if (msg.action === 'lan') { this.state.lanScan = msg.data || null; this.state.lanProgress = null; }
            else if (msg.action === 'bonjour') this.state.bonjourScan = msg.data || null;
            else if (msg.action === 'upnp') this.state.upnpScan = msg.data || null;
            else if (msg.action === 'speed') this.state.speedTest = msg.data || null;
            else if (msg.action === 'iperf3') this.state.iperf3Result = msg.data || null;
            else if (msg.action === 'iperf3_server_start' || msg.action === 'iperf3_server_stop') this.state.iperf3Server = msg.data || null;
            else {
                this.state.netToolAction = msg.action === 'ping_adv' ? 'ping' : msg.action;
                this.state.netToolOut = msg.data || null;
                if (msg.action === 'ports') this.state.portProgress = null;
                if (msg.action === 'ping' || msg.action === 'ping_adv') this.state.pingProgress = null;
            }
            this._refreshOpenPanelsIdle();
            return;
        }
        if (msg.type === 'snapshot') {
            this.state.snapshot = msg.snapshot;
            this.state.history = msg.history;
            this.state.config = msg.config;
            // Share live snapshot + full 60-sample history with prefs.js Studio for 1:1 instant sync
            try {
                const livePath = `${GLib.get_user_runtime_dir()}/ostatmenus-live.json`;
                GLib.file_set_contents(livePath, JSON.stringify({
                    snapshot: msg.snapshot,
                    history: msg.history,
                }));
            } catch (_e) {}
            this._syncIndicators();
            for (const ind of this._indicators.values()) ind.refreshBar();
            for (const det of this._detached) this._refreshDetached(det);
            if (this._flyout && this._flyoutMeta) this._redrawFlyout();
        }
    }

    _refreshOpenPanelsIdle() {
        GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
            for (const ind of this._indicators.values()) {
                if (ind.menu && ind.menu.isOpen) ind.rebuildMenu();
            }
            for (const det of this._detached) this._refreshDetached(det);
            return GLib.SOURCE_REMOVE;
        });
    }

    shiftModuleOrder(modId, delta) {
        const idx = this._moduleOrder.indexOf(modId);
        if (idx < 0) return;
        const next = Math.max(0, Math.min(this._moduleOrder.length - 1, idx + delta));
        if (next === idx) return;
        this._moduleOrder.splice(idx, 1);
        this._moduleOrder.splice(next, 0, modId);
        // Rebuild panel order cleanly
        for (const ind of this._indicators.values()) ind.destroy();
        this._indicators.clear();
        this._syncIndicators();
    }

    _syncIndicators() {
        const cfg = this.state.config;
        if (!cfg) return;
        const snap = this.state.snapshot;
        const hasSensors = snap?.sensors?.cpu_temp_c != null
            || (snap?.sensors?.temperatures?.length || 0) > 0;
        const desired = cfg.combined_mode
            ? [{id: 'combined', cfgKey: 'combined_mode', tokensKey: 'combined_tokens', title: 'Combined'}]
            : this._moduleOrder
                .map(id => MODULE_META.find(m => m.id === id))
                .filter(m => m && cfg[m.cfgKey] && (m.id !== 'sensors' || hasSensors));

        const desiredIds = new Set(desired.map(m => m.id));
        for (const [id, ind] of this._indicators.entries()) {
            if (!desiredIds.has(id)) {
                ind.destroy();
                this._indicators.delete(id);
            }
        }
        for (let i = 0; i < desired.length; i++) {
            const mod = desired[i];
            if (!this._indicators.has(mod.id)) {
                const ind = new OStatIndicator(this, mod);
                Main.panel.addToStatusArea(`ostatmenus-${mod.id}`, ind, i, 'right');
                this._indicators.set(mod.id, ind);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Detachable Draggable Floating Desktop Widgets
    // -----------------------------------------------------------------------
    spawnDetachedWidget(modId, x, y, range = 'Live') {
        const shell = new St.BoxLayout({
            vertical: true,
            reactive: true,
            style_class: 'ostat-glass-shell ostat-detached-shell',
        });
        const det = {
            id: `${modId}-${Date.now()}`,
            modId,
            range,
            actor: shell,
            dragging: false,
            dragStartX: 0,
            dragStartY: 0,
            winStartX: 0,
            winStartY: 0,
        };

        shell.connect('button-press-event', (_a, ev) => {
            if (ev.get_button() !== 1) return Clutter.EVENT_PROPAGATE;
            const [sx, sy] = ev.get_coords();
            det.dragging = true;
            det.dragStartX = sx;
            det.dragStartY = sy;
            det.winStartX = shell.x;
            det.winStartY = shell.y;
            this.hideFlyout();
            return Clutter.EVENT_PROPAGATE;
        });
        shell.connect('motion-event', (_a, ev) => {
            if (!det.dragging) return Clutter.EVENT_PROPAGATE;
            const [sx, sy] = ev.get_coords();
            shell.set_position(
                Math.round(det.winStartX + (sx - det.dragStartX)),
                Math.round(det.winStartY + (sy - det.dragStartY))
            );
            return Clutter.EVENT_STOP;
        });
        shell.connect('button-release-event', () => {
            det.dragging = false;
            return Clutter.EVENT_PROPAGATE;
        });

        Main.layoutManager.uiGroup.add_child(shell);
        shell.set_position(Math.max(24, Math.round(x)), Math.max(40, Math.round(y)));
        this._detached.push(det);
        this._refreshDetached(det);
    }

    _refreshDetached(det) {
        this.buildPanelContents(det.actor, det.modId, {
            detached: true,
            range: det.range,
            onRangeChange: r => {
                det.range = r;
                this.requestHistoryForModule(det.modId, r);
                GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
                    if (this._detached.includes(det)) this._refreshDetached(det);
                    return GLib.SOURCE_REMOVE;
                });
            },
            onCloseDetached: () => {
                this.hideFlyout();
                this._detached = this._detached.filter(d => d !== det);
                const actor = det.actor;
                actor.reactive = false;
                actor.visible = false;
                GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
                    try { actor.destroy(); } catch (_e) {}
                    return GLib.SOURCE_REMOVE;
                });
            },
            anchorActor: det.actor,
        });
    }

    // -----------------------------------------------------------------------
    // Hover-Over-Charts Expanded Liquid Glass Detail Flyout
    // -----------------------------------------------------------------------
    showFlyout(kind, anchorActor, cardActor, range, onRangeSync) {
        let cachedCy = 60;
        try {
            if (cardActor) {
                const [, cy] = cardActor.get_transformed_position();
                if (Number.isFinite(cy)) cachedCy = cy;
            }
        } catch (_e) {}
        this._flyoutMeta = {kind, anchorActor, cachedCy, range, hoverIdx: -1, onRangeSync};
        if (!this._flyout) {
            this._flyout = new St.BoxLayout({
                vertical: true,
                reactive: true,
                style_class: 'ostat-glass-shell ostat-flyout-shell',
            });
            this._flyout.connect('leave-event', () => {
                this.hideFlyout();
            });
            Main.layoutManager.uiGroup.add_child(this._flyout);
        }
        this._redrawFlyout();
    }

    hideFlyout(immediate = false) {
        const actor = this._flyout;
        this._flyout = null;
        this._flyoutMeta = null;
        if (!actor) return;
        if (immediate) {
            try { actor.destroy(); } catch (_e) {}
            return;
        }
        try {
            actor.reactive = false;
            actor.visible = false;
        } catch (_e) {}
        GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
            try { actor.destroy(); } catch (_e) {}
            return GLib.SOURCE_REMOVE;
        });
    }

    _redrawFlyout() {
        if (!this._flyout || !this._flyoutMeta || !this.state.snapshot) return;
        const {kind, anchorActor, cachedCy, range, onRangeSync} = this._flyoutMeta;
        const snap = this.state.snapshot;
        const hist = this.state.history;
        const cfg = this.state.config;
        const pal = getPalette(cfg.theme);

        let px = 400;
        let pw = 340;
        try {
            if (!anchorActor || !anchorActor.mapped) {
                this.hideFlyout();
                return;
            }
            [px] = anchorActor.get_transformed_position();
            [pw] = anchorActor.get_transformed_size();
        } catch (_e) {
            this.hideFlyout();
            return;
        }

        this._flyout.destroy_all_children();
        this._flyout.set_style_class_name(`ostat-glass-shell ostat-flyout-shell ${pal.cls}`);

        // Position left of panel if space allows, else right
        const mon = Main.layoutManager.primaryMonitor;
        let fx = px - 396 - 10;
        if (fx < mon.x + 8) fx = Math.min(mon.x + mon.width - 404, px + pw + 10);
        const fy = Math.max(mon.y + 34, Math.min(mon.y + mon.height - 240, cachedCy));
        this._flyout.set_position(Math.round(fx), Math.round(fy));

        const card = new St.BoxLayout({vertical: true, style_class: 'ostat-card'});
        const hdr = new St.BoxLayout({style_class: 'ostat-row'});
        const titleMap = {
            cpu: 'CPU', cores: 'CPU CORES', gpu: 'GPU',
            memory: 'MEMORY PRESSURE', disk: 'DISK ACTIVITY',
            network: 'NETWORK', temp: 'TEMPERATURE', battery: 'BATTERY',
        };
        hdr.add_child(new St.Label({
            text: titleMap[kind] || 'DETAILS',
            style_class: 'ostat-section-title',
            x_expand: true,
        }));

        if (kind !== 'cores') {
            for (const r of ['Live', '1h', '24h', '7d', '30d']) {
                const btn = new St.Button({
                    label: r,
                    style_class: `ostat-pill ${range === r ? 'ostat-pill-active' : ''}`,
                });
                btn.connect('clicked', () => {
                    if (this._flyoutMeta) this._flyoutMeta.range = r;
                    this.requestHistoryForModule(kind === 'temp' ? 'sensors' : kind, r);
                    if (onRangeSync) onRangeSync(r);
                    GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
                        this._redrawFlyout();
                        return GLib.SOURCE_REMOVE;
                    });
                });
                hdr.add_child(btn);
            }
        }
        card.add_child(hdr);

        const tipLabel = new St.Label({
            text: 'Hover over chart to inspect samples',
            style_class: 'ostat-label-secondary',
        });

        const canvas = new St.DrawingArea({width: 356, height: 128, reactive: true});
        canvas.connect('motion-event', (a, ev) => {
            const [ex] = ev.get_coords();
            const [ax] = a.get_transformed_position();
            const [aw] = a.get_transformed_size();
            const frac = Math.max(0, Math.min(1, (ex - ax) / Math.max(1, aw)));
            const seriesLen = this._flyoutSeriesLen(kind, range);
            this._flyoutMeta.hoverIdx = Math.round(frac * Math.max(0, seriesLen - 1));
            a.queue_repaint();
            return Clutter.EVENT_PROPAGATE;
        });
        canvas.connect('repaint', area => {
            const cr = area.get_context();
            const [w, h] = area.get_surface_size();
            const hi = this._flyoutMeta?.hoverIdx ?? -1;
            if (kind === 'cpu') {
                const s = range === 'Live' ? hist.cpu : (this.state.sqlSeries[`cpu:${range}`] || hist.cpu);
                drawStackedHistogram(cr, w, h, s, pal, 96, hi);
                if (hi >= 0 && s[hi]) {
                    tipLabel.set_text(`User ${s[hi][0].toFixed(1)}% · System ${s[hi][1].toFixed(1)}% · Total ${(s[hi][0] + s[hi][1]).toFixed(1)}%`);
                }
            } else if (kind === 'cores') {
                drawCoreBars(cr, w, h, snap.cpu.cores, pal, hi);
                if (hi >= 0 && snap.cpu.cores[hi]) {
                    const c = snap.cpu.cores[hi];
                    tipLabel.set_text(`Core ${hi + 1}: ${c.total_pct.toFixed(1)}% (U ${c.user_pct.toFixed(1)}% · S ${c.system_pct.toFixed(1)}%)`);
                }
            } else if (kind === 'memory') {
                const s = range === 'Live' ? hist.memory_pressure : (this.state.sqlSeries[`memory:${range}`] || hist.memory_pressure);
                drawSmoothAreaChart(cr, w, h, s, 100, pal.memApp, pal, hi);
                if (hi >= 0 && s[hi] !== undefined) tipLabel.set_text(`Memory Pressure: ${s[hi].toFixed(1)}%`);
            } else if (kind === 'disk') {
                const s = range === 'Live' ? hist.disk_io : (this.state.sqlSeries[`disk:${range}`] || hist.disk_io);
                drawCenteredWaveform(cr, w, h, s, pal.diskRead, pal.diskWrite, pal, 96, hi);
                if (hi >= 0 && s[hi]) tipLabel.set_text(`Read ${formatRate(s[hi][0])} · Write ${formatRate(s[hi][1])}`);
            } else if (kind === 'network') {
                const raw = range === 'Live' ? hist.network : (this.state.sqlSeries[`network:${range}`] || hist.network);
                const s = raw.map(([d, u]) => [u, d]);
                drawCenteredWaveform(cr, w, h, s, pal.netUp, pal.netDown, pal, 96, hi);
                if (hi >= 0 && s[hi]) tipLabel.set_text(`↑ ${formatRate(s[hi][0])} · ↓ ${formatRate(s[hi][1])}`);
            } else if (kind === 'temp') {
                const s = range === 'Live' ? hist.cpu_temp_c : (this.state.sqlSeries[`temp:${range}`] || hist.cpu_temp_c);
                drawSmoothAreaChart(cr, w, h, s, 105, pal.cpuSys, pal, hi);
                if (hi >= 0 && s[hi] !== undefined) tipLabel.set_text(`Temperature: ${formatTemp(s[hi], cfg.fahrenheit)}`);
            } else {
                const s = hist.gpu || [];
                drawSmoothAreaChart(cr, w, h, s, 100, pal.gpu, pal, hi);
            }
            cr.$dispose();
        });
        card.add_child(canvas);
        card.add_child(tipLabel);
        this._flyout.add_child(card);
    }

    _flyoutSeriesLen(kind, range) {
        const h = this.state.history;
        if (!h) return 0;
        if (kind === 'cores') return this.state.snapshot?.cpu?.cores?.length || 0;
        if (kind === 'cpu') return (range === 'Live' ? h.cpu : (this.state.sqlSeries[`cpu:${range}`] || h.cpu)).length;
        if (kind === 'memory') return (range === 'Live' ? h.memory_pressure : (this.state.sqlSeries[`memory:${range}`] || h.memory_pressure)).length;
        if (kind === 'disk') return (range === 'Live' ? h.disk_io : (this.state.sqlSeries[`disk:${range}`] || h.disk_io)).length;
        if (kind === 'network') return (range === 'Live' ? h.network : (this.state.sqlSeries[`network:${range}`] || h.network)).length;
        if (kind === 'temp') return (range === 'Live' ? h.cpu_temp_c : (this.state.sqlSeries[`temp:${range}`] || h.cpu_temp_c)).length;
        return (h.gpu || []).length;
    }

    // -----------------------------------------------------------------------
    // Full 10-Panel Liquid Glass Builder (used by BOTH Popovers & Detached Widgets!)
    // -----------------------------------------------------------------------
    buildPanelContents(container, modId, opts) {
        const snap = this.state.snapshot;
        const hist = this.state.history;
        const cfg = this.state.config;
        if (!snap || !cfg) return;
        const pal = getPalette(cfg.theme);

        container.destroy_all_children();
        container.set_style_class_name(
            `ostat-glass-shell ${opts.detached ? 'ostat-detached-shell' : ''} ${pal.cls}`
        );

        // Top drag handle pill
        container.add_child(new St.Widget({style_class: 'ostat-drag-grip'}));

        const mkCard = (flyoutKind = null) => {
            const card = new St.BoxLayout({vertical: true, reactive: !!flyoutKind, style_class: 'ostat-card'});
            if (flyoutKind) {
                card.connect('enter-event', () => {
                    card.add_style_class_name('ostat-card-hover-focus');
                    this.showFlyout(flyoutKind, opts.anchorActor, card, opts.range, opts.onRangeChange);
                });
                card.connect('leave-event', () => {
                    card.remove_style_class_name('ostat-card-hover-focus');
                });
            }
            container.add_child(card);
            return card;
        };

        const addRow = (card, left, right, mono = true) => {
            const row = new St.BoxLayout({style_class: 'ostat-row'});
            row.add_child(new St.Label({text: left, style_class: 'ostat-label-secondary', x_expand: true}));
            row.add_child(new St.Label({text: right, style_class: mono ? 'ostat-value-mono' : 'ostat-label-secondary'}));
            card.add_child(row);
        };

        const addHeader = (card, title, rightText = null, showRanges = false) => {
            const hdr = new St.BoxLayout({style_class: 'ostat-row'});
            hdr.add_child(new St.Label({text: title, style_class: 'ostat-section-title', x_expand: true}));
            if (rightText) hdr.add_child(new St.Label({text: rightText, style_class: 'ostat-value-mono'}));
            if (showRanges) {
                for (const r of ['Live', '1h', '24h', '7d', '30d']) {
                    const b = new St.Button({
                        label: r,
                        style_class: `ostat-pill ${opts.range === r ? 'ostat-pill-active' : ''}`,
                    });
                    b.connect('clicked', () => opts.onRangeChange(r));
                    hdr.add_child(b);
                }
            }
            card.add_child(hdr);
        };

        if (modId === 'combined' && snap.insights) {
            const ins = snap.insights;
            const ci = mkCard();
            addHeader(ci, `SYSTEM INSIGHTS · ${ins.grade.toUpperCase()}`, `${ins.health_score}/100`);
            addRow(ci, 'Primary Constraint', ins.bottleneck || 'Balanced');
            for (const f of (ins.findings || []).slice(0, 2)) {
                addRow(ci, `● ${f.title}`, f.category, false);
            }
        }

        if (modId === 'cpu' || modId === 'combined') {
            let cpuTab = modId === 'cpu' ? (this.state.cpuTab || 0) : 0;
            if (modId === 'cpu') {
                const cTabRow = new St.BoxLayout({style_class: 'ostat-row'});
                for (const [idx, lbl] of [[0, 'Overview'], [1, 'Activity'], [2, '5-Min Triage']]) {
                    const b = new St.Button({
                        label: lbl,
                        x_expand: true,
                        style_class: `ostat-pill ${cpuTab === idx ? 'ostat-pill-active' : ''}`,
                    });
                    b.connect('clicked', () => {
                        this.state.cpuTab = idx;
                        if (idx === 2 && !this.state.triageReport && !this.state.triageRunning) {
                            this.state.triageRunning = true;
                            this.sendCommand({cmd: 'run_triage'});
                        }
                        this._refreshOpenPanelsIdle();
                    });
                    cTabRow.add_child(b);
                }
                container.add_child(cTabRow);
            }

            if (modId === 'cpu' && cpuTab === 2) {
                const tr = this.state.triageReport;
                const ct = mkCard();
                addHeader(ct, 'FIRST 5 MINUTES · NETFLIX PLAYBOOK', tr ? `${tr.health_score}/100` : (this.state.triageRunning ? 'Running…' : 'Idle'));
                const rRow = new St.BoxLayout({style_class: 'ostat-row'});
                const runBtn = new St.Button({
                    label: this.state.triageRunning ? '⏳ Running 10-Step Playbook…' : '▶ Run 5-Min Triage Playbook',
                    x_expand: true,
                    style_class: 'ostat-pill ostat-pill-active',
                });
                runBtn.connect('clicked', () => {
                    this.state.triageRunning = true;
                    this.sendCommand({cmd: 'run_triage'});
                    this._refreshOpenPanelsIdle();
                });
                rRow.add_child(runBtn);
                ct.add_child(rRow);
                if (tr) {
                    addRow(ct, `Verdict (${tr.platform})`, `${tr.overall_status} · ${tr.health_score}/100`);
                    addRow(ct, 'Primary Bottleneck', (tr.primary_bottleneck || 'None').slice(0, 28));
                    const cs = mkCard();
                    addHeader(cs, '10-STEP PLAY-BY-PLAY', `${tr.elapsed_ms || 0} ms`);
                    for (const chk of (tr.checks || [])) {
                        const isOpen = this.state.triageStep === chk.step;
                        const rowBtn = new St.Button({
                            label: `[${chk.status}] ${chk.step}. ${chk.command} · ${(chk.headline || '').slice(0, 28)}`,
                            x_expand: true,
                            style_class: `ostat-pill ${isOpen ? 'ostat-pill-active' : ''}`,
                        });
                        rowBtn.connect('clicked', () => {
                            this.state.triageStep = isOpen ? null : chk.step;
                            this._refreshOpenPanelsIdle();
                        });
                        cs.add_child(rowBtn);
                        if (isOpen) {
                            for (const met of (chk.metrics || []).slice(0, 5)) {
                                addRow(cs, `  ${met.key}`, met.value);
                            }
                            if (chk.insight) addRow(cs, chk.insight.slice(0, 48), '', false);
                        }
                    }
                }
            } else {
            const c1 = mkCard('cpu');
            addHeader(c1, `CPU  ${formatTemp(snap.sensors.cpu_temp_c, cfg.fahrenheit)}`, null, true);
            const canvas = new St.DrawingArea({width: 296, height: 48});
            canvas.connect('repaint', a => {
                const cr = a.get_context();
                const [w, h] = a.get_surface_size();
                drawStackedHistogram(cr, w, h, hist.cpu, pal, 56);
                cr.$dispose();
            });
            c1.add_child(canvas);
            addRow(c1, `● User ${Math.round(snap.cpu.user_pct)}%`, `● System ${Math.round(snap.cpu.system_pct)}%`);

            if (modId === 'cpu' && cpuTab === 0) {
                const c2 = mkCard('cores');
                const rings = new St.DrawingArea({width: 296, height: 24});
                rings.connect('repaint', a => {
                    const cr = a.get_context();
                    const [w, h] = a.get_surface_size();
                    const ordered = [
                        ...snap.cpu.cores.filter(co => !co.is_efficiency),
                        ...snap.cpu.cores.filter(co => co.is_efficiency),
                    ].slice(0, 18);
                    const slot = w / Math.max(1, ordered.length);
                    const rad = Math.min(8, slot * 0.36);
                    for (let i = 0; i < ordered.length; i++) {
                        const col = ordered[i].is_efficiency ? pal.ecore : pal.pcore;
                        drawRingGauge(cr, (i + 0.5) * slot, h / 2, rad, 2.2, Math.max(0.12, ordered[i].total_pct / 100), pal.well, col);
                    }
                    cr.$dispose();
                });
                c2.add_child(rings);
                addRow(c2, `Performance Cores (${snap.cpu.performance_cores})`, `${Math.round(snap.cpu.total_pct)}%`);
                const freqPart = snap.cpu.frequency_mhz ? ` · ${(snap.cpu.frequency_mhz / 1000).toFixed(2)} GHz` : '';
                const thrPart = snap.processes.total_threads ? ` · ${snap.processes.total_threads} thr` : '';
                addRow(c2, `Load · Uptime`, `${snap.cpu.load_1m.toFixed(2)} · ${formatUptime(snap.cpu.uptime_secs)}${freqPart}${thrPart}`);
            }

            if (modId === 'cpu') {
                const c3 = mkCard();
                const psort = this.state.procSort || 'cpu';
                addHeader(c3, `ACTIVITY MONITOR (${snap.processes.total_processes}p · ${snap.processes.total_threads || 0}t)`);
                const sRow = new St.BoxLayout({style_class: 'ostat-row'});
                for (const [key, lbl] of [['cpu', 'CPU%'], ['mem', 'Size'], ['thr', 'Thr'], ['pwr', 'Pwr']]) {
                    const sb = new St.Button({
                        label: lbl,
                        x_expand: true,
                        style_class: `ostat-pill ${psort === key ? 'ostat-pill-active' : ''}`,
                    });
                    sb.connect('clicked', () => {
                        this.state.procSort = key;
                        this._refreshOpenPanelsIdle();
                    });
                    sRow.add_child(sb);
                }
                c3.add_child(sRow);
                let plist = [...(psort === 'mem' ? snap.processes.top_memory : psort === 'pwr' ? snap.processes.top_energy : snap.processes.top_cpu)];
                if (psort === 'thr') plist.sort((a, b) => (b.threads || 0) - (a.threads || 0));
                for (const p of plist.slice(0, cpuTab === 1 ? 14 : Math.max(8, cfg.process_count || 8))) {
                    const tm = p.cpu_time_secs >= 60 ? `${Math.floor(p.cpu_time_secs / 60)}m` : `${(p.cpu_time_secs || 0).toFixed(0)}s`;
                    addRow(
                        c3,
                        `${p.name.slice(0, 14)} (${p.pid})`,
                        `${p.cpu_pct.toFixed(1)}% · ${formatBytes(p.memory_bytes)} · ${p.threads || 1}t · ${tm}`
                    );
                }
            }
            }
        }

        if (modId === 'memory' || modId === 'combined') {
            const m = snap.memory;
            const c1 = mkCard('memory');
            addHeader(c1, 'MEMORY', `${Math.round(m.used_pct)}%`);
            const rings = new St.DrawingArea({width: 296, height: 86});
            rings.connect('repaint', a => {
                const cr = a.get_context();
                const [w, h] = a.get_surface_size();
                drawRingGauge(cr, w * 0.28, h * 0.5, 34, 5.2, m.pressure_pct / 100, pal.well, pal.cpuUser);
                const t = Math.max(1, m.total_bytes);
                drawMultiSegmentRing(cr, w * 0.72, h * 0.5, 34, 5.2, pal.well, [
                    [m.app_bytes / t, pal.memApp],
                    [m.wired_bytes / t, pal.memWired],
                    [m.compressed_bytes / t, pal.memComp],
                ]);
                cr.$dispose();
            });
            c1.add_child(rings);
            addRow(c1, `Pressure ${Math.round(m.pressure_pct)}% · App ${formatBytes(m.app_bytes)}`, `Free ${formatBytes(m.free_bytes)}`);
            if (modId === 'memory') {
                addRow(c1, `Wired ${formatBytes(m.wired_bytes)} · Swap`, `${formatBytes(m.swap_used_bytes)} / ${formatBytes(m.swap_total_bytes)}`);
                const c2 = mkCard();
                addHeader(c2, 'PROCESSES');
                for (const p of snap.processes.top_memory.slice(0, cfg.process_count || 5)) {
                    addRow(c2, p.name.slice(0, 24), formatBytes(p.memory_bytes));
                }
            }
        }

        if (modId === 'disks') {
            const tab = this.state.diskTab || 0;
            const tabRow = new St.BoxLayout({style_class: 'ostat-row'});
            for (const [idx, lbl] of [[0, 'Storage'], [1, 'Space Map'], [2, 'Locks'], [3, 'Speed Test']]) {
                const b = new St.Button({
                    label: lbl,
                    x_expand: true,
                    style_class: `ostat-pill ${tab === idx ? 'ostat-pill-active' : ''}`,
                });
                b.connect('clicked', () => {
                    this.state.diskTab = idx;
                    if (idx === 0 && !this.state.storageBreakdown) {
                        this.sendCommand({cmd: 'storage_breakdown'});
                    } else if (idx === 1 && !this.state.spaceMap) {
                        this.sendCommand({cmd: 'scan_space_map', root_path: null});
                    } else if (idx === 2 && !this.state.inspector) {
                        this.sendCommand({cmd: 'inspect_ports_files'});
                    }
                    this._refreshOpenPanelsIdle();
                });
                tabRow.add_child(b);
            }
            container.add_child(tabRow);

            if (tab === 0) {
                if (!this.state.storageBreakdown) {
                    this.sendCommand({cmd: 'storage_breakdown'});
                }
                const c1 = mkCard();
                addHeader(c1, 'VOLUMES');
                for (const v of snap.disks.volumes.slice(0, 4)) {
                    addRow(c1, `${v.name} (${Math.round(v.used_pct)}%)`, `${formatBytes(v.free_bytes)} free`);
                }
                if (this.state.storageBreakdown) {
                    const br = this.state.storageBreakdown;
                    const cb = mkCard();
                    addHeader(cb, 'STORAGE BREAKDOWN', `${formatBytes(br.used_bytes)} used`);
                    const bar = new St.DrawingArea({width: 296, height: 14});
                    bar.connect('repaint', a => {
                        const cr = a.get_context();
                        const [w, h] = a.get_surface_size();
                        drawStorageBreakdownBar(cr, w, h, br, pal);
                        cr.$dispose();
                    });
                    cb.add_child(bar);
                    for (const cat of (br.categories || []).slice(0, 5)) {
                        addRow(cb, cat.label, `${formatBytes(cat.bytes)} (${cat.pct.toFixed(1)}%)`);
                    }
                }
                const c2 = mkCard('disk');
                addHeader(c2, 'ACTIVITY', null, true);
                addRow(c2, `● Read ${formatRate(snap.disks.activity.read_bytes_per_sec)}`, `● Write ${formatRate(snap.disks.activity.write_bytes_per_sec)}`);
                const canvas = new St.DrawingArea({width: 296, height: 50});
                canvas.connect('repaint', a => {
                    const cr = a.get_context();
                    const [w, h] = a.get_surface_size();
                    drawCenteredWaveform(cr, w, h, hist.disk_io, pal.diskRead, pal.diskWrite, pal, 56);
                    cr.$dispose();
                });
                c2.add_child(canvas);
                const maxLat = Math.max(snap.disks.activity.read_latency_ms || 0, snap.disks.activity.write_latency_ms || 0);
                addRow(
                    c2,
                    `IOPS R:${Math.round(snap.disks.activity.read_iops)} W:${Math.round(snap.disks.activity.write_iops)}`,
                    maxLat > 0.05 ? `Lat ${maxLat.toFixed(1)} ms` : 'Healthy'
                );
                if (snap.disks.smart_drives && snap.disks.smart_drives.length > 0) {
                    const cs = mkCard();
                    addHeader(cs, 'SSD & DRIVE HEALTH · SMART');
                    for (const d of snap.disks.smart_drives.slice(0, 3)) {
                        const hp = d.health_pct != null ? `${Math.round(d.health_pct)}% · ${d.status}` : d.status;
                        addRow(cs, `${d.model.slice(0, 20)} (${d.protocol})`, hp);
                        const bits = [];
                        if (d.temperature_c != null) bits.push(formatTemp(d.temperature_c, cfg.fahrenheit));
                        if (d.percentage_used != null) bits.push(`Wear ${d.percentage_used}%`);
                        if (d.power_on_hours != null) bits.push(`${d.power_on_hours}h`);
                        if (d.data_written_bytes != null) bits.push(`TBW ${formatBytes(d.data_written_bytes)}`);
                        if (bits.length > 0) addRow(cs, bits.join(' · '), '', false);
                    }
                }
            } else if (tab === 1) {
                const sm = this.state.spaceMap;
                const cs = mkCard();
                addHeader(cs, 'SPACE MAP · ON-DEMAND', sm ? `${sm.scan_ms} ms · 0% idle` : 'Idle');
                const btnRow = new St.BoxLayout({style_class: 'ostat-row'});
                const scanBtn = new St.Button({label: '↻ Scan Home', style_class: 'ostat-pill ostat-pill-active'});
                scanBtn.connect('clicked', () => this.sendCommand({cmd: 'scan_space_map', root_path: null}));
                btnRow.add_child(scanBtn);
                if (sm) {
                    btnRow.add_child(new St.Label({
                        text: ` ${formatBytes(sm.total_bytes)} · ${sm.total_files} files`,
                        style_class: 'ostat-label-secondary',
                    }));
                }
                cs.add_child(btnRow);
                const tCanvas = new St.DrawingArea({width: 296, height: 170});
                tCanvas.connect('repaint', a => {
                    const cr = a.get_context();
                    const [w, h] = a.get_surface_size();
                    drawStorageTreemap(cr, w, h, sm?.rects || [], pal);
                    cr.$dispose();
                });
                cs.add_child(tCanvas);
                if (sm && sm.largest_items) {
                    const cl = mkCard();
                    addHeader(cl, 'LARGEST FOLDERS & FILES');
                    for (const it of sm.largest_items.slice(0, 7)) {
                        addRow(cl, `${it.is_dir ? '▸ ' : ''}${it.name.slice(0, 22)}`, formatBytes(it.bytes));
                    }
                }
            } else if (tab === 3) {
                const bVolIdx = this.state.diskBenchVolIdx || 0;
                const bMode = this.state.diskBenchMode || 'sequential';
                const bSize = this.state.diskBenchSize || 256;
                const bDirect = this.state.diskBenchDirect !== false;
                const res = this.state.diskBenchResult;
                const cb = mkCard();
                addHeader(cb, 'DISK SPEED TEST · BLACKMAGIC STYLE', this.state.diskBenchRunning ? 'Testing…' : (res ? `Grade ${res.grade}` : 'Idle'));
                const vols = (snap.disks.volumes || []).slice(0, 3);
                if (vols.length > 0) {
                    const vRow = new St.BoxLayout({style_class: 'ostat-row'});
                    vols.forEach((v, idx) => {
                        const vb = new St.Button({
                            label: (v.name || v.mount_point).slice(0, 12),
                            x_expand: true,
                            style_class: `ostat-pill ${bVolIdx === idx ? 'ostat-pill-active' : ''}`,
                        });
                        vb.connect('clicked', () => { this.state.diskBenchVolIdx = idx; this._refreshOpenPanelsIdle(); });
                        vRow.add_child(vb);
                    });
                    cb.add_child(vRow);
                }
                const mRow = new St.BoxLayout({style_class: 'ostat-row'});
                for (const [mk, ml] of [['sequential', 'Seq 1MB'], ['random', 'Rand 4K'], ['mixed', 'Mixed 70/30']]) {
                    const mb = new St.Button({
                        label: ml,
                        x_expand: true,
                        style_class: `ostat-pill ${bMode === mk ? 'ostat-pill-active' : ''}`,
                    });
                    mb.connect('clicked', () => { this.state.diskBenchMode = mk; this._refreshOpenPanelsIdle(); });
                    mRow.add_child(mb);
                }
                cb.add_child(mRow);
                const sRow = new St.BoxLayout({style_class: 'ostat-row'});
                for (const sz of [64, 256, 1024]) {
                    const sb = new St.Button({
                        label: sz >= 1024 ? '1 GB' : `${sz} MB`,
                        x_expand: true,
                        style_class: `ostat-pill ${bSize === sz ? 'ostat-pill-active' : ''}`,
                    });
                    sb.connect('clicked', () => { this.state.diskBenchSize = sz; this._refreshOpenPanelsIdle(); });
                    sRow.add_child(sb);
                }
                const db = new St.Button({
                    label: bDirect ? 'NoCache ✓' : 'Cached',
                    x_expand: true,
                    style_class: `ostat-pill ${bDirect ? 'ostat-pill-active' : ''}`,
                });
                db.connect('clicked', () => { this.state.diskBenchDirect = !bDirect; this._refreshOpenPanelsIdle(); });
                sRow.add_child(db);
                cb.add_child(sRow);
                const goBtn = new St.Button({
                    label: this.state.diskBenchRunning ? '⏳ Running Benchmark…' : '▶ Start Disk Speed Test',
                    x_expand: true,
                    style_class: 'ostat-pill ostat-pill-active',
                });
                goBtn.connect('clicked', () => {
                    this.state.diskBenchRunning = true;
                    const v = vols[bVolIdx];
                    this.sendCommand({
                        cmd: 'run_disk_bench',
                        target_path: v ? v.mount_point : '',
                        mode: bMode,
                        size_mb: bSize,
                        block_kb: bMode === 'random' ? 4 : (bMode === 'mixed' ? 64 : 1024),
                        direct_io: bDirect,
                    });
                    this._refreshOpenPanelsIdle();
                });
                cb.add_child(goBtn);
                if (res) {
                    const cg = mkCard();
                    addHeader(cg, 'THROUGHPUT & LATENCY', `Grade ${res.grade}`);
                    addRow(cg, '● WRITE Speed', `${(res.write_mb_s || 0).toFixed(1)} MB/s · ${Math.round(res.write_iops || 0)} IOPS`);
                    addRow(cg, '● READ Speed', `${(res.read_mb_s || 0).toFixed(1)} MB/s · ${Math.round(res.read_iops || 0)} IOPS`);
                    addRow(cg, 'Latency (avg / p95)', `${(res.read_latency_ms || 0).toFixed(2)} ms / ${(res.p95_latency_ms || 0).toFixed(2)} ms`);
                    const cf = mkCard();
                    addHeader(cf, 'WILL IT WORK? · VIDEO FORMATS', 'W / R');
                    for (const fmt of (res.formats || []).slice(0, 6)) {
                        addRow(cf, fmt.label, `${fmt.write_ok ? '✓' : '✕'} / ${fmt.read_ok ? '✓' : '✕'}`);
                    }
                }
            } else {
                const ins = this.state.inspector;
                const cf = mkCard();
                addHeader(cf, 'FILE LOCKS · SANKEY (ON-DEMAND)', ins ? `${ins.scan_ms} ms` : 'Idle');
                const bRow = new St.BoxLayout({style_class: 'ostat-row'});
                const rBtn = new St.Button({label: '↻ Scan', style_class: 'ostat-pill ostat-pill-active'});
                rBtn.connect('clicked', () => this.sendCommand({cmd: 'inspect_ports_files'}));
                const aBtn = new St.Button({label: '🔓 Admin Scan', style_class: 'ostat-pill'});
                aBtn.connect('clicked', () => this.sendCommand({cmd: 'inspect_elevated'}));
                bRow.add_child(rBtn);
                bRow.add_child(aBtn);
                cf.add_child(bRow);
                const sCanvas = new St.DrawingArea({width: 296, height: 170});
                sCanvas.connect('repaint', a => {
                    const cr = a.get_context();
                    const [w, h] = a.get_surface_size();
                    drawSankeyDiagram(cr, w, h, ins?.file_flows || [], pal);
                    cr.$dispose();
                });
                cf.add_child(sCanvas);
                if (ins && ins.files) {
                    const cl = mkCard();
                    addHeader(cl, `LOCKED (${ins.total_locked_files}) · FDS (${ins.total_open_write_files})`);
                    for (const f of ins.files.slice(0, 7)) {
                        addRow(cl, `${f.process.slice(0, 12)} · ${f.short_name.slice(0, 16)}`, f.is_locked ? 'LOCK' : f.access);
                    }
                }
            }
        }

        if (modId === 'network' || modId === 'combined') {
            let ntab = 0;
            if (modId === 'network') {
                ntab = this.state.netTab || 0;
                const tabRow = new St.BoxLayout({style_class: 'ostat-row'});
                for (const [idx, lbl] of [[0, 'Traffic'], [1, 'Info'], [2, 'LAN'], [3, 'Tools'], [4, 'Ports']]) {
                    const b = new St.Button({
                        label: lbl,
                        x_expand: true,
                        style_class: `ostat-pill ${ntab === idx ? 'ostat-pill-active' : ''}`,
                    });
                    b.connect('clicked', () => {
                        this.state.netTab = idx;
                        if (idx === 1 && !this.state.netInfo) {
                            this.sendCommand({cmd: 'net_analyzer', action: 'info'});
                        } else if (idx === 4 && !this.state.inspector) {
                            this.sendCommand({cmd: 'inspect_ports_files'});
                        }
                        this._refreshOpenPanelsIdle();
                    });
                    tabRow.add_child(b);
                }
                container.add_child(tabRow);
                if (snap.network.vpn?.active) {
                    const cv = mkCard();
                    const vproto = snap.network.vpn.protocol || 'VPN Tunnel';
                    const viface = snap.network.vpn.interface || 'tun0';
                    addHeader(cv, `🔒 VPN ACTIVE · ${vproto}`, viface);
                    addRow(cv, 'Tunnel IP', snap.network.vpn.ipv4 || snap.network.vpn.ipv6 || 'Active');
                    addRow(cv, 'Routing', 'WAN/DNS/Route via VPN · LAN via Wi-Fi', false);
                }
            }
            if (modId === 'network' && ntab === 1) {
                const ni = this.state.netInfo;
                const cc = mkCard();
                addHeader(cc, 'CONNECTION · ANALYZER', ni ? ni.timestamp.slice(11) : 'Loading…');
                const bRow = new St.BoxLayout({style_class: 'ostat-row'});
                const rBtn = new St.Button({label: '↻ Refresh', style_class: 'ostat-pill ostat-pill-active'});
                rBtn.connect('clicked', () => this.sendCommand({cmd: 'net_analyzer', action: 'info'}));
                const eBtn = new St.Button({label: 'Ext IP', style_class: 'ostat-pill'});
                eBtn.connect('clicked', () => this.sendCommand({cmd: 'net_analyzer', action: 'external_ip'}));
                const sBtn = new St.Button({label: '▶ Speed', style_class: 'ostat-pill'});
                sBtn.connect('clicked', () => this.sendCommand({cmd: 'net_analyzer', action: 'speed'}));
                bRow.add_child(rBtn); bRow.add_child(eBtn); bRow.add_child(sBtn);
                cc.add_child(bRow);
                if (ni) {
                    addRow(cc, 'Gateway IPv4', ni.connection?.default_gateway_v4 || 'N/A');
                    addRow(cc, 'DNS Server', (ni.connection?.dns_servers_v4 || []).join(', ') || 'N/A');
                    if (ni.connection?.external_ipv4) {
                        const extBtn = new St.Button({
                            label: `📍 ${ni.connection.external_ipv4} (GPS & rDNS)`,
                            style_class: 'ostat-pill ostat-pill-active',
                        });
                        extBtn.connect('clicked', () => this.sendCommand({cmd: 'net_analyzer', action: 'geo', arg1: ni.connection.external_ipv4}));
                        cc.add_child(extBtn);
                    } else {
                        addRow(cc, 'External IPv4', 'Click Ext IP');
                    }
                    addRow(cc, 'HTTP Proxy', ni.connection?.http_proxy || 'N/A');
                    if (this.state.publicIpGeo) {
                        const g = this.state.publicIpGeo;
                        const cg = mkCard();
                        addHeader(cg, 'PUBLIC IP · GPS & rDNS', g.ip || '');
                        if (g.lat != null && g.lon != null) {
                            const gm = new St.DrawingArea({width: 296, height: 84});
                            gm.connect('repaint', a => {
                                const cr = a.get_context();
                                const [w, h] = a.get_surface_size();
                                drawGeoRouteMap(cr, w, h, [{lat: g.lat, lon: g.lon, label: g.city || g.ip}], pal);
                                cr.$dispose();
                            });
                            cg.add_child(gm);
                            addRow(cg, 'Coordinates', `${g.lat.toFixed(4)}°, ${g.lon.toFixed(4)}°`);
                        }
                        if (g.hostname) addRow(cg, 'rDNS', g.hostname.slice(0, 26));
                        if (g.city || g.country_code) addRow(cg, 'Location', `${g.city || ''}, ${g.country_code || ''}`);
                        if (g.isp) addRow(cg, 'ISP', g.isp.slice(0, 24));
                    }
                    const cw = mkCard();
                    addHeader(cw, `INTERFACE · ${ni.wifi?.interface || 'eth0'}`, ni.wifi?.connected ? 'Connected' : 'Offline');
                    if (ni.wifi?.ssid) addRow(cw, 'SSID', ni.wifi.ssid);
                    if (ni.wifi?.bssid) addRow(cw, 'BSSID', ni.wifi.bssid);
                    if (ni.wifi?.vendor) addRow(cw, 'Vendor (OUI)', ni.wifi.vendor);
                    addRow(cw, 'IPv4 / Mask', `${ni.wifi?.ipv4 || 'N/A'} / ${ni.wifi?.subnet_mask || '—'}`);
                    addRow(cw, 'Boot RX / TX', `${formatBytes(ni.wifi?.rx_since_boot_bytes || 0)} / ${formatBytes(ni.wifi?.tx_since_boot_bytes || 0)}`);
                }
                // Unified Visual Speed Test Studio (Internet | LAN / iPerf3)
                const spMode = this.state.speedTestMode || 0;
                const isLanSp = spMode === 1;
                const srvOn = !!this.state.iperf3Server?.running;
                const cs = mkCard();
                addHeader(cs, isLanSp ? 'SPEED TEST · LAN / IPERF3' : 'SPEED TEST · INTERNET', isLanSp ? (srvOn ? 'Server :5201' : 'Port 5201') : 'Cloudflare');
                const mRow = new St.BoxLayout({style_class: 'ostat-row'});
                for (const [mi, ml] of [[0, '🌐 Internet'], [1, '⚡ LAN / iPerf3']]) {
                    const mb = new St.Button({label: ml, x_expand: true, style_class: `ostat-pill ${spMode === mi ? 'ostat-pill-active' : ''}`});
                    mb.connect('clicked', () => { this.state.speedTestMode = mi; this._refreshOpenPanelsIdle(); });
                    mRow.add_child(mb);
                }
                cs.add_child(mRow);
                const actRow = new St.BoxLayout({style_class: 'ostat-row'});
                const runSpBtn = new St.Button({label: isLanSp ? '⚡ Start iPerf3 (Both ↓↑)' : '▶ Start Internet Test', x_expand: true, style_class: 'ostat-pill ostat-pill-active'});
                runSpBtn.connect('clicked', () => {
                    if (isLanSp) {
                        const host = srvOn ? '127.0.0.1' : (this.state.netInfo?.connection?.default_gateway_v4 || '127.0.0.1');
                        this.sendCommand({cmd: 'net_analyzer', action: 'iperf3', arg1: host, arg2: '4|2|both', arg3: '5201'});
                    } else {
                        this.sendCommand({cmd: 'net_analyzer', action: 'speed'});
                    }
                });
                actRow.add_child(runSpBtn);
                if (isLanSp) {
                    const srvBtn = new St.Button({label: srvOn ? '● Srv ON' : 'Host :5201', style_class: `ostat-pill ${srvOn ? 'ostat-pill-active' : ''}`});
                    srvBtn.connect('clicked', () => {
                        this.sendCommand({cmd: 'net_analyzer', action: srvOn ? 'iperf3_server_stop' : 'iperf3_server_start', arg1: '5201'});
                    });
                    actRow.add_child(srvBtn);
                }
                cs.add_child(actRow);
                const activeObj = isLanSp ? this.state.iperf3Result : this.state.speedTest;
                const dlM = activeObj?.download_mbps || 0;
                const ulM = activeObj?.upload_mbps || 0;
                const samples = (activeObj?.download_samples_mbps?.length ? activeObj.download_samples_mbps : activeObj?.upload_samples_mbps) || [];
                const spCanvas = new St.DrawingArea({width: 296, height: 64});
                spCanvas.connect('repaint', a => {
                    const cr = a.get_context();
                    const [w, h] = a.get_surface_size();
                    const scale = Math.max(isLanSp ? 1000 : 500, Math.max(dlM, ulM) * 1.15);
                    drawRingGauge(cr, 40, h / 2, 22, 4.5, Math.max(0.05, Math.min(1, dlM / scale)), pal.well, pal.netDown);
                    drawRingGauge(cr, 102, h / 2, 22, 4.5, Math.max(0.05, Math.min(1, ulM / scale)), pal.well, pal.netUp);
                    if (samples.length >= 2) {
                        cr.save();
                        cr.translate(142, 6);
                        drawSmoothAreaChart(cr, w - 148, h - 12, samples, Math.max(10, Math.max(...samples) * 1.15), pal.netDown, pal);
                        cr.restore();
                    }
                    cr.$dispose();
                });
                cs.add_child(spCanvas);
                if (activeObj?.error) {
                    addRow(cs, 'Status', activeObj.error.slice(0, 36));
                } else if (activeObj) {
                    addRow(cs, `↓ Down ${dlM.toFixed(1)} Mbps`, `↑ Up ${ulM.toFixed(1)} Mbps`);
                    if (activeObj.latency_ms) addRow(cs, 'Latency', `${activeObj.latency_ms.toFixed(1)} ms`);
                }
            } else if (modId === 'network' && ntab === 2) {
                const lmode = this.state.lanMode || 0;
                const lprog = this.state.lanProgress;
                const cl = mkCard();
                addHeader(cl, 'LAN DISCOVERY · ON-DEMAND', lprog?.running ? `${lprog.done}/${lprog.total} (${lprog.found})` : '0% idle');
                const mRow = new St.BoxLayout({style_class: 'ostat-row'});
                for (const [m, lbl, act] of [[0, 'Hosts', 'lan'], [1, 'Bonjour', 'bonjour'], [2, 'UPnP', 'upnp']]) {
                    const b = new St.Button({label: lbl, x_expand: true, style_class: `ostat-pill ${lmode === m ? 'ostat-pill-active' : ''}`});
                    b.connect('clicked', () => {
                        this.state.lanMode = m;
                        this.state.selectedLanHost = null;
                        this.state.selectedBonjour = null;
                        this.state.selectedUpnp = null;
                        this.sendCommand({cmd: 'net_analyzer', action: act});
                        this._refreshOpenPanelsIdle();
                    });
                    mRow.add_child(b);
                }
                const stopBtn = new St.Button({label: '■', style_class: 'ostat-pill'});
                stopBtn.connect('clicked', () => this.sendCommand({cmd: 'net_analyzer', action: 'lan_cancel'}));
                mRow.add_child(stopBtn);
                cl.add_child(mRow);
                if (lmode === 0 && this.state.lanScan) {
                    const selHost = this.state.selectedLanHost && this.state.lanScan.hosts.find(x => x.ip === this.state.selectedLanHost);
                    if (selHost) {
                        const back = new St.Button({label: `← Back · ${selHost.ip}`, style_class: 'ostat-pill'});
                        back.connect('clicked', () => { this.state.selectedLanHost = null; this._refreshOpenPanelsIdle(); });
                        cl.add_child(back);
                        addRow(cl, 'Hostname', selHost.hostname || '—');
                        addRow(cl, 'MAC / Vendor', `${selHost.mac || '—'} · ${(selHost.vendor || '—').slice(0, 14)}`);
                        addRow(cl, 'Open Ports', (selHost.open_ports || []).map(p => `:${p}`).join(' ') || 'None');
                        const aRow = new St.BoxLayout({style_class: 'ostat-row'});
                        for (const [lbl, act, a2] of [['Ping', 'ping', '4|ICMP|300|56|0|443'], ['44 Ports', 'ports', 'common'], ['65K Ports', 'ports', 'all'], ['Route', 'route', '']]) {
                            const ab = new St.Button({label: lbl, x_expand: true, style_class: 'ostat-pill ostat-pill-active'});
                            ab.connect('clicked', () => {
                                this.state.netTab = 3;
                                this.sendCommand({cmd: 'net_analyzer', action: act, arg1: selHost.ip, arg2: a2});
                                this._refreshOpenPanelsIdle();
                            });
                            aRow.add_child(ab);
                        }
                        cl.add_child(aRow);
                    } else {
                        addRow(cl, `Subnet ${this.state.lanScan.subnet_cidr}`, `${this.state.lanScan.hosts.length} hosts · ${this.state.lanScan.scan_ms} ms`);
                        for (const h of this.state.lanScan.hosts.slice(0, 10)) {
                            const badges = [h.is_gateway ? 'GW' : '', h.has_web ? 'W' : '', h.has_bonjour ? 'B' : '', (h.open_ports || []).length > 0 ? 'P' : ''].filter(Boolean).join(' ');
                            const hb = new St.Button({
                                label: `${(h.hostname || h.ip).slice(0, 18)}  ${h.ip} ${badges ? `[${badges}]` : ''} ›`,
                                style_class: 'ostat-pill',
                                x_expand: true,
                            });
                            hb.connect('clicked', () => { this.state.selectedLanHost = h.ip; this._refreshOpenPanelsIdle(); });
                            cl.add_child(hb);
                        }
                    }
                } else if (lmode === 1 && this.state.bonjourScan) {
                    const selSvc = this.state.selectedBonjour && this.state.bonjourScan.services.find(x => x.service_type === this.state.selectedBonjour);
                    if (selSvc) {
                        const back = new St.Button({label: `← Back · ${selSvc.service_type.slice(0, 20)}`, style_class: 'ostat-pill'});
                        back.connect('clicked', () => { this.state.selectedBonjour = null; this._refreshOpenPanelsIdle(); });
                        cl.add_child(back);
                        for (const hd of (selSvc.hosts || []).slice(0, 8)) {
                            addRow(cl, (hd.hostname || hd.ip).slice(0, 18), `${hd.ip}${hd.vendor ? ` · ${hd.vendor.slice(0, 10)}` : ''}`);
                        }
                    } else {
                        for (const s of this.state.bonjourScan.services.slice(0, 10)) {
                            const sb = new St.Button({
                                label: `${s.service_type.slice(0, 22)} (${(s.hosts || []).length || s.instances.length || s.host_ips.length}) ›`,
                                style_class: 'ostat-pill',
                                x_expand: true,
                            });
                            sb.connect('clicked', () => { this.state.selectedBonjour = s.service_type; this._refreshOpenPanelsIdle(); });
                            cl.add_child(sb);
                        }
                    }
                } else if (lmode === 2 && this.state.upnpScan) {
                    const selDev = this.state.selectedUpnp && this.state.upnpScan.devices.find(x => x.ip === this.state.selectedUpnp);
                    if (selDev) {
                        const back = new St.Button({label: `← Back · ${selDev.ip}`, style_class: 'ostat-pill'});
                        back.connect('clicked', () => { this.state.selectedUpnp = null; this._refreshOpenPanelsIdle(); });
                        cl.add_child(back);
                        addRow(cl, 'Device', selDev.friendly_name.slice(0, 22));
                        addRow(cl, 'Manufacturer', (selDev.manufacturer || '—').slice(0, 22));
                        addRow(cl, 'Model', (selDev.model_name || '—').slice(0, 22));
                    } else {
                        for (const d of this.state.upnpScan.devices.slice(0, 8)) {
                            const db = new St.Button({
                                label: `${d.friendly_name.slice(0, 20)} · ${d.ip} ›`,
                                style_class: 'ostat-pill',
                                x_expand: true,
                            });
                            db.connect('clicked', () => { this.state.selectedUpnp = d.ip; this._refreshOpenPanelsIdle(); });
                            cl.add_child(db);
                        }
                    }
                } else {
                    addRow(cl, 'Click Hosts / Bonjour / UPnP above', 'On-Demand');
                }
            } else if (modId === 'network' && ntab === 3) {
                const ct = mkCard();
                const gw = this.state.netInfo?.connection?.default_gateway_v4 || '1.1.1.1';
                const ip = this.state.netInfo?.wifi?.ipv4 || (snap.network.interfaces[0]?.ipv4 || '192.168.1.1');
                const mac = this.state.netInfo?.wifi?.bssid || this.state.netInfo?.interfaces?.[0]?.mac || '00:00:5e:00:53:01';
                const pingProto = this.state.pingProto || 'ICMP';
                const portMode = this.state.portMode || 'common';
                addHeader(ct, 'NETWORK QUERY TOOLS', 'On-Demand');
                const r1 = new St.BoxLayout({style_class: 'ostat-row'});
                for (const [lbl, act, a1, a2] of [
                    ['Ping', 'ping', '1.1.1.1', `6|${pingProto}|300|56|0|443`],
                    ['DNS', 'dns', 'cloudflare.com', 'A'],
                    ['Ports', 'ports', gw, portMode],
                    ['Route', 'route', '1.1.1.1', ''],
                ]) {
                    const b = new St.Button({label: lbl, x_expand: true, style_class: `ostat-pill ${this.state.netToolAction === act ? 'ostat-pill-active' : ''}`});
                    b.connect('clicked', () => this.sendCommand({cmd: 'net_analyzer', action: act, arg1: a1, arg2: a2}));
                    r1.add_child(b);
                }
                ct.add_child(r1);
                const r2 = new St.BoxLayout({style_class: 'ostat-row'});
                for (const [lbl, act, a1, a2] of [
                    ['Whois', 'whois', 'cloudflare.com', ''],
                    ['MAC', 'mac', mac, ''],
                    ['IP Calc', 'ipcalc', `${ip}/24`, '25'],
                ]) {
                    const b = new St.Button({label: lbl, x_expand: true, style_class: `ostat-pill ${this.state.netToolAction === act ? 'ostat-pill-active' : ''}`});
                    b.connect('clicked', () => this.sendCommand({cmd: 'net_analyzer', action: act, arg1: a1, arg2: a2}));
                    r2.add_child(b);
                }
                ct.add_child(r2);
                const r3 = new St.BoxLayout({style_class: 'ostat-row'});
                for (const p of ['ICMP', 'TCP', 'UDP']) {
                    const pb = new St.Button({label: p, x_expand: true, style_class: `ostat-pill ${pingProto === p ? 'ostat-pill-active' : ''}`});
                    pb.connect('clicked', () => { this.state.pingProto = p; this._refreshOpenPanelsIdle(); });
                    r3.add_child(pb);
                }
                for (const [pm, plbl] of [['common', '44P'], ['top1000', '1KP'], ['all', '65KP']]) {
                    const mb = new St.Button({label: plbl, x_expand: true, style_class: `ostat-pill ${portMode === pm ? 'ostat-pill-active' : ''}`});
                    mb.connect('clicked', () => { this.state.portMode = pm; this._refreshOpenPanelsIdle(); });
                    r3.add_child(mb);
                }
                const cBtn = new St.Button({label: '■', style_class: 'ostat-pill'});
                cBtn.connect('clicked', () => {
                    this.sendCommand({cmd: 'net_analyzer', action: 'ping_cancel'});
                    this.sendCommand({cmd: 'net_analyzer', action: 'port_cancel'});
                });
                r3.add_child(cBtn);
                ct.add_child(r3);
                const out = this.state.netToolOut;
                const act = this.state.netToolAction;
                if (out) {
                    if (act === 'ping') {
                        addRow(ct, `Ping ${out.host} (${out.protocol || pingProto})`, `${out.quality_grade || '—'} · ${out.received}/${out.sent} (${Math.round(out.loss_pct || 0)}% loss)`);
                        if (out.avg_ms != null) addRow(ct, 'Min / p50 / Avg / p95', `${(out.min_ms || out.avg_ms).toFixed(1)}/${(out.median_ms || out.avg_ms).toFixed(1)}/${out.avg_ms.toFixed(1)}/${(out.p95_ms || out.max_ms || out.avg_ms).toFixed(1)} ms`);
                        addRow(ct, 'Jitter · TTL', `±${(out.jitter_ms || 0).toFixed(1)} ms · TTL ${out.last_ttl ?? '—'}`);
                    } else if (act === 'dns') {
                        addRow(ct, `DNS ${out.host}`, `${out.server} · ${out.query_ms} ms`);
                        for (const rec of (out.records || []).slice(0, 6)) addRow(ct, `${rec.rtype} (${rec.ttl}s)`, rec.value.slice(0, 22));
                    } else if (act === 'ports') {
                        addRow(ct, `Ports ${out.host}`, `${(out.open_ports || []).length}/${out.scanned_count} open (${out.scan_ms} ms)`);
                        for (const p of (out.open_ports || []).slice(0, 8)) addRow(ct, `:${p.port} ${p.service}`, `${p.latency_ms} ms`);
                    } else if (act === 'route') {
                        const gPins = (out.hops || []).filter(h => h.lat != null && h.lon != null).map(h => ({lat: h.lat, lon: h.lon, label: h.city || `#${h.hop}`}));
                        if (gPins.length > 0) {
                            const gm = new St.DrawingArea({width: 296, height: 84});
                            gm.connect('repaint', a => {
                                const cr = a.get_context();
                                const [w, h] = a.get_surface_size();
                                drawGeoRouteMap(cr, w, h, gPins, pal);
                                cr.$dispose();
                            });
                            ct.add_child(gm);
                        }
                        for (const h of (out.hops || []).slice(0, 8)) {
                            const lbl = h.hostname ? h.hostname.slice(0, 18) : h.ip;
                            const loc = h.city ? ` (${h.city})` : '';
                            addRow(ct, `#${h.hop} ${lbl}${loc}`.slice(0, 26), h.latency_ms != null ? `${h.latency_ms.toFixed(1)} ms` : '*');
                        }
                    } else if (act === 'whois') {
                        for (const ln of (out.lines || []).slice(0, 8)) addRow(ct, ln.slice(0, 34), '', false);
                    } else if (act === 'mac') {
                        addRow(ct, 'Vendor', (out.vendor || 'Unknown').slice(0, 22));
                        addRow(ct, 'Type · Admin', `${out.mac_type} · ${out.is_locally_administered ? 'LAA' : 'UAA'}`);
                        addRow(ct, 'IPv6 Link-Local', (out.ipv6_link_local || 'N/A').slice(0, 24));
                    } else if (act === 'ipcalc') {
                        addRow(ct, 'Network', out.network_cidr || '—');
                        addRow(ct, 'Mask / Wildcard', `${out.subnet_mask || '—'}`);
                        addRow(ct, 'Hosts', `${out.first_host} – ${out.last_host}`);
                        addRow(ct, 'Usable / Class', `${out.usable_hosts} · Class ${out.ip_class}`);
                        addRow(ct, 'Hex / rDNS', `${out.hexadecimal}`);
                    }
                } else {
                    addRow(ct, 'Click any tool above to run on demand', '0% idle');
                }
            } else if (modId === 'network' && ntab === 4) {
                const ins = this.state.inspector;
                const cp = mkCard();
                addHeader(cp, 'OPEN PORTS · SANKEY (ON-DEMAND)', ins ? `${ins.scan_ms} ms` : 'Idle');
                const bRow = new St.BoxLayout({style_class: 'ostat-row'});
                const rBtn = new St.Button({label: '↻ Scan', style_class: 'ostat-pill ostat-pill-active'});
                rBtn.connect('clicked', () => this.sendCommand({cmd: 'inspect_ports_files'}));
                const aBtn = new St.Button({label: '🔓 Admin Scan', style_class: 'ostat-pill'});
                aBtn.connect('clicked', () => this.sendCommand({cmd: 'inspect_elevated'}));
                bRow.add_child(rBtn);
                bRow.add_child(aBtn);
                cp.add_child(bRow);
                const sCanvas = new St.DrawingArea({width: 296, height: 170});
                sCanvas.connect('repaint', a => {
                    const cr = a.get_context();
                    const [w, h] = a.get_surface_size();
                    drawSankeyDiagram(cr, w, h, ins?.port_flows || [], pal);
                    cr.$dispose();
                });
                cp.add_child(sCanvas);
                if (ins && ins.ports) {
                    const cl = mkCard();
                    addHeader(cl, `LISTEN (${ins.total_listening_ports}) · ACTIVE (${ins.total_active_ports})`);
                    for (const p of ins.ports.slice(0, 8)) {
                        addRow(cl, `:${p.port} ${p.protocol} · ${p.process.slice(0, 14)}`, p.state === 'ESTABLISHED' ? 'EST' : p.state);
                    }
                }
            } else {
                const c1 = mkCard('network');
                addHeader(c1, `NETWORK · ${snap.network.primary_interface || 'Auto'}`, null, modId === 'network');
                addRow(c1, `↑ ${formatRate(snap.network.total_tx_bytes_per_sec)}`, `↓ ${formatRate(snap.network.total_rx_bytes_per_sec)}`);
                const canvas = new St.DrawingArea({width: 296, height: 50});
                canvas.connect('repaint', a => {
                    const cr = a.get_context();
                    const [w, h] = a.get_surface_size();
                    const ser = (hist.network || []).map(([d, u]) => [u, d]);
                    drawCenteredWaveform(cr, w, h, ser, pal.netUp, pal.netDown, pal, 56);
                    cr.$dispose();
                });
                c1.add_child(canvas);
                if (modId === 'network') {
                    const cSankey = mkCard();
                    const sMode = this.state.trafficSankeyMode || 0; // 0=Hosts (Default), 1=Ifaces, 2=Live
                    let tFlows = [];
                    let modeLbl = 'Apps → Hosts';
                    if (sMode === 0) {
                        tFlows = (this.state.trafficHostFlows?.length ? this.state.trafficHostFlows : (this.state.inspector?.host_flows || [])).slice(0, 14);
                        if (tFlows.length === 0) {
                            const src = snap.network.primary_interface || 'Active Link';
                            const conn = this.state.netInfo?.connection;
                            if (conn?.default_gateway_v4) tFlows.push({source: src, target: `GW ${conn.default_gateway_v4}`, weight: 5, tag: 'LAN'});
                            for (const dns of (conn?.dns_servers_v4 || []).slice(0, 2)) {
                                tFlows.push({source: src, target: `DNS ${dns}`, weight: 3, tag: 'DNS'});
                            }
                            if (snap.network.public_ip) tFlows.push({source: src, target: snap.network.public_ip, weight: 4, tag: 'HTTPS'});
                            if (snap.network.ping?.host) tFlows.push({source: src, target: snap.network.ping.host, weight: 3, tag: 'ESTABLISHED'});
                            for (const h of (this.state.lanScan?.hosts || []).slice(0, 4)) {
                                tFlows.push({source: src, target: (h.hostname || h.ip).slice(0, 16), weight: Math.max(2, (h.open_ports || []).length + 1), tag: 'LAN'});
                            }
                            modeLbl = tFlows.length > 0 ? 'Link → Hosts' : 'Hosts';
                        }
                    } else if (sMode === 2) {
                        modeLbl = 'Live Rate';
                        for (const p of (snap.network.top_processes || []).slice(0, 6)) {
                            if (p.rx_bytes_per_sec >= 64) tFlows.push({source: p.name, target: '↓ Download', weight: Math.max(1, Math.round(p.rx_bytes_per_sec / 64)), tag: 'RX'});
                            if (p.tx_bytes_per_sec >= 64) tFlows.push({source: p.name, target: '↑ Upload', weight: Math.max(1, Math.round(p.tx_bytes_per_sec / 64)), tag: 'TX'});
                        }
                    }
                    if (sMode === 1 || (sMode === 2 && tFlows.length === 0)) {
                        modeLbl = sMode === 1 ? 'Boot Volume' : 'Live Rate';
                        for (const iface of (snap.network.interfaces || [])) {
                            const rxW = iface.total_rx_bytes > 0 ? Math.max(1, Math.round(iface.total_rx_bytes / (1024 * 1024))) : 0;
                            const txW = iface.total_tx_bytes > 0 ? Math.max(1, Math.round(iface.total_tx_bytes / (1024 * 1024))) : 0;
                            if (rxW > 0) tFlows.push({source: iface.name, target: '↓ Download', weight: rxW, tag: 'RX'});
                            if (txW > 0) tFlows.push({source: iface.name, target: '↑ Upload', weight: txW, tag: 'TX'});
                        }
                    }
                    addHeader(cSankey, 'TRAFFIC FLOW · HOSTS', modeLbl);
                    const smRow = new St.BoxLayout({style_class: 'ostat-row'});
                    for (const [m, lbl] of [[0, 'Hosts'], [1, 'Ifaces'], [2, 'Live']]) {
                        const mb = new St.Button({label: lbl, x_expand: true, style_class: `ostat-pill ${sMode === m ? 'ostat-pill-active' : ''}`});
                        mb.connect('clicked', () => {
                            this.state.trafficSankeyMode = m;
                            if (m === 0) this.sendCommand({cmd: 'traffic_host_flows'});
                            this._refreshOpenPanelsIdle();
                        });
                        smRow.add_child(mb);
                    }
                    const refH = new St.Button({label: '↻', style_class: 'ostat-pill'});
                    refH.connect('clicked', () => this.sendCommand({cmd: 'traffic_host_flows'}));
                    smRow.add_child(refH);
                    cSankey.add_child(smRow);
                    const tsCanvas = new St.DrawingArea({width: 296, height: 136});
                    tsCanvas.connect('repaint', a => {
                        const cr = a.get_context();
                        const [w, h] = a.get_surface_size();
                        drawSankeyDiagram(cr, w, h, tFlows, pal);
                        cr.$dispose();
                    });
                    cSankey.add_child(tsCanvas);

                    const c2 = mkCard();
                    addHeader(c2, 'ADDRESSES & PING');
                    const prim = snap.network.interfaces.find(i => i.is_primary) || snap.network.interfaces[0];
                    addRow(c2, 'Public IP', snap.network.public_ip || 'Detecting…');
                    addRow(c2, 'Local IPv4', prim?.ipv4 || '—');
                    const pingVal = snap.network.ping.latency_ms
                        ? (snap.network.ping.jitter_ms >= 0.1
                            ? `${snap.network.ping.latency_ms.toFixed(1)} ms ±${snap.network.ping.jitter_ms.toFixed(1)}`
                            : `${snap.network.ping.latency_ms.toFixed(1)} ms`)
                        : '—';
                    addRow(c2, `Ping (${snap.network.ping.host})`, pingVal);
                    const sk = snap.network.sockets;
                    if (sk && (sk.tcp_established > 0 || sk.tcp_listen > 0 || sk.udp_sockets > 0)) {
                        addRow(c2, 'Active Sockets', `TCP ${sk.tcp_established}/${sk.tcp_listen} · UDP ${sk.udp_sockets}`);
                    }
                }
            }
        }

        if (modId === 'sensors' || modId === 'combined') {
            const c1 = mkCard('temp');
            addHeader(c1, 'SENSORS', `CPU ${formatTemp(snap.sensors.cpu_temp_c, cfg.fahrenheit)}`);
            for (const t of snap.sensors.temperatures.slice(0, modId === 'sensors' ? 10 : 3)) {
                addRow(c1, t.label, formatTemp(t.value, cfg.fahrenheit));
            }
            if (modId === 'sensors' && snap.sensors.fans.length > 0) {
                const cf = mkCard();
                addHeader(cf, 'FANS');
                for (const f of snap.sensors.fans) {
                    addRow(cf, f.label, `${Math.round(f.actual_rpm)} rpm`);
                }
            }
        }

        if (modId === 'battery') {
            const b = snap.battery;
            const c1 = mkCard('battery');
            addHeader(c1, 'POWER & BATTERY HEALTH', b.present ? `${Math.round(b.percentage)}%` : 'AC Power');
            addRow(c1, 'Source', b.power_source);
            if (b.present) {
                addRow(c1, 'Health · Cycles', `${Math.round(b.health_pct || 100)}% · ${b.cycle_count ?? '—'}`);
                if (b.max_capacity_mah && b.design_capacity_mah) {
                    addRow(c1, 'Capacity (Max / Design)', `${b.max_capacity_mah} / ${b.design_capacity_mah} mAh`);
                }
                if (b.voltage_v || b.power_watts || b.temperature_c) {
                    const bits = [];
                    if (b.voltage_v) bits.push(`${b.voltage_v.toFixed(2)}V`);
                    if (b.power_watts) bits.push(`${b.power_watts.toFixed(1)}W`);
                    if (b.temperature_c) bits.push(formatTemp(b.temperature_c, cfg.fahrenheit));
                    addRow(c1, 'Cell Diagnostics', bits.join(' · '));
                }
            }
            if (snap.bluetooth && snap.bluetooth.length > 0) {
                const cbt = mkCard();
                addHeader(cbt, 'BLUETOOTH BATTERIES', `${snap.bluetooth.length}`);
                for (const dev of snap.bluetooth.slice(0, 5)) {
                    addRow(cbt, `${dev.name.slice(0, 20)} (${dev.kind})`, `${dev.battery_pct}%`);
                }
            }
        }

        if (modId === 'weather') {
            const wx = snap.weather;
            const c1 = mkCard();
            addHeader(c1, wx.location_name || 'WEATHER', wx.available ? formatTemp(wx.temp_c, cfg.fahrenheit) : '--°');
            if (wx.available) {
                addRow(c1, wx.condition, `H ${formatTemp(wx.high_c, cfg.fahrenheit)} / L ${formatTemp(wx.low_c, cfg.fahrenheit)}`);
                addRow(c1, `Humidity ${wx.humidity_pct}%`, `Wind ${Math.round(wx.wind_kmh)} km/h`);
            }
        }

        if (modId === 'astronomy') {
            const ast = snap.astronomy;
            const c1 = mkCard();
            addHeader(c1, 'ASTRONOMY', `${Math.round(ast.moon_illumination_pct)}% Moon`);
            addRow(c1, ast.moon_phase_name, `Seeing ${ast.seeing_score}/100`);
            addRow(c1, `Sunrise ${ast.sunrise || '—'}`, `Sunset ${ast.sunset || '—'}`);
        }

        if (modId === 'clock') {
            const c1 = mkCard();
            addHeader(c1, 'TIME & WORLD CLOCKS', new Date().toLocaleTimeString());
            addRow(c1, 'Date', new Date().toDateString());
            for (const wc of (cfg.world_clocks || []).filter(w => w.enabled).slice(0, 5)) {
                const d = new Date(Date.now() + wc.utc_offset_minutes * 60000);
                const hh = String(d.getUTCHours()).padStart(2, '0');
                const mm = String(d.getUTCMinutes()).padStart(2, '0');
                addRow(c1, wc.name, `${hh}:${mm}`);
            }
        }

        // Bottom App Launcher & Detach/Theme/Settings Dock
        const dock = new St.BoxLayout({style_class: 'ostat-dock', x_align: Clutter.ActorAlign.CENTER});
        const safeOpenPrefs = () => {
            try {
                const res = this.openPreferences();
                if (res && typeof res.catch === 'function') res.catch(() => {});
            } catch (_e) {}
        };
        const dockItems = opts.detached
            ? [
                {lbl: '∿', tip: 'System Monitor', fn: () => GLib.spawn_command_line_async('gnome-system-monitor')},
                {lbl: '⌨', tip: 'Terminal', fn: () => GLib.spawn_command_line_async('gnome-terminal')},
                {lbl: '⚙', tip: 'Settings Studio', fn: safeOpenPrefs},
                {lbl: '◐', tip: 'Cycle Theme', fn: () => this.sendCommand({cmd: 'cycle_theme'})},
                {lbl: '✕', tip: 'Close Widget', fn: opts.onCloseDetached},
            ]
            : [
                {lbl: '∿', tip: 'System Monitor', fn: () => GLib.spawn_command_line_async('gnome-system-monitor')},
                {lbl: '⌨', tip: 'Terminal', fn: () => GLib.spawn_command_line_async('gnome-terminal')},
                {lbl: '↗', tip: 'Detach to Desktop', fn: opts.onDetach},
                {lbl: '⚙', tip: 'Settings Studio', fn: safeOpenPrefs},
                {lbl: '◐', tip: 'Cycle Theme', fn: () => this.sendCommand({cmd: 'cycle_theme'})},
            ];
        for (const it of dockItems) {
            const b = new St.Button({label: it.lbl, style_class: 'ostat-dock-btn'});
            b.connect('clicked', it.fn);
            dock.add_child(b);
        }
        container.add_child(dock);
    }
}
