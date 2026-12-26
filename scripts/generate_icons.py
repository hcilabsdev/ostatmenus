#!/usr/bin/env python3
"""Generate modern flat vector app icons for all 7 OStatMenus platforms
directly from VectorCraft (assets/icon_master.svg + assets/icon_foreground.svg)
and PhotoCraft layered exports:
  - Native layered sources: icon_master.vectorcraft, icon_master.psd, icon_master.pcraft
  - macOS: assets/AppIcon.icns (10 Retina sizes, Apple continuous squircle + subtle flat shadow)
  - Windows 11: assets/OStatMenus.ico (multi-size 16..256 PNG-compressed RGBA)
  - iOS / iPadOS: apple-app/Assets.xcassets/AppIcon.appiconset (1024x1024 full-bleed)
  - visionOS: apple-app/Assets.xcassets/VisionAppIcon.solidimagestack (true 2-layer 3D stack)
  - Android: Adaptive Icon (transparent vector foreground + matte dark background) + mdpi..xxxhdpi
  - Linux / GNOME: assets/logo.png, assets/ostatmenus-256.png, gnome-extension icon.png
"""

import json
import math
import shutil
import struct
import subprocess
import sys
from io import BytesIO
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
MASTER_SVG = ROOT / "assets" / "icon_master.svg"
FG_SVG = ROOT / "assets" / "icon_foreground.svg"
MASTER_PNG = ROOT / "assets" / "icon_master.png"
FG_PNG = ROOT / "assets" / "icon_foreground.png"


def render_vectorcraft_sources():
    """Render master & foreground SVGs via local headless vectorcraft-cli & photocraft-cli."""
    if shutil.which("vectorcraft-cli"):
        subprocess.run(["vectorcraft-cli", "convert", str(MASTER_SVG), str(ROOT / "assets" / "icon_master.vectorcraft")], check=True)
        subprocess.run(["vectorcraft-cli", "convert", str(MASTER_SVG), str(ROOT / "assets" / "icon_master.psd")], check=True)
        subprocess.run(["vectorcraft-cli", "convert", str(MASTER_SVG), str(MASTER_PNG)], check=True)
        subprocess.run(["vectorcraft-cli", "convert", str(FG_SVG), str(FG_PNG)], check=True)
    if shutil.which("photocraft-cli") and (ROOT / "assets" / "icon_master.psd").exists():
        subprocess.run(["photocraft-cli", "convert", str(ROOT / "assets" / "icon_master.psd"), str(ROOT / "assets" / "icon_master.pcraft")], check=True)


def squircle_mask(size: int, supersample: int = 4) -> Image.Image:
    """Create an Apple HIG continuous superellipse (n=4.8) mask at `size`x`size`."""
    s = size * supersample
    mask = Image.new("L", (s, s), 0)
    n = 4.8
    half = (s - 1) / 2.0
    pixels = bytearray(s * s)
    inv_half = 1.0 / half
    for y in range(s):
        yp = abs((y - half) * inv_half) ** n
        rem = 1.0 - yp
        if rem <= 0.0:
            continue
        x_lim = (rem ** (1.0 / n)) * half
        x0 = max(0, int(math.ceil(half - x_lim)))
        x1 = min(s - 1, int(math.floor(half + x_lim)))
        if x1 >= x0:
            row_off = y * s
            pixels[row_off + x0 : row_off + x1 + 1] = b"\xff" * (x1 - x0 + 1)
    mask.frombytes(bytes(pixels))
    return mask.resize((size, size), Image.Resampling.LANCZOS)


def circle_mask(size: int, supersample: int = 4) -> Image.Image:
    s = size * supersample
    m = Image.new("L", (s, s), 0)
    ImageDraw.Draw(m).ellipse([0, 0, s - 1, s - 1], fill=255)
    return m.resize((size, size), Image.Resampling.LANCZOS)


def apply_flat_squircle(img: Image.Image, size: int, hairline: bool = True) -> Image.Image:
    im = img.convert("RGBA").resize((size, size), Image.Resampling.LANCZOS)
    mask = squircle_mask(size)
    out = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    out.paste(im, (0, 0), mask)
    if hairline and size >= 64:
        # Ultra-clean modern flat 1px inner hairline stroke (subtle 12% white for dark wallpaper separation)
        stroke_px = max(1, size // 256)
        inner_size = max(1, size - stroke_px * 2)
        inner_mask = Image.new("L", (size, size), 0)
        inner_mask.paste(squircle_mask(inner_size), (stroke_px, stroke_px))
        mb = mask.tobytes()
        ib = inner_mask.tobytes()
        rb = bytes(int(max(0, mb[i] - ib[i]) * 0.14) for i in range(size * size))
        rim_alpha = Image.new("L", (size, size), 0)
        rim_alpha.frombytes(rb)
        rim = Image.new("RGBA", (size, size), (255, 255, 255, 255))
        rim.putalpha(rim_alpha)
        out = Image.alpha_composite(out, rim)
    return out


def make_macos_icon_canvas(master: Image.Image, size: int = 1024) -> Image.Image:
    """macOS HIG canvas: 824x824 flat squircle + subtle ambient shadow in 1024x1024."""
    inner = int(round(size * 0.805))
    icon = apply_flat_squircle(master, inner, hairline=True)
    canvas = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    shadow = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    s_mask = squircle_mask(inner)
    s_solid = Image.new("RGBA", (inner, inner), (6, 8, 16, 100))
    ox = (size - inner) // 2
    oy = (size - inner) // 2
    shadow.paste(s_solid, (ox, oy + int(size * 0.014)), s_mask)
    shadow = shadow.filter(ImageFilter.GaussianBlur(radius=size * 0.02))
    canvas = Image.alpha_composite(canvas, shadow)
    canvas.paste(icon, (ox, oy), icon)
    return canvas


def build_ico(master: Image.Image, out_path: Path):
    """Write a multi-resolution PNG-compressed Windows .ico (16, 24, 32, 48, 64, 128, 256)."""
    sizes = [16, 24, 32, 48, 64, 128, 256]
    png_blobs = []
    for sz in sizes:
        im = apply_flat_squircle(master, sz, hairline=(sz >= 64))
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
        base_1024.resize((px, px), Image.Resampling.LANCZOS).save(iconset / fname, format="PNG", optimize=True)
    subprocess.run(["iconutil", "-c", "icns", str(iconset), "-o", str(out_icns)], check=True)


def build_apple_xcassets(master: Image.Image, fg: Image.Image):
    xc = ROOT / "apple-app" / "Assets.xcassets"
    if xc.exists():
        shutil.rmtree(xc)
    xc.mkdir(parents=True, exist_ok=True)
    (xc / "Contents.json").write_text(json.dumps({"info": {"author": "xcode", "version": 1}}, indent=2) + "\n")

    # 1. Universal iOS & iPadOS AppIcon.appiconset (1024x1024 full-bleed flat vector render)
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

    # 2. visionOS 3D Solid Image Stack (Back = matte midnight gradient, Front = true vector alpha foreground)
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

    back_layer = stack / "Back.solidimagestacklayer"
    back_imgset = back_layer / "Content.imageset"
    back_imgset.mkdir(parents=True)
    back = Image.new("RGB", (1024, 1024))
    back_px = bytearray(1024 * 1024 * 3)
    for y in range(1024):
        t = y / 1023.0
        r = int(0x10 + (0x17 - 0x10) * t)
        g = int(0x15 + (0x1F - 0x15) * t)
        b = int(0x24 + (0x35 - 0x24) * t)
        row = bytes([r, g, b]) * 1024
        back_px[y * 3072 : (y + 1) * 3072] = row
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

    front_layer = stack / "Front.solidimagestacklayer"
    front_imgset = front_layer / "Content.imageset"
    front_imgset.mkdir(parents=True)
    fg.convert("RGBA").resize((1024, 1024), Image.Resampling.LANCZOS).save(
        front_imgset / "Front.png", format="PNG", optimize=True
    )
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

    # 3. tvOS Brand Assets (App Icon 400x240 & 1280x768 parallax stacks + 1920x720 Top Shelf)
    brand = xc / "TVAppIcon.brandassets"
    brand.mkdir()
    (brand / "Contents.json").write_text(
        json.dumps(
            {
                "assets": [
                    {"filename": "App Icon.imagestack", "idiom": "tv", "role": "primary-app-icon", "size": "400x240"},
                    {"filename": "App Icon - App Store.imagestack", "idiom": "tv", "role": "primary-app-icon", "size": "1280x768"},
                    {"filename": "Top Shelf Image.imageset", "idiom": "tv", "role": "top-shelf-image", "size": "1920x720"},
                ],
                "info": {"author": "xcode", "version": 1},
            },
            indent=2,
        )
        + "\n"
    )

    def make_tv_gradient(w: int, h: int) -> Image.Image:
        im = Image.new("RGB", (w, h))
        px = bytearray(w * h * 3)
        for y in range(h):
            t = y / max(1, h - 1)
            r = int(0x10 + (0x17 - 0x10) * t)
            g = int(0x15 + (0x1F - 0x15) * t)
            b = int(0x24 + (0x35 - 0x24) * t)
            px[y * w * 3 : (y + 1) * w * 3] = bytes([r, g, b]) * w
        im.frombytes(bytes(px))
        return im

    def write_tv_imagestack(name: str, w: int, h: int):
        st = brand / name
        st.mkdir()
        (st / "Contents.json").write_text(
            json.dumps(
                {
                    "info": {"author": "xcode", "version": 1},
                    "layers": [
                        {"filename": "Front.imagestacklayer"},
                        {"filename": "Back.imagestacklayer"},
                    ],
                },
                indent=2,
            )
            + "\n"
        )
        # Back layer (opaque 16:9 dark gradient)
        bl = st / "Back.imagestacklayer"
        bi = bl / "Content.imageset"
        bi.mkdir(parents=True)
        make_tv_gradient(w, h).save(bi / "Back.png", format="PNG", optimize=True)
        (bl / "Contents.json").write_text(json.dumps({"info": {"author": "xcode", "version": 1}}, indent=2) + "\n")
        (bi / "Contents.json").write_text(
            json.dumps(
                {"images": [{"filename": "Back.png", "idiom": "tv", "scale": "1x"}], "info": {"author": "xcode", "version": 1}},
                indent=2,
            )
            + "\n"
        )
        # Front layer (centered transparent vector emblem)
        fl = st / "Front.imagestacklayer"
        fi = fl / "Content.imageset"
        fi.mkdir(parents=True)
        canvas = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        emblem_sz = int(h * 0.88)
        emb = fg.convert("RGBA").resize((emblem_sz, emblem_sz), Image.Resampling.LANCZOS)
        canvas.paste(emb, ((w - emblem_sz) // 2, (h - emblem_sz) // 2), emb)
        canvas.save(fi / "Front.png", format="PNG", optimize=True)
        (fl / "Contents.json").write_text(json.dumps({"info": {"author": "xcode", "version": 1}}, indent=2) + "\n")
        (fi / "Contents.json").write_text(
            json.dumps(
                {"images": [{"filename": "Front.png", "idiom": "tv", "scale": "1x"}], "info": {"author": "xcode", "version": 1}},
                indent=2,
            )
            + "\n"
        )

    write_tv_imagestack("App Icon.imagestack", 400, 240)
    write_tv_imagestack("App Icon - App Store.imagestack", 1280, 768)

    ts = brand / "Top Shelf Image.imageset"
    ts.mkdir()
    shelf = make_tv_gradient(1920, 720).convert("RGBA")
    emb_ts = fg.convert("RGBA").resize((520, 520), Image.Resampling.LANCZOS)
    shelf.paste(emb_ts, ((1920 - 520) // 2, (720 - 520) // 2), emb_ts)
    shelf.convert("RGB").save(ts / "TopShelf.png", format="PNG", optimize=True)
    (ts / "Contents.json").write_text(
        json.dumps(
            {"images": [{"filename": "TopShelf.png", "idiom": "tv", "scale": "1x"}], "info": {"author": "xcode", "version": 1}},
            indent=2,
        )
        + "\n"
    )

    # 4. watchOS Universal AppIcon (1024x1024 full-bleed circular-safe icon)
    watch_set = xc / "WatchAppIcon.appiconset"
    watch_set.mkdir()
    master.convert("RGB").resize((1024, 1024), Image.Resampling.LANCZOS).save(
        watch_set / "WatchIcon-1024.png", format="PNG", optimize=True
    )
    (watch_set / "Contents.json").write_text(
        json.dumps(
            {
                "images": [
                    {
                        "filename": "WatchIcon-1024.png",
                        "idiom": "universal",
                        "platform": "watchos",
                        "size": "1024x1024",
                    }
                ],
                "info": {"author": "xcode", "version": 1},
            },
            indent=2,
        )
        + "\n"
    )


def build_android_icons(master: Image.Image, fg: Image.Image):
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

    (res / "values" / "ic_launcher_background.xml").write_text(
        '<?xml version="1.0" encoding="utf-8"?>\n'
        "<resources>\n"
        '    <color name="ic_launcher_background">#13192B</color>\n'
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

    # Pure vector transparent foreground centered in Android's 108dp adaptive canvas (72dp safe zone)
    fg_canvas = Image.new("RGBA", (432, 432), (0, 0, 0, 0))
    scaled = fg.convert("RGBA").resize((304, 304), Image.Resampling.LANCZOS)
    fg_canvas.paste(scaled, (64, 64), scaled)
    fg_canvas.save(res / "drawable-nodpi" / "ic_launcher_foreground.png", format="PNG", optimize=True)

    densities = [
        ("mipmap-mdpi", 48),
        ("mipmap-hdpi", 72),
        ("mipmap-xhdpi", 96),
        ("mipmap-xxhdpi", 144),
        ("mipmap-xxxhdpi", 192),
    ]
    for folder, px in densities:
        sq = apply_flat_squircle(master, px, hairline=(px >= 72))
        sq.save(res / folder / "ic_launcher.png", format="PNG", optimize=True)
        cm = circle_mask(px)
        rd = Image.new("RGBA", (px, px), (0, 0, 0, 0))
        rd.paste(master.convert("RGBA").resize((px, px), Image.Resampling.LANCZOS), (0, 0), cm)
        rd.save(res / folder / "ic_launcher_round.png", format="PNG", optimize=True)


def main():
    render_vectorcraft_sources()
    if not MASTER_PNG.exists() or not FG_PNG.exists():
        print("Missing rendered master or foreground PNG", file=sys.stderr)
        sys.exit(1)

    master = Image.open(MASTER_PNG).convert("RGBA")
    fg = Image.open(FG_PNG).convert("RGBA")

    print("1. Generating README / GNOME / Linux flat squircle PNGs...")
    apply_flat_squircle(master, 512, hairline=True).save(ROOT / "assets" / "logo.png", format="PNG", optimize=True)
    apply_flat_squircle(master, 256, hairline=True).save(ROOT / "assets" / "ostatmenus-256.png", format="PNG", optimize=True)
    shutil.copy2(ROOT / "assets" / "ostatmenus-256.png", ROOT / "gnome-extension" / "ostatmenus@ostatmenus.org" / "icon.png")

    print("2. Generating macOS AppIcon.icns...")
    build_macos_icns(master, ROOT / "assets" / "AppIcon.icns")

    print("3. Generating Windows 11 multi-size OStatMenus.ico...")
    build_ico(master, ROOT / "assets" / "OStatMenus.ico")

    print("4. Generating iOS / iPadOS / visionOS Assets.xcassets...")
    build_apple_xcassets(master, fg)

    print("5. Generating Android Adaptive & mipmap launcher icons...")
    build_android_icons(master, fg)

    print("All 7 platform modern flat vector icon packs generated cleanly!")


if __name__ == "__main__":
    main()
