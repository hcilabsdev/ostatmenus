---
name: openstatmenus
description: Diagnose system bottlenecks, CPU/GPU/memory pressure, thermal throttling, storage bloat, locked files, open ports, VPN/DNS/LAN networking issues, and hardware/network benchmarks using OpenStatMenus via its MCP server (`ostatmenus mcp`) or headless JSON CLI (`ostatmenus`). Use whenever troubleshooting a slow machine, port conflict, file lock, disk full alert, network drop, or running performance checks.
---

# OpenStatMenus — Agent System Telemetry & Diagnostics Skill

Use **OpenStatMenus** (`ostatmenus`) as your unified, cross-platform system observability, triage, network analysis, and benchmarking engine across macOS, Linux, and Windows.

Prefer the **MCP tools** when the `openstatmenus` MCP server is connected; otherwise invoke the identical **headless JSON CLI** (`ostatmenus ... --json`).

---

## Quick Decision Routing

| User Problem / Goal | MCP Tool (Preferred) | Headless CLI Fallback |
|---|---|---|
| "Why is my machine slow / hot / laggy?" | `run_first_five_minutes_triage` then `get_telemetry_snapshot` | `ostatmenus triage --json` |
| "What's using port 8080 / holding a file lock?" | `inspect_ports_and_files` | `ostatmenus inspector --json` |
| "What's eating my disk space?" | `get_storage_spacemap` | `ostatmenus spacemap /path --json` |
| "Why is networking / DNS / VPN broken?" | `get_network_info` then `run_network_tool` | `ostatmenus net info`, `ostatmenus net ping <host>` |
| "What devices are on this LAN / subnet?" | `scan_lan_devices` | `ostatmenus net lan [CIDR]` |
| "Check CPU, GPU, memory, or SSD speed" | `run_compute_benchmark` / `run_disk_speed_test` | `ostatmenus sysbench --json` / `ostatmenus bench --json` |
| "Measure Internet or LAN iPerf3 speed" | `run_internet_speed_test` / `run_iperf3_test` | `ostatmenus net speed` / `ostatmenus iperf3 -c <host> --json` |
| "One-shot executive diagnostic summary" | `get_system_report` | `ostatmenus snapshot` |
| "CI / pre-deploy machine health gate" | `check_health_gate` | `ostatmenus triage --json` |
| "Check historical CPU trends" | `query_history` | `ostatmenus history --limit 50` |

---

## Standard Diagnostic Playbooks

### 1. First-5-Minutes Performance Triage (USE Method)
When a host feels sluggish, loud, or unresponsive:
1. Call **`run_first_five_minutes_triage`** first. It runs the 10-step Utilization / Saturation / Errors playbook (`uptime`, kernel/thermal logs, run-queue/swap pressure, per-core skew, top CPU processes, disk IOPS/latency, memory breakdown, NIC errors/drops, TCP socket states, and overall verdict) in a single pass.
2. Inspect any step with status `CRIT` or `WARN`.
3. Drill down based on the primary bottleneck:
   - **CPU / Run Queue:** Call `get_telemetry_snapshot(section="processes")` and `get_telemetry_snapshot(section="cpu")` to inspect P-core vs E-core saturation and per-process CPU/threads/memory.
   - **Memory Pressure / Swap:** Call `get_telemetry_snapshot(section="memory")` and identify top memory consumers.
   - **Disk I/O / Full Volume:** Call `get_telemetry_snapshot(section="disks")` (includes NVMe SMART health, wear, spare, temperature) and `get_storage_spacemap`.
   - **Thermal / Power Throttling:** Call `get_telemetry_snapshot(section="sensors")` and `get_telemetry_snapshot(section="battery")` for temperatures, fan RPMs, wattage, and battery cycle/health status.

### 2. Port Conflict & Locked File Debugging
When a build, server start, unmount, or file delete fails with `EADDRINUSE` or `EBUSY`:
1. Call **`inspect_ports_and_files`**. This scan is strictly on-demand (0% background overhead) and returns all listening/established TCP/UDP ports, write-held/locked files, and aggregated `Process → Port`, `Process → File`, and `Process → Remote Host` Sankey flows.
2. Report the exact PID, process name, local/remote endpoint, or locked file path to the user before suggesting any termination action.

### 3. Network, VPN & LAN Troubleshooting
1. Call **`get_network_info`** (set `include_external_ip=true` only when WAN/NAT/VPN egress diagnosis is needed). Check `vpn.active` first — active VPN tunnels change routing, DNS, and MTU behavior.
2. Run targeted probes with **`run_network_tool`**:
   - `action="ping"` (supports `ICMP`, `TCP`, `UDP`, returns min/avg/max/jitter/loss/MOS/grade)
   - `action="dns"` (supports `ALL`, `A`, `AAAA`, `MX`, `TXT`, `NS`, `CNAME`, `SOA`, optional custom resolver)
   - `action="traceroute"` (hop-by-hop latency)
   - `action="ports"` (`common` or `top1000` port check on target host)
   - `action="whois"`, `action="mac"` (IEEE OUI vendor), `action="ipcalc"` (IPv4/IPv6 CIDR math), `action="geoip"`
3. For LAN inventory, call **`scan_lan_devices`** with `mode="hosts"` (supports arbitrary `subnet` like `10.0.0.0/24` or `192.168.1.10-50`), `mode="bonjour"`, or `mode="upnp"`.

### 4. Performance & Throughput Benchmarking
- **Compute Benchmark (`run_compute_benchmark`):** Single-core CPU, multi-core CPU, STREAM memory bandwidth/latency, and native Metal/Compute GPU TFLOP/s with historical run comparison.
- **Disk Speed Test (`run_disk_speed_test`):** Sequential (`1 MB` blocks), Random 4K, or Mixed 70/30 with OS cache bypass (`direct_io=true`), p95 latency, IOPS, and Pro Video codec readiness matrix.
- **Network Throughput (`run_internet_speed_test` / `run_iperf3_test`):** Multi-CDN Internet speed test or peer-to-peer native iPerf3 client (`reverse=true` supported).

---

## Privacy & Safety Guardrails

1. **Cloud LLM Privacy (`--redact`):** When connecting `ostatmenus mcp` to a cloud-hosted LLM, recommend launching with `ostatmenus mcp --redact` so LAN/public IPs, MAC addresses, and local hostnames are scrubbed automatically before leaving the machine.
2. **Production Read-Only Mode (`--read-only`):** On sensitive or production hosts, launch with `ostatmenus mcp --read-only` to disable active write/network probes (`run_disk_speed_test`, `run_internet_speed_test`, `run_iperf3_test`, `scan_lan_devices`, active port scanning) while keeping telemetry, triage, and passive inspection enabled.
3. **Never Run Heavy Benchmarks Unprompted:** Only invoke `run_compute_benchmark`, `run_disk_speed_test`, `run_internet_speed_test`, or `run_iperf3_test` when the user explicitly requests a benchmark or speed test.
4. **Never Kill Processes Automatically:** Report offending PIDs/locks clearly and ask the user before terminating processes.

---

## Setup & Installation Reference

```bash
# Start MCP server over stdio (Claude Desktop, Cursor, Antigravity, Windsurf, Zed)
ostatmenus mcp

# Start privacy-scrubbed & read-only MCP server
ostatmenus mcp --redact --read-only

# Start opt-in localhost Streamable HTTP MCP server
ostatmenus mcp --http 127.0.0.1:7878

# Print ready-to-paste MCP client configuration snippets
ostatmenus mcp-config

# Install this agent skill to ~/.agents/skills/openstatmenus/SKILL.md
ostatmenus skills install
```
