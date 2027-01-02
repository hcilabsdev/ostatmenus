#![cfg(target_os = "windows")]
#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals, dead_code)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use ostat_core::alerts::{AlertEngine, AlertEvent};
use ostat_core::{TelemetryCollector, TelemetrySnapshot};
use ostat_history::{HistoryRange, HistoryStore};

use crate::cg::{CGRect, Canvas, OwnedCgImage};
use crate::config::AppConfig;
use crate::panels::{
    render_detail_flyout, render_panel, DetailChartKind, HitRegion, HoverFlyoutRegion, PanelKind,
    PanelUiState, UiAction, FLYOUT_H, FLYOUT_W,
};
use crate::settings_ui::{
    active_module_id, render_settings_window, token_picker_max_scroll, SettingsUiState, SETTINGS_H,
    SETTINGS_W,
};
use crate::theme::{Rgba, ThemeId};
use crate::tokens::{draw_token, token_width};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// ---------------------------------------------------------------------------
// Native Win32 + DWM + Shell FFI (`raw-dylib`, zero SDK crates)
// ---------------------------------------------------------------------------

type HWND = *mut c_void;
type HINSTANCE = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type HBRUSH = *mut c_void;
type HMENU = *mut c_void;
type HDC = *mut c_void;
type HBITMAP = *mut c_void;
type HGDIOBJ = *mut c_void;
type HGLOBAL = *mut c_void;
type HMONITOR = *mut c_void;
type BOOL = i32;
type UINT = u32;
type DWORD = u32;
type WORD = u16;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;

type WNDPROC = unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT;

const WS_POPUP: DWORD = 0x8000_0000;
const WS_VISIBLE: DWORD = 0x1000_0000;
const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
const WS_EX_TOPMOST: DWORD = 0x0000_0008;
const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;
const WS_EX_LAYERED: DWORD = 0x0008_0000;
const WS_EX_NOACTIVATE: DWORD = 0x0800_0000;

const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;
const CS_DBLCLKS: UINT = 0x0008;

const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const SW_SHOWNOACTIVATE: i32 = 4;

const HWND_TOPMOST: HWND = -1isize as HWND;
const HWND_NOTOPMOST: HWND = -2isize as HWND;
const SWP_NOACTIVATE: UINT = 0x0010;
const SWP_SHOWWINDOW: UINT = 0x0040;
const SWP_NOSIZE: UINT = 0x0001;
const SWP_NOMOVE: UINT = 0x0002;
const SWP_NOZORDER: UINT = 0x0004;

const WM_DESTROY: UINT = 0x0002;
const WM_CLOSE: UINT = 0x0010;
const WM_ACTIVATE: UINT = 0x0006;
const WM_PAINT: UINT = 0x000F;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_COMMAND: UINT = 0x0111;
const WM_KEYDOWN: UINT = 0x0100;
const WM_TIMER: UINT = 0x0113;
const VK_ESCAPE: usize = 0x1B;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_RBUTTONUP: UINT = 0x0205;
const WM_MBUTTONUP: UINT = 0x0208;
const WM_MOUSEWHEEL: UINT = 0x020A;
const WM_MOUSELEAVE: UINT = 0x02A3;
const WM_DISPLAYCHANGE: UINT = 0x007E;
const WM_TRAYICON: UINT = 0x8001; // WM_APP + 1

const MK_CONTROL: usize = 0x0008;
const TME_LEAVE: DWORD = 0x0000_0002;
const IDC_ARROW: *const u16 = 32512usize as *const u16;

const ULW_ALPHA: DWORD = 0x0000_0002;
const AC_SRC_OVER: u8 = 0x00;
const AC_SRC_ALPHA: u8 = 0x01;
const SRCCOPY: DWORD = 0x00CC_0020;
const DIB_RGB_COLORS: UINT = 0;
const BI_RGB: DWORD = 0;

const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
const DWMWA_SYSTEMBACKDROP_TYPE: DWORD = 38;
const DWMWCP_ROUND: u32 = 2;
const DWMSBT_TRANSIENTWINDOW: u32 = 3; // Windows 11 Acrylic Liquid Glass

const NIM_ADD: DWORD = 0x0000_0000;
const NIM_DELETE: DWORD = 0x0000_0002;
const NIF_MESSAGE: UINT = 0x0000_0001;
const NIF_ICON: UINT = 0x0000_0002;
const NIF_TIP: UINT = 0x0000_0004;

const MF_STRING: UINT = 0x0000_0000;
const MF_SEPARATOR: UINT = 0x0000_0800;
const MF_CHECKED: UINT = 0x0000_0008;
const TPM_RIGHTBUTTON: UINT = 0x0002;
const TPM_BOTTOMALIGN: UINT = 0x0020;
const TPM_RETURNCMD: UINT = 0x0100;

const CF_UNICODETEXT: UINT = 13;
const GMEM_MOVEABLE: UINT = 0x0002;

const MONITOR_DEFAULTTONEAREST: DWORD = 2;

const IDM_SETTINGS: usize = 1001;
const IDM_TOGGLE_BAR: usize = 1002;
const IDM_DETACH: usize = 1003;
const IDM_THEME_NEXT: usize = 1004;
const IDM_LAUNCH_LOGIN: usize = 1005;
const IDM_RESET_BAR_POS: usize = 1006;
const IDM_QUIT: usize = 1099;

const TIMER_TICK: usize = 1;
const TIMER_BAR_KEEPTOP: usize = 2;
const TIMER_PROGRESS: usize = 3;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SIZE {
    cx: i32,
    cy: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct WNDCLASSEXW {
    cbSize: UINT,
    style: UINT,
    lpfnWndProc: Option<WNDPROC>,
    cbClsExtra: i32,
    cbWndExtra: i32,
    hInstance: HINSTANCE,
    hIcon: HICON,
    hCursor: HCURSOR,
    hbrBackground: HBRUSH,
    lpszMenuName: *const u16,
    lpszClassName: *const u16,
    hIconSm: HICON,
}

#[repr(C)]
#[derive(Default)]
struct MSG {
    hwnd: HWND,
    message: UINT,
    wParam: WPARAM,
    lParam: LPARAM,
    time: DWORD,
    pt: POINT,
    lPrivate: DWORD,
}

#[repr(C)]
struct PAINTSTRUCT {
    hdc: HDC,
    fErase: BOOL,
    rcPaint: RECT,
    fRestore: BOOL,
    fIncUpdate: BOOL,
    rgbReserved: [u8; 32],
}

#[repr(C)]
struct BITMAPINFOHEADER {
    biSize: DWORD,
    biWidth: i32,
    biHeight: i32,
    biPlanes: WORD,
    biBitCount: WORD,
    biCompression: DWORD,
    biSizeImage: DWORD,
    biXPelsPerMeter: i32,
    biYPelsPerMeter: i32,
    biClrUsed: DWORD,
    biClrImportant: DWORD,
}

#[repr(C)]
struct BITMAPINFO {
    bmiHeader: BITMAPINFOHEADER,
    bmiColors: [u32; 1],
}

#[repr(C)]
struct BLENDFUNCTION {
    BlendOp: u8,
    BlendFlags: u8,
    SourceConstantAlpha: u8,
    AlphaFormat: u8,
}

#[repr(C)]
struct MARGINS {
    cxLeftWidth: i32,
    cxRightWidth: i32,
    cyTopHeight: i32,
    cyBottomHeight: i32,
}

#[repr(C)]
struct TRACKMOUSEEVENT {
    cbSize: DWORD,
    dwFlags: DWORD,
    hwndTrack: HWND,
    dwHoverTime: DWORD,
}

#[repr(C)]
struct MONITORINFO {
    cbSize: DWORD,
    rcMonitor: RECT,
    rcWork: RECT,
    dwFlags: DWORD,
}

#[repr(C)]
struct ICONINFO {
    fIcon: BOOL,
    xHotspot: DWORD,
    yHotspot: DWORD,
    hbmMask: HBITMAP,
    hbmColor: HBITMAP,
}

#[repr(C)]
struct NOTIFYICONDATAW {
    cbSize: DWORD,
    hWnd: HWND,
    uID: UINT,
    uFlags: UINT,
    uCallbackMessage: UINT,
    hIcon: HICON,
    szTip: [u16; 128],
    dwState: DWORD,
    dwStateMask: DWORD,
    szInfo: [u16; 256],
    uTimeoutOrVersion: UINT,
    szInfoTitle: [u16; 64],
    dwInfoFlags: DWORD,
}

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetModuleHandleW(lpModuleName: *const u16) -> HINSTANCE;
    fn GlobalAlloc(uFlags: UINT, dwBytes: usize) -> HGLOBAL;
    fn GlobalLock(hMem: HGLOBAL) -> *mut c_void;
    fn GlobalUnlock(hMem: HGLOBAL) -> BOOL;
    fn FreeConsole() -> BOOL;
    fn GetConsoleProcessList(lpdwProcessList: *mut DWORD, dwProcessCount: DWORD) -> DWORD;
    fn CreateMutexW(lpMutexAttributes: *const c_void, bInitialOwner: BOOL, lpName: *const u16) -> *mut c_void;
    fn GetLastError() -> DWORD;
}

#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    fn SetProcessDpiAwarenessContext(value: isize) -> BOOL;
    fn GetDpiForWindow(hwnd: HWND) -> UINT;
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(
        dwExStyle: DWORD,
        lpClassName: *const u16,
        lpWindowName: *const u16,
        dwStyle: DWORD,
        x: i32,
        y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: *mut c_void,
    ) -> HWND;
    fn DestroyWindow(hWnd: HWND) -> BOOL;
    fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
    fn IsWindowVisible(hWnd: HWND) -> BOOL;
    fn SetWindowPos(
        hWnd: HWND,
        hWndInsertAfter: HWND,
        X: i32,
        Y: i32,
        cx: i32,
        cy: i32,
        uFlags: UINT,
    ) -> BOOL;
    fn GetWindowRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn FindWindowW(lpClassName: *const u16, lpWindowName: *const u16) -> HWND;
    fn FindWindowExW(
        hWndParent: HWND,
        hWndChildAfter: HWND,
        lpszClass: *const u16,
        lpszWindow: *const u16,
    ) -> HWND;
    fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    fn UpdateWindow(hWnd: HWND) -> BOOL;
    fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    fn GetDC(hWnd: HWND) -> HDC;
    fn ReleaseDC(hWnd: HWND, hDC: HDC) -> i32;
    fn UpdateLayeredWindow(
        hWnd: HWND,
        hdcDst: HDC,
        pptDst: *const POINT,
        psize: *const SIZE,
        hdcSrc: HDC,
        pptSrc: *const POINT,
        crKey: DWORD,
        pblend: *const BLENDFUNCTION,
        dwFlags: DWORD,
    ) -> BOOL;
    fn SetTimer(hWnd: HWND, nIDEvent: usize, uElapse: UINT, lpTimerFunc: *const c_void) -> usize;
    fn KillTimer(hWnd: HWND, uIDEvent: usize) -> BOOL;
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> BOOL;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn PostQuitMessage(nExitCode: i32);
    fn DefWindowProcW(hWnd: HWND, msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    fn SetCapture(hWnd: HWND) -> HWND;
    fn ReleaseCapture() -> BOOL;
    fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
    fn MonitorFromPoint(pt: POINT, dwFlags: DWORD) -> HMONITOR;
    fn GetMonitorInfoW(hMonitor: HMONITOR, lpmi: *mut MONITORINFO) -> BOOL;
    fn CreatePopupMenu() -> HMENU;
    fn AppendMenuW(hMenu: HMENU, uFlags: UINT, uIDNewItem: usize, lpNewItem: *const u16) -> BOOL;
    fn TrackPopupMenu(
        hMenu: HMENU,
        uFlags: UINT,
        x: i32,
        y: i32,
        nReserved: i32,
        hWnd: HWND,
        prcRect: *const RECT,
    ) -> BOOL;
    fn DestroyMenu(hMenu: HMENU) -> BOOL;
    fn CreateIconIndirect(piconinfo: *const ICONINFO) -> HICON;
    fn CreateIconFromResourceEx(
        presbits: *const u8,
        dwResSize: DWORD,
        fIcon: BOOL,
        dwVer: DWORD,
        cxDesired: i32,
        cyDesired: i32,
        Flags: UINT,
    ) -> HICON;
    fn DestroyIcon(hIcon: HICON) -> BOOL;
    fn OpenClipboard(hWndNewOwner: HWND) -> BOOL;
    fn EmptyClipboard() -> BOOL;
    fn SetClipboardData(uFormat: UINT, hMem: HGLOBAL) -> HGLOBAL;
    fn CloseClipboard() -> BOOL;
}

#[link(name = "gdi32", kind = "raw-dylib")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn CreateDIBSection(
        hdc: HDC,
        pbmi: *const BITMAPINFO,
        usage: UINT,
        ppvBits: *mut *mut c_void,
        hSection: *mut c_void,
        offset: DWORD,
    ) -> HBITMAP;
    fn CreateBitmap(nWidth: i32, nHeight: i32, nPlanes: UINT, nBitCount: UINT, lpBits: *const c_void) -> HBITMAP;
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    fn BitBlt(
        hdc: HDC,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        hdcSrc: HDC,
        x1: i32,
        y1: i32,
        rop: DWORD,
    ) -> BOOL;
}

#[link(name = "dwmapi", kind = "raw-dylib")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dwAttribute: DWORD,
        pvAttribute: *const c_void,
        cbAttribute: DWORD,
    ) -> i32;
    fn DwmExtendFrameIntoClientArea(hwnd: HWND, pMarInset: *const MARGINS) -> i32;
}

#[link(name = "shell32", kind = "raw-dylib")]
extern "system" {
    fn Shell_NotifyIconW(dwMessage: DWORD, lpData: *mut NOTIFYICONDATAW) -> BOOL;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn get_dpi_scale(hwnd: HWND) -> f64 {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi >= 96 {
        dpi as f64 / 96.0
    } else {
        1.0
    }
}

fn apply_win11_liquid_glass(hwnd: HWND, is_light: bool) {
    unsafe {
        let dark: u32 = if is_light { 0 } else { 1 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark as *const u32).cast::<c_void>(),
            4,
        );
        let corner: u32 = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner as *const u32).cast::<c_void>(),
            4,
        );
        let backdrop: u32 = DWMSBT_TRANSIENTWINDOW;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&backdrop as *const u32).cast::<c_void>(),
            4,
        );
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
    }
}

/// Blits a premultiplied 32-bit BGRA `OwnedCgImage` onto a layered window (`UpdateLayeredWindow`).
fn present_layered(hwnd: HWND, img: &OwnedCgImage, pos: Option<POINT>) {
    if img.width_px == 0 || img.height_px == 0 {
        return;
    }
    unsafe {
        let screen_dc = GetDC(ptr::null_mut());
        let mem_dc = CreateCompatibleDC(screen_dc);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: mem::size_of::<BITMAPINFOHEADER>() as DWORD,
                biWidth: img.width_px as i32,
                biHeight: -(img.height_px as i32), // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [0],
        };
        let mut bits: *mut c_void = ptr::null_mut();
        let hbmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
        if !hbmp.is_null() && !bits.is_null() {
            ptr::copy_nonoverlapping(img.bgra.as_ptr(), bits.cast::<u8>(), img.bgra.len());
            let old = SelectObject(mem_dc, hbmp);
            let sz = SIZE {
                cx: img.width_px as i32,
                cy: img.height_px as i32,
            };
            let src_pt = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA,
            };
            let dst_ptr = match &pos {
                Some(p) => p as *const POINT,
                None => ptr::null(),
            };
            UpdateLayeredWindow(hwnd, screen_dc, dst_ptr, &sz, mem_dc, &src_pt, 0, &blend, ULW_ALPHA);
            SelectObject(mem_dc, old);
            DeleteObject(hbmp);
        }
        DeleteDC(mem_dc);
        ReleaseDC(ptr::null_mut(), screen_dc);
    }
}

/// Paints a premultiplied 32-bit BGRA `OwnedCgImage` during `WM_PAINT` onto a DWM Acrylic window.
fn paint_dib(hdc: HDC, img: &OwnedCgImage) {
    if img.width_px == 0 || img.height_px == 0 {
        return;
    }
    unsafe {
        let mem_dc = CreateCompatibleDC(hdc);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: mem::size_of::<BITMAPINFOHEADER>() as DWORD,
                biWidth: img.width_px as i32,
                biHeight: -(img.height_px as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [0],
        };
        let mut bits: *mut c_void = ptr::null_mut();
        let hbmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
        if !hbmp.is_null() && !bits.is_null() {
            ptr::copy_nonoverlapping(img.bgra.as_ptr(), bits.cast::<u8>(), img.bgra.len());
            let old = SelectObject(mem_dc, hbmp);
            BitBlt(
                hdc,
                0,
                0,
                img.width_px as i32,
                img.height_px as i32,
                mem_dc,
                0,
                0,
                SRCCOPY,
            );
            SelectObject(mem_dc, old);
            DeleteObject(hbmp);
        }
        DeleteDC(mem_dc);
    }
}

static EMBEDDED_ICO: &[u8] = include_bytes!("../assets/OStatMenus.ico");

fn create_embedded_app_icon(desired_px: i32) -> HICON {
    // Parse standard Windows .ico header & directory to select best PNG/DIB frame
    if EMBEDDED_ICO.len() >= 22 {
        let count = u16::from_le_bytes([EMBEDDED_ICO[4], EMBEDDED_ICO[5]]) as usize;
        let mut best: Option<(i32, usize, usize)> = None;
        for i in 0..count {
            let off = 6 + i * 16;
            if off + 16 > EMBEDDED_ICO.len() {
                break;
            }
            let w_raw = EMBEDDED_ICO[off] as i32;
            let w = if w_raw == 0 { 256 } else { w_raw };
            let size = u32::from_le_bytes([
                EMBEDDED_ICO[off + 8],
                EMBEDDED_ICO[off + 9],
                EMBEDDED_ICO[off + 10],
                EMBEDDED_ICO[off + 11],
            ]) as usize;
            let img_off = u32::from_le_bytes([
                EMBEDDED_ICO[off + 12],
                EMBEDDED_ICO[off + 13],
                EMBEDDED_ICO[off + 14],
                EMBEDDED_ICO[off + 15],
            ]) as usize;
            if img_off + size <= EMBEDDED_ICO.len() {
                let diff = (w - desired_px).abs();
                if best.map_or(true, |(bd, _, _)| diff < bd) {
                    best = Some((diff, img_off, size));
                }
            }
        }
        if let Some((_, img_off, size)) = best {
            let slice = &EMBEDDED_ICO[img_off..img_off + size];
            let icon = unsafe {
                CreateIconFromResourceEx(
                    slice.as_ptr(),
                    slice.len() as DWORD,
                    1,
                    0x0003_0000,
                    desired_px,
                    desired_px,
                    0,
                )
            };
            if !icon.is_null() {
                return icon;
            }
        }
    }
    create_procedural_tray_icon()
}

fn create_procedural_tray_icon() -> HICON {
    let pal = ThemeId::LiquidGlassDark.palette();
    let Some(c) = Canvas::new(32.0, 32.0, 1.0) else {
        return ptr::null_mut();
    };
    c.fill_rounded_gradient_v(
        2.0,
        2.0,
        28.0,
        28.0,
        7.0,
        Rgba(0.12, 0.17, 0.28, 1.0),
        Rgba(0.05, 0.08, 0.14, 1.0),
    );
    c.stroke_rounded_rect(2.0, 2.0, 28.0, 28.0, 7.0, 1.2, Rgba(1.0, 1.0, 1.0, 0.25));
    c.draw_ring_gauge(16.0, 16.0, 9.5, 2.6, 0.74, Rgba(1.0, 1.0, 1.0, 0.12), pal.cpu_user);
    c.draw_ring_gauge(16.0, 16.0, 5.8, 2.2, 0.58, Rgba(1.0, 1.0, 1.0, 0.08), pal.ecore);
    c.fill_circle(16.0, 16.0, 2.2, pal.cpu_sys);
    let Some(img) = c.finish() else {
        return ptr::null_mut();
    };

    unsafe {
        let screen_dc = GetDC(ptr::null_mut());
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: mem::size_of::<BITMAPINFOHEADER>() as DWORD,
                biWidth: 32,
                biHeight: -32,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [0],
        };
        let mut bits: *mut c_void = ptr::null_mut();
        let hcolor = CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
        if !hcolor.is_null() && !bits.is_null() {
            ptr::copy_nonoverlapping(img.bgra.as_ptr(), bits.cast::<u8>(), img.bgra.len());
        }
        let mask_bytes = [0u8; 32 * 4];
        let hmask = CreateBitmap(32, 32, 1, 1, mask_bytes.as_ptr().cast::<c_void>());
        let ii = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hmask,
            hbmColor: hcolor,
        };
        let icon = CreateIconIndirect(&ii);
        if !hcolor.is_null() {
            DeleteObject(hcolor);
        }
        if !hmask.is_null() {
            DeleteObject(hmask);
        }
        ReleaseDC(ptr::null_mut(), screen_dc);
        icon
    }
}

fn copy_to_clipboard(text: &str) {
    let wide = to_wide(text);
    let bytes = wide.len() * 2;
    unsafe {
        if OpenClipboard(ptr::null_mut()) != 0 {
            EmptyClipboard();
            let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
            if !hmem.is_null() {
                let dst = GlobalLock(hmem);
                if !dst.is_null() {
                    ptr::copy_nonoverlapping(wide.as_ptr().cast::<u8>(), dst.cast::<u8>(), bytes);
                    GlobalUnlock(hmem);
                    SetClipboardData(CF_UNICODETEXT, hmem);
                }
            }
            CloseClipboard();
        }
    }
}

fn launch_windows_utility(name: &str) {
    match name {
        "Activity Monitor" | "Task Manager" => {
            let _ = Command::new("taskmgr.exe").spawn();
        }
        "Terminal" => {
            if Command::new("wt.exe").spawn().is_err() {
                let _ = Command::new("powershell.exe").spawn();
            }
        }
        "Disk Utility" | "Network Utility" => {
            let _ = Command::new("perfmon.exe").arg("/res").spawn();
        }
        "System Settings" => {
            let _ = Command::new("cmd.exe")
                .args(["/c", "start", "", "ms-settings:"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
        _ => {
            let _ = Command::new("explorer.exe").arg(name).spawn();
        }
    }
}

// ---------------------------------------------------------------------------
// Application State & Multi-Window Liquid Glass Host
// ---------------------------------------------------------------------------

struct BarSlotHit {
    mod_id: &'static str,
    panel: PanelKind,
    rect: CGRect, // CG coords (y=0 bottom)
}

struct DetachedPanelWin {
    hwnd: HWND,
    kind: PanelKind,
    ui: PanelUiState,
    image: Option<OwnedCgImage>,
    hits: Vec<HitRegion>,
    hover_regions: Vec<HoverFlyoutRegion>,
    logical_w: f64,
    logical_h: f64,
    dragging: bool,
    drag_start_cursor: POINT,
    drag_start_win: POINT,
}

enum WinAsyncPayload {
    LanScan(ostat_core::net_analyzer::LanScanResult),
    BonjourScan(ostat_core::net_analyzer::BonjourScanResult),
    UpnpScan(ostat_core::net_analyzer::UpnpScanResult),
    PingTool(ostat_core::net_analyzer::PingToolResult),
    DnsTool(ostat_core::net_analyzer::DnsLookupResult),
    PortTool(ostat_core::net_analyzer::PortScanResult),
    RouteTool(ostat_core::net_analyzer::TracerouteResult),
    WhoisTool(ostat_core::net_analyzer::WhoisResult),
    MacTool(ostat_core::net_analyzer::MacLookupResult),
    IpCalcTool(ostat_core::net_analyzer::IpCalcResult),
    SpeedTest(ostat_core::net_analyzer::SpeedTestResult),
    Iperf3(ostat_core::iperf3::Iperf3Result),
    DiskBench(ostat_core::disk_bench::DiskBenchResult),
    SysBench(ostat_core::sys_bench::SysBenchResult),
    Triage(ostat_core::triage::FirstFiveMinutesReport),
    SpaceMap {
        result: ostat_core::storage_map::SpaceMapSnapshot,
        push_target: Option<String>,
        reset_stack: bool,
    },
    Inspector(ostat_core::inspector::InspectorSnapshot),
    InspectorElevated(Result<ostat_core::inspector::InspectorSnapshot, String>),
    NetInfo(ostat_core::net_analyzer::NetworkAnalyzerInfo),
    ExternalIps(ostat_core::net_analyzer::ExternalIpResult),
    PublicIpGeo(ostat_core::net_analyzer::IpGeoInfo),
    ProcessDetail(i32, Option<ostat_core::process_detail::ProcessDetail>),
}

struct WinAsyncEnvelope {
    detached_key: Option<usize>,
    payload: WinAsyncPayload,
}

fn win_ui_any_busy(ui: &PanelUiState) -> bool {
    ui.busy_lan
        || ui.busy_tool
        || ui.busy_speed
        || ui.busy_iperf3
        || ui.busy_disk_bench
        || ui.busy_sys_bench
        || ui.busy_triage
        || ui.busy_spacemap
        || ui.busy_inspector
        || ui.busy_ext_ip
}

/// Opens a native Windows dialog box via PowerShell + VisualBasic InputBox (zero extra crates).
fn win_prompt_input(title: &str, prompt: &str, default: &str) -> Option<String> {
    let esc = |s: &str| s.replace('\'', "''");
    let ps = format!(
        "Add-Type -AssemblyName Microsoft.VisualBasic; \
         $v = [Microsoft.VisualBasic.Interaction]::InputBox('{}', '{}', '{}'); \
         if ($null -ne $v) {{ Write-Output $v }}",
        esc(prompt),
        esc(title),
        esc(default)
    );
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let trimmed = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if trimmed.is_empty() { None } else { Some(trimmed) }
}

fn apply_win_async_payload(ui: &mut PanelUiState, payload: WinAsyncPayload) {
    match payload {
        WinAsyncPayload::LanScan(r) => { ui.lan_scan = Some(r); ui.busy_lan = false; }
        WinAsyncPayload::BonjourScan(r) => { ui.bonjour_scan = Some(r); ui.busy_lan = false; }
        WinAsyncPayload::UpnpScan(r) => { ui.upnp_scan = Some(r); ui.busy_lan = false; }
        WinAsyncPayload::PingTool(r) => { ui.ping_tool = Some(r); ui.busy_tool = false; ui.busy_tool_label = None; }
        WinAsyncPayload::DnsTool(r) => { ui.dns_tool = Some(r); ui.busy_tool = false; ui.busy_tool_label = None; }
        WinAsyncPayload::PortTool(r) => { ui.port_tool = Some(r); ui.busy_tool = false; ui.busy_tool_label = None; }
        WinAsyncPayload::RouteTool(r) => { ui.route_tool = Some(r); ui.busy_tool = false; ui.busy_tool_label = None; }
        WinAsyncPayload::WhoisTool(r) => { ui.whois_tool = Some(r); ui.busy_tool = false; ui.busy_tool_label = None; }
        WinAsyncPayload::MacTool(r) => { ui.mac_tool = Some(r); ui.busy_tool = false; ui.busy_tool_label = None; }
        WinAsyncPayload::IpCalcTool(r) => { ui.ipcalc_tool = Some(r); ui.busy_tool = false; ui.busy_tool_label = None; }
        WinAsyncPayload::SpeedTest(r) => { ui.speed_test = Some(r); ui.busy_speed = false; }
        WinAsyncPayload::Iperf3(r) => { ui.iperf3_result = Some(r); ui.busy_iperf3 = false; }
        WinAsyncPayload::DiskBench(r) => { ui.disk_bench_result = Some(r); ui.busy_disk_bench = false; }
        WinAsyncPayload::SysBench(r) => { ui.sys_bench_result = Some(r); ui.busy_sys_bench = false; }
        WinAsyncPayload::Triage(r) => { ui.triage_report = Some(r); ui.busy_triage = false; }
        WinAsyncPayload::SpaceMap { result, push_target, reset_stack } => {
            if let Some(target) = push_target {
                if let Some(cur) = ui.space_map.as_ref().map(|s| s.root_path.clone()) {
                    if cur != target {
                        ui.space_nav_stack.push(cur);
                    }
                }
            } else if reset_stack {
                ui.space_nav_stack.clear();
            }
            ui.space_map = Some(result);
            ui.selected_treemap_path = None;
            ui.busy_spacemap = false;
        }
        WinAsyncPayload::Inspector(ins) => { ui.inspector = Some(ins); ui.busy_inspector = false; }
        WinAsyncPayload::InspectorElevated(res) => {
            ui.busy_inspector = false;
            match res {
                Ok(ins) => {
                    ui.inspector = Some(ins);
                    ui.copied_toast = Some("Elevated scan complete".into());
                }
                Err(e) => ui.copied_toast = Some(e),
            }
        }
        WinAsyncPayload::NetInfo(ni) => { ui.net_info = Some(ni); }
        WinAsyncPayload::ExternalIps(ext) => {
            let info = ui.net_info.get_or_insert_with(ostat_core::net_analyzer::collect_network_info);
            if ext.ipv4.is_some() { info.connection.external_ipv4 = ext.ipv4; }
            if ext.ipv6.is_some() { info.connection.external_ipv6 = ext.ipv6; }
            ui.busy_ext_ip = false;
        }
        WinAsyncPayload::PublicIpGeo(g) => { ui.public_ip_geo = Some(g); ui.busy_ext_ip = false; }
        WinAsyncPayload::ProcessDetail(pid, det_opt) => {
            ui.busy_proc_detail = false;
            if ui.active_flyout == Some(DetailChartKind::ProcessInspector(pid)) {
                ui.proc_detail = det_opt;
            }
        }
    }
}

struct WinAppState {
    hinstance: HINSTANCE,
    collector: TelemetryCollector,
    history_db: Option<HistoryStore>,
    alert_engine: AlertEngine,
    config: AppConfig,
    latest: Option<TelemetrySnapshot>,
    recent_alerts: Vec<AlertEvent>,
    async_inbox: Arc<Mutex<Vec<WinAsyncEnvelope>>>,
    async_dirty: Arc<AtomicBool>,
    async_in_flight: Arc<AtomicUsize>,

    // Module ordering on the floating Windows 11 taskbar strip
    module_order: Vec<&'static str>,

    // Taskbar Strip (layered pill window)
    bar_hwnd: HWND,
    bar_visible: bool,
    bar_custom_pos: Option<POINT>,
    bar_hits: Vec<BarSlotHit>,
    bar_logical_w: f64,
    bar_logical_h: f64,
    bar_hover_mod: Option<&'static str>,
    bar_dragging: bool,
    bar_drag_start_cursor: POINT,
    bar_drag_start_win: POINT,

    // System Tray Icon
    tray_icon: HICON,

    // Active Popover Window
    pop_hwnd: HWND,
    pop_kind: Option<PanelKind>,
    pop_anchor_x: i32,
    pop_ui: PanelUiState,
    pop_image: Option<OwnedCgImage>,
    pop_hits: Vec<HitRegion>,
    pop_hover_regions: Vec<HoverFlyoutRegion>,
    pop_logical_w: f64,
    pop_logical_h: f64,
    pop_dragging: bool,
    pop_drag_start_cursor: POINT,
    pop_drag_start_win: POINT,

    // Click-On-Charts Expanded Detail Flyout
    fly_hwnd: HWND,
    fly_kind: Option<DetailChartKind>,
    fly_range: HistoryRange,
    fly_hover: Option<(f64, f64)>,
    fly_image: Option<OwnedCgImage>,
    fly_hits: Vec<HitRegion>,
    fly_owner_hwnd: HWND,
    fly_logical_w: f64,
    fly_logical_h: f64,

    // Detachable Floating Desktop Panels
    detached: HashMap<usize, DetachedPanelWin>,

    // Synced Settings Studio Window
    settings_hwnd: HWND,
    settings_ui: SettingsUiState,
    settings_image: Option<OwnedCgImage>,
    settings_hits: Vec<HitRegion>,
    settings_dragging: bool,
    settings_drag_start_cursor: POINT,
    settings_drag_start_win: POINT,
    settings_token_drag: Option<(&'static str, usize)>,
}

thread_local! {
    static APP: RefCell<Option<WinAppState>> = const { RefCell::new(None) };
}

fn mod_to_panel(id: &str) -> PanelKind {
    match id {
        "cpu" => PanelKind::Cpu,
        "memory" => PanelKind::Memory,
        "disks" => PanelKind::Disks,
        "network" => PanelKind::Network,
        "sensors" => PanelKind::Sensors,
        "battery" => PanelKind::Battery,
        "clock" => PanelKind::Time,
        "weather" => PanelKind::Weather,
        "astronomy" => PanelKind::Astronomy,
        _ => PanelKind::Combined,
    }
}

fn is_module_enabled(cfg: &AppConfig, id: &str) -> bool {
    match id {
        "cpu" => cfg.show_cpu,
        "memory" => cfg.show_memory,
        "disks" => cfg.show_disks,
        "network" => cfg.show_network,
        "sensors" => cfg.show_sensors,
        "battery" => cfg.show_battery,
        "clock" => cfg.show_clock,
        "weather" => cfg.show_weather,
        "astronomy" => cfg.show_astronomy,
        "combined" => true,
        _ => false,
    }
}

impl WinAppState {
    fn spawn_bg<F>(&self, detached_key: Option<usize>, work: F)
    where
        F: FnOnce() -> WinAsyncPayload + Send + 'static,
    {
        let inbox = Arc::clone(&self.async_inbox);
        let dirty = Arc::clone(&self.async_dirty);
        let in_flight = Arc::clone(&self.async_in_flight);
        in_flight.fetch_add(1, Ordering::SeqCst);
        std::thread::spawn(move || {
            let payload = work();
            if let Ok(mut q) = inbox.lock() {
                q.push(WinAsyncEnvelope { detached_key, payload });
                dirty.store(true, Ordering::Release);
            }
            in_flight.fetch_sub(1, Ordering::SeqCst);
        });
    }

    fn poll_async_progress(&mut self) {
        let in_flight = self.async_in_flight.load(Ordering::Acquire);
        let dirty = self.async_dirty.swap(false, Ordering::AcqRel);
        if in_flight == 0 && !dirty {
            return;
        }
        let mut redraw_pop = false;
        let mut redraw_dets: Vec<usize> = Vec::new();
        let mut redraw_fly = false;
        if dirty {
            let drained = self
                .async_inbox
                .lock()
                .map(|mut q| std::mem::take(&mut *q))
                .unwrap_or_default();
            for env in drained {
                if matches!(env.payload, WinAsyncPayload::ProcessDetail(_, _)) {
                    redraw_fly = true;
                }
                if let Some(k) = env.detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        apply_win_async_payload(&mut dw.ui, env.payload);
                        if !redraw_dets.contains(&k) {
                            redraw_dets.push(k);
                        }
                    }
                } else {
                    apply_win_async_payload(&mut self.pop_ui, env.payload);
                    redraw_pop = true;
                }
            }
        }
        if in_flight > 0 {
            if self.pop_kind.is_some() && win_ui_any_busy(&self.pop_ui) {
                self.pop_ui.anim_tick = self.pop_ui.anim_tick.wrapping_add(1);
                redraw_pop = true;
            }
            for (&k, dw) in self.detached.iter_mut() {
                if win_ui_any_busy(&dw.ui) {
                    dw.ui.anim_tick = dw.ui.anim_tick.wrapping_add(1);
                    if !redraw_dets.contains(&k) {
                        redraw_dets.push(k);
                    }
                }
            }
        }
        if redraw_pop && self.pop_kind.is_some() {
            self.render_popover(false);
        }
        for k in redraw_dets {
            self.render_detached_window(k, false);
        }
        if redraw_fly {
            if let Some(fk) = self.fly_kind {
                let own = self.fly_owner_hwnd;
                self.show_or_update_flyout(own, fk);
            }
        }
    }

    fn active_bar_modules(&self) -> Vec<&'static str> {
        if self.config.combined_mode {
            return vec!["combined"];
        }
        self.module_order
            .iter()
            .copied()
            .filter(|&id| is_module_enabled(&self.config, id))
            .collect()
    }

    fn compute_default_bar_pos(&self, w_px: i32, _h_px: i32) -> POINT {
        unsafe {
            let mon = MonitorFromPoint(POINT { x: 100, y: 100 }, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: mem::size_of::<MONITORINFO>() as DWORD,
                rcMonitor: RECT::default(),
                rcWork: RECT::default(),
                dwFlags: 0,
            };
            GetMonitorInfoW(mon, &mut mi);
            let scale = get_dpi_scale(self.bar_hwnd);
            let margin_x = (16.0 * scale).round() as i32;
            let margin_y = (12.0 * scale).round() as i32;
            POINT {
                x: (mi.rcWork.right - w_px - margin_x).max(mi.rcWork.left + margin_x),
                y: mi.rcWork.top + margin_y,
            }
        }
    }

    fn render_and_present_bar(&mut self) {
        if !self.bar_visible || self.bar_hwnd.is_null() {
            return;
        }
        let Some(snap) = self.latest.clone() else {
            return;
        };
        let scale = get_dpi_scale(self.bar_hwnd);
        let pal = self.config.theme.palette();
        let mods = self.active_bar_modules();
        let bar_h = 34.0;
        let pad_x = 8.0;
        let grip_w = 12.0;

        // Compute width of each module slot
        let mut slot_widths: Vec<(&'static str, f64)> = Vec::with_capacity(mods.len());
        let mut total_w = pad_x + grip_w + 4.0;
        for m in &mods {
            let toks = self.config.tokens_for(m);
            let mut mw = 10.0;
            for &t in toks {
                mw += token_width(t, &snap, &self.config) + 4.0;
            }
            mw = mw.max(28.0);
            slot_widths.push((m, mw));
            total_w += mw + 4.0;
        }
        total_w += pad_x;

        let Some(c) = Canvas::new(total_w, bar_h, scale) else {
            return;
        };

        // Liquid Glass pill background
        let is_light = matches!(self.config.theme, ThemeId::LiquidGlassLight);
        let top_bg = if is_light {
            Rgba(0.95, 0.97, 1.0, 0.84)
        } else {
            Rgba(0.11, 0.14, 0.22, 0.86)
        };
        let bot_bg = if is_light {
            Rgba(0.88, 0.91, 0.97, 0.82)
        } else {
            Rgba(0.06, 0.08, 0.14, 0.88)
        };
        c.fill_rounded_gradient_v(0.5, 0.5, total_w - 1.0, bar_h - 1.0, 11.0, top_bg, bot_bg);
        c.stroke_rounded_rect(0.5, 0.5, total_w - 1.0, bar_h - 1.0, 11.0, 1.0, pal.border);
        c.line(11.0, bar_h - 1.0, total_w - 11.0, bar_h - 1.0, 1.0, pal.specular);

        // Subtle left drag grip dots (6 dots)
        let dot_col = pal.text_secondary.with_alpha(0.55);
        for row in 0..3 {
            for col in 0..2 {
                let dx = pad_x + 2.5 + col as f64 * 4.0;
                let dy = 11.0 + row as f64 * 6.0;
                c.fill_circle(dx, dy, 1.15, dot_col);
            }
        }

        // Draw each module slot & record hits
        self.bar_hits.clear();
        let text_col = if is_light {
            Rgba(0.09, 0.11, 0.16, 0.96)
        } else {
            Rgba(0.97, 0.98, 1.0, 0.97)
        };
        let mut x = pad_x + grip_w + 4.0;
        let pop_active_kind = self.pop_kind;
        for (idx, (mod_id, mw)) in slot_widths.into_iter().enumerate() {
            let pkind = mod_to_panel(mod_id);
            let slot_rect = CGRect::new(x, 3.0, mw, bar_h - 6.0);
            let is_active = pop_active_kind == Some(pkind)
                && unsafe { IsWindowVisible(self.pop_hwnd) != 0 };
            let is_hover = self.bar_hover_mod == Some(mod_id);
            if is_active {
                c.fill_rounded_rect(x, 3.0, mw, bar_h - 6.0, 7.0, pal.accent.with_alpha(0.32));
                c.stroke_rounded_rect(x, 3.0, mw, bar_h - 6.0, 7.0, 0.9, pal.accent.with_alpha(0.8));
            } else if is_hover {
                c.fill_rounded_rect(
                    x,
                    3.0,
                    mw,
                    bar_h - 6.0,
                    7.0,
                    if is_light {
                        Rgba(0.0, 0.0, 0.0, 0.08)
                    } else {
                        Rgba(1.0, 1.0, 1.0, 0.12)
                    },
                );
            }

            let mut tx = x + 5.0;
            for &tok in self.config.tokens_for(mod_id) {
                draw_token(
                    &c,
                    tx,
                    6.0,
                    tok,
                    &snap,
                    &self.collector.history,
                    &self.config,
                    &pal,
                    text_col,
                );
                tx += token_width(tok, &snap, &self.config) + 4.0;
            }

            self.bar_hits.push(BarSlotHit {
                mod_id,
                panel: pkind,
                rect: slot_rect,
            });
            x += mw + 4.0;

            if idx + 1 < mods.len() {
                c.line(x - 2.0, 9.0, x - 2.0, bar_h - 9.0, 0.8, pal.border.with_alpha(0.55));
            }
        }

        if let Some(img) = c.finish() {
            self.bar_logical_w = total_w;
            self.bar_logical_h = bar_h;
            let pos = self
                .bar_custom_pos
                .unwrap_or_else(|| self.compute_default_bar_pos(img.width_px as i32, img.height_px as i32));
            present_layered(self.bar_hwnd, &img, Some(pos));
            unsafe {
                ShowWindow(self.bar_hwnd, SW_SHOWNOACTIVATE);
                SetWindowPos(
                    self.bar_hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }

    fn toggle_popover(&mut self, kind: PanelKind, anchor_screen_x: i32) {
        let already_open = unsafe { IsWindowVisible(self.pop_hwnd) != 0 };
        if already_open && self.pop_kind == Some(kind) {
            self.hide_popover();
            return;
        }
        self.pop_kind = Some(kind);
        self.pop_anchor_x = anchor_screen_x;
        self.pop_ui.detached = false;
        self.pop_ui.hover_pos = None;
        self.pop_ui.active_flyout = None;
        self.hide_flyout();
        self.render_popover(true);
        self.render_and_present_bar();
    }

    fn hide_popover(&mut self) {
        self.pop_kind = None;
        self.hide_flyout();
        unsafe {
            ShowWindow(self.pop_hwnd, SW_HIDE);
        }
        self.render_and_present_bar();
    }

    fn render_popover(&mut self, reposition: bool) {
        let Some(kind) = self.pop_kind else { return };
        let Some(snap) = self.latest.clone() else { return };
        let is_light = matches!(self.config.theme, ThemeId::LiquidGlassLight);
        apply_win11_liquid_glass(self.pop_hwnd, is_light);

        let Some(rendered) = render_panel(
            kind,
            &snap,
            &self.collector.history,
            self.history_db.as_ref(),
            &self.config,
            &self.pop_ui,
        ) else {
            return;
        };

        // Note: render_panel renders at scale 2.0 (HiDPI). Map logical size to screen DPI pixels!
        let scale = get_dpi_scale(self.pop_hwnd);
        let w_px = (rendered.width * scale).round() as i32;
        let h_px = (rendered.height * scale).round() as i32;

        // Re-render at exact window DPI scale if scale != 2.0 by resizing / blitting cleanly via Canvas
        let final_img = if (scale - 2.0).abs() > 0.05 {
            if let Some(c) = Canvas::new(rendered.width, rendered.height, scale) {
                c.draw_image(&rendered.image, CGRect::new(0.0, 0.0, rendered.width, rendered.height));
                c.finish().unwrap_or(rendered.image)
            } else {
                rendered.image
            }
        } else {
            rendered.image
        };

        self.pop_logical_w = rendered.width;
        self.pop_logical_h = rendered.height;
        self.pop_hits = rendered.hits;
        self.pop_hover_regions = rendered.flyouts;
        self.pop_image = Some(final_img);

        if reposition {
            let mut bar_rc = RECT::default();
            unsafe { GetWindowRect(self.bar_hwnd, &mut bar_rc) };
            let mon = unsafe {
                MonitorFromPoint(POINT { x: self.pop_anchor_x, y: bar_rc.top }, MONITOR_DEFAULTTONEAREST)
            };
            let mut mi = MONITORINFO {
                cbSize: mem::size_of::<MONITORINFO>() as DWORD,
                rcMonitor: RECT::default(),
                rcWork: RECT::default(),
                dwFlags: 0,
            };
            unsafe { GetMonitorInfoW(mon, &mut mi) };

            let mut x = self.pop_anchor_x - w_px / 2;
            x = x.clamp(mi.rcWork.left + 8, (mi.rcWork.right - w_px - 8).max(mi.rcWork.left + 8));
            let y = if bar_rc.top > mi.rcMonitor.top + (mi.rcMonitor.bottom - mi.rcMonitor.top) / 2 {
                // Taskbar at bottom -> popover floats cleanly above bar
                (bar_rc.top - h_px - 8).max(mi.rcWork.top + 8)
            } else {
                // Strip near top -> popover opens below bar
                (bar_rc.bottom + 8).min(mi.rcWork.bottom - h_px - 8)
            };
            unsafe {
                SetWindowPos(
                    self.pop_hwnd,
                    HWND_TOPMOST,
                    x,
                    y,
                    w_px,
                    h_px,
                    SWP_SHOWWINDOW,
                );
                SetForegroundWindow(self.pop_hwnd);
            }
        } else {
            unsafe {
                SetWindowPos(
                    self.pop_hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    w_px,
                    h_px,
                    SWP_NOMOVE | SWP_NOACTIVATE,
                );
            }
        }
        unsafe {
            InvalidateRect(self.pop_hwnd, ptr::null(), 0);
        }
    }

    fn show_or_update_flyout(&mut self, owner_hwnd: HWND, kind: DetailChartKind) {
        let Some(snap) = self.latest.clone() else { return };
        let is_light = matches!(self.config.theme, ThemeId::LiquidGlassLight);
        apply_win11_liquid_glass(self.fly_hwnd, is_light);

        let changed = self.fly_kind != Some(kind) || self.fly_owner_hwnd != owner_hwnd;
        self.fly_kind = Some(kind);
        self.fly_owner_hwnd = owner_hwnd;

        let owner_ui = self
            .detached
            .get(&(owner_hwnd as usize))
            .map(|dw| &dw.ui)
            .unwrap_or(&self.pop_ui);

        let Some(rf) = render_detail_flyout(
            kind,
            &snap,
            &self.collector.history,
            self.history_db.as_ref(),
            &self.config,
            owner_ui,
            self.fly_range,
            self.fly_hover,
        ) else {
            return;
        };

        let size_changed = (self.fly_logical_w - rf.width).abs() > 0.5
            || (self.fly_logical_h - rf.height).abs() > 0.5;
        self.fly_logical_w = rf.width;
        self.fly_logical_h = rf.height;

        let scale = get_dpi_scale(self.fly_hwnd);
        let w_px = (rf.width * scale).round() as i32;
        let h_px = (rf.height * scale).round() as i32;
        let final_img = if (scale - 2.0).abs() > 0.05 {
            if let Some(c) = Canvas::new(rf.width, rf.height, scale) {
                c.draw_image(&rf.image, CGRect::new(0.0, 0.0, rf.width, rf.height));
                c.finish().unwrap_or(rf.image)
            } else {
                rf.image
            }
        } else {
            rf.image
        };

        self.fly_hits = rf.hits;
        self.fly_image = Some(final_img);

        if changed || size_changed || unsafe { IsWindowVisible(self.fly_hwnd) == 0 } {
            let mut own_rc = RECT::default();
            unsafe { GetWindowRect(owner_hwnd, &mut own_rc) };
            let mon = unsafe {
                MonitorFromPoint(POINT { x: own_rc.left, y: own_rc.top }, MONITOR_DEFAULTTONEAREST)
            };
            let mut mi = MONITORINFO {
                cbSize: mem::size_of::<MONITORINFO>() as DWORD,
                rcMonitor: RECT::default(),
                rcWork: RECT::default(),
                dwFlags: 0,
            };
            unsafe { GetMonitorInfoW(mon, &mut mi) };

            let x = if own_rc.left - w_px - 10 >= mi.rcWork.left {
                own_rc.left - w_px - 10
            } else {
                (own_rc.right + 10).min(mi.rcWork.right - w_px - 8)
            };
            let y = own_rc.top.clamp(mi.rcWork.top + 8, (mi.rcWork.bottom - h_px - 8).max(mi.rcWork.top + 8));
            unsafe {
                SetWindowPos(
                    self.fly_hwnd,
                    HWND_TOPMOST,
                    x,
                    y,
                    w_px,
                    h_px,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
        unsafe {
            InvalidateRect(self.fly_hwnd, ptr::null(), 0);
        }
    }

    fn hide_flyout(&mut self) {
        self.fly_kind = None;
        self.fly_hover = None;
        self.fly_owner_hwnd = ptr::null_mut();
        self.pop_ui.active_flyout = None;
        for dw in self.detached.values_mut() {
            dw.ui.active_flyout = None;
        }
        if !self.fly_hwnd.is_null() {
            unsafe { ShowWindow(self.fly_hwnd, SW_HIDE) };
        }
    }

    fn detach_current_popover(&mut self) {
        let Some(kind) = self.pop_kind else { return };
        let mut rc = RECT::default();
        unsafe { GetWindowRect(self.pop_hwnd, &mut rc) };
        let range = self.pop_ui.history_range;
        let sensor_tab = self.pop_ui.sensor_tab;
        self.hide_popover();

        let cls = to_wide("OStatDetachedClass");
        let title = to_wide("OpenStatMenus Widget");
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                cls.as_ptr(),
                title.as_ptr(),
                WS_POPUP | WS_CLIPCHILDREN,
                (rc.left - 28).max(16),
                rc.top + 16,
                340,
                400,
                ptr::null_mut(),
                ptr::null_mut(),
                self.hinstance,
                ptr::null_mut(),
            )
        };
        if hwnd.is_null() {
            return;
        }
        let mut ui = PanelUiState::default();
        ui.history_range = range;
        ui.sensor_tab = sensor_tab;
        ui.detached = true;
        ui.pinned_on_top = true;

        self.detached.insert(
            hwnd as usize,
            DetachedPanelWin {
                hwnd,
                kind,
                ui,
                image: None,
                hits: Vec::new(),
                hover_regions: Vec::new(),
                logical_w: crate::panels::PANEL_WIDTH,
                logical_h: 400.0,
                dragging: false,
                drag_start_cursor: POINT::default(),
                drag_start_win: POINT::default(),
            },
        );
        self.render_detached_window(hwnd as usize, true);
    }

    fn render_detached_window(&mut self, key: usize, show: bool) {
        let Some(snap) = self.latest.clone() else { return };
        let is_light = matches!(self.config.theme, ThemeId::LiquidGlassLight);
        let Some(dw) = self.detached.get_mut(&key) else { return };
        apply_win11_liquid_glass(dw.hwnd, is_light);

        let Some(rendered) = render_panel(
            dw.kind,
            &snap,
            &self.collector.history,
            self.history_db.as_ref(),
            &self.config,
            &dw.ui,
        ) else {
            return;
        };
        let scale = get_dpi_scale(dw.hwnd);
        let w_px = (rendered.width * scale).round() as i32;
        let h_px = (rendered.height * scale).round() as i32;
        let final_img = if (scale - 2.0).abs() > 0.05 {
            if let Some(c) = Canvas::new(rendered.width, rendered.height, scale) {
                c.draw_image(&rendered.image, CGRect::new(0.0, 0.0, rendered.width, rendered.height));
                c.finish().unwrap_or(rendered.image)
            } else {
                rendered.image
            }
        } else {
            rendered.image
        };

        dw.logical_w = rendered.width;
        dw.logical_h = rendered.height;
        dw.hits = rendered.hits;
        dw.hover_regions = rendered.flyouts;
        dw.image = Some(final_img);
        let z_order = if dw.ui.pinned_on_top {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        let flags = if show {
            SWP_NOMOVE | SWP_SHOWWINDOW
        } else {
            SWP_NOMOVE | SWP_NOACTIVATE
        };
        unsafe {
            SetWindowPos(dw.hwnd, z_order, 0, 0, w_px, h_px, flags);
            InvalidateRect(dw.hwnd, ptr::null(), 0);
        }
    }

    fn show_settings(&mut self) {
        self.render_settings(true);
    }

    fn render_settings(&mut self, show_and_focus: bool) {
        let is_light = matches!(self.config.theme, ThemeId::LiquidGlassLight);
        apply_win11_liquid_glass(self.settings_hwnd, is_light);

        let Some(rs) = render_settings_window(
            &self.config,
            self.latest.as_ref(),
            &self.collector.history,
            self.history_db.as_ref(),
            &self.recent_alerts,
            &self.settings_ui,
        ) else {
            return;
        };

        let scale = get_dpi_scale(self.settings_hwnd);
        let w_px = (SETTINGS_W * scale).round() as i32;
        let h_px = (SETTINGS_H * scale).round() as i32;
        let final_img = if let Some(c) = Canvas::new(SETTINGS_W, SETTINGS_H, scale) {
            c.draw_image(&rs.image, CGRect::new(0.0, 0.0, SETTINGS_W, SETTINGS_H));
            // Draw crisp native-style Windows top-right Close ('×') pill on frameless Settings Studio
            let close_cx = SETTINGS_W - 22.0;
            let close_cy = SETTINGS_H - 22.0;
            let hover_close = self
                .settings_ui
                .hover_pos
                .map(|(hx, hy)| (hx - close_cx).hypot(hy - close_cy) <= 13.0)
                .unwrap_or(false);
            let bg = if hover_close {
                Rgba(0.90, 0.24, 0.30, 0.92)
            } else if is_light {
                Rgba(0.0, 0.0, 0.0, 0.10)
            } else {
                Rgba(1.0, 1.0, 1.0, 0.12)
            };
            let fg = if hover_close || !is_light {
                Rgba(1.0, 1.0, 1.0, 0.94)
            } else {
                Rgba(0.12, 0.14, 0.20, 0.92)
            };
            c.fill_circle(close_cx, close_cy, 11.0, bg);
            c.line(close_cx - 4.0, close_cy - 4.0, close_cx + 4.0, close_cy + 4.0, 1.5, fg);
            c.line(close_cx - 4.0, close_cy + 4.0, close_cx + 4.0, close_cy - 4.0, 1.5, fg);
            c.finish().unwrap_or(rs.image)
        } else {
            rs.image
        };

        self.settings_hits = rs.hits;
        self.settings_image = Some(final_img);

        if show_and_focus {
            let visible = unsafe { IsWindowVisible(self.settings_hwnd) != 0 };
            if !visible {
                let mut pt = POINT::default();
                unsafe { GetCursorPos(&mut pt) };
                let mon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
                let mut mi = MONITORINFO {
                    cbSize: mem::size_of::<MONITORINFO>() as DWORD,
                    rcMonitor: RECT::default(),
                    rcWork: RECT::default(),
                    dwFlags: 0,
                };
                unsafe { GetMonitorInfoW(mon, &mut mi) };
                let cx = mi.rcWork.left + ((mi.rcWork.right - mi.rcWork.left) - w_px) / 2;
                let cy = mi.rcWork.top + ((mi.rcWork.bottom - mi.rcWork.top) - h_px) / 2;
                unsafe {
                    SetWindowPos(self.settings_hwnd, HWND_NOTOPMOST, cx, cy, w_px, h_px, SWP_SHOWWINDOW);
                }
            } else {
                unsafe { ShowWindow(self.settings_hwnd, SW_SHOW) };
            }
            unsafe { SetForegroundWindow(self.settings_hwnd) };
        }
        unsafe {
            InvalidateRect(self.settings_hwnd, ptr::null(), 0);
        }
    }

    fn handle_action(&mut self, action: UiAction, detached_key: Option<usize>) {
        match action {
            UiAction::SelectRange(r) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.history_range = r;
                    }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.history_range = r;
                    self.render_popover(false);
                }
            }
            UiAction::ToggleFlyout(kind) => {
                let owner = detached_key
                    .and_then(|k| self.detached.get(&k).map(|d| d.hwnd))
                    .unwrap_or(self.pop_hwnd);
                let already = self.fly_kind == Some(kind) && self.fly_owner_hwnd == owner;
                if already {
                    self.hide_flyout();
                    if let Some(k) = detached_key {
                        self.render_detached_window(k, false);
                    } else {
                        self.render_popover(false);
                    }
                } else {
                    if let Some(k) = detached_key {
                        if let Some(dw) = self.detached.get_mut(&k) {
                            dw.ui.active_flyout = Some(kind);
                            self.fly_range = dw.ui.history_range;
                        }
                        self.render_detached_window(k, false);
                    } else {
                        self.pop_ui.active_flyout = Some(kind);
                        self.fly_range = self.pop_ui.history_range;
                        self.render_popover(false);
                    }
                    self.show_or_update_flyout(owner, kind);
                }
            }
            UiAction::CloseFlyout => {
                let owner = self.fly_owner_hwnd;
                self.hide_flyout();
                let key = owner as usize;
                if self.detached.contains_key(&key) {
                    self.render_detached_window(key, false);
                } else {
                    self.render_popover(false);
                }
            }
            UiAction::FlyoutToggleMapGlobal => {
                let owner = self.fly_owner_hwnd;
                let key = owner as usize;
                if let Some(dw) = self.detached.get_mut(&key) {
                    dw.ui.flyout_map_global = !dw.ui.flyout_map_global;
                } else {
                    self.pop_ui.flyout_map_global = !self.pop_ui.flyout_map_global;
                }
                if let Some(k) = self.fly_kind {
                    self.show_or_update_flyout(owner, k);
                }
            }
            UiAction::SelectTreemapTile(path_opt) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.selected_treemap_path = path_opt;
                    }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.selected_treemap_path = path_opt;
                    self.render_popover(false);
                }
            }
            UiAction::FlyoutSelectRange(r) => {
                self.fly_range = r;
                if let Some(k) = self.fly_kind {
                    let own = self.fly_owner_hwnd;
                    self.show_or_update_flyout(own, k);
                }
            }
            UiAction::CalendarPrevMonth => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.calendar_month_offset -= 1;
                    }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.calendar_month_offset -= 1;
                    self.render_popover(false);
                }
            }
            UiAction::CalendarToday => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.calendar_month_offset = 0;
                    }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.calendar_month_offset = 0;
                    self.render_popover(false);
                }
            }
            UiAction::CalendarNextMonth => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.calendar_month_offset += 1;
                    }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.calendar_month_offset += 1;
                    self.render_popover(false);
                }
            }
            UiAction::ToggleCompactCalendar => {
                self.config.compact_calendar = !self.config.compact_calendar;
                self.config.save();
                self.refresh_all_views();
            }
            UiAction::CopyText(s) => {
                copy_to_clipboard(&s);
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.copied_toast = Some("Copied".into());
                    }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.copied_toast = Some("Copied".into());
                    self.render_popover(false);
                }
            }
            UiAction::CopyPanelJson => {
                if let Some(snap) = self.latest.as_ref() {
                    let json = if let Some(k) = detached_key {
                        if let Some(dw) = self.detached.get_mut(&k) {
                            dw.ui.copied_toast = Some("Copied JSON".into());
                            Some(crate::panels::build_panel_json(dw.kind, snap, &dw.ui))
                        } else {
                            None
                        }
                    } else if let Some(kind) = self.pop_kind {
                        self.pop_ui.copied_toast = Some("Copied JSON".into());
                        Some(crate::panels::build_panel_json(kind, snap, &self.pop_ui))
                    } else {
                        None
                    };
                    if let Some(j) = json {
                        copy_to_clipboard(&j);
                    }
                }
                if let Some(k) = detached_key {
                    self.render_detached_window(k, false);
                } else {
                    self.render_popover(false);
                }
            }
            UiAction::CopyFlyoutJson => {
                if let Some(snap) = self.latest.as_ref() {
                    let (kind_opt, ui_ref) = if let Some(k) = detached_key {
                        if let Some(dw) = self.detached.get(&k) {
                            (dw.ui.active_flyout, Some(&dw.ui))
                        } else {
                            (None, None)
                        }
                    } else {
                        (self.pop_ui.active_flyout, Some(&self.pop_ui))
                    };
                    if let (Some(kind), Some(ui)) = (kind_opt, ui_ref) {
                        let j = crate::panels::build_flyout_json(kind, snap, &self.collector.history, ui);
                        copy_to_clipboard(&j);
                    }
                }
            }
            UiAction::RevealPath(p) => {
                let trimmed = p.trim_end_matches(['\\', '/']);
                let is_drive_root = trimmed.len() <= 2 && trimmed.ends_with(':');
                if is_drive_root {
                    let _ = Command::new("explorer.exe").arg(&p).spawn();
                } else {
                    let _ = Command::new("explorer.exe").arg(format!("/select,{p}")).spawn();
                }
            }
            UiAction::EjectVolume(_) => {}
            UiAction::LaunchApp(app) => launch_windows_utility(app),
            UiAction::OpenSettings => {
                self.hide_popover();
                self.show_settings();
            }
            UiAction::ToggleTempUnit => {
                self.config.fahrenheit = !self.config.fahrenheit;
                self.config.save();
                self.refresh_all_views();
            }
            UiAction::CycleTheme => {
                let idx = ThemeId::ALL
                    .iter()
                    .position(|&t| t == self.config.theme)
                    .unwrap_or(0);
                self.config.theme = ThemeId::ALL[(idx + 1) % ThemeId::ALL.len()];
                self.config.save();
                self.refresh_all_views();
            }
            UiAction::SetFanPreset(p) => {
                let msg = match self.collector.set_fan_preset(p) {
                    Ok(m) => m,
                    Err(e) => e,
                };
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.fan_status = Some(msg);
                    }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.fan_status = Some(msg);
                    self.render_popover(false);
                }
            }
            UiAction::SelectSensorTab(t) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.sensor_tab = t;
                    }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.sensor_tab = t;
                    self.render_popover(false);
                }
            }
            UiAction::SelectSensorMetric(key, label) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.selected_sensor_key = Some(key);
                        dw.ui.selected_sensor_label = Some(label);
                        dw.ui.active_flyout = Some(DetailChartKind::SensorMetric);
                    }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.selected_sensor_key = Some(key);
                    self.pop_ui.selected_sensor_label = Some(label);
                    self.pop_ui.active_flyout = Some(DetailChartKind::SensorMetric);
                    self.render_popover(false);
                }
            }
            UiAction::SelectDrive(mp) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.selected_drive_mount = Some(mp);
                        dw.ui.active_flyout = Some(DetailChartKind::DriveDetail);
                    }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.selected_drive_mount = Some(mp);
                    self.pop_ui.active_flyout = Some(DetailChartKind::DriveDetail);
                    self.render_popover(false);
                }
            }
            UiAction::ToggleQuickSearch => {
                let ui = if let Some(k) = detached_key {
                    self.detached.get_mut(&k).map(|dw| &mut dw.ui)
                } else {
                    Some(&mut self.pop_ui)
                };
                if let Some(u) = ui {
                    u.quick_search_open = !u.quick_search_open;
                    u.quick_search_query.clear();
                    u.quick_search_sel = 0;
                }
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::CloseQuickSearch => {
                let ui = if let Some(k) = detached_key {
                    self.detached.get_mut(&k).map(|dw| &mut dw.ui)
                } else {
                    Some(&mut self.pop_ui)
                };
                if let Some(u) = ui {
                    u.quick_search_open = false;
                    u.quick_search_query.clear();
                    u.quick_search_sel = 0;
                }
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::QuickSearchJumpPanel(kind, sub_tab) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.quick_search_open = false;
                        dw.kind = kind;
                        if let Some(t) = sub_tab {
                            match kind {
                                PanelKind::Cpu => dw.ui.cpu_tab = t,
                                PanelKind::Disks => dw.ui.disk_tab = t,
                                PanelKind::Network => dw.ui.network_tab = t,
                                PanelKind::Sensors => dw.ui.sensor_tab = t,
                                PanelKind::Devices => dw.ui.devices_tab = t,
                                _ => {}
                            }
                        }
                    }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.quick_search_open = false;
                    self.pop_kind = Some(kind);
                    if let Some(t) = sub_tab {
                        match kind {
                            PanelKind::Cpu => self.pop_ui.cpu_tab = t,
                            PanelKind::Disks => self.pop_ui.disk_tab = t,
                            PanelKind::Network => self.pop_ui.network_tab = t,
                            PanelKind::Sensors => self.pop_ui.sensor_tab = t,
                            PanelKind::Devices => self.pop_ui.devices_tab = t,
                            _ => {}
                        }
                    }
                    self.render_popover(false);
                }
            }
            UiAction::QuickSearchJumpSensor(key, label) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.quick_search_open = false;
                        dw.kind = PanelKind::Sensors;
                        dw.ui.selected_sensor_key = Some(key);
                        dw.ui.selected_sensor_label = Some(label);
                        dw.ui.active_flyout = Some(DetailChartKind::SensorMetric);
                    }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.quick_search_open = false;
                    self.pop_kind = Some(PanelKind::Sensors);
                    self.pop_ui.selected_sensor_key = Some(key);
                    self.pop_ui.selected_sensor_label = Some(label);
                    self.pop_ui.active_flyout = Some(DetailChartKind::SensorMetric);
                    self.render_popover(false);
                }
            }
            UiAction::QuickSearchJumpDevice(dev_id) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.quick_search_open = false;
                        dw.kind = PanelKind::Devices;
                        dw.ui.selected_device_id = Some(dev_id);
                        dw.ui.active_flyout = Some(DetailChartKind::DeviceInspector);
                    }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.quick_search_open = false;
                    self.pop_kind = Some(PanelKind::Devices);
                    self.pop_ui.selected_device_id = Some(dev_id);
                    self.pop_ui.active_flyout = Some(DetailChartKind::DeviceInspector);
                    self.render_popover(false);
                }
            }
            UiAction::QuickSearchJumpProcess(pid) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.quick_search_open = false;
                        dw.ui.active_flyout = Some(DetailChartKind::ProcessInspector(pid));
                    }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.quick_search_open = false;
                    self.pop_ui.active_flyout = Some(DetailChartKind::ProcessInspector(pid));
                    self.render_popover(false);
                }
            }
            UiAction::SelectDevicesTab(t) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.devices_tab = t;
                    }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.devices_tab = t;
                    self.render_popover(false);
                }
            }
            UiAction::RefreshDevices => {
                let snap = ostat_core::devices::sample_devices();
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.devices_snapshot = Some(snap);
                    }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.devices_snapshot = Some(snap);
                    self.render_popover(false);
                }
            }
            UiAction::OpenDevicesPanel => {
                let snap = ostat_core::devices::sample_devices();
                self.pop_ui.devices_snapshot = Some(snap);
                self.pop_kind = Some(PanelKind::Devices);
                self.render_popover(false);
            }
            UiAction::SelectDevice(dev_id) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.selected_device_id = Some(dev_id);
                        dw.ui.active_flyout = Some(DetailChartKind::DeviceInspector);
                    }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.selected_device_id = Some(dev_id);
                    self.pop_ui.active_flyout = Some(DetailChartKind::DeviceInspector);
                    self.render_popover(false);
                }
            }
            UiAction::SelectNetworkTab(t) => {
                let mut need_info = false;
                let mut need_ports = false;
                let ui = if let Some(k) = detached_key {
                    self.detached.get_mut(&k).map(|dw| &mut dw.ui)
                } else {
                    Some(&mut self.pop_ui)
                };
                if let Some(ui) = ui {
                    ui.network_tab = t;
                    if t == 1 && ui.net_info.is_none() {
                        need_info = true;
                    } else if t == 4 && ui.inspector.is_none() && !ui.busy_inspector {
                        ui.busy_inspector = true;
                        need_ports = true;
                    }
                }
                if need_info {
                    self.spawn_bg(detached_key, || {
                        WinAsyncPayload::NetInfo(ostat_core::net_analyzer::collect_network_info())
                    });
                }
                if need_ports {
                    self.spawn_bg(detached_key, || {
                        WinAsyncPayload::Inspector(ostat_core::inspector::sample_ports_and_files())
                    });
                }
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::SelectNetToolKind(kind) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.net_tool_kind = kind; }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.net_tool_kind = kind;
                    self.render_popover(false);
                }
            }
            UiAction::SelectNetToolTarget(tgt) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.net_tool_target = tgt; dw.ui.custom_tool_host = None; }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.net_tool_target = tgt;
                    self.pop_ui.custom_tool_host = None;
                    self.render_popover(false);
                }
            }
            UiAction::SelectTrafficSankeyMode(m) => {
                let fly_det_key = if detached_key.is_none() && self.fly_kind == Some(DetailChartKind::TrafficSankey) {
                    let fk = self.fly_owner_hwnd as usize;
                    if self.detached.contains_key(&fk) { Some(fk) } else { None }
                } else {
                    None
                };
                if let Some(k) = detached_key.or(fly_det_key) {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.traffic_sankey_mode = m;
                    }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.traffic_sankey_mode = m;
                    self.render_popover(false);
                }
                if self.fly_kind == Some(DetailChartKind::TrafficSankey) {
                    let own = self.fly_owner_hwnd;
                    self.show_or_update_flyout(own, DetailChartKind::TrafficSankey);
                }
            }
            UiAction::SelectLanHost(ip) => {
                if let Some(k) = detached_key { if let Some(dw) = self.detached.get_mut(&k) { dw.ui.selected_lan_host = ip; } self.render_detached_window(k, false); }
                else { self.pop_ui.selected_lan_host = ip; self.render_popover(false); }
            }
            UiAction::SelectBonjourService(svc) => {
                if let Some(k) = detached_key { if let Some(dw) = self.detached.get_mut(&k) { dw.ui.selected_bonjour_svc = svc; } self.render_detached_window(k, false); }
                else { self.pop_ui.selected_bonjour_svc = svc; self.render_popover(false); }
            }
            UiAction::SelectUpnpDevice(dev) => {
                if let Some(k) = detached_key { if let Some(dw) = self.detached.get_mut(&k) { dw.ui.selected_upnp_dev = dev; } self.render_detached_window(k, false); }
                else { self.pop_ui.selected_upnp_dev = dev; self.render_popover(false); }
            }
            UiAction::SelectPingProto(p) => {
                if let Some(k) = detached_key { if let Some(dw) = self.detached.get_mut(&k) { dw.ui.ping_proto = p; } self.render_detached_window(k, false); }
                else { self.pop_ui.ping_proto = p; self.render_popover(false); }
            }
            UiAction::SelectPingCount(cnt) => {
                if let Some(k) = detached_key { if let Some(dw) = self.detached.get_mut(&k) { dw.ui.ping_count = cnt; } self.render_detached_window(k, false); }
                else { self.pop_ui.ping_count = cnt; self.render_popover(false); }
            }
            UiAction::SelectPortScanMode(pm) => {
                if let Some(k) = detached_key { if let Some(dw) = self.detached.get_mut(&k) { dw.ui.port_scan_mode = pm; } self.render_detached_window(k, false); }
                else { self.pop_ui.port_scan_mode = pm; self.render_popover(false); }
            }
            UiAction::CancelLanScan => {
                ostat_core::net_analyzer::cancel_lan_scan();
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::CancelPortScan => {
                ostat_core::net_analyzer::cancel_port_scan();
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::CancelPing => {
                ostat_core::net_analyzer::cancel_ping_tool();
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::CancelDiskBench => {
                ostat_core::disk_bench::cancel_disk_bench();
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::CancelIperf3 => {
                ostat_core::iperf3::cancel_iperf3();
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::LookupPublicIpGeo(ip) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.busy_ext_ip = true; }
                } else {
                    self.pop_ui.busy_ext_ip = true;
                }
                self.spawn_bg(detached_key, move || {
                    WinAsyncPayload::PublicIpGeo(ostat_core::net_analyzer::lookup_ip_geo(&ip))
                });
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::RunHostPing(ip) => {
                let ip_bg = ip.clone();
                let ui = if let Some(k) = detached_key { self.detached.get_mut(&k).map(|d| &mut d.ui) } else { Some(&mut self.pop_ui) };
                if let Some(ui) = ui {
                    ui.custom_tool_host = Some(ip);
                    ui.network_tab = 3;
                    ui.net_tool_kind = 0;
                    ui.busy_tool = true;
                    ui.busy_tool_label = Some(format!("Pinging {ip_bg}…"));
                }
                self.spawn_bg(detached_key, move || {
                    WinAsyncPayload::PingTool(ostat_core::net_analyzer::run_ping_advanced(&ip_bg, 4, "ICMP", 300, 56, false, 443))
                });
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::RunHostPortScan(ip, mode) => {
                let ip_bg = ip.clone();
                let mode_bg = mode.clone();
                let ui = if let Some(k) = detached_key { self.detached.get_mut(&k).map(|d| &mut d.ui) } else { Some(&mut self.pop_ui) };
                if let Some(ui) = ui {
                    ui.custom_tool_host = Some(ip);
                    ui.network_tab = 3;
                    ui.net_tool_kind = 2;
                    ui.port_scan_mode = match mode.as_str() { "top1000" => 1, "all" => 2, _ => 0 };
                    ui.busy_tool = true;
                    ui.busy_tool_label = Some(format!("Scanning ports on {ip_bg}…"));
                }
                self.spawn_bg(detached_key, move || {
                    WinAsyncPayload::PortTool(ostat_core::net_analyzer::run_port_scan_mode(&ip_bg, &mode_bg))
                });
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::RunHostRoute(ip) => {
                let ip_bg = ip.clone();
                let ui = if let Some(k) = detached_key { self.detached.get_mut(&k).map(|d| &mut d.ui) } else { Some(&mut self.pop_ui) };
                if let Some(ui) = ui {
                    ui.custom_tool_host = Some(ip);
                    ui.network_tab = 3;
                    ui.net_tool_kind = 3;
                    ui.busy_tool = true;
                    ui.busy_tool_label = Some(format!("Tracing route to {ip_bg}…"));
                }
                self.spawn_bg(detached_key, move || {
                    WinAsyncPayload::RouteTool(ostat_core::net_analyzer::run_traceroute(&ip_bg))
                });
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::RunNetTool => {
                let params = {
                    let ui = if let Some(k) = detached_key {
                        self.detached.get_mut(&k).map(|d| &mut d.ui)
                    } else {
                        Some(&mut self.pop_ui)
                    };
                    ui.map(|ui| {
                        let (host, mac) = crate::panels::resolve_net_tool_target(ui);
                        let lbl = match ui.net_tool_kind {
                            0 => format!("Pinging {host}…"),
                            1 => format!("Querying DNS for {host}…"),
                            2 => format!("Scanning ports on {host}…"),
                            3 => format!("Tracing hops to {host}…"),
                            4 => format!("Querying WHOIS for {host}…"),
                            5 => format!("Looking up MAC {mac}…"),
                            _ => format!("Calculating subnet {host}…"),
                        };
                        ui.busy_tool = true;
                        ui.busy_tool_label = Some(lbl);
                        (ui.net_tool_kind, host, mac, ui.ping_proto, ui.ping_count, ui.port_scan_mode)
                    })
                };
                if let Some((kind, host, mac, ping_proto, ping_count, port_mode)) = params {
                    self.spawn_bg(detached_key, move || match kind {
                        0 => {
                            let proto = match ping_proto { 1 => "TCP", 2 => "UDP", _ => "ICMP" };
                            let count = match ping_count { 1 => 10, 2 => 20, _ => 4 };
                            WinAsyncPayload::PingTool(ostat_core::net_analyzer::run_ping_advanced(&host, count, proto, 280, 56, false, 443))
                        }
                        1 => WinAsyncPayload::DnsTool(ostat_core::net_analyzer::run_dns_lookup(&host, "ALL", None)),
                        2 => {
                            let mode_str = match port_mode { 1 => "top1000", 2 => "all", _ => "common" };
                            WinAsyncPayload::PortTool(ostat_core::net_analyzer::run_port_scan_mode(&host, mode_str))
                        }
                        3 => WinAsyncPayload::RouteTool(ostat_core::net_analyzer::run_traceroute(&host)),
                        4 => WinAsyncPayload::WhoisTool(ostat_core::net_analyzer::run_whois(&host)),
                        5 => WinAsyncPayload::MacTool(ostat_core::net_analyzer::lookup_mac(&mac)),
                        _ => {
                            let cidr = if host.contains('/') { host } else { format!("{host}/24") };
                            WinAsyncPayload::IpCalcTool(ostat_core::net_analyzer::calculate_ip(&cidr, Some(25), None, None))
                        }
                    });
                }
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::SelectLanMode(m) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.lan_mode = m; }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.lan_mode = m;
                    self.render_popover(false);
                }
            }
            UiAction::RefreshNetInfo => {
                self.spawn_bg(detached_key, || {
                    WinAsyncPayload::NetInfo(ostat_core::net_analyzer::collect_network_info())
                });
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::FetchExternalIps => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.busy_ext_ip = true; }
                } else {
                    self.pop_ui.busy_ext_ip = true;
                }
                self.spawn_bg(detached_key, || {
                    WinAsyncPayload::ExternalIps(ostat_core::net_analyzer::fetch_external_ips())
                });
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::SelectLanSubnet(sub) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.lan_subnet = sub; }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.lan_subnet = sub;
                    self.render_popover(false);
                }
            }
            UiAction::PromptCustomLanSubnet => {
                let cur = if let Some(k) = detached_key {
                    self.detached.get(&k).and_then(|d| d.ui.lan_subnet.clone())
                } else {
                    self.pop_ui.lan_subnet.clone()
                }.unwrap_or_else(|| "10.0.0.0/24".into());
                if let Some(entered) = win_prompt_input("OpenStatMenus — Custom LAN Range", "Enter LAN CIDR or IP range (e.g. 10.0.0.0/24, 192.168.1.1-50):", &cur) {
                    let sub = if entered.is_empty() { None } else { Some(entered) };
                    if let Some(k) = detached_key {
                        if let Some(dw) = self.detached.get_mut(&k) { dw.ui.lan_subnet = sub.clone(); dw.ui.busy_lan = true; }
                        self.render_detached_window(k, false);
                    } else {
                        self.pop_ui.lan_subnet = sub.clone();
                        self.pop_ui.busy_lan = true;
                        self.render_popover(false);
                    }
                    self.spawn_bg(detached_key, move || {
                        WinAsyncPayload::LanScan(ostat_core::net_analyzer::scan_lan_devices(sub.as_deref()))
                    });
                }
            }
            UiAction::PromptCustomToolHost => {
                let (cur, kind, ping_proto, ping_count, port_mode) = {
                    let ui = if let Some(k) = detached_key { self.detached.get(&k).map(|d| &d.ui) } else { Some(&self.pop_ui) };
                    if let Some(u) = ui {
                        let (h, _) = crate::panels::resolve_net_tool_target(u);
                        (u.custom_tool_host.clone().unwrap_or(h), u.net_tool_kind, u.ping_proto, u.ping_count, u.port_scan_mode)
                    } else {
                        ("1.1.1.1".into(), 0, 0, 0, 0)
                    }
                };
                if let Some(entered) = win_prompt_input("OpenStatMenus — Custom Target", "Enter target IP, hostname, CIDR, or MAC address:", &cur) {
                    if !entered.is_empty() {
                        let (host, mac) = {
                            let ui = if let Some(k) = detached_key { self.detached.get_mut(&k).map(|d| &mut d.ui) } else { Some(&mut self.pop_ui) };
                            if let Some(u) = ui {
                                u.custom_tool_host = Some(entered.clone());
                                let (h, m) = crate::panels::resolve_net_tool_target(u);
                                u.busy_tool = true;
                                u.busy_tool_label = Some(format!("Querying {h}…"));
                                (h, m)
                            } else {
                                (entered.clone(), entered.clone())
                            }
                        };
                        self.spawn_bg(detached_key, move || match kind {
                            0 => {
                                let proto = match ping_proto { 1 => "TCP", 2 => "UDP", _ => "ICMP" };
                                let count = match ping_count { 1 => 10, 2 => 20, _ => 4 };
                                WinAsyncPayload::PingTool(ostat_core::net_analyzer::run_ping_advanced(&host, count, proto, 280, 56, false, 443))
                            }
                            1 => WinAsyncPayload::DnsTool(ostat_core::net_analyzer::run_dns_lookup(&host, "ALL", None)),
                            2 => {
                                let mode_str = match port_mode { 1 => "top1000", 2 => "all", _ => "common" };
                                WinAsyncPayload::PortTool(ostat_core::net_analyzer::run_port_scan_mode(&host, mode_str))
                            }
                            3 => WinAsyncPayload::RouteTool(ostat_core::net_analyzer::run_traceroute(&host)),
                            4 => WinAsyncPayload::WhoisTool(ostat_core::net_analyzer::run_whois(&host)),
                            5 => WinAsyncPayload::MacTool(ostat_core::net_analyzer::lookup_mac(&mac)),
                            _ => {
                                let cidr = if host.contains('/') { host } else { format!("{host}/24") };
                                WinAsyncPayload::IpCalcTool(ostat_core::net_analyzer::calculate_ip(&cidr, Some(25), None, None))
                            }
                        });
                        if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
                    }
                }
            }
            UiAction::PromptCustomIperf3Host => {
                let cur = if let Some(k) = detached_key {
                    self.detached.get(&k).and_then(|d| d.ui.iperf3_host.clone())
                } else {
                    self.pop_ui.iperf3_host.clone()
                }.unwrap_or_else(|| "192.168.1.1".into());
                if let Some(entered) = win_prompt_input("OpenStatMenus — Custom iPerf3 Host", "Enter iPerf3 server IP or hostname (port 5201):", &cur) {
                    if !entered.is_empty() {
                        if let Some(k) = detached_key {
                            if let Some(dw) = self.detached.get_mut(&k) { dw.ui.iperf3_host = Some(entered); }
                            self.render_detached_window(k, false);
                        } else {
                            self.pop_ui.iperf3_host = Some(entered);
                            self.render_popover(false);
                        }
                    }
                }
            }
            UiAction::ScanLan => {
                let (mode, sub_opt) = {
                    let ui = if let Some(k) = detached_key { self.detached.get_mut(&k).map(|d| &mut d.ui) } else { Some(&mut self.pop_ui) };
                    if let Some(ui) = ui { ui.busy_lan = true; (ui.lan_mode, ui.lan_subnet.clone()) } else { (0, None) }
                };
                self.spawn_bg(detached_key, move || match mode {
                    0 => WinAsyncPayload::LanScan(ostat_core::net_analyzer::scan_lan_devices(sub_opt.as_deref())),
                    1 => WinAsyncPayload::BonjourScan(ostat_core::net_analyzer::discover_bonjour_services(1400)),
                    _ => WinAsyncPayload::UpnpScan(ostat_core::net_analyzer::discover_upnp_devices(1500)),
                });
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::RunSpeedTest => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.busy_speed = true; }
                } else {
                    self.pop_ui.busy_speed = true;
                }
                self.spawn_bg(detached_key, || {
                    WinAsyncPayload::SpeedTest(ostat_core::net_analyzer::run_speed_test())
                });
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::CancelSpeedTest => {
                ostat_core::net_analyzer::cancel_speed_test();
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::SelectSpeedTestMode(m) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.speed_test_mode = m; }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.speed_test_mode = m;
                    self.render_popover(false);
                }
            }
            UiAction::SelectIperf3Host(h) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.iperf3_host = h; }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.iperf3_host = h;
                    self.render_popover(false);
                }
            }
            UiAction::SelectIperf3Mode(m) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.iperf3_mode = m; dw.ui.iperf3_reverse = m == 1; }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.iperf3_mode = m;
                    self.pop_ui.iperf3_reverse = m == 1;
                    self.render_popover(false);
                }
            }
            UiAction::SelectIperf3Streams(p) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.iperf3_streams = p.clamp(1, 8); }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.iperf3_streams = p.clamp(1, 8);
                    self.render_popover(false);
                }
            }
            UiAction::RunIperf3 => {
                let params = {
                    let ui = if let Some(k) = detached_key { self.detached.get_mut(&k).map(|dw| &mut dw.ui) } else { Some(&mut self.pop_ui) };
                    ui.map(|ui| {
                        let host = ui.iperf3_host.clone().unwrap_or_else(|| {
                            if ui.iperf3_server_on {
                                "127.0.0.1".to_string()
                            } else {
                                ui.custom_tool_host.clone()
                                    .or_else(|| ui.net_info.as_ref().and_then(|n| n.connection.default_gateway_v4.clone()))
                                    .unwrap_or_else(|| "127.0.0.1".into())
                            }
                        });
                        let need_srv = host == "127.0.0.1" && !ui.iperf3_server_on;
                        if need_srv { ui.iperf3_server_on = true; }
                        ui.busy_iperf3 = true;
                        (host, ui.iperf3_mode, ui.iperf3_streams.max(1), need_srv)
                    })
                };
                if let Some((host, mode_idx, streams, need_srv)) = params {
                    self.spawn_bg(detached_key, move || {
                        if need_srv {
                            let _ = ostat_core::iperf3::start_iperf3_server(5201);
                        }
                        let mode_str = match mode_idx { 1 => "download", 2 => "upload", _ => "both" };
                        WinAsyncPayload::Iperf3(ostat_core::iperf3::run_iperf3_client(ostat_core::iperf3::Iperf3Config {
                            host,
                            port: 5201,
                            duration_secs: 4,
                            parallel: streams,
                            reverse: mode_idx == 1,
                            mode: mode_str.into(),
                        }))
                    });
                }
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::ToggleIperf3Reverse => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.iperf3_mode = (dw.ui.iperf3_mode + 1) % 3; dw.ui.iperf3_reverse = dw.ui.iperf3_mode == 1; }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.iperf3_mode = (self.pop_ui.iperf3_mode + 1) % 3;
                    self.pop_ui.iperf3_reverse = self.pop_ui.iperf3_mode == 1;
                    self.render_popover(false);
                }
            }
            UiAction::ToggleIperf3Server => {
                let cur = detached_key.and_then(|k| self.detached.get(&k).map(|dw| dw.ui.iperf3_server_on)).unwrap_or(self.pop_ui.iperf3_server_on);
                let st = if cur { ostat_core::iperf3::stop_iperf3_server() } else { ostat_core::iperf3::start_iperf3_server(5201) };
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.iperf3_server_on = st.running; }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.iperf3_server_on = st.running;
                    self.render_popover(false);
                }
            }
            UiAction::SelectCpuTab(t) => {
                let mut snap_clone = None;
                let latest = self.latest.clone();
                let ui = if let Some(k) = detached_key { self.detached.get_mut(&k).map(|dw| &mut dw.ui) } else { Some(&mut self.pop_ui) };
                if let Some(ui) = ui {
                    ui.cpu_tab = t;
                    if t == 2 && ui.triage_report.is_none() && !ui.busy_triage {
                        ui.busy_triage = true;
                        snap_clone = latest;
                    }
                }
                if let Some(sp) = snap_clone {
                    self.spawn_bg(detached_key, move || {
                        WinAsyncPayload::Triage(ostat_core::triage::run_first_five_minutes(&sp))
                    });
                }
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::RunTriage => {
                if let Some(sp) = self.latest.clone() {
                    if let Some(k) = detached_key {
                        if let Some(dw) = self.detached.get_mut(&k) { dw.ui.busy_triage = true; }
                    } else {
                        self.pop_ui.busy_triage = true;
                    }
                    self.spawn_bg(detached_key, move || {
                        WinAsyncPayload::Triage(ostat_core::triage::run_first_five_minutes(&sp))
                    });
                }
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::SelectTriageStep(step) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.selected_triage_step = step; }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.selected_triage_step = step;
                    self.render_popover(false);
                }
            }
            UiAction::SelectDiskBenchVolume(vidx) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.disk_bench_vol_idx = vidx; }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.disk_bench_vol_idx = vidx;
                    self.render_popover(false);
                }
            }
            UiAction::SelectDiskBenchMode(m) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.disk_bench_mode = m; }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.disk_bench_mode = m;
                    self.render_popover(false);
                }
            }
            UiAction::SelectDiskBenchSize(s) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.disk_bench_size_idx = s; }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.disk_bench_size_idx = s;
                    self.render_popover(false);
                }
            }
            UiAction::ToggleDiskBenchDirectIo => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.disk_bench_direct_io = !dw.ui.disk_bench_direct_io; }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.disk_bench_direct_io = !self.pop_ui.disk_bench_direct_io;
                    self.render_popover(false);
                }
            }
            UiAction::RunDiskBench => {
                let latest = self.latest.clone();
                let bcfg = {
                    let ui = if let Some(k) = detached_key { self.detached.get_mut(&k).map(|dw| &mut dw.ui) } else { Some(&mut self.pop_ui) };
                    ui.map(|ui| {
                        ui.busy_disk_bench = true;
                        let target_path = latest.as_ref()
                            .and_then(|sp| sp.disks.volumes.get(ui.disk_bench_vol_idx))
                            .map(|v| v.mount_point.clone())
                            .unwrap_or_default();
                        let (mode, block_kb) = match ui.disk_bench_mode {
                            1 => ("random".to_string(), 4),
                            2 => ("mixed".to_string(), 64),
                            _ => ("sequential".to_string(), 1024),
                        };
                        let size_mb = match ui.disk_bench_size_idx {
                            0 => 256,
                            2 => 5120,
                            _ => 1024,
                        };
                        ostat_core::disk_bench::DiskBenchConfig {
                            target_path,
                            mode,
                            size_mb,
                            block_kb,
                            direct_io: ui.disk_bench_direct_io,
                        }
                    })
                };
                if let Some(cfg) = bcfg {
                    self.spawn_bg(detached_key, move || {
                        WinAsyncPayload::DiskBench(ostat_core::disk_bench::run_disk_bench(cfg))
                    });
                }
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::RunSysBench => {
                let ui = if let Some(k) = detached_key { self.detached.get_mut(&k).map(|dw| &mut dw.ui) } else { Some(&mut self.pop_ui) };
                if let Some(ui) = ui {
                    ui.busy_sys_bench = true;
                }
                self.spawn_bg(detached_key, move || {
                    WinAsyncPayload::SysBench(ostat_core::sys_bench::run_sys_benchmark())
                });
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::CancelSysBench => {
                ostat_core::sys_bench::cancel_sys_benchmark();
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::SelectProcSort(s) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.proc_sort = s;
                    }
                    self.render_detached_window(k, false);
                } else {
                    self.pop_ui.proc_sort = s;
                    self.render_popover(false);
                }
            }
            UiAction::InspectProcess(pid) => {
                let kind = DetailChartKind::ProcessInspector(pid);
                let owner_hwnd = detached_key
                    .and_then(|k| self.detached.get(&k).map(|dw| dw.hwnd))
                    .unwrap_or(self.pop_hwnd);
                let ui = if let Some(k) = detached_key {
                    self.detached.get_mut(&k).map(|dw| &mut dw.ui)
                } else {
                    Some(&mut self.pop_ui)
                };
                if let Some(ui) = ui {
                    if ui.active_flyout != Some(kind) {
                        ui.proc_detail_tab = 0;
                        ui.proc_detail = None;
                    }
                    ui.active_flyout = Some(kind);
                    ui.busy_proc_detail = true;
                    ui.armed_signal = None;
                    ui.copied_toast = None;
                }
                self.show_or_update_flyout(owner_hwnd, kind);
                self.spawn_bg(detached_key, move || {
                    WinAsyncPayload::ProcessDetail(pid, ostat_core::process_detail::inspect_process(pid))
                });
                if let Some(k) = detached_key {
                    self.render_detached_window(k, false);
                } else {
                    self.render_popover(false);
                }
            }
            UiAction::SelectProcDetailTab(tab) => {
                let ui = if let Some(k) = detached_key {
                    self.detached.get_mut(&k).map(|dw| &mut dw.ui)
                } else {
                    Some(&mut self.pop_ui)
                };
                if let Some(ui) = ui {
                    ui.proc_detail_tab = tab;
                    ui.armed_signal = None;
                    ui.copied_toast = None;
                }
                if let Some(fk) = self.fly_kind {
                    let own = self.fly_owner_hwnd;
                    self.show_or_update_flyout(own, fk);
                }
            }
            UiAction::RefreshProcessDetail => {
                let pid_opt = {
                    let ui = if let Some(k) = detached_key {
                        self.detached.get_mut(&k).map(|dw| &mut dw.ui)
                    } else {
                        Some(&mut self.pop_ui)
                    };
                    ui.and_then(|u| {
                        if let Some(DetailChartKind::ProcessInspector(pid)) = u.active_flyout {
                            u.busy_proc_detail = true;
                            u.armed_signal = None;
                            u.copied_toast = None;
                            Some(pid)
                        } else {
                            None
                        }
                    })
                };
                if let Some(pid) = pid_opt {
                    self.spawn_bg(detached_key, move || {
                        WinAsyncPayload::ProcessDetail(pid, ostat_core::process_detail::inspect_process(pid))
                    });
                    if let Some(fk) = self.fly_kind {
                        let own = self.fly_owner_hwnd;
                        self.show_or_update_flyout(own, fk);
                    }
                }
            }
            UiAction::ArmSignalProcess(pid, force) => {
                let ui = if let Some(k) = detached_key {
                    self.detached.get_mut(&k).map(|dw| &mut dw.ui)
                } else {
                    Some(&mut self.pop_ui)
                };
                if let Some(ui) = ui {
                    ui.armed_signal = Some((pid, force));
                    ui.copied_toast = None;
                }
                if let Some(fk) = self.fly_kind {
                    let own = self.fly_owner_hwnd;
                    self.show_or_update_flyout(own, fk);
                }
            }
            UiAction::ConfirmSignalProcess(pid, force) => {
                let res = ostat_core::process_detail::signal_process(pid, force);
                let ui = if let Some(k) = detached_key {
                    self.detached.get_mut(&k).map(|dw| &mut dw.ui)
                } else {
                    Some(&mut self.pop_ui)
                };
                if let Some(ui) = ui {
                    ui.armed_signal = None;
                    ui.copied_toast = Some(match res {
                        Ok(m) => m,
                        Err(e) => e,
                    });
                }
                self.spawn_bg(detached_key, move || {
                    std::thread::sleep(std::time::Duration::from_millis(250));
                    WinAsyncPayload::ProcessDetail(pid, ostat_core::process_detail::inspect_process(pid))
                });
                if let Some(fk) = self.fly_kind {
                    let own = self.fly_owner_hwnd;
                    self.show_or_update_flyout(own, fk);
                }
            }
            UiAction::SelectDiskTab(t) => {
                let mut need_space = false;
                let mut need_inspect = false;
                let ui = if let Some(k) = detached_key { self.detached.get_mut(&k).map(|dw| &mut dw.ui) } else { Some(&mut self.pop_ui) };
                if let Some(ui) = ui {
                    ui.disk_tab = t;
                    if t == 1 && ui.space_map.is_none() && !ui.busy_spacemap {
                        ui.busy_spacemap = true;
                        need_space = true;
                    } else if t == 2 && ui.inspector.is_none() && !ui.busy_inspector {
                        ui.busy_inspector = true;
                        need_inspect = true;
                    }
                }
                if need_space {
                    self.spawn_bg(detached_key, || WinAsyncPayload::SpaceMap {
                        result: ostat_core::storage_map::scan_space_map(None),
                        push_target: None,
                        reset_stack: false,
                    });
                }
                if need_inspect {
                    self.spawn_bg(detached_key, || {
                        WinAsyncPayload::Inspector(ostat_core::inspector::sample_ports_and_files())
                    });
                }
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::RefreshInspector => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.busy_inspector = true; }
                } else {
                    self.pop_ui.busy_inspector = true;
                }
                self.spawn_bg(detached_key, || {
                    WinAsyncPayload::Inspector(ostat_core::inspector::sample_ports_and_files())
                });
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::RefreshInspectorElevated => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.busy_inspector = true; }
                } else {
                    self.pop_ui.busy_inspector = true;
                }
                self.spawn_bg(detached_key, || {
                    WinAsyncPayload::InspectorElevated(ostat_core::inspector::sample_ports_and_files_elevated())
                });
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::RefreshSpaceMap(root_opt) => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) { dw.ui.busy_spacemap = true; }
                } else {
                    self.pop_ui.busy_spacemap = true;
                }
                self.spawn_bg(detached_key, move || {
                    let sm = ostat_core::storage_map::scan_space_map(root_opt.as_deref());
                    let reset_stack = root_opt.is_none();
                    WinAsyncPayload::SpaceMap {
                        result: sm,
                        push_target: root_opt,
                        reset_stack,
                    }
                });
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::SpaceMapGoUp => {
                let prev = {
                    let ui = if let Some(k) = detached_key { self.detached.get_mut(&k).map(|dw| &mut dw.ui) } else { Some(&mut self.pop_ui) };
                    if let Some(ui) = ui {
                        let p = ui.space_nav_stack.pop();
                        if p.is_some() { ui.busy_spacemap = true; }
                        p
                    } else {
                        None
                    }
                };
                if let Some(p) = prev {
                    self.spawn_bg(detached_key, move || WinAsyncPayload::SpaceMap {
                        result: ostat_core::storage_map::scan_space_map(Some(&p)),
                        push_target: None,
                        reset_stack: false,
                    });
                }
                if let Some(k) = detached_key { self.render_detached_window(k, false); } else { self.render_popover(false); }
            }
            UiAction::DetachCurrentPanel => {
                self.detach_current_popover();
            }
            UiAction::ToggleCollapseDetached => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.collapsed = !dw.ui.collapsed;
                    }
                    self.render_detached_window(k, false);
                }
            }
            UiAction::ToggleExtendToBottom => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        if dw.ui.panel_max_height.is_some() {
                            dw.ui.panel_max_height = None;
                            dw.ui.scroll_offset = 0.0;
                        } else {
                            dw.ui.panel_max_height = Some(900.0);
                        }
                    }
                    self.render_detached_window(k, false);
                }
            }
            UiAction::CloseDetachedPanel => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.remove(&k) {
                        if self.fly_owner_hwnd == dw.hwnd {
                            self.hide_flyout();
                        }
                        unsafe { DestroyWindow(dw.hwnd) };
                    }
                }
            }
            UiAction::ToggleDetachedFloat => {
                if let Some(k) = detached_key {
                    if let Some(dw) = self.detached.get_mut(&k) {
                        dw.ui.pinned_on_top = !dw.ui.pinned_on_top;
                    }
                    self.render_detached_window(k, false);
                }
            }
            UiAction::Quit => {
                self.shutdown_and_quit();
            }
            // Settings Studio actions
            UiAction::SelectSettingsTab(t) => {
                self.settings_ui.active_tab = t;
                self.settings_ui.token_picker_open = false;
                self.settings_ui.token_picker_scroll = 0.0;
                self.render_settings(false);
            }
            UiAction::ToggleModule(m) => {
                match m {
                    "cpu" => self.config.show_cpu = !self.config.show_cpu,
                    "memory" => self.config.show_memory = !self.config.show_memory,
                    "disks" => self.config.show_disks = !self.config.show_disks,
                    "network" => self.config.show_network = !self.config.show_network,
                    "sensors" => self.config.show_sensors = !self.config.show_sensors,
                    "battery" => self.config.show_battery = !self.config.show_battery,
                    "clock" => self.config.show_clock = !self.config.show_clock,
                    "weather" => self.config.show_weather = !self.config.show_weather,
                    "astronomy" => self.config.show_astronomy = !self.config.show_astronomy,
                    "combined" => self.config.combined_mode = !self.config.combined_mode,
                    _ => {}
                }
                self.config.save();
                self.refresh_all_views();
            }
            UiAction::CycleModuleStyle(m) => {
                match m {
                    "cpu" => self.config.cpu_style = self.config.cpu_style.next(),
                    "memory" => self.config.mem_style = self.config.mem_style.next(),
                    "disks" => self.config.disk_style = self.config.disk_style.next(),
                    "network" => self.config.net_style = self.config.net_style.next(),
                    "sensors" => self.config.sensor_style = self.config.sensor_style.next(),
                    "battery" => self.config.battery_style = self.config.battery_style.next(),
                    "clock" => self.config.clock_style = self.config.clock_style.next(),
                    _ => {}
                }
                self.config.save();
                self.refresh_all_views();
            }
            UiAction::ToggleTokenPicker => {
                self.settings_ui.token_picker_open = !self.settings_ui.token_picker_open;
                self.settings_ui.token_picker_scroll = 0.0;
                self.render_settings(false);
            }
            UiAction::AddMenubarToken(m, tok) => {
                self.config.tokens_for_mut(m).push(tok);
                self.config.save();
                self.refresh_all_views();
            }
            UiAction::RemoveMenubarToken(m, idx) => {
                let v = self.config.tokens_for_mut(m);
                if idx < v.len() && v.len() > 1 {
                    v.remove(idx);
                    self.config.save();
                    self.refresh_all_views();
                }
            }
            UiAction::ResetMenubarTokens(m) => {
                *self.config.tokens_for_mut(m) = crate::tokens::default_tokens_for(m);
                self.config.save();
                self.refresh_all_views();
            }
            UiAction::ToggleCombinedSection(s) => {
                if let Some(pos) = self.config.combined_sections.iter().position(|x| x == s) {
                    if self.config.combined_sections.len() > 1 {
                        self.config.combined_sections.remove(pos);
                    }
                } else {
                    self.config.combined_sections.push(s.to_string());
                }
                self.config.save();
                self.refresh_all_views();
            }
            UiAction::CycleProcessCount => {
                self.config.process_count = match self.config.process_count {
                    3 => 5,
                    5 => 8,
                    _ => 3,
                };
                self.config.save();
                self.refresh_all_views();
            }
            UiAction::ToggleCenteredWaveforms => {
                self.config.centered_waveforms = !self.config.centered_waveforms;
                self.config.save();
                self.refresh_all_views();
            }
            UiAction::SetTheme(t) => {
                self.config.theme = t;
                self.config.save();
                self.refresh_all_views();
            }
            UiAction::SetInterval(secs) => {
                self.config.update_interval_secs = secs.clamp(1, 10);
                self.config.save();
                unsafe {
                    SetTimer(
                        self.bar_hwnd,
                        TIMER_TICK,
                        (self.config.update_interval_secs * 1000) as UINT,
                        ptr::null(),
                    );
                }
                self.render_settings(false);
            }
            UiAction::SetPingHost(h) => {
                self.config.ping_host = h.to_string();
                self.collector.set_ping_host(h.to_string());
                self.config.save();
                self.refresh_all_views();
            }
            UiAction::ToggleWorldClock(i) => {
                if let Some(wc) = self.config.world_clocks.get_mut(i) {
                    wc.enabled = !wc.enabled;
                    self.config.save();
                    self.refresh_all_views();
                }
            }
            UiAction::SetWeatherPreset(p) => {
                self.config.custom_weather_city = p.map(|(n, la, lo)| (n.to_string(), la, lo));
                self.collector
                    .set_weather_location(self.config.custom_weather_city.clone());
                self.config.save();
                self.refresh_all_views();
            }
            UiAction::ToggleAlertRule(i) => {
                if let Some(r) = self.config.alert_rules.get_mut(i) {
                    r.enabled = !r.enabled;
                    self.config.save();
                    self.render_settings(false);
                }
            }
            UiAction::AdjustAlertThreshold(i, delta) => {
                if let Some(r) = self.config.alert_rules.get_mut(i) {
                    r.threshold = (r.threshold + delta).clamp(5.0, 110.0);
                    self.config.save();
                    self.render_settings(false);
                }
            }
            UiAction::TestNotification => {
                if let Some(snap) = &self.latest {
                    let ev = AlertEvent {
                        rule_id: "test".into(),
                        title: "OpenStatMenus Alert Test".into(),
                        message: format!(
                            "CPU {:.0}% · RAM {:.0}% — Liquid Glass alerts active!",
                            snap.cpu.total_pct, snap.memory.used_pct
                        ),
                        timestamp: chrono::Utc::now(),
                    };
                    self.recent_alerts.push(ev);
                    self.render_settings(false);
                }
            }
            UiAction::ToggleLaunchAtLogin => {
                self.config.launch_at_login = !self.config.launch_at_login;
                self.config.save();
                self.config.sync_launch_agent();
                self.render_settings(false);
            }
            UiAction::ToggleRecordHistory => {
                self.config.record_history = !self.config.record_history;
                self.config.save();
                self.render_settings(false);
            }
            UiAction::ToggleNotifications => {
                self.config.notifications_enabled = !self.config.notifications_enabled;
                self.config.save();
                self.render_settings(false);
            }
            UiAction::TogglePauseMonitoring => {
                self.config.monitoring_paused = !self.config.monitoring_paused;
                self.config.save();
                self.render_settings(false);
                if !self.config.monitoring_paused {
                    self.tick();
                }
            }
            UiAction::CycleLanguage => {
                let next = ostat_core::i18n::next_language_code(&self.config.language);
                self.config.language = next.to_string();
                ostat_core::i18n::set_active_language(&self.config.language);
                self.config.save();
                self.render_settings(false);
                self.refresh_all_views();
            }
            UiAction::ExportConfig => {
                let p = AppConfig::default_export_path();
                let _ = self.config.export_to_path(&p);
            }
            UiAction::ResetAllConfig => {
                self.config = AppConfig::default();
                self.config.save();
                self.render_settings(false);
                self.refresh_all_views();
            }
            UiAction::ToggleAutoUpdate => {
                self.config.auto_update = !self.config.auto_update;
                self.config.save();
                self.render_settings(false);
            }
            UiAction::TogglePeerSharing => {
                self.config.peer_mesh.enabled = !self.config.peer_mesh.enabled;
                self.config.save();
                self.render_settings(false);
            }
            UiAction::StartPeerPairing
            | UiAction::RevokeAllPeers
            | UiAction::ScanMeshPeers
            | UiAction::PromptPairMeshPeer(_, _)
            | UiAction::ConnectMeshPeer(_)
            | UiAction::DisconnectMeshPeer
            | UiAction::RevokeMeshPeer(_) => {
                self.render_settings(false);
            }
            UiAction::CheckForUpdates => {
                std::thread::spawn(|| {
                    let info = crate::check_latest_github_release();
                    if info.update_available {
                        let _ = std::process::Command::new("cmd")
                            .args(["/C", "start", "", &info.release_url])
                            .spawn();
                    }
                });
            }
            UiAction::InstallUpdate => {
                std::thread::spawn(|| {
                    let _ = crate::perform_self_update(true);
                });
            }
        }
    }

    fn shift_module_order(&mut self, mod_id: &'static str, delta: isize) {
        if let Some(pos) = self.module_order.iter().position(|&m| m == mod_id) {
            let n = self.module_order.len() as isize;
            let next = ((pos as isize + delta).rem_euclid(n)) as usize;
            let item = self.module_order.remove(pos);
            self.module_order.insert(next, item);
            self.render_and_present_bar();
        }
    }

    fn tick(&mut self) {
        if self.config.monitoring_paused && self.latest.is_some() {
            return;
        }
        let snap = self.collector.sample();
        if self.config.record_history {
            if let Some(db) = self.history_db.as_mut() {
                let _ = db.record_snapshot(&snap, self.config.update_interval_secs as i64);
            }
        }
        let fired = self.alert_engine.evaluate(
            &snap,
            &self.config.alert_rules,
            self.config.notifications_enabled,
        );
        if !fired.is_empty() {
            self.recent_alerts = self.alert_engine.recent_events.clone();
        }
        self.latest = Some(snap);
        self.refresh_all_views();
    }

    fn refresh_all_views(&mut self) {
        self.render_and_present_bar();
        if unsafe { IsWindowVisible(self.pop_hwnd) != 0 } {
            self.render_popover(false);
        }
        let keys: Vec<usize> = self.detached.keys().copied().collect();
        for k in keys {
            self.render_detached_window(k, false);
        }
        if let Some(fk) = self.fly_kind {
            if unsafe { IsWindowVisible(self.fly_hwnd) != 0 } {
                let own = self.fly_owner_hwnd;
                self.show_or_update_flyout(own, fk);
            }
        }
        if unsafe { IsWindowVisible(self.settings_hwnd) != 0 } {
            self.render_settings(false);
        }
    }

    fn show_context_menu_info(&self) -> (bool, &'static str, bool) {
        (self.bar_visible, self.config.theme.name(), self.config.launch_at_login)
    }

    fn execute_menu_command(&mut self, id: usize) {
        match id {
            IDM_SETTINGS => self.show_settings(),
            IDM_TOGGLE_BAR => {
                self.bar_visible = !self.bar_visible;
                if self.bar_visible {
                    self.render_and_present_bar();
                } else {
                    self.hide_popover();
                    unsafe { ShowWindow(self.bar_hwnd, SW_HIDE) };
                }
            }
            IDM_RESET_BAR_POS => {
                self.bar_custom_pos = None;
                self.config.win_bar_pos = None;
                self.config.save();
                self.bar_visible = true;
                self.render_and_present_bar();
            }
            IDM_THEME_NEXT => self.handle_action(UiAction::CycleTheme, None),
            IDM_LAUNCH_LOGIN => self.handle_action(UiAction::ToggleLaunchAtLogin, None),
            IDM_QUIT => self.shutdown_and_quit(),
            _ => {}
        }
    }

    fn shutdown_and_quit(&mut self) {
        unsafe {
            let mut nid: NOTIFYICONDATAW = mem::zeroed();
            nid.cbSize = mem::size_of::<NOTIFYICONDATAW>() as DWORD;
            nid.hWnd = self.bar_hwnd;
            nid.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &mut nid);
            if !self.tray_icon.is_null() {
                DestroyIcon(self.tray_icon);
                self.tray_icon = ptr::null_mut();
            }
            PostQuitMessage(0);
        }
    }
}

// ---------------------------------------------------------------------------
// Win32 Window Procedures
// ---------------------------------------------------------------------------

fn with_app_mut<R>(f: impl FnOnce(&mut WinAppState) -> R) -> Option<R> {
    APP.with(|cell| {
        if let Ok(mut guard) = cell.try_borrow_mut() {
            guard.as_mut().map(f)
        } else {
            None
        }
    })
}

fn with_app_ref<R>(f: impl FnOnce(&WinAppState) -> R) -> Option<R> {
    APP.with(|cell| {
        if let Ok(guard) = cell.try_borrow() {
            guard.as_ref().map(f)
        } else {
            None
        }
    })
}

/// Runs TrackPopupMenu with NO RefCell borrow held (using TPM_RETURNCMD) so WM_TIMER / WM_PAINT
/// can never cause a RefCell re-entrancy panic during the modal menu loop!
unsafe fn run_context_menu_safe(hwnd: HWND) {
    let Some((bar_visible, theme_name, launch_at_login)) =
        with_app_ref(|app| app.show_context_menu_info())
    else {
        return;
    };
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let s1 = to_wide("Open Settings Studio...");
    let s2 = to_wide("Show Taskbar Strip");
    let s3 = to_wide("Reset Taskbar Strip Position");
    let s4 = to_wide(&format!("Theme: {} (Cycle)", theme_name));
    let s5 = to_wide("Launch at Windows Login");
    let s6 = to_wide("Quit OpenStatMenus");
    AppendMenuW(menu, MF_STRING, IDM_SETTINGS, s1.as_ptr());
    AppendMenuW(
        menu,
        MF_STRING | if bar_visible { MF_CHECKED } else { 0 },
        IDM_TOGGLE_BAR,
        s2.as_ptr(),
    );
    AppendMenuW(menu, MF_STRING, IDM_RESET_BAR_POS, s3.as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
    AppendMenuW(menu, MF_STRING, IDM_THEME_NEXT, s4.as_ptr());
    AppendMenuW(
        menu,
        MF_STRING | if launch_at_login { MF_CHECKED } else { 0 },
        IDM_LAUNCH_LOGIN,
        s5.as_ptr(),
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
    AppendMenuW(menu, MF_STRING, IDM_QUIT, s6.as_ptr());

    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RETURNCMD,
        pt.x,
        pt.y,
        0,
        hwnd,
        ptr::null(),
    ) as usize;
    DestroyMenu(menu);
    if cmd != 0 {
        let _ = with_app_mut(|app| app.execute_menu_command(cmd));
    }
}

fn cursor_xy_in_lparam(lp: LPARAM) -> (f64, f64) {
    let x = (lp as i16) as f64;
    let y = ((lp >> 16) as i16) as f64;
    (x, y)
}

unsafe extern "system" fn bar_wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            let _ = with_app_mut(|app| {
                if wp == TIMER_TICK {
                    app.tick();
                } else if wp == TIMER_PROGRESS {
                    app.poll_async_progress();
                } else if wp == TIMER_BAR_KEEPTOP && app.bar_visible && !app.bar_dragging {
                    SetWindowPos(
                        app.bar_hwnd,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            });
            0
        }
        WM_DISPLAYCHANGE => {
            let _ = with_app_mut(|app| {
                app.bar_custom_pos = None;
                app.render_and_present_bar();
            });
            0
        }
        WM_MOUSEMOVE => {
            let (mx_px, my_px) = cursor_xy_in_lparam(lp);
            let scale = get_dpi_scale(hwnd);
            let _ = with_app_mut(|app| {
                if app.bar_dragging {
                    let mut pt = POINT::default();
                    GetCursorPos(&mut pt);
                    let nx = app.bar_drag_start_win.x + (pt.x - app.bar_drag_start_cursor.x);
                    let ny = app.bar_drag_start_win.y + (pt.y - app.bar_drag_start_cursor.y);
                    app.bar_custom_pos = Some(POINT { x: nx, y: ny });
                    SetWindowPos(hwnd, HWND_TOPMOST, nx, ny, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
                    return;
                }
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: mem::size_of::<TRACKMOUSEEVENT>() as DWORD,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);

                let lx = mx_px / scale;
                let ly_cg = app.bar_logical_h - (my_px / scale);
                let found = app
                    .bar_hits
                    .iter()
                    .find(|h| h.rect.contains(lx, ly_cg))
                    .map(|h| h.mod_id);
                if found != app.bar_hover_mod {
                    app.bar_hover_mod = found;
                    app.render_and_present_bar();
                }
            });
            0
        }
        WM_MOUSELEAVE => {
            let _ = with_app_mut(|app| {
                if app.bar_hover_mod.is_some() {
                    app.bar_hover_mod = None;
                    app.render_and_present_bar();
                }
            });
            0
        }
        WM_LBUTTONDOWN => {
            let (mx_px, my_px) = cursor_xy_in_lparam(lp);
            let scale = get_dpi_scale(hwnd);
            let ctrl = (wp & MK_CONTROL) != 0;
            let _ = with_app_mut(|app| {
                let lx = mx_px / scale;
                let ly_cg = app.bar_logical_h - (my_px / scale);
                // Left grip area -> drag the whole bar anywhere on screen!
                if lx < 22.0 {
                    app.bar_dragging = true;
                    GetCursorPos(&mut app.bar_drag_start_cursor);
                    let mut rc = RECT::default();
                    GetWindowRect(hwnd, &mut rc);
                    app.bar_drag_start_win = POINT { x: rc.left, y: rc.top };
                    SetCapture(hwnd);
                    return;
                }
                if let Some(hit) = app.bar_hits.iter().find(|h| h.rect.contains(lx, ly_cg)) {
                    let mid = hit.mod_id;
                    let pkind = hit.panel;
                    let slot_cx_px = ((hit.rect.origin.x + hit.rect.size.width * 0.5) * scale) as i32;
                    if ctrl {
                        app.shift_module_order(mid, 1);
                    } else {
                        let mut rc = RECT::default();
                        GetWindowRect(hwnd, &mut rc);
                        app.toggle_popover(pkind, rc.left + slot_cx_px);
                    }
                }
            });
            0
        }
        WM_LBUTTONUP => {
            let _ = with_app_mut(|app| {
                if app.bar_dragging {
                    app.bar_dragging = false;
                    ReleaseCapture();
                    if let Some(p) = app.bar_custom_pos {
                        app.config.win_bar_pos = Some((p.x, p.y));
                        app.config.save();
                    }
                }
            });
            0
        }
        WM_MBUTTONUP => {
            let (mx_px, my_px) = cursor_xy_in_lparam(lp);
            let scale = get_dpi_scale(hwnd);
            let _ = with_app_mut(|app| {
                let lx = mx_px / scale;
                let ly_cg = app.bar_logical_h - (my_px / scale);
                if let Some(hit) = app.bar_hits.iter().find(|h| h.rect.contains(lx, ly_cg)) {
                    let mid = hit.mod_id;
                    app.shift_module_order(mid, 1);
                }
            });
            0
        }
        WM_RBUTTONUP => {
            let (mx_px, my_px) = cursor_xy_in_lparam(lp);
            let scale = get_dpi_scale(hwnd);
            let ctrl = (wp & MK_CONTROL) != 0;
            if ctrl {
                let _ = with_app_mut(|app| {
                    let lx = mx_px / scale;
                    let ly_cg = app.bar_logical_h - (my_px / scale);
                    if let Some(hit) = app.bar_hits.iter().find(|h| h.rect.contains(lx, ly_cg)) {
                        let mid = hit.mod_id;
                        app.shift_module_order(mid, -1);
                    }
                });
                return 0;
            }
            run_context_menu_safe(hwnd);
            0
        }
        WM_TRAYICON => {
            let ev = (lp & 0xFFFF) as UINT;
            if ev == WM_LBUTTONUP {
                let _ = with_app_mut(|app| app.show_settings());
            } else if ev == WM_RBUTTONUP {
                run_context_menu_safe(hwnd);
            }
            0
        }
        WM_COMMAND => {
            let id = wp & 0xFFFF;
            let _ = with_app_mut(|app| app.execute_menu_command(id));
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn pop_wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if with_app_ref(|app| {
                if let Some(img) = &app.pop_image {
                    paint_dib(hdc, img);
                }
            })
            .is_none()
            {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_KEYDOWN => {
            if wp == VK_ESCAPE {
                let _ = with_app_mut(|app| app.hide_popover());
            }
            0
        }
        WM_ACTIVATE => {
            // Auto-hide popover when user clicks away (unless clicking our flyout or bar)
            if (wp & 0xFFFF) == 0 {
                let other = lp as HWND;
                let _ = with_app_mut(|app| {
                    if other != app.fly_hwnd && other != app.bar_hwnd && !app.pop_dragging {
                        app.hide_popover();
                    }
                });
            }
            0
        }
        WM_MOUSEMOVE => {
            let (mx_px, my_px) = cursor_xy_in_lparam(lp);
            let scale = get_dpi_scale(hwnd);
            let _ = with_app_mut(|app| {
                if app.pop_dragging {
                    let mut pt = POINT::default();
                    GetCursorPos(&mut pt);
                    let dx = (pt.x - app.pop_drag_start_cursor.x).abs();
                    let dy = (pt.y - app.pop_drag_start_cursor.y).abs();
                    if dx > 12 || dy > 12 {
                        app.pop_dragging = false;
                        ReleaseCapture();
                        app.detach_current_popover();
                    }
                    return;
                }
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: mem::size_of::<TRACKMOUSEEVENT>() as DWORD,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);

                let lx = mx_px / scale;
                let ly_cg = app.pop_logical_h - (my_px / scale);
                app.pop_ui.hover_pos = Some((lx, ly_cg));
                app.render_popover(false);
            });
            0
        }
        WM_MOUSELEAVE => {
            let _ = with_app_mut(|app| {
                app.pop_ui.hover_pos = None;
                app.render_popover(false);
            });
            0
        }
        WM_LBUTTONDOWN => {
            let (mx_px, my_px) = cursor_xy_in_lparam(lp);
            let scale = get_dpi_scale(hwnd);
            let _ = with_app_mut(|app| {
                let lx = mx_px / scale;
                let ly_cg = app.pop_logical_h - (my_px / scale);
                if let Some(hit) = app.pop_hits.iter().rev().find(|h| h.rect.contains(lx, ly_cg)) {
                    let act = hit.action.clone();
                    app.handle_action(act, None);
                    return;
                }
                if my_px / scale <= 28.0 {
                    app.pop_dragging = true;
                    GetCursorPos(&mut app.pop_drag_start_cursor);
                    let mut rc = RECT::default();
                    GetWindowRect(hwnd, &mut rc);
                    app.pop_drag_start_win = POINT { x: rc.left, y: rc.top };
                    SetCapture(hwnd);
                }
            });
            0
        }
        WM_LBUTTONUP => {
            let _ = with_app_mut(|app| {
                if app.pop_dragging {
                    app.pop_dragging = false;
                    ReleaseCapture();
                }
            });
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn fly_wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if with_app_ref(|app| {
                if let Some(img) = &app.fly_image {
                    paint_dib(hdc, img);
                }
            })
            .is_none()
            {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_MOUSEMOVE => {
            let (mx_px, my_px) = cursor_xy_in_lparam(lp);
            let scale = get_dpi_scale(hwnd);
            let _ = with_app_mut(|app| {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: mem::size_of::<TRACKMOUSEEVENT>() as DWORD,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
                let lx = mx_px / scale;
                let ly_cg = app.fly_logical_h - (my_px / scale);
                app.fly_hover = Some((lx, ly_cg));
                if let Some(fk) = app.fly_kind {
                    let own = app.fly_owner_hwnd;
                    app.show_or_update_flyout(own, fk);
                }
            });
            0
        }
        WM_MOUSELEAVE => {
            let _ = with_app_mut(|app| {
                app.fly_hover = None;
                if let Some(fk) = app.fly_kind {
                    let own = app.fly_owner_hwnd;
                    app.show_or_update_flyout(own, fk);
                }
            });
            0
        }
        WM_LBUTTONDOWN => {
            let (mx_px, my_px) = cursor_xy_in_lparam(lp);
            let scale = get_dpi_scale(hwnd);
            let _ = with_app_mut(|app| {
                let lx = mx_px / scale;
                let ly_cg = app.fly_logical_h - (my_px / scale);
                if let Some(hit) = app.fly_hits.iter().rev().find(|h| h.rect.contains(lx, ly_cg)) {
                    let act = hit.action.clone();
                    let det_key = if app.detached.contains_key(&(app.fly_owner_hwnd as usize)) {
                        Some(app.fly_owner_hwnd as usize)
                    } else {
                        None
                    };
                    app.handle_action(act, det_key);
                }
            });
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn detached_wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let key = hwnd as usize;
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if with_app_ref(|app| {
                if let Some(dw) = app.detached.get(&key) {
                    if let Some(img) = &dw.image {
                        paint_dib(hdc, img);
                    }
                }
            })
            .is_none()
            {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_MOUSEMOVE => {
            let (mx_px, my_px) = cursor_xy_in_lparam(lp);
            let scale = get_dpi_scale(hwnd);
            let _ = with_app_mut(|app| {
                let dragging = app.detached.get(&key).map(|d| d.dragging).unwrap_or(false);
                if dragging {
                    let mut pt = POINT::default();
                    GetCursorPos(&mut pt);
                    if let Some(dw) = app.detached.get(&key) {
                        let nx = dw.drag_start_win.x + (pt.x - dw.drag_start_cursor.x);
                        let ny = dw.drag_start_win.y + (pt.y - dw.drag_start_cursor.y);
                        let z = if dw.ui.pinned_on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
                        SetWindowPos(hwnd, z, nx, ny, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
                    }
                    return;
                }
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: mem::size_of::<TRACKMOUSEEVENT>() as DWORD,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);

                if let Some(dw) = app.detached.get_mut(&key) {
                    let lx = mx_px / scale;
                    let ly_cg = dw.logical_h - (my_px / scale);
                    dw.ui.hover_pos = Some((lx, ly_cg));
                }
                app.render_detached_window(key, false);
            });
            0
        }
        WM_MOUSELEAVE => {
            let _ = with_app_mut(|app| {
                if let Some(dw) = app.detached.get_mut(&key) {
                    dw.ui.hover_pos = None;
                }
                app.render_detached_window(key, false);
            });
            0
        }
        WM_LBUTTONDOWN => {
            let (mx_px, my_px) = cursor_xy_in_lparam(lp);
            let scale = get_dpi_scale(hwnd);
            let _ = with_app_mut(|app| {
                let hit_act = app.detached.get(&key).and_then(|dw| {
                    let lx = mx_px / scale;
                    let ly_cg = dw.logical_h - (my_px / scale);
                    dw.hits
                        .iter()
                        .rev()
                        .find(|h| h.rect.contains(lx, ly_cg))
                        .map(|h| h.action.clone())
                });
                if let Some(act) = hit_act {
                    app.handle_action(act, Some(key));
                    return;
                }
                if let Some(dw) = app.detached.get_mut(&key) {
                    dw.dragging = true;
                    GetCursorPos(&mut dw.drag_start_cursor);
                    let mut rc = RECT::default();
                    GetWindowRect(hwnd, &mut rc);
                    dw.drag_start_win = POINT { x: rc.left, y: rc.top };
                    SetCapture(hwnd);
                }
            });
            0
        }
        WM_LBUTTONUP => {
            let _ = with_app_mut(|app| {
                if let Some(dw) = app.detached.get_mut(&key) {
                    if dw.dragging {
                        dw.dragging = false;
                        ReleaseCapture();
                    }
                }
            });
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn settings_wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if with_app_ref(|app| {
                if let Some(img) = &app.settings_image {
                    paint_dib(hdc, img);
                }
            })
            .is_none()
            {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_CLOSE => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_KEYDOWN => {
            if wp == VK_ESCAPE {
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wp >> 16) as i16) as f64;
            let _ = with_app_mut(|app| {
                if app.settings_ui.token_picker_open {
                    let max_s = active_module_id(app.settings_ui.active_tab)
                        .map(token_picker_max_scroll)
                        .unwrap_or(0.0);
                    app.settings_ui.token_picker_scroll =
                        (app.settings_ui.token_picker_scroll - delta * 0.35).clamp(0.0, max_s);
                    app.render_settings(false);
                }
            });
            0
        }
        WM_MOUSEMOVE => {
            let (mx_px, my_px) = cursor_xy_in_lparam(lp);
            let scale = get_dpi_scale(hwnd);
            let _ = with_app_mut(|app| {
                if app.settings_dragging {
                    let mut pt = POINT::default();
                    GetCursorPos(&mut pt);
                    let nx = app.settings_drag_start_win.x + (pt.x - app.settings_drag_start_cursor.x);
                    let ny = app.settings_drag_start_win.y + (pt.y - app.settings_drag_start_cursor.y);
                    SetWindowPos(hwnd, ptr::null_mut(), nx, ny, 0, 0, SWP_NOSIZE | SWP_NOZORDER);
                    return;
                }
                let lx = mx_px / scale;
                let ly_cg = SETTINGS_H - (my_px / scale);
                if let Some((mod_id, drag_idx)) = app.settings_token_drag {
                    if let Some(target_idx) = app.settings_hits.iter().find_map(|h| {
                        if h.rect.contains(lx, ly_cg) {
                            if let UiAction::RemoveMenubarToken(m, idx) = h.action {
                                if m == mod_id {
                                    return Some(idx);
                                }
                            }
                        }
                        None
                    }) {
                        if target_idx != drag_idx {
                            let v = app.config.tokens_for_mut(mod_id);
                            if drag_idx < v.len() && target_idx < v.len() {
                                let tok = v.remove(drag_idx);
                                v.insert(target_idx, tok);
                                app.settings_token_drag = Some((mod_id, target_idx));
                                app.config.save();
                                app.refresh_all_views();
                            }
                        }
                    }
                    return;
                }
                app.settings_ui.hover_pos = Some((lx, ly_cg));
                if app.settings_ui.token_picker_open {
                    app.render_settings(false);
                }
            });
            0
        }
        WM_LBUTTONDOWN => {
            let (mx_px, my_px) = cursor_xy_in_lparam(lp);
            let scale = get_dpi_scale(hwnd);
            let _ = with_app_mut(|app| {
                let lx = mx_px / scale;
                let ly_cg = SETTINGS_H - (my_px / scale);
                // Top-right Windows Close ('×') button or top-left hit area
                let close_cx = SETTINGS_W - 22.0;
                let close_cy = SETTINGS_H - 22.0;
                if (lx - close_cx).hypot(ly_cg - close_cy) <= 14.0
                    || ((my_px / scale) <= 32.0 && lx >= 8.0 && lx <= 34.0)
                {
                    ShowWindow(hwnd, SW_HIDE);
                    return;
                }
                if let Some(hit) = app.settings_hits.iter().rev().find(|h| h.rect.contains(lx, ly_cg)) {
                    let act = hit.action.clone();
                    if let UiAction::RemoveMenubarToken(m, idx) = act {
                        app.settings_token_drag = Some((m, idx));
                        app.settings_drag_start_cursor = POINT { x: mx_px as i32, y: my_px as i32 };
                        SetCapture(hwnd);
                        return;
                    }
                    app.handle_action(act, None);
                    return;
                }
                if app.settings_ui.token_picker_open {
                    app.settings_ui.token_picker_open = false;
                    app.render_settings(false);
                    return;
                }
                if (my_px / scale) <= 56.0 || active_module_id(app.settings_ui.active_tab).is_none() {
                    app.settings_dragging = true;
                    GetCursorPos(&mut app.settings_drag_start_cursor);
                    let mut rc = RECT::default();
                    GetWindowRect(hwnd, &mut rc);
                    app.settings_drag_start_win = POINT { x: rc.left, y: rc.top };
                    SetCapture(hwnd);
                }
            });
            0
        }
        WM_LBUTTONUP => {
            let (mx_px, my_px) = cursor_xy_in_lparam(lp);
            let _ = with_app_mut(|app| {
                if let Some((m, idx)) = app.settings_token_drag.take() {
                    ReleaseCapture();
                    let dx = (mx_px as i32 - app.settings_drag_start_cursor.x).abs();
                    let dy = (my_px as i32 - app.settings_drag_start_cursor.y).abs();
                    if dx < 6 && dy < 6 {
                        app.handle_action(UiAction::RemoveMenubarToken(m, idx), None);
                    }
                }
                if app.settings_dragging {
                    app.settings_dragging = false;
                    ReleaseCapture();
                }
            });
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn register_class(hinstance: HINSTANCE, name: &str, proc: WNDPROC, h_icon: HICON, h_icon_sm: HICON) {
    let wname = to_wide(name);
    let wc = WNDCLASSEXW {
        cbSize: mem::size_of::<WNDCLASSEXW>() as UINT,
        style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
        lpfnWndProc: Some(proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: h_icon,
        hCursor: unsafe { LoadCursorW(ptr::null_mut(), IDC_ARROW) },
        hbrBackground: ptr::null_mut(),
        lpszMenuName: ptr::null(),
        lpszClassName: wname.as_ptr(),
        hIconSm: h_icon_sm,
    };
    unsafe { RegisterClassExW(&wc) };
}

pub fn test_all_panels() {
    crate::cg::ensure_gdiplus();
    let cfg = AppConfig::load();
    let mut collector = TelemetryCollector::with_options(
        60,
        cfg.custom_weather_city.clone(),
        cfg.ping_host.clone(),
    );
    for _ in 0..3 {
        let _ = collector.sample();
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    let snap = collector.sample();
    let db = HistoryStore::open(&AppConfig::history_db_path()).ok();
    let ui = PanelUiState::default();
    for (name, kind) in [
        ("cpu", PanelKind::Cpu),
        ("memory", PanelKind::Memory),
        ("disks", PanelKind::Disks),
        ("network", PanelKind::Network),
        ("sensors", PanelKind::Sensors),
        ("battery", PanelKind::Battery),
        ("time", PanelKind::Time),
        ("astronomy", PanelKind::Astronomy),
        ("weather", PanelKind::Weather),
        ("combined", PanelKind::Combined),
    ] {
        let p = render_panel(kind, &snap, &collector.history, db.as_ref(), &cfg, &ui);
        println!("PANEL {name}: {}", if p.is_some() { "OK" } else { "NONE" });
    }
    for (name, fk) in [
        ("cpu", DetailChartKind::CpuHistory),
        ("cores", DetailChartKind::CpuCores),
        ("gpu", DetailChartKind::GpuHistory),
        ("mem", DetailChartKind::MemoryPressure),
        ("disk", DetailChartKind::DiskActivity),
        ("net", DetailChartKind::NetworkBandwidth),
        ("sens", DetailChartKind::SensorsTemp),
        ("bat", DetailChartKind::BatteryLevel),
        ("traffic_sankey", DetailChartKind::TrafficSankey),
        ("ports_sankey", DetailChartKind::PortsSankey),
        ("files_sankey", DetailChartKind::FileLocksSankey),
        ("geomap", DetailChartKind::GeoMap),
    ] {
        let f = render_detail_flyout(fk, &snap, &collector.history, db.as_ref(), &cfg, &ui, HistoryRange::Live, Some((120.0, 90.0)));
        println!("FLYOUT {name}: {}", if f.is_some() { "OK" } else { "NONE" });
    }
    let sui = SettingsUiState::default();
    let rs = render_settings_window(&cfg, Some(&snap), &collector.history, db.as_ref(), &[], &sui);
    println!("SETTINGS: {}", if rs.is_some() { "OK" } else { "NONE" });
}

pub fn run_windows_app(open_settings_on_start: bool) {
    std::panic::set_hook(Box::new(|info| {
        let p = AppConfig::config_dir().join("crash.log");
        let _ = std::fs::create_dir_all(AppConfig::config_dir());
        let _ = std::fs::write(&p, format!("PANIC: {info}\n"));
    }));

    unsafe {
        // Per-Monitor V2 DPI Awareness for crisp HiDPI rendering
        let _ = SetProcessDpiAwarenessContext(-4isize);

        // Detach console window if launched standalone (double-click / login)
        let mut pids = [0u32; 4];
        let cnt = GetConsoleProcessList(pids.as_mut_ptr(), 4);
        if cnt <= 1 {
            FreeConsole();
        }

        // Single-instance guard
        let mname = to_wide("Local\\OStatMenusSingleInstanceMutex");
        let _mutex = CreateMutexW(ptr::null(), 1, mname.as_ptr());
        if GetLastError() == 183 {
            // ERROR_ALREADY_EXISTS
            return;
        }
    }

    crate::cg::ensure_gdiplus();
    let hinstance = unsafe { GetModuleHandleW(ptr::null()) };

    let app_icon_lg = create_embedded_app_icon(64);
    let app_icon_sm = create_embedded_app_icon(32);
    register_class(hinstance, "OStatBarClass", bar_wnd_proc, app_icon_lg, app_icon_sm);
    register_class(hinstance, "OStatPopoverClass", pop_wnd_proc, app_icon_lg, app_icon_sm);
    register_class(hinstance, "OStatFlyoutClass", fly_wnd_proc, app_icon_lg, app_icon_sm);
    register_class(hinstance, "OStatDetachedClass", detached_wnd_proc, app_icon_lg, app_icon_sm);
    register_class(hinstance, "OStatSettingsClass", settings_wnd_proc, app_icon_lg, app_icon_sm);

    let bar_cls = to_wide("OStatBarClass");
    let pop_cls = to_wide("OStatPopoverClass");
    let fly_cls = to_wide("OStatFlyoutClass");
    let set_cls = to_wide("OStatSettingsClass");
    let bar_title = to_wide("OpenStatMenus Taskbar");
    let pop_title = to_wide("OpenStatMenus Panel");
    let fly_title = to_wide("OpenStatMenus Chart Flyout");
    let set_title = to_wide("OpenStatMenus Settings Studio");

    let bar_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE,
            bar_cls.as_ptr(),
            bar_title.as_ptr(),
            WS_POPUP,
            100,
            100,
            400,
            34,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            ptr::null_mut(),
        )
    };
    let pop_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            pop_cls.as_ptr(),
            pop_title.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            100,
            100,
            340,
            420,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            ptr::null_mut(),
        )
    };
    let fly_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            fly_cls.as_ptr(),
            fly_title.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            100,
            100,
            FLYOUT_W as i32,
            FLYOUT_H as i32,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            ptr::null_mut(),
        )
    };
    let settings_hwnd = unsafe {
        CreateWindowExW(
            0,
            set_cls.as_ptr(),
            set_title.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            120,
            80,
            SETTINGS_W as i32,
            SETTINGS_H as i32,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            ptr::null_mut(),
        )
    };

    // Add system tray icon (using embedded Liquid Glass multi-res .ico)
    let tray_icon = create_embedded_app_icon(32);
    unsafe {
        let mut nid: NOTIFYICONDATAW = mem::zeroed();
        nid.cbSize = mem::size_of::<NOTIFYICONDATAW>() as DWORD;
        nid.hWnd = bar_hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAYICON;
        nid.hIcon = tray_icon;
        let tip = to_wide("OpenStatMenus — Liquid Glass System Monitor");
        for (i, &ch) in tip.iter().take(127).enumerate() {
            nid.szTip[i] = ch;
        }
        Shell_NotifyIconW(NIM_ADD, &mut nid);
    }

    let config = AppConfig::load();
    config.sync_launch_agent();
    if config.auto_update {
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(15));
            loop {
                let info = crate::check_latest_github_release();
                if info.update_available {
                    eprintln!(
                        "OpenStatMenus update available: {} (current {}) — {}",
                        info.latest_version, info.current_version, info.release_url
                    );
                }
                std::thread::sleep(std::time::Duration::from_secs(6 * 3600));
            }
        });
    }
    let initial_bar_pos = config.win_bar_pos.map(|(x, y)| POINT { x, y });
    let collector = TelemetryCollector::with_options(
        120,
        config.custom_weather_city.clone(),
        config.ping_host.clone(),
    );
    let history_db = HistoryStore::open(&AppConfig::history_db_path()).ok();

    let mut state = WinAppState {
        hinstance,
        collector,
        history_db,
        alert_engine: AlertEngine::new(),
        config,
        latest: None,
        recent_alerts: Vec::new(),
        async_inbox: Arc::new(Mutex::new(Vec::new())),
        async_dirty: Arc::new(AtomicBool::new(false)),
        async_in_flight: Arc::new(AtomicUsize::new(0)),
        module_order: vec![
            "sensors",
            "network",
            "disks",
            "cpu",
            "memory",
            "battery",
            "weather",
            "astronomy",
            "clock",
        ],
        bar_hwnd,
        bar_visible: true,
        bar_custom_pos: initial_bar_pos,
        bar_hits: Vec::new(),
        bar_logical_w: 420.0,
        bar_logical_h: 34.0,
        bar_hover_mod: None,
        bar_dragging: false,
        bar_drag_start_cursor: POINT::default(),
        bar_drag_start_win: POINT::default(),
        tray_icon,
        pop_hwnd,
        pop_kind: None,
        pop_anchor_x: 600,
        pop_ui: PanelUiState::default(),
        pop_image: None,
        pop_hits: Vec::new(),
        pop_hover_regions: Vec::new(),
        pop_logical_w: crate::panels::PANEL_WIDTH,
        pop_logical_h: 420.0,
        pop_dragging: false,
        pop_drag_start_cursor: POINT::default(),
        pop_drag_start_win: POINT::default(),
        fly_hwnd,
        fly_kind: None,
        fly_range: HistoryRange::OneHour,
        fly_hover: None,
        fly_image: None,
        fly_hits: Vec::new(),
        fly_owner_hwnd: ptr::null_mut(),
        fly_logical_w: FLYOUT_W,
        fly_logical_h: FLYOUT_H,
        detached: HashMap::new(),
        settings_hwnd,
        settings_ui: SettingsUiState::default(),
        settings_image: None,
        settings_hits: Vec::new(),
        settings_dragging: false,
        settings_drag_start_cursor: POINT::default(),
        settings_drag_start_win: POINT::default(),
        settings_token_drag: None,
    };

    // Prime 2 samples so rate deltas populate immediately on startup
    let _ = state.collector.sample();
    std::thread::sleep(std::time::Duration::from_millis(120));
    state.tick();
    if open_settings_on_start {
        state.show_settings();
    }

    let interval_ms = (state.config.update_interval_secs.clamp(1, 10) * 1000) as UINT;
    APP.with(|cell| {
        *cell.borrow_mut() = Some(state);
    });

    unsafe {
        SetTimer(bar_hwnd, TIMER_TICK, interval_ms, ptr::null());
        SetTimer(bar_hwnd, TIMER_PROGRESS, 150, ptr::null());
        SetTimer(bar_hwnd, TIMER_BAR_KEEPTOP, 750, ptr::null());

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
