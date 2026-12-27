---
name: release-openstatmenus
description: End-to-end release runbook for OpenStatMenus across GitHub Releases, macOS notarization, Homebrew, Scoop, Crates.io, Chocolatey, Winget, Official MCP Registry, Apple App Store (iOS/iPadOS/watchOS/visionOS/tvOS), Google Play Store, GNOME Extensions, and 3-OS install smoke tests. Use whenever asked to cut, bump, sign, notarize, publish, or verify a new OpenStatMenus release.
---

# Release OpenStatMenus — Zero-Toil Runbook

Follow these exact steps whenever releasing version `X.Y.Z` (e.g., `0.3.3` or `0.4.0`).

## Standing Safety Rules (Check Before Every Release)
1. **Zero competitor brand mentions:** Enforce Gate 2 (`scripts/system_regression_test.py`) before tagging.
2. **Never commit secrets or local team IDs:** Never stage `apple-app/OStatMenus.xcodeproj/project.pbxproj`, `android-app/keystore.properties`, `*.jks`, `*.p8`, `*.key`, `*.cer`, or `dist/`.
3. **Skip Mac App Store:** macOS is distributed exclusively as the full, unsandboxed, Developer ID–signed and Apple-notarized release (keep "iPhone & iPad Apps on Apple Silicon Macs" unchecked on App Store Connect).
4. **Public contact email:** Always `admin@hcilabs.com` (never personal emails).

---

## Step 1 — Bump Versions & Verify Locally
```zsh
python3 scripts/bump_version.py X.Y.Z
cargo test --workspace
python3 scripts/system_regression_test.py
```
- Update `CHANGELOG.md` / release highlights if needed.
- Commit all bumped files (excluding `apple-app/OStatMenus.xcodeproj/project.pbxproj`) and push `main`.

## Step 2 — Tag & Build Cross-Platform Release Artifacts
```zsh
git tag -a vX.Y.Z -m "OpenStatMenus vX.Y.Z"
git push origin vX.Y.Z
```
Wait for `.github/workflows/release.yml` to finish uploading Windows x64/ARM64 `.exe`, Linux tarballs, and `SHA256SUMS.txt` to GitHub Release `vX.Y.Z`.

## Step 3 — Sign, Notarize & Staple macOS DMG + ZIP + MCPB
Run locally on Apple Silicon (uses Developer ID cert in Keychain + `notarytool` profile):
```zsh
./scripts/notarize_macos.sh X.Y.Z
```
Verify Gatekeeper accepts the stapled app:
```zsh
spctl -a -vvv -t exec dist/OStatMenus.app
```
Upload the notarized `.dmg`, `.zip`, `.mcpb`, and refreshed `SHA256SUMS.txt` to GitHub Release `vX.Y.Z`:
```zsh
gh release upload vX.Y.Z \
  dist/OpenStatMenus-vX.Y.Z-macos-arm64.dmg \
  dist/OpenStatMenus-vX.Y.Z-macos-arm64.zip \
  dist/OpenStatMenus-vX.Y.Z-macos-arm64.mcpb \
  dist/SHA256SUMS.txt --clobber
```

## Step 4 — Auto-Publish All Desktop, CLI & MCP Registries (1 Command)
Triggers `.github/workflows/publish-registries.yml`, which automatically:
1. Syncs exact `SHA256SUMS.txt` hashes into `packaging/` + `server.json`
2. Pushes **Homebrew Tap** (`hcilabsdev/homebrew-ostatmenus`) Cask & Formula
3. Pushes **Scoop Bucket** (`hcilabsdev/scoop-ostatmenus`)
4. Publishes **Crates.io** (`ostat-core` -> `ostat-history` -> `ostat-app`)
5. Packs & pushes **Chocolatey** (`openstatmenus`)
6. Opens the **Windows Winget** PR (`microsoft/winget-pkgs`)
7. Publishes **Official MCP Registry** (`io.github.hcilabsdev/openstatmenus@X.Y.Z`) via GitHub OIDC
8. Dispatches `.github/workflows/install-smoke-test.yml` across `macos-latest`, `windows-latest`, and `ubuntu-latest`

```zsh
gh workflow run publish-registries.yml --ref main -f version=X.Y.Z
```

### One-Time GitHub Repo Secrets Required for Full Zero-Click Automation
Set these once under `https://github.com/hcilabsdev/ostatmenus/settings/secrets/actions`:
- `REPO_SYNC_TOKEN` — Fine-grained PAT with `Contents: Read & Write` on `hcilabsdev/homebrew-ostatmenus` and `hcilabsdev/scoop-ostatmenus`
- `CRATES_IO_TOKEN` — Crates.io publish token (`publish-update`)
- `CHOCOLATEY_API_KEY` — Chocolatey API key from `https://community.chocolatey.org/account`
- `WINGET_GITHUB_TOKEN` — Classic PAT (`public_repo`) for `vedantmgoyal9/winget-releaser@v2`

*(Channels without a secret set are gracefully skipped with a notice so partial setups never break the pipeline.)*

## Step 5 — Mobile Stores & GNOME Extensions

### Apple App Store (iOS/iPadOS/watchOS + visionOS + tvOS)
> **CRITICAL macOS Gotcha:** Always prepend `PATH="/usr/bin:/bin:/usr/sbin:/sbin:$PATH"` before `xcodebuild -exportArchive` so Homebrew's `rsync` does not shadow Apple's `/usr/bin/rsync -E`.

1. Bump `MARKETING_VERSION` and `CURRENT_PROJECT_VERSION` locally in `apple-app/OStatMenus.xcodeproj/project.pbxproj` (keep uncommitted).
2. Rebuild Rust XCFramework if Rust code changed: `./scripts/build_apple_xcframework.sh`.
3. Archive, export, and upload all 3 schemes (`OStatMenus` iOS, `OStatMenusVision` visionOS, `OStatMenusTV` tvOS) with `AuthKey_LM78XKW8R7.p8`.
4. Submit new `appStoreVersions` for `IOS`, `VISION_OS`, and `TV_OS` via App Store Connect REST API (`App ID 6852778541`, using `~/.config/ostatmenus/metrics.json` credentials).

### Google Play Store (`org.ostatmenus.store`)
> **CRITICAL Play Store Rules:** Keep `compileSdk = 36`, `targetSdk = 36`, `useLegacyPackaging = false`, and 16 KB ELF page alignment flags in `scripts/build_android_libs.sh` (`-Wl,-z,max-page-size=16384`). Never add `android.hardware.type.watch required=false`.

```zsh
./scripts/build_android_libs.sh
cd android-app && ./gradlew bundleStoreRelease
```
Upload `android-app/app/build/outputs/bundle/storeRelease/app-store-release.aab` to Play Console Production (App ID `4973201064572069505`).

### GNOME Extensions (`extensions.gnome.org`)
```zsh
./scripts/pack_gnome_ego.sh
```
Upload `dist/ostatmenus@ostatmenus.org.shell-extension.zip` at `https://extensions.gnome.org/upload/`.

### AUR (`openstatmenus`, once registrations reopen)
```zsh
# Push updated packaging/aur/PKGBUILD and packaging/aur/.SRCINFO to ssh://aur@aur.archlinux.org/openstatmenus.git
```

## Step 6 — Record Post-Release Baseline
```zsh
python3 scripts/launch_metrics.py --save
```
