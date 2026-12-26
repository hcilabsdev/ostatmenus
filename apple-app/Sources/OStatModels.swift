import Foundation
import SwiftUI

// MARK: - Rust Telemetry JSON Models

struct OStatPayload: Decodable {
    let snapshot: TelemetrySnapshot
    let history: TelemetryHistoryPayload
}

struct TelemetryHistoryPayload: Decodable {
    let cpu: [[Double]]
    let gpu: [Double]
    let memory_pct: [Double]
    let memory_pressure: [Double]
    let disk_io: [[Double]]
    let network: [[Double]]
    let cpu_temp_c: [Double]
    let battery_pct: [Double]
}

struct TelemetrySnapshot: Decodable {
    let timestamp: String
    let cpu: CpuStats
    let gpu: GpuStats
    let memory: MemoryStats
    let disks: DiskStats
    let network: NetworkStats
    let sensors: SensorStats
    let battery: BatteryStats
    let weather: WeatherStats
    let astronomy: AstronomyInfo
    let insights: SystemInsights?
}

struct InsightItem: Decodable, Identifiable {
    var id: String { "\(category)-\(title)" }
    let severity: String
    let category: String
    let title: String
    let detail: String
}

struct SystemInsights: Decodable {
    let health_score: Int
    let grade: String
    let bottleneck: String
    let summary: String
    let findings: [InsightItem]
}

struct CoreUsage: Decodable, Identifiable {
    var id: Int { index }
    let index: Int
    let is_efficiency: Bool
    let user_pct: Double
    let system_pct: Double
    let nice_pct: Double
    let idle_pct: Double
    let total_pct: Double
}

struct CpuStats: Decodable {
    let brand: String
    let model_id: String
    let physical_cores: Int
    let logical_cores: Int
    let performance_cores: Int
    let efficiency_cores: Int
    let user_pct: Double
    let system_pct: Double
    let idle_pct: Double
    let total_pct: Double
    let cores: [CoreUsage]
    let load_1m: Double
    let load_5m: Double
    let load_15m: Double
    let uptime_secs: UInt64
    let frequency_mhz: Double?
}

struct GpuDevice: Decodable {
    let name: String
    let device_utilization_pct: Double
    let in_use_memory_bytes: UInt64
    let alloc_memory_bytes: UInt64
}

struct GpuStats: Decodable {
    let devices: [GpuDevice]
    let primary_utilization_pct: Double
}

struct MemoryStats: Decodable {
    let total_bytes: UInt64
    let used_bytes: UInt64
    let app_bytes: UInt64
    let wired_bytes: UInt64
    let compressed_bytes: UInt64
    let cached_files_bytes: UInt64
    let free_bytes: UInt64
    let used_pct: Double
    let pressure_pct: Double
    let pressure_level: String
    let pageins_per_sec: Double
    let pageouts_per_sec: Double
}

struct DiskVolume: Decodable, Identifiable {
    var id: String { mount_point }
    let name: String
    let mount_point: String
    let fs_type: String
    let total_bytes: UInt64
    let used_bytes: UInt64
    let free_bytes: UInt64
    let used_pct: Double
}

struct DiskStats: Decodable {
    let volumes: [DiskVolume]
}

struct NetworkInterface: Decodable, Identifiable {
    var id: String { name }
    let name: String
    let is_primary: Bool
    let is_up: Bool
    let ipv4: String?
    let ipv6: String?
    let rx_bytes_per_sec: Double
    let tx_bytes_per_sec: Double
    let total_rx_bytes: UInt64
    let total_tx_bytes: UInt64
}

struct NetworkStats: Decodable {
    let primary_interface: String?
    let total_rx_bytes_per_sec: Double
    let total_tx_bytes_per_sec: Double
    let interfaces: [NetworkInterface]
}

struct SensorReading: Decodable, Identifiable {
    var id: String { key }
    let key: String
    let label: String
    let value: Double
}

struct SensorStats: Decodable {
    let temperatures: [SensorReading]
    let cpu_temp_c: Double?
}

struct BatteryStats: Decodable {
    let present: Bool
    let percentage: Double
    let is_charging: Bool
    let external_connected: Bool
    let power_source: String
    let low_power_mode: Bool
}

struct WeatherStats: Decodable {
    let available: Bool
    let location_name: String
    let temp_c: Double
    let condition: String
}

struct AstronomyInfo: Decodable {
    let moon_phase: Double
    let moon_phase_name: String
    let moon_illumination_pct: Double
    let sunrise: String?
    let sunset: String?
    let daylight_mins: Int64?
    let golden_hour_evening: String?
}

struct LiveWeatherData {
    var location: String = "Local"
    var tempC: Double = 0
    var feelsLikeC: Double = 0
    var condition: String = "Loading..."
    var humidity: Int = 0
    var windKmh: Double = 0
    var highC: Double = 0
    var lowC: Double = 0
    var isDay: Bool = true
    var wmoCode: Int = 0
    var available: Bool = false
    var hourly: [(String, Double, Int)] = []
    var daily: [(String, Double, Double, Int)] = []
}

// MARK: - Themes & Navigation

enum OStatTheme: String, CaseIterable, Identifiable {
    case liquidGlassDark = "Liquid Glass Dark"
    case liquidGlassLight = "Liquid Glass Light"
    case midnightOled = "Midnight OLED"
    case nordFrost = "Nord Frost"
    case sunsetGlass = "Sunset Glass"

    var id: String { rawValue }
    var isLight: Bool { self == .liquidGlassLight }

    var bgGradient: [Color] {
        switch self {
        case .liquidGlassDark:
            return [Color(red: 0.05, green: 0.07, blue: 0.14), Color(red: 0.09, green: 0.06, blue: 0.16)]
        case .liquidGlassLight:
            return [Color(red: 0.89, green: 0.93, blue: 0.99), Color(red: 0.94, green: 0.95, blue: 0.99)]
        case .midnightOled:
            return [Color(red: 0.01, green: 0.01, blue: 0.03), Color(red: 0.03, green: 0.04, blue: 0.07)]
        case .nordFrost:
            return [Color(red: 0.11, green: 0.15, blue: 0.21), Color(red: 0.15, green: 0.20, blue: 0.27)]
        case .sunsetGlass:
            return [Color(red: 0.15, green: 0.06, blue: 0.13), Color(red: 0.08, green: 0.05, blue: 0.16)]
        }
    }

    var accent: Color {
        switch self {
        case .liquidGlassDark, .midnightOled: return Color(red: 0.40, green: 0.56, blue: 1.0)
        case .liquidGlassLight: return Color(red: 0.16, green: 0.42, blue: 0.92)
        case .nordFrost: return Color(red: 0.53, green: 0.75, blue: 0.82)
        case .sunsetGlass: return Color(red: 0.98, green: 0.56, blue: 0.36)
        }
    }

    var secondary: Color {
        switch self {
        case .sunsetGlass: return Color(red: 0.96, green: 0.36, blue: 0.58)
        case .nordFrost: return Color(red: 0.75, green: 0.38, blue: 0.42)
        default: return Color(red: 0.92, green: 0.40, blue: 0.62)
        }
    }

    var cardFill: Color {
        isLight ? Color.white.opacity(0.62) : Color(red: 0.09, green: 0.11, blue: 0.19).opacity(0.56)
    }

    var cardBorder: Color {
        isLight ? Color.white.opacity(0.85) : Color.white.opacity(0.18)
    }

    var primaryText: Color {
        isLight ? Color(red: 0.08, green: 0.10, blue: 0.16) : Color.white
    }

    var secondaryText: Color {
        isLight ? Color(red: 0.32, green: 0.38, blue: 0.48) : Color(red: 0.76, green: 0.82, blue: 0.94)
    }
}

enum OStatModule: String, CaseIterable, Identifiable {
    case overview = "Overview"
    case cpu = "CPU & GPU"
    case memory = "Memory"
    case storage = "Storage"
    case network = "Network"
    case thermal = "Thermal"
    case power = "Power"
    case weather = "Weather"
    case astronomy = "Astronomy"
    case time = "Time"
    case settings = "Settings"

    var id: String { rawValue }

    var symbol: String {
        switch self {
        case .overview: return "square.grid.2x2.fill"
        case .cpu: return "cpu.fill"
        case .memory: return "memorychip.fill"
        case .storage: return "internaldrive.fill"
        case .network: return "arrow.up.arrow.down.circle.fill"
        case .thermal: return "thermometer.medium"
        case .power: return "bolt.fill"
        case .weather: return "cloud.sun.fill"
        case .astronomy: return "moon.stars.fill"
        case .time: return "clock.fill"
        case .settings: return "slider.horizontal.3"
        }
    }
}

enum HistoryWindow: String, CaseIterable, Identifiable {
    case live = "Live"
    case oneHour = "1h"
    case day = "24h"
    case week = "7d"
    case month = "30d"

    var id: String { rawValue }
}

// MARK: - Format Helpers

enum OStatFmt {
    static func bytes(_ b: UInt64) -> String {
        let d = Double(b)
        if d >= 1e12 { return String(format: "%.2f TB", d / 1e12) }
        if d >= 1e9 { return String(format: "%.2f GB", d / 1e9) }
        if d >= 1e6 { return String(format: "%.1f MB", d / 1e6) }
        if d >= 1e3 { return String(format: "%.0f KB", d / 1e3) }
        return "\(b) B"
    }

    static func rate(_ bps: Double) -> String {
        if bps >= 1e9 { return String(format: "%.1f GB/s", bps / 1e9) }
        if bps >= 1e6 { return String(format: "%.1f MB/s", bps / 1e6) }
        if bps >= 1e3 { return String(format: "%.0f KB/s", bps / 1e3) }
        return String(format: "%.0f B/s", bps)
    }

    static func uptime(_ secs: UInt64) -> String {
        let d = secs / 86400
        let h = (secs % 86400) / 3600
        let m = (secs % 3600) / 60
        if d > 0 { return "\(d)d \(h)h \(m)m" }
        if h > 0 { return "\(h)h \(m)m" }
        return "\(m)m \(secs % 60)s"
    }

    static func temp(_ c: Double, fahrenheit: Bool) -> String {
        if fahrenheit {
            return String(format: "%.0f°F", c * 9.0 / 5.0 + 32.0)
        }
        return String(format: "%.0f°C", c)
    }
}
