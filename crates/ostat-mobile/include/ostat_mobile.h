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

/// Free a string previously returned by `ostat_mobile_*`.
void ostat_mobile_free_string(char *ptr);

#ifdef __cplusplus
}
#endif

#endif // OSTAT_MOBILE_H
