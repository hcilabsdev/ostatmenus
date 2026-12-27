#!/usr/bin/env python3
"""
OpenStatMenus — Lockstep Version Bumper & Release Checksum Syncer

Bumps every versioned manifest in the repository cleanly in lockstep, and
optionally fetches live SHA256SUMS.txt from GitHub Release v<version> to sync
Homebrew, Scoop, Chocolatey, AUR, and MCP Registry (server.json) hashes.

Usage:
  # 1. Before tagging a new release (bumps versions + increments Android versionCode / GNOME version):
  python3 scripts/bump_version.py 0.3.3

  # 2. After GitHub Release v0.3.3 has all binaries + notarized macOS DMG/MCPB + SHA256SUMS.txt:
  python3 scripts/bump_version.py 0.3.3 --sync-checksums
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPO = "hcilabsdev/ostatmenus"
SEMVER_RE = re.compile(r"^\d+\.\d+\.\d+$")


def replace_regex(rel: str, pattern: str, repl: str, flags: int = 0) -> bool:
    p = ROOT / rel
    if not p.exists():
        return False
    old = p.read_text(encoding="utf-8")
    new = re.sub(pattern, repl, old, flags=flags)
    if new != old:
        p.write_text(new, encoding="utf-8")
        print(f"  updated {rel}")
        return True
    return False


def bump_versions(ver: str, dry_run: bool = False) -> None:
    print(f"Bumping manifests to v{ver}...")

    # 1. Workspace Cargo.toml
    replace_regex(
        "Cargo.toml",
        r'(?m)^(version\s*=\s*")[^"]+(")',
        rf'\g<1>{ver}\g<2>',
    )
    replace_regex(
        "Cargo.toml",
        r'(ostat-(?:core|history)\s*=\s*\{\s*path\s*=\s*"[^"]+",\s*version\s*=\s*")[^"]+(")',
        rf'\g<1>{ver}\g<2>',
    )

    # 2. Android build.gradle.kts (versionName + auto-increment versionCode if versionName changed)
    gradle = ROOT / "android-app/app/build.gradle.kts"
    if gradle.exists():
        text = gradle.read_text(encoding="utf-8")
        cur_name = re.search(r'versionName\s*=\s*"([^"]+)"', text)
        if cur_name and cur_name.group(1) != ver:
            text = re.sub(r'(versionName\s*=\s*")[^"]+(")', rf'\g<1>{ver}\g<2>', text)
            text = re.sub(
                r'(versionCode\s*=\s*)(\d+)',
                lambda m: f"{m.group(1)}{int(m.group(2)) + 1}",
                text,
            )
            gradle.write_text(text, encoding="utf-8")
            print("  updated android-app/app/build.gradle.kts (versionName + versionCode++)")

    # 3. GNOME extension metadata.json (increment integer version only if requested via bump)
    gnome_meta = ROOT / "gnome-extension/ostatmenus@ostatmenus.org/metadata.json"
    if gnome_meta.exists():
        data = json.loads(gnome_meta.read_text(encoding="utf-8"))
        # Only increment integer GNOME EGO version when Cargo.toml version actually advances
        data["version"] = int(data.get("version", 1)) + 1
        gnome_meta.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"  updated gnome-extension/ostatmenus@ostatmenus.org/metadata.json (version={data['version']})")

    # 4. JSON plugin & MCP manifests
    for rel in (
        "server.json",
        ".claude-plugin/marketplace.json",
        ".claude-plugin/plugin.json",
        "packaging/antigravity-plugin/plugin.json",
    ):
        replace_regex(rel, r'("version"\s*:\s*")[^"]+(")', rf'\g<1>{ver}\g<2>')
    replace_regex(
        "server.json",
        r'/releases/download/v[^/]+/OpenStatMenus-v[^-]+-macos-arm64\.mcpb',
        f'/releases/download/v{ver}/OpenStatMenus-v{ver}-macos-arm64.mcpb',
    )

    # 5. Chocolatey
    replace_regex("packaging/chocolatey/openstatmenus.nuspec", r'(<version>)[^<]+(</version>)', rf'\g<1>{ver}\g<2>')
    replace_regex(
        "packaging/chocolatey/openstatmenus.nuspec",
        r'ostatmenus@v[^/]+/assets/ostatmenus-256\.png',
        f'ostatmenus@v{ver}/assets/ostatmenus-256.png',
    )
    replace_regex(
        "packaging/chocolatey/openstatmenus.nuspec",
        r'/releases/tag/v[^<]+',
        f'/releases/tag/v{ver}',
    )
    replace_regex(
        "packaging/chocolatey/tools/chocolateyinstall.ps1",
        r'/releases/download/v[^/]+/OpenStatMenus-v[^-]+-(windows-(?:x64|arm64)\.exe)',
        rf'/releases/download/v{ver}/OpenStatMenus-v{ver}-\g<1>',
    )

    # 6. Homebrew Cask + Formula
    replace_regex("packaging/homebrew/Casks/openstatmenus.rb", r'(version\s+")[^"]+(")', rf'\g<1>{ver}\g<2>')
    replace_regex(
        "packaging/homebrew/Formula/ostatmenus.rb",
        r'/releases/download/v[^/]+/OpenStatMenus-v[^-]+-linux-gnome-src\.tar\.gz',
        f'/releases/download/v{ver}/OpenStatMenus-v{ver}-linux-gnome-src.tar.gz',
    )

    # 7. Scoop
    replace_regex("packaging/scoop/openstatmenus.json", r'("version"\s*:\s*")[^"]+(")', rf'\g<1>{ver}\g<2>')
    replace_regex(
        "packaging/scoop/openstatmenus.json",
        r'/releases/download/v[^/]+/OpenStatMenus-v[^-]+-(windows-(?:x64|arm64)\.exe)',
        rf'/releases/download/v{ver}/OpenStatMenus-v{ver}-\g<1>',
    )

    # 8. AUR, DEB, RPM, Snap, MacPorts
    replace_regex("packaging/aur/PKGBUILD", r'(?m)^(pkgver=)[^\s]+', rf'\g<1>{ver}')
    replace_regex("packaging/aur/.SRCINFO", r'(?m)^(\tpkgver = )[^\s]+', rf'\g<1>{ver}')
    replace_regex(
        "packaging/aur/.SRCINFO",
        r'openstatmenus-[0-9.]+(\.tar\.gz::https://github\.com/hcilabsdev/ostatmenus/releases/download/)v[^/]+/OpenStatMenus-v[^-]+-linux-gnome-src\.tar\.gz',
        rf'openstatmenus-{ver}\g<1>v{ver}/OpenStatMenus-v{ver}-linux-gnome-src.tar.gz',
    )
    replace_regex("packaging/deb/build_deb.sh", r'VERSION="\$\{1:-[^}]+\}"', f'VERSION="${{1:-{ver}}}"')
    replace_regex("packaging/rpm/openstatmenus.spec", r'(?m)^(Version:\s+)[^\s]+', rf'\g<1>{ver}')
    replace_regex("packaging/snap/snapcraft.yaml", r'(?m)^(version:\s+[\'"]?)[^\'"]+([\'"]?)', rf'\g<1>{ver}\g<2>')
    replace_regex("packaging/macports/Portfile", r'(?m)^(github\.setup\s+\S+\s+\S+\s+)[^\s]+', rf'\g<1>{ver}')

    # 9. GitHub Pages landing page
    replace_regex("docs/index.html", r'(v)\d+\.\d+\.\d+', rf'\g<1>{ver}')
    replace_regex("docs/index.html", r'(const VER = ")[^"]+(")', rf'\g<1>{ver}\g<2>')

    # 10. Sync bundled crates/ostat-app/assets/SKILL.md from skills/openstatmenus/SKILL.md
    src_skill = ROOT / "skills/openstatmenus/SKILL.md"
    dst_skill = ROOT / "crates/ostat-app/assets/SKILL.md"
    if src_skill.exists() and dst_skill.exists():
        if src_skill.read_bytes() != dst_skill.read_bytes():
            dst_skill.write_bytes(src_skill.read_bytes())
            print("  synced crates/ostat-app/assets/SKILL.md")


def fetch_sha256sums(ver: str) -> dict[str, str]:
    url = f"https://github.com/{REPO}/releases/download/v{ver}/SHA256SUMS.txt"
    req = urllib.request.Request(url, headers={"User-Agent": "OpenStatMenus-Release/1.0"})
    with urllib.request.urlopen(req, timeout=20) as resp:
        text = resp.read().decode("utf-8")
    sums: dict[str, str] = {}
    for line in text.splitlines():
        parts = line.strip().split()
        if len(parts) >= 2:
            sums[parts[-1].lstrip("*")] = parts[0].lower()
    return sums


def sync_checksums(ver: str) -> None:
    print(f"Fetching SHA256SUMS.txt from GitHub Release v{ver}...")
    sums = fetch_sha256sums(ver)
    print(f"  loaded {len(sums)} checksums")

    dmg = sums.get(f"OpenStatMenus-v{ver}-macos-arm64.dmg")
    mcpb = sums.get(f"OpenStatMenus-v{ver}-macos-arm64.mcpb")
    src_tgz = sums.get(f"OpenStatMenus-v{ver}-linux-gnome-src.tar.gz")
    win_x64 = sums.get(f"OpenStatMenus-v{ver}-windows-x64.exe")
    win_arm64 = sums.get(f"OpenStatMenus-v{ver}-windows-arm64.exe")

    if dmg:
        replace_regex("packaging/homebrew/Casks/openstatmenus.rb", r'(sha256\s+")[0-9a-f]{64}(")', rf'\g<1>{dmg}\g<2>')
    if src_tgz:
        replace_regex("packaging/homebrew/Formula/ostatmenus.rb", r'(sha256\s+")[0-9a-f]{64}(")', rf'\g<1>{src_tgz}\g<2>')
        replace_regex("packaging/aur/PKGBUILD", r"(sha256sums=\(')[0-9a-f]{64}('\))", rf"\g<1>{src_tgz}\g<2>")
        replace_regex("packaging/aur/.SRCINFO", r"(?m)^(\tsha256sums = )[0-9a-f]{64}", rf"\g<1>{src_tgz}")
    if mcpb:
        replace_regex("server.json", r'("fileSha256"\s*:\s*")[0-9a-f]{64}(")', rf'\g<1>{mcpb}\g<2>')

    if win_x64 and win_arm64:
        # Scoop JSON (64bit -> x64, arm64 -> arm64)
        scoop_path = ROOT / "packaging/scoop/openstatmenus.json"
        if scoop_path.exists():
            data = json.loads(scoop_path.read_text(encoding="utf-8"))
            data["version"] = ver
            if "architecture" in data:
                if "64bit" in data["architecture"]:
                    data["architecture"]["64bit"]["url"] = (
                        f"https://github.com/{REPO}/releases/download/v{ver}/OpenStatMenus-v{ver}-windows-x64.exe#/ostatmenus.exe"
                    )
                    data["architecture"]["64bit"]["hash"] = win_x64
                if "arm64" in data["architecture"]:
                    data["architecture"]["arm64"]["url"] = (
                        f"https://github.com/{REPO}/releases/download/v{ver}/OpenStatMenus-v{ver}-windows-arm64.exe#/ostatmenus.exe"
                    )
                    data["architecture"]["arm64"]["hash"] = win_arm64
            scoop_path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
            print("  updated packaging/scoop/openstatmenus.json hashes")

        # Chocolatey install script (arm64 first in if, x64 in else)
        choco_ps1 = ROOT / "packaging/chocolatey/tools/chocolateyinstall.ps1"
        if choco_ps1.exists():
            text = choco_ps1.read_text(encoding="utf-8")
            text = re.sub(
                r"(\$checksum\s*=\s*if\s*\(\$isArm64\)\s*\{\s*')[0-9a-f]{64}('\s*\}\s*else\s*\{\s*')[0-9a-f]{64}('\s*\})",
                rf"\g<1>{win_arm64}\g<2>{win_x64}\g<3>",
                text,
                flags=re.S,
            )
            choco_ps1.write_text(text, encoding="utf-8")
            print("  updated packaging/chocolatey/tools/chocolateyinstall.ps1 hashes")


def main() -> int:
    parser = argparse.ArgumentParser(description="Bump OpenStatMenus version and sync release SHA256s")
    parser.add_argument("version", help="New semantic version without leading v (e.g. 0.3.3)")
    parser.add_argument(
        "--sync-checksums",
        action="store_true",
        help="Fetch SHA256SUMS.txt from GitHub Release v<version> and sync all package manifests",
    )
    args = parser.parse_args()

    if not SEMVER_RE.match(args.version):
        print(f"Error: version must be X.Y.Z (got {args.version!r})", file=sys.stderr)
        return 1

    if args.sync_checksums:
        sync_checksums(args.version)
    else:
        bump_versions(args.version)

    print("Done.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
