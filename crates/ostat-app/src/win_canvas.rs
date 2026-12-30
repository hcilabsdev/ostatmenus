#![cfg(target_os = "windows")]
#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals, dead_code)]

use std::f64::consts::PI;
use std::ffi::c_void;
use std::path::Path;
use std::ptr;
use std::sync::Once;

use crate::theme::Rgba;

pub type CGFloat = f64;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CGPoint {
    pub x: CGFloat,
    pub y: CGFloat,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CGSize {
    pub width: CGFloat,
    pub height: CGFloat,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CGRect {
    pub origin: CGPoint,
    pub size: CGSize,
}

impl CGRect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self {
            origin: CGPoint { x, y },
            size: CGSize { width: w, height: h },
        }
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.origin.x
            && x <= self.origin.x + self.size.width
            && y >= self.origin.y
            && y <= self.origin.y + self.size.height
    }
}

// ---------------------------------------------------------------------------
// Native Windows GDI+ (`gdiplus.dll`) FFI via zero-SDK `raw-dylib`
// ---------------------------------------------------------------------------

type GpStatus = i32;
type GpGraphics = c_void;
type GpBitmap = c_void;
type GpImage = c_void;
type GpPen = c_void;
type GpBrush = c_void;
type GpSolidFill = c_void;
type GpLineGradient = c_void;
type GpPath = c_void;
type GpFontFamily = c_void;
type GpFont = c_void;
type GpStringFormat = c_void;
type ARGB = u32;

const PIXEL_FORMAT_32BPP_PARGB: i32 = 0x000E_200B;
const SMOOTHING_MODE_HIGH_QUALITY: i32 = 2; // SmoothingModeAntiAlias / HighQuality = 4
const SMOOTHING_MODE_ANTIALIAS: i32 = 4;
const PIXEL_OFFSET_MODE_HIGH_QUALITY: i32 = 2;
const INTERPOLATION_MODE_HIGH_QUALITY_BICUBIC: i32 = 7;
const TEXT_RENDERING_HINT_ANTIALIAS_GRID_FIT: i32 = 3;
const LINE_CAP_ROUND: i32 = 2;
const LINE_JOIN_ROUND: i32 = 2;
const UNIT_PIXEL: i32 = 2;
const FILL_MODE_ALTERNATE: i32 = 0;
const WRAP_MODE_TILE_FLIP_XY: i32 = 3;
const COMBINE_MODE_INTERSECT: i32 = 1;
const FONT_STYLE_REGULAR: i32 = 0;
const FONT_STYLE_BOLD: i32 = 1;
const STRING_FORMAT_FLAGS_NO_WRAP: i32 = 0x0000_1000;
const STRING_FORMAT_FLAGS_MEASURE_TRAILING_SPACES: i32 = 0x0000_0800;

#[repr(C)]
struct GdiplusStartupInput {
    GdiplusVersion: u32,
    DebugEventCallback: *const c_void,
    SuppressBackgroundThread: i32,
    SuppressExternalCodecs: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RectF {
    X: f32,
    Y: f32,
    Width: f32,
    Height: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct PointF {
    X: f32,
    Y: f32,
}

#[repr(C)]
struct DEVMODEW {
    dmDeviceName: [u16; 32],
    dmSpecVersion: u16,
    dmDriverVersion: u16,
    dmSize: u16,
    dmDriverExtra: u16,
    dmFields: u32,
    _union1: [u8; 16],
    dmColor: i16,
    dmDuplex: i16,
    dmYResolution: i16,
    dmTTOption: i16,
    dmCollate: i16,
    dmFormName: [u16; 32],
    dmLogPixels: u16,
    dmBitsPerPel: u32,
    dmPelsWidth: u32,
    dmPelsHeight: u32,
    dmDisplayFlags: u32,
    dmDisplayFrequency: u32,
    dmICMMethod: u32,
    dmICMIntent: u32,
    dmMediaType: u32,
    dmDitherType: u32,
    dmReserved1: u32,
    dmReserved2: u32,
    dmPanningWidth: u32,
    dmPanningHeight: u32,
}

#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    fn EnumDisplaySettingsW(
        lpszDeviceName: *const u16,
        iModeNum: u32,
        lpDevMode: *mut DEVMODEW,
    ) -> i32;
}

#[link(name = "gdiplus", kind = "raw-dylib")]
extern "system" {
    fn GdiplusStartup(
        token: *mut usize,
        input: *const GdiplusStartupInput,
        output: *mut c_void,
    ) -> GpStatus;
    fn GdipCreateBitmapFromScan0(
        width: i32,
        height: i32,
        stride: i32,
        format: i32,
        scan0: *mut u8,
        bitmap: *mut *mut GpBitmap,
    ) -> GpStatus;
    fn GdipDisposeImage(image: *mut GpImage) -> GpStatus;
    fn GdipGetImageGraphicsContext(
        image: *mut GpImage,
        graphics: *mut *mut GpGraphics,
    ) -> GpStatus;
    fn GdipDeleteGraphics(graphics: *mut GpGraphics) -> GpStatus;
    fn GdipGraphicsClear(graphics: *mut GpGraphics, color: ARGB) -> GpStatus;
    fn GdipSetSmoothingMode(graphics: *mut GpGraphics, mode: i32) -> GpStatus;
    fn GdipSetPixelOffsetMode(graphics: *mut GpGraphics, mode: i32) -> GpStatus;
    fn GdipSetInterpolationMode(graphics: *mut GpGraphics, mode: i32) -> GpStatus;
    fn GdipSetTextRenderingHint(graphics: *mut GpGraphics, mode: i32) -> GpStatus;
    fn GdipScaleWorldTransform(
        graphics: *mut GpGraphics,
        sx: f32,
        sy: f32,
        order: i32,
    ) -> GpStatus;
    fn GdipSaveGraphics(graphics: *mut GpGraphics, state: *mut u32) -> GpStatus;
    fn GdipRestoreGraphics(graphics: *mut GpGraphics, state: u32) -> GpStatus;
    fn GdipSetClipRect(
        graphics: *mut GpGraphics,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        combineMode: i32,
    ) -> GpStatus;
    fn GdipSetClipPath(
        graphics: *mut GpGraphics,
        path: *mut GpPath,
        combineMode: i32,
    ) -> GpStatus;

    fn GdipCreateSolidFill(color: ARGB, brush: *mut *mut GpSolidFill) -> GpStatus;
    fn GdipCreateLineBrush(
        point1: *const PointF,
        point2: *const PointF,
        color1: ARGB,
        color2: ARGB,
        wrapMode: i32,
        lineGradient: *mut *mut GpLineGradient,
    ) -> GpStatus;
    fn GdipDeleteBrush(brush: *mut GpBrush) -> GpStatus;

    fn GdipCreatePen1(color: ARGB, width: f32, unit: i32, pen: *mut *mut GpPen) -> GpStatus;
    fn GdipSetPenLineCap197819(
        pen: *mut GpPen,
        startCap: i32,
        endCap: i32,
        dashCap: i32,
    ) -> GpStatus;
    fn GdipSetPenLineJoin(pen: *mut GpPen, lineJoin: i32) -> GpStatus;
    fn GdipDeletePen(pen: *mut GpPen) -> GpStatus;

    fn GdipCreatePath(brushMode: i32, path: *mut *mut GpPath) -> GpStatus;
    fn GdipDeletePath(path: *mut GpPath) -> GpStatus;
    fn GdipAddPathArc(
        path: *mut GpPath,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        startAngle: f32,
        sweepAngle: f32,
    ) -> GpStatus;
    fn GdipAddPathLine(
        path: *mut GpPath,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    ) -> GpStatus;
    fn GdipAddPathBezier(
        path: *mut GpPath,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        x3: f32,
        y3: f32,
        x4: f32,
        y4: f32,
    ) -> GpStatus;
    fn GdipClosePathFigure(path: *mut GpPath) -> GpStatus;

    fn GdipFillRectangle(
        graphics: *mut GpGraphics,
        brush: *mut GpBrush,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> GpStatus;
    fn GdipFillEllipse(
        graphics: *mut GpGraphics,
        brush: *mut GpBrush,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> GpStatus;
    fn GdipDrawEllipse(
        graphics: *mut GpGraphics,
        pen: *mut GpPen,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> GpStatus;
    fn GdipDrawLine(
        graphics: *mut GpGraphics,
        pen: *mut GpPen,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    ) -> GpStatus;
    fn GdipDrawArc(
        graphics: *mut GpGraphics,
        pen: *mut GpPen,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        startAngle: f32,
        sweepAngle: f32,
    ) -> GpStatus;
    fn GdipFillPie(
        graphics: *mut GpGraphics,
        brush: *mut GpBrush,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        startAngle: f32,
        sweepAngle: f32,
    ) -> GpStatus;
    fn GdipFillPath(
        graphics: *mut GpGraphics,
        brush: *mut GpBrush,
        path: *mut GpPath,
    ) -> GpStatus;
    fn GdipDrawPath(
        graphics: *mut GpGraphics,
        pen: *mut GpPen,
        path: *mut GpPath,
    ) -> GpStatus;
    fn GdipDrawImageRect(
        graphics: *mut GpGraphics,
        image: *mut GpImage,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> GpStatus;

    fn GdipCreateFontFamilyFromName(
        name: *const u16,
        fontCollection: *mut c_void,
        fontFamily: *mut *mut GpFontFamily,
    ) -> GpStatus;
    fn GdipDeleteFontFamily(fontFamily: *mut GpFontFamily) -> GpStatus;
    fn GdipCreateFont(
        fontFamily: *const GpFontFamily,
        emSize: f32,
        style: i32,
        unit: i32,
        font: *mut *mut GpFont,
    ) -> GpStatus;
    fn GdipDeleteFont(font: *mut GpFont) -> GpStatus;
    fn GdipStringFormatGetGenericTypographic(format: *mut *mut GpStringFormat) -> GpStatus;
    fn GdipCloneStringFormat(
        format: *const GpStringFormat,
        newFormat: *mut *mut GpStringFormat,
    ) -> GpStatus;
    fn GdipSetStringFormatFlags(format: *mut GpStringFormat, flags: i32) -> GpStatus;
    fn GdipDeleteStringFormat(format: *mut GpStringFormat) -> GpStatus;
    fn GdipDrawString(
        graphics: *mut GpGraphics,
        string: *const u16,
        length: i32,
        font: *const GpFont,
        layoutRect: *const RectF,
        stringFormat: *const GpStringFormat,
        brush: *const GpBrush,
    ) -> GpStatus;
    fn GdipMeasureString(
        graphics: *mut GpGraphics,
        string: *const u16,
        length: i32,
        font: *const GpFont,
        layoutRect: *const RectF,
        stringFormat: *const GpStringFormat,
        boundingBox: *mut RectF,
        codepointsFitted: *mut i32,
        linesFilled: *mut i32,
    ) -> GpStatus;
}

static GDIPLUS_INIT: Once = Once::new();

pub fn ensure_gdiplus() {
    GDIPLUS_INIT.call_once(|| {
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            DebugEventCallback: ptr::null(),
            SuppressBackgroundThread: 0,
            SuppressExternalCodecs: 0,
        };
        let mut token: usize = 0;
        unsafe {
            let _ = GdiplusStartup(&mut token, &input, ptr::null_mut());
        }
    });
}

pub fn display_refresh_fps() -> u32 {
    unsafe {
        let mut dm: DEVMODEW = std::mem::zeroed();
        dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        if EnumDisplaySettingsW(ptr::null(), u32::MAX, &mut dm) != 0 && dm.dmDisplayFrequency >= 24 {
            return dm.dmDisplayFrequency;
        }
    }
    60
}

#[inline]
fn argb(c: Rgba) -> ARGB {
    let a = (c.3.clamp(0.0, 1.0) * 255.0).round() as u32;
    let r = (c.0.clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (c.1.clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (c.2.clamp(0.0, 1.0) * 255.0).round() as u32;
    (a << 24) | (r << 16) | (g << 8) | b
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Premultiplied 32-bit BGRA rendered surface compatible with Win32 DIB / Layered Windows.
pub struct OwnedCgImage {
    pub width_px: u32,
    pub height_px: u32,
    pub logical_size: CGSize,
    pub bgra: Vec<u8>,
}

impl OwnedCgImage {
    pub fn save_png(&self, path: &Path) -> Result<(), String> {
        let w = self.width_px as usize;
        let h = self.height_px as usize;
        if w == 0 || h == 0 || self.bgra.len() < w * h * 4 {
            return Err("invalid image buffer dimensions".to_string());
        }

        // Convert premultiplied 32bpp BGRA into PNG scanlines (filter byte 0 + straight RGBA).
        let row_bytes = w * 4;
        let mut raw = Vec::with_capacity(h * (1 + row_bytes));
        for y in 0..h {
            raw.push(0u8);
            let row = &self.bgra[y * row_bytes..(y + 1) * row_bytes];
            for px in row.chunks_exact(4) {
                let (b, g, r, a) = (px[0], px[1], px[2], px[3]);
                let (sr, sg, sb) = if a == 0 {
                    (0, 0, 0)
                } else if a == 255 {
                    (r, g, b)
                } else {
                    let af = a as u32;
                    (
                        (((r as u32) * 255 + af / 2) / af).min(255) as u8,
                        (((g as u32) * 255 + af / 2) / af).min(255) as u8,
                        (((b as u32) * 255 + af / 2) / af).min(255) as u8,
                    )
                };
                raw.extend_from_slice(&[sr, sg, sb, a]);
            }
        }

        // Wrap raw scanlines in an uncompressed zlib stream (stored DEFLATE blocks + Adler-32).
        let mut zlib = Vec::with_capacity(raw.len() + (raw.len() / 65535 + 1) * 5 + 6);
        zlib.extend_from_slice(&[0x78, 0x01]);
        let mut offset = 0usize;
        let mut s1: u32 = 1;
        let mut s2: u32 = 0;
        for &byte in &raw {
            s1 = (s1 + byte as u32) % 65521;
            s2 = (s2 + s1) % 65521;
        }
        while offset < raw.len() {
            let chunk_len = (raw.len() - offset).min(65535);
            let is_last = offset + chunk_len >= raw.len();
            zlib.push(if is_last { 0x01 } else { 0x00 });
            let n = chunk_len as u16;
            zlib.extend_from_slice(&n.to_le_bytes());
            zlib.extend_from_slice(&(!n).to_le_bytes());
            zlib.extend_from_slice(&raw[offset..offset + chunk_len]);
            offset += chunk_len;
        }
        zlib.extend_from_slice(&((s2 << 16) | s1).to_be_bytes());

        fn crc32(tag: &[u8; 4], data: &[u8]) -> u32 {
            let mut c = 0xFFFF_FFFFu32;
            for &b in tag.iter().chain(data.iter()) {
                c ^= b as u32;
                for _ in 0..8 {
                    c = if (c & 1) != 0 {
                        (c >> 1) ^ 0xEDB8_8320
                    } else {
                        c >> 1
                    };
                }
            }
            !c
        }

        fn push_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            out.extend_from_slice(tag);
            out.extend_from_slice(data);
            out.extend_from_slice(&crc32(tag, data).to_be_bytes());
        }

        let mut png = Vec::with_capacity(zlib.len() + 64);
        png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

        let mut ihdr = [0u8; 13];
        ihdr[0..4].copy_from_slice(&self.width_px.to_be_bytes());
        ihdr[4..8].copy_from_slice(&self.height_px.to_be_bytes());
        ihdr[8] = 8; // 8-bit depth
        ihdr[9] = 6; // RGBA
        push_chunk(&mut png, b"IHDR", &ihdr);
        push_chunk(&mut png, b"IDAT", &zlib);
        push_chunk(&mut png, b"IEND", &[]);

        std::fs::write(path, png).map_err(|e| format!("failed to write {}: {e}", path.display()))
    }
}

pub struct Canvas {
    pub width: f64,
    pub height: f64,
    pub scale: f64,
    width_px: u32,
    height_px: u32,
    pixels: Box<[u8]>,
    bitmap: *mut GpBitmap,
    gfx: *mut GpGraphics,
    fmt: *mut GpStringFormat,
    state_stack: std::cell::RefCell<Vec<u32>>,
}

impl Canvas {
    pub fn new(width: f64, height: f64, scale: f64) -> Option<Self> {
        ensure_gdiplus();
        let sc = scale.max(1.0);
        let w_px = ((width * sc).ceil() as u32).max(1);
        let h_px = ((height * sc).ceil() as u32).max(1);
        let stride = (w_px * 4) as i32;
        let mut pixels = vec![0u8; (w_px as usize) * (h_px as usize) * 4].into_boxed_slice();

        unsafe {
            let mut bitmap: *mut GpBitmap = ptr::null_mut();
            if GdipCreateBitmapFromScan0(
                w_px as i32,
                h_px as i32,
                stride,
                PIXEL_FORMAT_32BPP_PARGB,
                pixels.as_mut_ptr(),
                &mut bitmap,
            ) != 0
                || bitmap.is_null()
            {
                return None;
            }
            let mut gfx: *mut GpGraphics = ptr::null_mut();
            if GdipGetImageGraphicsContext(bitmap, &mut gfx) != 0 || gfx.is_null() {
                GdipDisposeImage(bitmap);
                return None;
            }
            GdipGraphicsClear(gfx, 0);
            GdipSetSmoothingMode(gfx, SMOOTHING_MODE_ANTIALIAS);
            GdipSetPixelOffsetMode(gfx, PIXEL_OFFSET_MODE_HIGH_QUALITY);
            GdipSetInterpolationMode(gfx, INTERPOLATION_MODE_HIGH_QUALITY_BICUBIC);
            GdipSetTextRenderingHint(gfx, TEXT_RENDERING_HINT_ANTIALIAS_GRID_FIT);
            if (sc - 1.0).abs() > 0.001 {
                GdipScaleWorldTransform(gfx, sc as f32, sc as f32, 0);
            }

            let mut base_fmt: *mut GpStringFormat = ptr::null_mut();
            let mut fmt: *mut GpStringFormat = ptr::null_mut();
            if GdipStringFormatGetGenericTypographic(&mut base_fmt) == 0 && !base_fmt.is_null() {
                let _ = GdipCloneStringFormat(base_fmt, &mut fmt);
                if !fmt.is_null() {
                    let _ = GdipSetStringFormatFlags(
                        fmt,
                        STRING_FORMAT_FLAGS_NO_WRAP | STRING_FORMAT_FLAGS_MEASURE_TRAILING_SPACES,
                    );
                }
            }

            Some(Self {
                width,
                height,
                scale: sc,
                width_px: w_px,
                height_px: h_px,
                pixels,
                bitmap,
                gfx,
                fmt,
                state_stack: std::cell::RefCell::new(Vec::new()),
            })
        }
    }

    #[inline]
    fn gy(&self, y_cg: f64) -> f32 {
        (self.height - y_cg) as f32
    }

    #[inline]
    fn gy_rect(&self, y_cg: f64, h: f64) -> f32 {
        (self.height - (y_cg + h)) as f32
    }

    pub fn save(&self) {
        let mut st: u32 = 0;
        unsafe {
            GdipSaveGraphics(self.gfx, &mut st);
        }
        self.state_stack.borrow_mut().push(st);
    }

    pub fn restore(&self) {
        if let Some(st) = self.state_stack.borrow_mut().pop() {
            unsafe {
                GdipRestoreGraphics(self.gfx, st);
            }
        }
    }

    pub fn clip_rect(&self, rect: CGRect) {
        let y_top = self.gy_rect(rect.origin.y, rect.size.height);
        unsafe {
            GdipSetClipRect(
                self.gfx,
                rect.origin.x as f32,
                y_top,
                rect.size.width as f32,
                rect.size.height as f32,
                COMBINE_MODE_INTERSECT,
            );
        }
    }

    fn make_rounded_rect_path(&self, x: f64, y: f64, w: f64, h: f64, r: f64) -> *mut GpPath {
        let mut path: *mut GpPath = ptr::null_mut();
        unsafe {
            if GdipCreatePath(FILL_MODE_ALTERNATE, &mut path) != 0 || path.is_null() {
                return ptr::null_mut();
            }
            let rr = r.min(w * 0.5).min(h * 0.5).max(0.0);
            let gx = x as f32;
            let gy = self.gy_rect(y, h);
            let gw = w as f32;
            let gh = h as f32;
            if rr < 0.3 {
                GdipAddPathLine(path, gx, gy, gx + gw, gy);
                GdipAddPathLine(path, gx + gw, gy, gx + gw, gy + gh);
                GdipAddPathLine(path, gx + gw, gy + gh, gx, gy + gh);
                GdipClosePathFigure(path);
            } else {
                let d = (rr * 2.0) as f32;
                GdipAddPathArc(path, gx, gy, d, d, 180.0, 90.0);
                GdipAddPathArc(path, gx + gw - d, gy, d, d, 270.0, 90.0);
                GdipAddPathArc(path, gx + gw - d, gy + gh - d, d, d, 0.0, 90.0);
                GdipAddPathArc(path, gx, gy + gh - d, d, d, 90.0, 90.0);
                GdipClosePathFigure(path);
            }
        }
        path
    }

    pub fn draw_wifi_icon(&self, cx: f64, cy: f64, scale: f64, col: Rgba) {
        let base_y = cy - scale * 0.42;
        self.fill_circle(cx, base_y, (scale * 0.12).max(1.2), col);
        for &r_frac in &[0.38, 0.68, 0.96] {
            let r = scale * r_frac;
            let lw = (scale * 0.12).max(1.15);
            unsafe {
                let mut pen: *mut GpPen = ptr::null_mut();
                if GdipCreatePen1(argb(col), lw as f32, UNIT_PIXEL, &mut pen) == 0 && !pen.is_null() {
                    GdipSetPenLineCap197819(pen, LINE_CAP_ROUND, LINE_CAP_ROUND, 0);
                    let x = (cx - r) as f32;
                    let y = (self.height - (base_y + r)) as f32;
                    let d = (r * 2.0) as f32;
                    // In CG: PI*0.28..PI*0.72 (upward arc). In GDI+: -130 deg sweep +80 deg.
                    GdipDrawArc(pen_or_gfx(self.gfx), pen, x, y, d, d, -130.0, 80.0);
                    GdipDeletePen(pen);
                }
            }
        }
    }

    pub fn draw_image(&self, img: &OwnedCgImage, rect: CGRect) {
        if img.width_px == 0 || img.height_px == 0 || img.bgra.is_empty() {
            return;
        }
        unsafe {
            let mut src: *mut GpBitmap = ptr::null_mut();
            let stride = (img.width_px * 4) as i32;
            if GdipCreateBitmapFromScan0(
                img.width_px as i32,
                img.height_px as i32,
                stride,
                PIXEL_FORMAT_32BPP_PARGB,
                img.bgra.as_ptr() as *mut u8,
                &mut src,
            ) == 0
                && !src.is_null()
            {
                let y_top = self.gy_rect(rect.origin.y, rect.size.height);
                GdipDrawImageRect(
                    self.gfx,
                    src,
                    rect.origin.x as f32,
                    y_top,
                    rect.size.width as f32,
                    rect.size.height as f32,
                );
                GdipDisposeImage(src);
            }
        }
    }

    pub fn fill_rect(&self, x: f64, y: f64, w: f64, h: f64, c: Rgba) {
        if w <= 0.0 || h <= 0.0 || c.3 <= 0.001 {
            return;
        }
        unsafe {
            let mut brush: *mut GpSolidFill = ptr::null_mut();
            if GdipCreateSolidFill(argb(c), &mut brush) == 0 && !brush.is_null() {
                GdipFillRectangle(
                    self.gfx,
                    brush,
                    x as f32,
                    self.gy_rect(y, h),
                    w as f32,
                    h as f32,
                );
                GdipDeleteBrush(brush);
            }
        }
    }

    pub fn fill_circle(&self, cx: f64, cy: f64, r: f64, c: Rgba) {
        if r <= 0.0 || c.3 <= 0.001 {
            return;
        }
        unsafe {
            let mut brush: *mut GpSolidFill = ptr::null_mut();
            if GdipCreateSolidFill(argb(c), &mut brush) == 0 && !brush.is_null() {
                let x = (cx - r) as f32;
                let y = (self.height - (cy + r)) as f32;
                let d = (r * 2.0) as f32;
                GdipFillEllipse(self.gfx, brush, x, y, d, d);
                GdipDeleteBrush(brush);
            }
        }
    }

    pub fn stroke_circle(&self, cx: f64, cy: f64, r: f64, lw: f64, c: Rgba) {
        if r <= 0.0 || c.3 <= 0.001 {
            return;
        }
        unsafe {
            let mut pen: *mut GpPen = ptr::null_mut();
            if GdipCreatePen1(argb(c), lw as f32, UNIT_PIXEL, &mut pen) == 0 && !pen.is_null() {
                let x = (cx - r) as f32;
                let y = (self.height - (cy + r)) as f32;
                let d = (r * 2.0) as f32;
                GdipDrawEllipse(self.gfx, pen, x, y, d, d);
                GdipDeletePen(pen);
            }
        }
    }

    pub fn fill_rounded_rect(&self, x: f64, y: f64, w: f64, h: f64, r: f64, c: Rgba) {
        if w <= 0.0 || h <= 0.0 || c.3 <= 0.001 {
            return;
        }
        let path = self.make_rounded_rect_path(x, y, w, h, r);
        if path.is_null() {
            return;
        }
        unsafe {
            let mut brush: *mut GpSolidFill = ptr::null_mut();
            if GdipCreateSolidFill(argb(c), &mut brush) == 0 && !brush.is_null() {
                GdipFillPath(self.gfx, brush, path);
                GdipDeleteBrush(brush);
            }
            GdipDeletePath(path);
        }
    }

    pub fn fill_rounded_gradient_v(
        &self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        r: f64,
        top: Rgba,
        bottom: Rgba,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let path = self.make_rounded_rect_path(x, y, w, h, r);
        if path.is_null() {
            return;
        }
        let y_top = self.gy_rect(y, h);
        let p1 = PointF { X: x as f32, Y: y_top };
        let p2 = PointF { X: x as f32, Y: y_top + (h as f32).max(1.0) };
        unsafe {
            let mut brush: *mut GpLineGradient = ptr::null_mut();
            if GdipCreateLineBrush(&p1, &p2, argb(top), argb(bottom), WRAP_MODE_TILE_FLIP_XY, &mut brush) == 0
                && !brush.is_null()
            {
                GdipFillPath(self.gfx, brush, path);
                GdipDeleteBrush(brush);
            }
            GdipDeletePath(path);
        }
    }

    pub fn fill_rounded_gradient_h(
        &self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        r: f64,
        left: Rgba,
        right: Rgba,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let path = self.make_rounded_rect_path(x, y, w, h, r);
        if path.is_null() {
            return;
        }
        let y_top = self.gy_rect(y, h);
        let p1 = PointF { X: x as f32, Y: y_top };
        let p2 = PointF { X: x as f32 + (w as f32).max(1.0), Y: y_top };
        unsafe {
            let mut brush: *mut GpLineGradient = ptr::null_mut();
            if GdipCreateLineBrush(&p1, &p2, argb(left), argb(right), WRAP_MODE_TILE_FLIP_XY, &mut brush) == 0
                && !brush.is_null()
            {
                GdipFillPath(self.gfx, brush, path);
                GdipDeleteBrush(brush);
            }
            GdipDeletePath(path);
        }
    }

    pub fn stroke_rounded_rect(&self, x: f64, y: f64, w: f64, h: f64, r: f64, lw: f64, c: Rgba) {
        if w <= 0.0 || h <= 0.0 || c.3 <= 0.001 {
            return;
        }
        let path = self.make_rounded_rect_path(x, y, w, h, r);
        if path.is_null() {
            return;
        }
        unsafe {
            let mut pen: *mut GpPen = ptr::null_mut();
            if GdipCreatePen1(argb(c), lw as f32, UNIT_PIXEL, &mut pen) == 0 && !pen.is_null() {
                GdipDrawPath(self.gfx, pen, path);
                GdipDeletePen(pen);
            }
            GdipDeletePath(path);
        }
    }

    pub fn draw_liquid_glass_shell(
        &self,
        w: f64,
        h: f64,
        r: f64,
        tint: Rgba,
        border: Rgba,
        specular: Rgba,
        is_light: bool,
    ) {
        let top_sheen = if is_light {
            Rgba(1.0, 1.0, 1.0, (tint.3 + 0.16).min(0.72))
        } else {
            Rgba(
                (tint.0 + 0.08).min(1.0),
                (tint.1 + 0.10).min(1.0),
                (tint.2 + 0.16).min(1.0),
                (tint.3 + 0.22).min(0.76),
            )
        };
        let bot_tint = Rgba(tint.0, tint.1, tint.2, (tint.3 + 0.18).min(0.72));
        self.fill_rounded_gradient_v(0.0, 0.0, w, h, r, top_sheen, bot_tint);

        let glow_top = Rgba(1.0, 1.0, 1.0, if is_light { 0.28 } else { 0.10 });
        let glow_bot = Rgba(1.0, 1.0, 1.0, 0.0);
        self.fill_rounded_gradient_v(1.0, h - 30.0, w - 2.0, 29.0, (r - 1.0).max(1.0), glow_top, glow_bot);

        self.stroke_rounded_rect(0.5, 0.5, w - 1.0, h - 1.0, r, 1.0, border);
        self.stroke_rounded_rect(
            1.5,
            1.5,
            w - 3.0,
            h - 3.0,
            (r - 1.0).max(1.0),
            0.6,
            specular.with_alpha(specular.3 * 0.28),
        );
        self.line(r, h - 1.0, w - r, h - 1.0, 1.1, specular);
    }

    pub fn draw_glass_card(
        &self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        r: f64,
        bg: Rgba,
        border: Rgba,
        specular: Rgba,
    ) {
        let top_col = Rgba(
            (bg.0 + 0.06).min(1.0),
            (bg.1 + 0.07).min(1.0),
            (bg.2 + 0.10).min(1.0),
            (bg.3 + 0.12).min(0.88),
        );
        let bot_col = Rgba(bg.0, bg.1, bg.2, (bg.3 + 0.08).min(0.84));
        self.fill_rounded_gradient_v(x, y, w, h, r, top_col, bot_col);
        self.stroke_rounded_rect(x + 0.4, y + 0.4, w - 0.8, h - 0.8, r, 0.85, border);
        self.line(
            x + r,
            y + h - 0.8,
            x + w - r,
            y + h - 0.8,
            0.85,
            specular.with_alpha(specular.3 * 0.82),
        );
    }

    pub fn line(&self, x1: f64, y1: f64, x2: f64, y2: f64, lw: f64, c: Rgba) {
        if c.3 <= 0.001 {
            return;
        }
        unsafe {
            let mut pen: *mut GpPen = ptr::null_mut();
            if GdipCreatePen1(argb(c), lw as f32, UNIT_PIXEL, &mut pen) == 0 && !pen.is_null() {
                GdipSetPenLineCap197819(pen, LINE_CAP_ROUND, LINE_CAP_ROUND, 0);
                GdipDrawLine(self.gfx, pen, x1 as f32, self.gy(y1), x2 as f32, self.gy(y2));
                GdipDeletePen(pen);
            }
        }
    }

    pub fn draw_ring_gauge(
        &self,
        cx: f64,
        cy: f64,
        radius: f64,
        line_w: f64,
        frac: f64,
        track_col: Rgba,
        fill_col: Rgba,
    ) {
        self.stroke_circle(cx, cy, radius, line_w, track_col);
        let f = frac.clamp(0.0, 1.0);
        if f <= 0.005 {
            return;
        }
        unsafe {
            let mut pen: *mut GpPen = ptr::null_mut();
            if GdipCreatePen1(argb(fill_col), line_w as f32, UNIT_PIXEL, &mut pen) == 0 && !pen.is_null() {
                GdipSetPenLineCap197819(pen, LINE_CAP_ROUND, LINE_CAP_ROUND, 0);
                let x = (cx - radius) as f32;
                let y = (self.height - (cy + radius)) as f32;
                let d = (radius * 2.0) as f32;
                GdipDrawArc(self.gfx, pen, x, y, d, d, -90.0, (f * 360.0) as f32);
                GdipDeletePen(pen);
            }
        }
    }

    pub fn draw_multi_segment_ring(
        &self,
        cx: f64,
        cy: f64,
        radius: f64,
        line_w: f64,
        track_col: Rgba,
        segments: &[(f64, Rgba)],
    ) {
        self.stroke_circle(cx, cy, radius, line_w, track_col);
        let x = (cx - radius) as f32;
        let y = (self.height - (cy + radius)) as f32;
        let d = (radius * 2.0) as f32;
        let mut cursor = -90.0f32;
        for &(frac, col) in segments {
            let f = frac.clamp(0.0, 1.0);
            if f <= 0.004 {
                continue;
            }
            let sweep = (f * 360.0) as f32;
            unsafe {
                let mut pen: *mut GpPen = ptr::null_mut();
                if GdipCreatePen1(argb(col), line_w as f32, UNIT_PIXEL, &mut pen) == 0 && !pen.is_null() {
                    GdipSetPenLineCap197819(pen, LINE_CAP_ROUND, LINE_CAP_ROUND, 0);
                    GdipDrawArc(self.gfx, pen, x, y, d, d, cursor, sweep);
                    GdipDeletePen(pen);
                }
            }
            cursor += sweep;
        }
    }

    pub fn draw_pie_gauge(
        &self,
        cx: f64,
        cy: f64,
        radius: f64,
        frac: f64,
        outline_col: Rgba,
        fill_col: Rgba,
    ) {
        self.stroke_circle(cx, cy, radius, 1.0, outline_col);
        let f = frac.clamp(0.0, 1.0);
        if f <= 0.01 {
            return;
        }
        let r = (radius - 1.6).max(1.0);
        let x = (cx - r) as f32;
        let y = (self.height - (cy + r)) as f32;
        let d = (r * 2.0) as f32;
        unsafe {
            let mut brush: *mut GpSolidFill = ptr::null_mut();
            if GdipCreateSolidFill(argb(fill_col), &mut brush) == 0 && !brush.is_null() {
                GdipFillPie(self.gfx, brush, x, y, d, d, -90.0, (f * 360.0) as f32);
                GdipDeleteBrush(brush);
            }
        }
    }

    pub fn draw_stacked_histogram(
        &self,
        rect: CGRect,
        series: &[(f64, f64)],
        max_bars: usize,
        user_col: Rgba,
        sys_col: Rgba,
    ) {
        let start = series.len().saturating_sub(max_bars.max(2));
        let slice = &series[start..];
        if slice.is_empty() {
            return;
        }
        let totals: Vec<f64> = slice.iter().map(|&(u, s)| (u + s).clamp(0.0, 100.0)).collect();
        let sys_vals: Vec<f64> = slice.iter().map(|&(_, s)| s.clamp(0.0, 100.0)).collect();
        self.draw_smooth_area_chart(rect, &totals, 100.0, user_col, 0.22);
        if sys_vals.iter().any(|&v| v > 1.5) {
            self.draw_smooth_area_chart(rect, &sys_vals, 100.0, sys_col.with_alpha(0.65), 0.08);
        }
    }

    pub fn draw_centered_mirrored_waveform(
        &self,
        rect: CGRect,
        series: &[(f64, f64)],
        peak: f64,
        max_bars: usize,
        top_col: Rgba,
        bot_col: Rgba,
        midline_col: Rgba,
    ) {
        let mid_y = rect.origin.y + rect.size.height * 0.5;
        self.line(rect.origin.x, mid_y, rect.origin.x + rect.size.width, mid_y, 0.5, midline_col);
        if peak <= 0.0 || series.is_empty() {
            return;
        }
        let start = series.len().saturating_sub(max_bars.max(2));
        let slice = &series[start..];
        let down: Vec<f64> = slice.iter().map(|&(t, _)| t.max(0.0)).collect();
        let up: Vec<f64> = slice.iter().map(|&(_, b)| b.max(0.0)).collect();
        let max_v = peak.max(1.0);
        self.draw_smooth_area_chart(rect, &down, max_v, top_col, 0.20);
        if up.iter().any(|&v| v > 0.0) {
            self.draw_smooth_area_chart(rect, &up, max_v, bot_col.with_alpha(0.70), 0.06);
        }
    }

    pub fn draw_planet_icon(&self, cx: f64, cy: f64, r: f64, col: Rgba) {
        self.fill_circle(cx, cy, r * 0.62, col);
        let lw = (r * 0.18).max(1.2);
        let x1 = (cx - r * 1.25) as f32;
        let y1 = self.gy(cy - r * 0.45);
        let cpx = cx as f32;
        let cpy = self.gy(cy - r * 0.95);
        let x2 = (cx + r * 1.25) as f32;
        let y2 = self.gy(cy + r * 0.45);
        // Quadratic to cubic control points
        let c1x = x1 + (2.0 / 3.0) * (cpx - x1);
        let c1y = y1 + (2.0 / 3.0) * (cpy - y1);
        let c2x = x2 + (2.0 / 3.0) * (cpx - x2);
        let c2y = y2 + (2.0 / 3.0) * (cpy - y2);
        unsafe {
            let mut path: *mut GpPath = ptr::null_mut();
            let mut pen: *mut GpPen = ptr::null_mut();
            if GdipCreatePath(FILL_MODE_ALTERNATE, &mut path) == 0 && !path.is_null() {
                GdipAddPathBezier(path, x1, y1, c1x, c1y, c2x, c2y, x2, y2);
                if GdipCreatePen1(argb(col), lw as f32, UNIT_PIXEL, &mut pen) == 0 && !pen.is_null() {
                    GdipSetPenLineCap197819(pen, LINE_CAP_ROUND, LINE_CAP_ROUND, 0);
                    GdipDrawPath(self.gfx, pen, path);
                    GdipDeletePen(pen);
                }
                GdipDeletePath(path);
            }
        }
    }

    pub fn draw_nebula_banner(&self, rect: CGRect, title: &str) {
        let x = rect.origin.x;
        let y = rect.origin.y;
        let w = rect.size.width;
        let h = rect.size.height;
        self.fill_rounded_gradient_h(
            x,
            y,
            w,
            h,
            8.0,
            Rgba(0.09, 0.05, 0.14, 0.96),
            Rgba(0.18, 0.08, 0.22, 0.96),
        );
        self.save();
        let clip_path = self.make_rounded_rect_path(x, y, w, h, 8.0);
        if !clip_path.is_null() {
            unsafe {
                GdipSetClipPath(self.gfx, clip_path, COMBINE_MODE_INTERSECT);
                GdipDeletePath(clip_path);
            }
        }
        self.fill_circle(x + w * 0.28, y + h * 0.42, h * 0.72, Rgba(0.64, 0.28, 0.56, 0.22));
        self.fill_circle(x + w * 0.58, y + h * 0.58, h * 0.85, Rgba(0.32, 0.48, 0.96, 0.20));
        self.fill_circle(x + w * 0.76, y + h * 0.35, h * 0.60, Rgba(0.86, 0.40, 0.62, 0.18));
        let mut seed: u64 = 0x5EED_C05A_1234;
        for _ in 0..55 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let sx = x + ((seed >> 16) % 1000) as f64 / 1000.0 * w;
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let sy = y + ((seed >> 16) % 1000) as f64 / 1000.0 * h;
            let sr = if (seed & 7) == 0 { 1.3 } else { 0.7 };
            let alpha = 0.45 + ((seed >> 8) % 55) as f64 / 100.0;
            self.fill_circle(sx, sy, sr, Rgba(0.95, 0.97, 1.0, alpha));
        }
        self.restore();
        self.stroke_rounded_rect(x, y, w, h, 8.0, 0.7, Rgba(1.0, 1.0, 1.0, 0.16));
        self.draw_text(title, x + 10.0, y + h - 18.0, 10.5, true, Rgba(0.98, 0.98, 1.0, 0.95));
        self.draw_text_right(
            "Deep Sky Tonight",
            x + w - 10.0,
            y + 8.0,
            8.5,
            false,
            false,
            Rgba(0.84, 0.88, 0.98, 0.75),
        );
    }

    pub fn draw_vector_icon(&self, kind: &str, cx: f64, cy: f64, s: f64, col: Rgba) {
        let r = s * 0.42;
        match kind {
            "gear" => {
                self.stroke_circle(cx, cy, r * 0.68, 1.8, col);
                for k in 0..8 {
                    let a = k as f64 * PI / 4.0;
                    self.line(
                        cx + a.cos() * r * 0.75,
                        cy + a.sin() * r * 0.75,
                        cx + a.cos() * r * 1.1,
                        cy + a.sin() * r * 1.1,
                        1.8,
                        col,
                    );
                }
            }
            "bell" => {
                self.fill_rounded_rect(cx - r * 0.65, cy - r * 0.45, r * 1.3, r * 1.05, r * 0.55, col);
                self.fill_rounded_rect(cx - r * 0.9, cy - r * 0.58, r * 1.8, r * 0.25, 1.2, col);
                self.fill_circle(cx, cy - r * 0.8, r * 0.22, col);
            }
            "weather" => {
                self.draw_weather_icon(cx, cy, s * 0.95, 2, true, col, col, col);
            }
            "cpu" => {
                self.stroke_rounded_rect(cx - r * 0.68, cy - r * 0.68, r * 1.36, r * 1.36, 2.2, 1.5, col);
                self.fill_rounded_rect(cx - r * 0.34, cy - r * 0.34, r * 0.68, r * 0.68, 1.0, col);
                for d in [-0.38, 0.0, 0.38] {
                    self.line(cx + d * r, cy + r * 0.72, cx + d * r, cy + r * 1.05, 1.3, col);
                    self.line(cx + d * r, cy - r * 0.72, cx + d * r, cy - r * 1.05, 1.3, col);
                    self.line(cx + r * 0.72, cy + d * r, cx + r * 1.05, cy + d * r, 1.3, col);
                    self.line(cx - r * 0.72, cy + d * r, cx - r * 1.05, cy + d * r, 1.3, col);
                }
            }
            "memory" => {
                self.stroke_rounded_rect(cx - r * 0.95, cy - r * 0.48, r * 1.9, r * 0.96, 1.8, 1.4, col);
                for d in [-0.55, -0.18, 0.18, 0.55] {
                    self.fill_rect(cx + d * r - 1.2, cy - r * 0.25, 2.4, r * 0.5, col);
                }
            }
            "disks" => {
                for dy in [-0.55, 0.0, 0.55] {
                    self.stroke_rounded_rect(cx - r * 0.85, cy + dy * r - 2.2, r * 1.7, 4.4, 1.5, 1.3, col);
                }
            }
            "network" => {
                self.line(cx - r * 0.35, cy - r * 0.7, cx - r * 0.35, cy + r * 0.75, 1.7, col);
                self.line(cx - r * 0.7, cy + r * 0.35, cx - r * 0.35, cy + r * 0.75, 1.7, col);
                self.line(cx, cy + r * 0.35, cx - r * 0.35, cy + r * 0.75, 1.7, col);
                self.line(cx + r * 0.4, cy + r * 0.7, cx + r * 0.4, cy - r * 0.75, 1.7, col);
                self.line(cx + r * 0.05, cy - r * 0.35, cx + r * 0.4, cy - r * 0.75, 1.7, col);
                self.line(cx + r * 0.75, cy - r * 0.35, cx + r * 0.4, cy - r * 0.75, 1.7, col);
            }
            "sensors" => {
                self.fill_circle(cx, cy, r * 0.24, col);
                for k in 0..4 {
                    let a = k as f64 * PI * 0.5 + 0.4;
                    self.fill_circle(cx + a.cos() * r * 0.55, cy + a.sin() * r * 0.55, r * 0.34, col);
                }
            }
            "battery" => {
                self.line(cx + r * 0.15, cy + r * 0.9, cx - r * 0.45, cy + r * 0.05, 1.9, col);
                self.line(cx - r * 0.45, cy + r * 0.05, cx + r * 0.35, cy + r * 0.05, 1.9, col);
                self.line(cx + r * 0.35, cy + r * 0.05, cx - r * 0.15, cy - r * 0.9, 1.9, col);
            }
            "time" => {
                self.stroke_circle(cx, cy, r * 0.85, 1.6, col);
                self.line(cx, cy, cx, cy + r * 0.52, 1.5, col);
                self.line(cx, cy, cx + r * 0.42, cy - r * 0.18, 1.5, col);
            }
            "astronomy" => {
                self.draw_planet_icon(cx, cy, r * 0.85, col);
            }
            "combined" => {
                self.stroke_circle(cx - r * 0.32, cy, r * 0.56, 1.6, col);
                self.stroke_circle(cx + r * 0.32, cy, r * 0.56, 1.6, col);
            }
            "activity" => {
                self.line(cx - r * 0.9, cy, cx - r * 0.4, cy, 1.5, col);
                self.line(cx - r * 0.4, cy, cx - r * 0.15, cy + r * 0.65, 1.5, col);
                self.line(cx - r * 0.15, cy + r * 0.65, cx + r * 0.18, cy - r * 0.6, 1.5, col);
                self.line(cx + r * 0.18, cy - r * 0.6, cx + r * 0.45, cy, 1.5, col);
                self.line(cx + r * 0.45, cy, cx + r * 0.9, cy, 1.5, col);
            }
            "terminal" => {
                self.stroke_rounded_rect(cx - r * 0.9, cy - r * 0.7, r * 1.8, r * 1.4, 2.2, 1.3, col);
                self.line(cx - r * 0.55, cy + r * 0.25, cx - r * 0.2, cy, 1.5, col);
                self.line(cx - r * 0.55, cy - r * 0.25, cx - r * 0.2, cy, 1.5, col);
                self.line(cx + r * 0.05, cy - r * 0.25, cx + r * 0.55, cy - r * 0.25, 1.5, col);
            }
            "theme" => {
                self.stroke_circle(cx, cy, r * 0.78, 1.5, col);
                self.draw_moon_phase(cx, cy, r * 0.65, 0.25, col, Rgba(0.0, 0.0, 0.0, 0.0));
            }
            _ => {
                self.fill_circle(cx, cy, r * 0.5, col);
            }
        }
    }

    pub fn draw_smooth_area_chart(
        &self,
        rect: CGRect,
        values: &[f64],
        max_val: f64,
        col: Rgba,
        fill_top_alpha: f64,
    ) {
        if values.is_empty() || max_val <= 0.0 {
            return;
        }
        let x0 = rect.origin.x;
        let y0 = rect.origin.y;
        let w = rect.size.width;
        let h = rect.size.height;
        let n = values.len();
        let pts: Vec<(f32, f32)> = if n == 1 {
            let v = (values[0] / max_val).clamp(0.0, 1.0);
            let gy = self.gy(y0 + v * h);
            vec![(x0 as f32, gy), ((x0 + w) as f32, gy)]
        } else {
            let step = w / (n - 1) as f64;
            values
                .iter()
                .enumerate()
                .map(|(i, &val)| {
                    let frac = (val / max_val).clamp(0.0, 1.0);
                    ((x0 + i as f64 * step) as f32, self.gy(y0 + frac * (h - 2.0) + 1.0))
                })
                .collect()
        };

        let gy_bot = self.gy(y0);
        let gy_top = self.gy(y0 + h);

        self.save();
        let clip_path = self.make_rounded_rect_path(x0, y0, w, h, 5.0);
        if !clip_path.is_null() {
            unsafe {
                GdipSetClipPath(self.gfx, clip_path, COMBINE_MODE_INTERSECT);
                GdipDeletePath(clip_path);
            }
        }

        unsafe {
            // Area fill path
            let mut fill_path: *mut GpPath = ptr::null_mut();
            let mut stroke_path: *mut GpPath = ptr::null_mut();
            if GdipCreatePath(FILL_MODE_ALTERNATE, &mut fill_path) == 0
                && GdipCreatePath(FILL_MODE_ALTERNATE, &mut stroke_path) == 0
                && !fill_path.is_null()
                && !stroke_path.is_null()
            {
                GdipAddPathLine(fill_path, pts[0].0, gy_bot, pts[0].0, pts[0].1);
                for i in 1..pts.len() {
                    GdipAddPathLine(fill_path, pts[i - 1].0, pts[i - 1].1, pts[i].0, pts[i].1);
                    GdipAddPathLine(stroke_path, pts[i - 1].0, pts[i - 1].1, pts[i].0, pts[i].1);
                }
                if let Some(&(lx, ly)) = pts.last() {
                    GdipAddPathLine(fill_path, lx, ly, lx, gy_bot);
                }
                GdipClosePathFigure(fill_path);

                let p1 = PointF { X: x0 as f32, Y: gy_top };
                let p2 = PointF { X: x0 as f32, Y: gy_bot };
                let mut brush: *mut GpLineGradient = ptr::null_mut();
                if GdipCreateLineBrush(
                    &p1,
                    &p2,
                    argb(col.with_alpha(fill_top_alpha)),
                    argb(col.with_alpha(0.02)),
                    WRAP_MODE_TILE_FLIP_XY,
                    &mut brush,
                ) == 0
                    && !brush.is_null()
                {
                    GdipFillPath(self.gfx, brush, fill_path);
                    GdipDeleteBrush(brush);
                }

                let mut pen: *mut GpPen = ptr::null_mut();
                if GdipCreatePen1(argb(col), 1.8, UNIT_PIXEL, &mut pen) == 0 && !pen.is_null() {
                    GdipSetPenLineCap197819(pen, LINE_CAP_ROUND, LINE_CAP_ROUND, 0);
                    GdipSetPenLineJoin(pen, LINE_JOIN_ROUND);
                    GdipDrawPath(self.gfx, pen, stroke_path);
                    GdipDeletePen(pen);
                }
                GdipDeletePath(fill_path);
                GdipDeletePath(stroke_path);
            }
        }
        self.restore();
    }

    pub fn draw_segmented_bar(
        &self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        track: Rgba,
        segments: &[(f64, Rgba)],
    ) {
        let r = h * 0.5;
        self.fill_rounded_rect(x, y, w, h, r, track);
        self.save();
        let clip_path = self.make_rounded_rect_path(x, y, w, h, r);
        if !clip_path.is_null() {
            unsafe {
                GdipSetClipPath(self.gfx, clip_path, COMBINE_MODE_INTERSECT);
                GdipDeletePath(clip_path);
            }
        }
        let mut cur_x = x;
        for &(frac, col) in segments {
            let sw = (frac.clamp(0.0, 1.0) * w).min(x + w - cur_x);
            if sw > 0.5 {
                self.fill_rect(cur_x, y, sw, h, col);
                cur_x += sw;
            }
        }
        self.restore();
    }

    pub fn draw_moon_phase(&self, cx: f64, cy: f64, r: f64, phase: f64, lit: Rgba, dark: Rgba) {
        self.fill_circle(cx, cy, r, dark);
        let p = phase.rem_euclid(1.0);
        let steps = (r * 4.0).ceil() as i32;
        for i in -steps..=steps {
            let dy = (i as f64 / steps as f64) * r;
            let half_w = (r * r - dy * dy).max(0.0).sqrt();
            if half_w < 0.2 {
                continue;
            }
            let cos_phase = (2.0 * PI * p).cos();
            let term_x = half_w * cos_phase;
            let (lx, rx) = if p < 0.5 {
                (cx + term_x, cx + half_w)
            } else {
                (cx - half_w, cx - term_x)
            };
            if rx > lx {
                self.fill_rect(lx, cy + dy - 0.35, rx - lx, 0.75, lit);
            }
        }
        self.stroke_circle(cx, cy, r, 0.8, lit.with_alpha(0.45));
    }

    pub fn draw_weather_icon(
        &self,
        cx: f64,
        cy: f64,
        size: f64,
        wmo_code: i32,
        is_day: bool,
        sun_col: Rgba,
        cloud_col: Rgba,
        rain_col: Rgba,
    ) {
        let r = size * 0.28;
        match wmo_code {
            0 | 1 => {
                if is_day {
                    self.fill_circle(cx, cy, r, sun_col);
                    for k in 0..8 {
                        let ang = k as f64 * PI / 4.0;
                        let r1 = r * 1.35;
                        let r2 = r * 1.75;
                        self.line(
                            cx + ang.cos() * r1,
                            cy + ang.sin() * r1,
                            cx + ang.cos() * r2,
                            cy + ang.sin() * r2,
                            (size * 0.08).max(1.2),
                            sun_col,
                        );
                    }
                } else {
                    self.draw_moon_phase(cx, cy, r * 1.15, 0.28, sun_col, Rgba(0.1, 0.12, 0.18, 0.4));
                }
            }
            2 => {
                self.fill_circle(cx - r * 0.55, cy + r * 0.45, r * 0.75, sun_col);
                self.fill_circle(cx - r * 0.3, cy - r * 0.1, r * 0.72, cloud_col);
                self.fill_circle(cx + r * 0.45, cy - r * 0.15, r * 0.62, cloud_col);
                self.fill_rounded_rect(cx - r * 1.0, cy - r * 0.75, r * 2.1, r * 0.85, r * 0.4, cloud_col);
            }
            51..=67 | 80..=82 => {
                self.fill_circle(cx - r * 0.35, cy + r * 0.35, r * 0.7, cloud_col);
                self.fill_circle(cx + r * 0.4, cy + r * 0.3, r * 0.6, cloud_col);
                self.fill_rounded_rect(cx - r * 1.05, cy - r * 0.25, r * 2.1, r * 0.78, r * 0.38, cloud_col);
                for dx in [-0.55, 0.0, 0.55] {
                    self.line(
                        cx + dx * r,
                        cy - r * 0.45,
                        cx + (dx - 0.2) * r,
                        cy - r * 1.1,
                        (size * 0.08).max(1.2),
                        rain_col,
                    );
                }
            }
            95..=99 => {
                self.fill_circle(cx - r * 0.35, cy + r * 0.35, r * 0.7, cloud_col);
                self.fill_circle(cx + r * 0.4, cy + r * 0.3, r * 0.6, cloud_col);
                self.fill_rounded_rect(cx - r * 1.05, cy - r * 0.25, r * 2.1, r * 0.78, r * 0.38, cloud_col);
                self.line(cx + r * 0.1, cy - r * 0.3, cx - r * 0.25, cy - r * 0.85, 1.8, sun_col);
                self.line(cx - r * 0.25, cy - r * 0.85, cx + r * 0.2, cy - r * 0.85, 1.8, sun_col);
                self.line(cx + r * 0.2, cy - r * 0.85, cx - r * 0.1, cy - r * 1.35, 1.8, sun_col);
            }
            _ => {
                self.fill_circle(cx - r * 0.35, cy + r * 0.2, r * 0.72, cloud_col);
                self.fill_circle(cx + r * 0.42, cy + r * 0.12, r * 0.62, cloud_col);
                self.fill_rounded_rect(cx - r * 1.05, cy - r * 0.45, r * 2.15, r * 0.82, r * 0.4, cloud_col);
            }
        }
    }

    fn create_font(&self, family_name: &str, size: f64, bold: bool) -> (*mut GpFontFamily, *mut GpFont) {
        let wname = to_wide(family_name);
        let mut fam: *mut GpFontFamily = ptr::null_mut();
        let mut font: *mut GpFont = ptr::null_mut();
        let style = if bold { FONT_STYLE_BOLD } else { FONT_STYLE_REGULAR };
        unsafe {
            if GdipCreateFontFamilyFromName(wname.as_ptr(), ptr::null_mut(), &mut fam) != 0 || fam.is_null() {
                let fb = to_wide("Segoe UI");
                let _ = GdipCreateFontFamilyFromName(fb.as_ptr(), ptr::null_mut(), &mut fam);
            }
            if !fam.is_null() {
                let _ = GdipCreateFont(fam, (size * 1.02) as f32, style, UNIT_PIXEL, &mut font);
            }
        }
        (fam, font)
    }

    fn draw_text_impl(&self, text: &str, x: f64, y: f64, size: f64, mono: bool, bold: bool, c: Rgba) -> f64 {
        if text.is_empty() {
            return 0.0;
        }
        let fam_name = if mono { "Consolas" } else { "Segoe UI" };
        let (fam, font) = self.create_font(fam_name, size, bold);
        if font.is_null() {
            if !fam.is_null() {
                unsafe { GdipDeleteFontFamily(fam) };
            }
            return 0.0;
        }
        let wtext: Vec<u16> = text.encode_utf16().collect();
        let layout = RectF {
            X: x as f32,
            Y: (self.height - y - size * 0.96) as f32,
            Width: 2000.0,
            Height: (size * 2.0) as f32,
        };
        let mut bbox = RectF::default();
        unsafe {
            let _ = GdipMeasureString(
                self.gfx,
                wtext.as_ptr(),
                wtext.len() as i32,
                font,
                &layout,
                self.fmt,
                &mut bbox,
                ptr::null_mut(),
                ptr::null_mut(),
            );
            let mut brush: *mut GpSolidFill = ptr::null_mut();
            if GdipCreateSolidFill(argb(c), &mut brush) == 0 && !brush.is_null() {
                let _ = GdipDrawString(
                    self.gfx,
                    wtext.as_ptr(),
                    wtext.len() as i32,
                    font,
                    &layout,
                    self.fmt,
                    brush,
                );
                GdipDeleteBrush(brush);
            }
            GdipDeleteFont(font);
            if !fam.is_null() {
                GdipDeleteFontFamily(fam);
            }
        }
        bbox.Width as f64
    }

    pub fn draw_text(&self, text: &str, x: f64, y: f64, size: f64, bold: bool, c: Rgba) -> f64 {
        self.draw_text_impl(text, x, y, size, false, bold, c)
    }

    pub fn draw_text_semibold(&self, text: &str, x: f64, y: f64, size: f64, c: Rgba) -> f64 {
        self.draw_text_impl(text, x, y, size, false, true, c)
    }

    pub fn draw_mono(&self, text: &str, x: f64, y: f64, size: f64, bold: bool, c: Rgba) -> f64 {
        self.draw_text_impl(text, x, y, size, true, bold, c)
    }

    pub fn draw_text_right(
        &self,
        text: &str,
        right_x: f64,
        y: f64,
        size: f64,
        mono: bool,
        bold: bool,
        c: Rgba,
    ) {
        let w = self.measure_text(text, size, mono, bold);
        if mono {
            self.draw_mono(text, right_x - w, y, size, bold, c);
        } else {
            self.draw_text(text, right_x - w, y, size, bold, c);
        }
    }

    pub fn draw_text_center(
        &self,
        text: &str,
        center_x: f64,
        y: f64,
        size: f64,
        mono: bool,
        bold: bool,
        c: Rgba,
    ) {
        let w = self.measure_text(text, size, mono, bold);
        if mono {
            self.draw_mono(text, center_x - w * 0.5, y, size, bold, c);
        } else {
            self.draw_text(text, center_x - w * 0.5, y, size, bold, c);
        }
    }

    pub fn measure_text(&self, text: &str, size: f64, mono: bool, bold: bool) -> f64 {
        if text.is_empty() {
            return 0.0;
        }
        let fam_name = if mono { "Consolas" } else { "Segoe UI" };
        let (fam, font) = self.create_font(fam_name, size, bold);
        if font.is_null() {
            if !fam.is_null() {
                unsafe { GdipDeleteFontFamily(fam) };
            }
            return text.len() as f64 * size * 0.55;
        }
        let wtext: Vec<u16> = text.encode_utf16().collect();
        let layout = RectF {
            X: 0.0,
            Y: 0.0,
            Width: 4000.0,
            Height: (size * 2.0) as f32,
        };
        let mut bbox = RectF::default();
        unsafe {
            let _ = GdipMeasureString(
                self.gfx,
                wtext.as_ptr(),
                wtext.len() as i32,
                font,
                &layout,
                self.fmt,
                &mut bbox,
                ptr::null_mut(),
                ptr::null_mut(),
            );
            GdipDeleteFont(font);
            if !fam.is_null() {
                GdipDeleteFontFamily(fam);
            }
        }
        bbox.Width as f64
    }

    /// Draws a smooth translucent cubic Bézier Sankey ribbon connecting
    /// `(x0, y0_bot..y0_top)` on the left to `(x1, y1_bot..y1_top)` on the right.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_sankey_ribbon(
        &self,
        x0: f64,
        y0_top: f64,
        y0_bot: f64,
        x1: f64,
        y1_top: f64,
        y1_bot: f64,
        color: Rgba,
    ) {
        let mx = ((x0 + x1) * 0.5) as f32;
        let x0f = x0 as f32;
        let x1f = x1 as f32;
        let y0t = self.gy(y0_top);
        let y0b = self.gy(y0_bot);
        let y1t = self.gy(y1_top);
        let y1b = self.gy(y1_bot);
        let fill = color.with_alpha((color.3 * 0.42).clamp(0.14, 0.72));
        let edge = color.with_alpha((color.3 * 0.82).clamp(0.30, 0.92));

        unsafe {
            let mut path: *mut GpPath = ptr::null_mut();
            if GdipCreatePath(FILL_MODE_ALTERNATE, &mut path) == 0 && !path.is_null() {
                GdipAddPathBezier(path, x0f, y0t, mx, y0t, mx, y1t, x1f, y1t);
                GdipAddPathLine(path, x1f, y1t, x1f, y1b);
                GdipAddPathBezier(path, x1f, y1b, mx, y1b, mx, y0b, x0f, y0b);
                GdipClosePathFigure(path);

                let mut brush: *mut GpSolidFill = ptr::null_mut();
                if GdipCreateSolidFill(argb(fill), &mut brush) == 0 && !brush.is_null() {
                    GdipFillPath(self.gfx, brush.cast(), path);
                    GdipDeleteBrush(brush.cast());
                }
                GdipDeletePath(path);
            }

            let mut edge_path: *mut GpPath = ptr::null_mut();
            if GdipCreatePath(FILL_MODE_ALTERNATE, &mut edge_path) == 0 && !edge_path.is_null() {
                GdipAddPathBezier(edge_path, x0f, y0t, mx, y0t, mx, y1t, x1f, y1t);
                let mut pen: *mut GpPen = ptr::null_mut();
                if GdipCreatePen1(argb(edge), 0.85, UNIT_PIXEL, &mut pen) == 0 && !pen.is_null() {
                    GdipDrawPath(self.gfx, pen, edge_path);
                    GdipDeletePen(pen);
                }
                GdipDeletePath(edge_path);
            }
        }
    }

    pub fn clip_rounded_rect(&self, x: f64, y: f64, w: f64, h: f64, r: f64) {
        let clip_path = self.make_rounded_rect_path(x, y, w, h, r);
        if !clip_path.is_null() {
            unsafe {
                GdipSetClipPath(self.gfx, clip_path, COMBINE_MODE_INTERSECT);
                GdipDeletePath(clip_path);
            }
        }
    }

    pub fn fill_stroke_polygon(&self, pts: &[(f64, f64)], fill: Rgba, stroke: Rgba, stroke_w: f64) {
        if pts.len() < 3 {
            return;
        }
        unsafe {
            let mut path: *mut GpPath = ptr::null_mut();
            if GdipCreatePath(FILL_MODE_ALTERNATE, &mut path) != 0 || path.is_null() {
                return;
            }
            for w in pts.windows(2) {
                GdipAddPathLine(
                    path,
                    w[0].0 as f32,
                    self.gy(w[0].1),
                    w[1].0 as f32,
                    self.gy(w[1].1),
                );
            }
            GdipClosePathFigure(path);

            let mut brush: *mut GpSolidFill = ptr::null_mut();
            if GdipCreateSolidFill(argb(fill), &mut brush) == 0 && !brush.is_null() {
                GdipFillPath(self.gfx, brush.cast(), path);
                GdipDeleteBrush(brush.cast());
            }
            if stroke_w > 0.0 && stroke.3 > 0.0 {
                let mut pen: *mut GpPen = ptr::null_mut();
                if GdipCreatePen1(argb(stroke), stroke_w as f32, UNIT_PIXEL, &mut pen) == 0 && !pen.is_null() {
                    GdipSetPenLineJoin(pen, LINE_JOIN_ROUND);
                    GdipDrawPath(self.gfx, pen, path);
                    GdipDeletePen(pen);
                }
            }
            GdipDeletePath(path);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn stroke_quad_curve(
        &self,
        x0: f64,
        y0: f64,
        cx: f64,
        cy: f64,
        x1: f64,
        y1: f64,
        lw: f64,
        color: Rgba,
    ) {
        // Elevate quadratic Bézier (p0, pc, p1) to exact cubic Bézier for GDI+
        let cp1x = (x0 + (2.0 / 3.0) * (cx - x0)) as f32;
        let cp1y = self.gy(y0 + (2.0 / 3.0) * (cy - y0));
        let cp2x = (x1 + (2.0 / 3.0) * (cx - x1)) as f32;
        let cp2y = self.gy(y1 + (2.0 / 3.0) * (cy - y1));
        unsafe {
            let mut path: *mut GpPath = ptr::null_mut();
            if GdipCreatePath(FILL_MODE_ALTERNATE, &mut path) == 0 && !path.is_null() {
                GdipAddPathBezier(
                    path,
                    x0 as f32,
                    self.gy(y0),
                    cp1x,
                    cp1y,
                    cp2x,
                    cp2y,
                    x1 as f32,
                    self.gy(y1),
                );
                let mut pen: *mut GpPen = ptr::null_mut();
                if GdipCreatePen1(argb(color), lw as f32, UNIT_PIXEL, &mut pen) == 0 && !pen.is_null() {
                    GdipSetPenLineCap197819(pen, LINE_CAP_ROUND, LINE_CAP_ROUND, 0);
                    GdipDrawPath(self.gfx, pen, path);
                    GdipDeletePen(pen);
                }
                GdipDeletePath(path);
            }
        }
    }

    pub fn finish(mut self) -> Option<OwnedCgImage> {
        unsafe {
            if !self.fmt.is_null() {
                GdipDeleteStringFormat(self.fmt);
                self.fmt = ptr::null_mut();
            }
            if !self.gfx.is_null() {
                GdipDeleteGraphics(self.gfx);
                self.gfx = ptr::null_mut();
            }
            if !self.bitmap.is_null() {
                GdipDisposeImage(self.bitmap);
                self.bitmap = ptr::null_mut();
            }
        }
        let bgra = std::mem::take(&mut self.pixels).into_vec();
        Some(OwnedCgImage {
            width_px: self.width_px,
            height_px: self.height_px,
            logical_size: CGSize {
                width: self.width,
                height: self.height,
            },
            bgra,
        })
    }
}

#[inline]
fn pen_or_gfx(g: *mut GpGraphics) -> *mut GpGraphics {
    g
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            if !self.fmt.is_null() {
                GdipDeleteStringFormat(self.fmt);
            }
            if !self.gfx.is_null() {
                GdipDeleteGraphics(self.gfx);
            }
            if !self.bitmap.is_null() {
                GdipDisposeImage(self.bitmap);
            }
        }
    }
}
