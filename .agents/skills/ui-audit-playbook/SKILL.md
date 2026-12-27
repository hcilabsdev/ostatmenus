---
name: ui-audit-playbook
description: Mandatory click-every-button visual UI audit playbook for OpenStatMenus across all platforms (tvOS, iOS, iPadOS, visionOS, macOS, Linux/GNOME, Windows, Android). Use whenever auditing UI polish, contrast, focus navigation, typography, or preparing a platform build or App Store / Play Store submission.
---

# OpenStatMenus — Platform-by-Platform UI Audit Playbook

**Gold Standard:** Every platform must match the visual craft, Liquid Glass color harmony, contrast, and zero-clipping polish of the iPhone app — never ship uninspected screens or "it compiles" UI.

## Mandatory Rules for Every Audit Pass
1. **Never rely on code alone:** Build and launch the actual app on simulator, VM, or physical device, capture real screenshots of **every module, sub-tab, and interactive state**, and visually inspect **every single image** with `read_file`.
2. **Test real input per platform:**
   - **Apple TV (`tvOS`):** Verify Siri Remote D-Pad navigation (`Left` → Sidebar, `Up/Down` → modules, `Right` → sub-tabs, `Down` → content controls). Zero `.buttonStyle(.plain)` white-on-white blowouts; every button must use `.ostatButtonStyle()` or `LiquidGlassFocusButtonStyle` + `.focusEffectDisabled()`. Enforce 10-foot typography (≥ 18–24pt body/buttons, ≥ 32pt headers, ≥ 180pt speedometers) and ≥ 76pt horizontal overscan safe margins.
   - **iOS / iPadOS / visionOS:** Verify zero text truncation, no clipped pills, crisp contrast in both Liquid Glass Dark & Light themes, floating status bar / PiP HUD only when actively toggled.
   - **macOS:** Verify menu bar popover, hover-to-expand history flyout, Settings Studio, custom IP/domain Network Query Tools, Disk/Compute Benchmarks, and Storage Treemap.
   - **Linux / GNOME Shell 45–48:** Verify crisp Liquid Glass dark surface hierarchy (matching iPhone/macOS palette — never flat muddy gray), sharp Cairo anti-aliased icons/sparklines, consistent spacing/contrast across all 10 interactive panels and Settings Studio, zero overlapping labels, and clean `stylesheet.css` focus/hover states.
   - **Windows 11:** Verify Direct2D Acrylic floating bar, popover contrast, DPI scaling (100%/150%/200%), and Settings Studio.
   - **Android / Wear OS:** Verify phone, 7" tablet, 10" tablet, and foldable (`1:1`, `4:3`, `10:16`) layouts with zero overlap and clean Material/Liquid Glass contrast.
3. **Privacy & Brand Hygiene Gate:** Every screenshot saved for docs or store listings must pass OCR + visual check (zero real public IPs, personal domains, usernames, or file paths) and Gate 2 (`AGENTS.md` zero competitor brand mentions).

---

## Automated Screen-Sweep Commands

### Apple TV (`tvOS` Simulator)
Uses `#if targetEnvironment(simulator)` env hooks (`SIMCTL_CHILD_OSTAT_AUDIT_MODULE` & `SIMCTL_CHILD_OSTAT_AUDIT_SUBTAB`) so zero test code ships in release builds:
```zsh
for spec in \
  "01_overview:overview:0" \
  "02_cpu_overview:cpu:0" \
  "03_cpu_bench:cpu:3" \
  "04_memory:memory:0" \
  "05_storage_overview:storage:0" \
  "06_storage_speedtest:storage:3" \
  "07_network_traffic:network:0" \
  "08_network_info:network:1" \
  "09_network_lan:network:2" \
  "10_network_tools:network:3" \
  "11_network_speed:network:4" \
  "12_network_ports:network:5" \
  "13_thermal:thermal:0" \
  "14_weather:weather:0" \
  "15_settings:settings:0"
do
  name="${spec%%:*}"; rest="${spec#*:}"; mod="${rest%%:*}"; sub="${rest#*:}"
  xcrun simctl terminate <UDID> org.ostatmenus.mobile 2>/dev/null || true
  SIMCTL_CHILD_OSTAT_AUDIT_MODULE="$mod" SIMCTL_CHILD_OSTAT_AUDIT_SUBTAB="$sub" \
    xcrun simctl launch <UDID> org.ostatmenus.mobile >/dev/null
  sleep 2.2
  xcrun simctl io <UDID> screenshot "/tmp/tvos-audit/${name}.png"
done
```
After capturing, inspect every PNG via `read_file`, log any visual defect (small text, blown-out focus, clipping, low contrast, unreachable control), fix in code, re-capture to prove the fix, and deploy to physical Apple TV (`xcrun devicectl device install app`) for final living-room verification.
