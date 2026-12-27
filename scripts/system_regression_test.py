#!/usr/bin/env python3
"""
OpenStatMenus — Automated Cross-Platform System Regression & Parity Test Suite.

Maintains feature parity, Store vs. Power flavor compliance, branding integrity,
compilation health, headless UI/TUI/Daemon usability smoke tests, and live device
checks across all 12 platforms:
  macOS · Windows 11 · Linux/GNOME · Console TUI (btop) ·
  iOS · iPadOS · tvOS · visionOS · watchOS ·
  Android Phone · Android Tablet · Wear OS

Usage:
  python3 scripts/system_regression_test.py            # Full suite (default)
  python3 scripts/system_regression_test.py --fast     # Parity + compliance + Rust + GNOME JS (~10s)
  python3 scripts/system_regression_test.py --ci       # CI-safe (no local Xcode/Android device steps unless present)
  python3 scripts/system_regression_test.py --json     # Also write JSON report to /tmp/ostat_regression_report.json
"""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass, asdict
from typing import Callable, List, Optional, Tuple

ROOT = pathlib.Path(__file__).resolve().parent.parent


@dataclass
class GateResult:
    name: str
    status: str  # PASS, FAIL, SKIP
    duration_s: float
    details: str = ""


class RegressionRunner:
    def __init__(self, fast: bool, ci: bool, verbose: bool) -> None:
        self.fast = fast
        self.ci = ci
        self.verbose = verbose
        self.results: List[GateResult] = []
        self.env = os.environ.copy()
        # Ensure Homebrew Java 17 & Android SDK are discoverable on macOS developer hosts
        java17 = pathlib.Path("/opt/homebrew/opt/openjdk@17/libexec/openjdk.jdk/Contents/Home")
        if java17.exists() and not self.env.get("JAVA_HOME"):
            self.env["JAVA_HOME"] = str(java17)
        android_sdk = pathlib.Path.home() / "Library" / "Android" / "sdk"
        if android_sdk.exists() and not self.env.get("ANDROID_HOME"):
            self.env["ANDROID_HOME"] = str(android_sdk)
        extra_paths = []
        if self.env.get("JAVA_HOME"):
            extra_paths.append(str(pathlib.Path(self.env["JAVA_HOME"]) / "bin"))
        if self.env.get("ANDROID_HOME"):
            extra_paths.append(str(pathlib.Path(self.env["ANDROID_HOME"]) / "platform-tools"))
        if extra_paths:
            self.env["PATH"] = ":".join(extra_paths) + ":" + self.env.get("PATH", "")

    def run_cmd(
        self,
        cmd: List[str],
        cwd: Optional[pathlib.Path] = None,
        input_text: Optional[str] = None,
        timeout: int = 240,
    ) -> Tuple[int, str, str]:
        proc = subprocess.run(
            cmd,
            cwd=str(cwd or ROOT),
            env=self.env,
            input=input_text,
            capture_output=True,
            text=True,
            timeout=timeout,
        )
        return proc.returncode, proc.stdout, proc.stderr

    def gate(self, name: str, fn: Callable[[], Tuple[str, str]]) -> None:
        t0 = time.monotonic()
        try:
            status, details = fn()
        except Exception as exc:
            status, details = "FAIL", f"Unhandled exception: {exc}"
        dt = time.monotonic() - t0
        self.results.append(GateResult(name=name, status=status, duration_s=round(dt, 2), details=details))
        color = {"PASS": "\033[32m", "FAIL": "\033[31m", "SKIP": "\033[33m"}[status]
        reset = "\033[0m"
        print(f"  [{color}{status:4s}{reset}] {name:<54} ({dt:5.2f}s)")
        if details and (status == "FAIL" or self.verbose):
            for ln in details.strip().splitlines()[:20]:
                print(f"         {ln}")


# ---------------------------------------------------------------------------
# GATE 1: Cross-Platform Feature Parity Contract Matrix
# ---------------------------------------------------------------------------
def check_parity_matrix() -> Tuple[str, str]:
    platforms = {
        "rust_core": [
            "crates/ostat-core/src/net_analyzer.rs",
            "crates/ostat-core/src/inspector.rs",
            "crates/ostat-core/src/storage_map.rs",
            "crates/ostat-core/src/battery.rs",
            "crates/ostat-core/src/disks.rs",
            "crates/ostat-core/src/memory.rs",
            "crates/ostat-core/src/processes.rs",
            "crates/ostat-core/src/triage.rs",
            "crates/ostat-core/src/disk_bench.rs",
            "crates/ostat-core/src/sys_bench.rs",
            "crates/ostat-core/src/iperf3.rs",
        ],
        "desktop": [
            "crates/ostat-app/src/panels.rs",
            "crates/ostat-app/src/menubar.rs",
            "crates/ostat-app/src/win_ui.rs",
        ],
        "daemon": [
            "crates/ostat-app/src/daemon.rs",
        ],
        "gnome": [
            "gnome-extension/ostatmenus@ostatmenus.org/extension.js",
            "gnome-extension/ostatmenus@ostatmenus.org/drawing.js",
        ],
        "tui": [
            "crates/ostat-app/src/tui.rs",
        ],
        "apple": [
            "apple-app/Sources/DashboardViews.swift",
            "apple-app/Sources/OStatEngine.swift",
            "apple-app/Sources/LiquidGlassCharts.swift",
            "apple-app/Sources/OStatModels.swift",
        ],
        "watchos": [
            "apple-app/Sources/WatchDashboardView.swift",
        ],
        "android": [
            "android-app/app/src/main/java/org/ostatmenus/MainActivity.kt",
            "android-app/app/src/main/java/org/ostatmenus/InspectorViews.kt",
            "android-app/app/src/main/java/org/ostatmenus/AndroidPowerTelemetry.kt",
            "android-app/app/src/main/java/org/ostatmenus/GeoMapView.kt",
        ],
    }

    # (feature_name, required_platforms, regex_pattern)
    parity_contracts = [
        (
            "Traffic Sankey defaults to Hosts",
            ["rust_core", "desktop", "daemon", "gnome", "tui", "apple", "android"],
            r"sample_traffic_host_flows|collectHostTrafficFlows|trafficSankeyMode.*0|TRAFFIC FLOW.*HOSTS|traffic_host_flows",
        ),
        (
            "Powered-up Ping (ICMP/TCP/UDP + p50/p95/grade)",
            ["rust_core", "desktop", "gnome", "tui", "apple", "watchos", "android"],
            r"run_ping_advanced|ping_progress|quality_grade|median_ms|p95_ms|pingSpec",
        ),
        (
            "65,535-Port Scan + Progress/Cancel",
            ["rust_core", "desktop", "gnome", "tui", "apple", "android"],
            r"port_progress|port_cancel|run_port_scan_mode|65,?535|65K|All 65K|65KP",
        ),
        (
            "LAN Scan Progress + Cancel",
            ["rust_core", "desktop", "gnome", "apple", "android"],
            r"lan_progress|lan_cancel|get_lan_scan_progress|cancel_lan_scan",
        ),
        (
            "LAN Host Drill-Down + Service Badges",
            ["rust_core", "desktop", "gnome", "tui", "apple", "android"],
            r"selected_lan_host|selectedLanHost|selectedHost|open_ports",
        ),
        (
            "Bonjour Drill-Down + Reverse Host Lookup",
            ["rust_core", "desktop", "gnome", "tui", "apple", "android"],
            r"BonjourHostDetail|selected_bonjour_svc|selectedBonjour|expandedBonjourKey|svc\.hosts|selSvc\.hosts|s\.hosts|optJSONArray\(\"hosts\"\)",
        ),
        (
            "UPnP Drill-Down",
            ["rust_core", "desktop", "gnome", "tui", "apple", "android"],
            r"selected_upnp_dev|selectedUpnp|expandedUpnpKey|friendly_name",
        ),
        (
            "Traceroute + GeoIP GPS World Map",
            ["rust_core", "desktop", "gnome", "tui", "apple", "android"],
            r"draw_geo_world_map|drawGeoRouteMap|GeoRouteMapCanvas|GeoWorldRouteMapView|lookup_ip_geo|ROUTE.*GEOIP",
        ),
        (
            "Clickable Public IP GeoIP/GPS",
            ["rust_core", "desktop", "gnome", "tui", "apple", "android"],
            r"LookupPublicIpGeo|lookup_ip_geo|public_ip_geo|publicIpGeo|runPublicIpGeo|lookupIpGeo",
        ),
        (
            "Open Ports Sankey",
            ["rust_core", "desktop", "gnome", "tui", "apple", "android"],
            r"port_flows|portFlows|OPEN PORTS",
        ),
        (
            "Disk File Locks Sankey",
            ["rust_core", "desktop", "gnome", "tui", "apple", "android"],
            r"file_flows|fileFlows|FILE LOCKS|LOCKED FILES|Locked Files",
        ),
        (
            "Disk Gross Breakdown + Squarified Treemap",
            ["rust_core", "desktop", "daemon", "gnome", "tui", "apple", "android"],
            r"storage_breakdown|storageBreakdown|SpaceMap|treemap|Treemap",
        ),
        (
            "SSD SMART Health",
            ["rust_core", "desktop", "gnome", "tui", "apple", "android"],
            r"smart|health_pct|power_on_hours|temperature_c|wear",
        ),
        (
            "Battery Health & Cycles",
            ["rust_core", "desktop", "gnome", "tui", "apple", "android"],
            r"cycle_count|design_capacity|health_pct|max_capacity",
        ),
        (
            "Rich Memory Breakdown",
            ["rust_core", "desktop", "gnome", "tui", "apple", "watchos", "android"],
            r"meminfo|compressed_bytes|wired_bytes|cached|swap|page_ins|psi_",
        ),
        (
            "Rich Activity Monitor Processes",
            ["rust_core", "desktop", "gnome", "tui", "apple", "watchos", "android"],
            r"cpu_time|threads|virtual_bytes|ProcessRow|top_cpu",
        ),
        (
            "MAC Browser + IP Subnet Calculator",
            ["rust_core", "desktop", "gnome", "tui", "apple", "android"],
            r"ipcalc|calculate_ip|lookup_mac|MAC Browser|IP Calc",
        ),
        (
            "Internet Speed Test",
            ["rust_core", "desktop", "gnome", "tui", "apple", "android"],
            r"run_speed_test|speed_test|speedTest|download_mbps",
        ),
        (
            "Power vs. Store Edition Compliance Gate",
            ["rust_core", "desktop", "gnome", "apple", "android"],
            r"IS_POWER_EDITION|feature = \"power\"|isPowerEdition|InspectElevated|inspect_elevated",
        ),
        (
            "VPN Awareness & Clear Active VPN Indicator",
            ["rust_core", "desktop", "gnome", "tui", "apple", "watchos", "android"],
            r"detect_vpn_from_interfaces|detectAndroidVpn|vpnActive|VPN ACTIVE|🔒 VPN|🔒VPN",
        ),
        (
            "Netflix First 5 Minutes (60s) 10-Step Triage Playbook",
            ["rust_core", "desktop", "daemon", "gnome", "tui", "apple", "watchos", "android"],
            r"run_first_five_minutes|FirstFiveMinutesTriage|firstFiveMinutesTriage|5-Min Triage|run_triage|runFirstFiveMinutesTriage|runEnrichedFirstFiveMinutes",
        ),
        (
            "Disk Speed Test (Seq/Rand4K/Mixed + Video Matrix)",
            ["rust_core", "desktop", "daemon", "gnome", "tui", "apple", "watchos", "android"],
            r"run_disk_bench|diskSpeedTestSection|AndroidDiskSpeedTestSection|runDiskSpeedTest|RunDiskBench|DISK SPEED TEST",
        ),
        (
            "Unified Speed Test Studio (Internet | LAN iPerf3 + Live Graphs)",
            ["rust_core", "desktop", "gnome", "tui", "apple", "android"],
            r"run_iperf3_client|AndroidUnifiedSpeedStudio|speedTestMode|SelectSpeedTestMode|LAN / IPERF3|LAN / iPerf3|IPERF3",
        ),
        (
            "iOS Native Bonjour + Unicast/HTTP UPnP Discovery",
            ["rust_core", "apple"],
            r"discoverAppleNativeBonjour|discoverAppleNativeUpnp|Unicast SSDP M-SEARCH",
        ),
        (
            "Non-Blocking Async Progress Bars & Cancel Across Desktop/Linux/Mobile",
            ["rust_core", "desktop", "daemon", "gnome", "apple", "android"],
            r"draw_progress_bar|drawProgressBar|CancelDiskBench|cancel_disk_bench|iperf3_cancel|disk_bench_progress|LinearProgressIndicator|ProgressView",
        ),
        (
            "Foldable/Expandable Triage Accordion & Drill-Down Parity",
            ["desktop", "gnome", "apple", "android"],
            r"SelectTriageStep|ostat-fold-row|selectedTriageStep|expandedTriageStep|expandedStep",
        ),
        (
            "Vector World Coastlines GeoIP Map (Zero Boxy Continents)",
            ["desktop", "gnome", "apple", "android"],
            r"WORLD_COASTLINES|WORLD_CONTINENTS|private static let continents",
        ),
        (
            "Sankey & GeoMap Expanded Detail Views Across Platforms",
            ["desktop", "gnome", "apple", "android"],
            r"DetailChartKind::TrafficSankey|traffic-sankey|fullscreenSankeyMode|allowDetailDialog",
        ),
        (
            "Click-Only Graph Pop-Outs (Never Hover-Triggered)",
            ["desktop", "gnome"],
            r"UiAction::ToggleFlyout|button-press-event",
        ),
        (
            "Treemap Copy Path & Open in Finder/Explorer/Files",
            ["desktop", "gnome", "apple", "android"],
            r"SelectTreemapTile|_openInFiles|UIPasteboard\.general\.string = sel\.path|Open Files",
        ),
        (
            "Custom LAN Subnet / CIDR / IP Range Scanner",
            ["rust_core", "desktop", "gnome", "apple", "android"],
            r"parse_lan_scan_targets|SelectLanSubnet|lanSubnetInput|lanSubnet",
        ),
        (
            "System Compute Benchmark (CPU Single/Multi, Memory & GPU Compute)",
            ["rust_core", "desktop", "daemon", "gnome", "apple", "android"],
            r"run_sys_benchmark|render_cpu_sys_bench_panel|RunSysBench|run_sys_bench|runNativeMetalGpuCompute|SystemBenchmarkGlassCard",
        ),
    ]

    cache = {}
    for pname, files in platforms.items():
        cache[pname] = "\n".join(
            (ROOT / f).read_text(encoding="utf-8", errors="ignore") for f in files if (ROOT / f).exists()
        )

    failures = []
    for feat, req_plats, pat in parity_contracts:
        rx = re.compile(pat, re.IGNORECASE)
        for p in req_plats:
            if not rx.search(cache[p]):
                failures.append(f"MISSING [{feat}] on platform '{p}'")

    # Verify default Traffic Sankey mode is 0 (Hosts) on Desktop, Apple, Android, TUI, GNOME
    # and non-blocking async progress pollers exist on macOS, Windows, and Linux GNOME
    defaults_checks = [
        ("crates/ostat-app/src/panels.rs", r"traffic_sankey_mode:\s*0"),
        ("crates/ostat-app/src/menubar.rs", r"onProgressTick:"),
        ("crates/ostat-app/src/win_ui.rs", r"TIMER_PROGRESS"),
        ("crates/ostat-app/src/win_ui.rs", r"fn poll_async_progress"),
        ("gnome-extension/ostatmenus@ostatmenus.org/extension.js", r"_ensureProgressTimer"),
        ("gnome-extension/ostatmenus@ostatmenus.org/extension.js", r"ind\.rebuildPopup\(\)"),
        ("apple-app/Sources/DashboardViews.swift", r"var trafficSankeyMode:\s*Int\s*=\s*0"),
        ("android-app/app/src/main/java/org/ostatmenus/InspectorViews.kt", r"var trafficSankeyMode by remember \{ mutableIntStateOf\(0\) \}"),
        ("crates/ostat-app/src/tui.rs", r"net_sub_mode:\s*0"),
    ]
    for rel, pat in defaults_checks:
        txt = (ROOT / rel).read_text(encoding="utf-8", errors="ignore")
        if not re.search(pat, txt):
            failures.append(f"DEFAULT SANKEY != HOSTS (0) in {rel}")

    if failures:
        return "FAIL", "\n".join(failures)
    return "PASS", f"All {len(parity_contracts)} cross-platform parity contracts verified across {len(platforms)} targets"


# ---------------------------------------------------------------------------
# GATE 2: Brand Naming, Zero Forbidden Mentions & Store Compliance Guards
# ---------------------------------------------------------------------------
def check_brand_and_compliance() -> Tuple[str, str]:
    failures = []

    # 1. Zero third-party competitor brand mentions across all source & docs
    scan_dirs = [
        "crates",
        "android-app/app/src",
        "apple-app/Sources",
        "apple-app/WatchComplication",
        "apple-app/iOSWidgets",
        "gnome-extension",
        "README.md",
        "ARCHITECTURE.md",
        "Cargo.toml",
    ]
    forbidden_rx = re.compile(
        r"(?i)(?<![a-z0-9_])(i" + r"stat\s*menus?|i" + r"statmenus|bja" + r"ngo|geek" + r"bench|black" + r"magic|grand\s*per" + r"spective)(?![a-z0-9_])|(?<![A-Za-z])i" + r"Stat(?![A-Za-z])"
    )
    for rel in scan_dirs:
        p = ROOT / rel
        files = [p] if p.is_file() else [f for f in p.rglob("*") if f.is_file() and f.suffix in {".rs", ".kt", ".swift", ".js", ".xml", ".md", ".json", ".css", ".toml", ".h"}]
        for f in files:
            txt = f.read_text(encoding="utf-8", errors="ignore")
            m = forbidden_rx.search(txt)
            if m:
                failures.append(f"Forbidden third-party brand mention ({m.group(0)!r}) in {f.relative_to(ROOT)}")

    # 2. Android Store compliance: main & store manifests/sources MUST NOT request restricted permissions or Shizuku
    restricted = [
        "MANAGE_EXTERNAL_STORAGE",
        "PACKAGE_USAGE_STATS",
        "QUERY_ALL_PACKAGES",
        "rikka.shizuku",
        "moe.shizuku",
    ]
    for rel in [
        "android-app/app/src/main/AndroidManifest.xml",
        "android-app/app/src/store/java/org/ostatmenus/PowerPrivilegeBridge.kt",
    ]:
        fp = ROOT / rel
        if fp.exists():
            txt = fp.read_text(encoding="utf-8", errors="ignore")
            for tok in restricted:
                if tok in txt:
                    failures.append(f"Store compliance violation: '{tok}' leaked into {rel}")

    # 3. Android Power manifest MUST exist and hold restricted permissions isolated to power flavor
    power_manifest = ROOT / "android-app/app/src/power/AndroidManifest.xml"
    if not power_manifest.exists():
        failures.append("Missing android-app/app/src/power/AndroidManifest.xml")
    else:
        ptxt = power_manifest.read_text(encoding="utf-8", errors="ignore")
        for req in ["MANAGE_EXTERNAL_STORAGE", "PACKAGE_USAGE_STATS", "QUERY_ALL_PACKAGES"]:
            if req not in ptxt:
                failures.append(f"Power manifest missing expected permission: {req}")

    # 4. Brand string 'OpenStatMenus' present in every user-facing frontend
    for rel in [
        "crates/ostat-app/src/tui.rs",
        "gnome-extension/ostatmenus@ostatmenus.org/metadata.json",
        "apple-app/Sources/OStatMenusApp.swift",
        "apple-app/Sources/WatchDashboardView.swift",
        "android-app/app/src/main/java/org/ostatmenus/MainActivity.kt",
    ]:
        if "OpenStatMenus" not in (ROOT / rel).read_text(encoding="utf-8", errors="ignore"):
            failures.append(f"Brand label 'OpenStatMenus' missing in {rel}")

    # 5. iOS Info.plist Local Network & Bonjour Service declarations (required for native iOS Bonjour!)
    info_plist = ROOT / "apple-app/Info.plist"
    if info_plist.exists():
        ptxt = info_plist.read_text(encoding="utf-8", errors="ignore")
        if "NSLocalNetworkUsageDescription" not in ptxt or "NSBonjourServices" not in ptxt:
            failures.append("apple-app/Info.plist missing NSLocalNetworkUsageDescription or NSBonjourServices")
        elif ptxt.count("._tcp") < 12:
            failures.append("apple-app/Info.plist NSBonjourServices list unexpectedly sparse (< 12 TCP types)")

    if failures:
        return "FAIL", "\n".join(failures)
    return "PASS", "Brand naming, zero forbidden mentions, and Store vs. Power manifest isolation verified"


# ---------------------------------------------------------------------------
# GATE 3: Rust Core (Power & Store Features) + Workspace Unit Tests
# ---------------------------------------------------------------------------
def check_rust_workspace(runner: RegressionRunner) -> Tuple[str, str]:
    cmds = [
        ["cargo", "check", "--workspace"],
        ["cargo", "check", "-p", "ostat-core", "--no-default-features", "--features", "store"],
        ["cargo", "check", "-p", "ostat-core", "--features", "power"],
        ["cargo", "test", "--workspace"],
    ]
    for cmd in cmds:
        rc, out, err = runner.run_cmd(cmd, timeout=300)
        if rc != 0:
            combined = "\n".join(p for p in [out.strip(), err.strip()] if p)
            return "FAIL", f"Command failed: {' '.join(cmd)}\n{combined[-1800:]}"
    return "PASS", "Workspace check, Store/Power feature gates, and all Rust unit tests passed"


# ---------------------------------------------------------------------------
# GATE 4: CLI, Daemon JSON-RPC, TUI Dump & Desktop Headless Panel Usability
# ---------------------------------------------------------------------------
def check_cli_daemon_tui_and_panels(runner: RegressionRunner) -> Tuple[str, str]:
    # Build debug binary once (already compiled by cargo test!)
    rc, _, err = runner.run_cmd(["cargo", "build", "-p", "ostat-app"], timeout=180)
    if rc != 0:
        return "FAIL", f"cargo build -p ostat-app failed:\n{err[-800:]}"
    bin_path = ROOT / "target" / "debug" / ("ostatmenus.exe" if os.name == "nt" else "ostatmenus")
    if not bin_path.exists():
        return "FAIL", f"Expected binary missing at {bin_path}"

    # 1. snapshot --json
    rc, out, err = runner.run_cmd([str(bin_path), "snapshot", "--json"], timeout=30)
    if rc != 0:
        return "FAIL", f"snapshot --json failed: {err}"
    snap = json.loads(out)
    for key in ["cpu", "memory", "disks", "network", "insights"]:
        if key not in snap:
            return "FAIL", f"snapshot --json missing key '{key}'"

    # 2. inspector --json (must include port_flows, file_flows, host_flows!)
    rc, out, err = runner.run_cmd([str(bin_path), "inspector", "--json"], timeout=30)
    if rc != 0:
        return "FAIL", f"inspector --json failed: {err}"
    ins = json.loads(out)
    for key in ["ports", "files", "port_flows", "file_flows", "host_flows"]:
        if key not in ins:
            return "FAIL", f"inspector --json missing key '{key}'"

    # 3. net-analyzer CLI actions
    for args, expect_key in [
        (["net", "mac", "00:00:5e:00:53:01"], "vendor"),
        (["net", "ipcalc", "198.51.100.20/24", "25"], "network_cidr"),
        (["net", "info"], "connection"),
        (["net", "ping", "127.0.0.1", "2|ICMP|120|56|0|443"], "quality_grade"),
        (["triage", "--json"], "checks"),
        (["bench", "--size-mb", "16", "--mode", "sequential", "--json"], "write_mb_s"),
    ]:
        rc, out, err = runner.run_cmd([str(bin_path), *args], timeout=25)
        if rc != 0:
            return "FAIL", f"CLI {' '.join(args)} failed: {err}"
        obj = json.loads(out)
        if expect_key not in obj:
            return "FAIL", f"CLI {' '.join(args)} missing '{expect_key}'"

    # 4. Daemon JSON-RPC protocol test (non-blocking traffic_host_flows + net_analyzer + storage_breakdown)
    daemon_cmds = "\n".join([
        json.dumps({"cmd": "net_analyzer", "action": "mac", "arg1": "00:00:5e:00:53:01"}),
        json.dumps({"cmd": "net_analyzer", "action": "ipcalc", "arg1": "198.51.100.20/24", "arg2": "25"}),
        json.dumps({"cmd": "net_analyzer", "action": "lan_progress"}),
        json.dumps({"cmd": "net_analyzer", "action": "port_progress"}),
        json.dumps({"cmd": "net_analyzer", "action": "ping_progress"}),
        json.dumps({"cmd": "traffic_host_flows"}),
        json.dumps({"cmd": "storage_breakdown"}),
    ]) + "\n"
    proc = subprocess.Popen(
        [str(bin_path), "daemon", "--interval", "5"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        cwd=str(ROOT),
        env=runner.env,
    )
    assert proc.stdin and proc.stdout
    proc.stdin.write(daemon_cmds)
    proc.stdin.flush()
    seen_types = set()
    seen_actions = set()
    deadline = time.monotonic() + 8.0
    while time.monotonic() < deadline and (len(seen_types) < 4 or len(seen_actions) < 5):
        line = proc.stdout.readline()
        if not line:
            break
        try:
            msg = json.loads(line)
            if "type" in msg:
                seen_types.add(msg["type"])
            if msg.get("type") == "net_analyzer" and "action" in msg:
                seen_actions.add(msg["action"])
        except json.JSONDecodeError:
            pass
    proc.terminate()
    try:
        proc.wait(timeout=3)
    except subprocess.TimeoutExpired:
        proc.kill()
    for req_t in ["snapshot", "traffic_host_flows", "storage_breakdown", "net_analyzer"]:
        if req_t not in seen_types:
            return "FAIL", f"Daemon JSON-RPC missing response type '{req_t}' (saw {seen_types})"
    for req_a in ["mac", "ipcalc", "lan_progress", "port_progress", "ping_progress"]:
        if req_a not in seen_actions:
            return "FAIL", f"Daemon JSON-RPC missing net_analyzer action '{req_a}' (saw {seen_actions})"

    # 4b. MCP JSON-RPC 2.0 stdio protocol & Agent Skills verification
    mcp_reqs = "\n".join([
        json.dumps({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-03-26"}}),
        json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json.dumps({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        json.dumps({"jsonrpc": "2.0", "id": 3, "method": "resources/list"}),
        json.dumps({"jsonrpc": "2.0", "id": 4, "method": "prompts/list"}),
        json.dumps({"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "check_health_gate", "arguments": {}}}),
    ]) + "\n"
    mcp_proc = subprocess.Popen(
        [str(bin_path), "mcp", "--redact"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        cwd=str(ROOT),
        env=runner.env,
    )
    mcp_out, mcp_err = mcp_proc.communicate(input=mcp_reqs, timeout=15)
    if mcp_proc.returncode != 0:
        return "FAIL", f"MCP server exited with {mcp_proc.returncode}: {mcp_err}"
    mcp_msgs = {m.get("id"): m for m in (json.loads(ln) for ln in mcp_out.splitlines() if ln.strip())}
    if mcp_msgs.get(1, {}).get("result", {}).get("serverInfo", {}).get("name") != "openstatmenus":
        return "FAIL", f"MCP initialize response invalid: {mcp_msgs.get(1)}"
    if len(mcp_msgs.get(2, {}).get("result", {}).get("tools", [])) < 14:
        return "FAIL", "MCP tools/list returned fewer than 14 tools"
    if len(mcp_msgs.get(3, {}).get("result", {}).get("resources", [])) < 5:
        return "FAIL", "MCP resources/list returned fewer than 5 resources"
    if len(mcp_msgs.get(4, {}).get("result", {}).get("prompts", [])) < 3:
        return "FAIL", "MCP prompts/list returned fewer than 3 prompts"
    if mcp_msgs.get(5, {}).get("result", {}).get("isError") is not False:
        return "FAIL", f"MCP check_health_gate failed: {mcp_msgs.get(5)}"

    rc, sk_out, sk_err = runner.run_cmd([str(bin_path), "skills", "print"], timeout=10)
    if rc != 0 or "name: openstatmenus" not in sk_out:
        return "FAIL", f"ostatmenus skills print failed: {sk_err}"

    # 5. Console TUI headless ANSI dump
    with tempfile.TemporaryDirectory(prefix="ostat_reg_") as td:
        ansi_path = pathlib.Path(td) / "tui.ansi"
        rc, _, err = runner.run_cmd(
            [str(bin_path), "tui", "--once", "--size", "120x36", "--dump-ansi", str(ansi_path)],
            timeout=30,
        )
        if rc != 0 or not ansi_path.exists():
            return "FAIL", f"TUI dump failed: {err}"
        ansi_txt = ansi_path.read_text(encoding="utf-8", errors="ignore")
        if "OpenStatMenus" not in ansi_txt or len(ansi_txt) < 2000:
            return "FAIL", f"TUI ANSI frame unexpectedly small ({len(ansi_txt)} bytes)"

        # 6. macOS Desktop Panel PNG render verification
        if sys.platform == "darwin" and not runner.fast:
            prev_dir = pathlib.Path(td) / "previews"
            rc, _, err = runner.run_cmd([str(bin_path), "export-previews", str(prev_dir)], timeout=60)
            if rc != 0:
                return "FAIL", f"export-previews failed: {err}"
            pngs = sorted(prev_dir.glob("*.png"))
            if len(pngs) < 10:
                return "FAIL", f"Expected >= 10 rendered desktop panel PNGs, got {len(pngs)}"
            for p in pngs:
                hdr = p.read_bytes()[:24]
                if hdr[:8] != b"\x89PNG\r\n\x1a\n":
                    return "FAIL", f"Corrupt PNG header in {p.name}"
                pw, ph = struct.unpack(">II", hdr[16:24])
                if pw < 100 or ph < 40:
                    return "FAIL", f"Invalid PNG size {pw}x{ph} in {p.name}"
            return "PASS", f"CLI, Daemon JSON-RPC (all actions), TUI ANSI ({len(ansi_txt)}B), and {len(pngs)} Retina desktop PNGs verified"

    return "PASS", "CLI, Daemon JSON-RPC (all actions), and Console TUI ANSI verified"


# ---------------------------------------------------------------------------
# GATE 5: GNOME Shell Extension JS Syntax, Export/Import Integrity & Metadata
# ---------------------------------------------------------------------------
def check_gnome_extension(runner: RegressionRunner) -> Tuple[str, str]:
    gdir = ROOT / "gnome-extension" / "ostatmenus@ostatmenus.org"
    meta = json.loads((gdir / "metadata.json").read_text(encoding="utf-8"))
    if "OpenStatMenus" not in meta.get("name", ""):
        return "FAIL", f"GNOME metadata.json brand mismatch: {meta.get('name')}"
    if not meta.get("shell-version"):
        return "FAIL", "GNOME metadata.json missing shell-version"

    if shutil.which("node"):
        for js in ["drawing.js", "extension.js", "prefs.js"]:
            rc, _, err = runner.run_cmd(["node", "--check", str(gdir / js)])
            if rc != 0:
                return "FAIL", f"JS syntax error in {js}:\n{err}"

    # Verify every symbol extension.js imports from ./drawing.js is actually exported!
    draw_txt = (gdir / "drawing.js").read_text(encoding="utf-8")
    ext_txt = (gdir / "extension.js").read_text(encoding="utf-8")
    exports = set(re.findall(r"export\s+(?:function|const|let|class)\s+(\w+)", draw_txt))
    m = re.search(r"import\s*\{([^}]+)\}\s*from\s*['\"]\./drawing\.js['\"]", ext_txt, re.S)
    if not m:
        return "FAIL", "extension.js missing import from ./drawing.js"
    imports = {tok.strip() for tok in m.group(1).split(",") if tok.strip()}
    missing = imports - exports
    if missing:
        return "FAIL", f"extension.js imports missing drawing.js exports: {sorted(missing)}"

    return "PASS", f"GNOME JS syntax valid, {len(imports)} drawing.js imports matched, metadata verified"


# ---------------------------------------------------------------------------
# GATE 6: Android Power & Store Release Builds + Compiled APK Compliance Audit
# ---------------------------------------------------------------------------
def check_android(runner: RegressionRunner) -> Tuple[str, str]:
    if runner.fast or runner.ci:
        return "SKIP", "Skipped Gradle APK build in --fast/--ci mode"
    gradlew = ROOT / "android-app" / "gradlew"
    if not gradlew.exists() or not runner.env.get("JAVA_HOME"):
        return "SKIP", "Android build toolchain (JAVA_HOME / gradlew) not available"

    rc, out, err = runner.run_cmd(
        ["./gradlew", ":app:assemblePowerRelease", ":app:assembleStoreRelease"],
        cwd=ROOT / "android-app",
        timeout=300,
    )
    if rc != 0:
        return "FAIL", f"Gradle build failed:\n{(err or out)[-1200:]}"

    power_apk = ROOT / "android-app/app/build/outputs/apk/power/release/app-power-release.apk"
    store_apk = ROOT / "android-app/app/build/outputs/apk/store/release/app-store-release.apk"
    if not power_apk.exists() or not store_apk.exists():
        return "FAIL", "Expected Power or Store Release APK missing after Gradle build"

    # Audit compiled Store APK binary permissions with aapt2 if installed
    aapt2 = None
    if runner.env.get("ANDROID_HOME"):
        bt = pathlib.Path(runner.env["ANDROID_HOME"]) / "build-tools"
        if bt.exists():
            cands = sorted(bt.glob("*/aapt2"), reverse=True)
            if cands:
                aapt2 = str(cands[0])
    audit_note = "APKs built"
    if aapt2:
        rc, badging, _ = runner.run_cmd([aapt2, "dump", "badging", str(store_apk)], timeout=30)
        if rc == 0:
            for forbidden in ["MANAGE_EXTERNAL_STORAGE", "PACKAGE_USAGE_STATS", "QUERY_ALL_PACKAGES", "shizuku"]:
                if forbidden.lower() in badging.lower():
                    return "FAIL", f"STORE APK COMPLIANCE FAILURE: '{forbidden}' found inside compiled {store_apk.name}!"
            audit_note = "Store APK aapt2 Play-compliance verified (0 restricted permissions)"

    return "PASS", f"Power ({power_apk.stat().st_size // 1024} KB) & Store ({store_apk.stat().st_size // 1024} KB) APKs OK · {audit_note}"


# ---------------------------------------------------------------------------
# GATE 7: Apple Multi-Platform Xcode Builds (iOS/iPadOS, tvOS, visionOS, watchOS)
# ---------------------------------------------------------------------------
def check_apple_platforms(runner: RegressionRunner) -> Tuple[str, str]:
    if runner.fast or runner.ci or sys.platform != "darwin" or not shutil.which("xcodebuild"):
        return "SKIP", "Skipped Xcode multi-platform build (--fast/--ci or non-macOS)"

    proj = str(ROOT / "apple-app" / "OStatMenus.xcodeproj")
    targets = [
        ("iOS/iPadOS", "OStatMenus", "generic/platform=iOS", []),
        ("tvOS Sim", "OStatMenus", "generic/platform=tvOS Simulator", ["ARCHS=arm64", "ONLY_ACTIVE_ARCH=YES"]),
        ("visionOS Sim", "OStatMenus", "generic/platform=visionOS Simulator", ["ARCHS=arm64", "ONLY_ACTIVE_ARCH=YES"]),
        ("watchOS Sim", "OStatMenusWatch", "generic/platform=watchOS Simulator", ["ARCHS=arm64", "ONLY_ACTIVE_ARCH=YES"]),
    ]
    built = []
    for label, scheme, dest, extra in targets:
        cmd = [
            "xcodebuild", "-project", proj, "-scheme", scheme,
            "-destination", dest, "-allowProvisioningUpdates", "build", *extra,
        ]
        rc, out, err = runner.run_cmd(cmd, timeout=240)
        if rc != 0:
            # Extract compiler errors cleanly
            errs = [ln for ln in (out + "\n" + err).splitlines() if "error:" in ln][-12:]
            return "FAIL", f"Apple {label} build failed:\n" + "\n".join(errs or [(err or out)[-800:]])
        built.append(label)

    return "PASS", f"All Apple targets compiled cleanly: {', '.join(built)}"


# ---------------------------------------------------------------------------
# GATE 8: Live Attached Device Health Check (Non-Intrusive, Never Bypasses Lock)
# ---------------------------------------------------------------------------
def check_connected_devices(runner: RegressionRunner) -> Tuple[str, str]:
    if runner.fast or runner.ci:
        return "SKIP", "Skipped live device health check in --fast/--ci mode"
    notes = []
    adb = shutil.which("adb", path=runner.env.get("PATH", ""))
    if adb:
        rc, out, _ = runner.run_cmd([adb, "devices"], timeout=15)
        devs = [ln.split()[0] for ln in out.splitlines()[1:] if "\tdevice" in ln]
        for serial in devs:
            rc, pkg_out, _ = runner.run_cmd([adb, "-s", serial, "shell", "pm", "path", "org.ostatmenus"], timeout=15)
            if rc == 0 and "package:" in pkg_out:
                _, log_out, _ = runner.run_cmd([adb, "-s", serial, "logcat", "-d", "-s", "AndroidRuntime:E"], timeout=15)
                crashes = [ln for ln in log_out.splitlines() if "org.ostatmenus" in ln]
                if crashes:
                    return "FAIL", f"Android device {serial} has OpenStatMenus crash in logcat:\n" + "\n".join(crashes[:6])
                notes.append(f"Android {serial}: installed, 0 crashes")
            else:
                notes.append(f"Android {serial}: connected (app not installed)")
    if not notes:
        return "SKIP", "No live ADB devices connected"
    return "PASS", " · ".join(notes)


def main() -> int:
    ap = argparse.ArgumentParser(description="OpenStatMenus Cross-Platform System Regression & Parity Test Suite")
    ap.add_argument("--fast", action="store_true", help="Run fast static parity + Rust + GNOME JS gates only")
    ap.add_argument("--ci", action="store_true", help="CI mode (skip local Android/Xcode device steps)")
    ap.add_argument("--verbose", "-v", action="store_true", help="Show passing gate details")
    ap.add_argument("--json", action="store_true", help="Write JSON report to /tmp/ostat_regression_report.json")
    args = ap.parse_args()

    print("\n=== OpenStatMenus System Regression & Cross-Platform Parity Suite ===")
    runner = RegressionRunner(fast=args.fast, ci=args.ci, verbose=args.verbose)
    runner.gate("1. Cross-Platform Feature Parity Contract Matrix", check_parity_matrix)
    runner.gate("2. Brand, Naming & Store Compliance Guards", check_brand_and_compliance)
    runner.gate("3. Rust Workspace, Store/Power Gates & Unit Tests", lambda: check_rust_workspace(runner))
    runner.gate("4. CLI, Daemon JSON-RPC, TUI & Desktop Panel Renders", lambda: check_cli_daemon_tui_and_panels(runner))
    runner.gate("5. GNOME Shell Extension JS, Exports & Metadata", lambda: check_gnome_extension(runner))
    runner.gate("6. Android Power & Store APKs + aapt2 Play Audit", lambda: check_android(runner))
    runner.gate("7. Apple Xcode Builds (iOS/tvOS/visionOS/watchOS)", lambda: check_apple_platforms(runner))
    runner.gate("8. Live Connected Device Crash-Free Health Check", lambda: check_connected_devices(runner))

    passed = sum(1 for r in runner.results if r.status == "PASS")
    failed = sum(1 for r in runner.results if r.status == "FAIL")
    skipped = sum(1 for r in runner.results if r.status == "SKIP")
    total_s = sum(r.duration_s for r in runner.results)
    print(f"\nSummary: {passed} PASS · {failed} FAIL · {skipped} SKIP  (total {total_s:.1f}s)\n")

    if args.json:
        rep = {
            "passed": passed,
            "failed": failed,
            "skipped": skipped,
            "total_seconds": round(total_s, 2),
            "gates": [asdict(r) for r in runner.results],
        }
        out_p = pathlib.Path("/tmp/ostat_regression_report.json")
        out_p.write_text(json.dumps(rep, indent=2))
        print(f"JSON report written to {out_p}")

    return 1 if failed > 0 else 0


if __name__ == "__main__":
    sys.exit(main())
