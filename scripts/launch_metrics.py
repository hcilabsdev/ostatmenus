#!/usr/bin/env python3
"""
OpenStatMenus — Zero-Tracking Launch & Adoption Metrics Dashboard

Aggregates 100% privacy-preserving, platform-level adoption counters across:
  - GitHub Releases (direct + Homebrew Cask + Scoop + Winget + Chocolatey binaries)
  - GitHub Traffic (14-day rolling views, clones, referrers) & Tap/Bucket traffic
  - Crates.io (ostat-app, ostat-core, ostat-history)
  - Chocolatey Community Repository
  - GNOME Extensions
  - External PR statuses (Winget, Awesome MCP Servers)
  - Optional Apple App Store Connect review status (reads local ~/.config/ostatmenus/metrics.json
    or ASC_KEY_PATH / ASC_KEY_ID / ASC_ISSUER_ID / ASC_APP_ID env vars; zero secrets in repo)

Usage:
  python3 scripts/launch_metrics.py          # Print dashboard
  python3 scripts/launch_metrics.py --save   # Print dashboard + append snapshot to ~/.config/ostatmenus/launch_metrics_history.jsonl
  python3 scripts/launch_metrics.py --json   # Emit raw JSON
"""

from __future__ import annotations

import argparse
import base64
import concurrent.futures
import datetime as dt
import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any

REPO = "hcilabsdev/ostatmenus"
TAP_REPO = "hcilabsdev/homebrew-ostatmenus"
SCOOP_REPO = "hcilabsdev/scoop-ostatmenus"
WINGET_PR = ("microsoft/winget-pkgs", 518965)
AWESOME_MCP_PR = ("punkpeye/awesome-mcp-servers", 25156)
CRATES = ("ostat-app", "ostat-core", "ostat-history")
GNOME_EXT_ID = 12529
CHOCO_PKG = "openstatmenus"

CONFIG_DIR = Path.home() / ".config" / "ostatmenus"
METRICS_CONFIG = CONFIG_DIR / "metrics.json"
HISTORY_FILE = CONFIG_DIR / "launch_metrics_history.jsonl"

USER_AGENT = "OpenStatMenus-Metrics/1.0 (+https://github.com/hcilabsdev/ostatmenus)"


def http_get(url: str, headers: dict[str, str] | None = None, timeout: int = 12) -> tuple[int, str]:
    req_headers = {"User-Agent": USER_AGENT}
    if headers:
        req_headers.update(headers)
    req = urllib.request.Request(url, headers=req_headers)
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            return resp.status, resp.read().decode("utf-8", errors="replace")
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode("utf-8", errors="replace")
    except Exception as e:
        return 0, str(e)


def run_gh_json(args: list[str]) -> Any:
    try:
        out = subprocess.check_output(
            ["gh", *args],
            stderr=subprocess.DEVNULL,
            timeout=15,
        ).decode("utf-8", errors="replace")
        return json.loads(out)
    except Exception:
        return None


def classify_asset(name: str) -> str:
    low = name.lower()
    if low.endswith(".mcpb"):
        return "mcpb"
    if "macos" in low or low.endswith(".dmg"):
        return "macos"
    if "windows" in low or low.endswith(".exe"):
        return "windows"
    if "linux" in low or "gnome" in low or low.endswith((".deb", ".rpm")):
        return "linux"
    if any(k in low for k in ("ios", "ipados", "visionos", "tvos", "watchos", "android")) or low.endswith(
        (".ipa", ".apk", ".aab")
    ):
        return "mobile"
    if "sha256" in low:
        return "checksums"
    return "other"


def fetch_github() -> dict[str, Any]:
    repo_info = run_gh_json(["api", f"repos/{REPO}"]) or {}
    views = run_gh_json(["api", f"repos/{REPO}/traffic/views"]) or {}
    clones = run_gh_json(["api", f"repos/{REPO}/traffic/clones"]) or {}
    referrers = run_gh_json(["api", f"repos/{REPO}/traffic/popular/referrers"]) or []
    releases = run_gh_json(["api", f"repos/{REPO}/releases?per_page=30"]) or []

    tap_views = run_gh_json(["api", f"repos/{TAP_REPO}/traffic/views"]) or {}
    tap_clones = run_gh_json(["api", f"repos/{TAP_REPO}/traffic/clones"]) or {}
    scoop_views = run_gh_json(["api", f"repos/{SCOOP_REPO}/traffic/views"]) or {}
    scoop_clones = run_gh_json(["api", f"repos/{SCOOP_REPO}/traffic/clones"]) or {}

    total_downloads = 0
    by_platform: dict[str, int] = {"macos": 0, "windows": 0, "linux": 0, "mobile": 0, "mcpb": 0, "other": 0}
    latest_tag = None
    latest_assets: list[dict[str, Any]] = []

    if isinstance(releases, list):
        for idx, rel in enumerate(releases):
            tag = rel.get("tag_name")
            if idx == 0:
                latest_tag = tag
            for asset in rel.get("assets", []):
                name = asset.get("name", "")
                dl = int(asset.get("download_count", 0))
                cat = classify_asset(name)
                if cat != "checksums":
                    total_downloads += dl
                    by_platform[cat] = by_platform.get(cat, 0) + dl
                if idx == 0 and cat != "checksums":
                    latest_assets.append({"name": name, "downloads": dl, "platform": cat})

    open_prs = run_gh_json(["api", f"repos/{REPO}/pulls?state=open&per_page=100"])
    open_pr_count = len(open_prs) if isinstance(open_prs, list) else 0
    open_issues_total = int(repo_info.get("open_issues_count", 0))

    return {
        "stars": int(repo_info.get("stargazers_count", 0)),
        "forks": int(repo_info.get("forks_count", 0)),
        "watchers": int(repo_info.get("subscribers_count", 0)),
        "open_issues": max(0, open_issues_total - open_pr_count),
        "open_prs": open_pr_count,
        "views_14d": int(views.get("count", 0)),
        "views_unique_14d": int(views.get("uniques", 0)),
        "clones_14d": int(clones.get("count", 0)),
        "clones_unique_14d": int(clones.get("uniques", 0)),
        "referrers": [
            {
                "referrer": r.get("referrer", ""),
                "count": int(r.get("count", 0)),
                "uniques": int(r.get("uniques", 0)),
            }
            for r in (referrers if isinstance(referrers, list) else [])[:8]
        ],
        "tap_views_unique_14d": int(tap_views.get("uniques", 0)),
        "tap_clones_unique_14d": int(tap_clones.get("uniques", 0)),
        "scoop_views_unique_14d": int(scoop_views.get("uniques", 0)),
        "scoop_clones_unique_14d": int(scoop_clones.get("uniques", 0)),
        "release_downloads_total": total_downloads,
        "release_downloads_by_platform": by_platform,
        "latest_tag": latest_tag,
        "latest_assets": sorted(latest_assets, key=lambda a: (-a["downloads"], a["name"])),
    }


def fetch_external_pr(repo: str, number: int) -> dict[str, Any]:
    data = run_gh_json(["api", f"repos/{repo}/pulls/{number}"])
    if not isinstance(data, dict):
        return {"repo": repo, "number": number, "state": "unknown"}
    state = "MERGED" if data.get("merged") else str(data.get("state", "unknown")).upper()
    return {
        "repo": repo,
        "number": number,
        "state": state,
        "url": data.get("html_url", f"https://github.com/{repo}/pull/{number}"),
    }


def fetch_crates() -> dict[str, Any]:
    result: dict[str, Any] = {}
    for crate in CRATES:
        status, body = http_get(f"https://crates.io/api/v1/crates/{crate}")
        if status == 200:
            try:
                c = json.loads(body).get("crate", {})
                result[crate] = {
                    "version": c.get("max_version") or c.get("newest_version"),
                    "downloads": int(c.get("downloads", 0)),
                    "recent_downloads": int(c.get("recent_downloads") or 0),
                }
                continue
            except Exception:
                pass
        result[crate] = {"error": f"HTTP {status}"}
    return result


def fetch_gnome() -> dict[str, Any]:
    status, body = http_get(f"https://extensions.gnome.org/extension-info/?pk={GNOME_EXT_ID}")
    if status == 200:
        try:
            data = json.loads(body)
            return {
                "status": "approved",
                "downloads": int(data.get("downloads", 0)),
                "name": data.get("name", ""),
                "url": f"https://extensions.gnome.org/extension/{GNOME_EXT_ID}/openstatmenus-liquid-glass-system-monitor/",
            }
        except Exception:
            pass

    page_status, html = http_get(
        f"https://extensions.gnome.org/extension/{GNOME_EXT_ID}/openstatmenus-liquid-glass-system-monitor/"
    )
    if page_status == 200:
        m = re.search(r"(\d[\d,]*)\s+downloads", html, re.I)
        dls = int(m.group(1).replace(",", "")) if m else 0
        unreviewed = "Unreviewed" in html or "review the extension" in html
        return {
            "status": "in_review" if unreviewed else "live",
            "downloads": dls,
            "url": f"https://extensions.gnome.org/extension/{GNOME_EXT_ID}/openstatmenus-liquid-glass-system-monitor/",
        }
    if page_status == 404:
        return {
            "status": "in_review",
            "downloads": 0,
            "url": f"https://extensions.gnome.org/extension/{GNOME_EXT_ID}/openstatmenus-liquid-glass-system-monitor/",
        }
    return {"status": f"HTTP {page_status or status}", "downloads": 0}


def fetch_chocolatey() -> dict[str, Any]:
    q = urllib.parse.quote(f"Id eq '{CHOCO_PKG}'")
    status, body = http_get(
        f"https://community.chocolatey.org/api/v2/Packages()?$filter={q}&$format=json",
        headers={"Accept": "application/json"},
    )
    if status == 200:
        try:
            entries = json.loads(body).get("d", {}).get("results", [])
            if entries:
                latest = entries[-1]
                return {
                    "status": "approved",
                    "version": latest.get("Version", ""),
                    "downloads": int(latest.get("DownloadCount", 0)),
                    "url": f"https://community.chocolatey.org/packages/{CHOCO_PKG}",
                }
        except Exception:
            pass

    page_status, html = http_get(f"https://community.chocolatey.org/packages/{CHOCO_PKG}")
    if page_status == 200:
        m = re.search(r"Downloads\s*</[^>]+>\s*<[^>]+>\s*([\d,]+)", html, re.I | re.S)
        dls = int(m.group(1).replace(",", "")) if m else 0
        mod = "awaiting moderation" in html.lower() or "moderation" in html.lower()
        return {
            "status": "in_moderation" if mod else "live",
            "downloads": dls,
            "url": f"https://community.chocolatey.org/packages/{CHOCO_PKG}",
        }
    return {"status": "in_moderation" if page_status == 404 else f"HTTP {page_status}", "downloads": 0}


def b64url(data: bytes) -> str:
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode("ascii")


def der_ecdsa_sig_to_raw_r_s(der: bytes) -> bytes:
    if der[0] != 0x30:
        raise ValueError("Unexpected DER sequence header")
    idx = 2 if der[1] < 0x80 else 2 + (der[1] & 0x7F)

    def read_int(pos: int) -> tuple[bytes, int]:
        if der[pos] != 0x02:
            raise ValueError("Expected DER INTEGER")
        length = der[pos + 1]
        val = der[pos + 2 : pos + 2 + length].lstrip(b"\x00")
        return val.rjust(32, b"\x00"), pos + 2 + length

    r, idx = read_int(idx)
    s, _ = read_int(idx)
    return r + s


def load_asc_config() -> dict[str, str]:
    cfg: dict[str, str] = {}
    if METRICS_CONFIG.exists():
        try:
            raw = json.loads(METRICS_CONFIG.read_text(encoding="utf-8"))
            if isinstance(raw, dict):
                for k in ("asc_key_path", "asc_key_id", "asc_issuer_id", "asc_app_id"):
                    if raw.get(k):
                        cfg[k] = str(raw[k])
        except Exception:
            pass
    for env_k, cfg_k in (
        ("ASC_KEY_PATH", "asc_key_path"),
        ("ASC_KEY_ID", "asc_key_id"),
        ("ASC_ISSUER_ID", "asc_issuer_id"),
        ("ASC_APP_ID", "asc_app_id"),
    ):
        if os.environ.get(env_k):
            cfg[cfg_k] = os.environ[env_k]
    return cfg


def fetch_app_store_connect() -> dict[str, Any]:
    cfg = load_asc_config()
    if not all(cfg.get(k) for k in ("asc_key_path", "asc_key_id", "asc_issuer_id", "asc_app_id")):
        return {"configured": False}

    key_path = Path(os.path.expanduser(cfg["asc_key_path"]))
    if not key_path.exists():
        return {"configured": False, "error": f"Key file not found: {key_path}"}

    try:
        now = int(time.time())
        header = {"alg": "ES256", "kid": cfg["asc_key_id"], "typ": "JWT"}
        payload = {"iss": cfg["asc_issuer_id"], "iat": now, "exp": now + 300, "aud": "appstoreconnect-v1"}
        signing_input = (
            f"{b64url(json.dumps(header, separators=(',', ':')).encode())}."
            f"{b64url(json.dumps(payload, separators=(',', ':')).encode())}"
        ).encode()
        der_sig = subprocess.check_output(
            ["openssl", "dgst", "-sha256", "-sign", str(key_path)],
            input=signing_input,
            stderr=subprocess.DEVNULL,
        )
        token = f"{signing_input.decode()}.{b64url(der_ecdsa_sig_to_raw_r_s(der_sig))}"
        status, body = http_get(
            f"https://api.appstoreconnect.apple.com/v1/apps/{cfg['asc_app_id']}/appStoreVersions?limit=10",
            headers={"Authorization": f"Bearer {token}"},
        )
        if status != 200:
            return {"configured": True, "error": f"HTTP {status}"}
        versions = []
        for item in json.loads(body).get("data", []):
            attrs = item.get("attributes", {})
            versions.append(
                {
                    "platform": attrs.get("platform"),
                    "version": attrs.get("versionString"),
                    "state": attrs.get("appStoreState"),
                }
            )
        return {"configured": True, "app_id": cfg["asc_app_id"], "versions": versions}
    except Exception as e:
        return {"configured": True, "error": str(e)}


def load_previous_snapshot() -> dict[str, Any] | None:
    if not HISTORY_FILE.exists():
        return None
    try:
        lines = [ln.strip() for ln in HISTORY_FILE.read_text(encoding="utf-8").splitlines() if ln.strip()]
        return json.loads(lines[-1]) if lines else None
    except Exception:
        return None


def save_snapshot(data: dict[str, Any]) -> None:
    CONFIG_DIR.mkdir(parents=True, exist_ok=True)
    with HISTORY_FILE.open("a", encoding="utf-8") as f:
        f.write(json.dumps(data, separators=(",", ":")) + "\n")


def fmt_delta(current: int, prev: int | None) -> str:
    if prev is None:
        return ""
    diff = current - prev
    if diff == 0:
        return ""
    sign = "+" if diff > 0 else ""
    return f" ({sign}{diff:,})"


def collect_all() -> dict[str, Any]:
    with concurrent.futures.ThreadPoolExecutor(max_workers=7) as ex:
        f_gh = ex.submit(fetch_github)
        f_crates = ex.submit(fetch_crates)
        f_gnome = ex.submit(fetch_gnome)
        f_choco = ex.submit(fetch_chocolatey)
        f_winget = ex.submit(fetch_external_pr, *WINGET_PR)
        f_mcp = ex.submit(fetch_external_pr, *AWESOME_MCP_PR)
        f_asc = ex.submit(fetch_app_store_connect)

        gh = f_gh.result()
        crates = f_crates.result()
        gnome = f_gnome.result()
        choco = f_choco.result()
        winget = f_winget.result()
        mcp_pr = f_mcp.result()
        asc = f_asc.result()

    crates_app_dl = int(crates.get("ostat-app", {}).get("downloads", 0))
    total_tracked_downloads = (
        gh["release_downloads_total"]
        + crates_app_dl
        + int(gnome.get("downloads", 0))
        + int(choco.get("downloads", 0))
    )

    return {
        "timestamp_utc": dt.datetime.now(dt.timezone.utc).isoformat(timespec="seconds"),
        "totals": {
            "downloads_combined": total_tracked_downloads,
            "github_releases": gh["release_downloads_total"],
            "crates_ostat_app": crates_app_dl,
            "gnome_extensions": int(gnome.get("downloads", 0)),
            "chocolatey": int(choco.get("downloads", 0)),
        },
        "github": gh,
        "crates": crates,
        "gnome": gnome,
        "chocolatey": choco,
        "external_prs": {
            "winget": winget,
            "awesome_mcp": mcp_pr,
        },
        "app_store_connect": asc,
    }


def render_dashboard(data: dict[str, Any], prev: dict[str, Any] | None) -> None:
    gh = data["github"]
    p_gh = (prev or {}).get("github", {})
    tot = data["totals"]
    p_tot = (prev or {}).get("totals", {})

    print("=" * 72)
    print(f"  OpenStatMenus — Zero-Tracking Adoption Dashboard  ({data['timestamp_utc']})")
    print("=" * 72)
    if prev:
        print(f"  Delta baseline: {prev.get('timestamp_utc', 'previous snapshot')}")

    print("\n[ Combined Public Downloads (Zero Telemetry) ]")
    print(
        f"  Total Downloads:   {tot['downloads_combined']:,}"
        f"{fmt_delta(tot['downloads_combined'], p_tot.get('downloads_combined'))}"
    )
    plat = gh["release_downloads_by_platform"]
    print(
        f"    GitHub Releases: {tot['github_releases']:,}"
        f"{fmt_delta(tot['github_releases'], p_tot.get('github_releases'))}"
        f"  (macOS {plat['macos']:,} | Win {plat['windows']:,} | Linux {plat['linux']:,} | Mobile {plat['mobile']:,} | MCPB {plat['mcpb']:,})"
    )
    print(
        f"    Crates.io CLI:   {tot['crates_ostat_app']:,}"
        f"{fmt_delta(tot['crates_ostat_app'], p_tot.get('crates_ostat_app'))}"
        f"  (ostat-app)"
    )
    print(
        f"    GNOME Ext:       {tot['gnome_extensions']:,}"
        f"{fmt_delta(tot['gnome_extensions'], p_tot.get('gnome_extensions'))}"
        f"  ({data['gnome'].get('status')})"
    )
    print(
        f"    Chocolatey:      {tot['chocolatey']:,}"
        f"{fmt_delta(tot['chocolatey'], p_tot.get('chocolatey'))}"
        f"  ({data['chocolatey'].get('status')})"
    )

    print(f"\n[ GitHub ({REPO}) ]")
    print(
        f"  Stars: {gh['stars']:,}{fmt_delta(gh['stars'], p_gh.get('stars'))}   "
        f"Forks: {gh['forks']:,}{fmt_delta(gh['forks'], p_gh.get('forks'))}   "
        f"Open Issues: {gh['open_issues']:,}   Open PRs: {gh['open_prs']:,}"
    )
    print(
        f"  Traffic (14d): {gh['views_14d']:,} views ({gh['views_unique_14d']:,} unique) | "
        f"{gh['clones_14d']:,} clones ({gh['clones_unique_14d']:,} unique)"
    )
    print(
        f"  Tap / Bucket (14d unique): "
        f"Homebrew {gh['tap_views_unique_14d']:,} views / {gh['tap_clones_unique_14d']:,} clones | "
        f"Scoop {gh['scoop_views_unique_14d']:,} views / {gh['scoop_clones_unique_14d']:,} clones"
    )
    if gh["referrers"]:
        refs = ", ".join(f"{r['referrer']} ({r['uniques']})" for r in gh["referrers"][:5])
        print(f"  Top Referrers (14d unique): {refs}")

    if gh["latest_assets"]:
        print(f"\n[ Latest Release Assets ({gh['latest_tag']}) ]")
        for a in gh["latest_assets"]:
            print(f"  {a['downloads']:>6,}  {a['name']}")

    print("\n[ Crates.io ]")
    for name, info in data["crates"].items():
        if "error" in info:
            print(f"  {name:<15} {info['error']}")
        else:
            print(
                f"  {name:<15} v{info['version']}  "
                f"total={info['downloads']:,}  recent_90d={info['recent_downloads']:,}"
            )

    print("\n[ Stores & External Review Queues ]")
    w = data["external_prs"]["winget"]
    m = data["external_prs"]["awesome_mcp"]
    print(f"  Winget PR:        {w['state']}  ({w.get('url', '')})")
    print(f"  Awesome MCP PR:   {m['state']}  ({m.get('url', '')})")
    print(f"  GNOME Extensions: {data['gnome'].get('status')}  (downloads={data['gnome'].get('downloads', 0):,})")
    print(f"  Chocolatey:       {data['chocolatey'].get('status')}  (downloads={data['chocolatey'].get('downloads', 0):,})")

    asc = data["app_store_connect"]
    if asc.get("configured") and "versions" in asc:
        for v in asc["versions"]:
            print(f"  App Store ({v['platform']:<9}): {v['state']}  (v{v['version']})")
        print("  App Store Units:  Check https://appstoreconnect.apple.com/analytics (zero-SDK)")
    elif asc.get("configured"):
        print(f"  App Store Connect: error ({asc.get('error')})")
    else:
        print(f"  App Store Connect: not configured (set {METRICS_CONFIG} or ASC_* env vars)")

    print("  Google Play:      Check https://play.google.com/console (zero-SDK)")
    print("=" * 72)


def main() -> int:
    parser = argparse.ArgumentParser(description="OpenStatMenus zero-tracking launch metrics dashboard")
    parser.add_argument("--save", action="store_true", help=f"Append snapshot to {HISTORY_FILE}")
    parser.add_argument("--json", action="store_true", help="Print JSON instead of table")
    args = parser.parse_args()

    prev = load_previous_snapshot()
    data = collect_all()

    if args.save:
        save_snapshot(data)

    if args.json:
        print(json.dumps(data, indent=2))
    else:
        render_dashboard(data, prev)
        if args.save:
            print(f"Saved snapshot -> {HISTORY_FILE}")

    return 0


if __name__ == "__main__":
    sys.exit(main())
