#!/usr/bin/env python3
"""Generate pixel-perfect Liquid Glass app icons for all 7 OStatMenus platforms
from assets/icon_master.png:
  - macOS (.icns with authentic Apple squircle + subtle shadow)
  - Windows 11 (multi-size .ico: 16..256 PNG-compressed RGBA)
  - iOS / iPadOS (Assets.xcassets/AppIcon.appiconset)
  - visionOS (Assets.xcassets/VisionAppIcon.solidimagestack 3D spatial layers)
  - Android (Adaptive Icon foreground/background + mdpi..xxxhdpi mipmaps)
  - Linux / GNOME (512x512 & 256x256 PNG + extension icon)
  - README hero badge (assets/logo.png)
"""

import json
import math
import os
import shutil
import struct
import subprocess
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
MASTER_PATH = ROOT / "assets" / "icon_master.png"


def squircle_mask(size: int, radius_ratio: float = 0.2237, supersample: int = 4) -> Image.Image:
    """Create an Apple-style continuous superellipse (n=5) mask at `size`x`size`."""
    s = size * supersample
    mask = Image.new("L", (s, s), 0)
    # Approximate Apple continuous squircle via high-res superellipse equation |x|^n + |y|^n <= 1
    # n = 4.8 closely matches Apple HIG continuous rounded rect corner curvature
    n = 4.8
    half = (s - 1) / 2.0
    # Compute quarter-quadrant and mirror for speed
    q = s // 2
    pixels = bytearray(s * s)
    inv_half = 1.0 / half
    # Precompute y^n table
    y_pow = [abs((y - half) * inv_half) ** n for y in range(s)]
    x_pow = [abs((x - half) * inv_half) ** n for x in range(s)]
    for y in range(s):
        yp = y_pow[y]
        row_off = y * s
        # Binary/analytic boundary for x where x_pow + y_pow <= 1
        rem = 1.0 - yp
        if rem <= 0.0:
            continue
        x_lim = (rem ** (1.0 / n)) * half
        x0 = max(0, int(math.ceil(half - x_lim)))
        x1 = min(s - 1, int(math.floor(half + x_lim)))
        if x1 >= x0:
            pixels[row_off + x0 : row_off + x1 + 1] = b"\xff" * (x1 - x0 + 1)
    mask.frombytes(bytes(pixels))
    return mask.resize((size, size), Image.Resampling.LANCZOS)


def circle_mask(size: int, supersample: int = 4) -> Image.Image:
    s = size * supersample
    m = Image.new("L", (s, s), 0)
    ImageDraw.Draw(m).ellipse([0, 0, s - 1, s - 1], fill=255)
    return m.resize((size, size), Image.Resampling.LANCZOS)


def apply_squircle(img: Image.Image, size: int, rim_highlight: bool = True) -> Image.Image:
    im = img.convert("RGBA").resize((size, size), Image.Resampling.LANCZOS)
    mask = squircle_mask(size)
    out = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    out.paste(im, (0, 0), mask)
    if rim_highlight and size >= 48:
        # Subtle Liquid Glass top-edge specular border inside the squircle
        inner_size = max(1, size - max(2, size // 64) * 2)
        inset = (size - inner_size) // 2
        inner_mask = Image.new("L", (size, size), 0)
        inner_mask.paste(squircle_mask(inner_size), (inset, inset))
        rim_alpha = Image.new("L", (size, size), 0)
        m_bytes = mask.tobytes()
        i_bytes = inner_mask.tobytes()
        rim_bytes = bytearray(size * size)
        for idx in range(size * size):
            diff = m_bytes[idx] - i_bytes[idx]
            if diff > 0:
                y = idx // size
                # Brighter glass rim near top, softer toward bottom
                vert = max(0.25, 1.0 - (y / size) * 0.65)
                rim_bytes[idx] = int(min(255, diff * 0.42 * vert))
        rim_alpha.frombytes(bytes(rim_bytes))
        rim_layer = Image.new("RGBA", (size, size), (220, 238, 255, 255))
        rim_layer.putalpha(rim_alpha)
        out = Image.alpha_composite(out, rim_layer)
    return out


def make_macos_icon_canvas(master: Image.Image, size: int = 1024) -> Image.Image:
    """macOS Big Sur / Sequoia / Tahoe HIG canvas: 824x824 squircle + soft drop shadow in 1024x1024."""
    inner = int(round(size * 0.805))
    icon = apply_squircle(master, inner, rim_highlight=True)
    canvas = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    # Soft ambient drop shadow
    shadow = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    s_mask = squircle_mask(inner)
    s_solid = Image.new("RGBA", (inner, inner), (4, 6, 16, 125))
    ox = (size - inner) // 2
    oy = (size - inner) // 2
    shadow.paste(s_solid, (ox, oy + int(size * 0.016)), s_mask)
    shadow = shadow.filter(ImageFilter.GaussianBlur(radius=size * 0.024))
    canvas = Image.alpha_composite(canvas, shadow)
    canvas.paste(icon, (ox, oy), icon)
    return canvas


def build_ico(master: Image.Image, out_path: Path):
    """Write a multi-resolution PNG-compressed Windows .ico (16, 24, 32, 48, 64, 128, 256)."""
    sizes = [16, 24, 32, 48, 64, 128, 256]
    png_blobs = []
    for sz in sizes:
        im = apply_squircle(master, sz, rim_highlight=(sz >= 48))
        from io import BytesIO
        buf = BytesIO()
        im.save(buf, format="PNG", optimize=True)
        png_blobs.append((sz, buf.getvalue()))

    header = struct.pack("<HHH", 0, 1, len(png_blobs))
    offset = 6 + 16 * len(png_blobs)
    directory = bytearray()
    payload = bytearray()
    for sz, blob in png_blobs:
        w = 0 if sz >= 256 else sz
        h = 0 if sz >= 256 else sz
        directory += struct.pack("<BBBBHHII", w, h, 0, 0, 1, 32, len(blob), offset)
        payload += blob
        offset += len(blob)

    out_path.write_bytes(header + bytes(directory) + bytes(payload))


def build_macos_icns(master: Image.Image, out_icns: Path):
    iconset = ROOT / "target" / "AppIcon.iconset"
    if iconset.exists():
        shutil.rmtree(iconset)
    iconset.mkdir(parents=True, exist_ok=True)
    base_1024 = make_macos_icon_canvas(master, 1024)
    specs = [
        ("icon_16x16.png", 16),
        ("icon_16x16@2x.png", 32),
        ("icon_32x32.png", 32),
        ("icon_32x32@2x.png", 64),
        ("icon_128x128.png", 128),
        ("icon_128x128@2x.png", 256),
        ("icon_256x256.png", 256),
        ("icon_256x256@2x.png", 512),
        ("icon_512x512.png", 512),
        ("icon_512x512@2x.png", 1024),
    ]
    for fname, px in specs:
        im = base_1024.resize((px, px), Image.Resampling.LANCZOS)
        im.save(iconset / fname, format="PNG", optimize=True)
    subprocess.run(["iconutil", "-c", "icns", str(iconset), "-o", str(out_icns)], check=True)


def build_apple_xcassets(master: Image.Image):
    xc = ROOT / "apple-app" / "Assets.xcassets"
    if xc.exists():
        shutil.rmtree(xc)
    xc.mkdir(parents=True, exist_ok=True)
    (xc / "Contents.json").write_text(json.dumps({"info": {"author": "xcode", "version": 1}}, indent=2) + "\n")

    # 1. Universal iOS & iPadOS AppIcon.appiconset (1024x1024 full-bleed)
    ios_set = xc / "AppIcon.appiconset"
    ios_set.mkdir()
    master.convert("RGB").resize((1024, 1024), Image.Resampling.LANCZOS).save(
        ios_set / "AppIcon-1024.png", format="PNG", optimize=True
    )
    (ios_set / "Contents.json").write_text(
        json.dumps(
            {
                "images": [
                    {
                        "filename": "AppIcon-1024.png",
                        "idiom": "universal",
                        "platform": "ios",
                        "size": "1024x1024",
                    }
                ],
                "info": {"author": "xcode", "version": 1},
            },
            indent=2,
        )
        + "\n"
    )

    # 2. visionOS 3D Solid Image Stack (Back = obsidian gradient, Front = luminous glass ring + bars)
    stack = xc / "VisionAppIcon.solidimagestack"
    stack.mkdir()
    (stack / "Contents.json").write_text(
        json.dumps(
            {
                "info": {"author": "xcode", "version": 1},
                "layers": [
                    {"filename": "Front.solidimagestacklayer"},
                    {"filename": "Back.solidimagestacklayer"},
                ],
            },
            indent=2,
        )
        + "\n"
    )

    # Back layer: rich midnight obsidian gradient matching master edge tones (opaque 1024x1024)
    back_layer = stack / "Back.solidimagestacklayer"
    back_imgset = back_layer / "Content.imageset"
    back_imgset.mkdir(parents=True)
    back = Image.new("RGB", (1024, 1024))
    back_px = bytearray(1024 * 1024 * 3)
    for y in range(1024):
        ty = y / 1023.0
        for x in range(1024):
            tx = x / 1023.0
            t = 0.5 * tx + 0.5 * ty
            r = int(10 + t * 14)
            g = int(15 + (1.0 - abs(t - 0.5)) * 7)
            b = int(32 + t * 12)
            idx = (y * 1024 + x) * 3
            back_px[idx] = r
            back_px[idx + 1] = g
            back_px[idx + 2] = b
    back.frombytes(bytes(back_px))
    back.save(back_imgset / "Back.png", format="PNG", optimize=True)
    (back_layer / "Contents.json").write_text(json.dumps({"info": {"author": "xcode", "version": 1}}, indent=2) + "\n")
    (back_imgset / "Contents.json").write_text(
        json.dumps(
            {
                "images": [{"filename": "Back.png", "idiom": "vision", "scale": "2x"}],
                "info": {"author": "xcode", "version": 1},
            },
            indent=2,
        )
        + "\n"
    )

    # Front layer: circular emblem extracted with smooth feathered alpha beyond the outer glass ring
    front_layer = stack / "Front.solidimagestacklayer"
    front_imgset = front_layer / "Content.imageset"
    front_imgset.mkdir(parents=True)
    front = master.convert("RGBA").resize((1024, 1024), Image.Resampling.LANCZOS)
    # Soft radial alpha mask so the circular glass ring floats in 3D above the obsidian backplate
    alpha = Image.new("L", (1024, 1024), 0)
    a_bytes = bytearray(1024 * 1024)
    cx = cy = 511.5
    r_inner = 360.0  # fully opaque across the entire glass ring
    r_outer = 465.0  # smooth optical glow falloff to transparent
    for y in range(1024):
        dy2 = (y - cy) ** 2
        row = y * 1024
        for x in range(1024):
            d = math.sqrt((x - cx) ** 2 + dy2)
            if d <= r_inner:
                a_bytes[row + x] = 255
            elif d < r_outer:
                u = 1.0 - (d - r_inner) / (r_outer - r_inner)
                # Smoothstep falloff
                a_bytes[row + x] = int(255 * (u * u * (3.0 - 2.0 * u)))
    alpha.frombytes(bytes(a_bytes))
    front.putalpha(alpha)
    front.save(front_imgset / "Front.png", format="PNG", optimize=True)
    (front_layer / "Contents.json").write_text(json.dumps({"info": {"author": "xcode", "version": 1}}, indent=2) + "\n")
    (front_imgset / "Contents.json").write_text(
        json.dumps(
            {
                "images": [{"filename": "Front.png", "idiom": "vision", "scale": "2x"}],
                "info": {"author": "xcode", "version": 1},
            },
            indent=2,
        )
        + "\n"
    )


def build_android_icons(master: Image.Image):
    res = ROOT / "android-app" / "app" / "src" / "main" / "res"
    for d in [
        res / "mipmap-anydpi-v26",
        res / "mipmap-mdpi",
        res / "mipmap-hdpi",
        res / "mipmap-xhdpi",
        res / "mipmap-xxhdpi",
        res / "mipmap-xxxhdpi",
        res / "drawable-nodpi",
        res / "values",
    ]:
        d.mkdir(parents=True, exist_ok=True)

    # Adaptive icon background color matching obsidian corner tone
    (res / "values" / "ic_launcher_background.xml").write_text(
        '<?xml version="1.0" encoding="utf-8"?>\n'
        "<resources>\n"
        '    <color name="ic_launcher_background">#0C1122</color>\n'
        "</resources>\n"
    )

    adaptive_xml = (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n'
        '    <background android:drawable="@color/ic_launcher_background" />\n'
        '    <foreground android:drawable="@drawable/ic_launcher_foreground" />\n'
        "</adaptive-icon>\n"
    )
    (res / "mipmap-anydpi-v26" / "ic_launcher.xml").write_text(adaptive_xml)
    (res / "mipmap-anydpi-v26" / "ic_launcher_round.xml").write_text(adaptive_xml)

    # Adaptive foreground (432x432): place master emblem centered at 74% scale inside safe zone
    fg_canvas = Image.new("RGBA", (432, 432), (0, 0, 0, 0))
    scaled = master.convert("RGBA").resize((324, 324), Image.Resampling.LANCZOS)
    # Soft radial feather around outer edge so it blends seamlessly with #0C1122 background
    m = Image.new("L", (324, 324), 0)
    mb = bytearray(324 * 324)
    c = 161.5
    for y in range(324):
        dy2 = (y - c) ** 2
        row = y * 324
        for x in range(324):
            d = math.sqrt((x - c) ** 2 + dy2)
            if d <= 122.0:
                mb[row + x] = 255
            elif d < 158.0:
                u = 1.0 - (d - 122.0) / 36.0
                mb[row + x] = int(255 * (u * u * (3.0 - 2.0 * u)))
    m.frombytes(bytes(mb))
    scaled.putalpha(m)
    fg_canvas.paste(scaled, (54, 54), scaled)
    fg_canvas.save(res / "drawable-nodpi" / "ic_launcher_foreground.png", format="PNG", optimize=True)

    # Legacy density mipmaps (both squircle ic_launcher & circular ic_launcher_round)
    densities = [
        ("mipmap-mdpi", 48),
        ("mipmap-hdpi", 72),
        ("mipmap-xhdpi", 96),
        ("mipmap-xxhdpi", 144),
        ("mipmap-xxxhdpi", 192),
    ]
    for folder, px in densities:
        sq = apply_squircle(master, px, rim_highlight=(px >= 72))
        sq.save(res / folder / "ic_launcher.png", format="PNG", optimize=True)
        cm = circle_mask(px)
        rd = Image.new("RGBA", (px, px), (0, 0, 0, 0))
        rd.paste(master.convert("RGBA").resize((px, px), Image.Resampling.LANCZOS), (0, 0), cm)
        rd.save(res / folder / "ic_launcher_round.png", format="PNG", optimize=True)


def main():
    if not MASTER_PATH.exists():
        print(f"Missing master icon: {MASTER_PATH}", file=sys.stderr)
        sys.exit(1)

    master = Image.open(MASTER_PATH).convert("RGBA")
    if master.size != (1024, 1024):
        master = master.resize((1024, 1024), Image.Resampling.LANCZOS)
        master.save(MASTER_PATH, format="PNG", optimize=True)

    print("1. Generating README / GNOME / Linux squircle PNGs...")
    logo_512 = apply_squircle(master, 512, rim_highlight=True)
    logo_512.save(ROOT / "assets" / "logo.png", format="PNG", optimize=True)
    logo_256 = apply_squircle(master, 256, rim_highlight=True)
    logo_256.save(ROOT / "assets" / "ostatmenus-256.png", format="PNG", optimize=True)
    shutil.copy2(ROOT / "assets" / "ostatmenus-256.png", ROOT / "gnome-extension" / "ostatmenus@ostatmenus.org" / "icon.png")

    print("2. Generating macOS AppIcon.icns...")
    build_macos_icns(master, ROOT / "assets" / "AppIcon.icns")

    print("3. Generating Windows 11 multi-size OStatMenus.ico...")
    build_ico(master, ROOT / "assets" / "OStatMenus.ico")

    print("4. Generating iOS / iPadOS / visionOS Assets.xcassets...")
    build_apple_xcassets(master)

    print("5. Generating Android Adaptive & mipmap launcher icons...")
    build_android_icons(master)

    print("All 7 platform icon packs generated cleanly!")


if __name__ == "__main__":
    main()
