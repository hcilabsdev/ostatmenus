use std::cell::RefCell;
use std::ffi::{c_char, c_void, CString};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool, NSObject};
use objc2::{class, define_class, extern_class, msg_send, sel, ClassType};

use ostat_core::alerts::AlertEngine;
use ostat_core::{TelemetryCollector, TelemetrySnapshot};
use ostat_history::{HistoryRange, HistoryStore};

use crate::cg::{CGPoint, CGRect, OwnedCgImage};
use crate::config::AppConfig;
use crate::menubar_widgets::{
    render_astronomy_widget, render_battery_widget, render_clock_widget, render_combined_widget,
    render_cpu_widget, render_disk_widget, render_mem_widget, render_net_widget,
    render_peers_widget, render_search_widget, render_sensor_widget, render_weather_widget,
};
use crate::panels::{
    render_detail_flyout, render_loading_panel, render_panel, DetailChartKind, HitRegion,
    HoverFlyoutRegion, PanelKind, PanelUiState, UiAction, FLYOUT_H, FLYOUT_W, PANEL_WIDTH,
};
use crate::settings_ui::{
    active_module_id, render_settings_window, token_picker_max_scroll, SettingsUiState,
    SETTINGS_H, SETTINGS_W,
};
use crate::theme::{Rgba, ThemeId};
use crate::tokens::{default_tokens_for, MenubarToken};

#[link(name = "AppKit", kind = "framework")]
extern "C" {}
#[link(name = "Foundation", kind = "framework")]
extern "C" {}
#[link(name = "QuartzCore", kind = "framework")]
extern "C" {}

const NS_VARIABLE_STATUS_ITEM_LENGTH: f64 = -1.0;

struct StatusSlot {
    kind: PanelKind,
    item: Retained<AnyObject>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FlyoutSource {
    Popover,
    Detached(u64),
}

struct PopoverHost {
    panel: Retained<AnyObject>,
    effect_view: Retained<AnyObject>,
    is_glass: bool,
    last_backdrop_theme: Option<ThemeId>,
    canvas_view: Retained<OStatPopoverView>,
    open_kind: Option<PanelKind>,
    hits: Vec<HitRegion>,
    flyouts: Vec<HoverFlyoutRegion>,
    current_image: Option<Retained<AnyObject>>,
    ui: PanelUiState,
    anchor_x: f64,
    anchor_top_y: f64,
    drag_start_screen: Option<CGPoint>,
    win_start_origin: CGPoint,
    pending_action: Option<UiAction>,
    did_drag: bool,
    detached_drag_id: Option<u64>,
}

struct DetachedHost {
    id: u64,
    kind: PanelKind,
    panel: Retained<AnyObject>,
    effect_view: Retained<AnyObject>,
    is_glass: bool,
    last_backdrop_theme: Option<ThemeId>,
    canvas_view: Retained<OStatDetachedView>,
    hits: Vec<HitRegion>,
    flyouts: Vec<HoverFlyoutRegion>,
    current_image: Option<Retained<AnyObject>>,
    ui: PanelUiState,
    drag_start_screen: Option<CGPoint>,
    win_start_origin: CGPoint,
    pending_action: Option<UiAction>,
    did_drag: bool,
    resizing: bool,
    resize_start_w: f64,
    resize_start_h: f64,
}

struct FlyoutHost {
    panel: Retained<AnyObject>,
    effect_view: Retained<AnyObject>,
    is_glass: bool,
    canvas_view: Retained<OStatFlyoutView>,
    active_kind: Option<DetailChartKind>,
    source: Option<FlyoutSource>,
    anchor_panel_frame: CGRect,
    anchor_card_top_y: f64,
    range: HistoryRange,
    hover_pos: Option<(f64, f64)>,
    hits: Vec<HitRegion>,
    current_image: Option<Retained<AnyObject>>,
}

struct SettingsHost {
    window: Retained<AnyObject>,
    effect_view: Retained<AnyObject>,
    is_glass: bool,
    canvas_view: Retained<OStatSettingsView>,
    hits: Vec<HitRegion>,
    current_image: Option<Retained<AnyObject>>,
    ui: SettingsUiState,
    visible: bool,
    dragging_token: Option<(&'static str, usize)>,
    drag_start_x: f64,
    did_drag_token: bool,
    pending_token_remove: Option<UiAction>,
}

enum AsyncPayload {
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
    Devices(ostat_core::devices::DeviceSnapshot),
    MeshScan(Vec<ostat_core::peer_mesh::DiscoveredPeer>),
    MeshPaired(Result<ostat_core::peer_mesh::PairedPeer, String>),
}

struct AsyncEnvelope {
    detached_id: Option<u64>,
    payload: AsyncPayload,
}

struct AppState {
    config: AppConfig,
    collector: TelemetryCollector,
    history: Option<HistoryStore>,
    history_tx: Option<std::sync::mpsc::SyncSender<(TelemetrySnapshot, i64, bool)>>,
    alerts: AlertEngine,
    controller: Retained<OStatController>,
    timer: Option<Retained<AnyObject>>,
    _progress_timer: Option<Retained<AnyObject>>,
    async_inbox: Arc<Mutex<Vec<AsyncEnvelope>>>,
    async_dirty: Arc<AtomicBool>,
    async_in_flight: Arc<AtomicUsize>,
    slots: Vec<StatusSlot>,
    popover: PopoverHost,
    detached: Vec<DetachedHost>,
    next_detached_id: u64,
    flyout: FlyoutHost,
    settings: SettingsHost,
    peer_server: Option<ostat_core::peer_mesh::PeerServer>,
    remote_peer_session: Option<(String, ostat_core::peer_mesh::RemotePeerSession)>,
    last_snapshot: Option<TelemetrySnapshot>,
    tick_count: u64,
}

impl PanelUiState {
    fn any_busy(&self) -> bool {
        self.busy_lan
            || self.busy_tool
            || self.busy_speed
            || self.busy_iperf3
            || self.busy_disk_bench
            || self.busy_sys_bench
            || self.busy_triage
            || self.busy_spacemap
            || self.busy_inspector
            || self.busy_ext_ip
    }
}

fn spawn_bg<F>(detached_id: Option<u64>, work: F)
where
    F: FnOnce() -> AsyncPayload + Send + 'static,
{
    let handles = STATE.with(|cell| {
        cell.borrow().as_ref().map(|st| {
            (
                Arc::clone(&st.async_inbox),
                Arc::clone(&st.async_dirty),
                Arc::clone(&st.async_in_flight),
            )
        })
    });
    let Some((inbox, dirty, in_flight)) = handles else {
        return;
    };
    in_flight.fetch_add(1, Ordering::SeqCst);
    std::thread::spawn(move || {
        let payload = work();
        if let Ok(mut guard) = inbox.lock() {
            guard.push(AsyncEnvelope {
                detached_id,
                payload,
            });
            dirty.store(true, Ordering::Release);
        }
        in_flight.fetch_sub(1, Ordering::SeqCst);
    });
}

fn apply_async_payload(ui: &mut PanelUiState, payload: AsyncPayload) {
    match payload {
        AsyncPayload::LanScan(res) => {
            ui.lan_scan = Some(res);
            ui.busy_lan = false;
        }
        AsyncPayload::BonjourScan(res) => {
            ui.bonjour_scan = Some(res);
            ui.busy_lan = false;
        }
        AsyncPayload::UpnpScan(res) => {
            ui.upnp_scan = Some(res);
            ui.busy_lan = false;
        }
        AsyncPayload::PingTool(r) => {
            ui.ping_tool = Some(r);
            ui.busy_tool = false;
            ui.busy_tool_label = None;
        }
        AsyncPayload::DnsTool(r) => {
            ui.dns_tool = Some(r);
            ui.busy_tool = false;
            ui.busy_tool_label = None;
        }
        AsyncPayload::PortTool(r) => {
            ui.port_tool = Some(r);
            ui.busy_tool = false;
            ui.busy_tool_label = None;
        }
        AsyncPayload::RouteTool(r) => {
            ui.route_tool = Some(r);
            ui.busy_tool = false;
            ui.busy_tool_label = None;
        }
        AsyncPayload::WhoisTool(r) => {
            ui.whois_tool = Some(r);
            ui.busy_tool = false;
            ui.busy_tool_label = None;
        }
        AsyncPayload::MacTool(r) => {
            ui.mac_tool = Some(r);
            ui.busy_tool = false;
            ui.busy_tool_label = None;
        }
        AsyncPayload::IpCalcTool(r) => {
            ui.ipcalc_tool = Some(r);
            ui.busy_tool = false;
            ui.busy_tool_label = None;
        }
        AsyncPayload::SpeedTest(res) => {
            ui.speed_test = Some(res);
            ui.busy_speed = false;
        }
        AsyncPayload::Iperf3(res) => {
            ui.iperf3_result = Some(res);
            ui.busy_iperf3 = false;
        }
        AsyncPayload::DiskBench(res) => {
            ui.disk_bench_result = Some(res);
            ui.busy_disk_bench = false;
        }
        AsyncPayload::SysBench(res) => {
            ui.sys_bench_result = Some(res);
            ui.busy_sys_bench = false;
        }
        AsyncPayload::Triage(rep) => {
            ui.triage_report = Some(rep);
            ui.busy_triage = false;
        }
        AsyncPayload::SpaceMap {
            result,
            push_target,
            reset_stack,
        } => {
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
        AsyncPayload::Inspector(ins) => {
            ui.inspector = Some(ins);
            ui.busy_inspector = false;
        }
        AsyncPayload::InspectorElevated(res) => {
            ui.busy_inspector = false;
            match res {
                Ok(ins) => {
                    ui.inspector = Some(ins);
                    ui.copied_toast = Some("Admin scan complete".into());
                }
                Err(msg) => {
                    ui.copied_toast = Some(msg);
                }
            }
        }
        AsyncPayload::NetInfo(ni) => {
            ui.net_info = Some(ni);
        }
        AsyncPayload::ExternalIps(ext) => {
            let info = ui
                .net_info
                .get_or_insert_with(ostat_core::net_analyzer::collect_network_info);
            if ext.ipv4.is_some() {
                info.connection.external_ipv4 = ext.ipv4;
            }
            if ext.ipv6.is_some() {
                info.connection.external_ipv6 = ext.ipv6;
            }
            ui.busy_ext_ip = false;
        }
        AsyncPayload::PublicIpGeo(g) => {
            ui.public_ip_geo = Some(g);
            ui.busy_ext_ip = false;
        }
        AsyncPayload::ProcessDetail(pid, det_opt) => {
            ui.busy_proc_detail = false;
            if ui.active_flyout == Some(DetailChartKind::ProcessInspector(pid)) {
                ui.proc_detail = det_opt;
            }
        }
        AsyncPayload::Devices(snap) => {
            ui.busy_devices = false;
            ui.devices_snapshot = Some(snap);
        }
        AsyncPayload::MeshScan(peers) => {
            let dir = AppConfig::config_dir();
            let mut ts = ostat_core::peer_mesh::PeerTrustStore::load(&dir);
            let mut changed = false;
            for d in &peers {
                if let Some(did) = &d.id {
                    if let Some(p) = ts.peers.iter_mut().find(|p| &p.id == did) {
                        if (p.name.is_empty() || p.name == "localhost") && !d.name.is_empty() {
                            p.name = d.name.clone();
                            changed = true;
                        }
                        if p.last_port != d.port {
                            p.last_port = d.port;
                            changed = true;
                        }
                        if !d.host.is_empty() && p.last_host != d.host {
                            p.last_host = d.host.clone();
                            changed = true;
                        }
                    }
                }
            }
            if changed {
                let _ = ts.save(&dir);
            }
            let paired_ids: std::collections::HashSet<String> =
                ts.peers.iter().map(|p| p.id.clone()).collect();
            ui.mesh_discovered_peers = peers
                .into_iter()
                .filter(|d| !d.id.as_deref().map(|id| paired_ids.contains(id)).unwrap_or(false))
                .collect();
            ui.mesh_paired_peers = ts.peers;
            ui.busy_mesh_scan = false;
        }
        AsyncPayload::MeshPaired(res) => {
            ui.mesh_paired_peers = ostat_core::peer_mesh::PeerTrustStore::load(&AppConfig::config_dir()).peers;
            match res {
                Ok(p) => {
                    ui.copied_toast = Some(format!("Paired with {}", p.name));
                }
                Err(msg) => {
                    ui.copied_toast = Some(format!("Pair failed: {msg}"));
                }
            }
        }
    }
}

fn poll_async_progress() {
    // Ultra-fast 0% idle path: check two atomics before touching any mutex or UI
    let (redraw_pop, redraw_dets, redraw_fly) = STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(st) = guard.as_mut() else {
            return (false, Vec::new(), false);
        };
        let in_flight = st.async_in_flight.load(Ordering::Acquire);
        let dirty = st.async_dirty.swap(false, Ordering::AcqRel);
        if in_flight == 0 && !dirty {
            return (false, Vec::new(), false);
        }

        let mut pop_dirty = false;
        let mut det_ids: Vec<u64> = Vec::new();
        let mut fly_dirty = false;

        if dirty {
            let drained: Vec<AsyncEnvelope> = st
                .async_inbox
                .lock()
                .map(|mut q| std::mem::take(&mut *q))
                .unwrap_or_default();
            for env in drained {
                if matches!(env.payload, AsyncPayload::ProcessDetail(_, _) | AsyncPayload::Devices(_)) {
                    fly_dirty = true;
                }
                if let Some(id) = env.detached_id {
                    if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                        apply_async_payload(&mut d.ui, env.payload);
                        if !det_ids.contains(&id) {
                            det_ids.push(id);
                        }
                    }
                } else {
                    apply_async_payload(&mut st.popover.ui, env.payload);
                    pop_dirty = true;
                }
            }
        }

        if in_flight > 0 {
            if st.popover.open_kind.is_some() && st.popover.ui.any_busy() {
                st.popover.ui.anim_tick = st.popover.ui.anim_tick.wrapping_add(1);
                pop_dirty = true;
            }
            for d in &mut st.detached {
                if d.ui.any_busy() {
                    d.ui.anim_tick = d.ui.anim_tick.wrapping_add(1);
                    if !det_ids.contains(&d.id) {
                        det_ids.push(d.id);
                    }
                }
            }
        }

        (
            pop_dirty && st.popover.open_kind.is_some(),
            det_ids,
            fly_dirty && st.flyout.active_kind.is_some(),
        )
    });

    if redraw_pop {
        redraw_popover_only();
    }
    for id in redraw_dets {
        redraw_detached(id);
    }
    if redraw_fly {
        redraw_flyout_only();
    }
}

thread_local! {
    static STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

extern_class!(
    #[unsafe(super(NSObject))]
    #[name = "NSView"]
    struct RawNSView;
);

// ---------------------------------------------------------------------------
// Custom Interactive Popover NSView
// ---------------------------------------------------------------------------
define_class!(
    #[unsafe(super(RawNSView))]
    #[name = "OStatPopoverView"]
    struct OStatPopoverView;

    impl OStatPopoverView {
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> Bool {
            Bool::YES
        }

        #[unsafe(method(isOpaque))]
        fn is_opaque(&self) -> Bool {
            Bool::NO
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: CGRect) {
            STATE.with(|cell| {
                let guard = cell.borrow();
                if let Some(st) = guard.as_ref() {
                    if let Some(img) = &st.popover.current_image {
                        unsafe {
                            let bounds: CGRect = msg_send![self, bounds];
                            let zero = CGRect::default();
                            // NSCompositingOperationSourceOver = 2
                            let _: () = msg_send![
                                &**img,
                                drawInRect: bounds,
                                fromRect: zero,
                                operation: 2usize,
                                fraction: 1.0f64
                            ];
                        }
                    }
                }
            });
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: *mut AnyObject) {
            let pt = event_local_point(self as *const Self as *const AnyObject, event);
            let screen_pt = mouse_screen_location();
            STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                if let Some(st) = guard.as_mut() {
                    let frame: CGRect = unsafe { msg_send![&*st.popover.panel, frame] };
                    st.popover.drag_start_screen = Some(screen_pt);
                    st.popover.win_start_origin = frame.origin;
                    st.popover.did_drag = false;
                    st.popover.detached_drag_id = None;
                    st.popover.pending_action = st
                        .popover
                        .hits
                        .iter()
                        .rev()
                        .find(|h| h.rect.contains(pt.x, pt.y))
                        .map(|h| h.action.clone());
                }
            });
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, _event: *mut AnyObject) {
            let screen_pt = mouse_screen_location();
            let drag_info = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                let start = st.popover.drag_start_screen?;
                let dx = screen_pt.x - start.x;
                let dy = screen_pt.y - start.y;
                if !st.popover.did_drag && (dx * dx + dy * dy).sqrt() < 7.0 {
                    return None;
                }
                st.popover.did_drag = true;
                st.popover.pending_action = None;
                let target_origin = CGPoint {
                    x: st.popover.win_start_origin.x + dx,
                    y: st.popover.win_start_origin.y + dy,
                };
                Some((st.popover.detached_drag_id, target_origin))
            });

            if let Some((existing_det, target_origin)) = drag_info {
                close_flyout();
                if let Some(det_id) = existing_det {
                    move_detached_window(det_id, target_origin);
                } else if let Some(new_id) = detach_current_popover((0.0, 0.0), false) {
                    STATE.with(|cell| {
                        if let Some(st) = cell.borrow_mut().as_mut() {
                            st.popover.detached_drag_id = Some(new_id);
                        }
                    });
                    move_detached_window(new_id, target_origin);
                }
            }
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: *mut AnyObject) {
            let (act, order_out_panel): (Option<UiAction>, Option<usize>) = STATE.with(|cell| {
                let Ok(mut guard) = cell.try_borrow_mut() else {
                    return (None, None);
                };
                let Some(st) = guard.as_mut() else {
                    return (None, None);
                };
                let was_drag = st.popover.did_drag;
                let det_created = st.popover.detached_drag_id.take();
                st.popover.drag_start_screen = None;
                st.popover.did_drag = false;
                let panel_ptr = if det_created.is_some() {
                    st.popover.open_kind = None;
                    Some(&*st.popover.panel as *const AnyObject as usize)
                } else {
                    None
                };
                let a = if was_drag {
                    st.popover.pending_action = None;
                    None
                } else {
                    st.popover.pending_action.take()
                };
                (a, panel_ptr)
            });
            // Order out strictly AFTER releasing STATE borrow so windowDidResignKey cannot re-enter!
            if let Some(ptr_val) = order_out_panel {
                unsafe {
                    let panel = ptr_val as *const AnyObject;
                    let _: () = msg_send![panel, orderOut: ptr::null::<AnyObject>()];
                    let _: () = msg_send![panel, setAlphaValue: 1.0f64];
                }
            }
            if let Some(a) = act {
                handle_ui_action_for(a, None);
            }
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: *mut AnyObject) {
            let pt = event_local_point(self as *const Self as *const AnyObject, event);
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.popover.ui.hover_pos = Some((pt.x, pt.y));
                }
            });
            redraw_popover_only();
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: *mut AnyObject) {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.popover.ui.hover_pos = None;
                }
            });
            redraw_popover_only();
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: *mut AnyObject) {
            if handle_quick_search_key(event, None) {
                return;
            }
            let keycode: u16 = unsafe { msg_send![event, keyCode] };
            if keycode == 53 {
                // Escape closes popover
                close_popover();
            }
        }
    }
);

// ---------------------------------------------------------------------------
// Custom Interactive Detached Desktop Widget NSView
// ---------------------------------------------------------------------------
define_class!(
    #[unsafe(super(RawNSView))]
    #[name = "OStatDetachedView"]
    struct OStatDetachedView;

    impl OStatDetachedView {
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> Bool {
            Bool::YES
        }

        #[unsafe(method(isOpaque))]
        fn is_opaque(&self) -> Bool {
            Bool::NO
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: CGRect) {
            let self_ptr = self as *const Self as usize;
            STATE.with(|cell| {
                let guard = cell.borrow();
                if let Some(st) = guard.as_ref() {
                    if let Some(det) = st
                        .detached
                        .iter()
                        .find(|d| (&*d.canvas_view as *const OStatDetachedView as usize) == self_ptr)
                    {
                        if let Some(img) = &det.current_image {
                            unsafe {
                                let bounds: CGRect = msg_send![self, bounds];
                                let zero = CGRect::default();
                                let _: () = msg_send![
                                    &**img,
                                    drawInRect: bounds,
                                    fromRect: zero,
                                    operation: 2usize,
                                    fraction: 1.0f64
                                ];
                            }
                        }
                    }
                }
            });
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: *mut AnyObject) {
            let self_ptr = self as *const Self as usize;
            let pt = event_local_point(self as *const Self as *const AnyObject, event);
            let screen_pt = mouse_screen_location();
            let click_count: isize = unsafe { msg_send![event, clickCount] };
            let mut dbl_collapse_id: Option<u64> = None;
            let mut dbl_reset_resize_id: Option<u64> = None;
            STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                if let Some(st) = guard.as_mut() {
                    if let Some(det) = st
                        .detached
                        .iter_mut()
                        .find(|d| (&*d.canvas_view as *const OStatDetachedView as usize) == self_ptr)
                    {
                        let frame: CGRect = unsafe { msg_send![&*det.panel, frame] };
                        let in_resize_grip = !det.ui.collapsed
                            && ((pt.x >= frame.size.width - 22.0 && pt.y <= 22.0)
                                || (pt.x >= frame.size.width - 6.0 && pt.y < frame.size.height - 24.0));
                        if click_count == 2 && in_resize_grip {
                            det.ui.panel_width_override = None;
                            det.ui.panel_max_height = None;
                            det.ui.scroll_offset = 0.0;
                            dbl_reset_resize_id = Some(det.id);
                            det.drag_start_screen = None;
                            det.resizing = false;
                            det.pending_action = None;
                            det.did_drag = false;
                            return;
                        }
                        if in_resize_grip {
                            det.drag_start_screen = Some(screen_pt);
                            det.win_start_origin = frame.origin;
                            det.resizing = true;
                            det.resize_start_w = det.ui.panel_width_override.unwrap_or(frame.size.width);
                            det.resize_start_h = det.ui.panel_max_height.unwrap_or(frame.size.height);
                            det.pending_action = None;
                            det.did_drag = false;
                            return;
                        }
                        if click_count == 2 && (det.ui.collapsed || pt.y >= frame.size.height - 20.0) {
                            dbl_collapse_id = Some(det.id);
                            det.drag_start_screen = None;
                            det.resizing = false;
                            det.pending_action = None;
                            det.did_drag = false;
                            return;
                        }
                        det.resizing = false;
                        det.drag_start_screen = Some(screen_pt);
                        det.win_start_origin = frame.origin;
                        det.did_drag = false;
                        det.pending_action = det
                            .hits
                            .iter()
                            .rev()
                            .find(|h| h.rect.contains(pt.x, pt.y))
                            .map(|h| h.action.clone());
                    }
                }
            });
            if let Some(id) = dbl_collapse_id {
                handle_ui_action_for(UiAction::ToggleCollapseDetached, Some(id));
            }
            if let Some(id) = dbl_reset_resize_id {
                redraw_detached(id);
            }
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: *mut AnyObject) {
            let self_ptr = self as *const Self as usize;
            let screen_pt = mouse_screen_location();
            // Holding Option (1 << 19) temporarily bypasses magnetic snapping for free placement.
            let mod_flags: usize = unsafe { msg_send![event, modifierFlags] };
            let bypass_snap = (mod_flags & (1 << 19)) != 0;
            let resized_id = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                let cur_idx = st
                    .detached
                    .iter()
                    .position(|d| (&*d.canvas_view as *const OStatDetachedView as usize) == self_ptr)?;
                let start = st.detached[cur_idx].drag_start_screen?;
                let dx = screen_pt.x - start.x;
                let dy = screen_pt.y - start.y;
                if st.detached[cur_idx].resizing {
                    st.detached[cur_idx].did_drag = true;
                    let new_w = (st.detached[cur_idx].resize_start_w + dx).clamp(320.0, 680.0);
                    let new_h = (st.detached[cur_idx].resize_start_h - dy).clamp(280.0, 960.0);
                    st.detached[cur_idx].ui.panel_width_override = Some(new_w);
                    st.detached[cur_idx].ui.panel_max_height = Some(new_h);
                    return Some(Some(st.detached[cur_idx].id));
                }
                if !st.detached[cur_idx].did_drag && (dx * dx + dy * dy).sqrt() < 4.0 {
                    return None;
                }
                st.detached[cur_idx].did_drag = true;
                st.detached[cur_idx].pending_action = None;

                let cur_frame: CGRect = unsafe { msg_send![&*st.detached[cur_idx].panel, frame] };
                let mut origin = CGPoint {
                    x: st.detached[cur_idx].win_start_origin.x + dx,
                    y: st.detached[cur_idx].win_start_origin.y + dy,
                };
                if !bypass_snap {
                    let other_frames: Vec<CGRect> = st
                        .detached
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| *i != cur_idx)
                        .map(|(_, d)| unsafe { msg_send![&*d.panel, frame] })
                        .collect();
                    origin = compute_snapped_origin(origin, cur_frame.size, &other_frames);
                }
                unsafe {
                    let _: () = msg_send![&*st.detached[cur_idx].panel, setFrameOrigin: origin];
                }
                Some(None)
            });
            if let Some(opt_id) = resized_id {
                close_flyout();
                if let Some(id) = opt_id {
                    redraw_detached(id);
                }
            }
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: *mut AnyObject) {
            let self_ptr = self as *const Self as usize;
            let res = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                let det = st
                    .detached
                    .iter_mut()
                    .find(|d| (&*d.canvas_view as *const OStatDetachedView as usize) == self_ptr)?;
                let id = det.id;
                let was_drag = det.did_drag || det.resizing;
                det.drag_start_screen = None;
                det.did_drag = false;
                det.resizing = false;
                if was_drag {
                    det.pending_action = None;
                    None
                } else {
                    det.pending_action.take().map(|a| (id, a))
                }
            });
            if let Some((det_id, act)) = res {
                handle_ui_action_for(act, Some(det_id));
            }
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: *mut AnyObject) {
            let self_ptr = self as *const Self as usize;
            let pt = event_local_point(self as *const Self as *const AnyObject, event);
            let det_id = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                let det = st
                    .detached
                    .iter_mut()
                    .find(|d| (&*d.canvas_view as *const OStatDetachedView as usize) == self_ptr)?;
                det.ui.hover_pos = Some((pt.x, pt.y));
                Some(det.id)
            });
            if let Some(id) = det_id {
                redraw_detached(id);
            }
        }

        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: *mut AnyObject) {
            let self_ptr = self as *const Self as usize;
            let dy: f64 = unsafe { msg_send![event, scrollingDeltaY] };
            let det_id = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                let det = st
                    .detached
                    .iter_mut()
                    .find(|d| (&*d.canvas_view as *const OStatDetachedView as usize) == self_ptr)?;
                if det.kind != PanelKind::Devices {
                    return None;
                }
                let max_s = crate::panels::devices_max_scroll(&det.ui);
                if max_s <= 0.0 {
                    return None;
                }
                let prev = det.ui.scroll_offset;
                let next = (prev - dy * 1.4).clamp(0.0, max_s);
                det.ui.scroll_offset = next;
                if (next - prev).abs() > 0.25 {
                    Some(det.id)
                } else {
                    None
                }
            });
            if let Some(id) = det_id {
                redraw_detached(id);
            }
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: *mut AnyObject) {
            let self_ptr = self as *const Self as usize;
            let det_id = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                let det = st
                    .detached
                    .iter_mut()
                    .find(|d| (&*d.canvas_view as *const OStatDetachedView as usize) == self_ptr)?;
                det.ui.hover_pos = None;
                Some(det.id)
            });
            if let Some(id) = det_id {
                redraw_detached(id);
            }
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: *mut AnyObject) {
            let self_ptr = self as *const Self as usize;
            let det_id = STATE.with(|cell| {
                let guard = cell.borrow();
                let st = guard.as_ref()?;
                st.detached
                    .iter()
                    .find(|d| (&*d.canvas_view as *const OStatDetachedView as usize) == self_ptr)
                    .map(|d| d.id)
            });
            let _ = handle_quick_search_key(event, det_id);
        }
    }
);

// ---------------------------------------------------------------------------
// Custom Interactive Expanded Chart Flyout NSView
// ---------------------------------------------------------------------------
define_class!(
    #[unsafe(super(RawNSView))]
    #[name = "OStatFlyoutView"]
    struct OStatFlyoutView;

    impl OStatFlyoutView {
        #[unsafe(method(isOpaque))]
        fn is_opaque(&self) -> Bool {
            Bool::NO
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: CGRect) {
            STATE.with(|cell| {
                let guard = cell.borrow();
                if let Some(st) = guard.as_ref() {
                    if let Some(img) = &st.flyout.current_image {
                        unsafe {
                            let bounds: CGRect = msg_send![self, bounds];
                            let zero = CGRect::default();
                            let _: () = msg_send![
                                &**img,
                                drawInRect: bounds,
                                fromRect: zero,
                                operation: 2usize,
                                fraction: 1.0f64
                            ];
                        }
                    }
                }
            });
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: *mut AnyObject) {
            let pt = event_local_point(self as *const Self as *const AnyObject, event);
            let act_and_src = STATE.with(|cell| {
                let guard = cell.borrow();
                guard.as_ref().and_then(|st| {
                    let src_det = match st.flyout.source {
                        Some(FlyoutSource::Detached(id)) => Some(id),
                        _ => None,
                    };
                    st.flyout
                        .hits
                        .iter()
                        .rev()
                        .find(|h| h.rect.contains(pt.x, pt.y))
                        .map(|h| (h.action.clone(), src_det))
                })
            });
            if let Some((a, src_det)) = act_and_src {
                handle_ui_action_for(a, src_det);
            }
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: *mut AnyObject) {
            let pt = event_local_point(self as *const Self as *const AnyObject, event);
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.flyout.hover_pos = Some((pt.x, pt.y));
                }
            });
            redraw_flyout_only();
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: *mut AnyObject) {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.flyout.hover_pos = None;
                }
            });
            redraw_flyout_only();
        }
    }
);

// ---------------------------------------------------------------------------
// Custom Interactive Settings NSView
// ---------------------------------------------------------------------------
define_class!(
    #[unsafe(super(RawNSView))]
    #[name = "OStatSettingsView"]
    struct OStatSettingsView;

    impl OStatSettingsView {
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> Bool {
            Bool::YES
        }

        #[unsafe(method(isOpaque))]
        fn is_opaque(&self) -> Bool {
            Bool::NO
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: CGRect) {
            STATE.with(|cell| {
                let guard = cell.borrow();
                if let Some(st) = guard.as_ref() {
                    if let Some(img) = &st.settings.current_image {
                        unsafe {
                            let bounds: CGRect = msg_send![self, bounds];
                            let zero = CGRect::default();
                            let _: () = msg_send![
                                &**img,
                                drawInRect: bounds,
                                fromRect: zero,
                                operation: 2usize,
                                fraction: 1.0f64
                            ];
                        }
                    }
                }
            });
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: *mut AnyObject) {
            let pt = event_local_point(self as *const Self as *const AnyObject, event);
            let action = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                st.settings.dragging_token = None;
                st.settings.did_drag_token = false;
                st.settings.pending_token_remove = None;
                let hit_act = st
                    .settings
                    .hits
                    .iter()
                    .rev()
                    .find(|h| h.rect.contains(pt.x, pt.y))
                    .map(|h| h.action.clone());
                if let Some(UiAction::RemoveMenubarToken(mod_id, idx)) = hit_act {
                    // Defer removal until mouseUp so horizontal drag reorders tokens live!
                    st.settings.dragging_token = Some((mod_id, idx));
                    st.settings.drag_start_x = pt.x;
                    st.settings.pending_token_remove = Some(UiAction::RemoveMenubarToken(mod_id, idx));
                    return None;
                }
                hit_act
            });
            if let Some(act) = action {
                handle_ui_action(act);
            } else {
                let closed = STATE.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    if let Some(st) = guard.as_mut() {
                        if st.settings.dragging_token.is_none() && st.settings.ui.token_picker_open {
                            st.settings.ui.token_picker_open = false;
                            st.settings.ui.token_picker_scroll = 0.0;
                            return true;
                        }
                    }
                    false
                });
                if closed {
                    redraw_settings();
                }
            }
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: *mut AnyObject) {
            let pt = event_local_point(self as *const Self as *const AnyObject, event);
            let swapped = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let Some(st) = guard.as_mut() else {
                    return false;
                };
                let Some((mod_id, cur_idx)) = st.settings.dragging_token else {
                    return false;
                };
                if !st.settings.did_drag_token && (pt.x - st.settings.drag_start_x).abs() < 6.0 {
                    return false;
                }
                st.settings.did_drag_token = true;
                st.settings.pending_token_remove = None;
                // Find token hit rect under current X
                let mut target_idx = cur_idx;
                for h in &st.settings.hits {
                    if let UiAction::RemoveMenubarToken(mid, idx) = h.action {
                        if mid == mod_id && pt.x >= h.rect.origin.x && pt.x <= h.rect.origin.x + h.rect.size.width {
                            target_idx = idx;
                            break;
                        }
                    }
                }
                if target_idx != cur_idx {
                    let list = st.config.tokens_for_mut(mod_id);
                    if cur_idx < list.len() && target_idx < list.len() {
                        let item = list.remove(cur_idx);
                        list.insert(target_idx, item);
                        st.config.save();
                        st.settings.dragging_token = Some((mod_id, target_idx));
                        return true;
                    }
                }
                false
            });
            if swapped {
                update_all();
                redraw_settings();
            }
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: *mut AnyObject) {
            let act = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                let was_drag = st.settings.did_drag_token;
                st.settings.dragging_token = None;
                st.settings.did_drag_token = false;
                if was_drag {
                    st.settings.pending_token_remove = None;
                    None
                } else {
                    st.settings.pending_token_remove.take()
                }
            });
            if let Some(a) = act {
                handle_ui_action(a);
            }
        }

        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: *mut AnyObject) {
            let dy: f64 = unsafe { msg_send![event, scrollingDeltaY] };
            let changed = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let Some(st) = guard.as_mut() else {
                    return false;
                };
                if !st.settings.ui.token_picker_open {
                    return false;
                }
                let Some(mod_id) = active_module_id(st.settings.ui.active_tab) else {
                    return false;
                };
                let max_s = token_picker_max_scroll(mod_id);
                if max_s <= 0.0 {
                    return false;
                }
                let prev = st.settings.ui.token_picker_scroll;
                let next = (prev - dy * 1.6).clamp(0.0, max_s);
                st.settings.ui.token_picker_scroll = next;
                (next - prev).abs() > 0.1
            });
            if changed {
                redraw_settings();
            }
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: *mut AnyObject) {
            let pt = event_local_point(self as *const Self as *const AnyObject, event);
            let changed = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                if let Some(st) = guard.as_mut() {
                    let prev = st.settings.ui.hover_pos;
                    let prev_hit = prev.and_then(|(px, py)| st.settings.hits.iter().position(|h| h.rect.contains(px, py)));
                    let next_hit = st.settings.hits.iter().position(|h| h.rect.contains(pt.x, pt.y));
                    st.settings.ui.hover_pos = Some((pt.x, pt.y));
                    return prev_hit != next_hit;
                }
                false
            });
            if changed {
                redraw_settings();
            }
        }
    }
);

// ---------------------------------------------------------------------------
// Main Objective-C Action Controller
// ---------------------------------------------------------------------------
define_class!(
    #[unsafe(super(NSObject))]
    #[name = "OStatController"]
    struct OStatController;

    impl OStatController {
        #[unsafe(method(onTick:))]
        fn on_tick(&self, _timer: *mut AnyObject) {
            autoreleasepool(|_| update_all());
        }

        #[unsafe(method(onProgressTick:))]
        fn on_progress_tick(&self, _timer: *mut AnyObject) {
            autoreleasepool(|_| poll_async_progress());
        }

        #[unsafe(method(onStatusClick:))]
        fn on_status_click(&self, sender: *mut AnyObject) {
            if sender.is_null() {
                return;
            }
            // If Command (⌘) is held, let macOS handle native menu bar icon dragging/reordering without opening popover!
            let mods: usize = unsafe { msg_send![class!(NSEvent), modifierFlags] };
            if (mods & (1usize << 20)) != 0 {
                return;
            }
            let tag: isize = unsafe { msg_send![sender, tag] };
            let kind = tag_to_panel(tag);

            // Find screen coordinates of the clicked NSStatusBarButton
            let (anchor_x, anchor_top_y) = unsafe {
                let win: *mut AnyObject = msg_send![sender, window];
                if !win.is_null() {
                    let frame: CGRect = msg_send![win, frame];
                    (frame.origin.x + frame.size.width * 0.5, frame.origin.y - 4.0)
                } else {
                    (600.0, 900.0)
                }
            };

            toggle_popover(kind, anchor_x, anchor_top_y);
        }

        #[unsafe(method(windowDidResignKey:))]
        fn window_did_resign_key(&self, _notif: *mut AnyObject) {
            // If STATE is currently borrowed, this resignKey was triggered programmatically
            // by our own orderOut:/detach/toggle code — do not re-enter!
            let can_borrow = STATE.with(|cell| cell.try_borrow().is_ok());
            if !can_borrow {
                return;
            }
            // Keep attached popover open if user clicked inside the expanded chart flyout
            if !is_mouse_near_flyout() {
                close_popover();
            }
        }
    }
);

fn mouse_screen_location() -> CGPoint {
    unsafe { msg_send![class!(NSEvent), mouseLocation] }
}

/// Attaches an active-always `NSTrackingArea` so hovering over charts works even on unfocused detached desktop panels!
fn install_tracking_area(view: *const AnyObject) {
    unsafe {
        // NSTrackingMouseEnteredAndExited (0x01) | NSTrackingMouseMoved (0x02) |
        // NSTrackingActiveAlways (0x80) | NSTrackingInVisibleRect (0x200)
        let opts: usize = 0x01 | 0x02 | 0x80 | 0x200;
        let alloc: *mut AnyObject = msg_send![class!(NSTrackingArea), alloc];
        let zero = CGRect::default();
        let area: *mut AnyObject = msg_send![
            alloc,
            initWithRect: zero,
            options: opts,
            owner: view,
            userInfo: ptr::null::<AnyObject>()
        ];
        if !area.is_null() {
            let _: () = msg_send![view, addTrackingArea: area];
            let _: () = msg_send![area, release];
        }
    }
}

fn rect_contains_padded(r: CGRect, pt: CGPoint, pad: f64) -> bool {
    pt.x >= r.origin.x - pad
        && pt.x <= r.origin.x + r.size.width + pad
        && pt.y >= r.origin.y - pad
        && pt.y <= r.origin.y + r.size.height + pad
}

fn is_mouse_near_flyout() -> bool {
    let pt = mouse_screen_location();
    STATE.with(|cell| {
        let Ok(guard) = cell.try_borrow() else {
            return false;
        };
        let Some(st) = guard.as_ref() else {
            return false;
        };
        if st.flyout.active_kind.is_none() {
            return false;
        }
        let frame: CGRect = unsafe { msg_send![&*st.flyout.panel, frame] };
        rect_contains_padded(frame, pt, 16.0)
    })
}

#[allow(dead_code)]
fn is_mouse_near_flyout_source() -> bool {
    let pt = mouse_screen_location();
    STATE.with(|cell| {
        let guard = cell.borrow();
        let Some(st) = guard.as_ref() else {
            return false;
        };
        match st.flyout.source {
            Some(FlyoutSource::Popover) if st.popover.open_kind.is_some() => {
                let frame: CGRect = unsafe { msg_send![&*st.popover.panel, frame] };
                rect_contains_padded(frame, pt, 16.0)
            }
            Some(FlyoutSource::Detached(id)) => {
                if let Some(det) = st.detached.iter().find(|d| d.id == id) {
                    let frame: CGRect = unsafe { msg_send![&*det.panel, frame] };
                    rect_contains_padded(frame, pt, 16.0)
                } else {
                    false
                }
            }
            _ => false,
        }
    })
}

fn panel_to_tag(k: PanelKind) -> isize {
    match k {
        PanelKind::Cpu => 1,
        PanelKind::Memory => 2,
        PanelKind::Disks => 3,
        PanelKind::Network => 4,
        PanelKind::Sensors => 5,
        PanelKind::Battery => 6,
        PanelKind::Time => 7,
        PanelKind::Weather => 8,
        PanelKind::Astronomy => 9,
        PanelKind::Combined => 10,
        PanelKind::Devices => 11,
        PanelKind::Search => 12,
    }
}

fn tag_to_panel(t: isize) -> PanelKind {
    match t {
        1 => PanelKind::Cpu,
        2 => PanelKind::Memory,
        3 => PanelKind::Disks,
        4 => PanelKind::Network,
        5 => PanelKind::Sensors,
        6 => PanelKind::Battery,
        7 => PanelKind::Time,
        8 => PanelKind::Weather,
        9 => PanelKind::Astronomy,
        11 => PanelKind::Devices,
        12 => PanelKind::Search,
        _ => PanelKind::Combined,
    }
}

fn event_local_point(view: *const AnyObject, event: *mut AnyObject) -> CGPoint {
    unsafe {
        let win_pt: CGPoint = msg_send![event, locationInWindow];
        msg_send![view, convertPoint: win_pt, fromView: ptr::null::<AnyObject>()]
    }
}

fn ns_string(s: &str) -> Retained<AnyObject> {
    let c = CString::new(s).unwrap_or_else(|_| CString::new("").unwrap());
    unsafe {
        let obj: *mut AnyObject = msg_send![
            class!(NSString),
            stringWithUTF8String: c.as_ptr() as *const c_char
        ];
        Retained::retain(obj).expect("NSString")
    }
}

fn ns_image_from_cg(img: &OwnedCgImage) -> Option<Retained<AnyObject>> {
    unsafe {
        let alloc: *mut AnyObject = msg_send![class!(NSImage), alloc];
        let obj: *mut AnyObject = msg_send![
            alloc,
            initWithCGImage: img.ptr as *const c_void,
            size: img.logical_size
        ];
        Retained::from_raw(obj)
    }
}

fn copy_to_pasteboard(text: &str) {
    unsafe {
        let pb: *mut AnyObject = msg_send![class!(NSPasteboard), generalPasteboard];
        let _: isize = msg_send![pb, clearContents];
        let ns = ns_string(text);
        let ptype = ns_string("public.utf8-plain-text");
        let _: Bool = msg_send![pb, setString: &*ns, forType: &*ptype];
    }
}

fn is_dark_menubar() -> bool {
    unsafe {
        let defaults: *mut AnyObject = msg_send![class!(NSUserDefaults), standardUserDefaults];
        let key = ns_string("AppleInterfaceStyle");
        let val: *mut AnyObject = msg_send![defaults, stringForKey: &*key];
        !val.is_null()
    }
}

fn menubar_text_color() -> Rgba {
    if is_dark_menubar() {
        Rgba(0.97, 0.98, 1.0, 0.98)
    } else {
        Rgba(0.09, 0.11, 0.15, 0.96)
    }
}

/// Register a subclass of `NSView` dynamically? Wait — `OStatPopoverView` and `OStatSettingsView`
/// must inherit from `NSView`, not `NSObject`! Let's fix their superclass cleanly via an extern NSView!
// NOTE: See runtime class setup — `objc2::define_class!` accepts any `extern_class!` superclass.
// Let's check: we can attach our view as `NSImageView` OR define `NSView` via `objc2::extern_class!`!

fn panel_autosave_name(k: PanelKind) -> &'static str {
    match k {
        PanelKind::Cpu => "OStatMenus.cpu",
        PanelKind::Memory => "OStatMenus.memory",
        PanelKind::Disks => "OStatMenus.disks",
        PanelKind::Network => "OStatMenus.network",
        PanelKind::Sensors => "OStatMenus.sensors",
        PanelKind::Battery => "OStatMenus.battery",
        PanelKind::Time => "OStatMenus.clock",
        PanelKind::Weather => "OStatMenus.weather",
        PanelKind::Astronomy => "OStatMenus.astronomy",
        PanelKind::Combined => "OStatMenus.combined",
        PanelKind::Devices => "OStatMenus.devices",
        PanelKind::Search => "OStatMenus.search",
    }
}

fn set_module_enabled(cfg: &mut AppConfig, k: PanelKind, on: bool) {
    match k {
        PanelKind::Cpu => cfg.show_cpu = on,
        PanelKind::Memory => cfg.show_memory = on,
        PanelKind::Disks => cfg.show_disks = on,
        PanelKind::Network => cfg.show_network = on,
        PanelKind::Sensors => cfg.show_sensors = on,
        PanelKind::Battery => cfg.show_battery = on,
        PanelKind::Time => cfg.show_clock = on,
        PanelKind::Weather => cfg.show_weather = on,
        PanelKind::Astronomy => cfg.show_astronomy = on,
        PanelKind::Combined => cfg.combined_mode = on,
        PanelKind::Devices => {}
        PanelKind::Search => cfg.show_search = on,
    }
}

fn create_status_slot(kind: PanelKind, ctrl: &OStatController) -> StatusSlot {
    unsafe {
        let bar: *mut AnyObject = msg_send![class!(NSStatusBar), systemStatusBar];
        let item_raw: *mut AnyObject =
            msg_send![bar, statusItemWithLength: NS_VARIABLE_STATUS_ITEM_LENGTH];
        let item = Retained::retain(item_raw).expect("NSStatusItem");
        // Unique autosaveName enables macOS to persist ⌘+drag menu bar icon order across restarts!
        let autosave = ns_string(panel_autosave_name(kind));
        let _: () = msg_send![&*item, setAutosaveName: &*autosave];
        // NSStatusItemBehaviorRemovalAllowed (1 << 1): allows ⌘+drag reordering & drag-off removal
        let _: () = msg_send![&*item, setBehavior: 2usize];
        let _: () = msg_send![&*item, setVisible: Bool::YES];
        let btn: *mut AnyObject = msg_send![&*item, button];
        if !btn.is_null() {
            let target_ptr: *const AnyObject = (ctrl as *const OStatController).cast();
            let _: () = msg_send![btn, setTarget: target_ptr];
            let _: () = msg_send![btn, setAction: sel!(onStatusClick:)];
            let _: () = msg_send![btn, setTag: panel_to_tag(kind)];
        }
        StatusSlot { kind, item }
    }
}

fn set_slot_image(slot: &StatusSlot, img: &OwnedCgImage) {
    if let Some(ns_img) = ns_image_from_cg(img) {
        unsafe {
            let btn: *mut AnyObject = msg_send![&*slot.item, button];
            if !btn.is_null() {
                let _: () = msg_send![btn, setImage: &*ns_img];
            }
        }
    }
}

fn glass_tint_nscolor(theme: ThemeId) -> Retained<AnyObject> {
    let (r, g, b, a) = match theme {
        ThemeId::LiquidGlassDark => (0.05, 0.08, 0.16, 0.18),
        ThemeId::LiquidGlassLight => (0.96, 0.98, 1.00, 0.16),
        ThemeId::MidnightOled => (0.02, 0.03, 0.05, 0.34),
        ThemeId::NordFrost => (0.14, 0.18, 0.26, 0.22),
        ThemeId::SunsetGlass => (0.18, 0.09, 0.14, 0.22),
    };
    unsafe {
        let col: *mut AnyObject = msg_send![
            class!(NSColor),
            colorWithRed: r as f64,
            green: g as f64,
            blue: b as f64,
            alpha: a as f64
        ];
        Retained::retain(col).expect("NSColor")
    }
}

fn update_window_appearance(window: &AnyObject, theme: ThemeId) {
    unsafe {
        let name = if theme.is_light() {
            ns_string("NSAppearanceNameAqua")
        } else {
            ns_string("NSAppearanceNameDarkAqua")
        };
        let app: *mut AnyObject = msg_send![class!(NSAppearance), appearanceNamed: &*name];
        if !app.is_null() {
            let _: () = msg_send![window, setAppearance: app];
        }
    }
}

fn frame_differs(a: CGRect, b: CGRect) -> bool {
    (a.origin.x - b.origin.x).abs() > 0.5
        || (a.origin.y - b.origin.y).abs() > 0.5
        || (a.size.width - b.size.width).abs() > 0.5
        || (a.size.height - b.size.height).abs() > 0.5
}

fn os_accessibility_reduce_transparency() -> bool {
    unsafe {
        let ws: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
        if ws.is_null() {
            return false;
        }
        let reduce: Bool = msg_send![ws, accessibilityDisplayShouldReduceTransparency];
        reduce.as_bool()
    }
}

/// Returns the `visibleFrame` of whichever connected monitor contains `pt`.
fn screen_visible_frame_for(pt: CGPoint) -> CGRect {
    unsafe {
        let screens: *mut AnyObject = msg_send![class!(NSScreen), screens];
        if !screens.is_null() {
            let count: usize = msg_send![screens, count];
            for i in 0..count {
                let scr: *mut AnyObject = msg_send![screens, objectAtIndex: i];
                if !scr.is_null() {
                    let f: CGRect = msg_send![scr, frame];
                    if pt.x >= f.origin.x
                        && pt.x <= f.origin.x + f.size.width
                        && pt.y >= f.origin.y
                        && pt.y <= f.origin.y + f.size.height
                    {
                        return msg_send![scr, visibleFrame];
                    }
                }
            }
        }
        let screen: *mut AnyObject = msg_send![class!(NSScreen), mainScreen];
        if !screen.is_null() {
            msg_send![screen, visibleFrame]
        } else {
            CGRect::new(0.0, 0.0, 1440.0, 900.0)
        }
    }
}

/// Magnetic Snap & Stack helper for ALL detached floating windows.
/// Supports horizontal vertical-side docking, vertical stacking, and edge alignment across all monitors.
fn compute_snapped_origin(
    proposed: CGPoint,
    size: crate::cg::CGSize,
    others: &[CGRect],
) -> CGPoint {
    const SNAP_DIST: f64 = 18.0;
    const SIDE_SNAP_DIST: f64 = 22.0;
    const STACK_GAP: f64 = 6.0;
    const SCREEN_MARGIN: f64 = 8.0;

    let mut x = proposed.x;
    let mut y = proposed.y;
    let mut best_dx = SNAP_DIST + 0.1;
    let mut best_dy = SNAP_DIST + 0.1;

    let mut try_snap_x = |target_x: f64, max_d: f64| {
        let d = (target_x - proposed.x).abs();
        if d <= max_d && d < best_dx {
            best_dx = d;
            x = target_x;
        }
    };
    let mut try_snap_y = |target_y: f64, max_d: f64| {
        let d = (target_y - proposed.y).abs();
        if d <= max_d && d < best_dy {
            best_dy = d;
            y = target_y;
        }
    };

    // 1. Active monitor visibleFrame edges (multi-display aware)
    let center = CGPoint {
        x: proposed.x + size.width * 0.5,
        y: proposed.y + size.height * 0.5,
    };
    let vis = screen_visible_frame_for(center);
    try_snap_x(vis.origin.x + SCREEN_MARGIN, SNAP_DIST);
    try_snap_x(vis.origin.x + vis.size.width - size.width - SCREEN_MARGIN, SNAP_DIST);
    try_snap_y(vis.origin.y + SCREEN_MARGIN, SNAP_DIST);
    try_snap_y(vis.origin.y + vis.size.height - size.height - SCREEN_MARGIN, SNAP_DIST);

    // 2. Other detached windows (horizontal vertical-side snap, vertical stack, top/bottom/left/right align)
    let my_top = proposed.y + size.height;
    let my_bot = proposed.y;
    for o in others {
        let o_top = o.origin.y + o.size.height;
        let o_bot = o.origin.y;
        let v_overlap = (my_top.min(o_top) - my_bot.max(o_bot)) > -24.0;
        let side_dist = if v_overlap { SIDE_SNAP_DIST } else { SNAP_DIST };

        // Horizontal snap on vertical sides (dock side-by-side)
        try_snap_x(o.origin.x + o.size.width + STACK_GAP, side_dist);
        try_snap_x(o.origin.x - size.width - STACK_GAP, side_dist);
        // Align left / right edges
        try_snap_x(o.origin.x, SNAP_DIST);
        try_snap_x(o.origin.x + o.size.width - size.width, SNAP_DIST);

        // Vertical stacking (directly below / directly above)
        try_snap_y(o.origin.y - size.height - STACK_GAP, SNAP_DIST);
        try_snap_y(o.origin.y + o.size.height + STACK_GAP, SNAP_DIST);
        // Align top / bottom edges flush
        try_snap_y(o.origin.y, SNAP_DIST);
        try_snap_y(o.origin.y + o.size.height - size.height, SNAP_DIST);
    }

    CGPoint { x, y }
}

/// Reflows any detached windows stacked directly beneath `anchor_old_frame`
/// so collapsing, expanding, or switching tabs keeps vertical stacks flush.
fn reflow_detached_stack(
    detached: &[DetachedHost],
    anchor_id: u64,
    old_frame: CGRect,
    new_frame: CGRect,
) {
    const STACK_GAP: f64 = 6.0;
    let dy = new_frame.origin.y - old_frame.origin.y;
    if dy.abs() < 0.5 {
        return;
    }

    let mut queue = vec![(anchor_id, old_frame, dy)];
    let mut moved_ids = vec![anchor_id];
    while let Some((_pid, prev_f, delta_y)) = queue.pop() {
        for d in detached {
            if moved_ids.contains(&d.id) {
                continue;
            }
            let df: CGRect = unsafe { msg_send![&*d.panel, frame] };
            let x_aligned = (df.origin.x - prev_f.origin.x).abs() <= 20.0;
            let d_top = df.origin.y + df.size.height;
            let directly_below = (prev_f.origin.y - d_top - STACK_GAP).abs() <= 16.0;
            if x_aligned && directly_below {
                let shifted_origin = CGPoint {
                    x: df.origin.x,
                    y: df.origin.y + delta_y,
                };
                unsafe {
                    let _: () = msg_send![&*d.panel, setFrameOrigin: shifted_origin];
                }
                moved_ids.push(d.id);
                queue.push((d.id, df, delta_y));
            }
        }
    }
}

fn update_backdrop_appearance(
    effect_view: &AnyObject,
    is_glass: bool,
    theme: ThemeId,
    window: &AnyObject,
) {
    let reduce = os_accessibility_reduce_transparency();
    crate::theme::set_reduce_transparency(reduce);
    update_window_appearance(window, theme);
    unsafe {
        if is_glass && !reduce {
            let tint = glass_tint_nscolor(theme);
            let _: () = msg_send![effect_view, setTintColor: &*tint];
            // NSGlassEffectViewStyleRegular = 0
            let _: () = msg_send![effect_view, setStyle: 0isize];
        } else if is_glass && reduce {
            let pal = theme.palette();
            let solid: *mut AnyObject = msg_send![
                class!(NSColor),
                colorWithRed: pal.window_tint.0,
                green: pal.window_tint.1,
                blue: pal.window_tint.2,
                alpha: 1.0f64
            ];
            let _: () = msg_send![effect_view, setTintColor: solid];
            let _: () = msg_send![effect_view, setStyle: 0isize];
        } else {
            // NSVisualEffectMaterial: HUDWindow = 13 (dark), Popover = 6 (light)
            let material: isize = if theme.is_light() { 6 } else { 13 };
            let _: () = msg_send![effect_view, setMaterial: material];
            // NSVisualEffectBlendingModeBehindWindow = 0, NSVisualEffectStateActive = 1
            let _: () = msg_send![effect_view, setBlendingMode: 0isize];
            let _: () = msg_send![effect_view, setState: 1isize];
        }
    }
}

/// Creates a native macOS 26+ `NSGlassEffectView` (authentic Apple Liquid Glass)
/// and falls back cleanly to `NSVisualEffectView` on older macOS releases.
fn create_glass_backdrop(
    frame: CGRect,
    corner_radius: f64,
    theme: ThemeId,
    window: &AnyObject,
    content_view: &AnyObject,
) -> (Retained<AnyObject>, bool) {
    unsafe {
        if let Some(glass_cls) = AnyClass::get(c"NSGlassEffectView") {
            let alloc: *mut AnyObject = msg_send![glass_cls, alloc];
            let raw: *mut AnyObject = msg_send![alloc, initWithFrame: frame];
            if let Some(gv) = Retained::from_raw(raw) {
                let _: () = msg_send![&*gv, setWantsLayer: Bool::YES];
                let layer: *mut AnyObject = msg_send![&*gv, layer];
                if !layer.is_null() {
                    let _: () = msg_send![layer, setCornerRadius: corner_radius];
                    let _: () = msg_send![layer, setMasksToBounds: Bool::YES];
                }
                let _: () = msg_send![&*gv, setCornerRadius: corner_radius];
                let _: () = msg_send![&*gv, setStyle: 0isize];
                let interactive_sel = sel!(setEffectIsInteractive:);
                let responds: Bool = msg_send![&*gv, respondsToSelector: interactive_sel];
                if responds.as_bool() {
                    let _: () = msg_send![&*gv, setEffectIsInteractive: Bool::YES];
                }
                let _: () = msg_send![&*gv, setContentView: content_view];
                let _: () = msg_send![window, setTitlebarAppearsTransparent: Bool::YES];
                update_backdrop_appearance(&gv, true, theme, window);
                let _: () = msg_send![window, invalidateShadow];
                return (gv, true);
            }
        }

        // Fallback: NSVisualEffectView behind-window blur
        let ev_alloc: *mut AnyObject = msg_send![class!(NSVisualEffectView), alloc];
        let ev_raw: *mut AnyObject = msg_send![ev_alloc, initWithFrame: frame];
        let ev = Retained::from_raw(ev_raw).expect("NSVisualEffectView");
        update_backdrop_appearance(&ev, false, theme, window);
        let _: () = msg_send![&*ev, setWantsLayer: Bool::YES];
        let layer: *mut AnyObject = msg_send![&*ev, layer];
        if !layer.is_null() {
            let _: () = msg_send![layer, setCornerRadius: corner_radius];
            let _: () = msg_send![layer, setMasksToBounds: Bool::YES];
        }
        let _: () = msg_send![&*ev, addSubview: content_view];
        (ev, false)
    }
}

extern_class!(
    #[unsafe(super(NSObject))]
    #[name = "NSPanel"]
    struct RawNSPanel;
);

define_class!(
    #[unsafe(super(RawNSPanel))]
    #[name = "OStatKeyPanel"]
    struct OStatKeyPanel;

    impl OStatKeyPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> Bool {
            Bool::YES
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main_window(&self) -> Bool {
            Bool::YES
        }
    }
);

fn create_popover_host(ctrl: &OStatController, theme: ThemeId) -> PopoverHost {
    unsafe {
        let rect = CGRect::new(200.0, 200.0, PANEL_WIDTH, 420.0);
        // NSWindowStyleMaskBorderless (0) | NSWindowStyleMaskNonactivatingPanel (1 << 7)
        let style: usize = 1 << 7;
        let p_alloc: *mut AnyObject = msg_send![OStatKeyPanel::class(), alloc];
        let p_raw: *mut AnyObject = msg_send![
            p_alloc,
            initWithContentRect: rect,
            styleMask: style,
            backing: 2usize,
            defer: Bool::NO
        ];
        let panel = Retained::from_raw(p_raw).expect("NSPanel");
        let clear: *mut AnyObject = msg_send![class!(NSColor), clearColor];
        let _: () = msg_send![&*panel, setBackgroundColor: clear];
        let _: () = msg_send![&*panel, setOpaque: Bool::NO];
        let _: () = msg_send![&*panel, setHasShadow: Bool::YES];
        // NSStatusWindowLevel = 25
        let _: () = msg_send![&*panel, setLevel: 25isize];
        let _: () = msg_send![&*panel, setAcceptsMouseMovedEvents: Bool::YES];
        let _: () = msg_send![&*panel, setHidesOnDeactivate: Bool::NO];
        // Move to active space & stay stationary
        let _: () = msg_send![&*panel, setCollectionBehavior: (1usize << 0) | (1usize << 4)];
        let ctrl_ptr: *const AnyObject = (ctrl as *const OStatController).cast();
        let _: () = msg_send![&*panel, setDelegate: ctrl_ptr];

        let local = CGRect::new(0.0, 0.0, PANEL_WIDTH, 420.0);
        let cv_cls: &AnyClass = OStatPopoverView::class();
        let cv_alloc: *mut OStatPopoverView = msg_send![cv_cls, alloc];
        let cv_raw: *mut OStatPopoverView = msg_send![cv_alloc, initWithFrame: local];
        let canvas_view = Retained::from_raw(cv_raw).expect("OStatPopoverView");

        let cv_obj: &AnyObject = &*((&*canvas_view) as *const OStatPopoverView as *const AnyObject);
        install_tracking_area(cv_obj as *const AnyObject);
        let (effect_view, is_glass) = create_glass_backdrop(local, 18.0, theme, &panel, cv_obj);
        let _: () = msg_send![&*panel, setContentView: &*effect_view];

        PopoverHost {
            panel,
            effect_view,
            is_glass,
            last_backdrop_theme: Some(theme),
            canvas_view,
            open_kind: None,
            hits: Vec::new(),
            flyouts: Vec::new(),
            current_image: None,
            ui: PanelUiState::default(),
            anchor_x: 600.0,
            anchor_top_y: 800.0,
            drag_start_screen: None,
            win_start_origin: CGPoint::default(),
            pending_action: None,
            did_drag: false,
            detached_drag_id: None,
        }
    }
}

fn create_flyout_host(theme: ThemeId) -> FlyoutHost {
    unsafe {
        let rect = CGRect::new(200.0, 200.0, FLYOUT_W, FLYOUT_H);
        let style: usize = 1 << 7; // NonactivatingPanel
        let p_alloc: *mut AnyObject = msg_send![class!(NSPanel), alloc];
        let p_raw: *mut AnyObject = msg_send![
            p_alloc,
            initWithContentRect: rect,
            styleMask: style,
            backing: 2usize,
            defer: Bool::NO
        ];
        let panel = Retained::from_raw(p_raw).expect("Flyout NSPanel");
        let clear: *mut AnyObject = msg_send![class!(NSColor), clearColor];
        let _: () = msg_send![&*panel, setBackgroundColor: clear];
        let _: () = msg_send![&*panel, setOpaque: Bool::NO];
        let _: () = msg_send![&*panel, setHasShadow: Bool::YES];
        let _: () = msg_send![&*panel, setLevel: 26isize]; // Just above popovers/detached
        let _: () = msg_send![&*panel, setAcceptsMouseMovedEvents: Bool::YES];
        let _: () = msg_send![&*panel, setHidesOnDeactivate: Bool::NO];
        let _: () = msg_send![&*panel, setCollectionBehavior: (1usize << 0) | (1usize << 4)];

        let local = CGRect::new(0.0, 0.0, FLYOUT_W, FLYOUT_H);
        let cv_cls: &AnyClass = OStatFlyoutView::class();
        let cv_alloc: *mut OStatFlyoutView = msg_send![cv_cls, alloc];
        let cv_raw: *mut OStatFlyoutView = msg_send![cv_alloc, initWithFrame: local];
        let canvas_view = Retained::from_raw(cv_raw).expect("OStatFlyoutView");
        let cv_obj: &AnyObject = &*((&*canvas_view) as *const OStatFlyoutView as *const AnyObject);
        install_tracking_area(cv_obj as *const AnyObject);
        let (effect_view, is_glass) = create_glass_backdrop(local, 18.0, theme, &panel, cv_obj);
        let _: () = msg_send![&*panel, setContentView: &*effect_view];

        FlyoutHost {
            panel,
            effect_view,
            is_glass,
            canvas_view,
            active_kind: None,
            source: None,
            anchor_panel_frame: CGRect::default(),
            anchor_card_top_y: 0.0,
            range: HistoryRange::Live,
            hover_pos: None,
            hits: Vec::new(),
            current_image: None,
        }
    }
}

fn create_detached_host(
    id: u64,
    kind: PanelKind,
    frame: CGRect,
    theme: ThemeId,
    mut ui: PanelUiState,
) -> DetachedHost {
    unsafe {
        let style: usize = 1 << 7; // Borderless NonactivatingPanel — floats freely on desktop!
        let p_alloc: *mut AnyObject = msg_send![OStatKeyPanel::class(), alloc];
        let p_raw: *mut AnyObject = msg_send![
            p_alloc,
            initWithContentRect: frame,
            styleMask: style,
            backing: 2usize,
            defer: Bool::NO
        ];
        let panel = Retained::from_raw(p_raw).expect("Detached NSPanel");
        let clear: *mut AnyObject = msg_send![class!(NSColor), clearColor];
        let _: () = msg_send![&*panel, setBackgroundColor: clear];
        let _: () = msg_send![&*panel, setOpaque: Bool::NO];
        let _: () = msg_send![&*panel, setHasShadow: Bool::YES];
        // NSFloatingWindowLevel = 3 (stays visible on desktop when switching apps)
        let _: () = msg_send![&*panel, setLevel: 3isize];
        let _: () = msg_send![&*panel, setAcceptsMouseMovedEvents: Bool::YES];
        let _: () = msg_send![&*panel, setHidesOnDeactivate: Bool::NO];
        // CanJoinAllSpaces (1 << 0) | Stationary (1 << 4)
        let _: () = msg_send![&*panel, setCollectionBehavior: (1usize << 0) | (1usize << 4)];

        let local = CGRect::new(0.0, 0.0, frame.size.width, frame.size.height);
        let cv_cls: &AnyClass = OStatDetachedView::class();
        let cv_alloc: *mut OStatDetachedView = msg_send![cv_cls, alloc];
        let cv_raw: *mut OStatDetachedView = msg_send![cv_alloc, initWithFrame: local];
        let canvas_view = Retained::from_raw(cv_raw).expect("OStatDetachedView");
        let cv_obj: &AnyObject = &*((&*canvas_view) as *const OStatDetachedView as *const AnyObject);
        install_tracking_area(cv_obj as *const AnyObject);
        let (effect_view, is_glass) = create_glass_backdrop(local, 18.0, theme, &panel, cv_obj);
        let _: () = msg_send![&*panel, setContentView: &*effect_view];

        ui.detached = true;
        ui.pinned_on_top = true;
        ui.hover_pos = None;
        ui.active_flyout = None;

        DetachedHost {
            id,
            kind,
            panel,
            effect_view,
            is_glass,
            last_backdrop_theme: Some(theme),
            canvas_view,
            hits: Vec::new(),
            flyouts: Vec::new(),
            current_image: None,
            ui,
            drag_start_screen: None,
            win_start_origin: frame.origin,
            pending_action: None,
            did_drag: false,
            resizing: false,
            resize_start_w: 368.0,
            resize_start_h: 560.0,
        }
    }
}

fn detach_current_popover(offset: (f64, f64), order_front: bool) -> Option<u64> {
    let det_id = STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let st = guard.as_mut()?;
        let kind = st.popover.open_kind?;
        let mut frame: CGRect = unsafe { msg_send![&*st.popover.panel, frame] };
        frame.origin.x += offset.0;
        frame.origin.y += offset.1;
        let id = st.next_detached_id;
        st.next_detached_id += 1;
        let ui = PanelUiState {
            history_range: st.popover.ui.history_range,
            calendar_month_offset: st.popover.ui.calendar_month_offset,
            sensor_tab: st.popover.ui.sensor_tab,
            network_tab: st.popover.ui.network_tab,
            traffic_sankey_mode: st.popover.ui.traffic_sankey_mode,
            disk_tab: st.popover.ui.disk_tab,
            cpu_tab: st.popover.ui.cpu_tab,
            proc_sort: st.popover.ui.proc_sort,
            inspector: st.popover.ui.inspector.clone(),
            net_info: st.popover.ui.net_info.clone(),
            public_ip_geo: st.popover.ui.public_ip_geo.clone(),
            lan_mode: st.popover.ui.lan_mode,
            lan_scan: st.popover.ui.lan_scan.clone(),
            bonjour_scan: st.popover.ui.bonjour_scan.clone(),
            upnp_scan: st.popover.ui.upnp_scan.clone(),
            selected_lan_host: st.popover.ui.selected_lan_host.clone(),
            selected_bonjour_svc: st.popover.ui.selected_bonjour_svc.clone(),
            selected_upnp_dev: st.popover.ui.selected_upnp_dev.clone(),
            speed_test_mode: st.popover.ui.speed_test_mode,
            speed_test: st.popover.ui.speed_test.clone(),
            iperf3_result: st.popover.ui.iperf3_result.clone(),
            iperf3_host: st.popover.ui.iperf3_host.clone(),
            iperf3_mode: st.popover.ui.iperf3_mode,
            iperf3_streams: st.popover.ui.iperf3_streams,
            iperf3_reverse: st.popover.ui.iperf3_reverse,
            iperf3_server_on: st.popover.ui.iperf3_server_on,
            net_tool_kind: st.popover.ui.net_tool_kind,
            net_tool_target: st.popover.ui.net_tool_target,
            custom_tool_host: st.popover.ui.custom_tool_host.clone(),
            ping_proto: st.popover.ui.ping_proto,
            ping_count: st.popover.ui.ping_count,
            port_scan_mode: st.popover.ui.port_scan_mode,
            ping_tool: st.popover.ui.ping_tool.clone(),
            dns_tool: st.popover.ui.dns_tool.clone(),
            port_tool: st.popover.ui.port_tool.clone(),
            route_tool: st.popover.ui.route_tool.clone(),
            whois_tool: st.popover.ui.whois_tool.clone(),
            mac_tool: st.popover.ui.mac_tool.clone(),
            ipcalc_tool: st.popover.ui.ipcalc_tool.clone(),
            space_map: st.popover.ui.space_map.clone(),
            space_nav_stack: st.popover.ui.space_nav_stack.clone(),
            triage_report: st.popover.ui.triage_report.clone(),
            selected_triage_step: st.popover.ui.selected_triage_step,
            disk_bench_vol_idx: st.popover.ui.disk_bench_vol_idx,
            disk_bench_mode: st.popover.ui.disk_bench_mode,
            disk_bench_size_idx: st.popover.ui.disk_bench_size_idx,
            disk_bench_direct_io: st.popover.ui.disk_bench_direct_io,
            disk_bench_result: st.popover.ui.disk_bench_result.clone(),
            sys_bench_result: st.popover.ui.sys_bench_result.clone(),
            hover_pos: None,
            copied_toast: None,
            fan_status: st.popover.ui.fan_status.clone(),
            detached: true,
            pinned_on_top: true,
            active_flyout: None,
            ..PanelUiState::default()
        };
        let host = create_detached_host(id, kind, frame, st.config.theme, ui);
        unsafe {
            let _: () = msg_send![&*host.panel, orderFrontRegardless];
            if order_front {
                let _: () = msg_send![&*st.popover.panel, orderOut: ptr::null::<AnyObject>()];
            } else {
                // Keep popover alive offscreen until drag mouseUp finishes, then close
                let _: () = msg_send![&*st.popover.panel, setAlphaValue: 0.0f64];
            }
        }
        if order_front {
            st.popover.open_kind = None;
        }
        st.detached.push(host);
        Some(id)
    })?;
    redraw_detached(det_id);
    Some(det_id)
}

fn move_detached_window(det_id: u64, origin: CGPoint) {
    STATE.with(|cell| {
        let guard = cell.borrow();
        if let Some(st) = guard.as_ref() {
            if let Some(det) = st.detached.iter().find(|d| d.id == det_id) {
                unsafe {
                    let _: () = msg_send![&*det.panel, setFrameOrigin: origin];
                }
            }
        }
    });
}

fn history_from_peer(h: &ostat_core::peer_mesh::PeerHistorySummary) -> ostat_core::TelemetryHistory {
    let mut out = ostat_core::TelemetryHistory::new(120);
    for &v in &h.cpu {
        out.cpu.push_back(v);
    }
    for &v in &h.memory_pressure {
        out.memory_pressure.push_back(v);
    }
    for &v in &h.network {
        out.network.push_back(v);
    }
    for &v in &h.disk_io {
        out.disk_io.push_back(v);
    }
    out
}

fn redraw_detached(det_id: u64) {
    autoreleasepool(|_| STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(st) = guard.as_mut() else {
            return;
        };
        let Some(local_snap) = st.last_snapshot.as_ref() else {
            return;
        };
        let remote_pair = st.remote_peer_session.as_ref().and_then(|(_, sess)| {
            let rs = sess.latest_state();
            rs.snapshot.map(|s| (s, history_from_peer(&rs.history)))
        });
        let (eff_snap, eff_hist_ref, eff_db) = if let Some((ref rs, ref rh)) = remote_pair {
            (rs, rh, None)
        } else {
            (local_snap, &st.collector.history, st.history.as_ref())
        };
        let Some(det) = st.detached.iter_mut().find(|d| d.id == det_id) else {
            return;
        };
        let Some(rendered) = render_panel(
            det.kind,
            eff_snap,
            eff_hist_ref,
            eff_db,
            &st.config,
            &det.ui,
        ) else {
            return;
        };
        det.hits = rendered.hits;
        det.flyouts = rendered.flyouts;
        det.current_image = ns_image_from_cg(&rendered.image);
        let reduce_now = os_accessibility_reduce_transparency();
        let prev_reduce = crate::theme::reduce_transparency();
        if det.last_backdrop_theme != Some(st.config.theme) || reduce_now != prev_reduce {
            update_backdrop_appearance(&det.effect_view, det.is_glass, st.config.theme, &det.panel);
            det.last_backdrop_theme = Some(st.config.theme);
        }

        let mut reflow_pair: Option<(CGRect, CGRect)> = None;
        unsafe {
            let cur: CGRect = msg_send![&*det.panel, frame];
            // Anchor top edge when panel height adapts dynamically (collapse/expand/tab switch)
            let top = cur.origin.y + cur.size.height;
            let new_frame = CGRect::new(cur.origin.x, top - rendered.height, rendered.width, rendered.height);
            if frame_differs(cur, new_frame) {
                let local = CGRect::new(0.0, 0.0, rendered.width, rendered.height);
                let _: () = msg_send![&*det.panel, setFrame: new_frame, display: Bool::YES];
                let _: () = msg_send![&*det.effect_view, setFrame: local];
                let _: () = msg_send![&*det.canvas_view, setFrame: local];
                let _: () = msg_send![&*det.panel, invalidateShadow];
                reflow_pair = Some((cur, new_frame));
            }
            let _: () = msg_send![&*det.canvas_view, setNeedsDisplay: Bool::YES];
        }
        if let Some((old_f, new_f)) = reflow_pair {
            reflow_detached_stack(&st.detached, det_id, old_f, new_f);
        }
    }));
}

fn redraw_all_detached() {
    let ids: Vec<u64> = STATE.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|st| st.detached.iter().map(|d| d.id).collect())
            .unwrap_or_default()
    });
    for id in ids {
        redraw_detached(id);
    }
}

fn open_or_update_flyout(
    kind: DetailChartKind,
    source: FlyoutSource,
    panel_frame: CGRect,
    card_top_local_y: f64,
    range: HistoryRange,
) {
    STATE.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            let changed_target = st.flyout.active_kind != Some(kind) || st.flyout.source != Some(source);
            st.flyout.active_kind = Some(kind);
            st.flyout.source = Some(source);
            st.flyout.anchor_panel_frame = panel_frame;
            st.flyout.anchor_card_top_y = card_top_local_y;
            if changed_target {
                st.flyout.range = range;
                st.flyout.hover_pos = None;
            }
        }
    });
    redraw_flyout_only();
}

fn redraw_flyout_only() {
    autoreleasepool(|_| STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(st) = guard.as_mut() else {
            return;
        };
        let Some(kind) = st.flyout.active_kind else {
            return;
        };
        let Some(snap) = st.last_snapshot.as_ref() else {
            return;
        };
        let owner_ui = match st.flyout.source {
            Some(FlyoutSource::Detached(id)) => st
                .detached
                .iter()
                .find(|d| d.id == id)
                .map(|d| &d.ui)
                .unwrap_or(&st.popover.ui),
            _ => &st.popover.ui,
        };
        let Some(rendered) = render_detail_flyout(
            kind,
            snap,
            &st.collector.history,
            st.history.as_ref(),
            &st.config,
            owner_ui,
            st.flyout.range,
            st.flyout.hover_pos,
        ) else {
            return;
        };
        st.flyout.hits = rendered.hits;
        st.flyout.current_image = ns_image_from_cg(&rendered.image);
        update_backdrop_appearance(
            &st.flyout.effect_view,
            st.flyout.is_glass,
            st.config.theme,
            &st.flyout.panel,
        );

        unsafe {
            let screen: *mut AnyObject = msg_send![class!(NSScreen), mainScreen];
            let vis: CGRect = if !screen.is_null() {
                msg_send![screen, visibleFrame]
            } else {
                CGRect::new(0.0, 0.0, 1440.0, 900.0)
            };
            let pf = st.flyout.anchor_panel_frame;
            let fw = rendered.width;
            let fh = rendered.height;
            // Prefer placing flyout to the LEFT of the panel (matching Screenshot #2!), flip RIGHT if needed
            let gap = 10.0;
            let mut fx = pf.origin.x - fw - gap;
            if fx < vis.origin.x + 8.0 {
                fx = (pf.origin.x + pf.size.width + gap).min(vis.origin.x + vis.size.width - fw - 8.0);
            }
            let card_screen_top = pf.origin.y + st.flyout.anchor_card_top_y + 12.0;
            let fy = (card_screen_top - fh)
                .max(vis.origin.y + 8.0)
                .min(vis.origin.y + vis.size.height - fh - 8.0);
            let frame = CGRect::new(fx, fy, fw, fh);
            let cur: CGRect = msg_send![&*st.flyout.panel, frame];
            if frame_differs(cur, frame) {
                let local = CGRect::new(0.0, 0.0, fw, fh);
                let _: () = msg_send![&*st.flyout.panel, setFrame: frame, display: Bool::YES];
                let _: () = msg_send![&*st.flyout.effect_view, setFrame: local];
                let _: () = msg_send![&*st.flyout.canvas_view, setFrame: local];
            }
            let _: () = msg_send![&*st.flyout.canvas_view, setNeedsDisplay: Bool::YES];
            let _: () = msg_send![&*st.flyout.panel, orderFrontRegardless];
        }
    }));
}

fn close_flyout() {
    let prev_source = STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let st = guard.as_mut()?;
        if st.flyout.active_kind.is_none() {
            return None;
        }
        let src = st.flyout.source.take();
        st.flyout.active_kind = None;
        st.flyout.hover_pos = None;
        st.popover.ui.active_flyout = None;
        for d in &mut st.detached {
            d.ui.active_flyout = None;
        }
        unsafe {
            let _: () = msg_send![&*st.flyout.panel, orderOut: ptr::null::<AnyObject>()];
        }
        src
    });
    match prev_source {
        Some(FlyoutSource::Popover) => redraw_popover_only(),
        Some(FlyoutSource::Detached(id)) => redraw_detached(id),
        None => {}
    }
}

#[allow(dead_code)]
fn maybe_close_flyout_unless_hovered(expected_source: FlyoutSource) {
    if is_mouse_near_flyout() {
        return;
    }
    let matches = STATE.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|st| st.flyout.source == Some(expected_source))
            .unwrap_or(false)
    });
    if matches {
        close_flyout();
    }
}

fn create_settings_host(theme: ThemeId) -> SettingsHost {
    unsafe {
        let rect = CGRect::new(260.0, 220.0, SETTINGS_W, SETTINGS_H);
        // Titled (1) | Closable (2) | Miniaturizable (4) | FullSizeContentView (1<<15)
        let style: usize = 1 | 2 | 4 | (1 << 15);
        let w_alloc: *mut AnyObject = msg_send![class!(NSWindow), alloc];
        let w_raw: *mut AnyObject = msg_send![
            w_alloc,
            initWithContentRect: rect,
            styleMask: style,
            backing: 2usize,
            defer: Bool::NO
        ];
        let window = Retained::from_raw(w_raw).expect("NSWindow");
        let clear: *mut AnyObject = msg_send![class!(NSColor), clearColor];
        let _: () = msg_send![&*window, setBackgroundColor: clear];
        let _: () = msg_send![&*window, setOpaque: Bool::NO];
        let title = ns_string("OpenStatMenus Settings");
        let _: () = msg_send![&*window, setTitle: &*title];
        let _: () = msg_send![&*window, setTitlebarAppearsTransparent: Bool::YES];
        let _: () = msg_send![&*window, setTitleVisibility: 1isize]; // NSWindowTitleHidden
        let _: () = msg_send![&*window, setReleasedWhenClosed: Bool::NO];
        let _: () = msg_send![&*window, setAcceptsMouseMovedEvents: Bool::YES];
        let _: () = msg_send![&*window, center];

        let local = CGRect::new(0.0, 0.0, SETTINGS_W, SETTINGS_H);
        let cv_cls: &AnyClass = OStatSettingsView::class();
        let cv_alloc: *mut OStatSettingsView = msg_send![cv_cls, alloc];
        let cv_raw: *mut OStatSettingsView = msg_send![cv_alloc, initWithFrame: local];
        let canvas_view = Retained::from_raw(cv_raw).expect("OStatSettingsView");

        let cv_obj: &AnyObject = &*((&*canvas_view) as *const OStatSettingsView as *const AnyObject);
        let (effect_view, is_glass) = create_glass_backdrop(local, 16.0, theme, &window, cv_obj);
        let _: () = msg_send![&*window, setContentView: &*effect_view];

        SettingsHost {
            window,
            effect_view,
            is_glass,
            canvas_view,
            hits: Vec::new(),
            current_image: None,
            ui: SettingsUiState::default(),
            visible: false,
            dragging_token: None,
            drag_start_x: 0.0,
            did_drag_token: false,
            pending_token_remove: None,
        }
    }
}

fn toggle_popover(kind: PanelKind, anchor_x: f64, anchor_top_y: f64) {
    let (should_open, close_panel_ptr, should_scan_mesh): (bool, Option<usize>, bool) = STATE.with(|cell| {
        let Ok(mut guard) = cell.try_borrow_mut() else {
            return (false, None, false);
        };
        let Some(st) = guard.as_mut() else {
            return (false, None, false);
        };
        if st.popover.open_kind == Some(kind) {
            st.popover.open_kind = None;
            st.popover.ui.hover_pos = None;
            st.popover.ui.active_flyout = None;
            return (false, Some(&*st.popover.panel as *const AnyObject as usize), false);
        }
        st.popover.open_kind = Some(kind);
        st.popover.anchor_x = anchor_x;
        st.popover.anchor_top_y = anchor_top_y;
        st.popover.ui.copied_toast = None;
        let mut scan_mesh = false;
        if kind == PanelKind::Search {
            st.popover.ui.quick_search_open = true;
            st.popover.ui.quick_search_query.clear();
            st.popover.ui.quick_search_sel = 0;
        } else {
            st.popover.ui.quick_search_open = false;
        }
        if kind == PanelKind::Devices {
            st.popover.ui.devices_tab = 3;
            st.popover.ui.scroll_offset = 0.0;
            st.popover.ui.mesh_paired_peers =
                ostat_core::peer_mesh::PeerTrustStore::load(&AppConfig::config_dir()).peers;
            if !st.popover.ui.busy_mesh_scan {
                st.popover.ui.busy_mesh_scan = true;
                scan_mesh = true;
            }
        }
        (true, None, scan_mesh)
    });

    if should_scan_mesh {
        spawn_bg(None, || {
            AsyncPayload::MeshScan(ostat_core::peer_mesh::discover_bonjour_peers_quick(900))
        });
    }

    if let Some(ptr_val) = close_panel_ptr {
        close_flyout();
        unsafe {
            let _: () = msg_send![ptr_val as *const AnyObject, orderOut: ptr::null::<AnyObject>()];
        }
        return;
    }

    if should_open {
        let t0 = std::time::Instant::now();
        // P2: Show an immediate <2ms visual loading frame at the clicked anchor before full render
        let pre_ptrs: Option<(usize, usize)> = STATE.with(|cell| {
            let Ok(mut guard) = cell.try_borrow_mut() else {
                return None;
            };
            let st = guard.as_mut()?;
            if st.last_snapshot.is_none() || st.popover.current_image.is_none() {
                if let Some(loading) = render_loading_panel(kind, &st.config) {
                    st.popover.current_image = ns_image_from_cg(&loading.image);
                    let w = loading.width;
                    let h = loading.height;
                    let x = (st.popover.anchor_x - w * 0.5).max(8.0);
                    let y = (st.popover.anchor_top_y - h).max(8.0);
                    let frame = CGRect::new(x, y, w, h);
                    let local = CGRect::new(0.0, 0.0, w, h);
                    unsafe {
                        let _: () = msg_send![&*st.popover.panel, setFrame: frame, display: Bool::YES];
                        let _: () = msg_send![&*st.popover.effect_view, setFrame: local];
                        let _: () = msg_send![&*st.popover.canvas_view, setFrame: local];
                        let _: () = msg_send![&*st.popover.canvas_view, setNeedsDisplay: Bool::YES];
                    }
                }
            }
            Some((
                &*st.popover.panel as *const AnyObject as usize,
                &*st.popover.canvas_view as *const OStatPopoverView as usize,
            ))
        });
        if let Some((panel_ptr, view_ptr)) = pre_ptrs {
            unsafe {
                let panel = panel_ptr as *const AnyObject;
                let view = view_ptr as *const AnyObject;
                let _: () = msg_send![panel, orderFrontRegardless];
                let _: () = msg_send![view, displayIfNeeded];
            }
        }

        // Now render full live panel & focus
        redraw_popover_only();
        let focus_ptrs: Option<(usize, usize)> = STATE.with(|cell| {
            let Ok(guard) = cell.try_borrow() else {
                return None;
            };
            let st = guard.as_ref()?;
            Some((
                &*st.popover.panel as *const AnyObject as usize,
                &*st.popover.canvas_view as *const OStatPopoverView as usize,
            ))
        });
        if let Some((panel_ptr, view_ptr)) = focus_ptrs {
            unsafe {
                let panel = panel_ptr as *const AnyObject;
                let view = view_ptr as *const AnyObject;
                if kind == PanelKind::Search {
                    focus_panel_for_typing(&*panel, view);
                } else {
                    let _: () = msg_send![panel, orderFrontRegardless];
                    let _: () = msg_send![panel, makeKeyAndOrderFront: ptr::null::<AnyObject>()];
                    let _: Bool = msg_send![panel, makeFirstResponder: view];
                }
                let _: () = msg_send![view, displayIfNeeded];
            }
        }
        let elapsed_ms = t0.elapsed().as_millis();
        if elapsed_ms > 80 {
            let home = std::env::var_os("HOME").unwrap_or_default();
            let log_path = std::path::PathBuf::from(home).join(".config/ostatmenus/perf.log");
            let line = format!(
                "[{}] toggle_popover({:?}) took {} ms\n",
                chrono::Utc::now().to_rfc3339(),
                kind,
                elapsed_ms
            );
            let _ = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(log_path)
                .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
        }
    }
}

fn close_popover() {
    close_flyout();
    let panel_ptr: Option<usize> = STATE.with(|cell| {
        let Ok(mut guard) = cell.try_borrow_mut() else {
            return None;
        };
        let st = guard.as_mut()?;
        if st.popover.open_kind.is_some() {
            st.popover.open_kind = None;
            st.popover.ui.hover_pos = None;
            st.popover.ui.active_flyout = None;
            Some(&*st.popover.panel as *const AnyObject as usize)
        } else {
            None
        }
    });
    if let Some(ptr_val) = panel_ptr {
        unsafe {
            let _: () = msg_send![ptr_val as *const AnyObject, orderOut: ptr::null::<AnyObject>()];
        }
    }
}

fn open_settings_window() {
    close_popover();
    redraw_settings();
    STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        if let Some(st) = guard.as_mut() {
            st.settings.visible = true;
            unsafe {
                let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
                let _: () = msg_send![app, activateIgnoringOtherApps: Bool::YES];
                let _: () = msg_send![&*st.settings.window, makeKeyAndOrderFront: ptr::null::<AnyObject>()];
            }
        }
    });
}

fn redraw_popover_only() {
    autoreleasepool(|_| STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(st) = guard.as_mut() else {
            return;
        };
        let Some(kind) = st.popover.open_kind else {
            return;
        };
        let remote_pair = st.remote_peer_session.as_ref().and_then(|(_, sess)| {
            let rs = sess.latest_state();
            rs.snapshot.map(|s| (s, history_from_peer(&rs.history)))
        });
        let rendered_opt = if let Some((ref rs, ref rh)) = remote_pair {
            render_panel(
                kind,
                rs,
                rh,
                None,
                &st.config,
                &st.popover.ui,
            )
        } else if let Some(snap) = st.last_snapshot.as_ref() {
            render_panel(
                kind,
                snap,
                &st.collector.history,
                st.history.as_ref(),
                &st.config,
                &st.popover.ui,
            )
        } else {
            render_loading_panel(kind, &st.config)
        };
        let Some(rendered) = rendered_opt else {
            return;
        };
        st.popover.hits = rendered.hits;
        st.popover.flyouts = rendered.flyouts;
        st.popover.current_image = ns_image_from_cg(&rendered.image);
        if st.popover.last_backdrop_theme != Some(st.config.theme) {
            update_backdrop_appearance(
                &st.popover.effect_view,
                st.popover.is_glass,
                st.config.theme,
                &st.popover.panel,
            );
            st.popover.last_backdrop_theme = Some(st.config.theme);
        }

        // Clamp panel position inside primary screen visible bounds
        unsafe {
            let screen: *mut AnyObject = msg_send![class!(NSScreen), mainScreen];
            let vis: CGRect = if !screen.is_null() {
                msg_send![screen, visibleFrame]
            } else {
                CGRect::new(0.0, 0.0, 1440.0, 900.0)
            };
            let w = rendered.width;
            let h = rendered.height.min(vis.size.height - 16.0);
            let mut x = st.popover.anchor_x - w * 0.5;
            if x + w > vis.origin.x + vis.size.width - 8.0 {
                x = vis.origin.x + vis.size.width - w - 8.0;
            }
            if x < vis.origin.x + 8.0 {
                x = vis.origin.x + 8.0;
            }
            let y = (st.popover.anchor_top_y - h).max(vis.origin.y + 8.0);
            let frame = CGRect::new(x, y, w, h);
            let cur: CGRect = msg_send![&*st.popover.panel, frame];
            if frame_differs(cur, frame) {
                let local = CGRect::new(0.0, 0.0, w, h);
                let _: () = msg_send![&*st.popover.panel, setFrame: frame, display: Bool::YES];
                let _: () = msg_send![&*st.popover.effect_view, setFrame: local];
                let _: () = msg_send![&*st.popover.canvas_view, setFrame: local];
            }
            let _: () = msg_send![&*st.popover.canvas_view, setNeedsDisplay: Bool::YES];
        }
    }));
}

fn redraw_settings() {
    autoreleasepool(|_| STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(st) = guard.as_mut() else {
            return;
        };
        if let Some(srv) = &st.peer_server {
            if let Some(ticket) = srv.active_pairing() {
                st.settings.ui.peer_active_pin = Some(ticket.pin);
                st.settings.ui.peer_pin_ttl_secs = ticket.expires_in_secs;
                st.settings.ui.peer_host_hint = ticket.host_hint;
                st.settings.ui.peer_bound_port = ticket.port;
            } else {
                st.settings.ui.peer_active_pin = None;
                st.settings.ui.peer_pin_ttl_secs = 0;
                st.settings.ui.peer_bound_port = srv.bound_port();
            }
            st.settings.ui.peer_paired_count = srv.paired_peers().len();
            st.settings.ui.peer_connected_count = srv.connected_clients();
        } else {
            st.settings.ui.peer_active_pin = None;
            st.settings.ui.peer_pin_ttl_secs = 0;
            st.settings.ui.peer_bound_port = st.config.peer_mesh.port;
            st.settings.ui.peer_paired_count =
                ostat_core::peer_mesh::PeerTrustStore::load(&AppConfig::config_dir()).peers.len();
            st.settings.ui.peer_connected_count = 0;
        }
        update_backdrop_appearance(
            &st.settings.effect_view,
            st.settings.is_glass,
            st.config.theme,
            &st.settings.window,
        );
        if let Some(rendered) = render_settings_window(
            &st.config,
            st.last_snapshot.as_ref(),
            &st.collector.history,
            st.history.as_ref(),
            &st.alerts.recent_events,
            &st.settings.ui,
        ) {
            st.settings.hits = rendered.hits;
            st.settings.current_image = ns_image_from_cg(&rendered.image);
            unsafe {
                let _: () = msg_send![&*st.settings.canvas_view, setNeedsDisplay: Bool::YES];
            }
        }
    }));
}

fn handle_ui_action(action: UiAction) {
    handle_ui_action_for(action, None);
}

fn focus_panel_for_typing(panel: &AnyObject, view: *const AnyObject) {
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let _: () = msg_send![app, activateIgnoringOtherApps: Bool::YES];
        let _: () = msg_send![panel, makeKeyAndOrderFront: ptr::null::<AnyObject>()];
        let _: Bool = msg_send![panel, makeFirstResponder: view];
    }
}

fn handle_quick_search_key(event: *mut AnyObject, detached_id: Option<u64>) -> bool {
    let keycode: u16 = unsafe { msg_send![event, keyCode] };
    let flags: usize = unsafe { msg_send![event, modifierFlags] };
    let cmd_held = (flags & (1 << 20)) != 0;
    let ig_obj: *mut AnyObject = unsafe { msg_send![event, charactersIgnoringModifiers] };
    let ig_str = if !ig_obj.is_null() {
        unsafe {
            let utf8: *const std::ffi::c_char = msg_send![ig_obj, UTF8String];
            if !utf8.is_null() {
                std::ffi::CStr::from_ptr(utf8).to_string_lossy().to_string()
            } else {
                String::new()
            }
        }
    } else {
        String::new()
    };
    let chars_obj: *mut AnyObject = unsafe { msg_send![event, characters] };
    let ch_str = if !chars_obj.is_null() {
        unsafe {
            let utf8: *const std::ffi::c_char = msg_send![chars_obj, UTF8String];
            if !utf8.is_null() {
                std::ffi::CStr::from_ptr(utf8).to_string_lossy().to_string()
            } else {
                String::new()
            }
        }
    } else {
        ig_str.clone()
    };

    if cmd_held && ig_str.eq_ignore_ascii_case("k") {
        handle_ui_action_for(UiAction::ToggleQuickSearch, detached_id);
        return true;
    }

    let mut action_to_run: Option<UiAction> = None;
    let mut handled = false;
    let mut need_redraw = false;

    STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(st) = guard.as_mut() else {
            return;
        };
        let Some(snap) = st.last_snapshot.clone() else {
            return;
        };
        let ui = if let Some(id) = detached_id {
            let Some(d) = st.detached.iter_mut().find(|d| d.id == id) else {
                return;
            };
            &mut d.ui
        } else {
            &mut st.popover.ui
        };
        if !ui.quick_search_open {
            if !cmd_held && ch_str == "/" {
                ui.quick_search_open = true;
                ui.quick_search_query.clear();
                ui.quick_search_sel = 0;
                handled = true;
                need_redraw = true;
            }
            return;
        }
        handled = true;
        need_redraw = true;
        match keycode {
            53 => {
                ui.quick_search_open = false;
                ui.quick_search_query.clear();
                ui.quick_search_sel = 0;
            }
            51 => {
                ui.quick_search_query.pop();
                ui.quick_search_sel = 0;
            }
            125 => {
                let len = crate::panels::build_quick_search_results(&snap, ui, &ui.quick_search_query).len();
                if len > 0 {
                    ui.quick_search_sel = (ui.quick_search_sel + 1).min(len - 1);
                }
            }
            126 => {
                ui.quick_search_sel = ui.quick_search_sel.saturating_sub(1);
            }
            36 | 76 => {
                let res = crate::panels::build_quick_search_results(&snap, ui, &ui.quick_search_query);
                if let Some(item) = res.get(ui.quick_search_sel.min(res.len().saturating_sub(1))) {
                    action_to_run = Some(item.action.clone());
                }
                ui.quick_search_open = false;
                ui.quick_search_query.clear();
                ui.quick_search_sel = 0;
            }
            _ => {
                if !cmd_held && !ch_str.is_empty() && ch_str.chars().all(|c| !c.is_control()) {
                    ui.quick_search_query.push_str(&ch_str);
                    ui.quick_search_sel = 0;
                }
            }
        }
    });

    if let Some(act) = action_to_run {
        handle_ui_action_for(act, detached_id);
        return true;
    }
    if need_redraw {
        if let Some(id) = detached_id {
            redraw_detached(id);
        } else {
            redraw_popover_only();
        }
    }
    handled
}

fn handle_ui_action_for(action: UiAction, detached_id: Option<u64>) {
    let mut need_full_update = false;
    let mut need_popover = false;
    let mut need_detached: Option<u64> = None;
    let mut need_all_detached = false;
    let mut need_flyout = false;
    let mut need_settings = false;

    match action {
        UiAction::SelectRange(r) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.history_range = r;
                        }
                    } else {
                        st.popover.ui.history_range = r;
                    }
                    st.flyout.range = r;
                }
            });
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
            need_flyout = true;
        }
        UiAction::ToggleFlyout(kind) => {
            let source = match detached_id {
                Some(id) => FlyoutSource::Detached(id),
                None => FlyoutSource::Popover,
            };
            let next = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                let already_open = st.flyout.active_kind == Some(kind) && st.flyout.source == Some(source);
                if already_open {
                    return Some(None);
                }
                match source {
                    FlyoutSource::Popover => {
                        st.popover.ui.active_flyout = Some(kind);
                        let frame: CGRect = unsafe { msg_send![&*st.popover.panel, frame] };
                        let top_y = st
                            .popover
                            .flyouts
                            .iter()
                            .find(|f| f.kind == kind)
                            .map(|f| f.rect.origin.y + f.rect.size.height)
                            .unwrap_or(frame.size.height * 0.75);
                        Some(Some((frame, top_y, st.popover.ui.history_range)))
                    }
                    FlyoutSource::Detached(id) => {
                        let det = st.detached.iter_mut().find(|d| d.id == id)?;
                        det.ui.active_flyout = Some(kind);
                        let frame: CGRect = unsafe { msg_send![&*det.panel, frame] };
                        let top_y = det
                            .flyouts
                            .iter()
                            .find(|f| f.kind == kind)
                            .map(|f| f.rect.origin.y + f.rect.size.height)
                            .unwrap_or(frame.size.height * 0.75);
                        Some(Some((frame, top_y, det.ui.history_range)))
                    }
                }
            });
            match next {
                Some(None) => {
                    close_flyout();
                    return;
                }
                Some(Some((frame, top_y, range))) => {
                    open_or_update_flyout(kind, source, frame, top_y, range);
                    if let Some(id) = detached_id {
                        need_detached = Some(id);
                    } else {
                        need_popover = true;
                    }
                }
                None => {}
            }
        }
        UiAction::CloseFlyout => {
            close_flyout();
            return;
        }
        UiAction::FlyoutToggleMapGlobal => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    match st.flyout.source {
                        Some(FlyoutSource::Detached(id)) => {
                            if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                                d.ui.flyout_map_global = !d.ui.flyout_map_global;
                            }
                        }
                        _ => {
                            st.popover.ui.flyout_map_global = !st.popover.ui.flyout_map_global;
                        }
                    }
                }
            });
            need_flyout = true;
        }
        UiAction::SelectTreemapTile(path_opt) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.selected_treemap_path = path_opt;
                        }
                    } else {
                        st.popover.ui.selected_treemap_path = path_opt;
                    }
                }
            });
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::FlyoutSelectRange(r) => {
            let src = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                st.flyout.range = r;
                match st.flyout.source {
                    Some(FlyoutSource::Popover) => st.popover.ui.history_range = r,
                    Some(FlyoutSource::Detached(id)) => {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.history_range = r;
                        }
                    }
                    None => {}
                }
                st.flyout.source
            });
            need_flyout = true;
            match src {
                Some(FlyoutSource::Popover) => need_popover = true,
                Some(FlyoutSource::Detached(id)) => need_detached = Some(id),
                None => {}
            }
        }
        UiAction::DetachCurrentPanel => {
            close_flyout();
            let _ = detach_current_popover((-16.0, -16.0), true);
            return;
        }
        UiAction::ToggleCollapseDetached => {
            if let Some(id) = detached_id {
                STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.collapsed = !d.ui.collapsed;
                        }
                    }
                });
                close_flyout();
                need_detached = Some(id);
            }
        }
        UiAction::ToggleExtendToBottom => {
            if let Some(id) = detached_id {
                STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            if d.ui.panel_max_height.is_some() {
                                // Restore original auto-fit size
                                d.ui.panel_max_height = None;
                                d.ui.scroll_offset = 0.0;
                            } else {
                                // Extend vertically to bottom of active screen
                                let frame: CGRect = unsafe { msg_send![&*d.panel, frame] };
                                let center = CGPoint {
                                    x: frame.origin.x + frame.size.width * 0.5,
                                    y: frame.origin.y + frame.size.height * 0.5,
                                };
                                let vis = screen_visible_frame_for(center);
                                let top_y = frame.origin.y + frame.size.height;
                                let avail_h = (top_y - (vis.origin.y + 8.0)).clamp(280.0, 1200.0);
                                d.ui.panel_max_height = Some(avail_h);
                            }
                        }
                    }
                });
                close_flyout();
                need_detached = Some(id);
            }
        }
        UiAction::CloseDetachedPanel => {
            if let Some(id) = detached_id {
                close_flyout();
                STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        if let Some(pos) = st.detached.iter().position(|d| d.id == id) {
                            let host = st.detached.remove(pos);
                            unsafe {
                                let _: () = msg_send![&*host.panel, orderOut: ptr::null::<AnyObject>()];
                            }
                        }
                    }
                });
            }
            return;
        }
        UiAction::ToggleDetachedFloat => {
            if let Some(id) = detached_id {
                STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.pinned_on_top = !d.ui.pinned_on_top;
                            let lvl: isize = if d.ui.pinned_on_top { 3 } else { 0 };
                            unsafe {
                                let _: () = msg_send![&*d.panel, setLevel: lvl];
                            }
                        }
                    }
                });
                need_detached = Some(id);
            }
        }
        UiAction::ToggleCompactCalendar => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.config.compact_calendar = !st.config.compact_calendar;
                    st.config.save();
                }
            });
            need_popover = true;
            need_all_detached = true;
            need_settings = true;
        }
        UiAction::CalendarPrevMonth => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.calendar_month_offset -= 1;
                        }
                    } else {
                        st.popover.ui.calendar_month_offset -= 1;
                    }
                }
            });
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::CalendarToday => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.calendar_month_offset = 0;
                        }
                    } else {
                        st.popover.ui.calendar_month_offset = 0;
                    }
                }
            });
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::CalendarNextMonth => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.calendar_month_offset += 1;
                        }
                    } else {
                        st.popover.ui.calendar_month_offset += 1;
                    }
                }
            });
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::CopyText(txt) => {
            copy_to_pasteboard(&txt);
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.copied_toast = Some("Copied!".into());
                        }
                    } else {
                        st.popover.ui.copied_toast = Some("Copied!".into());
                    }
                }
            });
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
            need_flyout = true;
        }
        UiAction::CopyPanelJson => {
            let json_opt = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                let snap = st.last_snapshot.as_ref()?;
                if let Some(id) = detached_id {
                    let d = st.detached.iter_mut().find(|d| d.id == id)?;
                    d.ui.copied_toast = Some("Copied JSON".into());
                    Some(crate::panels::build_panel_json(d.kind, snap, &d.ui))
                } else {
                    let kind = st.popover.open_kind?;
                    st.popover.ui.copied_toast = Some("Copied JSON".into());
                    Some(crate::panels::build_panel_json(kind, snap, &st.popover.ui))
                }
            });
            if let Some(json) = json_opt {
                copy_to_pasteboard(&json);
            }
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::CopyFlyoutJson => {
            let json_opt = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                let snap = st.last_snapshot.as_ref()?;
                let kind = st.flyout.active_kind?;
                let ui = match st.flyout.source {
                    Some(FlyoutSource::Detached(id)) => {
                        let d = st.detached.iter_mut().find(|d| d.id == id)?;
                        d.ui.copied_toast = Some("Copied JSON".into());
                        &d.ui
                    }
                    _ => {
                        st.popover.ui.copied_toast = Some("Copied JSON".into());
                        &st.popover.ui
                    }
                };
                Some(crate::panels::build_flyout_json(kind, snap, &st.collector.history, ui))
            });
            if let Some(json) = json_opt {
                copy_to_pasteboard(&json);
            }
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
            need_flyout = true;
        }
        UiAction::RevealPath(path) => {
            let is_mount_root = path == "/"
                || (path.starts_with("/Volumes/") && path.trim_end_matches('/').matches('/').count() <= 2);
            if is_mount_root {
                let _ = std::process::Command::new("open").arg(&path).spawn();
            } else {
                let _ = std::process::Command::new("open").args(["-R", &path]).spawn();
            }
            if detached_id.is_none() {
                close_popover();
            }
        }
        UiAction::EjectVolume(path) => {
            let _ = std::process::Command::new("diskutil")
                .args(["eject", &path])
                .spawn();
            if detached_id.is_none() {
                close_popover();
            }
        }
        UiAction::LaunchApp(app_name) => {
            let _ = std::process::Command::new("open")
                .args(["-a", app_name])
                .spawn();
            if detached_id.is_none() {
                close_popover();
            }
        }
        UiAction::OpenSettings => {
            open_settings_window();
            return;
        }
        UiAction::ToggleTempUnit => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.config.fahrenheit = !st.config.fahrenheit;
                    st.config.save();
                }
            });
            need_full_update = true;
            need_settings = true;
        }
        UiAction::CycleTheme => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let idx = ThemeId::ALL
                        .iter()
                        .position(|&t| t == st.config.theme)
                        .unwrap_or(0);
                    st.config.theme = ThemeId::ALL[(idx + 1) % ThemeId::ALL.len()];
                    st.config.save();
                }
            });
            need_full_update = true;
            need_settings = true;
        }
        UiAction::SetFanPreset(preset) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let res = st.collector.set_fan_preset(preset);
                    let status = Some(match res {
                        Ok(msg) => msg,
                        Err(_) => "Needs root SMC write".into(),
                    });
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.fan_status = status;
                        }
                    } else {
                        st.popover.ui.fan_status = status;
                    }
                }
            });
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::SelectSensorTab(idx) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.sensor_tab = idx;
                        }
                    } else {
                        st.popover.ui.sensor_tab = idx;
                    }
                }
            });
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::SelectSensorMetric(key, label) => {
            let source = match detached_id {
                Some(id) => FlyoutSource::Detached(id),
                None => FlyoutSource::Popover,
            };
            let kind = DetailChartKind::SensorMetric;
            let open_info = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                let (frame, range, ui) = match source {
                    FlyoutSource::Popover => {
                        let f: CGRect = unsafe { msg_send![&*st.popover.panel, frame] };
                        let r = st.popover.ui.history_range;
                        (f, r, &mut st.popover.ui)
                    }
                    FlyoutSource::Detached(id) => {
                        let det = st.detached.iter_mut().find(|d| d.id == id)?;
                        let f: CGRect = unsafe { msg_send![&*det.panel, frame] };
                        let r = det.ui.history_range;
                        (f, r, &mut det.ui)
                    }
                };
                ui.selected_sensor_key = Some(key);
                ui.selected_sensor_label = Some(label);
                ui.active_flyout = Some(kind);
                Some((frame, frame.size.height - 12.0, range))
            });
            if let Some((frame, top_y, range)) = open_info {
                open_or_update_flyout(kind, source, frame, top_y, range);
                if let Some(id) = detached_id {
                    need_detached = Some(id);
                } else {
                    need_popover = true;
                }
            }
        }
        UiAction::SelectDrive(mount_point) => {
            let source = match detached_id {
                Some(id) => FlyoutSource::Detached(id),
                None => FlyoutSource::Popover,
            };
            let kind = DetailChartKind::DriveDetail;
            let open_info = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                let (frame, range, ui) = match source {
                    FlyoutSource::Popover => {
                        let f: CGRect = unsafe { msg_send![&*st.popover.panel, frame] };
                        let r = st.popover.ui.history_range;
                        (f, r, &mut st.popover.ui)
                    }
                    FlyoutSource::Detached(id) => {
                        let det = st.detached.iter_mut().find(|d| d.id == id)?;
                        let f: CGRect = unsafe { msg_send![&*det.panel, frame] };
                        let r = det.ui.history_range;
                        (f, r, &mut det.ui)
                    }
                };
                ui.selected_drive_mount = Some(mount_point);
                ui.active_flyout = Some(kind);
                Some((frame, frame.size.height - 12.0, range))
            });
            if let Some((frame, top_y, range)) = open_info {
                open_or_update_flyout(kind, source, frame, top_y, range);
                if let Some(id) = detached_id {
                    need_detached = Some(id);
                } else {
                    need_popover = true;
                }
            }
        }
        UiAction::ToggleQuickSearch => {
            let mut need_device_scan = false;
            let mut focus_ptrs: Option<(usize, usize)> = None;
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.quick_search_open = !d.ui.quick_search_open;
                            d.ui.quick_search_query.clear();
                            d.ui.quick_search_sel = 0;
                            if d.ui.quick_search_open {
                                focus_ptrs = Some((
                                    &*d.panel as *const AnyObject as usize,
                                    &*d.canvas_view as *const OStatDetachedView as usize,
                                ));
                                if d.ui.devices_snapshot.is_none() && !d.ui.busy_devices {
                                    d.ui.busy_devices = true;
                                    need_device_scan = true;
                                }
                            }
                        }
                    } else {
                        st.popover.ui.quick_search_open = !st.popover.ui.quick_search_open;
                        st.popover.ui.quick_search_query.clear();
                        st.popover.ui.quick_search_sel = 0;
                        if st.popover.ui.quick_search_open {
                            focus_ptrs = Some((
                                &*st.popover.panel as *const AnyObject as usize,
                                &*st.popover.canvas_view as *const OStatPopoverView as usize,
                            ));
                            if st.popover.ui.devices_snapshot.is_none() && !st.popover.ui.busy_devices {
                                st.popover.ui.busy_devices = true;
                                need_device_scan = true;
                            }
                        }
                    }
                }
            });
            // Focus strictly AFTER releasing the STATE RefCell borrow to avoid re-entrant panics
            if let Some((panel_ptr, view_ptr)) = focus_ptrs {
                unsafe {
                    focus_panel_for_typing(&*(panel_ptr as *const AnyObject), view_ptr as *const AnyObject);
                }
            }
            if need_device_scan {
                spawn_bg(detached_id, move || AsyncPayload::Devices(ostat_core::devices::sample_devices()));
            }
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::CloseQuickSearch => {
            let mut should_close_pop = false;
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if detached_id.is_none() && st.popover.open_kind == Some(PanelKind::Search) {
                        should_close_pop = true;
                    }
                    let ui = if let Some(id) = detached_id {
                        st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui)
                    } else {
                        Some(&mut st.popover.ui)
                    };
                    if let Some(u) = ui {
                        u.quick_search_open = false;
                        u.quick_search_query.clear();
                        u.quick_search_sel = 0;
                    }
                }
            });
            if should_close_pop {
                close_popover();
                return;
            }
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::QuickSearchJumpPanel(kind, sub_tab) => {
            close_flyout();
            let mut scan_devices = false;
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.quick_search_open = false;
                            d.ui.quick_search_query.clear();
                            d.ui.scroll_offset = 0.0;
                            d.kind = kind;
                            if let Some(t) = sub_tab {
                                match kind {
                                    PanelKind::Cpu => d.ui.cpu_tab = t,
                                    PanelKind::Disks => d.ui.disk_tab = t,
                                    PanelKind::Network => d.ui.network_tab = t,
                                    PanelKind::Sensors => d.ui.sensor_tab = t,
                                    PanelKind::Devices => d.ui.devices_tab = t,
                                    _ => {}
                                }
                            }
                            if kind == PanelKind::Devices && d.ui.devices_snapshot.is_none() {
                                d.ui.busy_devices = true;
                                scan_devices = true;
                            }
                        }
                    } else {
                        st.popover.ui.quick_search_open = false;
                        st.popover.ui.quick_search_query.clear();
                        st.popover.ui.scroll_offset = 0.0;
                        st.popover.open_kind = Some(kind);
                        if let Some(t) = sub_tab {
                            match kind {
                                PanelKind::Cpu => st.popover.ui.cpu_tab = t,
                                PanelKind::Disks => st.popover.ui.disk_tab = t,
                                PanelKind::Network => st.popover.ui.network_tab = t,
                                PanelKind::Sensors => st.popover.ui.sensor_tab = t,
                                PanelKind::Devices => st.popover.ui.devices_tab = t,
                                _ => {}
                            }
                        }
                        if kind == PanelKind::Devices && st.popover.ui.devices_snapshot.is_none() {
                            st.popover.ui.busy_devices = true;
                            scan_devices = true;
                        }
                    }
                }
            });
            if scan_devices {
                spawn_bg(detached_id, move || AsyncPayload::Devices(ostat_core::devices::sample_devices()));
            }
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::QuickSearchJumpSensor(key, label) => {
            let source = match detached_id {
                Some(id) => FlyoutSource::Detached(id),
                None => FlyoutSource::Popover,
            };
            let open_info = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                let (frame, range, ui) = if let Some(id) = detached_id {
                    let det = st.detached.iter_mut().find(|d| d.id == id)?;
                    det.kind = PanelKind::Sensors;
                    let f: CGRect = unsafe { msg_send![&*det.panel, frame] };
                    (f, det.ui.history_range, &mut det.ui)
                } else {
                    st.popover.open_kind = Some(PanelKind::Sensors);
                    let f: CGRect = unsafe { msg_send![&*st.popover.panel, frame] };
                    (f, st.popover.ui.history_range, &mut st.popover.ui)
                };
                ui.quick_search_open = false;
                ui.quick_search_query.clear();
                ui.selected_sensor_key = Some(key);
                ui.selected_sensor_label = Some(label);
                ui.active_flyout = Some(DetailChartKind::SensorMetric);
                Some((frame, frame.size.height - 12.0, range))
            });
            if let Some((frame, top_y, range)) = open_info {
                open_or_update_flyout(DetailChartKind::SensorMetric, source, frame, top_y, range);
            }
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::QuickSearchJumpDevice(dev_id) => {
            let source = match detached_id {
                Some(id) => FlyoutSource::Detached(id),
                None => FlyoutSource::Popover,
            };
            let open_info = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                let (frame, range, ui) = if let Some(id) = detached_id {
                    let det = st.detached.iter_mut().find(|d| d.id == id)?;
                    det.kind = PanelKind::Devices;
                    let f: CGRect = unsafe { msg_send![&*det.panel, frame] };
                    (f, det.ui.history_range, &mut det.ui)
                } else {
                    st.popover.open_kind = Some(PanelKind::Devices);
                    let f: CGRect = unsafe { msg_send![&*st.popover.panel, frame] };
                    (f, st.popover.ui.history_range, &mut st.popover.ui)
                };
                ui.quick_search_open = false;
                ui.quick_search_query.clear();
                ui.selected_device_id = Some(dev_id);
                ui.active_flyout = Some(DetailChartKind::DeviceInspector);
                Some((frame, frame.size.height - 12.0, range))
            });
            if let Some((frame, top_y, range)) = open_info {
                open_or_update_flyout(DetailChartKind::DeviceInspector, source, frame, top_y, range);
            }
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::QuickSearchJumpProcess(pid) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.quick_search_open = false;
                            d.ui.quick_search_query.clear();
                        }
                    } else {
                        st.popover.ui.quick_search_open = false;
                        st.popover.ui.quick_search_query.clear();
                    }
                }
            });
            handle_ui_action_for(UiAction::InspectProcess(pid), detached_id);
            return;
        }
        UiAction::SelectDevicesTab(idx) => {
            let mut should_scan_mesh = false;
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let paired = ostat_core::peer_mesh::PeerTrustStore::load(&AppConfig::config_dir()).peers;
                    let active_id = st.remote_peer_session.as_ref().map(|(id, _)| id.clone());
                    let rstate = st.remote_peer_session.as_ref().map(|(_, s)| s.latest_state());
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.devices_tab = idx;
                            d.ui.scroll_offset = 0.0;
                            if idx == 3 {
                                d.ui.mesh_paired_peers = paired;
                                d.ui.mesh_active_peer_id = active_id;
                                d.ui.mesh_remote_state = rstate;
                                if d.ui.mesh_discovered_peers.is_empty() && !d.ui.busy_mesh_scan {
                                    d.ui.busy_mesh_scan = true;
                                    should_scan_mesh = true;
                                }
                            }
                        }
                    } else {
                        st.popover.ui.devices_tab = idx;
                        st.popover.ui.scroll_offset = 0.0;
                        if idx == 3 {
                            st.popover.ui.mesh_paired_peers = paired;
                            st.popover.ui.mesh_active_peer_id = active_id;
                            st.popover.ui.mesh_remote_state = rstate;
                            if st.popover.ui.mesh_discovered_peers.is_empty() && !st.popover.ui.busy_mesh_scan {
                                st.popover.ui.busy_mesh_scan = true;
                                should_scan_mesh = true;
                            }
                        }
                    }
                }
            });
            if should_scan_mesh {
                spawn_bg(detached_id, || {
                    AsyncPayload::MeshScan(ostat_core::peer_mesh::discover_bonjour_peers_quick(900))
                });
            }
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::RefreshDevices => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.busy_devices = true;
                        }
                    } else {
                        st.popover.ui.busy_devices = true;
                    }
                }
            });
            spawn_bg(detached_id, move || AsyncPayload::Devices(ostat_core::devices::sample_devices()));
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::OpenDevicesPanel => {
            close_flyout();
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.kind = PanelKind::Devices;
                            d.ui.busy_devices = true;
                        }
                    } else {
                        st.popover.open_kind = Some(PanelKind::Devices);
                        st.popover.ui.busy_devices = true;
                    }
                }
            });
            spawn_bg(detached_id, move || AsyncPayload::Devices(ostat_core::devices::sample_devices()));
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::SelectDevice(dev_id) => {
            let source = match detached_id {
                Some(id) => FlyoutSource::Detached(id),
                None => FlyoutSource::Popover,
            };
            let kind = DetailChartKind::DeviceInspector;
            let open_info = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                let (frame, range, ui) = match source {
                    FlyoutSource::Popover => {
                        let f: CGRect = unsafe { msg_send![&*st.popover.panel, frame] };
                        let r = st.popover.ui.history_range;
                        (f, r, &mut st.popover.ui)
                    }
                    FlyoutSource::Detached(id) => {
                        let det = st.detached.iter_mut().find(|d| d.id == id)?;
                        let f: CGRect = unsafe { msg_send![&*det.panel, frame] };
                        let r = det.ui.history_range;
                        (f, r, &mut det.ui)
                    }
                };
                ui.selected_device_id = Some(dev_id);
                ui.active_flyout = Some(kind);
                Some((frame, frame.size.height - 12.0, range))
            });
            if let Some((frame, top_y, range)) = open_info {
                open_or_update_flyout(kind, source, frame, top_y, range);
                if let Some(id) = detached_id {
                    need_detached = Some(id);
                } else {
                    need_popover = true;
                }
            }
        }
        UiAction::SelectNetworkTab(idx) => {
            let mut need_ports = false;
            let mut need_info = false;
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id {
                        st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui)
                    } else {
                        Some(&mut st.popover.ui)
                    };
                    if let Some(ui) = ui {
                        ui.network_tab = idx;
                        if idx == 1 && ui.net_info.is_none() {
                            need_info = true;
                        } else if idx == 4 && ui.inspector.is_none() {
                            need_ports = true;
                        }
                    }
                }
            });
            if need_info {
                spawn_bg(detached_id, || {
                    AsyncPayload::NetInfo(ostat_core::net_analyzer::collect_network_info())
                });
            }
            if need_ports {
                STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        if let Some(id) = detached_id {
                            if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                                d.ui.busy_inspector = true;
                            }
                        } else {
                            st.popover.ui.busy_inspector = true;
                        }
                    }
                });
                spawn_bg(detached_id, || {
                    AsyncPayload::Inspector(ostat_core::inspector::sample_ports_and_files())
                });
            }
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::SelectLanMode(m) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) { d.ui.lan_mode = m; }
                    } else {
                        st.popover.ui.lan_mode = m;
                    }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::SelectNetToolKind(k) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) { d.ui.net_tool_kind = k; }
                    } else {
                        st.popover.ui.net_tool_kind = k;
                    }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::SelectNetToolTarget(t) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) { d.ui.net_tool_target = t; d.ui.custom_tool_host = None; }
                    } else {
                        st.popover.ui.net_tool_target = t;
                        st.popover.ui.custom_tool_host = None;
                    }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::SelectTrafficSankeyMode(m) => {
            let fly_src = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                if let Some(id) = detached_id {
                    if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                        d.ui.traffic_sankey_mode = m;
                    }
                } else if let Some(FlyoutSource::Detached(id)) = st.flyout.source {
                    if st.flyout.active_kind == Some(DetailChartKind::TrafficSankey) {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.traffic_sankey_mode = m;
                        }
                    } else {
                        st.popover.ui.traffic_sankey_mode = m;
                    }
                } else {
                    st.popover.ui.traffic_sankey_mode = m;
                }
                if st.flyout.active_kind == Some(DetailChartKind::TrafficSankey) {
                    st.flyout.source
                } else {
                    None
                }
            });
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else if let Some(FlyoutSource::Detached(id)) = fly_src {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
            if fly_src.is_some() {
                need_flyout = true;
            }
        }
        UiAction::SelectLanHost(ip) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id { if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) { d.ui.selected_lan_host = ip; } }
                    else { st.popover.ui.selected_lan_host = ip; }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::SelectBonjourService(svc) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id { if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) { d.ui.selected_bonjour_svc = svc; } }
                    else { st.popover.ui.selected_bonjour_svc = svc; }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::SelectUpnpDevice(dev) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id { if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) { d.ui.selected_upnp_dev = dev; } }
                    else { st.popover.ui.selected_upnp_dev = dev; }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::SelectPingProto(p) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id { if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) { d.ui.ping_proto = p; } }
                    else { st.popover.ui.ping_proto = p; }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::SelectPingCount(cnt) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id { if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) { d.ui.ping_count = cnt; } }
                    else { st.popover.ui.ping_count = cnt; }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::SelectPortScanMode(pm) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id { if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) { d.ui.port_scan_mode = pm; } }
                    else { st.popover.ui.port_scan_mode = pm; }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::CancelLanScan => {
            ostat_core::net_analyzer::cancel_lan_scan();
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::CancelPortScan => {
            ostat_core::net_analyzer::cancel_port_scan();
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::CancelPing => {
            ostat_core::net_analyzer::cancel_ping_tool();
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::CancelDiskBench => {
            ostat_core::disk_bench::cancel_disk_bench();
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::CancelIperf3 => {
            ostat_core::iperf3::cancel_iperf3();
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::LookupPublicIpGeo(ip) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id { st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui) } else { Some(&mut st.popover.ui) };
                    if let Some(ui) = ui { ui.busy_ext_ip = true; }
                }
            });
            spawn_bg(detached_id, move || {
                AsyncPayload::PublicIpGeo(ostat_core::net_analyzer::lookup_ip_geo(&ip))
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::RunHostPing(ip) => {
            let ip_bg = ip.clone();
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id { st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui) } else { Some(&mut st.popover.ui) };
                    if let Some(ui) = ui {
                        ui.custom_tool_host = Some(ip);
                        ui.network_tab = 3;
                        ui.net_tool_kind = 0;
                        ui.busy_tool = true;
                        ui.busy_tool_label = Some(format!("Pinging {ip_bg}…"));
                    }
                }
            });
            spawn_bg(detached_id, move || {
                AsyncPayload::PingTool(ostat_core::net_analyzer::run_ping_advanced(&ip_bg, 4, "ICMP", 300, 56, false, 443))
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::RunHostPortScan(ip, mode) => {
            let ip_bg = ip.clone();
            let mode_bg = mode.clone();
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id { st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui) } else { Some(&mut st.popover.ui) };
                    if let Some(ui) = ui {
                        ui.custom_tool_host = Some(ip);
                        ui.network_tab = 3;
                        ui.net_tool_kind = 2;
                        ui.port_scan_mode = match mode.as_str() { "top1000" => 1, "all" => 2, _ => 0 };
                        ui.busy_tool = true;
                        ui.busy_tool_label = Some(format!("Scanning ports on {ip_bg}…"));
                    }
                }
            });
            spawn_bg(detached_id, move || {
                AsyncPayload::PortTool(ostat_core::net_analyzer::run_port_scan_mode(&ip_bg, &mode_bg))
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::RunHostRoute(ip) => {
            let ip_bg = ip.clone();
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id { st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui) } else { Some(&mut st.popover.ui) };
                    if let Some(ui) = ui {
                        ui.custom_tool_host = Some(ip);
                        ui.network_tab = 3;
                        ui.net_tool_kind = 3;
                        ui.busy_tool = true;
                        ui.busy_tool_label = Some(format!("Tracing route to {ip_bg}…"));
                    }
                }
            });
            spawn_bg(detached_id, move || {
                AsyncPayload::RouteTool(ostat_core::net_analyzer::run_traceroute(&ip_bg))
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::RunNetTool => {
            let (kind, host, mac, ping_proto, ping_cnt, port_mode) = STATE.with(|cell| {
                cell.borrow_mut().as_mut().map(|st| {
                    let ui = if let Some(id) = detached_id {
                        st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui)
                    } else {
                        Some(&mut st.popover.ui)
                    };
                    if let Some(ui) = ui {
                        let (h, m) = crate::panels::resolve_net_tool_target(ui);
                        let lbl = match ui.net_tool_kind {
                            0 => format!("Pinging {h}…"),
                            1 => format!("Querying DNS for {h}…"),
                            2 => format!("Scanning ports on {h}…"),
                            3 => format!("Tracing hops to {h}…"),
                            4 => format!("Querying WHOIS for {h}…"),
                            5 => format!("Looking up MAC {m}…"),
                            _ => format!("Calculating subnet {h}…"),
                        };
                        ui.busy_tool = true;
                        ui.busy_tool_label = Some(lbl);
                        (ui.net_tool_kind, h, m, ui.ping_proto, ui.ping_count, ui.port_scan_mode)
                    } else {
                        (0, "1.1.1.1".into(), "00:00:5e:00:53:01".into(), 0, 0, 0)
                    }
                }).unwrap_or((0, "1.1.1.1".into(), "00:00:5e:00:53:01".into(), 0, 0, 0))
            });
            spawn_bg(detached_id, move || match kind {
                0 => {
                    let proto = match ping_proto { 1 => "TCP", 2 => "UDP", _ => "ICMP" };
                    let count = match ping_cnt { 1 => 10, 2 => 20, _ => 4 };
                    AsyncPayload::PingTool(ostat_core::net_analyzer::run_ping_advanced(&host, count, proto, 280, 56, false, 443))
                }
                1 => AsyncPayload::DnsTool(ostat_core::net_analyzer::run_dns_lookup(&host, "ALL", None)),
                2 => {
                    let mode_str = match port_mode { 1 => "top1000", 2 => "all", _ => "common" };
                    AsyncPayload::PortTool(ostat_core::net_analyzer::run_port_scan_mode(&host, mode_str))
                }
                3 => AsyncPayload::RouteTool(ostat_core::net_analyzer::run_traceroute(&host)),
                4 => AsyncPayload::WhoisTool(ostat_core::net_analyzer::run_whois(&host)),
                5 => AsyncPayload::MacTool(ostat_core::net_analyzer::lookup_mac(&mac)),
                _ => {
                    let cidr = if host.contains('/') { host } else { format!("{host}/24") };
                    AsyncPayload::IpCalcTool(ostat_core::net_analyzer::calculate_ip(&cidr, Some(25), None, None))
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::RefreshNetInfo => {
            spawn_bg(detached_id, || {
                AsyncPayload::NetInfo(ostat_core::net_analyzer::collect_network_info())
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::FetchExternalIps => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id { st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui) } else { Some(&mut st.popover.ui) };
                    if let Some(ui) = ui { ui.busy_ext_ip = true; }
                }
            });
            spawn_bg(detached_id, || {
                AsyncPayload::ExternalIps(ostat_core::net_analyzer::fetch_external_ips())
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::SelectLanSubnet(sub) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id { st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui) } else { Some(&mut st.popover.ui) };
                    if let Some(ui) = ui { ui.lan_subnet = sub; }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::PromptCustomLanSubnet => {
            let default_val = STATE.with(|cell| {
                cell.borrow().as_ref().and_then(|st| {
                    let ui = if let Some(id) = detached_id { st.detached.iter().find(|d| d.id == id).map(|d| &d.ui) } else { Some(&st.popover.ui) };
                    ui.and_then(|u| u.lan_subnet.clone())
                }).unwrap_or_else(|| "10.0.0.0/24".into())
            });
            let escaped = default_val.replace('\\', "\\\\").replace('"', "\\\"");
            let script = format!(
                "text returned of (display dialog \"Enter LAN CIDR or IP range (e.g. 10.0.0.0/24, 192.168.1.1-50, 10.0.0.0/22):\" default answer \"{escaped}\" with title \"OpenStatMenus — Custom LAN Range\")"
            );
            if let Ok(out) = std::process::Command::new("osascript").args(["-e", &script]).output() {
                if out.status.success() {
                    let entered = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    let sub_opt = if entered.is_empty() { None } else { Some(entered) };
                    STATE.with(|cell| {
                        if let Some(st) = cell.borrow_mut().as_mut() {
                            let ui = if let Some(id) = detached_id { st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui) } else { Some(&mut st.popover.ui) };
                            if let Some(ui) = ui {
                                ui.lan_subnet = sub_opt.clone();
                                ui.busy_lan = true;
                            }
                        }
                    });
                    spawn_bg(detached_id, move || {
                        AsyncPayload::LanScan(ostat_core::net_analyzer::scan_lan_devices(sub_opt.as_deref()))
                    });
                }
            }
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::PromptCustomToolHost => {
            let (default_val, kind, ping_proto, ping_cnt, port_mode) = STATE.with(|cell| {
                cell.borrow().as_ref().map(|st| {
                    let ui = if let Some(id) = detached_id { st.detached.iter().find(|d| d.id == id).map(|d| &d.ui) } else { Some(&st.popover.ui) };
                    if let Some(u) = ui {
                        let (h, _) = crate::panels::resolve_net_tool_target(u);
                        (u.custom_tool_host.clone().unwrap_or(h), u.net_tool_kind, u.ping_proto, u.ping_count, u.port_scan_mode)
                    } else {
                        ("1.1.1.1".into(), 0, 0, 0, 0)
                    }
                }).unwrap_or(("1.1.1.1".into(), 0, 0, 0, 0))
            });
            let escaped = default_val.replace('\\', "\\\\").replace('"', "\\\"");
            let prompt_msg = match kind {
                5 => "Enter MAC address or OUI prefix (e.g. 00:00:5e:00:53:01):",
                6 => "Enter IPv4 address or CIDR (e.g. 10.0.0.1/22 or 192.168.1.10/24):",
                _ => "Enter target IP address or hostname (e.g. 192.168.1.50, 8.8.8.8, github.com):",
            };
            let script = format!(
                "text returned of (display dialog \"{prompt_msg}\" default answer \"{escaped}\" with title \"OpenStatMenus — Custom Target\")"
            );
            if let Ok(out) = std::process::Command::new("osascript").args(["-e", &script]).output() {
                if out.status.success() {
                    let entered = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !entered.is_empty() {
                        let (host, mac) = STATE.with(|cell| {
                            cell.borrow_mut().as_mut().map(|st| {
                                let ui = if let Some(id) = detached_id { st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui) } else { Some(&mut st.popover.ui) };
                                if let Some(ui) = ui {
                                    ui.custom_tool_host = Some(entered.clone());
                                    let (h, m) = crate::panels::resolve_net_tool_target(ui);
                                    ui.busy_tool = true;
                                    ui.busy_tool_label = Some(format!("Querying {h}…"));
                                    (h, m)
                                } else {
                                    (entered.clone(), entered.clone())
                                }
                            }).unwrap_or((entered.clone(), entered.clone()))
                        });
                        spawn_bg(detached_id, move || match kind {
                            0 => {
                                let proto = match ping_proto { 1 => "TCP", 2 => "UDP", _ => "ICMP" };
                                let count = match ping_cnt { 1 => 10, 2 => 20, _ => 4 };
                                AsyncPayload::PingTool(ostat_core::net_analyzer::run_ping_advanced(&host, count, proto, 280, 56, false, 443))
                            }
                            1 => AsyncPayload::DnsTool(ostat_core::net_analyzer::run_dns_lookup(&host, "ALL", None)),
                            2 => {
                                let mode_str = match port_mode { 1 => "top1000", 2 => "all", _ => "common" };
                                AsyncPayload::PortTool(ostat_core::net_analyzer::run_port_scan_mode(&host, mode_str))
                            }
                            3 => AsyncPayload::RouteTool(ostat_core::net_analyzer::run_traceroute(&host)),
                            4 => AsyncPayload::WhoisTool(ostat_core::net_analyzer::run_whois(&host)),
                            5 => AsyncPayload::MacTool(ostat_core::net_analyzer::lookup_mac(&mac)),
                            _ => {
                                let cidr = if host.contains('/') { host } else { format!("{host}/24") };
                                AsyncPayload::IpCalcTool(ostat_core::net_analyzer::calculate_ip(&cidr, Some(25), None, None))
                            }
                        });
                    }
                }
            }
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::PromptCustomIperf3Host => {
            let default_val = STATE.with(|cell| {
                cell.borrow().as_ref().and_then(|st| {
                    let ui = if let Some(id) = detached_id { st.detached.iter().find(|d| d.id == id).map(|d| &d.ui) } else { Some(&st.popover.ui) };
                    ui.and_then(|u| u.iperf3_host.clone())
                }).unwrap_or_else(|| "192.168.1.1".into())
            });
            let escaped = default_val.replace('\\', "\\\\").replace('"', "\\\"");
            let script = format!(
                "text returned of (display dialog \"Enter iPerf3 server IP address or hostname (port 5201):\" default answer \"{escaped}\" with title \"OpenStatMenus — Custom iPerf3 Host\")"
            );
            if let Ok(out) = std::process::Command::new("osascript").args(["-e", &script]).output() {
                if out.status.success() {
                    let entered = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !entered.is_empty() {
                        STATE.with(|cell| {
                            if let Some(st) = cell.borrow_mut().as_mut() {
                                let ui = if let Some(id) = detached_id { st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui) } else { Some(&mut st.popover.ui) };
                                if let Some(ui) = ui {
                                    ui.iperf3_host = Some(entered);
                                }
                            }
                        });
                    }
                }
            }
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::ScanLan => {
            let (mode, sub_opt) = STATE.with(|cell| {
                cell.borrow_mut().as_mut().map(|st| {
                    let ui = if let Some(id) = detached_id {
                        st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui)
                    } else {
                        Some(&mut st.popover.ui)
                    };
                    if let Some(ui) = ui {
                        ui.busy_lan = true;
                        (ui.lan_mode, ui.lan_subnet.clone())
                    } else {
                        (0, None)
                    }
                }).unwrap_or((0, None))
            });
            spawn_bg(detached_id, move || match mode {
                0 => AsyncPayload::LanScan(ostat_core::net_analyzer::scan_lan_devices(sub_opt.as_deref())),
                1 => AsyncPayload::BonjourScan(ostat_core::net_analyzer::discover_bonjour_services(1400)),
                _ => AsyncPayload::UpnpScan(ostat_core::net_analyzer::discover_upnp_devices(1500)),
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::RunSpeedTest => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id { st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui) } else { Some(&mut st.popover.ui) };
                    if let Some(ui) = ui { ui.busy_speed = true; }
                }
            });
            spawn_bg(detached_id, || {
                AsyncPayload::SpeedTest(ostat_core::net_analyzer::run_speed_test())
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::CancelSpeedTest => {
            ostat_core::net_analyzer::cancel_speed_test();
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::SelectSpeedTestMode(m) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) { d.ui.speed_test_mode = m; }
                    } else {
                        st.popover.ui.speed_test_mode = m;
                    }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::SelectIperf3Host(h) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id { st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui) } else { Some(&mut st.popover.ui) };
                    if let Some(ui) = ui { ui.iperf3_host = h; }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::SelectIperf3Mode(m) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id { st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui) } else { Some(&mut st.popover.ui) };
                    if let Some(ui) = ui {
                        ui.iperf3_mode = m;
                        ui.iperf3_reverse = m == 1;
                    }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::SelectIperf3Streams(p) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id { st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui) } else { Some(&mut st.popover.ui) };
                    if let Some(ui) = ui { ui.iperf3_streams = p.clamp(1, 8); }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::RunIperf3 => {
            let (host, mode_idx, streams, auto_start_srv) = STATE.with(|cell| {
                cell.borrow_mut().as_mut().map(|st| {
                    let ui = if let Some(id) = detached_id {
                        st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui)
                    } else {
                        Some(&mut st.popover.ui)
                    };
                    if let Some(ui) = ui {
                        let h = ui
                            .iperf3_host
                            .clone()
                            .unwrap_or_else(|| {
                                if ui.iperf3_server_on {
                                    "127.0.0.1".to_string()
                                } else {
                                    ui.custom_tool_host
                                        .clone()
                                        .or_else(|| {
                                            ui.net_info
                                                .as_ref()
                                                .and_then(|n| n.connection.default_gateway_v4.clone())
                                        })
                                        .unwrap_or_else(|| "127.0.0.1".into())
                                }
                            });
                        let need_srv = h == "127.0.0.1" && !ui.iperf3_server_on;
                        if need_srv {
                            ui.iperf3_server_on = true;
                        }
                        ui.busy_iperf3 = true;
                        (h, ui.iperf3_mode, ui.iperf3_streams.max(1), need_srv)
                    } else {
                        ("127.0.0.1".into(), 0, 2, false)
                    }
                }).unwrap_or(("127.0.0.1".into(), 0, 2, false))
            });
            spawn_bg(detached_id, move || {
                if auto_start_srv {
                    let _ = ostat_core::iperf3::start_iperf3_server(5201);
                }
                let mode_str = match mode_idx {
                    1 => "download",
                    2 => "upload",
                    _ => "both",
                };
                AsyncPayload::Iperf3(ostat_core::iperf3::run_iperf3_client(
                    ostat_core::iperf3::Iperf3Config {
                        host,
                        port: 5201,
                        duration_secs: 4,
                        parallel: streams,
                        reverse: mode_idx == 1,
                        mode: mode_str.into(),
                    },
                ))
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::ToggleIperf3Reverse => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id { st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui) } else { Some(&mut st.popover.ui) };
                    if let Some(ui) = ui {
                        ui.iperf3_mode = (ui.iperf3_mode + 1) % 3;
                        ui.iperf3_reverse = ui.iperf3_mode == 1;
                    }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::ToggleIperf3Server => {
            let cur = STATE.with(|cell| {
                cell.borrow().as_ref().map(|st| {
                    detached_id
                        .and_then(|id| st.detached.iter().find(|d| d.id == id).map(|d| d.ui.iperf3_server_on))
                        .unwrap_or(st.popover.ui.iperf3_server_on)
                }).unwrap_or(false)
            });
            let status = if cur {
                ostat_core::iperf3::stop_iperf3_server()
            } else {
                ostat_core::iperf3::start_iperf3_server(5201)
            };
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) { d.ui.iperf3_server_on = status.running; }
                    } else {
                        st.popover.ui.iperf3_server_on = status.running;
                    }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::SelectCpuTab(idx) => {
            let mut snap_clone = None;
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id {
                        st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui)
                    } else {
                        Some(&mut st.popover.ui)
                    };
                    if let Some(ui) = ui {
                        ui.cpu_tab = idx;
                        if idx == 2 && ui.triage_report.is_none() && !ui.busy_triage {
                            ui.busy_triage = true;
                            snap_clone = st.last_snapshot.clone();
                        }
                    }
                }
            });
            if let Some(sp) = snap_clone {
                spawn_bg(detached_id, move || {
                    AsyncPayload::Triage(ostat_core::triage::run_first_five_minutes(&sp))
                });
            }
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::RunTriage => {
            let snap_clone = STATE.with(|cell| {
                cell.borrow_mut().as_mut().and_then(|st| {
                    let ui = if let Some(id) = detached_id { st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui) } else { Some(&mut st.popover.ui) };
                    if let Some(ui) = ui { ui.busy_triage = true; }
                    st.last_snapshot.clone()
                })
            });
            if let Some(sp) = snap_clone {
                spawn_bg(detached_id, move || {
                    AsyncPayload::Triage(ostat_core::triage::run_first_five_minutes(&sp))
                });
            }
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::SelectTriageStep(step) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.selected_triage_step = step;
                        }
                    } else {
                        st.popover.ui.selected_triage_step = step;
                    }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::SelectDiskBenchVolume(vidx) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) { d.ui.disk_bench_vol_idx = vidx; }
                    } else {
                        st.popover.ui.disk_bench_vol_idx = vidx;
                    }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::SelectDiskBenchMode(m) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) { d.ui.disk_bench_mode = m; }
                    } else {
                        st.popover.ui.disk_bench_mode = m;
                    }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::SelectDiskBenchSize(s) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) { d.ui.disk_bench_size_idx = s; }
                    } else {
                        st.popover.ui.disk_bench_size_idx = s;
                    }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::ToggleDiskBenchDirectIo => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) { d.ui.disk_bench_direct_io = !d.ui.disk_bench_direct_io; }
                    } else {
                        st.popover.ui.disk_bench_direct_io = !st.popover.ui.disk_bench_direct_io;
                    }
                }
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::RunDiskBench => {
            let cfg_opt = STATE.with(|cell| {
                cell.borrow_mut().as_mut().and_then(|st| {
                    let target_path = {
                        let ui_ref = detached_id
                            .and_then(|id| st.detached.iter().find(|d| d.id == id).map(|d| &d.ui))
                            .unwrap_or(&st.popover.ui);
                        st.last_snapshot
                            .as_ref()
                            .and_then(|sp| sp.disks.volumes.get(ui_ref.disk_bench_vol_idx))
                            .map(|v| v.mount_point.clone())
                            .unwrap_or_default()
                    };
                    let ui = if let Some(id) = detached_id {
                        st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui)?
                    } else {
                        &mut st.popover.ui
                    };
                    ui.busy_disk_bench = true;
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
                    Some(ostat_core::disk_bench::DiskBenchConfig {
                        target_path,
                        mode,
                        size_mb,
                        block_kb,
                        direct_io: ui.disk_bench_direct_io,
                    })
                })
            });
            if let Some(bcfg) = cfg_opt {
                spawn_bg(detached_id, move || {
                    AsyncPayload::DiskBench(ostat_core::disk_bench::run_disk_bench(bcfg))
                });
            }
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::RunSysBench => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id {
                        st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui)
                    } else {
                        Some(&mut st.popover.ui)
                    };
                    if let Some(ui) = ui {
                        ui.busy_sys_bench = true;
                    }
                }
            });
            spawn_bg(detached_id, move || {
                AsyncPayload::SysBench(ostat_core::sys_bench::run_sys_benchmark())
            });
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::CancelSysBench => {
            ostat_core::sys_bench::cancel_sys_benchmark();
            if let Some(id) = detached_id { need_detached = Some(id); } else { need_popover = true; }
        }
        UiAction::SelectProcSort(idx) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.proc_sort = idx;
                        }
                    } else {
                        st.popover.ui.proc_sort = idx;
                    }
                }
            });
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::InspectProcess(pid) => {
            let source = match detached_id {
                Some(id) => FlyoutSource::Detached(id),
                None => FlyoutSource::Popover,
            };
            let kind = DetailChartKind::ProcessInspector(pid);
            let open_info = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                let (frame, range, ui) = match source {
                    FlyoutSource::Popover => {
                        let f: CGRect = unsafe { msg_send![&*st.popover.panel, frame] };
                        let r = st.popover.ui.history_range;
                        (f, r, &mut st.popover.ui)
                    }
                    FlyoutSource::Detached(id) => {
                        let det = st.detached.iter_mut().find(|d| d.id == id)?;
                        let f: CGRect = unsafe { msg_send![&*det.panel, frame] };
                        let r = det.ui.history_range;
                        (f, r, &mut det.ui)
                    }
                };
                if ui.active_flyout != Some(kind) {
                    ui.proc_detail_tab = 0;
                    ui.proc_detail = None;
                }
                ui.active_flyout = Some(kind);
                ui.busy_proc_detail = true;
                ui.armed_signal = None;
                ui.copied_toast = None;
                Some((frame, frame.size.height - 12.0, range))
            });
            if let Some((frame, top_y, range)) = open_info {
                open_or_update_flyout(kind, source, frame, top_y, range);
                spawn_bg(detached_id, move || {
                    AsyncPayload::ProcessDetail(pid, ostat_core::process_detail::inspect_process(pid))
                });
                if let Some(id) = detached_id {
                    need_detached = Some(id);
                } else {
                    need_popover = true;
                }
            }
        }
        UiAction::SelectProcDetailTab(tab) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id {
                        st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui)
                    } else {
                        Some(&mut st.popover.ui)
                    };
                    if let Some(ui) = ui {
                        ui.proc_detail_tab = tab;
                        ui.armed_signal = None;
                        ui.copied_toast = None;
                    }
                }
            });
            need_flyout = true;
        }
        UiAction::RefreshProcessDetail => {
            let pid_opt = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                let ui = if let Some(id) = detached_id {
                    st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui)
                } else {
                    Some(&mut st.popover.ui)
                }?;
                if let Some(DetailChartKind::ProcessInspector(pid)) = ui.active_flyout {
                    ui.busy_proc_detail = true;
                    ui.armed_signal = None;
                    ui.copied_toast = None;
                    Some(pid)
                } else {
                    None
                }
            });
            if let Some(pid) = pid_opt {
                spawn_bg(detached_id, move || {
                    AsyncPayload::ProcessDetail(pid, ostat_core::process_detail::inspect_process(pid))
                });
                need_flyout = true;
            }
        }
        UiAction::ArmSignalProcess(pid, force) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id {
                        st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui)
                    } else {
                        Some(&mut st.popover.ui)
                    };
                    if let Some(ui) = ui {
                        ui.armed_signal = Some((pid, force));
                        ui.copied_toast = None;
                    }
                }
            });
            need_flyout = true;
        }
        UiAction::ConfirmSignalProcess(pid, force) => {
            let res = ostat_core::process_detail::signal_process(pid, force);
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id {
                        st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui)
                    } else {
                        Some(&mut st.popover.ui)
                    };
                    if let Some(ui) = ui {
                        ui.armed_signal = None;
                        ui.copied_toast = Some(match res {
                            Ok(m) => m,
                            Err(e) => e,
                        });
                    }
                }
            });
            spawn_bg(detached_id, move || {
                std::thread::sleep(std::time::Duration::from_millis(250));
                AsyncPayload::ProcessDetail(pid, ostat_core::process_detail::inspect_process(pid))
            });
            need_flyout = true;
        }
        UiAction::SelectDiskTab(idx) => {
            let mut need_space = false;
            let mut need_inspect = false;
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id {
                        st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui)
                    } else {
                        Some(&mut st.popover.ui)
                    };
                    if let Some(ui) = ui {
                        ui.disk_tab = idx;
                        if idx == 1 && ui.space_map.is_none() && !ui.busy_spacemap {
                            ui.busy_spacemap = true;
                            need_space = true;
                        } else if idx == 2 && ui.inspector.is_none() && !ui.busy_inspector {
                            ui.busy_inspector = true;
                            need_inspect = true;
                        }
                    }
                }
            });
            if need_space {
                spawn_bg(detached_id, || AsyncPayload::SpaceMap {
                    result: ostat_core::storage_map::scan_space_map(None),
                    push_target: None,
                    reset_stack: false,
                });
            }
            if need_inspect {
                spawn_bg(detached_id, || {
                    AsyncPayload::Inspector(ostat_core::inspector::sample_ports_and_files())
                });
            }
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::RefreshInspector => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id { st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui) } else { Some(&mut st.popover.ui) };
                    if let Some(ui) = ui { ui.busy_inspector = true; }
                }
            });
            spawn_bg(detached_id, || {
                AsyncPayload::Inspector(ostat_core::inspector::sample_ports_and_files())
            });
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::RefreshInspectorElevated => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id { st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui) } else { Some(&mut st.popover.ui) };
                    if let Some(ui) = ui { ui.busy_inspector = true; }
                }
            });
            spawn_bg(detached_id, || {
                AsyncPayload::InspectorElevated(ostat_core::inspector::sample_ports_and_files_elevated())
            });
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::RefreshSpaceMap(root_opt) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let ui = if let Some(id) = detached_id { st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui) } else { Some(&mut st.popover.ui) };
                    if let Some(ui) = ui { ui.busy_spacemap = true; }
                }
            });
            spawn_bg(detached_id, move || {
                let sm = ostat_core::storage_map::scan_space_map(root_opt.as_deref());
                let reset_stack = root_opt.is_none();
                AsyncPayload::SpaceMap {
                    result: sm,
                    push_target: root_opt,
                    reset_stack,
                }
            });
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::SpaceMapGoUp => {
            let prev = STATE.with(|cell| {
                cell.borrow_mut().as_mut().and_then(|st| {
                    let ui = if let Some(id) = detached_id {
                        st.detached.iter_mut().find(|d| d.id == id).map(|d| &mut d.ui)
                    } else {
                        Some(&mut st.popover.ui)
                    };
                    if let Some(u) = ui {
                        let p = u.space_nav_stack.pop();
                        if p.is_some() {
                            u.busy_spacemap = true;
                        }
                        p
                    } else {
                        None
                    }
                })
            });
            if let Some(path) = prev {
                spawn_bg(detached_id, move || AsyncPayload::SpaceMap {
                    result: ostat_core::storage_map::scan_space_map(Some(&path)),
                    push_target: None,
                    reset_stack: false,
                });
            }
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::Quit => unsafe {
            let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let _: () = msg_send![app, terminate: ptr::null::<AnyObject>()];
            return;
        },
        UiAction::SelectSettingsTab(idx) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.settings.ui.active_tab = idx;
                    st.settings.ui.token_picker_open = false;
                    st.settings.ui.token_picker_scroll = 0.0;
                }
            });
            need_settings = true;
        }
        UiAction::ToggleTokenPicker => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.settings.ui.token_picker_open = !st.settings.ui.token_picker_open;
                    st.settings.ui.token_picker_scroll = 0.0;
                }
            });
            need_settings = true;
        }
        UiAction::AddMenubarToken(mod_id, tok) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let list = st.config.tokens_for_mut(mod_id);
                    if list.len() < 12 {
                        list.push(tok);
                    }
                    st.config.save();
                }
            });
            need_full_update = true;
            need_settings = true;
        }
        UiAction::RemoveMenubarToken(mod_id, idx) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let list = st.config.tokens_for_mut(mod_id);
                    if idx < list.len() && list.len() > 1 {
                        list.remove(idx);
                    }
                    st.config.save();
                }
            });
            need_full_update = true;
            need_settings = true;
        }
        UiAction::ResetMenubarTokens(mod_id) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    *st.config.tokens_for_mut(mod_id) = default_tokens_for(mod_id);
                    st.config.save();
                }
            });
            need_full_update = true;
            need_settings = true;
        }
        UiAction::ToggleCombinedSection(sec) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(pos) = st.config.combined_sections.iter().position(|s| s == sec) {
                        if st.config.combined_sections.len() > 1 {
                            st.config.combined_sections.remove(pos);
                        }
                    } else {
                        st.config.combined_sections.push(sec.to_string());
                    }
                    st.config.save();
                }
            });
            need_popover = true;
            need_settings = true;
        }
        UiAction::CycleProcessCount => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.config.process_count = match st.config.process_count {
                        3 => 5,
                        5 => 8,
                        _ => 3,
                    };
                    st.config.save();
                }
            });
            need_popover = true;
            need_settings = true;
        }
        UiAction::ToggleCenteredWaveforms => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.config.centered_waveforms = !st.config.centered_waveforms;
                    st.config.save();
                }
            });
            need_popover = true;
            need_settings = true;
        }
        UiAction::ToggleModule(name) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    match name {
                        "cpu" => st.config.show_cpu = !st.config.show_cpu,
                        "memory" => st.config.show_memory = !st.config.show_memory,
                        "disks" => st.config.show_disks = !st.config.show_disks,
                        "network" => st.config.show_network = !st.config.show_network,
                        "sensors" => st.config.show_sensors = !st.config.show_sensors,
                        "battery" => st.config.show_battery = !st.config.show_battery,
                        "clock" => st.config.show_clock = !st.config.show_clock,
                        "weather" => st.config.show_weather = !st.config.show_weather,
                        "astronomy" => st.config.show_astronomy = !st.config.show_astronomy,
                        "combined" => st.config.combined_mode = !st.config.combined_mode,
                        _ => {}
                    }
                    st.config.save();
                }
            });
            need_full_update = true;
            need_settings = true;
        }
        UiAction::CycleModuleStyle(name) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    use crate::config::*;
                    match name {
                        "cpu" => {
                            st.config.cpu_style = st.config.cpu_style.next();
                            st.config.cpu_tokens = match st.config.cpu_style {
                                CpuMenubarStyle::GraphAndPct => default_tokens_for("cpu"),
                                CpuMenubarStyle::CoreBars => vec![MenubarToken::CpuLabelPct, MenubarToken::CpuCores],
                                CpuMenubarStyle::PctOnly => vec![MenubarToken::CpuLabelPct],
                                CpuMenubarStyle::LoadAvg => vec![MenubarToken::LoadLabelVal],
                            };
                        }
                        "memory" => {
                            st.config.mem_style = st.config.mem_style.next();
                            st.config.mem_tokens = match st.config.mem_style {
                                MemMenubarStyle::RingAndPct => default_tokens_for("memory"),
                                MemMenubarStyle::BarAndPct => vec![MenubarToken::MemVertBar, MenubarToken::MemLabelPct],
                                MemMenubarStyle::UsedGb => vec![MenubarToken::MemUsedFree],
                                MemMenubarStyle::PressureGraph => vec![MenubarToken::MemPie, MenubarToken::MemLabelPct],
                            };
                        }
                        "disks" => {
                            st.config.disk_style = st.config.disk_style.next();
                            st.config.disk_tokens = match st.config.disk_style {
                                DiskMenubarStyle::DualSpeed => default_tokens_for("disks"),
                                DiskMenubarStyle::Sparkline => vec![MenubarToken::DiskHistory, MenubarToken::DiskActivityRW],
                                DiskMenubarStyle::SpaceBar => vec![MenubarToken::DiskSpaceUF],
                            };
                        }
                        "network" => {
                            st.config.net_style = st.config.net_style.next();
                            st.config.net_tokens = match st.config.net_style {
                                NetMenubarStyle::DualSpeed => default_tokens_for("network"),
                                NetMenubarStyle::Sparkline => vec![MenubarToken::NetHistory, MenubarToken::NetBandwidth],
                                NetMenubarStyle::Compact => vec![MenubarToken::NetActivityDots, MenubarToken::NetPing],
                            };
                        }
                        "sensors" => {
                            st.config.sensor_style = st.config.sensor_style.next();
                            st.config.sensor_tokens = match st.config.sensor_style {
                                SensorMenubarStyle::TempDot => default_tokens_for("sensors"),
                                SensorMenubarStyle::TempAndFan => vec![MenubarToken::SensorCpuLabelTemp, MenubarToken::SensorFanRpm],
                                SensorMenubarStyle::PowerWatts => vec![MenubarToken::SensorPowerWatts],
                            };
                        }
                        "battery" => {
                            st.config.battery_style = st.config.battery_style.next();
                            st.config.battery_tokens = match st.config.battery_style {
                                BatteryMenubarStyle::IconAndPct => vec![MenubarToken::BatIcon, MenubarToken::BatPct],
                                BatteryMenubarStyle::PctOnly => default_tokens_for("battery"),
                                BatteryMenubarStyle::Watts => vec![MenubarToken::BatWatts],
                            };
                        }
                        "clock" => {
                            st.config.clock_style = st.config.clock_style.next();
                            st.config.clock_tokens = match st.config.clock_style {
                                ClockMenubarStyle::DayTime => vec![MenubarToken::TimeShort],
                                ClockMenubarStyle::TimeSeconds => vec![MenubarToken::TimeSeconds],
                                ClockMenubarStyle::DateAndTime => vec![MenubarToken::TimeDayTime],
                            };
                        }
                        _ => {}
                    }
                    st.config.save();
                }
            });
            need_full_update = true;
            need_settings = true;
        }
        UiAction::SetTheme(t) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.config.theme = t;
                    st.config.save();
                }
            });
            need_full_update = true;
            need_settings = true;
        }
        UiAction::SetInterval(secs) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.config.update_interval_secs = secs;
                    st.config.save();
                    if let Some(old) = st.timer.take() {
                        unsafe {
                            let _: () = msg_send![&*old, invalidate];
                        }
                    }
                    st.timer = Some(schedule_timer(&st.controller, secs));
                }
            });
            need_settings = true;
        }
        UiAction::SetPingHost(host) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.config.ping_host = host.to_string();
                    st.config.save();
                    st.collector.set_ping_host(host.to_string());
                }
            });
            need_settings = true;
        }
        UiAction::ToggleWorldClock(idx) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(c) = st.config.world_clocks.get_mut(idx) {
                        c.enabled = !c.enabled;
                        st.config.save();
                    }
                }
            });
            need_settings = true;
            need_popover = true;
        }
        UiAction::SetWeatherPreset(preset) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.config.custom_weather_city =
                        preset.map(|(n, la, lo)| (n.to_string(), la, lo));
                    st.config.save();
                    st.collector
                        .set_weather_location(st.config.custom_weather_city.clone());
                }
            });
            need_full_update = true;
            need_settings = true;
        }
        UiAction::ToggleAlertRule(idx) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(r) = st.config.alert_rules.get_mut(idx) {
                        r.enabled = !r.enabled;
                        st.config.save();
                    }
                }
            });
            need_settings = true;
        }
        UiAction::AdjustAlertThreshold(idx, delta) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(r) = st.config.alert_rules.get_mut(idx) {
                        r.threshold = (r.threshold + delta).clamp(5.0, 200.0);
                        st.config.save();
                    }
                }
            });
            need_settings = true;
        }
        UiAction::TestNotification => {
            let _ = std::process::Command::new("/usr/bin/osascript")
                .args([
                    "-e",
                    "display notification \"Alerts are active and working.\" with title \"OpenStatMenus\" subtitle \"Test Notification\"",
                ])
                .spawn();
        }
        UiAction::ToggleLaunchAtLogin => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.config.launch_at_login = !st.config.launch_at_login;
                    st.config.save();
                    st.config.sync_launch_agent();
                }
            });
            need_settings = true;
        }
        UiAction::ToggleRecordHistory => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.config.record_history = !st.config.record_history;
                    st.config.save();
                }
            });
            need_settings = true;
        }
        UiAction::ToggleNotifications => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.config.notifications_enabled = !st.config.notifications_enabled;
                    st.config.save();
                }
            });
            need_settings = true;
        }
        UiAction::TogglePauseMonitoring => {
            let resumed = STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.config.monitoring_paused = !st.config.monitoring_paused;
                    st.config.save();
                    !st.config.monitoring_paused
                } else {
                    false
                }
            });
            need_settings = true;
            if resumed {
                need_full_update = true;
            }
        }
        UiAction::CycleLanguage => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let next = ostat_core::i18n::next_language_code(&st.config.language);
                    st.config.language = next.to_string();
                    ostat_core::i18n::set_active_language(&st.config.language);
                    st.config.save();
                }
            });
            need_settings = true;
            need_popover = true;
            need_all_detached = true;
        }
        UiAction::ExportConfig => {
            let exported = STATE.with(|cell| {
                cell.borrow().as_ref().map(|st| {
                    let p = AppConfig::default_export_path();
                    st.config.export_to_path(&p)
                })
            });
            if let Some(Ok(path)) = exported {
                let msg = format!(
                    "display notification \"Saved to {}\" with title \"OpenStatMenus\" subtitle \"Config Exported\"",
                    path.display().to_string().replace('"', "'")
                );
                let _ = std::process::Command::new("/usr/bin/osascript").args(["-e", &msg]).spawn();
            }
        }
        UiAction::ResetAllConfig => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.config = AppConfig::default();
                    st.config.save();
                }
            });
            need_settings = true;
            need_full_update = true;
        }
        UiAction::CheckForUpdates => {
            std::thread::spawn(|| {
                let info = crate::check_latest_github_release();
                let body = if info.update_available {
                    format!("New version v{} available (you have v{}).", info.latest_version, info.current_version)
                } else if let Some(err) = info.error {
                    format!("Update check failed: {err}")
                } else {
                    format!("OpenStatMenus v{} is up to date.", info.current_version)
                };
                let script = format!(
                    "display notification \"{}\" with title \"OpenStatMenus\" subtitle \"Update Check\"",
                    body.replace('"', "'")
                );
                let _ = std::process::Command::new("/usr/bin/osascript").args(["-e", &script]).spawn();
                if info.update_available {
                    let _ = std::process::Command::new("/usr/bin/open").arg(&info.release_url).spawn();
                }
            });
        }
        UiAction::ToggleAutoUpdate => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.config.auto_update = !st.config.auto_update;
                    st.config.save();
                }
            });
            need_settings = true;
        }
        UiAction::InstallUpdate => {
            std::thread::spawn(|| {
                let body = match crate::perform_self_update(true) {
                    Ok(msg) => msg,
                    Err(err) => format!("Update failed: {err}"),
                };
                let script = format!(
                    "display notification \"{}\" with title \"OpenStatMenus\" subtitle \"Auto-Update\"",
                    body.replace('"', "'")
                );
                let _ = std::process::Command::new("/usr/bin/osascript").args(["-e", &script]).spawn();
            });
        }
        UiAction::TogglePeerSharing => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.config.peer_mesh.enabled = !st.config.peer_mesh.enabled;
                    st.config.save();
                    if st.config.peer_mesh.enabled {
                        let name_opt = if st.config.peer_mesh.device_name.trim().is_empty() {
                            None
                        } else {
                            Some(st.config.peer_mesh.device_name.as_str())
                        };
                        match ostat_core::peer_mesh::PeerServer::start(
                            AppConfig::config_dir(),
                            name_opt,
                            st.config.peer_mesh.port,
                            st.config.peer_mesh.advertise_bonjour,
                        ) {
                            Ok(srv) => {
                                if let Some(snap) = &st.last_snapshot {
                                    srv.update_telemetry(snap, &st.collector.history);
                                }
                                st.peer_server = Some(srv);
                            }
                            Err(_) => {
                                st.config.peer_mesh.enabled = false;
                                st.config.save();
                                st.peer_server = None;
                            }
                        }
                    } else {
                        st.peer_server = None;
                    }
                }
            });
            need_settings = true;
        }
        UiAction::StartPeerPairing => {
            let ticket_opt = STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                if st.peer_server.is_none() {
                    st.config.peer_mesh.enabled = true;
                    st.config.save();
                    let name_opt = if st.config.peer_mesh.device_name.trim().is_empty() {
                        None
                    } else {
                        Some(st.config.peer_mesh.device_name.as_str())
                    };
                    if let Ok(srv) = ostat_core::peer_mesh::PeerServer::start(
                        AppConfig::config_dir(),
                        name_opt,
                        st.config.peer_mesh.port,
                        st.config.peer_mesh.advertise_bonjour,
                    ) {
                        if let Some(snap) = &st.last_snapshot {
                            srv.update_telemetry(snap, &st.collector.history);
                        }
                        st.peer_server = Some(srv);
                    }
                }
                st.settings.ui.active_tab = 0;
                st.peer_server.as_ref().and_then(|srv| srv.start_pairing().ok())
            });
            if let Some(ticket) = ticket_opt {
                let body = format!(
                    "PIN: {} (valid {}s) · {}:{}",
                    ticket.pin, ticket.expires_in_secs, ticket.host_hint, ticket.port
                );
                let script = format!(
                    "display notification \"{}\" with title \"OpenStatMenus Peer Pairing\" subtitle \"Enter PIN on your iPhone, iPad, TV or Mac\"",
                    body.replace('"', "'")
                );
                let _ = std::process::Command::new("/usr/bin/osascript").args(["-e", &script]).spawn();
                open_settings_window();
            }
            need_settings = true;
        }
        UiAction::RevokeAllPeers => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(srv) = &st.peer_server {
                        for p in srv.paired_peers() {
                            srv.revoke_peer(&p.id);
                        }
                    } else {
                        let mut ts = ostat_core::peer_mesh::PeerTrustStore::load(&AppConfig::config_dir());
                        ts.peers.clear();
                        let _ = ts.save(&AppConfig::config_dir());
                    }
                }
            });
            need_settings = true;
        }
        UiAction::ScanMeshPeers => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let paired = ostat_core::peer_mesh::PeerTrustStore::load(&AppConfig::config_dir()).peers;
                    if let Some(id) = detached_id {
                        if let Some(d) = st.detached.iter_mut().find(|d| d.id == id) {
                            d.ui.busy_mesh_scan = true;
                            d.ui.mesh_paired_peers = paired;
                        }
                    } else {
                        st.popover.ui.busy_mesh_scan = true;
                        st.popover.ui.mesh_paired_peers = paired;
                    }
                }
            });
            spawn_bg(detached_id, || {
                AsyncPayload::MeshScan(ostat_core::peer_mesh::discover_bonjour_peers_quick(1000))
            });
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
        UiAction::PromptPairMeshPeer(host, port) => {
            spawn_bg(detached_id, move || {
                let target_host = if host.trim().is_empty() {
                    let out = std::process::Command::new("/usr/bin/osascript")
                        .args([
                            "-e",
                            "text returned of (display dialog \"Enter remote host IP or Tailscale IP (e.g. 192.168.1.50):\" default answer \"\" with title \"OpenStatMenus Pair Device\")",
                        ])
                        .output();
                    match out {
                        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
                        _ => return AsyncPayload::MeshPaired(Err("Cancelled".to_string())),
                    }
                } else {
                    host
                };
                if target_host.is_empty() {
                    return AsyncPayload::MeshPaired(Err("Cancelled".to_string()));
                }
                let prompt = format!(
                    "text returned of (display dialog \"Enter the 6-digit Pairing PIN shown on {}:{}:\" default answer \"\" with title \"OpenStatMenus Pair Device\")",
                    target_host.replace('"', "'"),
                    port
                );
                let out = std::process::Command::new("/usr/bin/osascript")
                    .args(["-e", &prompt])
                    .output();
                let pin = match out {
                    Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
                    _ => return AsyncPayload::MeshPaired(Err("Cancelled".to_string())),
                };
                let res = ostat_core::peer_mesh::pair_with_host(
                    &AppConfig::config_dir(),
                    &target_host,
                    port,
                    &pin,
                );
                AsyncPayload::MeshPaired(res)
            });
        }
        UiAction::ConnectMeshPeer(peer_id) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let sess = ostat_core::peer_mesh::RemotePeerSession::connect(
                        AppConfig::config_dir(),
                        peer_id.clone(),
                        None,
                        None,
                        1000,
                    );
                    let rstate = sess.latest_state();
                    st.remote_peer_session = Some((peer_id.clone(), sess));
                    st.popover.ui.mesh_active_peer_id = Some(peer_id.clone());
                    st.popover.ui.mesh_remote_state = Some(rstate.clone());
                    for d in &mut st.detached {
                        d.ui.mesh_active_peer_id = Some(peer_id.clone());
                        d.ui.mesh_remote_state = Some(rstate.clone());
                    }
                }
            });
            need_popover = true;
            need_all_detached = true;
        }
        UiAction::DisconnectMeshPeer => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.remote_peer_session = None;
                    st.popover.ui.mesh_active_peer_id = None;
                    st.popover.ui.mesh_remote_state = None;
                    for d in &mut st.detached {
                        d.ui.mesh_active_peer_id = None;
                        d.ui.mesh_remote_state = None;
                    }
                }
            });
            need_popover = true;
            need_all_detached = true;
        }
        UiAction::RevokeMeshPeer(peer_id) => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if st.remote_peer_session.as_ref().map(|(id, _)| id.as_str()) == Some(peer_id.as_str()) {
                        st.remote_peer_session = None;
                    }
                    let mut ts = ostat_core::peer_mesh::PeerTrustStore::load(&AppConfig::config_dir());
                    ts.revoke(&peer_id);
                    let _ = ts.save(&AppConfig::config_dir());
                    let paired = ts.peers;
                    let active_id = st.remote_peer_session.as_ref().map(|(id, _)| id.clone());
                    st.popover.ui.mesh_paired_peers = paired.clone();
                    st.popover.ui.mesh_active_peer_id = active_id.clone();
                    for d in &mut st.detached {
                        d.ui.mesh_paired_peers = paired.clone();
                        d.ui.mesh_active_peer_id = active_id.clone();
                    }
                }
            });
            if let Some(id) = detached_id {
                need_detached = Some(id);
            } else {
                need_popover = true;
            }
        }
    }

    if need_full_update {
        update_all();
    } else {
        if need_popover {
            redraw_popover_only();
        }
        if need_all_detached {
            redraw_all_detached();
        } else if let Some(id) = need_detached {
            redraw_detached(id);
        }
        if need_flyout {
            redraw_flyout_only();
        }
    }
    if need_settings {
        redraw_settings();
    }
}

fn desired_slot_kinds(cfg: &AppConfig) -> Vec<PanelKind> {
    if cfg.combined_mode {
        return vec![PanelKind::Combined];
    }
    // Created right-to-left in macOS menu bar to match user's screenshot order:
    // Left→Right: Sensors | Network | Disks | CPU&GPU | Memory | Battery | Weather | Astronomy | Clock
    let mut kinds = Vec::new();
    if cfg.show_clock {
        kinds.push(PanelKind::Time);
    }
    if cfg.show_astronomy {
        kinds.push(PanelKind::Astronomy);
    }
    if cfg.show_weather {
        kinds.push(PanelKind::Weather);
    }
    if cfg.show_battery {
        kinds.push(PanelKind::Battery);
    }
    if cfg.show_memory {
        kinds.push(PanelKind::Memory);
    }
    if cfg.show_cpu {
        kinds.push(PanelKind::Cpu);
    }
    if cfg.show_disks {
        kinds.push(PanelKind::Disks);
    }
    if cfg.show_network {
        kinds.push(PanelKind::Network);
    }
    if cfg.show_sensors || kinds.is_empty() {
        kinds.push(PanelKind::Sensors);
    }
    if cfg.show_search {
        kinds.push(PanelKind::Search);
    }
    kinds.push(PanelKind::Devices);
    kinds
}

fn sync_slots(st: &mut AppState) -> bool {
    let mut cfg_changed = false;
    // Detect if the user ⌘+dragged any status item off the menu bar (macOS sets item.visible = NO)
    if st.slots.len() > 1 {
        let mut removed_by_user = Vec::new();
        for s in &st.slots {
            let vis: Bool = unsafe { msg_send![&*s.item, isVisible] };
            if !vis.as_bool() {
                removed_by_user.push(s.kind);
            }
        }
        if !removed_by_user.is_empty() {
            for k in removed_by_user {
                set_module_enabled(&mut st.config, k, false);
                cfg_changed = true;
            }
            st.config.save();
        }
    }

    let desired = desired_slot_kinds(&st.config);
    // Incremental update: preserve existing NSStatusItems so macOS keeps their ⌘+drag positions intact!
    unsafe {
        let bar: *mut AnyObject = msg_send![class!(NSStatusBar), systemStatusBar];
        let mut i = 0;
        while i < st.slots.len() {
            if !desired.contains(&st.slots[i].kind) {
                let s = st.slots.remove(i);
                let _: () = msg_send![bar, removeStatusItem: &*s.item];
            } else {
                i += 1;
            }
        }
    }
    for k in desired {
        if !st.slots.iter().any(|s| s.kind == k) {
            st.slots.push(create_status_slot(k, &st.controller));
        }
    }
    cfg_changed
}

fn update_all() {
    let popover_open = STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(st) = guard.as_mut() else {
            return (false, false, false, false);
        };
        if st.config.monitoring_paused && st.tick_count > 0 {
            return (false, false, false, false);
        }

        let snap = st.collector.sample();
        st.tick_count += 1;

        if st.config.record_history {
            if let Some(tx) = &st.history_tx {
                let do_prune = st.tick_count % 300 == 0;
                let _ = tx.try_send((snap.clone(), st.config.update_interval_secs as i64, do_prune));
            }
        }

        if let Some(srv) = &st.peer_server {
            srv.update_telemetry(&snap, &st.collector.history);
        }
        let paired_cached = ostat_core::peer_mesh::PeerTrustStore::load(&AppConfig::config_dir()).peers;
        st.popover.ui.mesh_paired_peers = paired_cached.clone();
        for d in &mut st.detached {
            d.ui.mesh_paired_peers = paired_cached.clone();
        }
        if let Some((active_id, sess)) = &st.remote_peer_session {
            let rstate = sess.latest_state();
            st.popover.ui.mesh_active_peer_id = Some(active_id.clone());
            st.popover.ui.mesh_remote_state = Some(rstate.clone());
            for d in &mut st.detached {
                d.ui.mesh_active_peer_id = Some(active_id.clone());
                d.ui.mesh_remote_state = Some(rstate.clone());
            }
        }

        // Evaluate threshold alerts
        let _ = st.alerts.evaluate(
            &snap,
            &st.config.alert_rules,
            st.config.notifications_enabled,
        );

        let cfg_changed = sync_slots(st);
        let pal = st.config.theme.palette();
        let text_col = menubar_text_color();

        for slot in &st.slots {
            let img = match slot.kind {
                PanelKind::Cpu => {
                    render_cpu_widget(&snap, &st.collector.history, &st.config, &pal, text_col)
                }
                PanelKind::Memory => {
                    render_mem_widget(&snap, &st.collector.history, &st.config, &pal, text_col)
                }
                PanelKind::Disks => {
                    render_disk_widget(&snap, &st.collector.history, &st.config, &pal, text_col)
                }
                PanelKind::Network => {
                    render_net_widget(&snap, &st.collector.history, &st.config, &pal, text_col)
                }
                PanelKind::Sensors => {
                    render_sensor_widget(&snap, &st.collector.history, &st.config, &pal, text_col)
                }
                PanelKind::Battery => {
                    render_battery_widget(&snap, &st.collector.history, &st.config, &pal, text_col)
                }
                PanelKind::Weather => {
                    render_weather_widget(&snap, &st.collector.history, &st.config, &pal, text_col)
                }
                PanelKind::Astronomy => {
                    render_astronomy_widget(&snap, &st.collector.history, &st.config, &pal, text_col)
                }
                PanelKind::Time => {
                    render_clock_widget(&snap, &st.collector.history, &st.config, &pal, text_col)
                }
                PanelKind::Combined => {
                    render_combined_widget(&snap, &st.collector.history, &st.config, &pal, text_col)
                }
                PanelKind::Devices => {
                    let active_info = st.remote_peer_session.as_ref().map(|(id, sess)| {
                        let rs = sess.latest_state();
                        let name = rs
                            .host
                            .as_ref()
                            .map(|h| h.name.clone())
                            .or_else(|| {
                                st.popover
                                    .ui
                                    .mesh_paired_peers
                                    .iter()
                                    .find(|p| &p.id == id)
                                    .map(|p| p.name.clone())
                            })
                            .unwrap_or_else(|| "Remote".to_string());
                        (name, rs.connected)
                    });
                    render_peers_widget(
                        active_info.as_ref().map(|(n, _)| n.as_str()),
                        active_info.as_ref().map(|(_, c)| *c).unwrap_or(false),
                        &pal,
                        text_col,
                    )
                }
                PanelKind::Search => render_search_widget(&pal, text_col),
            };
            if let Some(i) = img {
                set_slot_image(slot, &i);
            }
        }

        let settings_visible: Bool = unsafe { msg_send![&*st.settings.window, isVisible] };
        st.settings.visible = settings_visible.as_bool();
        st.last_snapshot = Some(snap);
        (
            st.popover.open_kind.is_some(),
            !st.detached.is_empty(),
            st.flyout.active_kind.is_some(),
            st.settings.visible || cfg_changed,
        )
    });

    if popover_open.0 {
        redraw_popover_only();
    }
    if popover_open.1 {
        redraw_all_detached();
    }
    if popover_open.2 {
        redraw_flyout_only();
    }
    if popover_open.3 {
        redraw_settings();
    }
}

fn schedule_timer(ctrl: &OStatController, interval_secs: u64) -> Retained<AnyObject> {
    unsafe {
        let target_ptr: *const AnyObject = (ctrl as *const OStatController).cast();
        let timer_raw: *mut AnyObject = msg_send![
            class!(NSTimer),
            timerWithTimeInterval: interval_secs as f64,
            target: target_ptr,
            selector: sel!(onTick:),
            userInfo: ptr::null::<AnyObject>(),
            repeats: Bool::YES
        ];
        let timer = Retained::retain(timer_raw).expect("NSTimer");
        let runloop: *mut AnyObject = msg_send![class!(NSRunLoop), currentRunLoop];
        let mode = ns_string("kCFRunLoopCommonModes");
        let _: () = msg_send![runloop, addTimer: &*timer, forMode: &*mode];
        timer
    }
}

fn schedule_progress_timer(ctrl: &OStatController) -> Retained<AnyObject> {
    unsafe {
        let target_ptr: *const AnyObject = (ctrl as *const OStatController).cast();
        let timer_raw: *mut AnyObject = msg_send![
            class!(NSTimer),
            timerWithTimeInterval: 0.15f64,
            target: target_ptr,
            selector: sel!(onProgressTick:),
            userInfo: ptr::null::<AnyObject>(),
            repeats: Bool::YES
        ];
        let timer = Retained::retain(timer_raw).expect("NSTimer");
        let runloop: *mut AnyObject = msg_send![class!(NSRunLoop), currentRunLoop];
        let mode = ns_string("kCFRunLoopCommonModes");
        let _: () = msg_send![runloop, addTimer: &*timer, forMode: &*mode];
        timer
    }
}

pub fn run_menubar_app() {
    std::panic::set_hook(Box::new(|info| {
        let bt = std::backtrace::Backtrace::force_capture();
        let home = std::env::var_os("HOME").unwrap_or_default();
        let log_path = std::path::PathBuf::from(home).join(".config/ostatmenus/crash.log");
        let msg = format!(
            "[{}] PANIC: {}\n{}\n\n",
            chrono::Utc::now().to_rfc3339(),
            info,
            bt
        );
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_path)
            .and_then(|mut f| std::io::Write::write_all(&mut f, msg.as_bytes()));
    }));
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        // NSApplicationActivationPolicyAccessory = 1 (Menu bar app without Dock icon)
        let _: Bool = msg_send![app, setActivationPolicy: 1isize];

        let cls: &AnyClass = OStatController::class();
        let alloc: *mut OStatController = msg_send![cls, alloc];
        let ctrl_raw: *mut OStatController = msg_send![alloc, init];
        let controller = Retained::from_raw(ctrl_raw).expect("OStatController");

        let config = AppConfig::load();
        // Ensure login item matches config automatically on every launch (defaults to ON)
        config.sync_launch_agent();
        if config.auto_update {
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(15));
                loop {
                    let info = crate::check_latest_github_release();
                    if info.update_available {
                        let script = format!(
                            "display notification \"Version v{} is ready (you have v{}). Open Settings → Update or run ostatmenus self-update.\" with title \"OpenStatMenus\" subtitle \"Update Available\"",
                            info.latest_version, info.current_version
                        );
                        let _ = std::process::Command::new("/usr/bin/osascript").args(["-e", &script]).spawn();
                    }
                    std::thread::sleep(std::time::Duration::from_secs(6 * 3600));
                }
            });
        }
        let interval = config.update_interval_secs.max(1);
        let history = if config.record_history {
            HistoryStore::open(&AppConfig::history_db_path()).ok()
        } else {
            None
        };
        // Dedicated background SQLite writer thread so 72MB+ DB writes/prunes NEVER block the main UI thread!
        let history_tx = if config.record_history {
            let (tx, rx) = std::sync::mpsc::sync_channel::<(TelemetrySnapshot, i64, bool)>(8);
            std::thread::spawn(move || {
                let Ok(mut store) = HistoryStore::open(&AppConfig::history_db_path()) else {
                    return;
                };
                while let Ok((snap, interval_s, do_prune)) = rx.recv() {
                    let _ = store.record_snapshot(&snap, interval_s);
                    if do_prune {
                        let cutoff = snap.timestamp.timestamp() - 30 * 86_400;
                        let _ = store.prune_older_than(cutoff);
                    }
                }
            });
            Some(tx)
        } else {
            None
        };
        let collector = TelemetryCollector::with_options(
            60,
            config.custom_weather_city.clone(),
            config.ping_host.clone(),
        );
        let popover = create_popover_host(&controller, config.theme);
        let flyout = create_flyout_host(config.theme);
        let settings = create_settings_host(config.theme);
        let timer = schedule_timer(&controller, interval);
        let progress_timer = schedule_progress_timer(&controller);

        let async_inbox = Arc::new(Mutex::new(Vec::new()));
        let async_dirty = Arc::new(AtomicBool::new(false));
        let async_in_flight = Arc::new(AtomicUsize::new(0));

        // P1 Preload: warm Devices, Network Info, Traffic Flows, and Storage Breakdown in background right after start!
        {
            let inbox = Arc::clone(&async_inbox);
            let dirty = Arc::clone(&async_dirty);
            std::thread::spawn(move || {
                // Immediately trigger background SWR caches for Disks & Network panels
                let _ = ostat_core::storage_map::sample_storage_breakdown_nonblocking();
                let _ = ostat_core::inspector::sample_traffic_host_flows();
                std::thread::sleep(std::time::Duration::from_millis(800));
                let dev_snap = ostat_core::devices::sample_devices();
                let net_info = ostat_core::net_analyzer::collect_network_info();
                if let Ok(mut q) = inbox.lock() {
                    q.push(AsyncEnvelope {
                        detached_id: None,
                        payload: AsyncPayload::Devices(dev_snap),
                    });
                    q.push(AsyncEnvelope {
                        detached_id: None,
                        payload: AsyncPayload::NetInfo(net_info),
                    });
                }
                dirty.store(true, Ordering::Release);
            });
        }

        let peer_server = if config.peer_mesh.enabled {
            let name_opt = if config.peer_mesh.device_name.trim().is_empty() {
                None
            } else {
                Some(config.peer_mesh.device_name.as_str())
            };
            ostat_core::peer_mesh::PeerServer::start(
                AppConfig::config_dir(),
                name_opt,
                config.peer_mesh.port,
                config.peer_mesh.advertise_bonjour,
            )
            .ok()
        } else {
            None
        };

        STATE.with(|cell| {
            *cell.borrow_mut() = Some(AppState {
                config,
                collector,
                history,
                history_tx,
                alerts: AlertEngine::new(),
                controller,
                timer: Some(timer),
                _progress_timer: Some(progress_timer),
                async_inbox,
                async_dirty,
                async_in_flight,
                slots: Vec::new(),
                popover,
                detached: Vec::new(),
                next_detached_id: 1,
                flyout,
                settings,
                peer_server,
                remote_peer_session: None,
                last_snapshot: None,
                tick_count: 0,
            });
        });

        update_all();
        let _: () = msg_send![app, run];
    }
}
