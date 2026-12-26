import Darwin
import SwiftUI
import UIKit
import WidgetKit

// MARK: - Live iOS / iPadOS Hardware Telemetry Sampler

struct HomeWidgetEntry: TimelineEntry {
    let date: Date
    let cpuPct: Double
    let memPct: Double
    let memUsedGb: Double
    let memTotalGb: Double
    let diskPct: Double
    let diskFreeGb: Double
    let diskTotalGb: Double
    let batPct: Double
    let charging: Bool
    let thermalLabel: String
    let uptimeHours: Double
    let cpuCores: Int

    static let sample = HomeWidgetEntry(
        date: Date(),
        cpuPct: 19,
        memPct: 54,
        memUsedGb: 8.6,
        memTotalGb: 16.0,
        diskPct: 48,
        diskFreeGb: 512.0,
        diskTotalGb: 1000.0,
        batPct: 87,
        charging: false,
        thermalLabel: "Nominal",
        uptimeHours: 18.4,
        cpuCores: 10
    )
}

enum HomeTelemetrySampler {
    private struct CpuTicks {
        let active: UInt64
        let total: UInt64
    }

    private static func readCpuTicks() -> CpuTicks? {
        var numCPUs: natural_t = 0
        var cpuInfo: processor_info_array_t?
        var numCpuInfo: mach_msg_type_number_t = 0

        let kr = host_processor_info(
            mach_host_self(),
            PROCESSOR_CPU_LOAD_INFO,
            &numCPUs,
            &cpuInfo,
            &numCpuInfo
        )
        guard kr == KERN_SUCCESS, let info = cpuInfo else { return nil }
        defer {
            let size = vm_size_t(numCpuInfo) * vm_size_t(MemoryLayout<integer_t>.stride)
            vm_deallocate(mach_task_self_, vm_address_t(UInt(bitPattern: info)), size)
        }

        var user: UInt64 = 0
        var system: UInt64 = 0
        var nice: UInt64 = 0
        var idle: UInt64 = 0

        let count = Int(numCPUs)
        let stride = Int(CPU_STATE_MAX)
        for i in 0..<count {
            let base = i * stride
            user &+= UInt64(bitPattern: Int64(info[base + Int(CPU_STATE_USER)]))
            system &+= UInt64(bitPattern: Int64(info[base + Int(CPU_STATE_SYSTEM)]))
            nice &+= UInt64(bitPattern: Int64(info[base + Int(CPU_STATE_NICE)]))
            idle &+= UInt64(bitPattern: Int64(info[base + Int(CPU_STATE_IDLE)]))
        }
        let active = user &+ system &+ nice
        return CpuTicks(active: active, total: active &+ idle)
    }

    private static func sampleCpuPct(deltaUs: useconds_t) -> Double {
        guard let t1 = readCpuTicks() else { return 0 }
        if deltaUs > 0 {
            usleep(deltaUs)
            if let t2 = readCpuTicks() {
                let dActive = t2.active >= t1.active ? (t2.active - t1.active) : 0
                let dTotal = t2.total >= t1.total ? (t2.total - t1.total) : 0
                if dTotal > 0 {
                    return min(100, max(0, (Double(dActive) / Double(dTotal)) * 100.0))
                }
            }
        }
        guard t1.total > 0 else { return 0 }
        return min(100, max(0, (Double(t1.active) / Double(t1.total)) * 100.0))
    }

    private static func sampleMemory() -> (pct: Double, usedGb: Double, totalGb: Double) {
        var vmStats = vm_statistics64()
        var count = mach_msg_type_number_t(MemoryLayout<vm_statistics64_data_t>.stride / MemoryLayout<integer_t>.stride)
        let kr: kern_return_t = withUnsafeMutablePointer(to: &vmStats) { ptr in
            ptr.withMemoryRebound(to: integer_t.self, capacity: Int(count)) { intPtr in
                host_statistics64(mach_host_self(), HOST_VM_INFO64, intPtr, &count)
            }
        }
        let totalBytes = Double(ProcessInfo.processInfo.physicalMemory)
        let totalGb = totalBytes / 1_073_741_824.0
        guard kr == KERN_SUCCESS, totalBytes > 0 else { return (0, 0, totalGb) }

        var pageSize: vm_size_t = 0
        host_page_size(mach_host_self(), &pageSize)
        let ps = Double(pageSize > 0 ? pageSize : 16384)
        let usedBytes = (Double(vmStats.active_count) + Double(vmStats.wire_count) + Double(vmStats.compressor_page_count)) * ps
        let pct = min(100, max(0, (usedBytes / totalBytes) * 100.0))
        return (pct, usedBytes / 1_073_741_824.0, totalGb)
    }

    private static func sampleDisk() -> (pct: Double, freeGb: Double, totalGb: Double) {
        guard let attrs = try? FileManager.default.attributesOfFileSystem(forPath: NSHomeDirectory()),
              let total = (attrs[.systemSize] as? NSNumber)?.doubleValue,
              let free = (attrs[.systemFreeSize] as? NSNumber)?.doubleValue,
              total > 0
        else { return (0, 0, 0) }
        let pct = min(100, max(0, ((total - free) / total) * 100.0))
        return (pct, free / 1_000_000_000.0, total / 1_000_000_000.0)
    }

    private static func sampleBattery() -> (pct: Double, charging: Bool) {
        let dev = UIDevice.current
        dev.isBatteryMonitoringEnabled = true
        let level = dev.batteryLevel
        let pct = level >= 0 ? min(100, max(0, Double(level) * 100.0)) : 100
        let charging = dev.batteryState == .charging || dev.batteryState == .full
        return (pct, charging)
    }

    private static func sampleThermal() -> String {
        switch ProcessInfo.processInfo.thermalState {
        case .nominal: return "Nominal"
        case .fair: return "Warm"
        case .serious: return "Hot"
        case .critical: return "Critical"
        @unknown default: return "Nominal"
        }
    }

    static func capture(quick: Bool) -> HomeWidgetEntry {
        let cpu = sampleCpuPct(deltaUs: quick ? 0 : 120_000)
        let mem = sampleMemory()
        let disk = sampleDisk()
        let bat = sampleBattery()
        return HomeWidgetEntry(
            date: Date(),
            cpuPct: cpu,
            memPct: mem.pct,
            memUsedGb: mem.usedGb,
            memTotalGb: mem.totalGb,
            diskPct: disk.pct,
            diskFreeGb: disk.freeGb,
            diskTotalGb: disk.totalGb,
            batPct: bat.pct,
            charging: bat.charging,
            thermalLabel: sampleThermal(),
            uptimeHours: ProcessInfo.processInfo.systemUptime / 3600.0,
            cpuCores: ProcessInfo.processInfo.processorCount
        )
    }
}

// MARK: - Timeline Provider

struct HomeWidgetsProvider: TimelineProvider {
    func placeholder(in context: Context) -> HomeWidgetEntry {
        .sample
    }

    func getSnapshot(in context: Context, completion: @escaping (HomeWidgetEntry) -> Void) {
        if context.isPreview {
            completion(.sample)
        } else {
            completion(HomeTelemetrySampler.capture(quick: true))
        }
    }

    func getTimeline(in context: Context, completion: @escaping (Timeline<HomeWidgetEntry>) -> Void) {
        DispatchQueue.global(qos: .utility).async {
            let entry = HomeTelemetrySampler.capture(quick: false)
            let nextRefresh = Calendar.current.date(byAdding: .minute, value: 15, to: entry.date)
                ?? entry.date.addingTimeInterval(900)
            completion(Timeline(entries: [entry], policy: .after(nextRefresh)))
        }
    }
}

// MARK: - Concentric Overview Rings Graphic

private struct HomeOverviewRings: View {
    let cpuPct: Double
    let memPct: Double
    let batPct: Double
    let size: CGFloat
    let lineWidth: CGFloat
    let gap: CGFloat
    let charging: Bool

    @Environment(\.widgetRenderingMode) private var renderingMode

    var body: some View {
        let outerD = size - lineWidth
        let midD = outerD - (lineWidth + gap) * 2
        let innerD = midD - (lineWidth + gap) * 2

        ZStack {
            ringLayer(cpuPct / 100.0, diameter: outerD, colors: [
                Color(red: 0.34, green: 0.62, blue: 1.0),
                Color(red: 0.61, green: 0.42, blue: 1.0),
                Color(red: 0.96, green: 0.38, blue: 0.56)
            ], accentOpacity: 1.0)

            ringLayer(memPct / 100.0, diameter: max(10, midD), colors: [
                Color(red: 0.96, green: 0.36, blue: 0.58),
                Color(red: 0.99, green: 0.72, blue: 0.30)
            ], accentOpacity: 0.76)

            ringLayer(batPct / 100.0, diameter: max(6, innerD), colors: [
                Color(red: 0.25, green: 0.85, blue: 0.56),
                Color(red: 0.30, green: 0.84, blue: 0.78)
            ], accentOpacity: 0.54)

            VStack(spacing: -1) {
                Text("\(Int(cpuPct.rounded()))%")
                    .font(.system(size: max(10, size * 0.20), weight: .bold, design: .monospaced))
                    .foregroundStyle(.primary)
                    .minimumScaleFactor(0.6)
                    .lineLimit(1)
                if charging {
                    Image(systemName: "bolt.fill")
                        .font(.system(size: max(7, size * 0.12), weight: .bold))
                        .foregroundStyle(
                            renderingMode == .fullColor
                                ? Color(red: 0.26, green: 0.88, blue: 0.56)
                                : Color.primary
                        )
                } else if size >= 70 {
                    Text("CPU")
                        .font(.system(size: max(8, size * 0.11), weight: .bold, design: .rounded))
                        .foregroundStyle(.secondary)
                }
            }
        }
        .frame(width: size, height: size)
    }

    @ViewBuilder
    private func ringLayer(_ fraction: Double, diameter: CGFloat, colors: [Color], accentOpacity: Double) -> some View {
        let clamped = CGFloat(max(0.03, min(1.0, fraction)))
        ZStack {
            Circle()
                .stroke(
                    renderingMode == .fullColor ? colors[0].opacity(0.18) : Color.primary.opacity(0.16),
                    lineWidth: lineWidth
                )
            if renderingMode == .fullColor {
                Circle()
                    .trim(from: 0, to: clamped)
                    .stroke(
                        LinearGradient(colors: colors, startPoint: .topLeading, endPoint: .bottomTrailing),
                        style: StrokeStyle(lineWidth: lineWidth, lineCap: .round)
                    )
                    .rotationEffect(.degrees(-90))
            } else {
                Circle()
                    .trim(from: 0, to: clamped)
                    .stroke(
                        Color.primary.opacity(accentOpacity),
                        style: StrokeStyle(lineWidth: lineWidth, lineCap: .round)
                    )
                    .rotationEffect(.degrees(-90))
                    .widgetAccentable()
            }
        }
        .frame(width: diameter, height: diameter)
    }
}

// MARK: - Home Screen & Lock Screen Widget Views

struct OpenStatHomeWidgetView: View {
    @Environment(\.widgetFamily) private var family
    @Environment(\.widgetRenderingMode) private var renderingMode
    let entry: HomeWidgetEntry

    private let sapphire = Color(red: 0.36, green: 0.64, blue: 1.0)
    private let rose = Color(red: 0.96, green: 0.38, blue: 0.58)
    private let emerald = Color(red: 0.26, green: 0.86, blue: 0.56)
    private let amber = Color(red: 0.99, green: 0.74, blue: 0.28)

    var body: some View {
        switch family {
        case .systemSmall:
            smallHomeView
        case .systemMedium:
            mediumHomeView
        case .systemLarge, .systemExtraLarge:
            largeHomeView
        case .accessoryCircular:
            lockCircularView
        case .accessoryRectangular:
            lockRectangularView
        case .accessoryInline:
            lockInlineView
        default:
            smallHomeView
        }
    }

    private var smallHomeView: some View {
        VStack(spacing: 8) {
            HStack {
                Text("OpenStatMenus")
                    .font(.system(size: 11, weight: .bold, design: .rounded))
                    .foregroundStyle(renderingMode == .fullColor ? sapphire : .primary)
                    .lineLimit(1)
                Spacer()
                Text(entry.thermalLabel)
                    .font(.system(size: 9, weight: .bold, design: .monospaced))
                    .foregroundStyle(.secondary)
            }

            HomeOverviewRings(
                cpuPct: entry.cpuPct,
                memPct: entry.memPct,
                batPct: entry.batPct,
                size: 86,
                lineWidth: 7.5,
                gap: 2.2,
                charging: entry.charging
            )

            HStack(spacing: 6) {
                miniStat("CPU", "\(Int(entry.cpuPct.rounded()))%", sapphire)
                miniStat("MEM", "\(Int(entry.memPct.rounded()))%", rose)
                miniStat("BAT", "\(Int(entry.batPct.rounded()))%", emerald)
            }
        }
    }

    private var mediumHomeView: some View {
        HStack(spacing: 14) {
            VStack(spacing: 6) {
                HomeOverviewRings(
                    cpuPct: entry.cpuPct,
                    memPct: entry.memPct,
                    batPct: entry.batPct,
                    size: 102,
                    lineWidth: 8.5,
                    gap: 2.4,
                    charging: entry.charging
                )
                Text("OpenStatMenus")
                    .font(.system(size: 10.5, weight: .bold, design: .rounded))
                    .foregroundStyle(renderingMode == .fullColor ? sapphire : .primary)
            }

            VStack(spacing: 7) {
                barRow("CPU", "\(Int(entry.cpuPct.rounded()))%", "\(entry.cpuCores) cores", entry.cpuPct / 100.0, sapphire)
                barRow("MEM", "\(Int(entry.memPct.rounded()))%", String(format: "%.1f/%.0fG", entry.memUsedGb, entry.memTotalGb), entry.memPct / 100.0, rose)
                barRow("SSD", "\(Int(entry.diskPct.rounded()))%", String(format: "%.0fG free", entry.diskFreeGb), entry.diskPct / 100.0, amber)
                barRow("BAT", "\(Int(entry.batPct.rounded()))%\(entry.charging ? "⚡" : "")", entry.thermalLabel, entry.batPct / 100.0, emerald)
            }
        }
    }

    private var largeHomeView: some View {
        VStack(spacing: 12) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text("OpenStatMenus")
                        .font(.system(size: 16, weight: .bold, design: .rounded))
                        .foregroundStyle(renderingMode == .fullColor ? sapphire : .primary)
                    Text("\(entry.cpuCores)-Core · Up \(String(format: "%.1fh", entry.uptimeHours)) · \(entry.thermalLabel)")
                        .font(.system(size: 11, weight: .medium, design: .monospaced))
                        .foregroundStyle(.secondary)
                }
                Spacer()
                Text(entry.date, style: .time)
                    .font(.system(size: 12, weight: .bold, design: .monospaced))
                    .foregroundStyle(.secondary)
            }

            HomeOverviewRings(
                cpuPct: entry.cpuPct,
                memPct: entry.memPct,
                batPct: entry.batPct,
                size: 132,
                lineWidth: 11,
                gap: 3.0,
                charging: entry.charging
            )

            VStack(spacing: 9) {
                barRow("CPU", "\(Int(entry.cpuPct.rounded()))%", "\(entry.cpuCores) logical cores", entry.cpuPct / 100.0, sapphire)
                barRow("MEM", "\(Int(entry.memPct.rounded()))%", String(format: "%.1f / %.0f GB", entry.memUsedGb, entry.memTotalGb), entry.memPct / 100.0, rose)
                barRow("SSD", "\(Int(entry.diskPct.rounded()))%", String(format: "%.0f GB free of %.0f GB", entry.diskFreeGb, entry.diskTotalGb), entry.diskPct / 100.0, amber)
                barRow("BAT", "\(Int(entry.batPct.rounded()))%\(entry.charging ? " ⚡" : "")", entry.thermalLabel, entry.batPct / 100.0, emerald)
            }
        }
    }

    private var lockCircularView: some View {
        ZStack {
            AccessoryWidgetBackground()
            HomeOverviewRings(
                cpuPct: entry.cpuPct,
                memPct: entry.memPct,
                batPct: entry.batPct,
                size: 48,
                lineWidth: 4.5,
                gap: 1.5,
                charging: entry.charging
            )
        }
    }

    private var lockRectangularView: some View {
        HStack(spacing: 8) {
            HomeOverviewRings(
                cpuPct: entry.cpuPct,
                memPct: entry.memPct,
                batPct: entry.batPct,
                size: 46,
                lineWidth: 4.4,
                gap: 1.4,
                charging: entry.charging
            )
            VStack(alignment: .leading, spacing: 2) {
                Text("OPENSTAT")
                    .font(.system(size: 9, weight: .heavy, design: .rounded))
                    .foregroundStyle(.secondary)
                Text("CPU \(Int(entry.cpuPct.rounded()))% · MEM \(Int(entry.memPct.rounded()))%")
                    .font(.system(size: 11, weight: .bold, design: .monospaced))
                    .lineLimit(1)
                Text("SSD \(Int(entry.diskPct.rounded()))% · BAT \(Int(entry.batPct.rounded()))%")
                    .font(.system(size: 10.5, weight: .semibold, design: .monospaced))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }
        }
    }

    private var lockInlineView: some View {
        Label(
            "CPU \(Int(entry.cpuPct.rounded()))% · MEM \(Int(entry.memPct.rounded()))% · BAT \(Int(entry.batPct.rounded()))%",
            systemImage: "circle.circle.fill"
        )
    }

    private func miniStat(_ k: String, _ v: String, _ tint: Color) -> some View {
        VStack(spacing: 1) {
            Text(k)
                .font(.system(size: 8, weight: .bold, design: .rounded))
                .foregroundStyle(renderingMode == .fullColor ? tint : .secondary)
            Text(v)
                .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                .foregroundStyle(.primary)
        }
        .frame(maxWidth: .infinity)
    }

    private func barRow(_ label: String, _ pct: String, _ detail: String, _ fraction: Double, _ tint: Color) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            HStack(spacing: 6) {
                Text(label)
                    .font(.system(size: 10, weight: .heavy, design: .rounded))
                    .foregroundStyle(renderingMode == .fullColor ? tint : .primary)
                    .frame(width: 28, alignment: .leading)
                Text(pct)
                    .font(.system(size: 11, weight: .bold, design: .monospaced))
                    .foregroundStyle(.primary)
                Spacer(minLength: 2)
                Text(detail)
                    .font(.system(size: 9.5, weight: .medium, design: .monospaced))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }
            GeometryReader { g in
                ZStack(alignment: .leading) {
                    Capsule().fill(Color.primary.opacity(0.12))
                    Capsule()
                        .fill(renderingMode == .fullColor ? tint : Color.primary)
                        .frame(width: max(5, g.size.width * CGFloat(max(0, min(1, fraction)))))
                        .widgetAccentable()
                }
            }
            .frame(height: 5)
        }
    }
}

// MARK: - Widget & Bundle Entry Point

struct OpenStatHomeWidgets: Widget {
    let kind: String = "OpenStatHomeWidgets"

    var body: some WidgetConfiguration {
        StaticConfiguration(kind: kind, provider: HomeWidgetsProvider()) { entry in
            OpenStatHomeWidgetView(entry: entry)
                .containerBackground(for: .widget) {
                    LinearGradient(
                        colors: [
                            Color(red: 0.06, green: 0.08, blue: 0.16),
                            Color(red: 0.10, green: 0.12, blue: 0.22)
                        ],
                        startPoint: .topLeading,
                        endPoint: .bottomTrailing
                    )
                }
        }
        .configurationDisplayName("Overview Rings")
        .description("Live CPU, Memory, Storage, and Battery rings for Home Screen & Lock Screen.")
        .supportedFamilies([
            .systemSmall,
            .systemMedium,
            .systemLarge,
            .systemExtraLarge,
            .accessoryCircular,
            .accessoryRectangular,
            .accessoryInline
        ])
    }
}

@main
struct OpenStatHomeWidgetsBundle: WidgetBundle {
    var body: some Widget {
        OpenStatHomeWidgets()
    }
}
