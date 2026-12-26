// OStatMenus — Native GTK4 / Libadwaita Settings & Composable Token Studio for GNOME 45–48
import Adw from 'gi://Adw';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Gtk from 'gi://Gtk';

import {ExtensionPreferences} from 'resource:///org/gnome/Shell/Extensions/js/extensions/prefs.js';

const THEMES = ['LiquidGlassDark', 'LiquidGlassLight', 'MidnightOled', 'NordFrost', 'SunsetGlass'];

const TOKEN_CATALOG = {
    cpu_tokens: [
        'CpuLabelPct', 'CpuCores', 'CpuHistory', 'CpuRing', 'CpuPct',
        'FpsLabelVal', 'GpuHistory', 'GpuLabelPct', 'GpuRing', 'LoadLabelVal', 'Spacer',
    ],
    mem_tokens: ['MemLabelPct', 'MemRing', 'MemPagesDots', 'MemUsedFree', 'MemPct', 'Spacer'],
    disk_tokens: ['DiskLabelPct', 'DiskRing', 'DiskHistory', 'DiskActivityRW', 'DiskActivityDots', 'Spacer'],
    net_tokens: ['NetBandwidth', 'NetHistory', 'NetActivityDots', 'NetPing', 'NetIcon', 'Spacer'],
    sensor_tokens: ['SensorCpuLabelTemp', 'SensorPowerWatts', 'SensorFanRpm', 'SensorTempVal', 'Spacer'],
    battery_tokens: ['BatLabelPct', 'BatIcon', 'BatWatts', 'Spacer'],
    clock_tokens: ['TimeShort', 'TimeAmPm', 'TimeSeconds', 'TimeDayTime', 'Spacer'],
    weather_tokens: ['WeatherIcon', 'WeatherTemp', 'Spacer'],
    astronomy_tokens: ['AstroPlanetIcon', 'AstroMoonDisc', 'Spacer'],
};

function configPath() {
    return `${GLib.get_home_dir()}/.config/ostatmenus/config.json`;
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
    };
}

function saveConfig(cfg) {
    const dir = `${GLib.get_home_dir()}/.config/ostatmenus`;
    GLib.mkdir_with_parents(dir, 0o755);
    GLib.file_set_contents(configPath(), JSON.stringify(cfg, null, 2));
}

export default class OStatMenusPrefs extends ExtensionPreferences {
    fillPreferencesWindow(window) {
        const cfg = loadConfig();

        // Page 1: General & Appearance
        const genPage = new Adw.PreferencesPage({
            title: 'General & Theme',
            icon_name: 'preferences-system-symbolic',
        });
        const appearGroup = new Adw.PreferencesGroup({
            title: 'Liquid Glass Appearance',
            description: 'Changes are shared with ~/.config/ostatmenus/config.json (hold Super + Click top-bar icons to reorder).',
        });

        const themeRow = new Adw.ComboRow({
            title: 'Liquid Glass Theme',
            model: Gtk.StringList.new(THEMES),
            selected: Math.max(0, THEMES.indexOf(cfg.theme)),
        });
        themeRow.connect('notify::selected', () => {
            cfg.theme = THEMES[themeRow.selected];
            saveConfig(cfg);
        });
        appearGroup.add(themeRow);

        const tempRow = new Adw.SwitchRow({
            title: 'Use Fahrenheit (°F)',
            active: !!cfg.fahrenheit,
        });
        tempRow.connect('notify::active', () => {
            cfg.fahrenheit = tempRow.active;
            saveConfig(cfg);
        });
        appearGroup.add(tempRow);

        const waveRow = new Adw.SwitchRow({
            title: 'Centered Mirrored Waveforms',
            active: cfg.centered_waveforms !== false,
        });
        waveRow.connect('notify::active', () => {
            cfg.centered_waveforms = waveRow.active;
            saveConfig(cfg);
        });
        appearGroup.add(waveRow);

        const combRow = new Adw.SwitchRow({
            title: 'Combined Single-Icon Mode',
            active: !!cfg.combined_mode,
        });
        combRow.connect('notify::active', () => {
            cfg.combined_mode = combRow.active;
            saveConfig(cfg);
        });
        appearGroup.add(combRow);

        genPage.add(appearGroup);

        // Modules toggle group
        const modGroup = new Adw.PreferencesGroup({title: 'Top Bar Modules'});
        const mods = [
            ['show_cpu', 'CPU & GPU'],
            ['show_memory', 'Memory'],
            ['show_disks', 'Disks'],
            ['show_network', 'Network'],
            ['show_sensors', 'Sensors'],
            ['show_battery', 'Power & Battery'],
            ['show_weather', 'Weather'],
            ['show_astronomy', 'Astronomy'],
            ['show_clock', 'Time'],
        ];
        for (const [key, title] of mods) {
            const row = new Adw.SwitchRow({title, active: !!cfg[key]});
            row.connect('notify::active', () => {
                cfg[key] = row.active;
                saveConfig(cfg);
            });
            modGroup.add(row);
        }
        genPage.add(modGroup);
        window.add(genPage);

        // Page 2: Composable Top Bar Token Studio
        const tokPage = new Adw.PreferencesPage({
            title: 'Top Bar Composer',
            icon_name: 'view-grid-symbolic',
        });
        for (const [key, catalog] of Object.entries(TOKEN_CATALOG)) {
            const grp = new Adw.PreferencesGroup({
                title: key.replace('_tokens', '').toUpperCase(),
                description: 'Add or remove icons, graphs, and measures for this top-bar section.',
            });
            const listBox = new Gtk.Box({spacing: 6, margin_top: 4, margin_bottom: 6});
            const rebuildChips = () => {
                let child = listBox.get_first_child();
                while (child) {
                    const next = child.get_next_sibling();
                    listBox.remove(child);
                    child = next;
                }
                const arr = cfg[key] || [];
                arr.forEach((tok, idx) => {
                    const btn = new Gtk.Button({label: `${tok} ×`});
                    btn.connect('clicked', () => {
                        if (arr.length > 1) {
                            arr.splice(idx, 1);
                            cfg[key] = arr;
                            saveConfig(cfg);
                            rebuildChips();
                        }
                    });
                    listBox.append(btn);
                });
            };
            rebuildChips();

            const addRow = new Adw.ComboRow({
                title: 'Add Icon / Measure (+)',
                model: Gtk.StringList.new(catalog),
            });
            const addBtn = new Gtk.Button({label: '+ Add', valign: Gtk.Align.CENTER});
            addBtn.connect('clicked', () => {
                const tok = catalog[addRow.selected];
                if (!cfg[key]) cfg[key] = [];
                if (cfg[key].length < 12) {
                    cfg[key].push(tok);
                    saveConfig(cfg);
                    rebuildChips();
                }
            });
            addRow.add_suffix(addBtn);

            const chipRow = new Adw.ActionRow({title: 'Active Bar Items'});
            chipRow.add_suffix(listBox);
            grp.add(chipRow);
            grp.add(addRow);
            tokPage.add(grp);
        }
        window.add(tokPage);
    }
}
