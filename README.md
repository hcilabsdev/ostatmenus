<p align="center">
  <img src="assets/logo.png" width="136" height="136" alt="OpenStatMenus Liquid Glass Logo" />
</p>

<h1 align="center">OpenStatMenus</h1>

<p align="center">
  <strong>A multi-operating system, 100% pure-Rust, fully free and open-source Liquid Glass system monitor inspired by iStat Menus.</strong>
</p>

OpenStatMenus brings real-time hardware telemetry, composable status bar widgets, interactive translucent Liquid Glass dashboards, hover-over-charts expanded history flyouts, detachable floating desktop widgets, a zero-dependency `btop`-style 24-bit Braille terminal console, and 30-day SQLite telemetry recording to **macOS**, **Windows 11**, **Linux (GNOME Shell 45–48)**, **Terminal / SSH (`btop` TUI)**, **iOS**, **iPadOS**, **tvOS (Apple TV 4K)**, **visionOS (Apple Vision Pro)**, **watchOS (Apple Watch)**, **Android (Phones & Pixel Tablet)**, and **Wear OS (Pixel Watch)**—with zero Electron, zero webviews, and zero proprietary runtime dependencies.

> **Disclaimer:** OpenStatMenus is an independent, clean-room, open-source project inspired by iStat Menus. It is not affiliated with, endorsed by, or associated with Bjango Pty Ltd.

---

## Screenshots Across All 12 Platforms

### Desktop & Terminal

<p align="center">
  <strong>macOS Live Menu Bar Strip (Composable Retina Tokens · <code>⌘ + Drag</code> Reorderable)</strong><br/>
  <img src="assets/screenshots/macos_menubar.png" alt="OpenStatMenus macOS Live Menu Bar Strip" />
</p>

<table>
  <tr>
    <td width="50%" align="center">
      <strong>macOS — CPU &amp; Cores Hover Flyouts &amp; Detached Widget</strong><br/>
      <img src="assets/screenshots/macos_popover_flyout.jpg" alt="OpenStatMenus on macOS — CPU Hover Flyouts and Detached Liquid Glass Widget" />
    </td>
    <td width="50%" align="center">
      <strong>macOS — 1:1 Synced Liquid Glass Studio</strong><br/>
      <img src="assets/screenshots/macos_studio.jpg" alt="OpenStatMenus on macOS — Liquid Glass Settings Studio" />
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <strong>Windows 11 — Upper-Right Bar, Acrylic Popover &amp; Flyout</strong><br/>
      <img src="assets/screenshots/windows11_popover.jpg" alt="OpenStatMenus on Windows 11 — Floating Bar and Popover" />
    </td>
    <td width="50%" align="center">
      <strong>Windows 11 — Settings Studio &amp; Detached Widget</strong><br/>
      <img src="assets/screenshots/windows11_studio.jpg" alt="OpenStatMenus on Windows 11 — Settings Studio and Detached Widget" />
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <strong>Linux (Ubuntu 24.04 · GNOME Shell 46) — Top Bar &amp; Studio</strong><br/>
      <img src="assets/screenshots/linux_gnome.jpg" alt="OpenStatMenus on Ubuntu 24.04 GNOME Shell 46" />
    </td>
    <td width="50%" align="center">
      <strong>Terminal Console (<code>ostatmenus tui</code> · 24-Bit Braille)</strong><br/>
      <img src="assets/screenshots/terminal_tui.png" alt="OpenStatMenus Terminal Console btop-style TUI" />
    </td>
  </tr>
</table>

### On-Demand Deep Inspectors, Activity Monitor & Network Analyzer (0% Background Overhead)

<table>
  <tr>
    <td width="25%" align="center">
      <strong>CPU Activity Monitor</strong><br/>
      <img src="assets/screenshots/macos_cpu_activity.jpg" alt="OpenStatMenus CPU Activity Monitor" />
    </td>
    <td width="25%" align="center">
      <strong>Network Analyzer · Info &amp; Speed</strong><br/>
      <img src="assets/screenshots/macos_network_info.jpg" alt="OpenStatMenus Network Analyzer Info and Speed Test" />
    </td>
    <td width="25%" align="center">
      <strong>Network Tools · IP Calc / MAC / DNS</strong><br/>
      <img src="assets/screenshots/macos_network_tools.jpg" alt="OpenStatMenus Network Analyzer Tools and IP Calculator" />
    </td>
    <td width="25%" align="center">
      <strong>Process ⇄ Open Port Sankey</strong><br/>
      <img src="assets/screenshots/macos_sankey_ports.jpg" alt="OpenStatMenus On-Demand Process to Open Port Sankey Diagram" />
    </td>
  </tr>
  <tr>
    <td width="50%" colspan="2" align="center">
      <strong>Storage Treemap (Space Map)</strong><br/>
      <img src="assets/screenshots/macos_spacemap_treemap.jpg" alt="OpenStatMenus On-Demand Storage Treemap" />
    </td>
    <td width="50%" colspan="2" align="center">
      <strong>Gross Breakdown &amp; NVMe SMART Health</strong><br/>
      <img src="assets/screenshots/macos_disks_smart.jpg" alt="OpenStatMenus Storage Breakdown and NVMe SMART Drive Health" />
    </td>
  </tr>
</table>

---

## 12-Platform Feature Parity Matrix

Every platform runs the same 100% pure-Rust `ostat-core` engine and implements maximum feature parity within each operating system's sandbox and hardware capabilities:

| Feature Suite | macOS | Windows 11 | Linux / GNOME 46 | Terminal (`btop` TUI) | iOS / iPadOS / visionOS | tvOS | Android / Pixel Tablet | watchOS / Wear OS |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| **CPU, GPU, Per-Core, Load & 30d History** | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ *(live)* |
| **Activity Monitor** *(PID, User, State, Size, Threads, CPU Time, Sort)* | ✅ | ✅ | ✅ | ✅ | ✅ *(Mach threads)* | ✅ *(Mach threads)* | ✅ | ✅ *(top proc)* |
| **Memory Pressure, Segments & Swap** | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| **Storage Breakdown & On-Demand Treemap** | ✅ | ✅ | ✅ | ✅ | ✅ *(+ Files Picker)* | ✅ | ✅ | ✅ *(SSD ring)* |
| **SSD / NVMe SMART Health** *(Wear, Temp, POH, TBW)* | ✅ | ✅ *(WMI)* | ✅ *(smartctl)* | ✅ | ℹ️ *(sandbox API)* | ℹ️ *(sandbox API)* | ℹ️ *(sandbox API)* | — |
| **Open Ports & File Locks Sankey** *(+ Desktop Admin Scan)* | ✅ | ✅ | ✅ | ✅ | ✅ *(sandbox FDs)* | ✅ *(sandbox FDs)* | ✅ | — |
| **Network Analyzer — Info** *(GW, DNS, Ext IP, Proxy, Boot RX/TX, SIM)* | ✅ | ✅ | ✅ | ✅ | ✅ *(+ Dual-SIM)* | ✅ | ✅ *(+ LinkProps/SIM)* | ✅ *(glance)* |
| **LAN Scanner + Bonjour (mDNS) + UPnP (SSDP)** | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — |
| **Query Tools** *(Ping, Route, Ports, Whois, DNS, MAC/OUI, IP Calc)* | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ *(Ping)* |
| **Internet Speed Test** *(Latency, Jitter, Down/Up Mbps)* | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — |
| **Sensors, Battery Cell Health & Bluetooth Batteries** | ✅ | ✅ *(WMI/PnP)* | ✅ *(sysfs/upower)* | ✅ | ✅ *(IOKit Power / UIDevice)* | ✅ | ✅ *(+ Android 14 cycles)* | ✅ |
| **System Insights, Weather, Astronomy & 5 Liquid Glass Themes** | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |

---

## Two Editions: Power Edition vs. Store Edition

OpenStatMenus ships two official build flavors from the same 100% pure-Rust codebase so power users get deep system diagnostics while App Store & Google Play builds remain 100% compliant with platform sandboxing rules:

| Capability | **Power Edition** *(Default · GitHub / Direct / Self-Signed)* | **Store Edition** *(App Store & Google Play Compliant)* |
|---|---|---|
| **Cargo Build Flag** | Default (`--features power`) | `--no-default-features --features store` |
| **Android APK Flavor** | `assemblePowerRelease` (`org.ostatmenus`) | `assembleStoreRelease` (`org.ostatmenus.store`) |
| **Apple XCFramework** | `./scripts/build_apple_xcframework.sh` | `./scripts/build_apple_xcframework.sh --store` |
| **Open Ports & File Locks Sankey** | Full host scan + on-demand **Admin Scan** (macOS Touch ID / Linux Polkit `pkexec` / Windows UAC) | Strictly sandbox-scoped sockets & file descriptors |
| **Storage Breakdown & Space Map Treemap** | Full home/drive scan + drill-in + iOS Files Folder Picker | Public `statvfs` breakdown + user-selected Folder Picker |
| **SSD / NVMe SMART Health** | Live NVMe Health %, Wear %, Spare %, Temp, TBW/TBR, Power-On Hours & Media Errors | Public volume health & encryption status |
| **Battery Health & Cell Diagnostics** | Cycles, Max/Design mAh, Voltage, Temp, Watts (IOKit / `/sys/class/power_supply` / WMI) | Public `UIDevice` / Android `BatteryManager` (incl. Android 14+ `EXTRA_CYCLE_COUNT`) |

### Spatial &amp; Living Room (visionOS &amp; tvOS)

<table>
  <tr>
    <td width="50%" align="center">
      <strong>visionOS — Apple Vision Pro Spatial Glass Window</strong><br/>
      <img src="assets/screenshots/visionos.jpg" alt="OpenStatMenus Spatial on Apple Vision Pro" />
    </td>
    <td width="50%" align="center">
      <strong>tvOS — Apple TV 4K Living-Room Dashboard</strong><br/>
      <img src="assets/screenshots/tvos.jpg" alt="OpenStatMenus on Apple TV 4K" />
    </td>
  </tr>
</table>

### Tablets (iPadOS &amp; Pixel Tablet)

<table>
  <tr>
    <td width="50%" align="center">
      <strong>iPadOS — iPad Pro M5 Stage Manager Layout</strong><br/>
      <img src="assets/screenshots/ipados.jpg" alt="OpenStatMenus on iPadOS" />
    </td>
    <td width="50%" align="center">
      <strong>Android Tablet — Pixel Tablet 3-Column Split Layout</strong><br/>
      <img src="assets/screenshots/android_tablet.png" alt="OpenStatMenus on Pixel Tablet" />
    </td>
  </tr>
</table>

### Phones &amp; Smartwatches (iOS, Android, watchOS &amp; Wear OS)

<table>
  <tr>
    <td width="28%" align="center">
      <strong>iOS (iPhone)</strong><br/>
      <img src="assets/screenshots/ios.jpg" alt="OpenStatMenus on iPhone" />
    </td>
    <td width="28%" align="center">
      <strong>Android (Phone)</strong><br/>
      <img src="assets/screenshots/android_phone.png" alt="OpenStatMenus on Android Phone" />
    </td>
    <td width="22%" align="center">
      <strong>watchOS (Apple Watch Ultra)</strong><br/>
      <img src="assets/screenshots/watchos.png" alt="OpenStatMenus on Apple Watch Ultra" />
    </td>
    <td width="22%" align="center">
      <strong>Wear OS (Pixel Watch)</strong><br/>
      <img src="assets/screenshots/wearos_watch.png" alt="OpenStatMenus on Wear OS Pixel Watch" />
    </td>
  </tr>
</table>

---

## Highlights

- **12 Platforms Supported**
  - **macOS (Apple Silicon & Intel):** Native `NSStatusItem` menu bar with `⌘ + Drag` icon reordering, true macOS Liquid Glass (`NSGlassEffectView` / `NSVisualEffectView`), CoreGraphics + CoreText 2× Retina rendering, IOKit / Mach / SMC / IOHID / IOReport telemetry.
  - **Windows 11 (ARM64 & x64):** Single self-contained pure-Rust `.exe` (~1.4–1.7 MB, zero external DLLs) using native Win32, GDI+, Windows 11 DWM Acrylic (`DWMWA_SYSTEMBACKDROP_TYPE`) + rounded corners, floating upper-right Liquid Glass strip, System Tray icon, `NtQuerySystemInformation` / `GlobalMemoryStatusEx` / `IOCTL_DISK_PERFORMANCE` / `GetIfTable2` / `winsqlite3.dll` telemetry.
  - **Linux (GNOME Shell 45 / 46 / 47 / 48):** Pure-Rust NDJSON daemon (`ostatmenus daemon`) paired with a native ESM GNOME Shell extension (`ostatmenus@ostatmenus.org`) + GTK4/Adwaita preferences window, Cairo top-bar tokens, `/proc` + `/sys` + `hwmon` + `drm` + `power_supply` telemetry.
  - **Terminal Console (`ostatmenus tui` / `btop`):** Zero-dependency pure-Rust 24-bit TrueColor TUI with 2×4 sub-pixel Unicode Braille stacked CPU & mirrored Network graphs, per-core gradient bars, live Health Score (`♥`), live process filter (`/`), Process Inspector (`Enter`), System Insights drawer (`i`), thread counts, NVMe latency, active sockets, sortable process table (`CPU/MEM/DISK/ENERGY`), SQLite multi-range switching (`1`–`5`), and all 5 Liquid Glass themes (`t`).
  - **iOS & iPadOS:** Native SwiftUI Liquid Glass app (`apple-app/`) linked to our pure-Rust 8-slice `OStatMobile.xcframework` (`ostat-core` + 30-day SQLite history), adaptive iPhone ticker + iPad `NavigationSplitView` Stage Manager layout, live interactive chart scrubbing, Metal GPU & `UIDevice` battery/thermal enrichments.
  - **tvOS (Apple TV 4K):** Native 10-foot living-room 4K Liquid Glass dashboard with Siri Remote Focus Engine navigation, 3-column telemetry grid, and layered 16:9 parallax `TVAppIcon.brandassets`.
  - **visionOS (Apple Vision Pro):** Native spatial `.glassBackgroundEffect()` window with a floating bottom `.ornament()` module switcher and 3D `VisionAppIcon.solidimagestack`.
  - **watchOS (Apple Watch Ultra & Series):** Standalone native SwiftUI Watch app (`OStatMenusWatch`) with triple concentric telemetry rings (`CPU · MEM · BAT`), Digital Crown vertical paging across 6 live views, and pure-Rust telemetry.
  - **Android (Phones, Pixel Tablet & Wear OS / Pixel Watch):** Universal native Kotlin + Jetpack Compose Material 3 Liquid Glass APK (`android-app/`) linked via zero-crate JNI to `libostat_mobile.so` (`arm64-v8a` & `x86_64`), automatically adapting between Phone, Pixel Tablet split-sidebar + 3-column grid, and circular Wear OS Pixel Watch triple-ring UI!
- **10 Interactive Modules + Combined Mode + System Health & Bottleneck Insights**
  - **System Health & Insights Engine:** Real-time 0–100 Health Score, Grade (`Optimal` → `Critical`), dominant bottleneck diagnosis, and prioritized actionable findings naming the actual culprit process, volume, thermal zone, or network link across all 12 platforms.
  - **CPU & GPU:** Stacked User/System histograms, per-core circular rings (P-core / E-core aware on Apple Silicon), clock frequency (GHz), total processes & threads, GPU utilization/VRAM/temp/FPS gauges, top CPU & GPU processes, load average, uptime.
  - **Memory:** Multi-segment pressure ring (App, Wired, Compressed, Cached), pressure timeline, Swap, page-ins/page-outs, top memory processes.
  - **Disks:** Volume capacity rings, centered mirrored Read/Write waveform, IOPS & real hardware avg Read/Write latency (ms), SMART/health status, top disk I/O processes.
  - **Network:** Primary interface, local IPv4/IPv6 & public IP (click to copy), live ping + jitter (ms) sparkline, Wi-Fi SNR & link rate, active TCP/UDP socket counts, centered mirrored Download/Upload waveform.
  - **Sensors:** Clean human-readable hardware thermal clusters, fan RPM gauges, system power (Watts), voltages & currents.
  - **Battery & Power:** Charge gauge, AC/Battery source, time remaining, cycle count, health %, power draw, Bluetooth peripheral batteries.
  - **Weather:** Live Open-Meteo current conditions, 12-hour forecast, 7-day forecast (no API key required).
  - **Astronomy:** Astronomical Moon phase disc, Sunrise/Sunset, Golden Hour, Daylight duration.
  - **Time:** Digital clock, interactive monthly calendar, customizable World Clocks.
  - **Combined:** Unified multi-section overview.
- **Liquid Glass Studio Customization**
  - **Composable Bar Builder:** Drag to reorder tokens, click to remove, and click **`+`** for a scrollable graphical token picker with live miniature previews.
  - **1:1 Synced Live Preview:** Settings Studio renders the real live module view in real time.
  - **Hover-Over-Charts Flyouts:** Hover over any chart to open a 96-bar expanded detail flyout with interactive mouse crosshair scrubbing and `Live | 1h | 24h | 7d | 30d` SQLite history ranges.
  - **Detachable Desktop Widgets:** Drag any open popover or click its pop-out icon to pin it anywhere on your desktop with Always-on-Top and Close controls.
  - **5 Liquid Glass Themes:** Liquid Glass Dark, Liquid Glass Light, Midnight OLED, Nord Frost, and Sunset Glass.
  - **Threshold Alerts & Notifications:** Native OS notifications (`osascript` on macOS, `notify-send` on Linux, Windows Toast on Windows 11).

---

## Download & Install (No Compiler Required)

Grab the ready-to-run build for your OS from [**GitHub Releases**](https://github.com/hcilabsdev/ostatmenus/releases/latest):

| Platform | Download | How to Install |
| :--- | :--- | :--- |
| **macOS (Apple Silicon & Intel)** | `OStatMenus-v0.2.0-macos-arm64.dmg` / `macos-x64.dmg` | Open the `.dmg`, drag **OStatMenus.app** into **Applications**, and launch. *(If Gatekeeper prompts: right-click → Open, or `xattr -cr /Applications/OStatMenus.app`.)* |
| **Windows 11 (x64 · Intel/AMD)** | `OStatMenus-v0.2.0-windows-x64.exe` | Double-click `OStatMenus.exe`—zero installer or DLLs required. Appears in the upper-right corner and System Tray. |
| **Windows 11 (ARM64)** | `OStatMenus-v0.2.0-windows-arm64.exe` | Double-click `OStatMenus.exe`—native ARM64 binary, zero dependencies. |
| **iOS & iPadOS (iPhone & iPad)** | `OStatMenus-v0.2.0-ios-ipados.ipa` | Sideload with AltStore / SideStore / Sideloadly, or open `apple-app/OStatMenus.xcodeproj` in Xcode to run directly. |
| **tvOS (Apple TV 4K)** | `OStatMenus-v0.2.0-tvos.ipa` | Install via Xcode / Apple Configurator, or open `apple-app/OStatMenus.xcodeproj` in Xcode (Apple TV target). |
| **visionOS (Apple Vision Pro)** | `OStatMenus-v0.2.0-visionos.ipa` | Install via Xcode / Apple Configurator, or open `apple-app/OStatMenus.xcodeproj` in Xcode (Vision Pro target). |
| **watchOS (Apple Watch)** | `OStatMenus-v0.2.0-watchos.ipa` | Install via Xcode (`OStatMenusWatch` standalone target) onto Apple Watch Ultra / Series. |
| **Android (Phones, Pixel Tablet & Wear OS)** | `OStatMenus-v0.2.0-android.apk` | Universal APK—install on Android Phone, Pixel Tablet, or Pixel Watch (Wear OS) with native `arm64-v8a` & `x86_64` Rust JNI. |
| **Terminal Console (`btop` TUI)** | Included in macOS, Linux & Windows binaries | Run `ostatmenus tui` (or `ostatmenus btop`) in any TrueColor terminal or SSH session (`t` theme, `1-5` range, `s` sort, `q` quit). |
| **Linux (GNOME Shell 45–48)** | `OStatMenus-v0.2.0-linux-x64-gnome.tar.gz` / `linux-gnome-src.tar.gz` | Extract and run `./scripts/install_gnome.sh`, log out/in once on Wayland, then `gnome-extensions enable ostatmenus@ostatmenus.org`. |

---

## Build from Source

### macOS
```bash
# Build release binary and package OStatMenus.app (ad-hoc signed)
./scripts/bundle_app.sh
open ./OStatMenus.app
```

### Linux (Ubuntu / Fedora / Arch — GNOME Shell 45–48)
```bash
./scripts/install_gnome.sh
```
On Wayland, log out and log back in once so GNOME Shell discovers the new extension, then run:
```bash
gnome-extensions enable ostatmenus@ostatmenus.org
```
Open preferences anytime with:
```bash
gnome-extensions prefs ostatmenus@ostatmenus.org
```

### Windows 11
Build natively on Windows with Rust (`cargo build --release`), or cross-compile a native Windows 11 ARM64 binary from macOS/Linux using Zig:
```bash
./scripts/build_windows_arm64.sh
# Output: dist/OStatMenus-arm64.exe
```
Run `OStatMenus.exe`—it launches in the upper-right corner of your desktop with a System Tray icon. Drag the 6-dot grip to reposition it anywhere (saved automatically), click any module for its Acrylic Liquid Glass popover, or right-click to open Settings Studio.

### CLI Modes (All Operating Systems)
```bash
ostatmenus snapshot [--json]          # Print a live telemetry snapshot
ostatmenus watch [--interval 2]       # Live terminal dashboard
ostatmenus triage [--json]            # Netflix First-5-Minutes 10-step USE triage playbook
ostatmenus bench [--mode random]      # Blackmagic-style disk speed test (Sequential/Random/Mixed)
ostatmenus iperf3 <host> [-R] [-P 4]  # Pure-Rust iPerf3 client (or `--server` peer server on :5201)
ostatmenus history [--limit 20]       # Inspect recorded SQLite history
ostatmenus daemon [--interval 2]      # NDJSON telemetry stream (used by GNOME extension)
```

---

## Workspace Layout

```text
ostatmenus/
├── Cargo.toml                         # Rust workspace (Apache-2.0)
├── crates/
│   ├── ostat-core/                    # Native OS telemetry (macOS, Linux, Windows), Weather, Astronomy, Alerts
│   ├── ostat-history/                 # 30-day multi-table SQLite rollup store (sqlite3 / winsqlite3.dll)
│   └── ostat-app/                     # Unified Liquid Glass renderer, macOS AppKit host, Windows Win32/DWM host, GNOME daemon & CLI
├── gnome-extension/
│   └── ostatmenus@ostatmenus.org/     # Native GNOME Shell 45–48 ESM extension + GTK4/Adwaita prefs
└── scripts/
    ├── system_regression_test.py      # Automated 8-gate cross-platform parity & system regression test suite
    ├── bundle_app.sh                  # macOS .app packager + icon generator
    ├── install_gnome.sh               # Linux + GNOME Shell installer
    └── build_windows_arm64.sh         # Windows 11 ARM64 cross-builder via Zig
```

---

## Automated System Regression & Parity Test Suite

To prevent cross-platform feature drift, Store-compliance regressions, or silent platform breaks, run the permanent 8-gate regression suite (also enforced automatically in GitHub Actions CI on macOS, Linux, and Windows):

```bash
# Full 8-gate suite (Parity Matrix, Store Compliance, Rust Core/TUI/Desktop, GNOME JS, Android APKs + aapt2 Audit, Apple iOS/tvOS/visionOS/watchOS, Live Device Health)
python3 scripts/system_regression_test.py --verbose --json

# Fast local check (~10s: Parity Matrix, Compliance, Rust Workspace, Daemon JSON-RPC, TUI, GNOME JS)
python3 scripts/system_regression_test.py --fast --verbose
```

---

## Roadmap

- **Headless Agent Environment & Optional MCP Server (`ostatmenus headless` / `ostatmenus mcp`):**
  - Full headless, scriptable CLI & JSON-RPC / stdio **Model Context Protocol (MCP)** service that can be optionally enabled on desktop, Linux, and Power-edition devices so AI coding and ops agents (Antigravity, Cursor, JetSki, FlatCo, Claude Code, Codex, etc.) can directly query live telemetry, run the Netflix First-5-Minutes triage playbook, inspect open ports & file locks, run Disk Speed Tests, execute iPerf3 / Ping Pro / Traceroute / LAN scans, and diagnose bottlenecks programmatically.
- **Peer-to-Peer Performance Mesh Network:**
  - Automatic LAN & VPN/Tailscale discovery of OpenStatMenus nodes across macOS, Linux, Windows, iOS, and Android to establish an opt-in peer-to-peer mesh where continuous or on-demand cross-node iPerf3 throughput, latency, jitter, and packet-loss heatmaps are measured between every pair of devices.
- **Geekbench-Style Compute Benchmarks (Single-Core CPU, Multi-Core CPU & GPU Compute):**
  - On-demand, reproducible compute benchmark suite covering Single-Core CPU, Multi-Core CPU, and GPU Compute (Metal / Vulkan / OpenCL) across real sub-workloads (AES/SHA crypto, compression, parsing, ray tracing, matrix/GEMM & ML inference, FFT/image filtering), calibrated with a geometric-mean reference baseline so users get directly comparable Single-Core, Multi-Core, and GPU scores alongside thermal/throttling curves.

---

## License

Licensed under the **Apache License, Version 2.0** ([LICENSE](LICENSE)). Free to use, modify, and distribute.
