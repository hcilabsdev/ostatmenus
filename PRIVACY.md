# Privacy Policy — OpenStatMenus

**Effective Date:** December 26, 2026  
**Project:** OpenStatMenus (`org.ostatmenus` / `org.ostatmenus.store`)  
**Repository & Support:** https://github.com/hcilabsdev/ostatmenus

## Summary

**OpenStatMenus collects zero personal data, runs zero analytics or crash-tracking SDKs, includes zero advertisements, and requires no user account.**

All system telemetry (CPU, GPU, memory, storage, SMART health, network counters, thermal sensors, battery health, and process lists) is collected locally from your operating system and stays strictly on your device.

## Data Stored Locally

- **Preferences & Layout:** Theme, menu bar layout, and settings are stored locally on your device.
- **Historical Rollups:** Desktop builds optionally persist local telemetry history in an on-device SQLite database under your user configuration directory so you can view 1h / 24h / 7d / 30d graphs. This database is never uploaded anywhere.

## Optional User-Initiated Network Requests

OpenStatMenus makes **no unsolicited background connections** except when you enable or trigger the following features:

1. **Weather (Optional):** Queries public weather APIs (Open-Meteo) using either your configured city or coarse IP geolocation to display local temperature and sky conditions.
2. **On-Demand Network Tools:** When you manually click **External IP**, **GeoIP**, **Ping**, **DNS**, **Traceroute**, **Whois**, **Port Scan**, **LAN / Bonjour / UPnP Scan**, **Internet Speed Test**, or **iPerf3**, OpenStatMenus sends standard network packets directly from your device to the target host, public DNS/Whois servers, or public CDN speed-test endpoints you selected.
3. **Optional Local MCP Server (Desktop CLI):** When you manually run `ostatmenus mcp`, telemetry is served only over local `stdio` or the localhost address you specify to the AI agent client you configure. Running `ostatmenus mcp --redact` scrubs local/public IPs, MAC addresses, SSIDs, hostnames, and home directory usernames before responses leave the process.

## Permissions

- **Local Network (iOS / iPadOS / visionOS / tvOS / macOS):** Used strictly when you run on-demand LAN, Bonjour/mDNS, UPnP/SSDP, or local iPerf3 scans.
- **Network / Wi-Fi State (Android):** Used strictly to display active interface status, Wi-Fi link metadata, and VPN state.
- **No Tracking:** OpenStatMenus does not access Contacts, Photos, Camera, Microphone, HealthKit, Advertising IDs, or cross-app tracking identifiers.

## Children's Privacy

OpenStatMenus does not knowingly collect any personal information from anyone, including children under 13.

## Contact

Questions or privacy reports can be filed publicly at https://github.com/hcilabsdev/ostatmenus/issues.
