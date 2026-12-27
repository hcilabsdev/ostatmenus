# OpenStatMenus — Multi-Ecosystem Distribution & Marketplace Submission Guide

Every packaging manifest below is pre-populated for **v0.3.1** with verified `SHA256` checksums, zero third-party brand references, and zero personal data.

---

## 1. App Stores (Mobile, Spatial, TV, Watch, Desktop)

| Store | Manifest / Artifact | How to Submit |
|---|---|---|
| **Apple App Store & TestFlight** (iOS, iPadOS, visionOS, tvOS, watchOS, macOS) | `apple-app/OStatMenus.xcodeproj` (`--store` XCFramework + 12 `CFBundleLocalizations`) | 1. Register `org.ostatmenus` (+ extensions) at `developer.apple.com`<br>2. Create `OpenStatMenus` in App Store Connect (locks name globally)<br>3. Open Xcode → **Product → Archive → Distribute App → App Store Connect**<br>4. Privacy URL: `https://github.com/hcilabsdev/ostatmenus/blob/main/PRIVACY.md` |
| **Google Play Store** (Android Phone, Tablet, Wear OS) | Signed Store `.aab` (`./gradlew bundleStoreRelease`) + `assets/store/play_feature_graphic_1024x500.png` + 12 `values-*/strings.xml` | 1. Create `OpenStatMenus` in Google Play Console<br>2. Upload `.aab` to **Internal Testing** (locks `org.ostatmenus.store`)<br>3. Set Privacy URL + Data Safety (*No data collected*) → promote to Closed/Production |
| **Microsoft Store (MSIX)** | `packaging/msix/AppxManifest.xml` | Package with `MakeAppx.exe pack /d <stage> /p OpenStatMenus.msix` and submit via Microsoft Partner Center |

---

## 2. Desktop OS Package Managers

### macOS
- **Homebrew Cask (GUI + CLI):** `packaging/homebrew/Casks/openstatmenus.rb`
  - Direct install today: `brew install --cask https://raw.githubusercontent.com/hcilabsdev/ostatmenus/main/packaging/homebrew/Casks/openstatmenus.rb`
  - Submit to `homebrew-cask`: Fork `Homebrew/homebrew-cask`, copy `openstatmenus.rb` into `Casks/o/openstatmenus.rb`, run `brew audit --new --cask openstatmenus`, open PR.
  - Or publish your own tap repo `hcilabsdev/homebrew-tap` containing `Casks/openstatmenus.rb` and `Formula/ostatmenus.rb` so users run `brew install --cask hcilabsdev/tap/openstatmenus`.
- **Homebrew Formula (CLI / TUI / MCP, macOS & Linuxbrew):** `packaging/homebrew/Formula/ostatmenus.rb`
- **MacPorts:** `packaging/macports/Portfile` — submit PR to `macports/macports-ports` under `sysutils/openstatmenus/Portfile`.

### Windows
- **Winget (Microsoft Windows Package Manager):** `packaging/winget/manifests/o/OpenStatMenus/OpenStatMenus/0.3.1/`
  - Submit PR to `microsoft/winget-pkgs` (or run `wingetcreate submit packaging/winget/manifests/o/OpenStatMenus/OpenStatMenus/0.3.1`).
- **Chocolatey:** `packaging/chocolatey/`
  - Run `choco pack openstatmenus.nuspec` then `choco push openstatmenus.0.3.1.nupkg --source https://push.chocolatey.org/ --api-key <KEY>`.
- **Scoop:** `packaging/scoop/openstatmenus.json`
  - Submit PR to `ScoopInstaller/Extras` (`bucket/openstatmenus.json`) or host in your own Scoop bucket.

### Linux & Cross-Platform Unix
- **Debian / Ubuntu APT (`.deb`):** `packaging/deb/build_deb.sh 0.3.1 amd64 target/release/ostatmenus`
  - Attach `.deb` to GitHub Releases or publish via GitHub Pages APT repo / Launchpad PPA.
- **Fedora / RHEL / openSUSE RPM (`.rpm`):** `rpmbuild -ba packaging/rpm/openstatmenus.spec` (ready for Fedora COPR / OBS).
- **Arch Linux AUR:** `packaging/aur/PKGBUILD` — generate `.SRCINFO` with `makepkg --printsrcinfo > .SRCINFO` and push to `ssh://aur@aur.archlinux.org/openstatmenus.git`.
- **Nix / NixOS Flake:** `flake.nix` (already live at repo root: `nix run github:hcilabsdev/ostatmenus`).
- **Flathub (Flatpak):** `packaging/flatpak/org.ostatmenus.OpenStatMenus.yml` + `org.ostatmenus.OpenStatMenus.metainfo.xml` — submit PR to `flathub/flathub`.
- **Snap Store (Snapcraft):** `packaging/snap/snapcraft.yaml` — run `snapcraft && snapcraft upload --release=stable openstatmenus_0.3.1_*.snap`.
- **GNOME Extensions (`extensions.gnome.org`):** Run `./scripts/pack_gnome_ego.sh` and upload `dist/ostatmenus@ostatmenus.org.shell-extension.zip` at `https://extensions.gnome.org/upload/`.
- **Crates.io (`cargo install`):** `cargo publish -p ostat-core && cargo publish -p ostat-history && cargo publish -p ostat-app`.

---

## 3. AI Agent Marketplaces & MCP Registries

| Ecosystem | Manifest / Bundle | Submission / Install Command |
|---|---|---|
| **Official MCP Registry** (`registry.modelcontextprotocol.io`) | `server.json` | Run `mcp-publisher login github && mcp-publisher publish` from repo root |
| **Claude Code Plugin Marketplace** | `.claude-plugin/plugin.json`, `.claude-plugin/marketplace.json`, `.mcp.json`, `skills/openstatmenus/SKILL.md` | Live immediately via `/plugin marketplace add hcilabsdev/ostatmenus` → `/plugin install openstatmenus`; also submit PR to Anthropic's official plugins directory |
| **Antigravity Marketplace** | `packaging/antigravity-plugin/` (`plugin.json`, `mcp_config.json`, `skills/openstatmenus/SKILL.md`, `assets/logo.png`) | Local install: copy to `~/.gemini/config/plugins/openstatmenus/`; submit bundle directory to the Antigravity Agent Marketplace |
| **Cursor** | `packaging/cursor/mcp.json`, `packaging/cursor/openstatmenus.mdc`, `skills/openstatmenus/SKILL.md` | Drop `mcp.json` into `~/.cursor/mcp.json` & `openstatmenus.mdc` into `.cursor/rules/` (or `ostatmenus skills install --target cursor`); submit to Cursor MCP Directory (`cursor.directory`) |
| **OpenAI Codex CLI** | `packaging/codex/config.toml` + `skills/openstatmenus/SKILL.md` | Append `packaging/codex/config.toml` to `~/.codex/config.toml` and run `ostatmenus skills install --target codex` |
| **Smithery (`smithery.ai`)** | `smithery.yaml` | Connect `hcilabsdev/ostatmenus` at `https://smithery.ai/new` |
| **Glama (`glama.ai/mcp`)** | `packaging/mcp-registries/glama.json` | Submit `https://github.com/hcilabsdev/ostatmenus` at `https://glama.ai/mcp/servers` |
| **Universal Agent Skills (`~/.agents/skills`)** | `skills/openstatmenus/SKILL.md` | Built into binary: `ostatmenus skills install --target all` |
