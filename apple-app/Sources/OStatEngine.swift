import Combine
import Foundation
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
    @Published var editionName: String = "Power"
    @Published var isPowerEdition: Bool = true

    // Strictly on-demand Open Ports & Locked Files inspector (never runs in background timer!)
    @Published var inspector: InspectorSnapshot? = nil
    @Published var isInspecting: Bool = false

    // Lightweight cached Gross Storage Breakdown & strictly on-demand Storage Treemap
    @Published var storageBreakdown: StorageBreakdown? = nil
    @Published var spaceMap: SpaceMapSnapshot? = nil
    @Published var isScanningSpace: Bool = false
    @Published var spaceNavStack: [String] = []
    private var scopedSecurityURL: URL? = nil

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
        #elseif canImport(UIKit)
        #if !os(visionOS) && !os(tvOS)
        UIDevice.current.isBatteryMonitoringEnabled = true
        #endif
        deviceName = UIDevice.current.name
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
        if let ePtr = ostat_mobile_edition_json() {
            defer { ostat_mobile_free_string(ePtr) }
            if let data = String(cString: ePtr).data(using: .utf8),
               let info = try? JSONDecoder().decode(EditionInfo.self, from: data) {
                editionName = info.edition
                isPowerEdition = info.is_power
            }
        }
    }

    func sampleNow() {
        updateAppleSystemState()
        guard let rawPtr = ostat_mobile_sample_json() else { return }
        defer { ostat_mobile_free_string(rawPtr) }
        let jsonStr = String(cString: rawPtr)
        guard let data = jsonStr.data(using: .utf8),
              let decoded = try? JSONDecoder().decode(OStatPayload.self, from: data) else {
            return
        }
        self.snapshot = decoded.snapshot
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
            let decoded: SpaceMapSnapshot? = {
                let rawPtr: UnsafeMutablePointer<CChar>? = target.withCString { cstr in
                    ostat_mobile_space_map_json(cstr)
                }
                guard let rawPtr else { return nil }
                defer { ostat_mobile_free_string(rawPtr) }
                guard let data = String(cString: rawPtr).data(using: .utf8) else { return nil }
                return try? JSONDecoder().decode(SpaceMapSnapshot.self, from: data)
            }()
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
