<p align="center">
  <img src="assets/logo.png" width="132" height="132" alt="OpenStatMenus Liquid Glass Logo" />
</p>

<h1 align="center">OpenStatMenus</h1>

<p align="center">
  <strong>One clean-room, 100% pure-Rust, free & open-source Liquid Glass system monitor, compute benchmark, disk speed tester, storage treemap, and network analyzer — unified across 12 platforms.</strong>
</p>

<p align="center">
  <a href="https://openstatmenus.org/"><img src="https://img.shields.io/badge/website-OpenStatMenus-7C5CFF?style=for-the-badge" alt="OpenStatMenus Website" /></a>
  <a href="https://github.com/hcilabsdev/ostatmenus/releases/latest"><img src="https://img.shields.io/badge/release-v0.3.2-4C8DFF?style=for-the-badge" alt="Release v0.3.2" /></a>
  <a href="https://github.com/hcilabsdev/ostatmenus/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/hcilabsdev/ostatmenus/ci.yml?branch=main&style=for-the-badge&label=CI" alt="CI Status" /></a>
  <a href="https://glama.ai/mcp/servers/hcilabsdev/ostatmenus"><img src="https://img.shields.io/badge/MCP-Glama%20Rated%20A-00C896?style=for-the-badge" alt="Glama MCP Server Rated A" /></a>
  <a href="https://mcpservers.org/servers/hcilabsdev/ostatmenus"><img src="https://img.shields.io/badge/MCP-mcpservers.org-2563EB?style=for-the-badge" alt="Listed on mcpservers.org" /></a>
  <a href="https://play.google.com/store/apps/details?id=org.ostatmenus.store"><img src="https://img.shields.io/badge/Google%20Play-Live-34A853?style=for-the-badge&logo=google-play&logoColor=white" alt="Get it on Google Play" /></a>
  <a href="https://community.chocolatey.org/packages/openstatmenus/0.3.2"><img src="https://img.shields.io/badge/Chocolatey-v0.3.2-80B5E3?style=for-the-badge" alt="Chocolatey v0.3.2" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache%202.0-2EE59D?style=for-the-badge" alt="Apache-2.0 License" /></a>
  <img src="https://img.shields.io/badge/platforms-12%20Native%20Targets-F55698?style=for-the-badge" alt="12 Native Platforms" />
  <img src="https://img.shields.io/badge/core-100%25%20Pure%20Rust-FF8B3D?style=for-the-badge" alt="100% Pure Rust" />
</p>

---

## Why OpenStatMenus?

Most people juggle **six separate paid apps** just to understand what their machines are doing — a menu bar monitor, a CPU/GPU benchmark utility, a disk speed tester, a network/LAN scanner, a storage treemap tool, and a terminal console — and almost none of them share data, design language, or platform reach.

**OpenStatMenus replaces all of them with one clean-room, pure-Rust engineering suite:**

- **All-In-One Diagnostics, Zero Idle Overhead:** Live 1 Hz telemetry runs directly against native OS kernels (macOS Mach/SMC/IOReport/Metal, Linux `/proc`/`/sys`/hwmon/DRM, Windows NTAPI/Win32/IP Helper). Heavy tools — **Metal/FP32 Compute Benchmarks**, **NVMe Disk Speed Tests**, **Multi-CDN Internet & iPerf3 Speed Tests**, **Custom CIDR LAN Scans**, **Storage Treemaps**, **Port/File-Lock Sankey Tracing**, and the **10-Step First-5-Minutes Triage Playbook** — consume **0% CPU** until you actively click them.
- **Unmatched Spatial Computing (`visionOS`):** The flagship monitor for **Apple Vision Pro**, featuring a borderless **Floating Spatial Status Bar** (`Float Bar` / `Bar Only`) with a live 12-bar CPU histogram that floats above your Mac Virtual Display and drops open interactive **Liquid Glass detail flyouts** on pinch.
- **100% Pure Rust + Native OS UIs — Zero Electron, Zero WebViews:** Tiny binaries (~2–3 MB on desktop), razor-sharp 2× Retina rendering, native Metal GPU shaders, native AppKit / Win32 Acrylic / GNOME Shell ESM / SwiftUI / Jetpack Compose frontends, and a 24-bit Braille SSH terminal console.
- **30-Day Local SQLite Telemetry & Run History:** Click any graph to pop out expanded Live / 1h / 24h / 7d / 30d history flyouts, or track Compute Benchmark deltas across runs.
- **Dual Editions (Store & Power):** Transparent separation between 100% App Store / Google Play compliant **Store** builds and unrestricted **Power** builds (Always-On-Top PiP HUD, elevated admin/Shizuku port & lock inspection, full-volume scans).

---

## Feature Showcase (Live 2× Retina Captures)

### 1. Built-In Benchmarks & Speed Test Studio
Run deterministic **Single-Core CPU**, **Multi-Core CPU** (with true scaling ratio), **STREAM Memory Bandwidth (GB/s) & Random Pointer Latency (ns)**, and **Native Metal GPU Compute (Multi-TFLOP/s)** alongside an **NVMe Disk Speed Test** (Sequential / Random 4K / Mixed + ProRes/RAW 4K & 8K Video Readiness Matrix) and **Multi-CDN Internet + Pure-Rust iPerf3 Speed Test** with reverse (`-R`) & live area curves.

<p align="center">
  <img src="assets/screenshots/showcase_benchmarks.jpg" alt="OpenStatMenus Benchmarks & Speed Test Studio — Metal GPU Compute, NVMe Disk Speed Test, and Internet/iPerf3 Speed Test" width="100%" />
</p>

### 2. Integrated Network Analyzer, Vector World GeoIP Map & Traffic Sankey
Trace every active app-to-remote-host connection in an interactive **Traffic Flow Sankey** (click to pop out full detail), pinpoint public IP & traceroute hops on a **Vector World Coastlines GeoIP Map**, sweep any **Custom LAN CIDR or IP Range** (`10.0.0.0/22`, `192.168.1.10-50`, multi-range) with live progress & service badges, drill into Bonjour / UPnP devices, and run powered-up ICMP/TCP/UDP Ping (p50/p95/jitter grade), 65,535-Port Scan, DNS, and WHOIS.

<p align="center">
  <img src="assets/screenshots/showcase_network_suite.jpg" alt="OpenStatMenus Network Analyzer — Vector World GeoIP Map, Expanded Traffic Flow Sankey, and Custom CIDR LAN Scanner" width="100%" />
</p>

### 3. Deep System Triage, Storage Treemap & File Lock Tracing
Diagnose sluggish hosts in seconds with the **10-Step First-5-Minutes USE Triage Playbook** (foldable play-by-play diagnostics for `uptime`, `dmesg`, `vmstat`, `mpstat`, `pidstat`, `iostat`, `free`, `sar`, `top`), map disk usage with an interactive **Storage Space Map Treemap** (one-click **Copy Path** or **Open in Finder / Explorer / Files**), and uncover which process holds any port or file lock via **Sankey Ribbon Diagrams**.

<p align="center">
  <img src="assets/screenshots/showcase_deep_inspection.jpg" alt="OpenStatMenus Deep Inspection — First 5 Minutes Triage Playbook, Storage Treemap, and Open Files & Locks Sankey" width="100%" />
</p>

---

## Flagship Spatial Computing — Apple Vision Pro (`visionOS`)

OpenStatMenus was engineered from day one for spatial glass on **Apple Vision Pro**. Use the full multi-card spatial dashboard, or pinch **Float Bar** / **Bar Only** to hover a razor-thin translucent **Floating Spatial Status Bar** anywhere in your room (e.g., right above your Mac Virtual Display) — pinching any live stat opens its interactive **580 × 600 Liquid Glass Detail Flyout** directly beneath the bar.

<p align="center">
  <img src="assets/screenshots/visionos.jpg" alt="OpenStatMenus Spatial on Apple Vision Pro" width="92%" />
</p>

---

## All 12 Native Platforms

### Desktop & Terminal

<p align="center">
  <strong>macOS Live Menu Bar Strip (Composable Retina Tokens · <code>⌘ + Drag</code> Reorderable)</strong><br/>
  <img src="assets/screenshots/macos_menubar.png" alt="OpenStatMenus macOS Live Menu Bar Strip" />
</p>

| macOS Liquid Glass Popover & Click-Out Flyout | macOS Settings Studio (`+` Token Builder) |
| :---: | :---: |
| <img src="assets/screenshots/macos_popover_flyout.jpg" alt="OpenStatMenus macOS Popover and Detail Flyout" width="460" /> | <img src="assets/screenshots/macos_studio.jpg" alt="OpenStatMenus macOS Settings Studio" width="460" /> |

| Windows 11 Native Acrylic Popover | Windows 11 Settings Studio |
| :---: | :---: |
| <img src="assets/screenshots/windows11_popover.jpg" alt="OpenStatMenus Windows 11 Popover" width="460" /> | <img src="assets/screenshots/windows11_studio.jpg" alt="OpenStatMenus Windows 11 Settings Studio" width="460" /> |

| Linux (Ubuntu 24.04 · GNOME Shell 45–48) | Terminal / SSH Console (24-Bit Braille TUI) |
| :---: | :---: |
| <img src="assets/screenshots/linux_gnome.jpg" alt="OpenStatMenus Linux GNOME Shell 46" width="460" /> | <img src="assets/screenshots/terminal_tui.png" alt="OpenStatMenus Terminal TUI" width="460" /> |

### Mobile, Tablet, TV & Wearables

- **iPadOS:** Adaptive Split View, **Floating Status Bar Window** (`Float Bar`) for Stage Manager & Windowed Mode, Slide Over layout, **Always-On-Top PiP Telemetry HUD** (Power Edition), and Small / Medium / Large / **Extra Large** Home Screen & Lock Screen **Overview Rings Widgets**.
- **iOS:** Full Liquid Glass mobile suite, native Metal GPU Compute Benchmark, **Always-On-Top PiP HUD** (Power Edition), and Home Screen & Lock Screen **Overview Rings Widgets**.
- **watchOS (Apple Watch Ultra & Series, `arm64` + `arm64_32`):** Triple Concentric Overview Rings dashboard + **WidgetKit Complication & Smart Stack Widget** (Circular, Modular Ultra Rectangular, Corner, and Inline — Night Mode aware!).
- **tvOS (Apple TV 4K):** 10-foot Focus Engine living-room dashboard.
- **Android (Phones, Foldables & Tablets) & Wear OS:** Native Jetpack Compose Liquid Glass UI + Rust JNI engine, with isolated **Store** (Play-compliant) and **Power** (Shizuku/root) builds.

| iPadOS (Floating Bar · PiP HUD · Widgets) | Apple TV 4K (`tvOS` 10-Foot Dashboard) |
| :---: | :---: |
| <img src="assets/screenshots/ipados.jpg" alt="OpenStatMenus iPadOS" width="460" /> | <img src="assets/screenshots/tvos.jpg" alt="OpenStatMenus tvOS" width="460" /> |

| iPhone (`iOS`) | Android Phone | Android Tablet |
| :---: | :---: | :---: |
| <img src="assets/screenshots/ios.jpg" alt="OpenStatMenus iOS" width="240" /> | <img src="assets/screenshots/android_phone.png" alt="OpenStatMenus Android Phone" width="240" /> | <img src="assets/screenshots/android_tablet.png" alt="OpenStatMenus Android Tablet" width="320" /> |

| Apple Watch (`watchOS` + Complication) | Pixel Watch (`Wear OS`) |
| :---: | :---: |
| <img src="assets/screenshots/watchos.png" alt="OpenStatMenus watchOS" width="220" /> | <img src="assets/screenshots/wearos_watch.png" alt="OpenStatMenus Wear OS" width="220" /> |

---

## Feature & Platform Parity Matrix

| Capability | macOS | Windows 11 | Linux / GNOME | Terminal TUI | visionOS | iPadOS / iOS | watchOS | tvOS | Android / Wear OS |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Live CPU, GPU, Memory, Disk, Net, Thermal, Battery** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Composable Status Bar / Floating Bar + Click Flyouts** | ✓ | ✓ | ✓ | — | ✓ *(Spatial)* | ✓ *(iPad Bar + PiP)* | Complication | — | ✓ |
| **Compute Benchmark (CPU 1T/MT, Memory, GPU)** | ✓ *(Metal)* | ✓ | ✓ | CLI | ✓ *(Metal)* | ✓ *(Metal)* | — | ✓ *(Metal)* | ✓ |
| **Benchmark Score History & Hardware Tier Comparison** | ✓ | ✓ | ✓ | CLI | ✓ | ✓ | — | ✓ | ✓ |
| **Disk Speed Test (Seq/Rand4K/Mixed + Video Matrix)** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | — | ✓ | ✓ |
| **Internet Speed Test (Multi-CDN) + Pure-Rust iPerf3 (`-R`)** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | — | ✓ | ✓ |
| **LAN & Custom CIDR Scanner + Bonjour + UPnP Drill-Down** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | Ping | ✓ | ✓ |
| **Vector World GeoIP Map + Traffic/Ports/Locks Sankeys** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | — | ✓ | ✓ |
| **Storage Space Map Treemap (Copy Path / Reveal in Files)** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | — | ✓ | ✓ |
| **First 5 Minutes 10-Step USE Triage Playbook** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | — | ✓ | ✓ |
| **VPN-Aware Live Indicator & Interface Detection** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Home / Lock Screen Widgets & Watch Complications** | Desktop | Desktop | Top Bar | — | Spatial Bar | ✓ *(S/M/L/XL + Lock)* | ✓ *(4 Families)* | — | ✓ |

---

## Quick Install & Downloads

Grab prebuilt binaries directly from the **[Latest GitHub Release (v0.3.2)](https://github.com/hcilabsdev/ostatmenus/releases/latest)** — verified with `SHA256SUMS.txt` — or build from source in seconds:

### macOS (Apple Silicon — Developer ID Signed & Apple-Notarized)
```bash
# Option 1: Install via Homebrew Tap (macOS menu bar app + `ostatmenus` CLI & MCP server)
brew install --cask hcilabsdev/ostatmenus/openstatmenus

# Option 2: CLI + Braille TUI + MCP server only (macOS & Linux, built from source)
brew install hcilabsdev/ostatmenus/ostatmenus

# Option 3: Download Apple-notarized OpenStatMenus-v0.3.2-macos-arm64.dmg from Releases and drag to /Applications
# Option 4: Build & package from source
git clone https://github.com/hcilabsdev/ostatmenus.git && cd ostatmenus
./scripts/bundle_app.sh && open OStatMenus.app
```

### Linux (Ubuntu / Fedora / Arch + GNOME Shell 45–48) & Any Rust Host
```bash
# Option 1: Install CLI + Braille TUI + MCP server from Crates.io (macOS, Linux, Windows)
cargo install ostat-app

# Option 2: Install full Linux + GNOME Shell 45–48 top-bar extension from source
git clone https://github.com/hcilabsdev/ostatmenus.git && cd ostatmenus
./scripts/install_gnome.sh
```
*(Or extract `OpenStatMenus-v0.3.2-linux-arm64.tar.gz` from Releases — packaging manifests for APT/DEB, RPM, AUR, Nix Flake, Flatpak, and Snap are in `packaging/`.)*

### Windows 11 (`x86_64` & `ARM64`)
```powershell
# Option 1: Install via Chocolatey (official community package)
choco install openstatmenus

# Option 2: Install via Scoop Bucket
scoop bucket add ostatmenus https://github.com/hcilabsdev/scoop-ostatmenus
scoop install ostatmenus/openstatmenus

# Option 3: Download OpenStatMenus-v0.3.2-windows-x64.exe or OpenStatMenus-v0.3.2-windows-arm64.exe from Releases
```
Launches straight into your desktop with a native Acrylic floating bar & System Tray icon. *(Winget PR `OpenStatMenus.OpenStatMenus` is in review.)*

### Apple Mobile / Spatial / TV / Watch & Android
- **Android:** Install directly from the **[Google Play Store](https://play.google.com/store/apps/details?id=org.ostatmenus.store)** (`org.ostatmenus.store`), or sideload `OpenStatMenus-v0.3.2-android-power.apk` (full Shizuku/Power edition) from Releases.
- **iOS / iPadOS / visionOS / tvOS / watchOS:** Open `apple-app/OStatMenus.xcodeproj` in Xcode, pick your Team, and run on any Apple device — or sign the prebuilt `.ipa`s from Releases.

---

## AI Agents, MCP Server & Bundled Agent Skills

<p>
  <a href="https://glama.ai/mcp/servers/hcilabsdev/ostatmenus"><img src="https://glama.ai/mcp/servers/hcilabsdev/ostatmenus/badges/score.svg" alt="OpenStatMenus MCP server rated A on Glama" height="24" /></a>
  <a href="https://mcpservers.org/servers/hcilabsdev/ostatmenus"><img src="https://mcpservers.org/badge.svg" alt="Listed on mcpservers.org" height="24" /></a>
</p>

OpenStatMenus ships with a **zero-dependency pure-Rust Model Context Protocol (MCP) server** and a **bundled Agent Skill (`SKILL.md`)** so AI coding and ops agents (Antigravity, Claude Desktop, Claude Code, Cursor, Codex, Windsurf, Zed) can diagnose slow machines, hunt down port conflicts or locked files, debug VPN/DNS/LAN issues, and run benchmarks directly:

```bash
# 1. Start the pure-Rust MCP server (stdio JSON-RPC 2.0)
ostatmenus mcp

# 2. Privacy & Production Flags
ostatmenus mcp --redact                  # Scrubs IPs, MACs, SSIDs & user paths before leaving host
ostatmenus mcp --read-only               # Disables active probes/benchmarks (passive telemetry & triage only)
ostatmenus mcp --http 127.0.0.1:7878     # Opt-in localhost Streamable HTTP transport (+ optional --token)

# 3. Print copy-paste MCP configs & install the bundled Agent Skill (SKILL.md)
ostatmenus mcp-config --redact
ostatmenus skills install --target all   # Installs to ~/.agents, ~/.gemini, ~/.claude, ~/.cursor & ~/.codex
```

**14 MCP Tools · 5 Live Resources · 3 Diagnostic Prompts:**
- **Telemetry & Triage:** `get_telemetry_snapshot`, `run_first_five_minutes_triage`, `get_system_report`, `check_health_gate`, `query_history`
- **Deep Inspection:** `inspect_ports_and_files`, `get_storage_spacemap`
- **Network Analyzer:** `get_network_info`, `run_network_tool` (Ping/DNS/Ports/Route/Whois/MAC/IP Calc/GeoIP), `scan_lan_devices` (LAN/Bonjour/UPnP)
- **Benchmarks & Speed Tests:** `run_compute_benchmark`, `run_disk_speed_test`, `run_internet_speed_test`, `run_iperf3_test`
- **Agent Skill:** [skills/openstatmenus/SKILL.md](skills/openstatmenus/SKILL.md) encodes the complete USE triage, port/lock debugging, network diagnosis, and privacy guardrail playbooks for agent-driven workflows.

---

## CLI & Headless Modes (All Desktop OSes)

```bash
ostatmenus                            # Launch native GUI / menu bar host
ostatmenus tui                        # 24-bit Braille interactive terminal console
ostatmenus mcp [--redact --read-only] # Pure-Rust MCP server (stdio or --http 127.0.0.1:7878)
ostatmenus mcp-config [--redact]      # Print ready-to-paste MCP configs for AI agents
ostatmenus skills install             # Install bundled SKILL.md for Antigravity/Claude/Cursor/Codex
ostatmenus snapshot [--json]          # Live hardware telemetry snapshot
ostatmenus sysbench [--json]          # CPU Single/Multi, Memory GB/s & ns, and Native Metal/FP32 GPU benchmark
ostatmenus bench [--mode random]      # On-demand Disk Speed Test (Sequential / Random 4K / Mixed)
ostatmenus triage [--json]            # 10-step First-5-Minutes USE performance triage playbook
ostatmenus iperf3 <host> [-R] [-P 4]  # Pure-Rust iPerf3 client (or `--server` peer server on :5201)
ostatmenus net <action> [args...]     # Network Analyzer (info, lan, bonjour, upnp, ping, ports, route, speed, whois)
ostatmenus spacemap [path] [--json]   # On-demand storage treemap breakdown
ostatmenus ports | files [--json]     # Open sockets and locked file descriptors per process
ostatmenus lang [auto|es|ja|zh-CN|…]  # Switch UI language (12 languages built in + Auto OS locale)
ostatmenus config export [file]       # Export / import / reset JSON settings for dotfile sync
ostatmenus update-check [--json]      # On-demand GitHub Releases update check (zero background pings)
ostatmenus history [--limit 20]       # Query 30-day SQLite telemetry rollups
ostatmenus daemon [--interval 2]      # Bidirectional NDJSON stream (powers GNOME Shell extension)
```

---

## Automated 8-Gate System Regression & Parity Suite

Every push runs our automated regression suite in **GitHub Actions CI across macOS, Linux, and Windows**, enforcing **32 cross-platform parity contracts**, brand/Store compliance guards, Rust Store/Power feature gates, unit tests, daemon JSON-RPC, MCP JSON-RPC 2.0, TUI ANSI, and GNOME Shell syntax:

```bash
# Fast local verification (~20s)
python3 scripts/system_regression_test.py --fast --verbose

# Full 8-gate suite (includes Android aapt2 Play audit & Apple Xcode multi-platform builds)
python3 scripts/system_regression_test.py --verbose --json
```

---

## Roadmap

- **Peer-to-Peer Performance Mesh Network:** Opt-in LAN & VPN discovery of OpenStatMenus nodes across desktop, mobile, and spatial devices for automated cross-node iPerf3 throughput, latency, jitter, and packet-loss heatmaps.
- **Store Edition Official Listings:** Publishing the 100% sandbox-compliant Store Edition builds on the Apple App Store (macOS / iOS / iPadOS / visionOS / tvOS / watchOS) and Google Play Store alongside the full GitHub Power Edition releases.

---

## License, Privacy & Trademarks

Licensed under the **Apache License, Version 2.0** ([LICENSE](LICENSE)). 100% free, clean-room, and open source. See [PRIVACY.md](PRIVACY.md) (zero data collection) and [NOTICE](NOTICE) (trademark notice under Apache 2.0 Section 6).
