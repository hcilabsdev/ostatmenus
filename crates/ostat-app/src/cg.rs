#![allow(non_camel_case_types, non_upper_case_globals, dead_code)]

use std::f64::consts::PI;
use std::ffi::c_void;
use std::path::Path;
use std::ptr;

use objc2::{Encode, Encoding, RefEncode};
use ostat_core::sys::cf::{
    cf_string, kCFAllocatorDefault, kCFTypeDictionaryKeyCallBacks, kCFTypeDictionaryValueCallBacks,
    CFDictionaryCreateMutable, CFDictionaryRef, CFDictionarySetValue, CFStringRef, CfRef,
};

use crate::theme::Rgba;

pub type CGFloat = f64;
pub type CGContextRef = *mut c_void;
pub type CGColorSpaceRef = *mut c_void;
pub type CGImageRef = *mut c_void;
pub type CGColorRef = *mut c_void;
pub type CGGradientRef = *mut c_void;
pub type CTFontRef = *const c_void;
pub type CTLineRef = *const c_void;
pub type CFAttributedStringRef = *const c_void;
pub type CFURLRef = *const c_void;
pub type CGImageDestinationRef = *mut c_void;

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

unsafe impl Encode for CGPoint {
    const ENCODING: Encoding = Encoding::Struct("CGPoint", &[CGFloat::ENCODING, CGFloat::ENCODING]);
}
unsafe impl RefEncode for CGPoint {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Self::ENCODING);
}
unsafe impl Encode for CGSize {
    const ENCODING: Encoding = Encoding::Struct("CGSize", &[CGFloat::ENCODING, CGFloat::ENCODING]);
}
unsafe impl RefEncode for CGSize {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Self::ENCODING);
}
unsafe impl Encode for CGRect {
    const ENCODING: Encoding = Encoding::Struct("CGRect", &[CGPoint::ENCODING, CGSize::ENCODING]);
}
unsafe impl RefEncode for CGRect {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Self::ENCODING);
}

const kCGImageAlphaPremultipliedLast: u32 = 1;
const kCGBitmapByteOrder32Big: u32 = 4 << 12;
const kCGLineCapRound: i32 = 1;
const kCGLineJoinRound: i32 = 1;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGColorSpaceCreateDeviceRGB() -> CGColorSpaceRef;
    fn CGColorSpaceRelease(space: CGColorSpaceRef);
    fn CGColorCreate(space: CGColorSpaceRef, components: *const CGFloat) -> CGColorRef;
    fn CGColorRelease(color: CGColorRef);
    fn CGGradientCreateWithColorComponents(
        space: CGColorSpaceRef,
        components: *const CGFloat,
        locations: *const CGFloat,
        count: usize,
    ) -> CGGradientRef;
    fn CGGradientRelease(gradient: CGGradientRef);
    fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits_per_component: usize,
        bytes_per_row: usize,
        space: CGColorSpaceRef,
        bitmap_info: u32,
    ) -> CGContextRef;
    fn CGBitmapContextCreateImage(ctx: CGContextRef) -> CGImageRef;
    fn CGContextRelease(ctx: CGContextRef);
    pub fn CGImageRelease(image: CGImageRef);

    fn CGContextSaveGState(ctx: CGContextRef);
    fn CGContextRestoreGState(ctx: CGContextRef);
    fn CGContextClip(ctx: CGContextRef);
    fn CGContextClipToRect(ctx: CGContextRef, rect: CGRect);
    fn CGContextScaleCTM(ctx: CGContextRef, sx: CGFloat, sy: CGFloat);
    fn CGContextSetAllowsAntialiasing(ctx: CGContextRef, allows: bool);
    fn CGContextSetShouldAntialias(ctx: CGContextRef, should: bool);
    fn CGContextSetAllowsFontSmoothing(ctx: CGContextRef, allows: bool);
    fn CGContextSetShouldSmoothFonts(ctx: CGContextRef, should: bool);
    fn CGContextSetRGBFillColor(ctx: CGContextRef, r: CGFloat, g: CGFloat, b: CGFloat, a: CGFloat);
    fn CGContextSetRGBStrokeColor(ctx: CGContextRef, r: CGFloat, g: CGFloat, b: CGFloat, a: CGFloat);
    fn CGContextSetLineWidth(ctx: CGContextRef, width: CGFloat);
    fn CGContextSetLineCap(ctx: CGContextRef, cap: i32);
    fn CGContextSetLineJoin(ctx: CGContextRef, join: i32);
    fn CGContextFillRect(ctx: CGContextRef, rect: CGRect);
    fn CGContextFillEllipseInRect(ctx: CGContextRef, rect: CGRect);
    fn CGContextStrokeEllipseInRect(ctx: CGContextRef, rect: CGRect);
    fn CGContextBeginPath(ctx: CGContextRef);
    fn CGContextMoveToPoint(ctx: CGContextRef, x: CGFloat, y: CGFloat);
    fn CGContextAddLineToPoint(ctx: CGContextRef, x: CGFloat, y: CGFloat);
    fn CGContextAddQuadCurveToPoint(
        ctx: CGContextRef,
        cpx: CGFloat,
        cpy: CGFloat,
        x: CGFloat,
        y: CGFloat,
    );
    fn CGContextAddCurveToPoint(
        ctx: CGContextRef,
        cp1x: CGFloat,
        cp1y: CGFloat,
        cp2x: CGFloat,
        cp2y: CGFloat,
        x: CGFloat,
        y: CGFloat,
    );
    fn CGContextAddArc(
        ctx: CGContextRef,
        x: CGFloat,
        y: CGFloat,
        radius: CGFloat,
        start_angle: CGFloat,
        end_angle: CGFloat,
        clockwise: i32,
    );
    fn CGContextAddArcToPoint(
        ctx: CGContextRef,
        x1: CGFloat,
        y1: CGFloat,
        x2: CGFloat,
        y2: CGFloat,
        radius: CGFloat,
    );
    fn CGContextClosePath(ctx: CGContextRef);
    fn CGContextFillPath(ctx: CGContextRef);
    fn CGContextStrokePath(ctx: CGContextRef);
    fn CGContextDrawLinearGradient(
        ctx: CGContextRef,
        gradient: CGGradientRef,
        start_point: CGPoint,
        end_point: CGPoint,
        options: u32,
    );
    fn CGContextSetTextPosition(ctx: CGContextRef, x: CGFloat, y: CGFloat);
}

#[link(name = "CoreText", kind = "framework")]
extern "C" {
    static kCTFontAttributeName: CFStringRef;
    static kCTForegroundColorAttributeName: CFStringRef;

    fn CTFontCreateWithName(name: CFStringRef, size: CGFloat, matrix: *const c_void) -> CTFontRef;
    fn CTLineCreateWithAttributedString(attr_str: CFAttributedStringRef) -> CTLineRef;
    fn CTLineDraw(line: CTLineRef, ctx: CGContextRef);
    fn CTLineGetTypographicBounds(
        line: CTLineRef,
        ascent: *mut CGFloat,
        descent: *mut CGFloat,
        leading: *mut CGFloat,
    ) -> f64;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFAttributedStringCreate(
        alloc: *const c_void,
        str_ref: CFStringRef,
        attributes: CFDictionaryRef,
    ) -> CFAttributedStringRef;
    fn CFURLCreateWithFileSystemPath(
        alloc: *const c_void,
        file_path: CFStringRef,
        path_style: isize,
        is_directory: bool,
    ) -> CFURLRef;
}

#[link(name = "ImageIO", kind = "framework")]
extern "C" {
    fn CGImageDestinationCreateWithURL(
        url: CFURLRef,
        r#type: CFStringRef,
        count: usize,
        options: CFDictionaryRef,
    ) -> CGImageDestinationRef;
    fn CGImageDestinationAddImage(
        idst: CGImageDestinationRef,
        image: CGImageRef,
        properties: CFDictionaryRef,
    );
    fn CGImageDestinationFinalize(idst: CGImageDestinationRef) -> bool;
}

pub struct OwnedCgImage {
    pub ptr: CGImageRef,
    pub logical_size: CGSize,
}

impl OwnedCgImage {
    pub fn save_png(&self, path: &Path) -> Result<(), String> {
        if let Some(p) = path.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let path_str = path.to_string_lossy();
        let cf_path = cf_string(&path_str).ok_or("bad path")?;
        let cf_png = cf_string("public.png").ok_or("bad uti")?;
        unsafe {
            let url_raw = CFURLCreateWithFileSystemPath(
                kCFAllocatorDefault,
                cf_path.as_ptr(),
                0, // kCFURLPOSIXPathStyle
                false,
            );
            let url = CfRef::from_owned(url_raw).ok_or("CFURL failed")?;
            let dest_raw = CGImageDestinationCreateWithURL(
                url.as_ptr(),
                cf_png.as_ptr(),
                1,
                ptr::null(),
            );
            let dest = CfRef::from_owned(dest_raw.cast::<c_void>()).ok_or("dest failed")?;
            CGImageDestinationAddImage(dest.as_ptr() as CGImageDestinationRef, self.ptr, ptr::null());
            if CGImageDestinationFinalize(dest.as_ptr() as CGImageDestinationRef) {
                Ok(())
            } else {
                Err("CGImageDestinationFinalize failed".to_string())
            }
        }
    }
}

impl Drop for OwnedCgImage {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe { CGImageRelease(self.ptr) };
        }
    }
}

pub struct Canvas {
    ctx: CGContextRef,
    space: CGColorSpaceRef,
    pub width: f64,
    pub height: f64,
}

impl Canvas {
    pub fn new(width: f64, height: f64, scale: f64) -> Option<Self> {
        let px_w = (width * scale).ceil().max(1.0) as usize;
        let px_h = (height * scale).ceil().max(1.0) as usize;
        unsafe {
            let space = CGColorSpaceCreateDeviceRGB();
            if space.is_null() {
                return None;
            }
            let ctx = CGBitmapContextCreate(
                ptr::null_mut(),
                px_w,
                px_h,
                8,
                px_w * 4,
                space,
                kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big,
            );
            if ctx.is_null() {
                CGColorSpaceRelease(space);
                return None;
            }
            CGContextScaleCTM(ctx, scale, scale);
            CGContextSetAllowsAntialiasing(ctx, true);
            CGContextSetShouldAntialias(ctx, true);
            CGContextSetAllowsFontSmoothing(ctx, true);
            CGContextSetShouldSmoothFonts(ctx, true);
            Some(Self {
                ctx,
                space,
                width,
                height,
            })
        }
    }

    pub fn save(&self) {
        unsafe { CGContextSaveGState(self.ctx) };
    }

    pub fn restore(&self) {
        unsafe { CGContextRestoreGState(self.ctx) };
    }

    pub fn clip_rect(&self, rect: CGRect) {
        unsafe { CGContextClipToRect(self.ctx, rect) };
    }

    pub fn draw_wifi_icon(&self, cx: f64, cy: f64, scale: f64, col: Rgba) {
        self.fill_circle(cx, cy - scale * 0.42, (scale * 0.12).max(1.2), col);
        for &r_frac in &[0.38, 0.68, 0.96] {
            let r = scale * r_frac;
            unsafe {
                CGContextSaveGState(self.ctx);
                CGContextSetRGBStrokeColor(self.ctx, col.0, col.1, col.2, col.3);
                CGContextSetLineWidth(self.ctx, (scale * 0.12).max(1.15));
                CGContextSetLineCap(self.ctx, kCGLineCapRound);
                CGContextBeginPath(self.ctx);
                CGContextAddArc(
                    self.ctx,
                    cx,
                    cy - scale * 0.42,
                    r,
                    PI * 0.28,
                    PI * 0.72,
                    0,
                );
                CGContextStrokePath(self.ctx);
                CGContextRestoreGState(self.ctx);
            }
        }
    }

    pub fn draw_image(&self, img: &OwnedCgImage, rect: CGRect) {
        extern "C" {
            fn CGContextDrawImage(ctx: CGContextRef, rect: CGRect, image: CGImageRef);
        }
        unsafe {
            CGContextDrawImage(self.ctx, rect, img.ptr);
        }
    }

    pub fn fill_rect(&self, x: f64, y: f64, w: f64, h: f64, c: Rgba) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        unsafe {
            CGContextSetRGBFillColor(self.ctx, c.0, c.1, c.2, c.3);
            CGContextFillRect(self.ctx, CGRect::new(x, y, w, h));
        }
    }

    pub fn fill_circle(&self, cx: f64, cy: f64, r: f64, c: Rgba) {
        unsafe {
            CGContextSetRGBFillColor(self.ctx, c.0, c.1, c.2, c.3);
            CGContextFillEllipseInRect(self.ctx, CGRect::new(cx - r, cy - r, r * 2.0, r * 2.0));
        }
    }

    pub fn stroke_circle(&self, cx: f64, cy: f64, r: f64, lw: f64, c: Rgba) {
        unsafe {
            CGContextSetRGBStrokeColor(self.ctx, c.0, c.1, c.2, c.3);
            CGContextSetLineWidth(self.ctx, lw);
            CGContextStrokeEllipseInRect(self.ctx, CGRect::new(cx - r, cy - r, r * 2.0, r * 2.0));
        }
    }

    fn add_rounded_rect_path(&self, x: f64, y: f64, w: f64, h: f64, r: f64) {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        unsafe {
            CGContextBeginPath(self.ctx);
            CGContextMoveToPoint(self.ctx, x + r, y);
            CGContextAddArcToPoint(self.ctx, x + w, y, x + w, y + h, r);
            CGContextAddArcToPoint(self.ctx, x + w, y + h, x, y + h, r);
            CGContextAddArcToPoint(self.ctx, x, y + h, x, y, r);
            CGContextAddArcToPoint(self.ctx, x, y, x + w, y, r);
            CGContextClosePath(self.ctx);
        }
    }

    pub fn fill_rounded_rect(&self, x: f64, y: f64, w: f64, h: f64, r: f64, c: Rgba) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        self.add_rounded_rect_path(x, y, w, h, r);
        unsafe {
            CGContextSetRGBFillColor(self.ctx, c.0, c.1, c.2, c.3);
            CGContextFillPath(self.ctx);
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
        unsafe {
            CGContextSaveGState(self.ctx);
            self.add_rounded_rect_path(x, y, w, h, r);
            CGContextClip(self.ctx);
            let comps = [
                top.0, top.1, top.2, top.3, bottom.0, bottom.1, bottom.2, bottom.3,
            ];
            let locs = [0.0f64, 1.0f64];
            let grad = CGGradientCreateWithColorComponents(
                self.space,
                comps.as_ptr(),
                locs.as_ptr(),
                2,
            );
            if !grad.is_null() {
                CGContextDrawLinearGradient(
                    self.ctx,
                    grad,
                    CGPoint { x, y: y + h },
                    CGPoint { x, y },
                    0,
                );
                CGGradientRelease(grad);
            }
            CGContextRestoreGState(self.ctx);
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
        unsafe {
            CGContextSaveGState(self.ctx);
            self.add_rounded_rect_path(x, y, w, h, r);
            CGContextClip(self.ctx);
            let comps = [
                left.0, left.1, left.2, left.3, right.0, right.1, right.2, right.3,
            ];
            let locs = [0.0f64, 1.0f64];
            let grad = CGGradientCreateWithColorComponents(
                self.space,
                comps.as_ptr(),
                locs.as_ptr(),
                2,
            );
            if !grad.is_null() {
                CGContextDrawLinearGradient(
                    self.ctx,
                    grad,
                    CGPoint { x, y },
                    CGPoint { x: x + w, y },
                    0,
                );
                CGGradientRelease(grad);
            }
            CGContextRestoreGState(self.ctx);
        }
    }

    pub fn stroke_rounded_rect(&self, x: f64, y: f64, w: f64, h: f64, r: f64, lw: f64, c: Rgba) {
        self.add_rounded_rect_path(x, y, w, h, r);
        unsafe {
            CGContextSetRGBStrokeColor(self.ctx, c.0, c.1, c.2, c.3);
            CGContextSetLineWidth(self.ctx, lw);
            CGContextStrokePath(self.ctx);
        }
    }

    /// Draws a Liquid Glass outer panel shell with gossamer sheen, refractive rim, and top specular arc.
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
        // Subtle vertical glass sheen wash over native NSGlassEffectView / NSVisualEffectView
        let top_sheen = if is_light {
            Rgba(1.0, 1.0, 1.0, (tint.3 + 0.14).min(0.45))
        } else {
            Rgba(
                (tint.0 + 0.10).min(1.0),
                (tint.1 + 0.12).min(1.0),
                (tint.2 + 0.18).min(1.0),
                (tint.3 + 0.08).min(0.62),
            )
        };
        self.fill_rounded_gradient_v(0.0, 0.0, w, h, r, top_sheen, tint);

        // Luminous top-edge glass caustic glow (subtle 28pt fade from top edge)
        let glow_top = Rgba(1.0, 1.0, 1.0, if is_light { 0.28 } else { 0.09 });
        let glow_bot = Rgba(1.0, 1.0, 1.0, 0.0);
        self.fill_rounded_gradient_v(1.0, h - 30.0, w - 2.0, 29.0, r - 1.0, glow_top, glow_bot);

        // Outer refractive rim + inner fine specular bevel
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

    /// Draws a Liquid Glass inner card with subtle translucent top-to-bottom glass sheen & specular rim.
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
            (bg.3 + 0.06).min(0.85),
        );
        self.fill_rounded_gradient_v(x, y, w, h, r, top_col, bg);
        self.stroke_rounded_rect(x + 0.4, y + 0.4, w - 0.8, h - 0.8, r, 0.85, border);
        // Luminous top specular highlight hairline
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
        unsafe {
            CGContextSetRGBStrokeColor(self.ctx, c.0, c.1, c.2, c.3);
            CGContextSetLineWidth(self.ctx, lw);
            CGContextSetLineCap(self.ctx, kCGLineCapRound);
            CGContextBeginPath(self.ctx);
            CGContextMoveToPoint(self.ctx, x1, y1);
            CGContextAddLineToPoint(self.ctx, x2, y2);
            CGContextStrokePath(self.ctx);
        }
    }

    /// Draws a smooth radial ring gauge (0.0..=1.0) starting from 12 o'clock clockwise.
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
        let start = PI * 0.5;
        let end = start - f * 2.0 * PI;
        unsafe {
            CGContextSetRGBStrokeColor(self.ctx, fill_col.0, fill_col.1, fill_col.2, fill_col.3);
            CGContextSetLineWidth(self.ctx, line_w);
            CGContextSetLineCap(self.ctx, kCGLineCapRound);
            CGContextBeginPath(self.ctx);
            CGContextAddArc(self.ctx, cx, cy, radius, start, end, 1);
            CGContextStrokePath(self.ctx);
        }
    }

    /// Draws a multi-segment circular ring gauge (e.g., Memory App + Wired + Compressed).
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
        let mut cursor = PI * 0.5;
        unsafe {
            CGContextSetLineWidth(self.ctx, line_w);
            CGContextSetLineCap(self.ctx, kCGLineCapRound);
            for &(frac, col) in segments {
                let f = frac.clamp(0.0, 1.0);
                if f <= 0.004 {
                    continue;
                }
                let next = cursor - f * 2.0 * PI;
                CGContextSetRGBStrokeColor(self.ctx, col.0, col.1, col.2, col.3);
                CGContextBeginPath(self.ctx);
                CGContextAddArc(self.ctx, cx, cy, radius, cursor, next, 1);
                CGContextStrokePath(self.ctx);
                cursor = next;
            }
        }
    }

    /// Draws a pie-wedge gauge inside a crisp thin circular outline (matching Memory menubar icon).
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
        let start = PI * 0.5;
        let end = start - f * 2.0 * PI;
        unsafe {
            CGContextSetRGBFillColor(self.ctx, fill_col.0, fill_col.1, fill_col.2, fill_col.3);
            CGContextBeginPath(self.ctx);
            CGContextMoveToPoint(self.ctx, cx, cy);
            CGContextAddArc(self.ctx, cx, cy, (radius - 1.6).max(1.0), start, end, 1);
            CGContextClosePath(self.ctx);
            CGContextFillPath(self.ctx);
        }
    }

    /// Draws an iStat-style 60-bar vertical stacked histogram (User blue bottom + System pink top).
    pub fn draw_stacked_histogram(
        &self,
        rect: CGRect,
        series: &[(f64, f64)],
        max_bars: usize,
        user_col: Rgba,
        sys_col: Rgba,
    ) {
        let bars = max_bars.max(1);
        let slot = rect.size.width / bars as f64;
        let bw = (slot - 1.2).max(1.4);
        let start = series.len().saturating_sub(bars);
        let offset = bars.saturating_sub(series.len());
        for (i, &(u, s)) in series.iter().skip(start).enumerate() {
            let x = rect.origin.x + (offset + i) as f64 * slot + 0.4;
            let uh = ((u / 100.0) * rect.size.height).clamp(0.0, rect.size.height);
            let sh = ((s / 100.0) * rect.size.height).clamp(0.0, rect.size.height - uh);
            if uh > 0.4 {
                self.fill_rounded_rect(x, rect.origin.y, bw, uh, 0.8, user_col);
            }
            if sh > 0.4 {
                self.fill_rounded_rect(x, rect.origin.y + uh, bw, sh, 0.8, sys_col);
            }
        }
    }

    /// Draws an iStat-style centered mirrored bidirectional waveform:
    /// `top_series` rises UP from midline in `top_col`, `bot_series` drops DOWN from midline in `bot_col`.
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
        let half_h = rect.size.height * 0.5 - 1.5;
        self.line(rect.origin.x, mid_y, rect.origin.x + rect.size.width, mid_y, 0.6, midline_col);
        if peak <= 0.0 || series.is_empty() {
            return;
        }
        let bars = max_bars.max(1);
        let slot = rect.size.width / bars as f64;
        let bw = (slot - 1.2).max(1.3);
        let start = series.len().saturating_sub(bars);
        let offset = bars.saturating_sub(series.len());
        for (i, &(top_v, bot_v)) in series.iter().skip(start).enumerate() {
            let x = rect.origin.x + (offset + i) as f64 * slot + 0.4;
            let th = ((top_v / peak) * half_h).clamp(0.0, half_h);
            let bh = ((bot_v / peak) * half_h).clamp(0.0, half_h);
            if th > 0.4 {
                self.fill_rounded_rect(x, mid_y + 0.4, bw, th, 0.8, top_col);
            }
            if bh > 0.4 {
                self.fill_rounded_rect(x, mid_y - 0.4 - bh, bw, bh, 0.8, bot_col);
            }
        }
    }

    /// Draws a crisp ringed Saturn planet icon for the Astronomy module.
    pub fn draw_planet_icon(&self, cx: f64, cy: f64, r: f64, col: Rgba) {
        self.fill_circle(cx, cy, r * 0.62, col);
        unsafe {
            CGContextSaveGState(self.ctx);
            CGContextSetRGBStrokeColor(self.ctx, col.0, col.1, col.2, col.3);
            CGContextSetLineWidth(self.ctx, (r * 0.18).max(1.2));
            CGContextBeginPath(self.ctx);
            CGContextMoveToPoint(self.ctx, cx - r * 1.25, cy - r * 0.45);
            CGContextAddQuadCurveToPoint(
                self.ctx,
                cx,
                cy - r * 0.95,
                cx + r * 1.25,
                cy + r * 0.45,
            );
            CGContextStrokePath(self.ctx);
            CGContextRestoreGState(self.ctx);
        }
    }

    /// Draws a deep-space procedural nebula & starfield banner for the Astronomy panel.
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
        unsafe {
            CGContextSaveGState(self.ctx);
            self.add_rounded_rect_path(x, y, w, h, 8.0);
            CGContextClip(self.ctx);
            // Soft nebula clouds
            self.fill_circle(x + w * 0.28, y + h * 0.42, h * 0.72, Rgba(0.64, 0.28, 0.56, 0.22));
            self.fill_circle(x + w * 0.58, y + h * 0.58, h * 0.85, Rgba(0.32, 0.48, 0.96, 0.20));
            self.fill_circle(x + w * 0.76, y + h * 0.35, h * 0.60, Rgba(0.86, 0.40, 0.62, 0.18));
            // Deterministic crisp stars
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
            CGContextRestoreGState(self.ctx);
        }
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

    /// Draws crisp vector icons for the 12-item Studio Settings icon rail & App Launcher dock.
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

    /// Draws a smooth curved area chart with vertical gradient fill and luminous top stroke.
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
        let pts: Vec<(f64, f64)> = if n == 1 {
            let v = (values[0] / max_val).clamp(0.0, 1.0);
            vec![(x0, y0 + v * h), (x0 + w, y0 + v * h)]
        } else {
            let step = w / (n - 1) as f64;
            values
                .iter()
                .enumerate()
                .map(|(i, &val)| {
                    let frac = (val / max_val).clamp(0.0, 1.0);
                    (x0 + i as f64 * step, y0 + frac * (h - 2.0) + 1.0)
                })
                .collect()
        };

        unsafe {
            // Gradient fill under smooth curve
            CGContextSaveGState(self.ctx);
            self.add_rounded_rect_path(x0, y0, w, h, 5.0);
            CGContextClip(self.ctx);

            CGContextBeginPath(self.ctx);
            CGContextMoveToPoint(self.ctx, pts[0].0, y0);
            CGContextAddLineToPoint(self.ctx, pts[0].0, pts[0].1);
            for i in 1..pts.len() {
                let mid_x = (pts[i - 1].0 + pts[i].0) * 0.5;
                let mid_y = (pts[i - 1].1 + pts[i].1) * 0.5;
                CGContextAddQuadCurveToPoint(self.ctx, pts[i - 1].0, pts[i - 1].1, mid_x, mid_y);
            }
            if let Some(&(lx, ly)) = pts.last() {
                CGContextAddLineToPoint(self.ctx, lx, ly);
                CGContextAddLineToPoint(self.ctx, lx, y0);
            }
            CGContextClosePath(self.ctx);
            CGContextClip(self.ctx);

            let comps = [
                col.0,
                col.1,
                col.2,
                fill_top_alpha,
                col.0,
                col.1,
                col.2,
                0.02,
            ];
            let locs = [0.0f64, 1.0f64];
            let grad = CGGradientCreateWithColorComponents(
                self.space,
                comps.as_ptr(),
                locs.as_ptr(),
                2,
            );
            if !grad.is_null() {
                CGContextDrawLinearGradient(
                    self.ctx,
                    grad,
                    CGPoint { x: x0, y: y0 + h },
                    CGPoint { x: x0, y: y0 },
                    0,
                );
                CGGradientRelease(grad);
            }
            CGContextRestoreGState(self.ctx);

            // Luminous top stroke
            CGContextSaveGState(self.ctx);
            self.add_rounded_rect_path(x0, y0, w, h, 5.0);
            CGContextClip(self.ctx);
            CGContextSetRGBStrokeColor(self.ctx, col.0, col.1, col.2, col.3);
            CGContextSetLineWidth(self.ctx, 1.8);
            CGContextSetLineJoin(self.ctx, kCGLineJoinRound);
            CGContextSetLineCap(self.ctx, kCGLineCapRound);
            CGContextBeginPath(self.ctx);
            CGContextMoveToPoint(self.ctx, pts[0].0, pts[0].1);
            for i in 1..pts.len() {
                let mid_x = (pts[i - 1].0 + pts[i].0) * 0.5;
                let mid_y = (pts[i - 1].1 + pts[i].1) * 0.5;
                CGContextAddQuadCurveToPoint(self.ctx, pts[i - 1].0, pts[i - 1].1, mid_x, mid_y);
            }
            if let Some(&(lx, ly)) = pts.last() {
                CGContextAddLineToPoint(self.ctx, lx, ly);
            }
            CGContextStrokePath(self.ctx);
            CGContextRestoreGState(self.ctx);
        }
    }

    /// Draws a rounded segmented horizontal pill bar.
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
        unsafe {
            CGContextSaveGState(self.ctx);
            self.add_rounded_rect_path(x, y, w, h, r);
            CGContextClip(self.ctx);
            let mut cur_x = x;
            for &(frac, col) in segments {
                let sw = (frac.clamp(0.0, 1.0) * w).min(x + w - cur_x);
                if sw > 0.5 {
                    self.fill_rect(cur_x, y, sw, h, col);
                    cur_x += sw;
                }
            }
            CGContextRestoreGState(self.ctx);
        }
    }

    /// Draws a realistic Moon Phase disc (phase 0.0 = New, 0.5 = Full).
    pub fn draw_moon_phase(&self, cx: f64, cy: f64, r: f64, phase: f64, lit: Rgba, dark: Rgba) {
        self.fill_circle(cx, cy, r, dark);
        let p = phase.rem_euclid(1.0);
        // Render lit portion using scanlines inside circle for exact astronomical terminator
        let steps = (r * 4.0).ceil() as i32;
        for i in -steps..=steps {
            let dy = (i as f64 / steps as f64) * r;
            let half_w = (r * r - dy * dy).max(0.0).sqrt();
            if half_w < 0.2 {
                continue;
            }
            let cos_phase = (2.0 * PI * p).cos(); // +1 at new, -1 at full
            let term_x = half_w * cos_phase;
            let (lx, rx) = if p < 0.5 {
                // Waxing: right side illuminated
                (cx + term_x, cx + half_w)
            } else {
                // Waning: left side illuminated
                (cx - half_w, cx - term_x)
            };
            if rx > lx {
                self.fill_rect(lx, cy + dy - 0.35, rx - lx, 0.75, lit);
            }
        }
        self.stroke_circle(cx, cy, r, 0.8, lit.with_alpha(0.45));
    }

    /// Draws crisp vector weather icons (Sun, Moon, Cloud, Rain, Snow, Storm).
    pub fn draw_weather_icon(&self, cx: f64, cy: f64, size: f64, wmo_code: i32, is_day: bool, sun_col: Rgba, cloud_col: Rgba, rain_col: Rgba) {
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
                // Partly cloudy
                self.fill_circle(cx - r * 0.55, cy + r * 0.45, r * 0.75, sun_col);
                self.fill_circle(cx - r * 0.3, cy - r * 0.1, r * 0.72, cloud_col);
                self.fill_circle(cx + r * 0.45, cy - r * 0.15, r * 0.62, cloud_col);
                self.fill_rounded_rect(cx - r * 1.0, cy - r * 0.75, r * 2.1, r * 0.85, r * 0.4, cloud_col);
            }
            51..=67 | 80..=82 => {
                // Rain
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
                // Thunderstorm
                self.fill_circle(cx - r * 0.35, cy + r * 0.35, r * 0.7, cloud_col);
                self.fill_circle(cx + r * 0.4, cy + r * 0.3, r * 0.6, cloud_col);
                self.fill_rounded_rect(cx - r * 1.05, cy - r * 0.25, r * 2.1, r * 0.78, r * 0.38, cloud_col);
                self.line(cx + r * 0.1, cy - r * 0.3, cx - r * 0.25, cy - r * 0.85, 1.8, sun_col);
                self.line(cx - r * 0.25, cy - r * 0.85, cx + r * 0.2, cy - r * 0.85, 1.8, sun_col);
                self.line(cx + r * 0.2, cy - r * 0.85, cx - r * 0.1, cy - r * 1.35, 1.8, sun_col);
            }
            _ => {
                // Overcast / cloud / snow
                self.fill_circle(cx - r * 0.35, cy + r * 0.2, r * 0.72, cloud_col);
                self.fill_circle(cx + r * 0.42, cy + r * 0.12, r * 0.62, cloud_col);
                self.fill_rounded_rect(cx - r * 1.05, cy - r * 0.45, r * 2.15, r * 0.82, r * 0.4, cloud_col);
            }
        }
    }

    pub fn draw_text(&self, text: &str, x: f64, y: f64, size: f64, bold: bool, c: Rgba) -> f64 {
        let font_name = if bold {
            "HelveticaNeue-Medium"
        } else {
            "HelveticaNeue"
        };
        self.draw_text_with_font(text, x, y, size, font_name, c)
    }

    pub fn draw_text_semibold(&self, text: &str, x: f64, y: f64, size: f64, c: Rgba) -> f64 {
        self.draw_text_with_font(text, x, y, size, "HelveticaNeue-Bold", c)
    }

    pub fn draw_mono(&self, text: &str, x: f64, y: f64, size: f64, bold: bool, c: Rgba) -> f64 {
        let font_name = if bold { "Menlo-Bold" } else { "Menlo-Regular" };
        self.draw_text_with_font(text, x, y, size, font_name, c)
    }

    fn draw_text_with_font(
        &self,
        text: &str,
        x: f64,
        y: f64,
        size: f64,
        font_name: &str,
        c: Rgba,
    ) -> f64 {
        let Some(cf_text) = cf_string(text) else {
            return 0.0;
        };
        let Some(cf_fname) = cf_string(font_name) else {
            return 0.0;
        };
        unsafe {
            let font_raw = CTFontCreateWithName(cf_fname.as_ptr(), size, ptr::null());
            let Some(font) = CfRef::from_owned(font_raw) else {
                return 0.0;
            };
            let comps = [c.0, c.1, c.2, c.3];
            let cg_color = CGColorCreate(self.space, comps.as_ptr());
            if cg_color.is_null() {
                return 0.0;
            }
            let attrs_raw = CFDictionaryCreateMutable(
                kCFAllocatorDefault,
                2,
                &kCFTypeDictionaryKeyCallBacks,
                &kCFTypeDictionaryValueCallBacks,
            );
            let Some(attrs) = CfRef::from_owned(attrs_raw.cast::<c_void>()) else {
                CGColorRelease(cg_color);
                return 0.0;
            };
            CFDictionarySetValue(attrs_raw, kCTFontAttributeName, font.as_ptr());
            CFDictionarySetValue(
                attrs_raw,
                kCTForegroundColorAttributeName,
                cg_color.cast::<c_void>(),
            );

            let attr_str_raw =
                CFAttributedStringCreate(kCFAllocatorDefault, cf_text.as_ptr(), attrs.as_ptr());
            let width = if let Some(attr_str) = CfRef::from_owned(attr_str_raw) {
                let line_raw = CTLineCreateWithAttributedString(attr_str.as_ptr());
                if let Some(line) = CfRef::from_owned(line_raw) {
                    CGContextSetTextPosition(self.ctx, x, y);
                    CTLineDraw(line.as_ptr(), self.ctx);
                    CTLineGetTypographicBounds(
                        line.as_ptr(),
                        ptr::null_mut(),
                        ptr::null_mut(),
                        ptr::null_mut(),
                    )
                } else {
                    0.0
                }
            } else {
                0.0
            };

            CGColorRelease(cg_color);
            width
        }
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
        let font_name = match (mono, bold) {
            (true, true) => "Menlo-Bold",
            (true, false) => "Menlo-Regular",
            (false, true) => "HelveticaNeue-Medium",
            (false, false) => "HelveticaNeue",
        };
        let Some(cf_text) = cf_string(text) else {
            return 0.0;
        };
        let Some(cf_fname) = cf_string(font_name) else {
            return 0.0;
        };
        unsafe {
            let font_raw = CTFontCreateWithName(cf_fname.as_ptr(), size, ptr::null());
            let Some(font) = CfRef::from_owned(font_raw) else {
                return 0.0;
            };
            let attrs_raw = CFDictionaryCreateMutable(
                kCFAllocatorDefault,
                1,
                &kCFTypeDictionaryKeyCallBacks,
                &kCFTypeDictionaryValueCallBacks,
            );
            let Some(attrs) = CfRef::from_owned(attrs_raw.cast::<c_void>()) else {
                return 0.0;
            };
            CFDictionarySetValue(attrs_raw, kCTFontAttributeName, font.as_ptr());
            let attr_str_raw =
                CFAttributedStringCreate(kCFAllocatorDefault, cf_text.as_ptr(), attrs.as_ptr());
            if let Some(attr_str) = CfRef::from_owned(attr_str_raw) {
                let line_raw = CTLineCreateWithAttributedString(attr_str.as_ptr());
                if let Some(line) = CfRef::from_owned(line_raw) {
                    return CTLineGetTypographicBounds(
                        line.as_ptr(),
                        ptr::null_mut(),
                        ptr::null_mut(),
                        ptr::null_mut(),
                    );
                }
            }
            0.0
        }
    }

    /// Draws a smooth translucent cubic Bézier Sankey ribbon connecting
    /// `(x0, y0_bot..y0_top)` on the left to `(x1, y1_bot..y1_top)` on the right,
    /// with a subtle specular top edge so splitting/merging flows gleam cleanly.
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
        let mx = (x0 + x1) * 0.5;
        let fill = color.with_alpha((color.3 * 0.42).clamp(0.14, 0.72));
        let edge = color.with_alpha((color.3 * 0.82).clamp(0.30, 0.92));
        unsafe {
            CGContextSaveGState(self.ctx);
            CGContextSetRGBFillColor(self.ctx, fill.0, fill.1, fill.2, fill.3);
            CGContextBeginPath(self.ctx);
            CGContextMoveToPoint(self.ctx, x0, y0_top);
            CGContextAddCurveToPoint(self.ctx, mx, y0_top, mx, y1_top, x1, y1_top);
            CGContextAddLineToPoint(self.ctx, x1, y1_bot);
            CGContextAddCurveToPoint(self.ctx, mx, y1_bot, mx, y0_bot, x0, y0_bot);
            CGContextClosePath(self.ctx);
            CGContextFillPath(self.ctx);

            CGContextSetRGBStrokeColor(self.ctx, edge.0, edge.1, edge.2, edge.3);
            CGContextSetLineWidth(self.ctx, 0.85);
            CGContextBeginPath(self.ctx);
            CGContextMoveToPoint(self.ctx, x0, y0_top);
            CGContextAddCurveToPoint(self.ctx, mx, y0_top, mx, y1_top, x1, y1_top);
            CGContextStrokePath(self.ctx);
            CGContextRestoreGState(self.ctx);
        }
    }

    pub fn clip_rounded_rect(&self, x: f64, y: f64, w: f64, h: f64, r: f64) {
        self.add_rounded_rect_path(x, y, w, h, r);
        unsafe { CGContextClip(self.ctx) };
    }

    pub fn fill_stroke_polygon(&self, pts: &[(f64, f64)], fill: Rgba, stroke: Rgba, stroke_w: f64) {
        if pts.len() < 3 {
            return;
        }
        unsafe {
            CGContextSaveGState(self.ctx);
            CGContextBeginPath(self.ctx);
            CGContextMoveToPoint(self.ctx, pts[0].0, pts[0].1);
            for &(px, py) in &pts[1..] {
                CGContextAddLineToPoint(self.ctx, px, py);
            }
            CGContextClosePath(self.ctx);
            CGContextSetRGBFillColor(self.ctx, fill.0, fill.1, fill.2, fill.3);
            CGContextFillPath(self.ctx);

            if stroke_w > 0.0 && stroke.3 > 0.0 {
                CGContextBeginPath(self.ctx);
                CGContextMoveToPoint(self.ctx, pts[0].0, pts[0].1);
                for &(px, py) in &pts[1..] {
                    CGContextAddLineToPoint(self.ctx, px, py);
                }
                CGContextClosePath(self.ctx);
                CGContextSetRGBStrokeColor(self.ctx, stroke.0, stroke.1, stroke.2, stroke.3);
                CGContextSetLineWidth(self.ctx, stroke_w);
                CGContextSetLineJoin(self.ctx, kCGLineJoinRound);
                CGContextStrokePath(self.ctx);
            }
            CGContextRestoreGState(self.ctx);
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
        unsafe {
            CGContextSaveGState(self.ctx);
            CGContextSetRGBStrokeColor(self.ctx, color.0, color.1, color.2, color.3);
            CGContextSetLineWidth(self.ctx, lw);
            CGContextSetLineCap(self.ctx, kCGLineCapRound);
            CGContextBeginPath(self.ctx);
            CGContextMoveToPoint(self.ctx, x0, y0);
            CGContextAddQuadCurveToPoint(self.ctx, cx, cy, x1, y1);
            CGContextStrokePath(self.ctx);
            CGContextRestoreGState(self.ctx);
        }
    }

    pub fn finish(self) -> Option<OwnedCgImage> {
        let img = unsafe { CGBitmapContextCreateImage(self.ctx) };
        if img.is_null() {
            None
        } else {
            Some(OwnedCgImage {
                ptr: img,
                logical_size: CGSize {
                    width: self.width,
                    height: self.height,
                },
            })
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            if !self.ctx.is_null() {
                CGContextRelease(self.ctx);
            }
            if !self.space.is_null() {
                CGColorSpaceRelease(self.space);
            }
        }
    }
}
