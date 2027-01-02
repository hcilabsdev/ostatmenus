import Combine
import Foundation
#if canImport(CoreTelephony) && !os(tvOS) && !os(watchOS)
import CoreTelephony
#endif
#if canImport(CFNetwork)
import CFNetwork
#endif
#if canImport(Metal)
import Metal
#endif
import OStatMobile
import SwiftUI
#if canImport(WatchKit)
import WatchKit
#elseif canImport(UIKit)
import UIKit
#endif

@MainActor
final class OStatEngine: ObservableObject {
    @Published var snapshot: TelemetrySnapshot?
    @Published var cpuHistory: [(Double, Double)] = []
    @Published var memHistory: [Double] = []
    @Published var netHistory: [(Double, Double)] = []
    @Published var weather = LiveWeatherData()

    @Published var theme: OStatTheme = .liquidGlassDark
    @Published var fahrenheit: Bool = false
    @Published var selectedRange: HistoryWindow = .live
    @Published var rangeCpuSeries: [(Double, Double)] = []
    @Published var rangeMemSeries: [Double] = []
    @Published var rangeNetSeries: [(Double, Double)] = []

    // Native Apple hardware enrichments
    @Published var metalGpuName: String = "Apple GPU"
    @Published var thermalLabel: String = "Nominal"
    @Published var thermalFraction: Double = 0.25
    @Published var nativeBatteryPct: Double = 100.0
    @Published var nativeBatteryState: String = "Full / AC"
    @Published var nativeBatteryCharging: Bool = false
    @Published var lowPowerMode: Bool = false
    @Published var deviceName: String = "Apple Device"
    @Published var publicIp: String? = nil
    @Published var vpnActive: Bool = false
    @Published var vpnInterface: String? = nil
    @Published var vpnProtocol: String? = nil
    @Published var vpnIpv4: String? = nil
    @Published var editionName: String = "Power"
    @Published var isPowerEdition: Bool = true
    @Published var languageCode: String = UserDefaults.standard.string(forKey: "ostat.language") ?? "auto"
    @Published var i18nStrings: [String: String] = [:]
    @Published var i18nLanguages: [(code: String, name: String)] = [
        ("auto", "Auto (System)"), ("en", "English"), ("es", "Español"), ("pt", "Português"),
        ("fr", "Français"), ("de", "Deutsch"), ("ja", "日本語"), ("zh-CN", "简体中文"),
        ("ko", "한국어"), ("it", "Italiano"), ("nl", "Nederlands"), ("pl", "Polski"), ("ru", "Русский"),
    ]

    // Strictly on-demand Open Ports & Locked Files inspector (never runs in background timer!)
    @Published var inspector: InspectorSnapshot? = nil
    @Published var isInspecting: Bool = false

    // Lightweight cached Gross Storage Breakdown & strictly on-demand Storage Treemap
    @Published var storageBreakdown: StorageBreakdown? = nil
    @Published var spaceMap: SpaceMapSnapshot? = nil
    @Published var isScanningSpace: Bool = false
    @Published var spaceNavStack: [String] = []
    private var scopedSecurityURL: URL? = nil

    // Strictly on-demand Netflix "First 5 Minutes" Triage Playbook (0% idle overhead)
    @Published var triageReport: FirstFiveMinutesReport? = nil
    @Published var isRunningTriage: Bool = false
    @Published var isSpatialBarOpen: Bool = false

    // Strictly on-demand Disk Speed Test (0% idle overhead)
    @Published var diskBenchResult: DiskBenchResult? = nil
    @Published var diskBenchProgress: DiskBenchProgress? = nil
    @Published var isRunningDiskBench: Bool = false

    // Strictly on-demand System Performance Benchmark (CPU Single/Multi, Memory, Metal GPU Compute)
    @Published var sysBenchResult: SysBenchResult? = nil
    @Published var sysBenchProgress: SysBenchProgress? = nil
    @Published var sysBenchHistory: [SysBenchHistoryEntry] = []
    @Published var isRunningSysBench: Bool = false

    // Strictly on-demand iPerf3 Client & Optional Local Peer Server
    @Published var iperf3Result: Iperf3Result? = nil
    @Published var iperf3Progress: Iperf3Progress? = nil
    @Published var iperf3Server: Iperf3ServerStatus? = nil
    @Published var isRunningIperf3: Bool = false

    // Strictly on-demand Network Analyzer suite (0% background overhead)
    @Published var netInfo: NetworkAnalyzerInfo? = nil
    @Published var isLoadingNetInfo: Bool = false
    @Published var isFetchingExtIp: Bool = false
    @Published var publicIpGeo: IpGeoInfo? = nil
    @Published var isFetchingGeo: Bool = false
    @Published var macLookup: MacLookupResult? = nil
    @Published var ipCalc: IpCalcResult? = nil
    @Published var lanScan: LanScanResult? = nil
    @Published var bonjourScan: BonjourScanResult? = nil
    @Published var upnpScan: UpnpScanResult? = nil
    @Published var isScanningLan: Bool = false
    @Published var lanProgressDone: Int = 0
    @Published var lanProgressTotal: Int = 254
    @Published var lanProgressFound: Int = 0
    @Published var lanProgressIp: String = ""
    @Published var lanProgressStage: String = ""
    @Published var pingTool: PingToolResult? = nil
    @Published var dnsLookup: DnsLookupResult? = nil
    @Published var portScan: PortScanResult? = nil
    @Published var whoisResult: WhoisResult? = nil
    @Published var tracerouteResult: TracerouteResult? = nil
    @Published var isRunningNetTool: Bool = false
    @Published var isRunningPing: Bool = false
    @Published var isScanningPorts: Bool = false
    @Published var portScanDone: Int = 0
    @Published var portScanTotal: Int = 44
    @Published var portScanCurrent: Int = 0
    @Published var portScanLiveOpen: [ScannedPort] = []
    @Published var speedTest: SpeedTestResult? = nil
    @Published var speedTestProgress: SpeedTestProgress? = nil
    @Published var isRunningSpeedTest: Bool = false
    @Published var netToolHistory: [String] = ["1.1.1.1", "8.8.8.8", "cloudflare.com", "apple.com"]
    @Published var starredNetTargets: Set<String> = ["1.1.1.1"]

    // Peer Discovery & Encrypted Read-Only Telemetry Mesh
    @Published var pairedPeers: [PairedPeerInfo] = []
    @Published var discoveredPeers: [DiscoveredBonjourPeer] = []
    @Published var activePeer: PairedPeerInfo? = nil
    @Published var peerConnected: Bool = false
    @Published var peerLatencyMs: UInt64 = 0
    @Published var peerError: String? = nil
    @Published var isPairingPeer: Bool = false
    @Published var isBrowsingPeers: Bool = false
    @Published var isSharingLocalPeer: Bool = false
    @Published var localPeerPin: String? = nil
    @Published var localPeerPinTtl: UInt64 = 0
    @Published var localPeerHostHint: String = ""
    @Published var localPeerPort: UInt16 = 47821
    @Published var localPeerConnectedClients: Int = 0
    private var localDeviceName: String = "Apple Device"
    #if !os(watchOS)
    private var peerBrowser: PeerBonjourBrowser? = nil
    private var localBonjourService: NetService? = nil
    #endif

    private var timer: Timer?

    init() {
        setupNativeDeviceInfo()
        initRustEngine()
        sampleNow()
        fetchWeatherAndIp()
        timer = Timer.scheduledTimer(withTimeInterval: 2.0, repeats: true) { [weak self] _ in
            Task { @MainActor in
                self?.sampleNow()
            }
        }
    }

    deinit {
        timer?.invalidate()
    }

    private func setupNativeDeviceInfo() {
        #if canImport(Metal)
        if let dev = MTLCreateSystemDefaultDevice() {
            metalGpuName = dev.name
        }
        #else
        metalGpuName = "Apple S-Series GPU"
        #endif
        #if os(watchOS)
        WKInterfaceDevice.current().isBatteryMonitoringEnabled = true
        deviceName = WKInterfaceDevice.current().name
        localDeviceName = deviceName
        #elseif canImport(UIKit)
        #if !os(visionOS) && !os(tvOS)
        UIDevice.current.isBatteryMonitoringEnabled = true
        #endif
        deviceName = UIDevice.current.name
        localDeviceName = deviceName
        #endif
    }

    private func initRustEngine() {
        let fm = FileManager.default
        let support = fm.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? fm.temporaryDirectory
        let dir = support.appendingPathComponent("OStatMenus", isDirectory: true)
        try? fm.createDirectory(at: dir, withIntermediateDirectories: true)
        let dbPath = dir.appendingPathComponent("history.sqlite").path
        dbPath.withCString { cstr in
            _ = ostat_mobile_init(cstr)
        }
        dir.path.withCString { cstr in
            _ = ostat_mobile_peer_init(cstr)
        }
        refreshPairedPeers()
        if let ePtr = ostat_mobile_edition_json() {
            defer { ostat_mobile_free_string(ePtr) }
            if let data = String(cString: ePtr).data(using: .utf8),
               let info = try? JSONDecoder().decode(EditionInfo.self, from: data) {
                editionName = info.edition
                isPowerEdition = info.is_power
            }
        }
        reloadI18n(languageCode)
    }

    func setLanguage(_ code: String) {
        languageCode = code
        UserDefaults.standard.set(code, forKey: "ostat.language")
        reloadI18n(code)
    }

    func tr(_ key: String, _ fallback: String) -> String {
        i18nStrings[key] ?? fallback
    }

    private func reloadI18n(_ code: String) {
        let effective = (code == "auto" || code.isEmpty) ? (Locale.preferredLanguages.first ?? "en") : code
        effective.withCString { cstr in
            guard let ptr = ostat_mobile_i18n_json(cstr) else { return }
            defer { ostat_mobile_free_string(ptr) }
            guard let data = String(cString: ptr).data(using: .utf8),
                  let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                  let strings = obj["strings"] as? [String: String] else { return }
            self.i18nStrings = strings
        }
    }

    func sampleNow() {
        if isSharingLocalPeer {
            updateAppleSystemState()
            ostat_mobile_set_native_battery(nativeBatteryPct, nativeBatteryCharging, nativeBatteryState != "Full / AC" || nativeBatteryPct < 100.0)
            refreshLocalPeerServerStatus()
        }
        if activePeer != nil {
            if isSharingLocalPeer {
                // Keep feeding local telemetry to PeerServer even while viewing a remote node
                if let tmp = ostat_mobile_sample_json() {
                    ostat_mobile_free_string(tmp)
                }
            }
            pollActivePeerSnapshot()
            return
        }
        updateAppleSystemState()
        guard let rawPtr = ostat_mobile_sample_json() else { return }
        defer { ostat_mobile_free_string(rawPtr) }
        let jsonStr = String(cString: rawPtr)
        guard let data = jsonStr.data(using: .utf8),
              let decoded = try? JSONDecoder().decode(OStatPayload.self, from: data) else {
            return
        }
        self.snapshot = decoded.snapshot
        self.updateAppleVpnState(rustVpn: decoded.snapshot.network.vpn, interfaces: decoded.snapshot.network.interfaces)
        self.cpuHistory = decoded.history.cpu.compactMap { pair in
            pair.count >= 2 ? (pair[0], pair[1]) : nil
        }
        self.memHistory = decoded.history.memory_pressure
        self.netHistory = decoded.history.network.compactMap { pair in
            pair.count >= 2 ? (pair[0], pair[1]) : nil
        }
        if selectedRange != .live {
            refreshHistoryRange(selectedRange)
        }
    }

    func selectRange(_ r: HistoryWindow) {
        selectedRange = r
        refreshHistoryRange(r)
    }

    // MARK: - Peer Mesh (Bonjour + Manual/Tailscale IP + Encrypted 1 Hz Streaming)

    func refreshPairedPeers() {
        guard let ptr = ostat_mobile_peer_list_json() else { return }
        defer { ostat_mobile_free_string(ptr) }
        guard let data = String(cString: ptr).data(using: .utf8),
              let list = try? JSONDecoder().decode([PairedPeerInfo].self, from: data) else {
            return
        }
        pairedPeers = list
    }

    func startBonjourPeerDiscovery() {
        #if !os(watchOS)
        isBrowsingPeers = true
        discoveredPeers = []
        let browser = PeerBonjourBrowser { [weak self] peers in
            Task { @MainActor in
                self?.discoveredPeers = peers
            }
        }
        peerBrowser = browser
        browser.start()
        #endif
    }

    func stopBonjourPeerDiscovery() {
        #if !os(watchOS)
        peerBrowser?.stop()
        peerBrowser = nil
        isBrowsingPeers = false
        #endif
    }

    func pairPeer(host: String, port: UInt16, pin: String, completion: @escaping (PairedPeerInfo?, String?) -> Void) {
        let cleanHost = host.trimmingCharacters(in: .whitespacesAndNewlines)
        let cleanPin = pin.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !cleanHost.isEmpty else {
            completion(nil, "Enter a host or IP address")
            return
        }
        isPairingPeer = true
        peerError = nil
        Task.detached(priority: .userInitiated) {
            let outcome: (PairedPeerInfo?, String?) = cleanHost.withCString { hPtr in
                cleanPin.withCString { pPtr in
                    guard let raw = ostat_mobile_peer_pair_json(hPtr, port, pPtr) else {
                        return (nil, "Pairing failed")
                    }
                    defer { ostat_mobile_free_string(raw) }
                    guard let data = String(cString: raw).data(using: .utf8),
                          let resp = try? JSONDecoder().decode(PeerPairResponse.self, from: data) else {
                        return (nil, "Invalid pairing response")
                    }
                    if resp.ok, let peer = resp.peer {
                        return (peer, nil)
                    }
                    return (nil, resp.error ?? "Pairing rejected")
                }
            }
            await MainActor.run {
                self.isPairingPeer = false
                if let peer = outcome.0 {
                    self.refreshPairedPeers()
                    self.selectPeer(peer)
                    completion(peer, nil)
                } else {
                    let msg = outcome.1 ?? "Pairing rejected"
                    self.peerError = msg
                    completion(nil, msg)
                }
            }
        }
    }

    func selectPeer(_ peer: PairedPeerInfo?, hostOverride: String? = nil, portOverride: UInt16 = 0) {
        ostat_mobile_peer_disconnect()
        peerConnected = false
        peerLatencyMs = 0
        peerError = nil
        activePeer = peer
        if let peer {
            deviceName = peer.name
            let host = hostOverride ?? discoveredPeers.first(where: { $0.id == peer.id })?.host ?? peer.last_host
            let port = portOverride > 0 ? portOverride : (discoveredPeers.first(where: { $0.id == peer.id })?.port ?? peer.last_port)
            peer.id.withCString { idPtr in
                host.withCString { hPtr in
                    _ = ostat_mobile_peer_connect(idPtr, hPtr, port)
                }
            }
            pollActivePeerSnapshot()
        } else {
            deviceName = localDeviceName
            sampleNow()
        }
    }

    func revokePeer(_ peer: PairedPeerInfo) {
        if activePeer?.id == peer.id {
            selectPeer(nil)
        }
        peer.id.withCString { idPtr in
            _ = ostat_mobile_peer_revoke(idPtr)
        }
        refreshPairedPeers()
    }

    func pausePeerStreamForBackground() {
        if activePeer != nil {
            ostat_mobile_peer_disconnect()
            peerConnected = false
        }
        #if !os(watchOS)
        if isSharingLocalPeer {
            localBonjourService?.stop()
            localBonjourService = nil
        }
        #endif
    }

    func resumePeerStreamIfNeeded() {
        if let peer = activePeer {
            selectPeer(peer)
        }
        if isSharingLocalPeer {
            setLocalPeerSharing(true)
        }
    }

    func setLocalPeerSharing(_ enabled: Bool) {
        if enabled {
            localDeviceName.withCString { namePtr in
                guard let raw = ostat_mobile_peer_server_start_json(namePtr, 47821) else { return }
                defer { ostat_mobile_free_string(raw) }
                guard let data = String(cString: raw).data(using: .utf8),
                      let resp = try? JSONDecoder().decode(PeerServerStartResponse.self, from: data),
                      resp.ok, let boundPort = resp.port else {
                    self.isSharingLocalPeer = false
                    return
                }
                self.isSharingLocalPeer = true
                self.localPeerPort = boundPort
                self.localPeerHostHint = resp.host_hint ?? ""
                // Immediately seed a fresh local snapshot so first remote viewer gets instant data
                if let tmp = ostat_mobile_sample_json() {
                    ostat_mobile_free_string(tmp)
                }
                #if !os(watchOS)
                self.localBonjourService?.stop()
                let svc = NetService(
                    domain: "local.",
                    type: "_ostatmenus._tcp.",
                    name: resp.name ?? self.localDeviceName,
                    port: Int32(boundPort)
                )
                let txtDict: [String: Data] = [
                    "v": Data("1".utf8),
                    "id": Data((resp.device_id ?? "").utf8),
                    "name": Data((resp.name ?? self.localDeviceName).utf8),
                    "os": Data((resp.os ?? "ios").utf8),
                    "arch": Data((resp.arch ?? "aarch64").utf8),
                    "fp": Data((resp.fingerprint ?? "").utf8),
                ]
                svc.setTXTRecord(NetService.data(fromTXTRecord: txtDict))
                svc.publish()
                self.localBonjourService = svc
                #endif
                self.refreshLocalPeerServerStatus()
            }
        } else {
            ostat_mobile_peer_server_stop()
            #if !os(watchOS)
            localBonjourService?.stop()
            localBonjourService = nil
            #endif
            isSharingLocalPeer = false
            localPeerPin = nil
            localPeerPinTtl = 0
            localPeerConnectedClients = 0
        }
    }

    func startLocalPeerPairing() {
        if !isSharingLocalPeer {
            setLocalPeerSharing(true)
        }
        guard let raw = ostat_mobile_peer_server_start_pairing_json() else { return }
        defer { ostat_mobile_free_string(raw) }
        guard let data = String(cString: raw).data(using: .utf8),
              let resp = try? JSONDecoder().decode(PeerPairingStartResponse.self, from: data),
              resp.ok, let ticket = resp.ticket else {
            return
        }
        localPeerPin = ticket.pin
        localPeerPinTtl = ticket.expires_in_secs
        localPeerHostHint = ticket.host_hint
        localPeerPort = ticket.port
    }

    func refreshLocalPeerServerStatus() {
        guard let raw = ostat_mobile_peer_server_status_json() else { return }
        defer { ostat_mobile_free_string(raw) }
        guard let data = String(cString: raw).data(using: .utf8),
              let st = try? JSONDecoder().decode(PeerServerStatusPayload.self, from: data) else {
            return
        }
        isSharingLocalPeer = st.running
        localPeerPort = st.port
        if !st.host_hint.isEmpty { localPeerHostHint = st.host_hint }
        localPeerPin = st.active_pin
        localPeerPinTtl = st.pin_ttl_secs
        localPeerConnectedClients = st.connected_count
    }

    private func pollActivePeerSnapshot() {
        guard let ptr = ostat_mobile_peer_latest_json() else { return }
        defer { ostat_mobile_free_string(ptr) }
        guard let data = String(cString: ptr).data(using: .utf8),
              let state = try? JSONDecoder().decode(RemotePeerStatePayload.self, from: data) else {
            return
        }
        peerConnected = state.connected
        peerLatencyMs = state.latency_ms
        peerError = state.error
        if let host = state.host {
            deviceName = host.name
        }
        if let snap = state.snapshot {
            self.snapshot = snap
        }
        if let hist = state.history {
            self.cpuHistory = hist.cpu.compactMap { $0.count >= 2 ? ($0[0], $0[1]) : nil }
            self.memHistory = hist.memory_pressure
            self.netHistory = hist.network.compactMap { $0.count >= 2 ? ($0[0], $0[1]) : nil }
        }
    }

    /// Strictly on-demand scan of open sockets/ports and locked/open files (0% idle cost).
    func runOnDemandInspect() {
        guard !isInspecting else { return }
        isInspecting = true
        Task.detached(priority: .userInitiated) {
            let decoded: InspectorSnapshot? = {
                guard let rawPtr = ostat_mobile_inspect_json() else { return nil }
                defer { ostat_mobile_free_string(rawPtr) }
                let jsonStr = String(cString: rawPtr)
                guard let data = jsonStr.data(using: .utf8) else { return nil }
                return try? JSONDecoder().decode(InspectorSnapshot.self, from: data)
            }()
            await MainActor.run {
                self.inspector = decoded
                self.isInspecting = false
            }
        }
    }

    /// Loads the fast cached gross storage breakdown (System, Apps, Docs, Media, Caches, Free).
    func loadStorageBreakdownIfNeeded(force: Bool = false) {
        if storageBreakdown != nil && !force { return }
        Task.detached(priority: .utility) {
            let decoded: StorageBreakdown? = {
                guard let rawPtr = ostat_mobile_storage_breakdown_json() else { return nil }
                defer { ostat_mobile_free_string(rawPtr) }
                guard let data = String(cString: rawPtr).data(using: .utf8) else { return nil }
                return try? JSONDecoder().decode(StorageBreakdown.self, from: data)
            }()
            await MainActor.run {
                if let decoded {
                    self.storageBreakdown = decoded
                }
            }
        }
    }

    /// Strictly on-demand squarified treemap scan (0% idle cost).
    func runOnDemandSpaceMap(rootPath: String? = nil, pushNav: Bool = false) {
        guard !isScanningSpace else { return }
        if pushNav, let cur = spaceMap?.root_path {
            spaceNavStack.append(cur)
        } else if rootPath == nil {
            spaceNavStack.removeAll()
        }
        isScanningSpace = true
        let target = rootPath ?? ""
        Task.detached(priority: .userInitiated) {
            func scanPath(_ path: String) -> SpaceMapSnapshot? {
                let rawPtr: UnsafeMutablePointer<CChar>? = path.withCString { cstr in
                    ostat_mobile_space_map_json(cstr)
                }
                guard let rawPtr else { return nil }
                defer { ostat_mobile_free_string(rawPtr) }
                guard let data = String(cString: rawPtr).data(using: .utf8) else { return nil }
                return try? JSONDecoder().decode(SpaceMapSnapshot.self, from: data)
            }
            var decoded = scanPath(target)
            #if os(tvOS) || os(visionOS)
            // On physical tvOS/visionOS, the app's HOME sandbox container can be completely empty (0 files).
            // Fall back cleanly to the signed app bundle directory so Space Map always renders a real, navigable treemap!
            if target.isEmpty && (decoded == nil || (decoded?.total_files ?? 0) == 0) {
                if let bundleSnap = scanPath(Bundle.main.bundlePath), bundleSnap.total_files > 0 {
                    decoded = bundleSnap
                }
            }
            #endif
            await MainActor.run {
                if let decoded {
                    self.spaceMap = decoded
                    self.storageBreakdown = decoded.breakdown
                }
                self.isScanningSpace = false
            }
        }
    }

    func spaceMapGoUp() {
        guard let prev = spaceNavStack.popLast() else { return }
        runOnDemandSpaceMap(rootPath: prev, pushNav: false)
    }

    /// Scans a user-chosen folder granted via Files/Document Picker (100% App Store compliant).
    func scanUserSelectedFolder(url: URL) {
        scopedSecurityURL?.stopAccessingSecurityScopedResource()
        if url.startAccessingSecurityScopedResource() {
            scopedSecurityURL = url
        }
        spaceNavStack.removeAll()
        runOnDemandSpaceMap(rootPath: url.path, pushNav: false)
    }

    // MARK: - On-Demand Netflix "First 5 Minutes" Triage Playbook (0% idle overhead)

    func runFirstFiveMinutesTriage() {
        guard !isRunningTriage else { return }
        isRunningTriage = true
        Task.detached(priority: .userInitiated) {
            let decoded: FirstFiveMinutesReport? = {
                guard let rawPtr = ostat_mobile_triage_json() else { return nil }
                defer { ostat_mobile_free_string(rawPtr) }
                guard let data = String(cString: rawPtr).data(using: .utf8) else { return nil }
                return try? JSONDecoder().decode(FirstFiveMinutesReport.self, from: data)
            }()
            await MainActor.run {
                if let decoded {
                    self.triageReport = decoded
                }
                self.isRunningTriage = false
            }
        }
    }

    // MARK: - On-Demand Disk Speed Test (0% idle overhead)

    func runDiskSpeedTest(targetPath: String, mode: String, sizeMb: Int, blockKb: Int, directIo: Bool) {
        guard !isRunningDiskBench else { return }
        isRunningDiskBench = true
        diskBenchProgress = DiskBenchProgress(
            running: true,
            phase: "writing",
            pct: 2.0,
            current_write_mb_s: 0.0,
            current_read_mb_s: 0.0,
            target_path: targetPath.isEmpty ? "/" : targetPath,
            mode: mode
        )
        let pollTask = Task.detached(priority: .utility) { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(nanoseconds: 120_000_000)
                if let pPtr = ostat_mobile_disk_bench_progress_json() {
                    let s = String(cString: pPtr)
                    ostat_mobile_free_string(pPtr)
                    if let d = s.data(using: .utf8),
                       let p = try? JSONDecoder().decode(DiskBenchProgress.self, from: d) {
                        guard let engine = self else { break }
                        await MainActor.run {
                            engine.diskBenchProgress = p
                        }
                    }
                }
            }
        }
        Task.detached(priority: .userInitiated) {
            let decoded: DiskBenchResult? = {
                let rawPtr: UnsafeMutablePointer<CChar>? = targetPath.withCString { cPath in
                    mode.withCString { cMode in
                        ostat_mobile_disk_bench_json(cPath, cMode, Int32(sizeMb), Int32(blockKb), directIo)
                    }
                }
                guard let rawPtr else { return nil }
                defer { ostat_mobile_free_string(rawPtr) }
                guard let data = String(cString: rawPtr).data(using: .utf8) else { return nil }
                return try? JSONDecoder().decode(DiskBenchResult.self, from: data)
            }()
            pollTask.cancel()
            await MainActor.run {
                if let decoded {
                    self.diskBenchResult = decoded
                }
                self.isRunningDiskBench = false
            }
        }
    }

    func cancelDiskSpeedTest() {
        ostat_mobile_disk_bench_cancel()
    }

    // MARK: - On-Demand System Performance Benchmark (CPU Single/Multi, Memory, Native Metal GPU)

    func runSystemBenchmark() {
        guard !isRunningSysBench else { return }
        isRunningSysBench = true
        sysBenchProgress = SysBenchProgress(
            running: true,
            cancelled: false,
            phase: "single_cpu",
            subtest: "Warming up compute kernels…",
            pct: 2.0,
            elapsed_secs: 0.0,
            single_core_score: nil,
            multi_core_score: nil,
            memory_score: nil,
            gpu_score: nil,
            memory_bandwidth_gb_s: nil,
            gpu_gflops: nil
        )
        let pollTask = Task.detached(priority: .utility) { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(nanoseconds: 120_000_000)
                if let pPtr = ostat_mobile_sys_bench_progress_json() {
                    let s = String(cString: pPtr)
                    ostat_mobile_free_string(pPtr)
                    if let d = s.data(using: .utf8),
                       let p = try? JSONDecoder().decode(SysBenchProgress.self, from: d) {
                        guard let engine = self else { break }
                        await MainActor.run {
                            engine.sysBenchProgress = p
                        }
                    }
                }
            }
        }
        Task.detached(priority: .userInitiated) { [weak self] in
            let rustDecoded: SysBenchResult? = {
                guard let rawPtr = ostat_mobile_sys_bench_json() else { return nil }
                defer { ostat_mobile_free_string(rawPtr) }
                guard let data = String(cString: rawPtr).data(using: .utf8) else { return nil }
                return try? JSONDecoder().decode(SysBenchResult.self, from: data)
            }()
            pollTask.cancel()

            // Upgrade GPU Compute score with real native Metal GPU Compute Shader when available!
            var finalRes = rustDecoded
            if let base = rustDecoded, !base.cancelled {
                if let metalRes = Self.runNativeMetalGpuCompute() {
                    let newGpuScore = metalRes.score
                    let newComposite = Int(
                        exp(
                            (log(Double(max(1, base.single_core_score)))
                                + log(Double(max(1, base.multi_core_score)))
                                + log(Double(max(1, base.memory_score)))
                                + log(Double(max(1, newGpuScore)))) / 4.0
                        ).rounded()
                    )
                    let newGrade: String
                    if newComposite >= 6500 { newGrade = "S+" }
                    else if newComposite >= 4200 { newGrade = "S" }
                    else if newComposite >= 2800 { newGrade = "A+" }
                    else if newComposite >= 1800 { newGrade = "A" }
                    else if newComposite >= 1100 { newGrade = "B" }
                    else { newGrade = "C" }

                    var subs = base.subtests.filter { $0.category != "GPU Compute" }
                    subs.append(SysBenchSubtest(
                        category: "GPU Compute",
                        name: "Metal FP32 FMA Shader",
                        score: newGpuScore,
                        metric_value: (metalRes.gflops * 10.0).rounded() / 10.0,
                        metric_unit: "GFLOP/s",
                        elapsed_ms: metalRes.elapsedMs
                    ))
                    finalRes = SysBenchResult(
                        single_core_score: base.single_core_score,
                        multi_core_score: base.multi_core_score,
                        scaling_ratio: base.scaling_ratio,
                        memory_score: base.memory_score,
                        memory_bandwidth_gb_s: base.memory_bandwidth_gb_s,
                        memory_latency_ns: base.memory_latency_ns,
                        gpu_score: newGpuScore,
                        gpu_gflops: (metalRes.gflops * 10.0).rounded() / 10.0,
                        gpu_backend: "Metal Compute (\(metalRes.gpuName))",
                        composite_score: newComposite,
                        grade: newGrade,
                        logical_cores: base.logical_cores,
                        arch: base.arch,
                        os: base.os,
                        elapsed_ms: base.elapsed_ms + metalRes.elapsedMs,
                        cancelled: false,
                        subtests: subs,
                        previous_composite: base.previous_composite,
                        delta_pct: base.delta_pct,
                        history: base.history
                    )
                }
            }

            guard let engine = self else { return }
            await MainActor.run {
                if let r = finalRes, !r.cancelled {
                    var saved = engine.loadSavedSysBenchHistory()
                    let prevComp = saved.first?.composite_score
                    let delta: Double? = prevComp.flatMap { p in
                        p > 0 ? (((Double(r.composite_score - p) / Double(p)) * 1000.0).rounded() / 10.0) : nil
                    }
                    let entry = SysBenchHistoryEntry(
                        timestamp_utc: ISO8601DateFormatter().string(from: Date()),
                        single_core_score: r.single_core_score,
                        multi_core_score: r.multi_core_score,
                        memory_score: r.memory_score,
                        gpu_score: r.gpu_score,
                        gpu_gflops: r.gpu_gflops,
                        composite_score: r.composite_score,
                        grade: r.grade,
                        gpu_backend: r.gpu_backend
                    )
                    saved.insert(entry, at: 0)
                    if saved.count > 12 { saved = Array(saved.prefix(12)) }
                    engine.saveSysBenchHistory(saved)
                    engine.sysBenchHistory = saved
                    engine.sysBenchResult = SysBenchResult(
                        single_core_score: r.single_core_score,
                        multi_core_score: r.multi_core_score,
                        scaling_ratio: r.scaling_ratio,
                        memory_score: r.memory_score,
                        memory_bandwidth_gb_s: r.memory_bandwidth_gb_s,
                        memory_latency_ns: r.memory_latency_ns,
                        gpu_score: r.gpu_score,
                        gpu_gflops: r.gpu_gflops,
                        gpu_backend: r.gpu_backend,
                        composite_score: r.composite_score,
                        grade: r.grade,
                        logical_cores: r.logical_cores,
                        arch: r.arch,
                        os: r.os,
                        elapsed_ms: r.elapsed_ms,
                        cancelled: r.cancelled,
                        subtests: r.subtests,
                        previous_composite: prevComp,
                        delta_pct: delta,
                        history: saved
                    )
                } else if let finalRes {
                    engine.sysBenchResult = finalRes
                }
                engine.isRunningSysBench = false
            }
        }
    }

    private func loadSavedSysBenchHistory() -> [SysBenchHistoryEntry] {
        guard let data = UserDefaults.standard.data(forKey: "ostat_sys_bench_history_v1"),
              let list = try? JSONDecoder().decode([SysBenchHistoryEntry].self, from: data)
        else { return [] }
        return list
    }

    private func saveSysBenchHistory(_ list: [SysBenchHistoryEntry]) {
        if let data = try? JSONEncoder().encode(list) {
            UserDefaults.standard.set(data, forKey: "ostat_sys_bench_history_v1")
        }
    }

    func cancelSystemBenchmark() {
        ostat_mobile_sys_bench_cancel()
    }

    private nonisolated static func runNativeMetalGpuCompute() -> (gflops: Double, score: Int, elapsedMs: UInt64, gpuName: String)? {
        #if canImport(Metal) && !os(watchOS)
        guard let device = MTLCreateSystemDefaultDevice(),
              let queue = device.makeCommandQueue()
        else { return nil }

        let shaderSource = """
        #include <metal_stdlib>
        using namespace metal;
        kernel void ostat_fma_bench(device float4 *out [[buffer(0)]], uint id [[thread_position_in_grid]]) {
            float4 a = float4(1.0001f + float(id & 255) * 0.0001f, 0.9997f, 1.0003f, 0.9993f);
            float4 b = float4(0.9999f, 1.0002f, 0.9998f, 1.0001f);
            float4 c = float4(1.00001f, -0.00001f, 1.00002f, -0.00002f);
            for (int i = 0; i < 1024; i++) {
                a = fma(a, b, c);
                b = fma(b, c, a);
            }
            out[id] = a + b;
        }
        """
        guard let lib = try? device.makeLibrary(source: shaderSource, options: nil),
              let fn = lib.makeFunction(name: "ostat_fma_bench"),
              let pipeline = try? device.makeComputePipelineState(function: fn)
        else { return nil }

        let threads = 524_288
        let bufLen = threads * MemoryLayout<SIMD4<Float>>.stride
        guard let outBuf = device.makeBuffer(length: bufLen, options: .storageModeShared) else { return nil }
        let tgW = min(pipeline.maxTotalThreadsPerThreadgroup, 256)
        let gridSize = MTLSize(width: threads, height: 1, depth: 1)
        let tgSize = MTLSize(width: tgW, height: 1, depth: 1)

        // Warm-up dispatch
        if let warmCb = queue.makeCommandBuffer(), let enc = warmCb.makeComputeCommandEncoder() {
            enc.setComputePipelineState(pipeline)
            enc.setBuffer(outBuf, offset: 0, index: 0)
            enc.dispatchThreads(gridSize, threadsPerThreadgroup: tgSize)
            enc.endEncoding()
            warmCb.commit()
            warmCb.waitUntilCompleted()
        }

        // Timed 4-pass Metal compute run (4 * 524,288 * 1024 * 16 FLOPs = 34.36 GFLOPs)
        let passes = 4
        let t0 = CFAbsoluteTimeGetCurrent()
        for _ in 0..<passes {
            guard let cb = queue.makeCommandBuffer(), let enc = cb.makeComputeCommandEncoder() else { continue }
            enc.setComputePipelineState(pipeline)
            enc.setBuffer(outBuf, offset: 0, index: 0)
            enc.dispatchThreads(gridSize, threadsPerThreadgroup: tgSize)
            enc.endEncoding()
            cb.commit()
            cb.waitUntilCompleted()
        }
        let dt = max(0.001, CFAbsoluteTimeGetCurrent() - t0)
        let totalFlops = Double(passes) * Double(threads) * 1024.0 * 16.0
        let gflops = totalFlops / (dt * 1_000_000_000.0)
        // Reference baseline: 50 GFLOP/s = 1000 pts (matches Rust core GPU baseline)
        let score = min(500_000, max(50, Int(((gflops / 50.0) * 1000.0).rounded())))
        return (gflops, score, UInt64(dt * 1000.0), device.name)
        #else
        return nil
        #endif
    }

    // MARK: - On-Demand iPerf3 Client & Local Peer Server

    func runIperf3Test(host: String, port: Int = 5201, durationSecs: Int = 4, parallel: Int = 2, mode: String = "both") {
        guard !isRunningIperf3 else { return }
        isRunningIperf3 = true
        let cleanHost = host.trimmingCharacters(in: .whitespacesAndNewlines)
        let target = cleanHost.isEmpty ? "127.0.0.1" : cleanHost
        let arg2 = "\(durationSecs)|\(parallel)|\(mode)"
        iperf3Progress = Iperf3Progress(
            running: true,
            phase: "connecting",
            pct: 2.0,
            host: target,
            latency_ms: nil,
            current_mbps: 0.0,
            download_mbps: nil,
            upload_mbps: nil,
            download_samples_mbps: [],
            upload_samples_mbps: [],
            bytes_transferred: 0
        )
        let pollTask = Task.detached(priority: .utility) { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(nanoseconds: 180_000_000)
                if let data = Self.callNetAnalyzerRaw("iperf3_progress"),
                   let prog = try? JSONDecoder().decode(Iperf3Progress.self, from: data) {
                    guard let engine = self else { break }
                    await MainActor.run {
                        engine.iperf3Progress = prog
                    }
                }
            }
        }
        Task.detached(priority: .userInitiated) {
            let decoded: Iperf3Result? = {
                guard let data = Self.callNetAnalyzerRaw("iperf3", target, arg2, "\(port)") else { return nil }
                return try? JSONDecoder().decode(Iperf3Result.self, from: data)
            }()
            pollTask.cancel()
            await MainActor.run {
                if let decoded { self.iperf3Result = decoded }
                self.isRunningIperf3 = false
            }
        }
    }

    func cancelIperf3Test() {
        Task.detached(priority: .userInitiated) {
            _ = Self.callNetAnalyzerRaw("iperf3_cancel")
        }
    }

    func toggleIperf3PeerServer(port: Int = 5201) {
        let stop = iperf3Server?.running == true
        Task.detached(priority: .userInitiated) {
            let act = stop ? "iperf3_server_stop" : "iperf3_server_start"
            let decoded: Iperf3ServerStatus? = {
                guard let data = Self.callNetAnalyzerRaw(act, "\(port)") else { return nil }
                return try? JSONDecoder().decode(Iperf3ServerStatus.self, from: data)
            }()
            await MainActor.run {
                self.iperf3Server = decoded
            }
        }
    }

    // MARK: - On-Demand Network Analyzer Engine Calls (0% idle overhead)

    nonisolated private static func callNetAnalyzerRaw(_ action: String, _ a1: String = "", _ a2: String = "", _ a3: String = "") -> Data? {
        let ptr: UnsafeMutablePointer<CChar>? = action.withCString { ca in
            a1.withCString { c1 in
                a2.withCString { c2 in
                    a3.withCString { c3 in
                        ostat_mobile_net_analyzer_json(ca, c1, c2, c3)
                    }
                }
            }
        }
        guard let ptr else { return nil }
        defer { ostat_mobile_free_string(ptr) }
        return String(cString: ptr).data(using: .utf8)
    }

    func refreshNetworkAnalyzerInfo() {
        guard !isLoadingNetInfo else { return }
        isLoadingNetInfo = true
        let prevExt4 = netInfo?.connection.external_ipv4 ?? publicIp
        let prevExt6 = netInfo?.connection.external_ipv6
        Task.detached(priority: .userInitiated) {
            guard let data = Self.callNetAnalyzerRaw("info"),
                  var decoded = try? JSONDecoder().decode(NetworkAnalyzerInfo.self, from: data) else {
                await MainActor.run { self.isLoadingNetInfo = false }
                return
            }
            if decoded.connection.external_ipv4 == nil {
                decoded.connection.external_ipv4 = prevExt4
            }
            if decoded.connection.external_ipv6 == nil {
                decoded.connection.external_ipv6 = prevExt6
            }
            // Native iOS CFNetwork HTTP Proxy check
            #if canImport(CFNetwork) && !os(watchOS)
            if decoded.connection.http_proxy == nil,
               let dict = CFNetworkCopySystemProxySettings()?.takeRetainedValue() as? [String: Any],
               let enabled = dict["HTTPEnable"] as? Int, enabled == 1,
               let host = dict["HTTPProxy"] as? String {
                let port = (dict["HTTPPort"] as? Int).map { ":\($0)" } ?? ""
                decoded.connection.http_proxy = "\(host)\(port)"
            }
            #endif
            // Native iOS Dual-SIM CoreTelephony radio tech enrichment (LTE / 5G / 5G NSA)
            #if canImport(CoreTelephony) && !os(tvOS) && !os(watchOS)
            let ct = CTTelephonyNetworkInfo()
            if let radios = ct.serviceCurrentRadioAccessTechnology, !radios.isEmpty {
                let dataId = ct.dataServiceIdentifier
                let friendly: (String) -> String = { raw in
                    switch raw {
                    case CTRadioAccessTechnologyLTE: return "LTE"
                    case "CTRadioAccessTechnologyNRNSA": return "5G NSA"
                    case "CTRadioAccessTechnologyNR": return "5G"
                    case CTRadioAccessTechnologyWCDMA, CTRadioAccessTechnologyHSDPA, CTRadioAccessTechnologyHSUPA: return "3G"
                    case CTRadioAccessTechnologyEdge, CTRadioAccessTechnologyGPRS: return "2G"
                    default: return raw.replacingOccurrences(of: "CTRadioAccessTechnology", with: "")
                    }
                }
                if let dId = dataId, let dTech = radios[dId] {
                    if decoded.data_sim != nil {
                        decoded.data_sim?.network_type = friendly(dTech)
                    } else {
                        decoded.data_sim = NetCellularAnalyzerInfo(
                            connected: true, interface: "pdp_ip0", network_type: friendly(dTech),
                            ipv4: nil, subnet_mask: nil, ipv6_addresses: [],
                            rx_since_boot_bytes: 0, tx_since_boot_bytes: 0
                        )
                    }
                } else if let firstTech = radios.values.first {
                    decoded.data_sim?.network_type = friendly(firstTech)
                }
                for (sid, tech) in radios where sid != dataId {
                    decoded.non_data_sim_type = friendly(tech)
                    break
                }
            }
            #endif
            let finalInfo = decoded
            await MainActor.run {
                self.netInfo = finalInfo
                if self.ipCalc == nil, let ip = finalInfo.wifi.ipv4 {
                    self.runIpCalc(ip + "/24")
                }
                if self.macLookup == nil {
                    self.runMacLookup(finalInfo.wifi.bssid ?? "00:00:5e:00:53:01")
                }
                self.isLoadingNetInfo = false
            }
        }
    }

    func lookupIpGeo(_ ip: String) {
        guard !isFetchingGeo else { return }
        isFetchingGeo = true
        Task.detached(priority: .userInitiated) {
            let res: IpGeoInfo? = Self.callNetAnalyzerRaw("geo", ip).flatMap {
                try? JSONDecoder().decode(IpGeoInfo.self, from: $0)
            }
            await MainActor.run {
                self.publicIpGeo = res
                self.isFetchingGeo = false
            }
        }
    }

    func fetchExternalIps() {
        guard !isFetchingExtIp else { return }
        isFetchingExtIp = true
        Task.detached(priority: .userInitiated) {
            let decoded: ExternalIpResult? = Self.callNetAnalyzerRaw("external_ip").flatMap {
                try? JSONDecoder().decode(ExternalIpResult.self, from: $0)
            }
            await MainActor.run {
                if let d = decoded {
                    if let v4 = d.ipv4 {
                        self.netInfo?.connection.external_ipv4 = v4
                        self.publicIp = v4
                    }
                    if let v6 = d.ipv6 {
                        self.netInfo?.connection.external_ipv6 = v6
                    }
                }
                self.isFetchingExtIp = false
            }
        }
    }

    func buildNetworkReportText() -> String {
        guard let info = netInfo else { return "OpenStatMenus Network Analyzer" }
        var s = "OpenStatMenus Network Analyzer (\(info.timestamp))\n\nConnection\n"
        s += "- Default Gateway IP: \(info.connection.default_gateway_v4 ?? "N/A")\n"
        s += "- DNS Server IP: \(info.connection.dns_servers_v4.isEmpty ? "N/A" : info.connection.dns_servers_v4.joined(separator: ", "))\n"
        s += "- External IP: \(info.connection.external_ipv4 ?? "N/A")\n"
        s += "- Default Gateway IPv6: \(info.connection.default_gateway_v6 ?? "N/A")\n"
        s += "- DNS Server IPv6: \(info.connection.dns_servers_v6.isEmpty ? "N/A" : info.connection.dns_servers_v6.joined(separator: ", "))\n"
        s += "- External IPv6: \(info.connection.external_ipv6 ?? "N/A")\n"
        s += "- HTTP Proxy: \(info.connection.http_proxy ?? "N/A")\n\nWi-Fi Information\n"
        s += "- Network Connected: \(info.wifi.connected ? "Yes" : "No")\n"
        if let ssid = info.wifi.ssid { s += "- SSID: \(ssid)\n" }
        if let bssid = info.wifi.bssid { s += "- BSSID: \(bssid)\n" }
        if let vendor = info.wifi.vendor { s += "- Vendor: \(vendor)\n" }
        s += "- IP Address: \(info.wifi.ipv4 ?? "N/A")\n"
        s += "- Subnet Mask: \(info.wifi.subnet_mask ?? "N/A")\n"
        s += "- IPv6 Addresses: \(info.wifi.ipv6_addresses.isEmpty ? "N/A" : info.wifi.ipv6_addresses.joined(separator: ", "))\n"
        s += "- Received Since Boot: \(OStatFmt.bytes(info.wifi.rx_since_boot_bytes))\n"
        s += "- Sent Since Boot: \(OStatFmt.bytes(info.wifi.tx_since_boot_bytes))\n"
        if let sim = info.data_sim {
            s += "\nData SIM Information\n"
            s += "- Network Connected: \(sim.connected ? "Yes" : "No")\n"
            if let nt = sim.network_type { s += "- Network Type: \(nt)\n" }
            s += "- IP Address: \(sim.ipv4 ?? "N/A")\n"
            s += "- IPv6 Addresses: \(sim.ipv6_addresses.isEmpty ? "N/A" : sim.ipv6_addresses.joined(separator: ", "))\n"
            s += "- Received Since Boot: \(OStatFmt.bytes(sim.rx_since_boot_bytes))\n"
            s += "- Sent Since Boot: \(OStatFmt.bytes(sim.tx_since_boot_bytes))\n"
        }
        if let nd = info.non_data_sim_type {
            s += "\nNon-Data SIM Information\n- Network Type: \(nd)\n"
        }
        return s
    }

    func runMacLookup(_ mac: String) {
        let q = mac
        Task.detached(priority: .userInitiated) {
            let res: MacLookupResult? = Self.callNetAnalyzerRaw("mac", q).flatMap {
                try? JSONDecoder().decode(MacLookupResult.self, from: $0)
            }
            await MainActor.run { self.macLookup = res }
        }
    }

    func runIpCalc(_ cidr: String, splitPrefix: Int? = nil, supernet: String = "", member: String = "") {
        let pStr = splitPrefix.map { String($0) } ?? ""
        let a3 = "\(supernet)|\(member)"
        Task.detached(priority: .userInitiated) {
            let res: IpCalcResult? = Self.callNetAnalyzerRaw("ipcalc", cidr, pStr, a3).flatMap {
                try? JSONDecoder().decode(IpCalcResult.self, from: $0)
            }
            await MainActor.run { self.ipCalc = res }
        }
    }

    func cancelLanDiscovery() {
        Task.detached(priority: .userInitiated) {
            _ = Self.callNetAnalyzerRaw("lan_cancel")
        }
    }

    func runLanDiscovery(mode: Int, subnet: String = "") {
        if isScanningLan {
            cancelLanDiscovery()
            return
        }
        let cleanSub = subnet.trimmingCharacters(in: .whitespacesAndNewlines)
        isScanningLan = true
        lanProgressDone = 0
        lanProgressTotal = mode == 0 ? 254 : 100
        lanProgressFound = 0
        lanProgressIp = ""
        lanProgressStage = mode == 0
            ? (cleanSub.isEmpty ? "Sweeping local /24 subnet…" : "Sweeping \(cleanSub)…")
            : (mode == 1 ? "Listening for Bonjour / mDNS…" : "Discovering UPnP / SSDP & XML…")

        let startAt = Date()
        let pollTask = Task {
            struct ProgDTO: Decodable {
                let done: Int?
                let total: Int?
                let found: Int?
                let current_ip: String?
                let stage: String?
            }
            while !Task.isCancelled && self.isScanningLan {
                if mode == 0 {
                    if let raw = Self.callNetAnalyzerRaw("lan_progress"),
                       let p = try? JSONDecoder().decode(ProgDTO.self, from: raw) {
                        self.lanProgressDone = p.done ?? self.lanProgressDone
                        self.lanProgressTotal = max(1, p.total ?? 254)
                        self.lanProgressFound = p.found ?? self.lanProgressFound
                        if let ip = p.current_ip, !ip.isEmpty { self.lanProgressIp = ip }
                        if let st = p.stage, !st.isEmpty { self.lanProgressStage = st }
                    }
                } else {
                    let est = mode == 1 ? 1.6 : 1.9
                    let frac = min(0.95, max(0.05, Date().timeIntervalSince(startAt) / est))
                    self.lanProgressTotal = 100
                    self.lanProgressDone = Int(frac * 100.0)
                }
                try? await Task.sleep(nanoseconds: 140_000_000)
            }
        }

        Task.detached(priority: .userInitiated) {
            if mode == 0 {
                let res: LanScanResult? = Self.callNetAnalyzerRaw("lan", cleanSub).flatMap {
                    try? JSONDecoder().decode(LanScanResult.self, from: $0)
                }
                await MainActor.run {
                    pollTask.cancel()
                    self.lanScan = res
                    self.lanProgressDone = self.lanProgressTotal
                    self.isScanningLan = false
                }
            } else if mode == 1 {
                let lanHosts = await MainActor.run { self.lanScan?.hosts ?? [] }
                let nativeRes = Self.discoverAppleNativeBonjour(timeout: 1.6, lanHosts: lanHosts)
                let rustRes: BonjourScanResult? = Self.callNetAnalyzerRaw("bonjour", "900").flatMap {
                    try? JSONDecoder().decode(BonjourScanResult.self, from: $0)
                }
                let merged = Self.mergeBonjourResults(native: nativeRes, rust: rustRes)
                await MainActor.run {
                    pollTask.cancel()
                    self.bonjourScan = merged
                    self.lanProgressDone = self.lanProgressTotal
                    self.isScanningLan = false
                }
            } else {
                let knownIps = await MainActor.run { () -> [String] in
                    var ips: [String] = []
                    if let gw = self.netInfo?.connection.default_gateway_v4, !gw.isEmpty { ips.append(gw) }
                    for h in (self.lanScan?.hosts ?? []) where !ips.contains(h.ip) { ips.append(h.ip) }
                    for s in (self.bonjourScan?.services ?? []) {
                        for ip in s.host_ips where !ips.contains(ip) { ips.append(ip) }
                        for hd in (s.hosts ?? []) where !ips.contains(hd.ip) { ips.append(hd.ip) }
                    }
                    return ips
                }
                let wifiIp = await MainActor.run { self.netInfo?.wifi.ipv4 ?? self.snapshot?.network.interfaces.first(where: { $0.name == "en0" })?.ipv4 }
                let rustRes: UpnpScanResult? = Self.callNetAnalyzerRaw("upnp", "1500").flatMap {
                    try? JSONDecoder().decode(UpnpScanResult.self, from: $0)
                }
                let nativeRes = await Self.discoverAppleNativeUpnp(knownIps: knownIps, wifiIp: wifiIp)
                let merged = Self.mergeUpnpResults(rust: rustRes, native: nativeRes)
                await MainActor.run {
                    pollTask.cancel()
                    self.upnpScan = merged
                    self.lanProgressDone = self.lanProgressTotal
                    self.isScanningLan = false
                }
            }
        }
    }

    func recordNetTarget(_ host: String) {
        let clean = host.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty else { return }
        netToolHistory.removeAll { $0.caseInsensitiveCompare(clean) == .orderedSame }
        netToolHistory.insert(clean, at: 0)
        if netToolHistory.count > 12 { netToolHistory.removeLast() }
    }

    func cancelPing() {
        Task.detached(priority: .userInitiated) {
            _ = Self.callNetAnalyzerRaw("ping_cancel")
        }
    }

    func cancelPortScan() {
        Task.detached(priority: .userInitiated) {
            _ = Self.callNetAnalyzerRaw("port_cancel")
        }
    }

    func runNetDiagnosticTool(
        kind: Int,
        host: String,
        dnsType: String = "ALL",
        dnsServer: String = "",
        portMode: String = "common",
        pingSpec: String = "10|ICMP|500|56|0|443"
    ) {
        let target = host.trimmingCharacters(in: .whitespacesAndNewlines)
        if kind == 0 && isRunningPing {
            cancelPing()
            return
        }
        if kind == 2 && isScanningPorts {
            cancelPortScan()
            return
        }
        guard !target.isEmpty, !isRunningNetTool else { return }
        recordNetTarget(target)
        isRunningNetTool = true

        if kind == 0 {
            isRunningPing = true
            let pollTask = Task {
                while !Task.isCancelled && self.isRunningPing {
                    if let raw = Self.callNetAnalyzerRaw("ping_progress"),
                       let p = try? JSONDecoder().decode(PingToolResult.self, from: raw),
                       !p.host.isEmpty {
                        self.pingTool = p
                    }
                    try? await Task.sleep(nanoseconds: 150_000_000)
                }
            }
            Task.detached(priority: .userInitiated) {
                let r: PingToolResult? = Self.callNetAnalyzerRaw("ping", target, pingSpec).flatMap {
                    try? JSONDecoder().decode(PingToolResult.self, from: $0)
                }
                await MainActor.run {
                    pollTask.cancel()
                    if let r { self.pingTool = r }
                    self.isRunningPing = false
                    self.isRunningNetTool = false
                }
            }
            return
        }

        if kind == 2 {
            isScanningPorts = true
            portScanDone = 0
            portScanTotal = (portMode == "all") ? 65535 : 44
            portScanCurrent = 0
            portScanLiveOpen = []

            let pollTask = Task {
                struct PortProgDTO: Decodable {
                    let done: Int?
                    let total: Int?
                    let current_port: Int?
                    let open_ports: [ScannedPort]?
                }
                while !Task.isCancelled && self.isScanningPorts {
                    if let raw = Self.callNetAnalyzerRaw("port_progress"),
                       let p = try? JSONDecoder().decode(PortProgDTO.self, from: raw) {
                        self.portScanDone = p.done ?? self.portScanDone
                        self.portScanTotal = max(1, p.total ?? self.portScanTotal)
                        self.portScanCurrent = p.current_port ?? self.portScanCurrent
                        if let open = p.open_ports { self.portScanLiveOpen = open }
                    }
                    try? await Task.sleep(nanoseconds: 140_000_000)
                }
            }

            Task.detached(priority: .userInitiated) {
                let r: PortScanResult? = Self.callNetAnalyzerRaw("ports", target, portMode).flatMap {
                    try? JSONDecoder().decode(PortScanResult.self, from: $0)
                }
                await MainActor.run {
                    pollTask.cancel()
                    self.portScan = r
                    self.portScanDone = self.portScanTotal
                    self.isScanningPorts = false
                    self.isRunningNetTool = false
                }
            }
            return
        }

        Task.detached(priority: .userInitiated) {
            switch kind {
            case 0: // Ping
                let r: PingToolResult? = Self.callNetAnalyzerRaw("ping", target, "5").flatMap { try? JSONDecoder().decode(PingToolResult.self, from: $0) }
                await MainActor.run { self.pingTool = r; self.isRunningNetTool = false }
            case 1: // Route
                let r: TracerouteResult? = Self.callNetAnalyzerRaw("route", target).flatMap { try? JSONDecoder().decode(TracerouteResult.self, from: $0) }
                await MainActor.run { self.tracerouteResult = r; self.isRunningNetTool = false }
            case 3: // Whois
                let r: WhoisResult? = Self.callNetAnalyzerRaw("whois", target).flatMap { try? JSONDecoder().decode(WhoisResult.self, from: $0) }
                await MainActor.run { self.whoisResult = r; self.isRunningNetTool = false }
            default: // DNS
                let r: DnsLookupResult? = Self.callNetAnalyzerRaw("dns", target, dnsType, dnsServer).flatMap { try? JSONDecoder().decode(DnsLookupResult.self, from: $0) }
                await MainActor.run { self.dnsLookup = r; self.isRunningNetTool = false }
            }
        }
    }

    func runInternetSpeedTest() {
        guard !isRunningSpeedTest else { return }
        isRunningSpeedTest = true
        speedTestProgress = nil
        let pollTask = Task.detached(priority: .utility) {
            while !Task.isCancelled {
                try? await Task.sleep(nanoseconds: 200_000_000)
                if let p: SpeedTestProgress = Self.callNetAnalyzerRaw("speed_progress").flatMap({
                    try? JSONDecoder().decode(SpeedTestProgress.self, from: $0)
                }) {
                    await MainActor.run {
                        if self.isRunningSpeedTest {
                            self.speedTestProgress = p
                        }
                    }
                }
            }
        }
        Task.detached(priority: .userInitiated) {
            let r: SpeedTestResult? = Self.callNetAnalyzerRaw("speed").flatMap {
                try? JSONDecoder().decode(SpeedTestResult.self, from: $0)
            }
            pollTask.cancel()
            await MainActor.run {
                self.speedTest = r
                self.speedTestProgress = nil
                self.isRunningSpeedTest = false
            }
        }
    }

    func cancelInternetSpeedTest() {
        Task.detached(priority: .userInitiated) {
            _ = Self.callNetAnalyzerRaw("speed_cancel")
        }
    }

    func refreshHistoryRange(_ r: HistoryWindow) {
        guard r != .live else {
            rangeCpuSeries = cpuHistory
            rangeMemSeries = memHistory
            rangeNetSeries = netHistory
            return
        }
        let rangeStr = r.rawValue
        if let pairs = queryPairHistory(metric: "cpu", range: rangeStr) {
            rangeCpuSeries = pairs.isEmpty ? cpuHistory : pairs
        }
        if let vals = queryScalarHistory(metric: "memory", range: rangeStr) {
            rangeMemSeries = vals.isEmpty ? memHistory : vals
        }
        if let pairs = queryPairHistory(metric: "network", range: rangeStr) {
            rangeNetSeries = pairs.isEmpty ? netHistory : pairs
        }
    }

    private func queryPairHistory(metric: String, range: String) -> [(Double, Double)]? {
        guard let ptr = metric.withCString({ m in
            range.withCString { r in
                ostat_mobile_history_json(m, r, 64)
            }
        }) else { return nil }
        defer { ostat_mobile_free_string(ptr) }
        guard let data = String(cString: ptr).data(using: .utf8),
              let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let arr = obj["series"] as? [[Double]] else {
            return nil
        }
        return arr.compactMap { $0.count >= 2 ? ($0[0], $0[1]) : nil }
    }

    private func queryScalarHistory(metric: String, range: String) -> [Double]? {
        guard let ptr = metric.withCString({ m in
            range.withCString { r in
                ostat_mobile_history_json(m, r, 64)
            }
        }) else { return nil }
        defer { ostat_mobile_free_string(ptr) }
        guard let data = String(cString: ptr).data(using: .utf8),
              let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let arr = obj["series"] as? [Double] else {
            return nil
        }
        return arr
    }

    private func updateAppleSystemState() {
        let pi = ProcessInfo.processInfo
        lowPowerMode = pi.isLowPowerModeEnabled
        switch pi.thermalState {
        case .nominal:
            thermalLabel = "Nominal"
            thermalFraction = 0.24
        case .fair:
            thermalLabel = "Fair (Warm)"
            thermalFraction = 0.52
        case .serious:
            thermalLabel = "Serious (Hot)"
            thermalFraction = 0.78
        case .critical:
            thermalLabel = "Critical"
            thermalFraction = 0.96
        @unknown default:
            thermalLabel = "Nominal"
            thermalFraction = 0.25
        }
        #if os(watchOS)
        let lvl = WKInterfaceDevice.current().batteryLevel
        if lvl >= 0 {
            nativeBatteryPct = Double(lvl) * 100.0
        }
        switch WKInterfaceDevice.current().batteryState {
        case .charging:
            nativeBatteryState = "Charging"
            nativeBatteryCharging = true
        case .full:
            nativeBatteryState = "Charged"
            nativeBatteryCharging = true
        case .unplugged:
            nativeBatteryState = "On Battery"
            nativeBatteryCharging = false
        default:
            nativeBatteryState = "Watch Battery"
            nativeBatteryCharging = false
        }
        #elseif canImport(UIKit) && !os(visionOS) && !os(tvOS)
        let lvl = UIDevice.current.batteryLevel
        if lvl >= 0 {
            nativeBatteryPct = Double(lvl) * 100.0
        }
        switch UIDevice.current.batteryState {
        case .charging:
            nativeBatteryState = "Charging"
            nativeBatteryCharging = true
        case .full:
            nativeBatteryState = "Charged"
            nativeBatteryCharging = true
        case .unplugged:
            nativeBatteryState = "On Battery"
            nativeBatteryCharging = false
        default:
            nativeBatteryState = "Simulator / AC"
            nativeBatteryCharging = true
        }
        #elseif os(tvOS)
        nativeBatteryPct = 100.0
        nativeBatteryState = "AC Power (Apple TV)"
        nativeBatteryCharging = true
        #else
        nativeBatteryPct = 100.0
        nativeBatteryState = "External Battery Pack"
        nativeBatteryCharging = true
        #endif
    }

    private func fetchWeatherAndIp() {
        Task {
            var lat = 37.3230
            var lon = -122.0322
            var city = "Cupertino"

            if let url = URL(string: "https://ipwho.is/"),
               let (data, _) = try? await URLSession.shared.data(from: url),
               let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
               (obj["success"] as? Bool) == true {
                if let c = obj["city"] as? String { city = c }
                if let la = obj["latitude"] as? Double { lat = la }
                if let lo = obj["longitude"] as? Double { lon = lo }
                if let ip = obj["ip"] as? String {
                    self.publicIp = ip
                }
            }

            let wUrlStr = "https://api.open-meteo.com/v1/forecast?latitude=\(lat)&longitude=\(lon)&current=temperature_2m,relative_humidity_2m,apparent_temperature,is_day,weather_code,wind_speed_10m&hourly=temperature_2m,precipitation_probability&daily=temperature_2m_max,temperature_2m_min,precipitation_probability_max&forecast_days=7&timezone=auto"
            guard let wUrl = URL(string: wUrlStr),
                  let (wData, _) = try? await URLSession.shared.data(from: wUrl),
                  let root = try? JSONSerialization.jsonObject(with: wData) as? [String: Any],
                  let cur = root["current"] as? [String: Any] else {
                return
            }

            var wd = LiveWeatherData()
            wd.available = true
            wd.location = city
            wd.tempC = cur["temperature_2m"] as? Double ?? 0
            wd.feelsLikeC = cur["apparent_temperature"] as? Double ?? wd.tempC
            wd.humidity = cur["relative_humidity_2m"] as? Int ?? 0
            wd.windKmh = cur["wind_speed_10m"] as? Double ?? 0
            wd.isDay = (cur["is_day"] as? Int ?? 1) == 1
            wd.wmoCode = cur["weather_code"] as? Int ?? 0
            wd.condition = Self.wmoLabel(wd.wmoCode)

            if let hourly = root["hourly"] as? [String: Any],
               let times = hourly["time"] as? [String],
               let temps = hourly["temperature_2m"] as? [Double],
               let probs = hourly["precipitation_probability"] as? [Int] {
                for i in 0..<min(8, min(times.count, temps.count, probs.count)) {
                    let lbl = String(times[i].suffix(5))
                    wd.hourly.append((lbl, temps[i], probs[i]))
                }
            }
            if let daily = root["daily"] as? [String: Any],
               let times = daily["time"] as? [String],
               let maxs = daily["temperature_2m_max"] as? [Double],
               let mins = daily["temperature_2m_min"] as? [Double],
               let probs = daily["precipitation_probability_max"] as? [Int] {
                wd.highC = maxs.first ?? wd.tempC
                wd.lowC = mins.first ?? wd.tempC
                for i in 0..<min(7, min(times.count, maxs.count, mins.count, probs.count)) {
                    wd.daily.append((i == 0 ? "Today" : String(times[i].suffix(5)), mins[i], maxs[i], probs[i]))
                }
            }
            self.weather = wd
        }
    }

    private func updateAppleVpnState(rustVpn: VpnInfo?, interfaces: [NetworkInterface]) {
        // Combine Apple's CFNetwork __SCOPED__ active-route dictionary with real routable IPv4
        // utun*/wg*/ppp*/tun*/ipsec* interfaces from getifaddrs.
        // Always exclude Apple internal IPv6-only utun0..2 (Continuity/iCloud/APNs) and
        // Apple CommCenter Wi-Fi Calling ePDG tunnels (ipsec* on RFC 7335 192.0.0.x).
        func isRoutableVpnV4(_ ip: String?) -> Bool {
            guard let ip, !ip.isEmpty else { return false }
            return !ip.hasPrefix("127.") && !ip.hasPrefix("169.254.") && !ip.hasPrefix("192.0.0.") && ip != "0.0.0.0"
        }
        func protoFor(_ low: String, ipv4: String?) -> String {
            if low.hasPrefix("ppp") { return "PPP / L2TP VPN" }
            if low.hasPrefix("wg") { return "WireGuard" }
            if low.hasPrefix("ipsec") { return "IPsec / IKEv2" }
            if let ip = ipv4, ip.hasPrefix("100.") {
                let parts = ip.split(separator: ".")
                if parts.count == 4, let oct2 = Int(parts[1]), (64...127).contains(oct2) {
                    return "Tailscale / CGNAT VPN"
                }
            }
            if let ip = ipv4, ip.hasPrefix("10.5.") { return "WireGuard / NordLynx" }
            return "VPN Tunnel"
        }

        // 1. Authoritative CFNetwork __SCOPED__ check (populated by NEPacketTunnelProvider & IKEv2 when connected)
        #if canImport(CFNetwork)
        if let cfDict = CFNetworkCopySystemProxySettings()?.takeRetainedValue() as? [String: Any],
           let scoped = cfDict["__SCOPED__"] as? [String: Any] {
            let vpnPrefixes = ["utun", "ppp", "tap", "tun", "wg", "ipsec"]
            for key in scoped.keys.sorted() {
                let low = key.lowercased()
                guard vpnPrefixes.contains(where: { low.hasPrefix($0) }) else { continue }
                let matching = interfaces.first(where: { $0.name.lowercased() == low })
                if let ip4 = matching?.ipv4, ip4.hasPrefix("192.0.0.") { continue }
                // For ipsec*, require a real non-192.0.0.x IPv4 so Wi-Fi Calling ePDG never false-positives
                if low.hasPrefix("ipsec") && !isRoutableVpnV4(matching?.ipv4) { continue }
                // Ignore idle 0-byte system utun tunnels (e.g. Apple TV / iCloud / HomeKit internal utun3)
                if low.hasPrefix("utun") {
                    let traffic = (matching?.total_rx_bytes ?? 0) + (matching?.total_tx_bytes ?? 0)
                    if traffic == 0 { continue }
                }
                // Apple's idle Continuity/iCloud utun0..2 are NEVER added to __SCOPED__;
                // any active utun*/wg*/ppp*/tun* in __SCOPED__ is an active routed VPN tunnel!
                self.vpnActive = true
                self.vpnInterface = key
                self.vpnProtocol = protoFor(low, ipv4: matching?.ipv4)
                self.vpnIpv4 = isRoutableVpnV4(matching?.ipv4) ? matching?.ipv4 : nil
                return
            }
        }
        #endif

        // 2. Fallback to Rust getifaddrs VPN detection (catches split-tunnel / WireGuard providers
        //    that bring up utunX with a real routable IPv4 + live traffic even without proxy entries in __SCOPED__)
        if let rv = rustVpn, rv.active, isRoutableVpnV4(rv.ipv4) {
            let low = (rv.interface ?? "").lowercased()
            let matching = interfaces.first(where: { $0.name.lowercased() == low })
            let traffic = (matching?.total_rx_bytes ?? 0) + (matching?.total_tx_bytes ?? 0)
            if traffic > 0 || !low.hasPrefix("utun") {
                self.vpnActive = true
                self.vpnInterface = rv.interface
                self.vpnProtocol = rv.protocolName ?? protoFor(low, ipv4: rv.ipv4)
                self.vpnIpv4 = rv.ipv4
                return
            }
        }

        self.vpnActive = false
        self.vpnInterface = nil
        self.vpnProtocol = nil
        self.vpnIpv4 = nil
    }

    private nonisolated static func bonjourServiceDescription(_ stype: String) -> String {
        switch stype {
        case "_airplay._tcp": return "Apple AirPlay Video & Audio"
        case "_raop._tcp": return "AirPlay Audio (RAOP)"
        case "_hap._tcp": return "HomeKit Accessory Protocol"
        case "_homekit._tcp": return "Apple HomeKit Hub"
        case "_companion-link._tcp": return "Apple Continuity / Companion Link"
        case "_device-info._tcp": return "Apple Device Model Info"
        case "_adisk._tcp": return "Time Machine / AirDisk Backup"
        case "_smb._tcp": return "SMB / Windows File Sharing"
        case "_afpovertcp._tcp": return "Apple Filing Protocol (AFP)"
        case "_ssh._tcp": return "SSH Remote Login"
        case "_sftp-ssh._tcp": return "SFTP File Transfer"
        case "_http._tcp": return "HTTP Web Interface"
        case "_https._tcp": return "HTTPS Secure Web Interface"
        case "_ipp._tcp", "_ipps._tcp": return "AirPrint / IPP Printer"
        case "_printer._tcp": return "Network Printer (LPD)"
        case "_googlecast._tcp": return "Chromecast / Google Cast"
        case "_sonos._tcp": return "Sonos Audio Player"
        case "_spotify-connect._tcp": return "Spotify Connect Speaker"
        case "_matter._tcp": return "Matter Smart Home Device"
        case "_androidtvremote2._tcp": return "Android TV Remote"
        case "_mediaremotetv._tcp": return "Apple TV Media Remote"
        case "_rdlink._tcp": return "Apple Remote Desktop / CoreDevice"
        case "_workstation._tcp": return "Workstation / Host Advertisement"
        case "_sleep-proxy._udp": return "Bonjour Sleep Proxy"
        default: return "Bonjour / mDNS Service"
        }
    }

    /// Native Apple Bonjour scanner using Foundation `NetServiceBrowser` + `NetService` resolution
    /// (uses system mDNSResponder — works on physical iPhone/iPad/tvOS/visionOS with ZERO multicast entitlement!).
    private nonisolated static func discoverAppleNativeBonjour(timeout: TimeInterval, lanHosts: [LanHost]) -> BonjourScanResult {
        let t0 = Date()
        #if os(watchOS)
        return BonjourScanResult(scan_ms: 0, services: [])
        #else
        final class Collector: NSObject, NetServiceBrowserDelegate, NetServiceDelegate, @unchecked Sendable {
            var browsers: [NetServiceBrowser] = []
            var pendingServices: [NetService] = []
            var resolvedByType: [String: (instances: Set<String>, hosts: [String: BonjourHostDetail])] = [:]
            let lanByIp: [String: LanHost]
            init(lanHosts: [LanHost]) {
                var m: [String: LanHost] = [:]
                for h in lanHosts { m[h.ip] = h }
                self.lanByIp = m
            }
            func netServiceBrowser(_ browser: NetServiceBrowser, didFind service: NetService, moreComing: Bool) {
                let stype = service.type.trimmingCharacters(in: CharacterSet(charactersIn: "."))
                var entry = resolvedByType[stype] ?? (Set<String>(), [:])
                if !service.name.isEmpty { entry.instances.insert(service.name) }
                resolvedByType[stype] = entry
                service.delegate = self
                pendingServices.append(service)
                service.resolve(withTimeout: 1.0)
            }
            func netServiceDidResolveAddress(_ sender: NetService) {
                let stype = sender.type.trimmingCharacters(in: CharacterSet(charactersIn: "."))
                var entry = resolvedByType[stype] ?? (Set<String>(), [:])
                if !sender.name.isEmpty { entry.instances.insert(sender.name) }
                let hostName = sender.hostName?.trimmingCharacters(in: CharacterSet(charactersIn: "."))
                let port: UInt16? = sender.port > 0 ? UInt16(min(65535, sender.port)) : nil
                for data in (sender.addresses ?? []) {
                    if let ip = Self.extractIp(from: data) {
                        let lan = lanByIp[ip]
                        let cleanName = hostName?.isEmpty == false ? hostName : (lan?.hostname ?? sender.name)
                        entry.hosts[ip] = BonjourHostDetail(
                            ip: ip,
                            hostname: cleanName,
                            mac: lan?.mac,
                            vendor: lan?.vendor,
                            port: port
                        )
                    }
                }
                resolvedByType[stype] = entry
            }
            private static func extractIp(from data: Data) -> String? {
                data.withUnsafeBytes { raw -> String? in
                    guard let base = raw.baseAddress else { return nil }
                    let sa = base.assumingMemoryBound(to: sockaddr.self).pointee
                    if sa.sa_family == sa_family_t(AF_INET) {
                        var sin = base.assumingMemoryBound(to: sockaddr_in.self).pointee
                        var buf = [CChar](repeating: 0, count: Int(INET_ADDRSTRLEN))
                        guard inet_ntop(AF_INET, &sin.sin_addr, &buf, socklen_t(INET_ADDRSTRLEN)) != nil else { return nil }
                        let s = String(cString: buf)
                        return (s == "127.0.0.1" || s == "0.0.0.0") ? nil : s
                    }
                    return nil
                }
            }
        }

        let serviceTypes = [
            "_airplay._tcp.", "_raop._tcp.", "_hap._tcp.", "_homekit._tcp.",
            "_companion-link._tcp.", "_device-info._tcp.", "_adisk._tcp.",
            "_smb._tcp.", "_afpovertcp._tcp.", "_ssh._tcp.", "_sftp-ssh._tcp.",
            "_http._tcp.", "_https._tcp.", "_ipp._tcp.", "_ipps._tcp.",
            "_printer._tcp.", "_googlecast._tcp.", "_sonos._tcp.",
            "_spotify-connect._tcp.", "_matter._tcp.", "_rdlink._tcp.",
            "_workstation._tcp.", "_androidtvremote2._tcp.", "_mediaremotetv._tcp.",
            "_sleep-proxy._udp.",
        ]

        let collector = Collector(lanHosts: lanHosts)
        let doneSem = DispatchSemaphore(value: 0)
        let thread = Thread {
            let rl = RunLoop.current
            for st in serviceTypes {
                let b = NetServiceBrowser()
                b.delegate = collector
                b.schedule(in: rl, forMode: .default)
                b.searchForServices(ofType: st, inDomain: "local.")
                collector.browsers.append(b)
            }
            let deadline = Date().addingTimeInterval(timeout)
            while Date() < deadline {
                rl.run(mode: .default, before: Date().addingTimeInterval(0.08))
            }
            for b in collector.browsers { b.stop() }
            for s in collector.pendingServices { s.stop() }
            doneSem.signal()
        }
        thread.start()
        _ = doneSem.wait(timeout: .now() + timeout + 1.0)

        var services: [BonjourService] = []
        for (stype, info) in collector.resolvedByType.sorted(by: { $0.key < $1.key }) {
            let hosts = info.hosts.values.sorted { $0.ip < $1.ip }
            let ips = hosts.map { $0.ip }
            let insts = info.instances.sorted()
            if !insts.isEmpty || !ips.isEmpty {
                services.append(BonjourService(
                    service_type: stype,
                    description: bonjourServiceDescription(stype),
                    instances: insts,
                    host_ips: ips,
                    hosts: hosts
                ))
            }
        }
        let ms = UInt64(max(1, Date().timeIntervalSince(t0) * 1000))
        return BonjourScanResult(scan_ms: ms, services: services)
        #endif
    }

    private nonisolated static func mergeBonjourResults(native: BonjourScanResult, rust: BonjourScanResult?) -> BonjourScanResult {
        var byType: [String: (desc: String, inst: Set<String>, hosts: [String: BonjourHostDetail])] = [:]
        func ingest(_ res: BonjourScanResult) {
            for s in res.services {
                var cur = byType[s.service_type] ?? (s.description, Set<String>(), [:])
                for i in s.instances { cur.inst.insert(i) }
                for hd in (s.hosts ?? []) {
                    if let ex = cur.hosts[hd.ip] {
                        cur.hosts[hd.ip] = BonjourHostDetail(
                            ip: hd.ip,
                            hostname: hd.hostname ?? ex.hostname,
                            mac: hd.mac ?? ex.mac,
                            vendor: hd.vendor ?? ex.vendor,
                            port: hd.port ?? ex.port
                        )
                    } else {
                        cur.hosts[hd.ip] = hd
                    }
                }
                for ip in s.host_ips where cur.hosts[ip] == nil {
                    cur.hosts[ip] = BonjourHostDetail(ip: ip, hostname: nil, mac: nil, vendor: nil, port: nil)
                }
                byType[s.service_type] = cur
            }
        }
        ingest(native)
        if let rust { ingest(rust) }
        let merged = byType.sorted(by: { $0.key < $1.key }).map { (k, v) -> BonjourService in
            let hosts = v.hosts.values.sorted { $0.ip < $1.ip }
            return BonjourService(
                service_type: k,
                description: v.desc,
                instances: v.inst.sorted(),
                host_ips: hosts.map { $0.ip },
                hosts: hosts
            )
        }
        return BonjourScanResult(scan_ms: max(native.scan_ms, rust?.scan_ms ?? 0), services: merged)
    }

    private nonisolated static func extractXmlTag(_ xml: String, tag: String) -> String? {
        let open = "<\(tag)>"
        let close = "</\(tag)>"
        guard let r1 = xml.range(of: open), let r2 = xml.range(of: close, range: r1.upperBound..<xml.endIndex) else { return nil }
        let val = xml[r1.upperBound..<r2.lowerBound].trimmingCharacters(in: .whitespacesAndNewlines)
        return val.isEmpty ? nil : val
    }

    /// Native Apple UPnP XML descriptor prober over URLSession (100% App-Store-safe local network HTTP,
    /// works on physical iPhone/iPad even when raw SSDP multicast is blocked or VPN is active!).
    private nonisolated static func discoverAppleNativeUpnp(knownIps: [String], wifiIp: String?) async -> UpnpScanResult {
        let t0 = Date()
        var targets = knownIps
        if targets.isEmpty, let wip = wifiIp {
            let parts = wip.split(separator: ".")
            if parts.count == 4 {
                targets.append("\(parts[0]).\(parts[1]).\(parts[2]).1")
            }
        }
        guard !targets.isEmpty else { return UpnpScanResult(scan_ms: 0, devices: []) }

        let cfg = URLSessionConfiguration.ephemeral
        cfg.timeoutIntervalForRequest = 0.75
        cfg.timeoutIntervalForResource = 1.2
        let session = URLSession(configuration: cfg)
        let endpoints: [(Int, String)] = [
            (1400, "/xml/device_description.xml"), // Sonos
            (8008, "/ssdp/device-desc.xml"),       // Chromecast / Google TV
            (8060, "/"),                           // Roku ECP
            (49152, "/rootDesc.xml"),              // Routers / MiniUPnP
            (5000, "/rootDesc.xml"),               // Synology / NAS
            (80, "/description.xml"),              // Philips Hue / Smart Bridges
            (8200, "/rootDesc.xml"),               // MiniDLNA
            (52235, "/dmr/SamsungMRDesc.xml"),     // Samsung Smart TV
        ]

        let found: [UpnpDevice] = await withTaskGroup(of: UpnpDevice?.self) { group in
            for ip in targets.prefix(20) {
                for (port, path) in endpoints {
                    group.addTask {
                        guard let url = URL(string: "http://\(ip):\(port)\(path)") else { return nil }
                        guard let (data, resp) = try? await session.data(from: url),
                              let http = resp as? HTTPURLResponse,
                              (200...299).contains(http.statusCode),
                              let xml = String(data: data, encoding: .utf8),
                              (xml.contains("<friendlyName>") || xml.contains("<deviceType>") || xml.contains("<friendly-device-name>")) else {
                            return nil
                        }
                        let friendly = extractXmlTag(xml, tag: "friendlyName")
                            ?? extractXmlTag(xml, tag: "friendly-device-name")
                            ?? extractXmlTag(xml, tag: "modelName")
                            ?? "UPnP Device (\(ip))"
                        return UpnpDevice(
                            ip: ip,
                            friendly_name: friendly,
                            device_type: extractXmlTag(xml, tag: "deviceType"),
                            manufacturer: extractXmlTag(xml, tag: "manufacturer"),
                            manufacturer_url: extractXmlTag(xml, tag: "manufacturerURL"),
                            model_description: extractXmlTag(xml, tag: "modelDescription"),
                            model_name: extractXmlTag(xml, tag: "modelName"),
                            model_number: extractXmlTag(xml, tag: "modelNumber"),
                            serial_number: extractXmlTag(xml, tag: "serialNumber"),
                            udn: extractXmlTag(xml, tag: "UDN") ?? "http://\(ip):\(port)\(path)",
                            location_url: url.absoluteString,
                            server: http.value(forHTTPHeaderField: "Server") ?? "UPnP / HTTP",
                            services: []
                        )
                    }
                }
            }
            var out: [UpnpDevice] = []
            for await item in group {
                if let d = item { out.append(d) }
            }
            return out
        }
        session.invalidateAndCancel()
        let ms = UInt64(max(1, Date().timeIntervalSince(t0) * 1000))
        return UpnpScanResult(scan_ms: ms, devices: found)
    }

    private nonisolated static func mergeUpnpResults(rust: UpnpScanResult?, native: UpnpScanResult) -> UpnpScanResult {
        var seen = Set<String>()
        var out: [UpnpDevice] = []
        for dev in (rust?.devices ?? []) + native.devices {
            let key = "\(dev.ip)|\(dev.friendly_name.lowercased())"
            if seen.insert(key).inserted {
                out.append(dev)
            }
        }
        out.sort { $0.ip == $1.ip ? $0.friendly_name < $1.friendly_name : $0.ip < $1.ip }
        return UpnpScanResult(scan_ms: max(rust?.scan_ms ?? 0, native.scan_ms), devices: out)
    }

    static func wmoLabel(_ code: Int) -> String {
        switch code {
        case 0: return "Clear Sky"
        case 1: return "Mainly Clear"
        case 2: return "Partly Cloudy"
        case 3: return "Overcast"
        case 45, 48: return "Fog"
        case 51...67, 80...82: return "Rain"
        case 71...77, 85, 86: return "Snow"
        case 95...99: return "Thunderstorm"
        default: return "Cloudy"
        }
    }
}

#if !os(watchOS)
/// Native Apple Bonjour browser for `_ostatmenus._tcp` peers on the local network.
private final class PeerBonjourBrowser: NSObject, NetServiceBrowserDelegate, NetServiceDelegate {
    private let browser = NetServiceBrowser()
    private var services: [NetService] = []
    private var resolved: [String: DiscoveredBonjourPeer] = [:]
    private let onUpdate: ([DiscoveredBonjourPeer]) -> Void

    init(onUpdate: @escaping ([DiscoveredBonjourPeer]) -> Void) {
        self.onUpdate = onUpdate
        super.init()
        browser.delegate = self
    }

    func start() {
        services.removeAll()
        resolved.removeAll()
        browser.searchForServices(ofType: "_ostatmenus._tcp.", inDomain: "local.")
    }

    func stop() {
        browser.stop()
        for s in services {
            s.stop()
            s.delegate = nil
        }
        services.removeAll()
    }

    func netServiceBrowser(_ browser: NetServiceBrowser, didFind service: NetService, moreComing: Bool) {
        services.append(service)
        service.delegate = self
        service.resolve(withTimeout: 4.0)
    }

    func netServiceBrowser(_ browser: NetServiceBrowser, didRemove service: NetService, moreComing: Bool) {
        resolved.removeValue(forKey: service.name)
        emit()
    }

    func netServiceDidResolveAddress(_ sender: NetService) {
        var txtMap: [String: String] = [:]
        if let txtData = sender.txtRecordData() {
            let dict = NetService.dictionary(fromTXTRecord: txtData)
            for (k, v) in dict {
                if let s = String(data: v, encoding: .utf8) {
                    txtMap[k] = s
                }
            }
        }
        let ip = extractIPv4(from: sender.addresses) ?? sender.hostName?.trimmingCharacters(in: CharacterSet(charactersIn: ".")) ?? ""
        guard !ip.isEmpty, sender.port > 0 else { return }
        let peer = DiscoveredBonjourPeer(
            id: txtMap["id"] ?? sender.name,
            name: txtMap["name"] ?? sender.name,
            host: ip,
            port: UInt16(sender.port),
            os: txtMap["os"] ?? "macos",
            arch: txtMap["arch"] ?? "arm64",
            fingerprint: txtMap["fp"] ?? ""
        )
        resolved[sender.name] = peer
        emit()
    }

    private func emit() {
        let sorted = resolved.values.sorted { $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending }
        onUpdate(sorted)
    }

    private func extractIPv4(from addresses: [Data]?) -> String? {
        guard let addresses else { return nil }
        for data in addresses {
            let ip: String? = data.withUnsafeBytes { raw in
                guard let base = raw.baseAddress else { return nil }
                let sa = base.assumingMemoryBound(to: sockaddr.self)
                if sa.pointee.sa_family == sa_family_t(AF_INET) {
                    var addrIn = base.assumingMemoryBound(to: sockaddr_in.self).pointee
                    var buf = [CChar](repeating: 0, count: Int(INET_ADDRSTRLEN))
                    if inet_ntop(AF_INET, &addrIn.sin_addr, &buf, socklen_t(INET_ADDRSTRLEN)) != nil {
                        return String(cString: buf)
                    }
                }
                return nil
            }
            if let ip, !ip.isEmpty { return ip }
        }
        return nil
    }
}
#endif
