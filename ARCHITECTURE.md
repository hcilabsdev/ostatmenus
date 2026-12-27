# OStatMenus — Multi-OS Architecture

OpenStatMenus is a clean-room, **100% pure-Rust**, multi-operating system Liquid Glass system monitor supporting **macOS**, **Linux (GNOME Shell 45–48)**, **Windows 11**, **Apple mobile/spatial/wearable**, and **Android/Wear OS**.

---

## 1. Crate & Component Architecture

```text
crates/ostat-core/
  ├── src/cpu.rs, gpu.rs, memory.rs, disks.rs, network.rs,
  │       sensors.rs, battery.rs, bluetooth.rs, processes.rs  # Cross-OS types + macOS collectors
  ├── src/sys/                                                # macOS Mach, IOKit, SMC, IOHID, IOReport, CoreFoundation FFI
  ├── src/linux.rs                                            # Linux /proc, /sys, hwmon, drm, statvfs, getifaddrs collectors
  ├── src/windows.rs                                          # Windows NTAPI, Win32, IP Helper, Toolhelp32, IOCTL collectors
  ├── src/weather.rs                                          # Open-Meteo + IP geolocation background service
  ├── src/astronomy.rs                                        # Pure-Rust NOAA solar & lunar ephemeris math
  └── src/alerts.rs                                           # Hysteresis threshold alert engine + native OS notifications

crates/ostat-history/
  ├── src/sqlite_ffi.rs                                       # Zero-crate SQLite C FFI (libsqlite3 / Windows winsqlite3.dll)
  └── src/lib.rs                                              # 30-day multi-table WAL time-series store & rollup queries

crates/ostat-app/
  ├── src/tokens.rs                                           # 40+ composable menubar/taskbar tokens & catalog
  ├── src/panels.rs                                           # All 10 Liquid Glass panels + Combined + 8 expanded hover flyouts
  ├── src/settings_ui.rs                                      # Synced 3-pane Settings Studio + live bar composer + '+' picker
  ├── src/theme.rs & config.rs                                # 5 Liquid Glass themes + JSON config persistence
  ├── src/cg.rs & menubar.rs                                  # macOS CoreGraphics/CoreText + AppKit NSGlassEffectView host
  ├── src/win_canvas.rs & win_ui.rs                           # Windows 11 GDI+ Canvas + Win32 DWM Acrylic/Layered host
  └── src/daemon.rs & cli.rs                                  # Cross-platform NDJSON daemon (GNOME backend) + CLI

gnome-extension/ostatmenus@ostatmenus.org/
  ├── extension.js                                            # GNOME Shell 45–48 panel indicators, popovers, hover flyouts, detached widgets
  ├── drawing.js                                              # Cairo top-bar & chart rendering matching macOS/Windows Liquid Glass
  ├── prefs.js                                                # GTK4 / Libadwaita Settings Studio
  └── stylesheet.css & metadata.json                          # Liquid Glass CSS styling & GNOME Shell 45–48 manifest
```

---

## 2. Native Telemetry Mapping by OS

| Domain | macOS | Linux | Windows 11 |
| :--- | :--- | :--- | :--- |
| **CPU & Cores** | `host_processor_info`, `sysctlbyname` (P/E core split), `getloadavg` | `/proc/stat`, `/proc/cpuinfo`, `/proc/loadavg`, `/proc/uptime` | `NtQuerySystemInformation(8)`, `GetSystemInfo`, `GetTickCount64`, Registry |
| **Memory** | `host_statistics64`, `vm.swapusage`, `kern.memorystatus_vm_pressure_level` | `/proc/meminfo`, `/proc/vmstat` | `GlobalMemoryStatusEx`, `GetPerformanceInfo` |
| **GPU** | IOKit `IOAccelerator` / `AGXAccelerator` | `/sys/class/drm/card*/device/gpu_busy_percent` & VRAM sysfs | Registry display class adapters + VRAM |
| **Disks & I/O** | `getfsstat`, IOKit `IOBlockStorageDriver`, NVMe/SMART | `/proc/mounts`, `statvfs`, `/proc/diskstats` | `GetLogicalDriveStringsW`, `GetDiskFreeSpaceExW`, `IOCTL_DISK_PERFORMANCE` |
| **Network** | `getifaddrs`, `SystemConfiguration`, ICMP ping, Wi-Fi | `getifaddrs`, `/proc/net/dev`, `/proc/net/route`, `iw` | `GetIfTable2`, `GetAdaptersAddresses`, silent ping & `netsh wlan` |
| **Sensors** | Apple SMC (`#KEY` enumeration), IOHID, IOReport power | `/sys/class/hwmon`, `/sys/class/thermal` | ACPI `ThermalZoneInformation` |
| **Battery** | `IOPowerSources`, `AppleSmartBattery`, Bluetooth HID | `/sys/class/power_supply/*` | `GetSystemPowerStatus` |
| **Processes** | `proc_listallpids`, `proc_pidinfo`, `proc_pid_rusage` | `/proc/<pid>/{comm,stat,statm,io}` | `CreateToolhelp32Snapshot`, `GetProcessTimes`, `GetProcessMemoryInfo`, `GetProcessIoCounters` |

---

## 3. Shared Rendering Engine

Both **macOS** (`cg.rs` → CoreGraphics/CoreText) and **Windows 11** (`win_canvas.rs` → GDI+ 32-bit premultiplied BGRA DIBs) expose the exact same `Canvas` vector API (`fill_rounded_gradient_v`, `draw_ring_gauge`, `draw_stacked_histogram`, `draw_centered_mirrored_waveform`, `draw_smooth_area_chart`, `draw_moon_phase`, `draw_weather_icon`, etc.). As a result, `tokens.rs`, `panels.rs`, and `settings_ui.rs` compile natively on both macOS and Windows with zero UI duplication, while the GNOME Shell extension mirrors the identical Liquid Glass design language in native Cairo + St/Clutter + GTK4/Adwaita driven by `ostatmenus daemon`.
