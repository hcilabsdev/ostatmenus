# OpenStatMenus — Standing Project Rules

1. **Zero Third-Party Competitor Brand Mentions (Mandatory):**
   - Never mention third-party commercial monitor/benchmark/utility brands anywhere in UI labels, code, comments, tests, commit messages, or documentation (e.g., never mention `iStat Menus`, `iStat`, `Bjango`, `Geekbench`, `Blackmagic`, `GrandPerspective`, or similar competitor names).
   - Use original, descriptive engineering terminology instead (e.g., **Disk Speed Test**, **Compute Benchmark**, **Storage Treemap**, **Liquid Glass Monitor**, **Network Analyzer**).
   - Enforced automatically by Gate 2 of `scripts/system_regression_test.py`.

2. **Brand & Internal Naming:**
   - User-facing brand labels are always **OpenStatMenus**.
   - Internal binary (`ostatmenus`), config paths (`~/.config/ostatmenus`), package/bundle IDs (`org.ostatmenus` / `org.ostatmenus.mobile`), and filenames remain `ostatmenus` / `OStatMenus`.

3. **Store vs. Power Edition Compliance:**
   - Store Edition builds must remain 100% App Store and Google Play compliant.
   - Power Edition capabilities (elevated privileges, PiP HUD, Shizuku/root inspection) are cleanly isolated behind edition feature gates.
