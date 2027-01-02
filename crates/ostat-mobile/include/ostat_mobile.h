#ifndef OSTAT_MOBILE_H
#define OSTAT_MOBILE_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/// Initialize the pure-Rust telemetry engine and optional SQLite history store.
/// Pass NULL or empty string for `db_path_utf8` to run with in-memory history only.
bool ostat_mobile_init(const char *db_path_utf8);

/// Sample live OS telemetry and return a newly allocated UTF-8 JSON string containing
/// `{ "snapshot": ..., "history": { "cpu": [...], "memory_pressure": [...], "network": [...], "disk_io": [...] } }`.
/// Caller MUST free the returned pointer using `ostat_mobile_free_string`.
char *ostat_mobile_sample_json(void);

/// Query historical rollup series from SQLite (or live ring buffer).
/// `metric`: "cpu" | "memory" | "network" | "disks" | "gpu" | "sensors" | "battery"
/// `range`: "Live" | "1h" | "24h" | "7d" | "30d"
/// Caller MUST free the returned pointer using `ostat_mobile_free_string`.
char *ostat_mobile_history_json(const char *metric, const char *range, int32_t buckets);

/// On-demand open ports & locked/open files scan with pre-aggregated Sankey flow ribbons.
/// Caller MUST free the returned pointer using `ostat_mobile_free_string`.
char *ostat_mobile_inspect_json(void);

/// Fast cached gross storage breakdown (System, Apps, Docs, Media, Developer, Caches, Free).
/// Caller MUST free the returned pointer using `ostat_mobile_free_string`.
char *ostat_mobile_storage_breakdown_json(void);

/// Strictly on-demand squarified treemap space map scan.
/// Pass NULL or empty string for default root directory.
/// Caller MUST free the returned pointer using `ostat_mobile_free_string`.
char *ostat_mobile_space_map_json(const char *root_path_utf8);

/// Strictly on-demand Network Analyzer dispatcher:
/// `action`: "info" | "report" | "external_ip" | "mac" | "ipcalc" | "lan" | "bonjour" | "upnp" | "ping" | "dns" | "ports" | "whois" | "route" | "speed"
/// Caller MUST free the returned pointer using `ostat_mobile_free_string`.
char *ostat_mobile_net_analyzer_json(const char *action_utf8, const char *arg1_utf8, const char *arg2_utf8, const char *arg3_utf8);

/// Strictly on-demand Netflix "First 5 Minutes" (60s) 10-step performance triage playbook.
/// Caller MUST free the returned pointer using `ostat_mobile_free_string`.
char *ostat_mobile_triage_json(void);

/// Strictly on-demand Disk Speed Test (sequential | random | mixed).
/// Caller MUST free the returned pointer using `ostat_mobile_free_string`.
char *ostat_mobile_disk_bench_json(const char *target_path_utf8, const char *mode_utf8, int32_t size_mb, int32_t block_kb, bool direct_io);

/// Live progress snapshot of an in-flight Disk Speed Test.
/// Caller MUST free the returned pointer using `ostat_mobile_free_string`.
char *ostat_mobile_disk_bench_progress_json(void);

/// Cooperatively cancels an in-flight Disk Speed Test.
void ostat_mobile_disk_bench_cancel(void);

/// Strictly on-demand System Performance Benchmark (CPU Single/Multi, Memory, FP32 Compute).
/// Caller MUST free the returned pointer using `ostat_mobile_free_string`.
char *ostat_mobile_sys_bench_json(void);

/// Live progress snapshot of an in-flight System Performance Benchmark.
/// Caller MUST free the returned pointer using `ostat_mobile_free_string`.
char *ostat_mobile_sys_bench_progress_json(void);

/// Cooperatively cancels an in-flight System Performance Benchmark.
void ostat_mobile_sys_bench_cancel(void);

/// Returns JSON `{"edition":"Power"|"Store","is_power":true|false}`.
/// Caller MUST free the returned pointer using `ostat_mobile_free_string`.
char *ostat_mobile_edition_json(void);

/// Returns localized UI string catalog & supported language list JSON for `lang_code_utf8` ("auto", "en", "es", "pt", "fr", "de", "ja", "zh-CN", "ko", "it", "nl", "pl", "ru").
/// Caller MUST free the returned pointer using `ostat_mobile_free_string`.
char *ostat_mobile_i18n_json(const char *lang_code_utf8);

/// Initialize persistent Peer Mesh identity & trust store directory (sandboxed Application Support path).
bool ostat_mobile_peer_init(const char *storage_dir_utf8);

/// Pair with a remote OpenStatMenus host using its 6-digit PIN. Returns JSON `{"ok":true,"peer":...}` or `{"ok":false,"error":"..."}`.
/// Caller MUST free the returned pointer using `ostat_mobile_free_string`.
char *ostat_mobile_peer_pair_json(const char *host_utf8, uint16_t port, const char *pin_utf8);

/// List saved paired peers as JSON array.
/// Caller MUST free the returned pointer using `ostat_mobile_free_string`.
char *ostat_mobile_peer_list_json(void);

/// Remove a paired peer by ID. Returns true if removed.
bool ostat_mobile_peer_revoke(const char *peer_id_utf8);

/// Start encrypted 1 Hz read-only telemetry subscription to a paired peer.
bool ostat_mobile_peer_connect(const char *peer_id_utf8, const char *host_utf8, uint16_t port);

/// Disconnect any active remote peer stream (0 idle traffic).
void ostat_mobile_peer_disconnect(void);

/// Return latest remote peer stream state (`{"connected":bool,"host":...,"snapshot":...,"history":...,"latency_ms":...,"error":...}`).
/// Caller MUST free the returned pointer using `ostat_mobile_free_string`.
char *ostat_mobile_peer_latest_json(void);

/// Start this mobile device as an encrypted read-only Peer Host. Returns JSON `{"ok":true,"port":...,"device_id":"...","fingerprint":"...","host_hint":"...","name":"...","os":"...","arch":"..."}`.
/// Caller MUST free the returned pointer using `ostat_mobile_free_string`.
char *ostat_mobile_peer_server_start_json(const char *device_name_utf8, uint16_t port);

/// Stop this mobile device's Peer Host server.
void ostat_mobile_peer_server_stop(void);

/// Generate a 120-second 6-digit pairing PIN + QR URI on this mobile Peer Host.
/// Caller MUST free the returned pointer using `ostat_mobile_free_string`.
char *ostat_mobile_peer_server_start_pairing_json(void);

/// Return current mobile Peer Host status (`{"running":bool,"port":...,"host_hint":"...","active_pin":...,"pin_ttl_secs":...,"paired_count":...,"connected_count":...}`).
/// Caller MUST free the returned pointer using `ostat_mobile_free_string`.
char *ostat_mobile_peer_server_status_json(void);

/// Feed native mobile battery state (e.g. iOS UIDevice.current.batteryLevel) into sampled snapshots & Peer Host streams.
void ostat_mobile_set_native_battery(double pct, bool charging, bool present);

/// Free a string previously returned by `ostat_mobile_*`.
void ostat_mobile_free_string(char *ptr);

#ifdef __cplusplus
}
#endif

#endif // OSTAT_MOBILE_H
