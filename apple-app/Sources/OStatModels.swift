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
    let processes: ProcessStats?
    let insights: SystemInsights?
}

struct ProcessEntry: Decodable, Identifiable {
    var id: String { "\(pid)-\(name)" }
    let pid: Int32
    let name: String
    let cpu_pct: Double
    let memory_bytes: UInt64
    let disk_read_bytes_per_sec: Double
    let disk_write_bytes_per_sec: Double
    let idle_wakeups_per_sec: Double
    let threads: UInt32
    let user: String?
    let state: String?
    let cpu_time_secs: Double?
    let virtual_bytes: UInt64?
    let arch: String?
    let ppid: Int32?
}

struct ProcessStats: Decodable {
    let total_processes: Int
    let total_threads: Int
    let top_cpu: [ProcessEntry]
    let top_memory: [ProcessEntry]
    let top_disk: [ProcessEntry]
    let top_energy: [ProcessEntry]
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

struct SmartDriveInfo: Decodable, Identifiable {
    var id: String { "\(model)-\(protocolName)" }
    let model: String
    let protocolName: String
    let smart_capable: Bool
    let status: String
    let health_pct: Double?
    let percentage_used: UInt8?
    let available_spare_pct: UInt8?
    let temperature_c: Double?
    let power_on_hours: UInt64?
    let power_cycles: UInt64?
    let data_read_bytes: UInt64?
    let data_written_bytes: UInt64?
    let media_errors: UInt64?
    let firmware: String?
    let capability_note: String?

    enum CodingKeys: String, CodingKey {
        case model, smart_capable, status, health_pct, percentage_used, available_spare_pct
        case temperature_c, power_on_hours, power_cycles, data_read_bytes, data_written_bytes
        case media_errors, firmware, capability_note
        case protocolName = "protocol"
    }
}

struct DiskStats: Decodable {
    let volumes: [DiskVolume]
    let smart_drives: [SmartDriveInfo]?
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

struct VpnInfo: Decodable {
    let active: Bool
    let interface: String?
    let protocolName: String?
    let ipv4: String?
    let ipv6: String?

    enum CodingKeys: String, CodingKey {
        case active, interface, ipv4, ipv6
        case protocolName = "protocol"
    }
}

struct NetworkStats: Decodable {
    let primary_interface: String?
    let total_rx_bytes_per_sec: Double
    let total_tx_bytes_per_sec: Double
    let interfaces: [NetworkInterface]
    let vpn: VpnInfo?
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
    let cycle_count: Int64?
    let health_pct: Double?
    let design_capacity_mah: Int64?
    let max_capacity_mah: Int64?
    let current_capacity_mah: Int64?
    let voltage_v: Double?
    let amperage_a: Double?
    let power_watts: Double?
    let temperature_c: Double?
}

struct EditionInfo: Decodable {
    let edition: String
    let is_power: Bool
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

// MARK: - On-Demand Open Ports & Locked Files Inspector (Sankey Flows)

struct OpenPortEntry: Decodable, Identifiable {
    var id: String { "\(pid)-\(protocolName)-\(local_addr)-\(port)-\(state)" }
    let pid: Int32
    let process: String
    let protocolName: String
    let local_addr: String
    let port: UInt16
    let remote_addr: String?
    let state: String

    enum CodingKeys: String, CodingKey {
        case pid, process, local_addr, port, remote_addr, state
        case protocolName = "protocol"
    }
}

struct LockedFileEntry: Decodable, Identifiable {
    var id: String { "\(pid)-\(path)" }
    let pid: Int32
    let process: String
    let path: String
    let short_name: String
    let category: String
    let access: String
    let is_locked: Bool
}

struct SankeyFlow: Decodable, Identifiable {
    var id: String { "\(source)->\(target)-\(tag)" }
    let source: String
    let target: String
    let weight: UInt32
    let tag: String
}

struct InspectorSnapshot: Decodable {
    let scan_ms: UInt64
    let total_listening_ports: Int
    let total_active_ports: Int
    let total_locked_files: Int
    let total_open_write_files: Int
    let ports: [OpenPortEntry]
    let files: [LockedFileEntry]
    let port_flows: [SankeyFlow]
    let file_flows: [SankeyFlow]
    let host_flows: [SankeyFlow]?
}

// MARK: - Gross Storage Breakdown & On-Demand Storage Treemap

struct StorageCategory: Decodable, Identifiable {
    var id: String { label }
    let label: String
    let bytes: UInt64
    let pct: Double
}

struct StorageBreakdown: Decodable {
    let volume_name: String
    let total_bytes: UInt64
    let used_bytes: UInt64
    let free_bytes: UInt64
    let categories: [StorageCategory]
    let estimated: Bool
}

struct TreemapRect: Decodable, Identifiable {
    var id: String { "\(path)-\(bytes)" }
    let x: Double
    let y: Double
    let w: Double
    let h: Double
    let name: String
    let path: String
    let bytes: UInt64
    let pct: Double
    let category: String
    let is_dir: Bool
}

struct SpaceItem: Decodable, Identifiable {
    var id: String { "\(path)-\(bytes)" }
    let name: String
    let path: String
    let bytes: UInt64
    let pct: Double
    let category: String
    let is_dir: Bool
}

struct SpaceMapSnapshot: Decodable {
    let root_path: String
    let scan_ms: UInt64
    let total_bytes: UInt64
    let total_files: Int
    let total_dirs: Int
    let truncated: Bool
    let breakdown: StorageBreakdown
    let categories: [StorageCategory]
    let rects: [TreemapRect]
    let largest_items: [SpaceItem]
}

// MARK: - Network Analyzer Models (Info, MAC/OUI, IP Calc, LAN/Bonjour/UPnP, Tools, Speed)

struct NetConnectionInfo: Decodable {
    var default_gateway_v4: String?
    var dns_servers_v4: [String]
    var external_ipv4: String?
    var default_gateway_v6: String?
    var dns_servers_v6: [String]
    var external_ipv6: String?
    var http_proxy: String?
}

struct NetWifiAnalyzerInfo: Decodable {
    var connected: Bool
    var interface: String
    var ssid: String?
    var bssid: String?
    var vendor: String?
    var security_type: String?
    var ipv4: String?
    var subnet_mask: String?
    var ipv6_addresses: [String]
    var rx_since_boot_bytes: UInt64
    var tx_since_boot_bytes: UInt64
}

struct NetCellularAnalyzerInfo: Decodable {
    var connected: Bool
    var interface: String
    var network_type: String?
    var ipv4: String?
    var subnet_mask: String?
    var ipv6_addresses: [String]
    var rx_since_boot_bytes: UInt64
    var tx_since_boot_bytes: UInt64
}

struct NetDetailedInterfaceInfo: Decodable, Identifiable {
    var id: String { name }
    let name: String
    let kind: String
    let is_up: Bool
    let mac: String?
    let vendor: String?
    let ipv4: String?
    let subnet_mask: String?
    let ipv6_addresses: [String]
    let rx_since_boot_bytes: UInt64
    let tx_since_boot_bytes: UInt64
}

struct NetworkAnalyzerInfo: Decodable {
    var timestamp: String
    var connection: NetConnectionInfo
    var wifi: NetWifiAnalyzerInfo
    var data_sim: NetCellularAnalyzerInfo?
    var non_data_sim_type: String?
    var interfaces: [NetDetailedInterfaceInfo]
    var vpn: VpnInfo?
}

struct ExternalIpResult: Decodable {
    let ipv4: String?
    let ipv6: String?
    let elapsed_ms: UInt64
}

struct MacLookupResult: Decodable {
    let valid: Bool
    let normalized_mac: String
    let oui: String
    let vendor: String
    let registry: String
    let mac_type: String
    let is_multicast: Bool
    let administration: String
    let is_locally_administered: Bool
    let slap_quadrant: String
    let known_use: String
    let multicast_group: String
    let ipv6_link_local: String
    let base_vendor: String
}

struct SubnetSlice: Decodable, Identifiable {
    var id: String { cidr }
    let cidr: String
    let range: String
}

struct IpCalcResult: Decodable {
    let valid: Bool
    let error: String?
    let is_ipv6: Bool
    let address: String
    let prefix_len: UInt8
    let network_cidr: String
    let subnet_mask: String
    let wildcard_mask: String
    let broadcast: String
    let first_host: String
    let last_host: String
    let usable_hosts: String
    let total_addresses: String
    let address_type: String
    let registry_block: String
    let ip_class: String
    let binary_network: String
    let binary_host: String
    let hexadecimal: String
    let decimal: String
    let reverse_dns: String
    let ipv4_mapped: String
    let six_to_four: String
    let nat64: String
    let subnet_split_prefix: UInt8
    let subnet_count: String
    let subnets: [SubnetSlice]
    let supernet: String?
    let membership_result: Bool?
}

struct LanHost: Decodable, Identifiable {
    var id: String { ip }
    let ip: String
    let hostname: String?
    let mac: String?
    let vendor: String?
    let latency_ms: Double?
    let open_ports: [UInt16]
    let is_gateway: Bool
    let is_self: Bool
    let has_web: Bool?
    let has_bonjour: Bool?
}

struct LanScanResult: Decodable {
    let subnet_cidr: String
    let scan_ms: UInt64
    let hosts: [LanHost]
}

struct BonjourHostDetail: Decodable, Identifiable {
    var id: String { ip }
    let ip: String
    let hostname: String?
    let mac: String?
    let vendor: String?
    let port: UInt16?
}

struct BonjourService: Decodable, Identifiable {
    var id: String { service_type }
    let service_type: String
    let description: String
    let instances: [String]
    let host_ips: [String]
    let hosts: [BonjourHostDetail]?
}

struct BonjourScanResult: Decodable {
    let scan_ms: UInt64
    let services: [BonjourService]
}

struct UpnpDevice: Decodable, Identifiable {
    var id: String { udn ?? location_url }
    let ip: String
    let friendly_name: String
    let device_type: String?
    let manufacturer: String?
    let manufacturer_url: String?
    let model_description: String?
    let model_name: String?
    let model_number: String?
    let serial_number: String?
    let udn: String?
    let location_url: String
    let server: String?
    let services: [String]
}

struct UpnpScanResult: Decodable {
    let scan_ms: UInt64
    let devices: [UpnpDevice]
}

struct PingSample: Decodable, Identifiable {
    var id: UInt32 { seq }
    let seq: UInt32
    let latency_ms: Double?
    let ttl: UInt8?
    let bytes: UInt16?
    let status: String?
}

struct PingToolResult: Decodable {
    let host: String
    let resolved_ip: String?
    let hostname: String?
    let sent: Int
    let received: Int
    let loss_pct: Double
    let min_ms: Double?
    let avg_ms: Double?
    let max_ms: Double?
    let jitter_ms: Double?
    let median_ms: Double?
    let p95_ms: Double?
    let stddev_ms: Double?
    let last_ttl: UInt8?
    let protocolName: String?
    let payload_bytes: UInt16?
    let dont_fragment: Bool?
    let quality_grade: String?
    let samples_ms: [Double]
    let packets: [PingSample]?
    let method: String
    let running: Bool?
    let cancelled: Bool?

    enum CodingKeys: String, CodingKey {
        case host, resolved_ip, hostname, sent, received, loss_pct, min_ms, avg_ms, max_ms, jitter_ms
        case median_ms, p95_ms, stddev_ms, last_ttl, payload_bytes, dont_fragment, quality_grade
        case samples_ms, packets, method, running, cancelled
        case protocolName = "protocol"
    }
}

struct DnsRecord: Decodable, Identifiable {
    var id: String { "\(name)-\(rtype)-\(value)" }
    let name: String
    let rtype: String
    let ttl: UInt32
    let value: String
}

struct DnsLookupResult: Decodable {
    let host: String
    let server: String
    let query_ms: UInt64
    let records: [DnsRecord]
    let error: String?
}

struct ScannedPort: Decodable, Identifiable {
    var id: UInt16 { port }
    let port: UInt16
    let service: String
    let latency_ms: Double
}

struct PortScanResult: Decodable {
    let host: String
    let resolved_ip: String?
    let scanned_count: Int
    let scan_ms: UInt64
    let open_ports: [ScannedPort]
}

struct WhoisResult: Decodable {
    let query: String
    let server: String
    let elapsed_ms: UInt64
    let lines: [String]
    let error: String?
}

struct TraceHop: Decodable, Identifiable {
    var id: UInt8 { hop }
    let hop: UInt8
    let ip: String
    let hostname: String?
    let latency_ms: Double?
    let city: String?
    let region: String?
    let country: String?
    let country_code: String?
    let isp: String?
    let asn: String?
    let lat: Double?
    let lon: Double?
    let is_private: Bool?
}

struct IpGeoInfo: Decodable {
    let ip: String
    let hostname: String?
    let city: String?
    let region: String?
    let country: String?
    let country_code: String?
    let isp: String?
    let org: String?
    let asn: String?
    let timezone: String?
    let lat: Double?
    let lon: Double?
    let is_private: Bool?
    let elapsed_ms: UInt64?
    let error: String?
}

struct TracerouteResult: Decodable {
    let host: String
    let resolved_ip: String?
    let elapsed_ms: UInt64
    let hops: [TraceHop]
    let note: String?
}

struct SpeedTestResult: Decodable {
    let latency_ms: Double?
    let jitter_ms: Double?
    let download_mbps: Double?
    let upload_mbps: Double?
    let download_bytes_per_sec: Double?
    let upload_bytes_per_sec: Double?
    let download_samples_mbps: [Double]?
    let upload_samples_mbps: [Double]?
    let server: String
    let elapsed_ms: UInt64
    let error: String?
}

struct SpeedTestProgress: Decodable {
    let running: Bool
    let cancelled: Bool
    let phase: String
    let pct: Double
    let elapsed_secs: Double
    let latency_ms: Double?
    let jitter_ms: Double?
    let current_down_mbps: Double
    let current_up_mbps: Double
    let bytes_transferred: UInt64
    let download_samples_mbps: [Double]?
    let upload_samples_mbps: [Double]?
}

// MARK: - Peer Discovery & Remote Telemetry Mesh Models

struct PeerHostInfo: Decodable, Equatable {
    let id: String
    let name: String
    let os: String
    let arch: String
    let version: String
    let fingerprint: String
}

struct PairedPeerInfo: Decodable, Identifiable, Equatable {
    let id: String
    let name: String
    let os: String
    let arch: String
    let pubkey_hex: String
    let fingerprint: String
    let last_host: String
    let last_port: UInt16
    let paired_at_unix: UInt64
    let last_seen_unix: UInt64
}

struct DiscoveredBonjourPeer: Identifiable, Equatable {
    let id: String
    let name: String
    let host: String
    let port: UInt16
    let os: String
    let arch: String
    let fingerprint: String
}

struct PeerPairResponse: Decodable {
    let ok: Bool
    let peer: PairedPeerInfo?
    let error: String?
}

struct PeerHistoryPayload: Decodable {
    let cpu: [[Double]]
    let memory_pressure: [Double]
    let network: [[Double]]
    let disk_io: [[Double]]
}

struct RemotePeerStatePayload: Decodable {
    let connected: Bool
    let host: PeerHostInfo?
    let snapshot: TelemetrySnapshot?
    let history: PeerHistoryPayload?
    let latency_ms: UInt64
    let last_update_unix: UInt64
    let error: String?
}

struct PeerServerStartResponse: Decodable {
    let ok: Bool
    let port: UInt16?
    let device_id: String?
    let fingerprint: String?
    let host_hint: String?
    let name: String?
    let os: String?
    let arch: String?
    let error: String?
}

struct PeerPairingTicket: Decodable {
    let pin: String
    let expires_in_secs: UInt64
    let qr_uri: String
    let host_hint: String
    let port: UInt16
    let device_id: String
    let fingerprint: String
}

struct PeerPairingStartResponse: Decodable {
    let ok: Bool
    let ticket: PeerPairingTicket?
    let error: String?
}

struct PeerServerStatusPayload: Decodable {
    let running: Bool
    let port: UInt16
    let host_hint: String
    let active_pin: String?
    let pin_ttl_secs: UInt64
    let paired_count: Int
    let connected_count: Int
}

// MARK: - Themes & Navigation

enum OStatTheme: String, CaseIterable, Identifiable {
    case liquidGlassDark = "Calm Slate Dark"
    case liquidGlassLight = "Calm Alabaster Light"
    case midnightOled = "Midnight OLED"
    case nordFrost = "Nord Frost"
    case sunsetGlass = "Sunset Dusk"

    var id: String { rawValue }
    var isLight: Bool { self == .liquidGlassLight }

    var bgGradient: [Color] {
        switch self {
        case .liquidGlassDark:
            return [Color(red: 0.039, green: 0.043, blue: 0.055), Color(red: 0.047, green: 0.051, blue: 0.067)]
        case .liquidGlassLight:
            return [Color(red: 0.961, green: 0.961, blue: 0.969), Color(red: 0.961, green: 0.961, blue: 0.969)]
        case .midnightOled:
            return [Color.black, Color(red: 0.016, green: 0.018, blue: 0.024)]
        case .nordFrost:
            return [Color(red: 0.106, green: 0.129, blue: 0.173), Color(red: 0.122, green: 0.149, blue: 0.200)]
        case .sunsetGlass:
            return [Color(red: 0.102, green: 0.063, blue: 0.094), Color(red: 0.078, green: 0.051, blue: 0.106)]
        }
    }

    var accent: Color {
        switch self {
        case .liquidGlassDark, .midnightOled: return Color(red: 0.369, green: 0.573, blue: 0.953)
        case .liquidGlassLight: return Color(red: 0.000, green: 0.400, blue: 0.800)
        case .nordFrost: return Color(red: 0.533, green: 0.753, blue: 0.816)
        case .sunsetGlass: return Color(red: 0.910, green: 0.573, blue: 0.420)
        }
    }

    /// Quiet secondary telemetry series color (refined slate/silver — never loud hot-pink)
    var secondary: Color {
        switch self {
        case .liquidGlassLight: return Color(red: 0.451, green: 0.494, blue: 0.569)
        case .sunsetGlass: return Color(red: 0.780, green: 0.612, blue: 0.720)
        case .nordFrost: return Color(red: 0.620, green: 0.690, blue: 0.780)
        default: return Color(red: 0.565, green: 0.612, blue: 0.706)
        }
    }

    /// Calm borderless tonal card surface (refined Apple obsidian & pure paper)
    var cardFill: Color {
        switch self {
        case .liquidGlassLight: return Color.white
        case .midnightOled: return Color(red: 0.059, green: 0.063, blue: 0.078)
        case .nordFrost: return Color(red: 0.149, green: 0.180, blue: 0.239)
        case .sunsetGlass: return Color(red: 0.149, green: 0.098, blue: 0.141)
        case .liquidGlassDark: return Color(red: 0.082, green: 0.090, blue: 0.110)
        }
    }

    /// Inset tonal track & subtle pill well
    var surfaceWell: Color {
        switch self {
        case .liquidGlassLight: return Color(red: 0.925, green: 0.929, blue: 0.945)
        case .midnightOled: return Color(red: 0.102, green: 0.110, blue: 0.133)
        case .nordFrost: return Color(red: 0.196, green: 0.231, blue: 0.294)
        case .sunsetGlass: return Color(red: 0.196, green: 0.137, blue: 0.188)
        case .liquidGlassDark: return Color(red: 0.125, green: 0.137, blue: 0.165)
        }
    }

    /// Elevated chip / pill resting surface (zero white-alpha Light mode washout)
    var surfaceChip: Color {
        switch self {
        case .liquidGlassLight: return Color(red: 0.910, green: 0.918, blue: 0.937)
        case .midnightOled: return Color(red: 0.118, green: 0.125, blue: 0.153)
        case .nordFrost: return Color(red: 0.204, green: 0.243, blue: 0.310)
        case .sunsetGlass: return Color(red: 0.212, green: 0.145, blue: 0.204)
        case .liquidGlassDark: return Color(red: 0.145, green: 0.157, blue: 0.188)
        }
    }

    var cardBorder: Color {
        isLight ? Color.black.opacity(0.05) : Color.white.opacity(0.06)
    }

    var primaryText: Color {
        isLight ? Color(red: 0.114, green: 0.114, blue: 0.122) : Color(red: 0.961, green: 0.961, blue: 0.969)
    }

    var secondaryText: Color {
        isLight ? Color(red: 0.431, green: 0.431, blue: 0.451) : Color(red: 0.557, green: 0.573, blue: 0.620)
    }

    var positive: Color {
        isLight ? Color(red: 0.157, green: 0.569, blue: 0.365) : Color(red: 0.302, green: 0.765, blue: 0.541)
    }

    var warning: Color {
        isLight ? Color(red: 0.749, green: 0.490, blue: 0.071) : Color(red: 0.898, green: 0.663, blue: 0.235)
    }

    var critical: Color {
        isLight ? Color(red: 0.800, green: 0.220, blue: 0.267) : Color(red: 0.898, green: 0.420, blue: 0.435)
    }

    var info: Color {
        isLight ? Color(red: 0.000, green: 0.447, blue: 0.745) : Color(red: 0.380, green: 0.690, blue: 0.902)
    }
}

/// Consolidated 5 calm top-level Apple navigation hubs (conforms to HIG 2–5 tab rule).
enum AppleHub: String, CaseIterable, Identifiable {
    case overview = "Overview"
    case system = "System"
    case storage = "Storage"
    case network = "Network"
    case sky = "Sky"

    var id: String { rawValue }

    var symbol: String {
        switch self {
        case .overview: return "square.grid.2x2"
        case .system: return "cpu"
        case .storage: return "internaldrive"
        case .network: return "wifi"
        case .sky: return "sun.max"
        }
    }

    static func route(from module: OStatModule) -> (hub: AppleHub, subIndex: Int, isSettings: Bool) {
        switch module {
        case .overview: return (.overview, 0, false)
        case .cpu: return (.system, 0, false)
        case .memory: return (.system, 1, false)
        case .thermal: return (.system, 2, false)
        case .power: return (.system, 3, false)
        case .storage: return (.storage, 0, false)
        case .network: return (.network, 0, false)
        case .weather: return (.sky, 0, false)
        case .astronomy, .time: return (.sky, 1, false)
        case .settings: return (.overview, 0, true)
        }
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

// MARK: - Netflix "First 5 Minutes" (60s) Triage Playbook Models

struct TriageMetric: Decodable, Identifiable {
    var id: String { "\(key)-\(value)" }
    let key: String
    let value: String
}

struct TriageCheck: Decodable, Identifiable {
    var id: Int { step }
    let step: Int
    let command: String
    let title: String
    let status: String // "OK" | "WARN" | "CRIT" | "LIMITED"
    let headline: String
    let metrics: [TriageMetric]
    let insight: String
    let scope_note: String?
}

struct FirstFiveMinutesReport: Decodable {
    let elapsed_ms: UInt64
    let platform: String
    let overall_status: String // "Healthy" | "Elevated" | "Critical"
    let health_score: Int
    let primary_bottleneck: String
    let summary: String
    let checks: [TriageCheck]
    let next_actions: [String]
}

// MARK: - Disk Speed Test Models

struct DiskBenchProgress: Decodable {
    let running: Bool
    let phase: String
    let pct: Double
    let current_write_mb_s: Double
    let current_read_mb_s: Double
    let target_path: String
    let mode: String
}

struct VideoFormatVerdict: Decodable, Identifiable {
    var id: String { label }
    let label: String
    let req_mb_s: Double
    let write_ok: Bool
    let read_ok: Bool
}

struct DiskBenchResult: Decodable {
    let target_path: String
    let resolved_dir: String
    let mode: String
    let size_mb: Int
    let block_kb: Int
    let direct_io: Bool
    let cache_bypass_active: Bool
    let write_mb_s: Double
    let read_mb_s: Double
    let write_iops: Double
    let read_iops: Double
    let write_latency_ms: Double
    let read_latency_ms: Double
    let p95_latency_ms: Double
    let elapsed_ms: UInt64
    let grade: String
    let summary: String
    let formats: [VideoFormatVerdict]
    let cancelled: Bool
    let error: String?
}

// MARK: - System Performance Benchmark Models (CPU Single/Multi, Memory, GPU Compute)

struct SysBenchProgress: Decodable {
    let running: Bool
    let cancelled: Bool
    let phase: String
    let subtest: String
    let pct: Double
    let elapsed_secs: Double
    let single_core_score: Int?
    let multi_core_score: Int?
    let memory_score: Int?
    let gpu_score: Int?
    let memory_bandwidth_gb_s: Double?
    let gpu_gflops: Double?
}

struct SysBenchSubtest: Decodable, Identifiable {
    var id: String { "\(category)-\(name)" }
    let category: String
    let name: String
    let score: Int
    let metric_value: Double
    let metric_unit: String
    let elapsed_ms: UInt64
}

struct SysBenchHistoryEntry: Codable, Identifiable {
    var id: String { "\(timestamp_utc)-\(composite_score)" }
    let timestamp_utc: String
    let single_core_score: Int
    let multi_core_score: Int
    let memory_score: Int
    let gpu_score: Int
    let gpu_gflops: Double
    let composite_score: Int
    let grade: String
    let gpu_backend: String
}

struct SysBenchResult: Decodable {
    let single_core_score: Int
    let multi_core_score: Int
    let scaling_ratio: Double
    let memory_score: Int
    let memory_bandwidth_gb_s: Double
    let memory_latency_ns: Double
    let gpu_score: Int
    let gpu_gflops: Double
    let gpu_backend: String
    let composite_score: Int
    let grade: String
    let logical_cores: Int
    let arch: String
    let os: String
    let elapsed_ms: UInt64
    let cancelled: Bool
    let subtests: [SysBenchSubtest]
    let previous_composite: Int?
    let delta_pct: Double?
    let history: [SysBenchHistoryEntry]?
}

struct Iperf3Progress: Decodable {
    let running: Bool
    let phase: String
    let pct: Double
    let host: String
    let latency_ms: Double?
    let current_mbps: Double
    let download_mbps: Double?
    let upload_mbps: Double?
    let download_samples_mbps: [Double]
    let upload_samples_mbps: [Double]
    let bytes_transferred: UInt64
}

struct Iperf3Result: Decodable {
    let host: String
    let port: Int
    let direction: String
    let parallel: Int
    let duration_secs: Double
    let latency_ms: Double?
    let mbps: Double
    let download_mbps: Double?
    let upload_mbps: Double?
    let download_bytes_per_sec: Double
    let upload_bytes_per_sec: Double
    let bytes_transferred: UInt64
    let intervals_mbps: [Double]
    let download_samples_mbps: [Double]
    let upload_samples_mbps: [Double]
    let server_version: String?
    let grade: String
    let summary: String
    let cancelled: Bool?
    let error: String?
}

struct Iperf3ServerStatus: Decodable {
    let running: Bool
    let port: Int
    let bind_addr: String
    let sessions_served: UInt64
    let error: String?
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
            let v = Int((c * 9.0 / 5.0 + 32.0).rounded())
            return "\(v == 0 ? 0 : v)°F"
        }
        let v = Int(c.rounded())
        return "\(v == 0 ? 0 : v)°C"
    }
}
