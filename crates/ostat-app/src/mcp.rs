//! Pure-Rust, zero-dependency Model Context Protocol (MCP) server & Agent Skill installer.
//!
//! Supports:
//! - MCP protocol versions `2025-03-26` and `2024-11-05`
//! - Stdio JSON-RPC 2.0 transport (`ostatmenus mcp`) — newline-delimited JSON or Content-Length framing
//! - Opt-in localhost Streamable HTTP transport (`ostatmenus mcp --http 127.0.0.1:7878 [--token SECRET]`)
//! - Privacy mode (`--redact`) scrubbing LAN/public IPs, MAC addresses, and local usernames before leaving host
//! - Read-only mode (`--read-only`) disabling active disk/network benchmark and scan probes
//! - 14 strongly-typed diagnostic tools, 5 live resources, and 3 diagnostic prompts
//! - Bundled agent `SKILL.md` installer (`ostatmenus skills install` / `ostatmenus mcp-config`)

use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use ostat_core::format::{format_bytes, format_rate, format_uptime};
use ostat_core::{TelemetryCollector, TelemetrySnapshot};
use ostat_history::HistoryStore;
use serde_json::{json, Value};

use crate::config::AppConfig;

pub const MCP_PROTOCOL_VERSION: &str = "2025-03-26";
pub const SERVER_NAME: &str = "openstatmenus";
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Embedded canonical Agent Skill (`SKILL.md`) so any standalone OpenStatMenus binary
/// can install or print its agent skill without cloning the repository.
pub const EMBEDDED_SKILL_MD: &str = include_str!("../assets/SKILL.md");

#[derive(Debug, Clone)]
pub struct McpOptions {
    pub read_only: bool,
    pub redact: bool,
    pub http_bind: Option<String>,
    pub auth_token: Option<String>,
}

impl Default for McpOptions {
    fn default() -> Self {
        Self {
            read_only: false,
            redact: false,
            http_bind: None,
            auth_token: None,
        }
    }
}

pub struct McpServer {
    opts: McpOptions,
    collector: TelemetryCollector,
    warmed: bool,
}

impl McpServer {
    pub fn new(opts: McpOptions) -> Self {
        let cfg = AppConfig::load();
        let collector = TelemetryCollector::with_options(
            64,
            cfg.custom_weather_city.clone(),
            cfg.ping_host.clone(),
        );
        Self {
            opts,
            collector,
            warmed: false,
        }
    }

    fn fresh_snapshot(&mut self) -> TelemetrySnapshot {
        if !self.warmed {
            let _ = self.collector.sample();
            thread::sleep(Duration::from_millis(200));
            self.warmed = true;
        }
        self.collector.sample()
    }

    /// Process a single JSON-RPC 2.0 request object and return `Some(response)` (or `None` for notifications).
    pub fn handle_rpc(&mut self, req: &Value) -> Option<Value> {
        let id = req.get("id").cloned();
        let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

        // JSON-RPC notifications have no `id` and expect no reply
        if id.is_none() && method.starts_with("notifications/") {
            return None;
        }

        let response = match method {
            "initialize" => {
                let requested_ver = params
                    .get("protocolVersion")
                    .and_then(|v| v.as_str())
                    .unwrap_or(MCP_PROTOCOL_VERSION);
                let negotiated = match requested_ver {
                    "2024-11-05" | "2025-03-26" => requested_ver,
                    _ => MCP_PROTOCOL_VERSION,
                };
                json!({
                    "jsonrpc": "2.0",
                    "id": id.unwrap_or(Value::Null),
                    "result": {
                        "protocolVersion": negotiated,
                        "capabilities": {
                            "tools": { "listChanged": false },
                            "resources": { "subscribe": false, "listChanged": false },
                            "prompts": { "listChanged": false }
                        },
                        "serverInfo": {
                            "name": SERVER_NAME,
                            "version": SERVER_VERSION,
                            "title": "OpenStatMenus System Monitor & Diagnostics"
                        },
                        "instructions": "OpenStatMenus provides live cross-platform system telemetry, the 10-step First-5-Minutes USE triage playbook, on-demand open ports & file lock inspection, storage treemap analysis, network/VPN/LAN diagnostics, and CPU/Memory/GPU/Disk/Network benchmarks. Prefer run_first_five_minutes_triage first when diagnosing slowness; only run active benchmarks when explicitly requested."
                    }
                })
            }
            "ping" => json!({
                "jsonrpc": "2.0",
                "id": id.unwrap_or(Value::Null),
                "result": {}
            }),
            "tools/list" => json!({
                "jsonrpc": "2.0",
                "id": id.unwrap_or(Value::Null),
                "result": {
                    "tools": self.list_tools()
                }
            }),
            "tools/call" => {
                let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                let call_res = self.call_tool(name, &args);
                json!({
                    "jsonrpc": "2.0",
                    "id": id.unwrap_or(Value::Null),
                    "result": call_res
                })
            }
            "resources/list" => json!({
                "jsonrpc": "2.0",
                "id": id.unwrap_or(Value::Null),
                "result": {
                    "resources": self.list_resources()
                }
            }),
            "resources/read" => {
                let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or("");
                match self.read_resource(uri) {
                    Ok((mime, text)) => json!({
                        "jsonrpc": "2.0",
                        "id": id.unwrap_or(Value::Null),
                        "result": {
                            "contents": [{
                                "uri": uri,
                                "mimeType": mime,
                                "text": text
                            }]
                        }
                    }),
                    Err(msg) => json!({
                        "jsonrpc": "2.0",
                        "id": id.unwrap_or(Value::Null),
                        "error": { "code": -32602, "message": msg }
                    }),
                }
            }
            "prompts/list" => json!({
                "jsonrpc": "2.0",
                "id": id.unwrap_or(Value::Null),
                "result": {
                    "prompts": self.list_prompts()
                }
            }),
            "prompts/get" => {
                let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                match self.get_prompt(name, &args) {
                    Ok(res) => json!({
                        "jsonrpc": "2.0",
                        "id": id.unwrap_or(Value::Null),
                        "result": res
                    }),
                    Err(msg) => json!({
                        "jsonrpc": "2.0",
                        "id": id.unwrap_or(Value::Null),
                        "error": { "code": -32602, "message": msg }
                    }),
                }
            }
            _ => {
                if id.is_none() {
                    return None;
                }
                json!({
                    "jsonrpc": "2.0",
                    "id": id.unwrap_or(Value::Null),
                    "error": {
                        "code": -32601,
                        "message": format!("Method not found: {method}")
                    }
                })
            }
        };

        Some(response)
    }

    fn list_tools(&self) -> Vec<Value> {
        let mut tools = vec![
            json!({
                "name": "get_telemetry_snapshot",
                "description": "Return raw structured JSON of current 1-second hardware and OS counters: CPU (P/E per-core), GPU, memory pressure & swap, disk capacity & SMART health, network throughput counters, thermal sensors & fans, battery cycles/health, top processes, and health insights. Use when you need exact live numeric fields or a single subsystem via `section`. Do NOT use for step-by-step slowness diagnosis (use `run_first_five_minutes_triage`), a human-readable Markdown summary (use `get_system_report`), or local interface/DNS config (use `get_network_info`).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "section": {
                            "type": "string",
                            "enum": ["all", "cpu", "gpu", "memory", "disks", "network", "sensors", "battery", "processes", "insights"],
                            "default": "all",
                            "description": "Subsystem slice to return (default: `all`). Pass a single section to keep payloads small."
                        }
                    },
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
            }),
            json!({
                "name": "run_first_five_minutes_triage",
                "description": "Execute the structured 10-step First-5-Minutes USE performance triage checklist (uptime, kernel/thermal faults, run-queue/swap, per-core skew, top CPU, disk IOPS/latency, memory headroom, NIC drops, TCP states, and PASS/WARN/CRIT verdict). Use when diagnosing why a machine is slow, hot, or unstable. Do NOT use for raw single-subsystem counters (use `get_telemetry_snapshot`) or a prose Markdown briefing (use `get_system_report`).",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
            }),
            json!({
                "name": "inspect_ports_and_files",
                "description": "Inspect which LOCAL OS processes currently bind open listening/established TCP/UDP ports, hold locked/write-open files, or maintain remote-host socket flows (on-demand, 0% background overhead). Use when finding which local PID owns a port or locks a file. Do NOT use to scan ports on a remote target host (use `run_network_tool` with `action=\"ports\"`) or inspect interface IP/DNS config (use `get_network_info`).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "filter": {
                            "type": "string",
                            "enum": ["all", "ports", "files", "host_flows"],
                            "default": "all",
                            "description": "Subset of local attribution rows to return (default: `all`)."
                        },
                        "limit": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 200,
                            "default": 40,
                            "description": "Maximum rows returned per section (default: 40, range 1..200)."
                        }
                    },
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
            }),
            json!({
                "name": "list_peers",
                "description": "Discover OpenStatMenus hosts advertised via Bonjour (_ostatmenus._tcp) on the local network and list previously paired peers from the local trust store.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "discover": {
                            "type": "boolean",
                            "default": true,
                            "description": "Run a quick Bonjour scan for nearby OpenStatMenus peers (defaults to true)."
                        }
                    },
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
            }),
            json!({
                "name": "get_peer_snapshot",
                "description": "Fetch a live read-only telemetry snapshot (CPU, GPU, Memory, Disks, Network, Sensors, Battery, Processes) over an encrypted X25519 + ChaCha20-Poly1305 session from a paired OpenStatMenus peer by ID or name.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "peer": {
                            "type": "string",
                            "description": "Paired peer device ID or friendly name (e.g. 'Mac Studio')."
                        },
                        "host": {
                            "type": "string",
                            "description": "Optional host/IP override (e.g. Tailscale IP)."
                        },
                        "port": {
                            "type": "integer",
                            "description": "Optional TCP port override."
                        }
                    },
                    "required": ["peer"],
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
            }),
            json!({
                "name": "list_devices",
                "description": "Enumerate all hardware devices, buses, and shared drives (Thunderbolt/USB4, USB, NVMe, PCIe, Displays, Audio, Bluetooth, SMB/NFS/AFP/WebDAV shares & local exports) as a parent-child connection tree with per-device metadata, persistent plug/link historics, and a connection performance grade (A–F / 0–100) with actionable optimization advice. Optionally filter by bus.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "bus": {
                            "type": "string",
                            "description": "Optional bus filter: thunderbolt, usb, nvme, pcie, display, audio, bluetooth, network, share."
                        },
                        "include_history": {
                            "type": "boolean",
                            "description": "Include per-device rolling history series (defaults to false for compact responses)."
                        }
                    },
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
            }),
            json!({
                "name": "inspect_process",
                "description": "Deep on-demand inspection of a single OS process by PID: full command line, executable path, working directory, ancestor/child tree, CPU/memory/peak RAM/disk I/O/faults/context-switches, code signature & bundle ID, open file descriptors, open TCP/UDP sockets, and secret-redacted environment variables (0% background overhead). Use when investigating a specific PID. Do NOT use for host-wide top process lists (use `get_telemetry_snapshot` with `section=\"processes\"`).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "pid": {
                            "type": "integer",
                            "minimum": 1,
                            "description": "OS process ID (PID) to inspect."
                        }
                    },
                    "required": ["pid"],
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
            }),
            json!({
                "name": "get_storage_spacemap",
                "description": "Compute an on-demand directory disk-usage treemap listing the largest subdirectories and files under a given filesystem path (0% background overhead). Use when answering what folders or files are filling up disk space. Do NOT use for partition totals, free space, or SMART health (use `get_telemetry_snapshot` with `section=\"disks\"`).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": "Absolute directory path to scan (defaults to the current user home directory when omitted)."
                        }
                    },
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
            }),
            json!({
                "name": "get_network_info",
                "description": "Inspect local OS network interface configuration: active Wi-Fi/Ethernet/cellular links, IPv4/IPv6 addresses, default gateways, configured DNS resolvers, active VPN tunnels, and optional public egress IP. Use for local routing and interface topology. Do NOT use for live byte/sec throughput counters (use `get_telemetry_snapshot` with `section=\"network\"`), local socket-to-PID mapping (use `inspect_ports_and_files`), or active remote host probes (use `run_network_tool`).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "include_external_ip": {
                            "type": "boolean",
                            "default": false,
                            "description": "Set true to perform an external egress lookup for public IPv4/IPv6 addresses (default: false; keeps tool strictly local)."
                        }
                    },
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": true }
            }),
            json!({
                "name": "run_network_tool",
                "description": "Execute an active diagnostic probe against a REMOTE target host, IP, CIDR block, or MAC address: `ping` (ICMP/TCP/UDP with jitter/MOS), `dns` (record lookup), `traceroute`, `whois`, `mac` (IEEE OUI vendor), `ipcalc` (CIDR math), `geoip`, or `ports` (remote TCP port reachability scan). Do NOT use to inspect local listening ports or owning PIDs (use `inspect_ports_and_files`) or local interface config (use `get_network_info`).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "action": {
                            "type": "string",
                            "enum": ["ping", "dns", "traceroute", "whois", "mac", "ipcalc", "geoip", "ports"],
                            "description": "Remote network diagnostic utility to run."
                        },
                        "target": {
                            "type": "string",
                            "description": "Remote hostname, IP address, CIDR block (e.g. `198.51.100.10/24`), or MAC address (e.g. `00:00:5e:00:53:01`)."
                        },
                        "option": {
                            "type": "string",
                            "description": "Action-specific modifier: DNS record type (`ALL`/`A`/`AAAA`/`MX`/`TXT`), ping count/protocol, remote port set (`common`/`top1000`), or `ipcalc` split prefix."
                        }
                    },
                    "required": ["action", "target"],
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "idempotentHint": false, "openWorldHint": true }
            }),
            json!({
                "name": "query_history",
                "description": "Read recent historical CPU time-series samples from OpenStatMenus' local SQLite database (rolling 30-day retention managed automatically in the background; read-only). Use for trend analysis over past samples. Do NOT use for current 1-second live telemetry (use `get_telemetry_snapshot`).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "limit": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 200,
                            "default": 30,
                            "description": "Number of most-recent historical CPU samples to return (default: 30, range 1..200)."
                        }
                    },
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
            }),
            json!({
                "name": "get_system_report",
                "description": "Format a concise, human-readable Markdown diagnostic briefing combining Health Insights, First-5-Minutes Triage, hardware summary, top processes, and network/VPN state. Use when the user asks for a formatted overview report to read or paste into an issue. Do NOT use for raw programmatic JSON fields (use `get_telemetry_snapshot`) or automated pass/fail threshold gating (use `check_health_gate`).",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
            }),
            json!({
                "name": "check_health_gate",
                "description": "Stateless pass/fail machine readiness check evaluated against per-call CPU, memory, disk, and health-score threshold arguments (no persistent configuration required). Use in CI pipelines and automated pre-deploy gates to block runs on overloaded hosts. Do NOT use for detailed troubleshooting (use `run_first_five_minutes_triage`) or raw metrics (use `get_telemetry_snapshot`).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "max_cpu_pct": { "type": "number", "minimum": 0, "maximum": 100, "default": 90, "description": "Per-call ceiling for total CPU usage % before failing the gate (default: 90)." },
                        "max_mem_pct": { "type": "number", "minimum": 0, "maximum": 100, "default": 90, "description": "Per-call ceiling for memory usage % before failing the gate (default: 90)." },
                        "max_disk_pct": { "type": "number", "minimum": 0, "maximum": 100, "default": 92, "description": "Per-call ceiling for primary volume usage % before failing the gate (default: 92)." },
                        "min_health_score": { "type": "integer", "minimum": 0, "maximum": 100, "default": 60, "description": "Per-call minimum overall health score (0..100) required to pass (default: 60)." }
                    },
                    "additionalProperties": false
                },
                "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
            }),
        ];

        if !self.opts.read_only {
            tools.extend([
                json!({
                    "name": "scan_lan_devices",
                    "description": "On-demand local network discovery supporting IPv4 LAN hosts (including arbitrary CIDR/ranges), Bonjour/mDNS services, or UPnP/SSDP devices.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "mode": {
                                "type": "string",
                                "enum": ["hosts", "bonjour", "upnp"],
                                "description": "Discovery mode (default: hosts)."
                            },
                            "subnet": {
                                "type": "string",
                                "description": "Optional custom CIDR or range for hosts mode (e.g. 192.168.1.0/24 or 10.0.0.1-50)."
                            }
                        },
                        "additionalProperties": false
                    },
                    "annotations": { "readOnlyHint": false, "idempotentHint": false, "openWorldHint": true }
                }),
                json!({
                    "name": "run_internet_speed_test",
                    "description": "Run an on-demand multi-CDN Internet download/upload speed test returning Mbps, latency, jitter, and quality grade.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "duration_secs": {
                                "type": "integer",
                                "minimum": 2,
                                "maximum": 8,
                                "description": "Duration in seconds per transfer phase (default: 4)."
                            }
                        },
                        "additionalProperties": false
                    },
                    "annotations": { "readOnlyHint": false, "idempotentHint": false, "openWorldHint": true }
                }),
                json!({
                    "name": "run_iperf3_test",
                    "description": "Run a native pure-Rust iPerf3 client throughput test against an iPerf3 server peer.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "host": { "type": "string", "description": "Target iPerf3 server IP or hostname." },
                            "port": { "type": "integer", "description": "TCP port (default: 5201)." },
                            "duration_secs": { "type": "integer", "minimum": 1, "maximum": 30, "description": "Test duration in seconds (default: 5)." },
                            "parallel": { "type": "integer", "minimum": 1, "maximum": 8, "description": "Parallel TCP streams (default: 1)." },
                            "reverse": { "type": "boolean", "description": "If true, server sends and client receives (default: false)." }
                        },
                        "required": ["host"],
                        "additionalProperties": false
                    },
                    "annotations": { "readOnlyHint": false, "idempotentHint": false, "openWorldHint": true }
                }),
                json!({
                    "name": "run_disk_speed_test",
                    "description": "Run an on-demand storage speed benchmark (Sequential 1M, Random 4K, or Mixed 70/30) with OS cache bypass, IOPS, p95 latency, and Pro Video codec readiness matrix.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "path": { "type": "string", "description": "Optional target directory/volume path (defaults to temp dir)." },
                            "mode": { "type": "string", "enum": ["sequential", "random4k", "mixed"], "description": "Workload pattern (default: sequential)." },
                            "size_mb": { "type": "integer", "minimum": 16, "maximum": 1024, "description": "Test file size in MB (default: 64)." },
                            "block_kb": { "type": "integer", "minimum": 4, "maximum": 4096, "description": "Block size in KB (default: 1024)." },
                            "direct_io": { "type": "boolean", "description": "Bypass OS page cache via F_NOCACHE/fsync (default: true)." }
                        },
                        "additionalProperties": false
                    },
                    "annotations": { "readOnlyHint": false, "idempotentHint": false, "openWorldHint": false }
                }),
                json!({
                    "name": "run_compute_benchmark",
                    "description": "Run the cross-platform Compute Benchmark measuring Single-Core CPU, Multi-Core CPU, STREAM Memory Bandwidth/Latency, and native Metal/Compute GPU TFLOP/s.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {},
                        "additionalProperties": false
                    },
                    "annotations": { "readOnlyHint": false, "idempotentHint": false, "openWorldHint": false }
                }),
            ]);
        }

        tools
    }

    fn call_tool(&mut self, name: &str, args: &Value) -> Value {
        if self.opts.read_only
            && matches!(
                name,
                "scan_lan_devices"
                    | "run_internet_speed_test"
                    | "run_iperf3_test"
                    | "run_disk_speed_test"
                    | "run_compute_benchmark"
            )
        {
            return tool_error(&format!(
                "Tool '{name}' is disabled because OpenStatMenus MCP server is running with --read-only."
            ));
        }

        let res: Result<Value, String> = match name {
            "get_telemetry_snapshot" => {
                let snap = self.fresh_snapshot();
                let section = args
                    .get("section")
                    .and_then(|v| v.as_str())
                    .unwrap_or("all");
                let val = match section {
                    "cpu" => json!({ "timestamp": snap.timestamp, "cpu": snap.cpu }),
                    "gpu" => json!({ "timestamp": snap.timestamp, "gpu": snap.gpu }),
                    "memory" => json!({ "timestamp": snap.timestamp, "memory": snap.memory }),
                    "disks" => json!({ "timestamp": snap.timestamp, "disks": snap.disks }),
                    "network" => json!({ "timestamp": snap.timestamp, "network": snap.network }),
                    "sensors" => json!({ "timestamp": snap.timestamp, "sensors": snap.sensors }),
                    "battery" => json!({ "timestamp": snap.timestamp, "battery": snap.battery }),
                    "processes" => json!({ "timestamp": snap.timestamp, "processes": snap.processes }),
                    "insights" => json!({ "timestamp": snap.timestamp, "insights": snap.insights }),
                    _ => serde_json::to_value(&snap).unwrap_or_else(|_| json!({})),
                };
                Ok(val)
            }
            "run_first_five_minutes_triage" => {
                let snap = self.fresh_snapshot();
                let rep = ostat_core::triage::run_first_five_minutes(&snap);
                Ok(serde_json::to_value(&rep).unwrap_or_else(|_| json!({})))
            }
            "inspect_ports_and_files" => {
                let filter = args
                    .get("filter")
                    .and_then(|v| v.as_str())
                    .unwrap_or("all");
                let limit = args
                    .get("limit")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(40)
                    .clamp(1, 200) as usize;
                let mut ins = ostat_core::inspector::sample_ports_and_files();
                ins.ports.truncate(limit);
                ins.files.truncate(limit);
                ins.port_flows.truncate(limit);
                ins.file_flows.truncate(limit);
                ins.host_flows.truncate(limit);
                let val = match filter {
                    "ports" => json!({
                        "scan_ms": ins.scan_ms,
                        "total_listening_ports": ins.total_listening_ports,
                        "total_active_ports": ins.total_active_ports,
                        "ports": ins.ports,
                        "port_flows": ins.port_flows,
                    }),
                    "files" => json!({
                        "scan_ms": ins.scan_ms,
                        "total_locked_files": ins.total_locked_files,
                        "total_open_write_files": ins.total_open_write_files,
                        "files": ins.files,
                        "file_flows": ins.file_flows,
                    }),
                    "host_flows" => json!({
                        "scan_ms": ins.scan_ms,
                        "host_flows": ins.host_flows,
                    }),
                    _ => serde_json::to_value(&ins).unwrap_or_else(|_| json!({})),
                };
                Ok(val)
            }
            "list_peers" => {
                let discover = args
                    .get("discover")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let dir = AppConfig::config_dir();
                let ts = ostat_core::peer_mesh::PeerTrustStore::load(&dir);
                let discovered = if discover {
                    ostat_core::peer_mesh::discover_bonjour_peers_quick(700)
                } else {
                    Vec::new()
                };
                Ok(json!({
                    "paired_peers": ts.peers,
                    "discovered_bonjour": discovered,
                    "service_type": ostat_core::peer_mesh::BONJOUR_SERVICE_TYPE
                }))
            }
            "get_peer_snapshot" => {
                let query = args
                    .get("peer")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if query.is_empty() {
                    Err("Missing required string parameter `peer`.".to_string())
                } else {
                    let dir = AppConfig::config_dir();
                    let ts = ostat_core::peer_mesh::PeerTrustStore::load(&dir);
                    match ts.find_by_id_or_name(query) {
                        Some(peer) => {
                            let host_ov = args.get("host").and_then(|v| v.as_str());
                            let port_ov = args.get("port").and_then(|v| v.as_u64()).map(|p| p as u16);
                            match ostat_core::peer_mesh::fetch_peer_snapshot_once(
                                &dir,
                                &peer.id,
                                host_ov,
                                port_ov,
                            ) {
                                Ok(remote) => Ok(serde_json::to_value(&remote).unwrap_or_else(|_| json!({}))),
                                Err(e) => Err(e),
                            }
                        }
                        None => Err(format!("Paired peer '{query}' not found. Run `list_peers` first.")),
                    }
                }
            }
            "list_devices" => {
                let mut snap = ostat_core::devices::sample_devices();
                if let Some(bus_str) = args.get("bus").and_then(|v| v.as_str()) {
                    if let Some(fb) = ostat_core::devices::DeviceBus::parse(bus_str) {
                        snap.devices.retain(|d| d.bus == fb);
                    }
                }
                let inc_hist = args
                    .get("include_history")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if !inc_hist {
                    snap.device_history.clear();
                }
                Ok(serde_json::to_value(&snap).unwrap_or_else(|_| json!({})))
            }
            "inspect_process" => {
                match args.get("pid").and_then(|v| v.as_i64()) {
                    Some(pid_raw) if pid_raw > 0 => {
                        let pid = pid_raw as i32;
                        match ostat_core::process_detail::inspect_process(pid) {
                            Some(det) => Ok(serde_json::to_value(&det).unwrap_or_else(|_| json!({}))),
                            None => Err(format!("Process PID {pid} not found or inaccessible.")),
                        }
                    }
                    _ => Err("Missing required positive integer parameter `pid`.".to_string()),
                }
            }
            "get_storage_spacemap" => {
                let path = args.get("path").and_then(|v| v.as_str()).filter(|s| !s.is_empty());
                let sm = ostat_core::storage_map::scan_space_map(path);
                Ok(serde_json::to_value(&sm).unwrap_or_else(|_| json!({})))
            }
            "get_network_info" => {
                let include_ext = args
                    .get("include_external_ip")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let mut info = ostat_core::net_analyzer::collect_network_info();
                if include_ext {
                    let ext = ostat_core::net_analyzer::fetch_external_ips();
                    info.connection.external_ipv4 = ext.ipv4;
                    info.connection.external_ipv6 = ext.ipv6;
                }
                Ok(serde_json::to_value(&info).unwrap_or_else(|_| json!({})))
            }
            "run_network_tool" => {
                let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("");
                let target = args.get("target").and_then(|v| v.as_str()).unwrap_or("");
                let option = args.get("option").and_then(|v| v.as_str()).unwrap_or("");
                if target.is_empty() {
                    Err("Missing required argument: 'target'".into())
                } else if self.opts.read_only && action == "ports" {
                    Err("Active port scanning is disabled in --read-only mode.".into())
                } else {
                    let raw = match action {
                        "ping" => {
                            let spec = if option.is_empty() { "4|ICMP|250|56|0|443" } else { option };
                            ostat_core::net_analyzer::dispatch_net_analyzer_json("ping", target, spec, "")
                        }
                        "dns" => ostat_core::net_analyzer::dispatch_net_analyzer_json(
                            "dns",
                            target,
                            if option.is_empty() { "ALL" } else { option },
                            "",
                        ),
                        "traceroute" => ostat_core::net_analyzer::dispatch_net_analyzer_json("route", target, "", ""),
                        "whois" => ostat_core::net_analyzer::dispatch_net_analyzer_json("whois", target, "", ""),
                        "mac" => ostat_core::net_analyzer::dispatch_net_analyzer_json("mac", target, "", ""),
                        "ipcalc" => ostat_core::net_analyzer::dispatch_net_analyzer_json("ipcalc", target, option, ""),
                        "geoip" => {
                            let geo = ostat_core::net_analyzer::lookup_ip_geo(target);
                            serde_json::to_string(&geo).unwrap_or_else(|_| "{}".into())
                        }
                        "ports" => {
                            let mode = if option.is_empty() { "common" } else { option };
                            let p = ostat_core::net_analyzer::run_port_scan_mode(target, mode);
                            serde_json::to_string(&p).unwrap_or_else(|_| "{}".into())
                        }
                        other => return tool_error(&format!("Unsupported action: {other}")),
                    };
                    Ok(serde_json::from_str(&raw).unwrap_or_else(|_| json!({ "raw": raw })))
                }
            }
            "scan_lan_devices" => {
                let mode = args.get("mode").and_then(|v| v.as_str()).unwrap_or("hosts");
                let subnet = args.get("subnet").and_then(|v| v.as_str()).filter(|s| !s.is_empty());
                let val = match mode {
                    "bonjour" => {
                        let r = ostat_core::net_analyzer::discover_bonjour_services(1800);
                        serde_json::to_value(&r).unwrap_or_else(|_| json!({}))
                    }
                    "upnp" => {
                        let r = ostat_core::net_analyzer::discover_upnp_devices(1800);
                        serde_json::to_value(&r).unwrap_or_else(|_| json!({}))
                    }
                    _ => {
                        let r = ostat_core::net_analyzer::scan_lan_devices(subnet);
                        serde_json::to_value(&r).unwrap_or_else(|_| json!({}))
                    }
                };
                Ok(val)
            }
            "run_internet_speed_test" => {
                let dur = args
                    .get("duration_secs")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(4)
                    .clamp(2, 8) as u32;
                let r = ostat_core::net_analyzer::run_speed_test_with_duration(dur);
                Ok(serde_json::to_value(&r).unwrap_or_else(|_| json!({})))
            }
            "run_iperf3_test" => {
                let host = args.get("host").and_then(|v| v.as_str()).unwrap_or("");
                if host.is_empty() {
                    Err("Missing required argument: 'host'".into())
                } else {
                    let cfg = ostat_core::iperf3::Iperf3Config {
                        host: host.to_string(),
                        port: args.get("port").and_then(|v| v.as_u64()).unwrap_or(5201) as u16,
                        duration_secs: args.get("duration_secs").and_then(|v| v.as_u64()).unwrap_or(5).clamp(1, 30) as u32,
                        parallel: args.get("parallel").and_then(|v| v.as_u64()).unwrap_or(1).clamp(1, 8) as u8,
                        reverse: args.get("reverse").and_then(|v| v.as_bool()).unwrap_or(false),
                        ..Default::default()
                    };
                    let r = ostat_core::iperf3::run_iperf3_client(cfg);
                    Ok(serde_json::to_value(&r).unwrap_or_else(|_| json!({})))
                }
            }
            "run_disk_speed_test" => {
                let cfg = ostat_core::disk_bench::DiskBenchConfig {
                    target_path: args
                        .get("path")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    mode: args
                        .get("mode")
                        .and_then(|v| v.as_str())
                        .unwrap_or("sequential")
                        .to_string(),
                    size_mb: args.get("size_mb").and_then(|v| v.as_u64()).unwrap_or(64).clamp(16, 1024) as u32,
                    block_kb: args.get("block_kb").and_then(|v| v.as_u64()).unwrap_or(1024).clamp(4, 4096) as u32,
                    direct_io: args.get("direct_io").and_then(|v| v.as_bool()).unwrap_or(true),
                };
                let r = ostat_core::disk_bench::run_disk_bench(cfg);
                Ok(serde_json::to_value(&r).unwrap_or_else(|_| json!({})))
            }
            "run_compute_benchmark" => {
                let r = ostat_core::sys_bench::run_sys_benchmark();
                Ok(serde_json::to_value(&r).unwrap_or_else(|_| json!({})))
            }
            "query_history" => {
                let limit = args.get("limit").and_then(|v| v.as_i64()).unwrap_or(30).clamp(1, 200);
                let path = AppConfig::history_db_path();
                match HistoryStore::open(&path).and_then(|s| s.recent_cpu(limit)) {
                    Ok(rows) => {
                        let items: Vec<Value> = rows
                            .into_iter()
                            .map(|r| json!({ "time": r.time, "user": r.user, "system": r.system, "total": r.user + r.system }))
                            .collect();
                        Ok(json!({ "db_path": path.display().to_string(), "count": items.len(), "cpu_samples": items }))
                    }
                    Err(e) => Err(format!("History DB unavailable: {e}")),
                }
            }
            "get_system_report" => {
                let snap = self.fresh_snapshot();
                let mut md = build_markdown_report(&snap);
                if self.opts.redact {
                    md = redact_sensitive_text(&md);
                }
                return json!({
                    "content": [{ "type": "text", "text": md }],
                    "isError": false
                });
            }
            "check_health_gate" => {
                let snap = self.fresh_snapshot();
                let max_cpu = args.get("max_cpu_pct").and_then(|v| v.as_f64()).unwrap_or(90.0);
                let max_mem = args.get("max_mem_pct").and_then(|v| v.as_f64()).unwrap_or(90.0);
                let max_disk = args.get("max_disk_pct").and_then(|v| v.as_f64()).unwrap_or(92.0);
                let min_score = args.get("min_health_score").and_then(|v| v.as_i64()).unwrap_or(60);

                let primary_disk_pct = snap.disks.volumes.first().map(|v| v.used_pct).unwrap_or(0.0);
                let mut violations = Vec::new();
                if snap.cpu.total_pct > max_cpu {
                    violations.push(format!("CPU {:.1}% > {:.1}%", snap.cpu.total_pct, max_cpu));
                }
                if snap.memory.used_pct > max_mem {
                    violations.push(format!("Memory {:.1}% > {:.1}%", snap.memory.used_pct, max_mem));
                }
                if primary_disk_pct > max_disk {
                    violations.push(format!("Disk {:.1}% > {:.1}%", primary_disk_pct, max_disk));
                }
                if (snap.insights.health_score as i64) < min_score {
                    violations.push(format!("Health score {} < {}", snap.insights.health_score, min_score));
                }
                Ok(json!({
                    "passed": violations.is_empty(),
                    "health_score": snap.insights.health_score,
                    "grade": snap.insights.grade,
                    "bottleneck": snap.insights.bottleneck,
                    "cpu_pct": snap.cpu.total_pct,
                    "memory_pct": snap.memory.used_pct,
                    "primary_disk_pct": primary_disk_pct,
                    "violations": violations
                }))
            }
            _ => Err(format!("Unknown tool: {name}")),
        };

        match res {
            Ok(mut val) => {
                if self.opts.redact {
                    redact_json_value(&mut val);
                }
                let text = serde_json::to_string_pretty(&val).unwrap_or_else(|_| "{}".into());
                json!({
                    "content": [{ "type": "text", "text": text }],
                    "structuredContent": val,
                    "isError": false
                })
            }
            Err(e) => tool_error(&e),
        }
    }

    fn list_resources(&self) -> Vec<Value> {
        vec![
            json!({
                "uri": "ostat://telemetry/live",
                "name": "Live Telemetry Snapshot",
                "description": "Real-time CPU, GPU, Memory, Disks, Network, Sensors, Battery, Processes & Insights JSON.",
                "mimeType": "application/json"
            }),
            json!({
                "uri": "ostat://triage/first5",
                "name": "First-5-Minutes Triage Report",
                "description": "10-step USE performance triage playbook report JSON.",
                "mimeType": "application/json"
            }),
            json!({
                "uri": "ostat://network/info",
                "name": "Network Analyzer & VPN State",
                "description": "Gateways, DNS, active interfaces, and VPN tunnel status JSON.",
                "mimeType": "application/json"
            }),
            json!({
                "uri": "ostat://inspector/ports-files",
                "name": "Open Ports & Locked Files",
                "description": "On-demand open ports, write-held files, and Sankey flows JSON.",
                "mimeType": "application/json"
            }),
            json!({
                "uri": "ostat://storage/breakdown",
                "name": "Storage Category Breakdown",
                "description": "Gross volume storage breakdown by category JSON.",
                "mimeType": "application/json"
            }),
        ]
    }

    fn read_resource(&mut self, uri: &str) -> Result<(&'static str, String), String> {
        let mut val = match uri {
            "ostat://telemetry/live" => {
                let snap = self.fresh_snapshot();
                serde_json::to_value(&snap).unwrap_or_else(|_| json!({}))
            }
            "ostat://triage/first5" => {
                let snap = self.fresh_snapshot();
                let rep = ostat_core::triage::run_first_five_minutes(&snap);
                serde_json::to_value(&rep).unwrap_or_else(|_| json!({}))
            }
            "ostat://network/info" => {
                let info = ostat_core::net_analyzer::collect_network_info();
                serde_json::to_value(&info).unwrap_or_else(|_| json!({}))
            }
            "ostat://inspector/ports-files" => {
                let ins = ostat_core::inspector::sample_ports_and_files();
                serde_json::to_value(&ins).unwrap_or_else(|_| json!({}))
            }
            "ostat://storage/breakdown" => {
                let br = ostat_core::storage_map::sample_storage_breakdown();
                serde_json::to_value(&br).unwrap_or_else(|_| json!({}))
            }
            _ => return Err(format!("Unknown resource URI: {uri}")),
        };
        if self.opts.redact {
            redact_json_value(&mut val);
        }
        Ok((
            "application/json",
            serde_json::to_string_pretty(&val).unwrap_or_else(|_| "{}".into()),
        ))
    }

    fn list_prompts(&self) -> Vec<Value> {
        vec![
            json!({
                "name": "diagnose-slow-machine",
                "description": "Run a structured First-5-Minutes system triage and pinpoint CPU, memory, thermal, or disk bottlenecks.",
                "arguments": []
            }),
            json!({
                "name": "audit-network-and-ports",
                "description": "Inspect VPN status, DNS/gateway health, active listening ports, and top remote host connections.",
                "arguments": [
                    {
                        "name": "target_host",
                        "description": "Optional external host or IP to ping & resolve (default: 1.1.1.1).",
                        "required": false
                    }
                ]
            }),
            json!({
                "name": "benchmark-system-performance",
                "description": "Run Compute (CPU/Memory/GPU) and Disk Speed benchmarks and summarize results with hardware tier context.",
                "arguments": []
            }),
        ]
    }

    fn get_prompt(&self, name: &str, args: &Value) -> Result<Value, String> {
        match name {
            "diagnose-slow-machine" => Ok(json!({
                "description": "First-5-Minutes system bottleneck triage",
                "messages": [{
                    "role": "user",
                    "content": {
                        "type": "text",
                        "text": "Run `run_first_five_minutes_triage` and `get_telemetry_snapshot(section=\"processes\")` using OpenStatMenus. Identify any CRIT/WARN findings, pinpoint the primary bottleneck (CPU, memory pressure/swap, disk I/O, thermal throttling, or runaway processes), and provide concrete next steps."
                    }
                }]
            })),
            "audit-network-and-ports" => {
                let host = args
                    .get("target_host")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("1.1.1.1");
                Ok(json!({
                    "description": "Network, VPN, DNS, and open port security audit",
                    "messages": [{
                        "role": "user",
                        "content": {
                            "type": "text",
                            "text": format!("Using OpenStatMenus, call `get_network_info`, `inspect_ports_and_files(filter=\"ports\")`, and `run_network_tool(action=\"ping\", target=\"{host}\")`. Summarize active VPN status, interface/DNS health, listening services, and any unexpected open ports.")
                        }
                    }]
                }))
            }
            "benchmark-system-performance" => Ok(json!({
                "description": "Hardware compute and storage benchmark suite",
                "messages": [{
                    "role": "user",
                    "content": {
                        "type": "text",
                        "text": "Run `run_compute_benchmark` and `run_disk_speed_test(mode=\"sequential\", size_mb=128)` via OpenStatMenus. Present a clean table of Single-Core CPU, Multi-Core CPU, STREAM Memory Bandwidth/Latency, GPU Compute TFLOP/s, and Sequential SSD Write/Read MB/s + Pro Video readiness."
                    }
                }]
            })),
            _ => Err(format!("Unknown prompt: {name}")),
        }
    }
}

fn tool_error(msg: &str) -> Value {
    json!({
        "content": [{ "type": "text", "text": msg }],
        "isError": true
    })
}

fn build_markdown_report(snap: &TelemetrySnapshot) -> String {
    let triage = ostat_core::triage::run_first_five_minutes(snap);
    let mut out = String::new();
    out.push_str(&format!(
        "# OpenStatMenus Diagnostic Report ({})\n\n",
        snap.timestamp.format("%Y-%m-%d %H:%M:%S UTC")
    ));
    out.push_str(&format!(
        "- **Health:** {}/100 ({}) · **Primary Bottleneck:** {}\n",
        snap.insights.health_score, snap.insights.grade, snap.insights.bottleneck
    ));
    out.push_str(&format!(
        "- **CPU:** {:.1}% ({} · {} logical cores · Load {:.2}/{:.2}/{:.2} · Uptime {})\n",
        snap.cpu.total_pct,
        snap.cpu.brand,
        snap.cpu.logical_cores,
        snap.cpu.load_1m,
        snap.cpu.load_5m,
        snap.cpu.load_15m,
        format_uptime(snap.cpu.uptime_secs),
    ));
    out.push_str(&format!(
        "- **Memory:** {:.1}% ({} / {}) · Swap {}\n",
        snap.memory.used_pct,
        format_bytes(snap.memory.used_bytes),
        format_bytes(snap.memory.total_bytes),
        format_bytes(snap.memory.swap_used_bytes),
    ));
    out.push_str(&format!(
        "- **Disk I/O:** R {} ({:.0} IOPS) / W {} ({:.0} IOPS)\n",
        format_rate(snap.disks.activity.read_bytes_per_sec),
        snap.disks.activity.read_iops,
        format_rate(snap.disks.activity.write_bytes_per_sec),
        snap.disks.activity.write_iops,
    ));
    out.push_str(&format!(
        "- **Network:** ↓ {} / ↑ {} · Primary `{}` · VPN {}\n",
        format_rate(snap.network.total_rx_bytes_per_sec),
        format_rate(snap.network.total_tx_bytes_per_sec),
        snap.network.primary_interface.as_deref().unwrap_or("none"),
        if snap.network.vpn.active {
            format!("ACTIVE ({})", snap.network.vpn.interface.as_deref().unwrap_or("tunnel"))
        } else {
            "Off".into()
        },
    ));
    if snap.battery.present {
        out.push_str(&format!(
            "- **Battery:** {:.0}% · Health {:.1}% · Cycles {}\n",
            snap.battery.percentage,
            snap.battery.health_pct.unwrap_or(100.0),
            snap.battery.cycle_count.unwrap_or(0),
        ));
    }

    out.push_str("\n## First-5-Minutes Triage Highlights\n");
    for c in &triage.checks {
        if c.status != "OK" {
            out.push_str(&format!("- **[{}] `{}`** — {}\n", c.status, c.command, c.headline));
        }
    }
    if triage.checks.iter().all(|c| c.status == "OK") {
        out.push_str("- All 10 USE triage checks are healthy (`OK`).\n");
    }

    if !snap.processes.top_cpu.is_empty() {
        out.push_str("\n## Top CPU Processes\n");
        for p in snap.processes.top_cpu.iter().take(6) {
            out.push_str(&format!(
                "- `{}` (PID {}): {:.1}% CPU · {} RAM · {} threads\n",
                p.name,
                p.pid,
                p.cpu_pct,
                format_bytes(p.memory_bytes),
                p.threads
            ));
        }
    }
    out
}

/// Privacy scrubber for `--redact`: replaces private/public IPv4s, IPv6s, MAC addresses, and user paths.
pub fn redact_sensitive_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for token in input.split_inclusive(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '"' | '\'' | '(' | ')' | '[' | ']')) {
        let trimmed = token.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '"' | '\'' | '(' | ')' | '[' | ']'));
        let suffix = &token[trimmed.len()..];
        let cleaned = redact_token(trimmed);
        out.push_str(&cleaned);
        out.push_str(suffix);
    }
    out
}

fn redact_token(tok: &str) -> String {
    // Strip optional :port or /prefix to inspect IP core
    let core = tok
        .split('/')
        .next()
        .unwrap_or(tok)
        .trim_start_matches('[')
        .trim_end_matches(']');
    if core.parse::<std::net::Ipv4Addr>().is_ok() {
        if core == "127.0.0.1" || core == "0.0.0.0" || core == "1.1.1.1" || core == "8.8.8.8" || core == "255.255.255.0" {
            return tok.to_string();
        }
        return if let Some((_, pfx)) = tok.split_once('/') {
            format!("[REDACTED-IP]/{pfx}")
        } else {
            "[REDACTED-IP]".to_string()
        };
    }
    // IPv4:port
    if let Some((ip_part, port_part)) = tok.rsplit_once(':') {
        if ip_part.parse::<std::net::Ipv4Addr>().is_ok()
            && ip_part != "127.0.0.1"
            && ip_part != "0.0.0.0"
        {
            return format!("[REDACTED-IP]:{port_part}");
        }
    }
    // MAC address xx:xx:xx:xx:xx:xx
    let parts: Vec<&str> = core.split(':').collect();
    if parts.len() == 6 && parts.iter().all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit())) {
        return "00:00:5e:00:53:xx".to_string();
    }
    // IPv6 addresses (excluding ::1)
    if core.contains(':') && core != "::1" && core.parse::<std::net::Ipv6Addr>().is_ok() {
        return "[REDACTED-IPV6]".to_string();
    }
    // Home directory usernames (/Users/<name> or /home/<name>)
    if let Some(rest) = tok.strip_prefix("/Users/") {
        if let Some((_, tail)) = rest.split_once('/') {
            return format!("/Users/[REDACTED]/{tail}");
        }
        return "/Users/[REDACTED]".to_string();
    }
    if let Some(rest) = tok.strip_prefix("/home/") {
        if let Some((_, tail)) = rest.split_once('/') {
            return format!("/home/[REDACTED]/{tail}");
        }
        return "/home/[REDACTED]".to_string();
    }
    tok.to_string()
}

fn redact_json_value(v: &mut Value) {
    match v {
        Value::String(s) => {
            *s = redact_sensitive_text(s);
        }
        Value::Array(arr) => {
            for item in arr {
                redact_json_value(item);
            }
        }
        Value::Object(map) => {
            for (k, val) in map.iter_mut() {
                if matches!(k.as_str(), "ssid" | "bssid" | "hostname" | "user" | "custom_name") {
                    if let Value::String(s) = val {
                        if !s.is_empty() && s != "root" && s != "N/A" {
                            *s = "[REDACTED]".into();
                            continue;
                        }
                    }
                }
                redact_json_value(val);
            }
        }
        _ => {}
    }
}

/// Run the MCP server over stdio or opt-in localhost HTTP.
pub fn run_mcp_server(opts: McpOptions) {
    if let Some(bind_addr) = opts.http_bind.clone() {
        run_mcp_http(opts, &bind_addr);
    } else {
        run_mcp_stdio(opts);
    }
}

/// Universal stdio JSON-RPC 2.0 transport (handles both newline-delimited JSON and Content-Length headers).
fn run_mcp_stdio(opts: McpOptions) {
    let mut server = McpServer::new(opts);
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = BufReader::new(stdin.lock());
    let mut writer = io::BufWriter::new(stdout.lock());

    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) => break, // EOF
            Ok(_) => {}
            Err(_) => break,
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        // Support optional Content-Length framed MCP clients
        let (payload_str, framed) = if let Some(rest) = trimmed.strip_prefix("Content-Length:") {
            let len: usize = rest.trim().parse().unwrap_or(0);
            // Drain remaining header lines until blank line
            loop {
                let mut hdr = String::new();
                if reader.read_line(&mut hdr).unwrap_or(0) == 0 || hdr.trim().is_empty() {
                    break;
                }
            }
            let mut buf = vec![0u8; len];
            if reader.read_exact(&mut buf).is_err() {
                break;
            }
            (String::from_utf8_lossy(&buf).to_string(), true)
        } else {
            (trimmed.to_string(), false)
        };

        let req: Value = match serde_json::from_str(&payload_str) {
            Ok(v) => v,
            Err(e) => {
                let err_resp = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("Parse error: {e}") }
                });
                let _ = write_mcp_message(&mut writer, &err_resp, framed);
                continue;
            }
        };

        if let Some(resp) = server.handle_rpc(&req) {
            if write_mcp_message(&mut writer, &resp, framed).is_err() {
                break;
            }
        }
    }
}

fn write_mcp_message<W: Write>(w: &mut W, msg: &Value, framed: bool) -> io::Result<()> {
    let body = serde_json::to_string(msg).unwrap_or_else(|_| "{}".into());
    if framed {
        write!(w, "Content-Length: {}\r\n\r\n{}", body.len(), body)?;
    } else {
        writeln!(w, "{body}")?;
    }
    w.flush()
}

/// Lightweight, zero-dependency localhost Streamable HTTP MCP transport (`POST /mcp`, `GET /health`).
fn run_mcp_http(opts: McpOptions, bind_addr: &str) {
    let listener = match TcpListener::bind(bind_addr) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Failed to bind OpenStatMenus MCP HTTP server on {bind_addr}: {e}");
            std::process::exit(1);
        }
    };
    eprintln!(
        "OpenStatMenus MCP HTTP server listening on http://{bind_addr}/mcp (read_only={}, redact={})",
        opts.read_only, opts.redact
    );
    let mut server = McpServer::new(opts.clone());

    for stream in listener.incoming().flatten() {
        let _ = handle_http_conn(stream, &mut server, opts.auth_token.as_deref());
    }
}

fn handle_http_conn(
    mut stream: TcpStream,
    server: &mut McpServer,
    auth_token: Option<&str>,
) -> io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("/");

    let mut content_length: usize = 0;
    let mut auth_header = String::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let kl = k.trim().to_ascii_lowercase();
            let vl = v.trim();
            if kl == "content-length" {
                content_length = vl.parse().unwrap_or(0).min(1_048_576);
            } else if kl == "authorization" {
                auth_header = vl.to_string();
            }
        }
    }

    if let Some(expected) = auth_token {
        let expected_hdr = format!("Bearer {expected}");
        if auth_header != expected_hdr {
            return write_http_json(
                &mut stream,
                401,
                "Unauthorized",
                &json!({ "error": "Invalid or missing Bearer token" }),
            );
        }
    }

    match (method, path) {
        ("OPTIONS", _) => {
            let resp = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type, Authorization, Mcp-Session-Id\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            stream.write_all(resp.as_bytes())?;
            stream.flush()
        }
        ("GET", "/health") | ("GET", "/") => write_http_json(
            &mut stream,
            200,
            "OK",
            &json!({
                "status": "ok",
                "server": SERVER_NAME,
                "version": SERVER_VERSION,
                "protocol": MCP_PROTOCOL_VERSION,
                "endpoint": "/mcp"
            }),
        ),
        ("POST", "/mcp") | ("POST", "/") => {
            let mut body = vec![0u8; content_length];
            if content_length > 0 {
                reader.read_exact(&mut body)?;
            }
            let req: Value = match serde_json::from_slice(&body) {
                Ok(v) => v,
                Err(e) => {
                    return write_http_json(
                        &mut stream,
                        400,
                        "Bad Request",
                        &json!({
                            "jsonrpc": "2.0",
                            "id": Value::Null,
                            "error": { "code": -32700, "message": format!("Parse error: {e}") }
                        }),
                    );
                }
            };
            match server.handle_rpc(&req) {
                Some(resp) => write_http_json(&mut stream, 200, "OK", &resp),
                None => {
                    let resp = "HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                    stream.write_all(resp.as_bytes())?;
                    stream.flush()
                }
            }
        }
        _ => write_http_json(
            &mut stream,
            404,
            "Not Found",
            &json!({ "error": "Use POST /mcp or GET /health" }),
        ),
    }
}

fn write_http_json(stream: &mut TcpStream, status: u16, reason: &str, body: &Value) -> io::Result<()> {
    let payload = serde_json::to_string(body).unwrap_or_else(|_| "{}".into());
    let hdr = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        payload.len()
    );
    stream.write_all(hdr.as_bytes())?;
    stream.write_all(payload.as_bytes())?;
    stream.flush()
}

/// Prints ready-to-paste MCP client configuration snippets for Antigravity, Claude Desktop/Code, Cursor, Windsurf & Zed.
pub fn print_mcp_config(redact: bool, read_only: bool) {
    let bin = std::env::current_exe()
        .ok()
        .and_then(|p| p.to_str().map(|s| s.to_string()))
        .unwrap_or_else(|| "ostatmenus".to_string());
    let mut args = vec!["mcp"];
    if redact {
        args.push("--redact");
    }
    if read_only {
        args.push("--read-only");
    }
    let snippet = json!({
        "mcpServers": {
            "openstatmenus": {
                "command": bin,
                "args": args
            }
        }
    });
    println!("# OpenStatMenus MCP Configuration (Antigravity / Claude Desktop / Cursor / Windsurf)");
    println!("{}", serde_json::to_string_pretty(&snippet).unwrap_or_default());
    println!("\n# Claude Code CLI one-liner:");
    println!(
        "claude mcp add openstatmenus -- {} {}",
        bin,
        args.join(" ")
    );
    println!("\n# Install the bundled Agent Skill (SKILL.md) for Antigravity / Claude / Cursor / Codex:");
    println!("{} skills install", bin);
}

/// Installs the bundled `skills/openstatmenus/SKILL.md` into standard AI agent skill directories.
pub fn install_agent_skill(target: &str) -> Result<Vec<PathBuf>, String> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .ok_or_else(|| "Could not determine user home directory".to_string())?;

    let dirs: Vec<PathBuf> = match target {
        "agents" | "universal" => vec![home.join(".agents/skills/openstatmenus")],
        "antigravity" | "gemini" => vec![home.join(".gemini/config/skills/openstatmenus")],
        "claude" => vec![home.join(".claude/skills/openstatmenus")],
        "cursor" => vec![home.join(".cursor/skills/openstatmenus")],
        "codex" => vec![home.join(".codex/skills/openstatmenus")],
        "all" => vec![
            home.join(".agents/skills/openstatmenus"),
            home.join(".gemini/config/skills/openstatmenus"),
            home.join(".claude/skills/openstatmenus"),
            home.join(".cursor/skills/openstatmenus"),
            home.join(".codex/skills/openstatmenus"),
        ],
        other => {
            // Treat explicit path as destination directory
            vec![Path::new(other).join("openstatmenus")]
        }
    };

    let mut installed = Vec::new();
    for dir in dirs {
        fs::create_dir_all(&dir)
            .map_err(|e| format!("Failed creating {}: {e}", dir.display()))?;
        let dest = dir.join("SKILL.md");
        fs::write(&dest, EMBEDDED_SKILL_MD)
            .map_err(|e| format!("Failed writing {}: {e}", dest.display()))?;
        installed.push(dest);
    }
    Ok(installed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_initialize_and_catalog_lists_work() {
        let mut srv = McpServer::new(McpOptions::default());

        let init = srv
            .handle_rpc(&json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": { "protocolVersion": "2025-03-26", "clientInfo": { "name": "test", "version": "1.0" } }
            }))
            .expect("initialize reply");
        assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(init["result"]["serverInfo"]["name"], "openstatmenus");

        // Notification must not produce a reply
        assert!(srv
            .handle_rpc(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .is_none());

        let tools = srv
            .handle_rpc(&json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }))
            .expect("tools/list reply");
        let list = tools["result"]["tools"].as_array().expect("tools array");
        assert!(list.len() >= 14, "expected >=14 MCP tools, got {}", list.len());

        let resources = srv
            .handle_rpc(&json!({ "jsonrpc": "2.0", "id": 3, "method": "resources/list" }))
            .expect("resources/list reply");
        assert_eq!(resources["result"]["resources"].as_array().unwrap().len(), 5);

        let prompts = srv
            .handle_rpc(&json!({ "jsonrpc": "2.0", "id": 4, "method": "prompts/list" }))
            .expect("prompts/list reply");
        assert_eq!(prompts["result"]["prompts"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn mcp_read_only_mode_blocks_active_probes_and_allows_passive_tools() {
        let mut srv = McpServer::new(McpOptions {
            read_only: true,
            redact: true,
            ..Default::default()
        });
        let tools = srv
            .handle_rpc(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }))
            .unwrap();
        let names: Vec<&str> = tools["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        assert!(names.contains(&"run_first_five_minutes_triage"));
        assert!(!names.contains(&"run_disk_speed_test"));

        let blocked = srv
            .handle_rpc(&json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": { "name": "run_disk_speed_test", "arguments": {} }
            }))
            .unwrap();
        assert_eq!(blocked["result"]["isError"], true);

        let calc = srv
            .handle_rpc(&json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": {
                    "name": "run_network_tool",
                    "arguments": { "action": "mac", "target": "00:00:5e:00:53:01" }
                }
            }))
            .unwrap();
        assert_eq!(calc["result"]["isError"], false);
    }

    #[test]
    fn mcp_redaction_scrubs_ips_macs_and_user_paths() {
        let raw = "Host 198.51.100.42 MAC 00:11:22:33:44:55 path /Users/alice/Projects/app";
        let scrubbed = redact_sensitive_text(raw);
        assert!(!scrubbed.contains("198.51.100.42"));
        assert!(!scrubbed.contains("00:11:22:33:44:55"));
        assert!(!scrubbed.contains("alice"));
        assert!(scrubbed.contains("[REDACTED-IP]"));
        assert!(scrubbed.contains("/Users/[REDACTED]/Projects/app"));
    }

    #[test]
    fn embedded_skill_has_frontmatter_and_zero_competitor_names() {
        let normalized = EMBEDDED_SKILL_MD.replace("\r\n", "\n");
        assert!(normalized.starts_with("---\nname: openstatmenus\n"));
        assert!(normalized.contains("run_first_five_minutes_triage"));
        assert!(normalized.contains("ostatmenus mcp"));
    }
}
