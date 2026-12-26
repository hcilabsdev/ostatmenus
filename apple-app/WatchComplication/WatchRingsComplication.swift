import Darwin
import SwiftUI
import WatchKit
import WidgetKit

// MARK: - Live watchOS Hardware Telemetry Sampler

struct WatchVitalsEntry: TimelineEntry {
    let date: Date
    let cpuPct: Double
    let memPct: Double
    let batPct: Double
    let diskPct: Double
    let charging: Bool
    let thermalLabel: String
    let isPlaceholder: Bool

    static let sample = WatchVitalsEntry(
        date: Date(),
        cpuPct: 24,
        memPct: 58,
        batPct: 86,
        diskPct: 44,
        charging: false,
        thermalLabel: "Nominal",
        isPlaceholder: true
    )
}

enum WatchTelemetrySampler {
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
        let total = active &+ idle
        return CpuTicks(active: active, total: total)
    }

    private static func sampleCpuPct(deltaDelayUs: useconds_t) -> Double {
        guard let t1 = readCpuTicks() else { return 0 }
        if deltaDelayUs > 0 {
            usleep(deltaDelayUs)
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

    private static func sampleMemoryPct() -> Double {
        var vmStats = vm_statistics64()
        var count = mach_msg_type_number_t(MemoryLayout<vm_statistics64_data_t>.stride / MemoryLayout<integer_t>.stride)
        let kr: kern_return_t = withUnsafeMutablePointer(to: &vmStats) { ptr in
            ptr.withMemoryRebound(to: integer_t.self, capacity: Int(count)) { intPtr in
                host_statistics64(mach_host_self(), HOST_VM_INFO64, intPtr, &count)
            }
        }
        let total = Double(ProcessInfo.processInfo.physicalMemory)
        guard kr == KERN_SUCCESS, total > 0 else { return 0 }

        var pageSize: vm_size_t = 0
        host_page_size(mach_host_self(), &pageSize)
        let ps = Double(pageSize > 0 ? pageSize : 16384)
        let usedPages = Double(vmStats.active_count)
            + Double(vmStats.wire_count)
            + Double(vmStats.compressor_page_count)
        let usedBytes = usedPages * ps
        return min(100, max(0, (usedBytes / total) * 100.0))
    }

    private static func sampleBattery() -> (pct: Double, charging: Bool) {
        let dev = WKInterfaceDevice.current()
        dev.isBatteryMonitoringEnabled = true
        let level = dev.batteryLevel
        let pct = level >= 0 ? min(100, max(0, Double(level) * 100.0)) : 0
        let charging = dev.batteryState == .charging || dev.batteryState == .full
        return (pct, charging)
    }

    private static func sampleDiskPct() -> Double {
        guard let attrs = try? FileManager.default.attributesOfFileSystem(forPath: NSHomeDirectory()),
              let total = (attrs[.systemSize] as? NSNumber)?.doubleValue,
              let free = (attrs[.systemFreeSize] as? NSNumber)?.doubleValue,
              total > 0
        else { return 0 }
        return min(100, max(0, ((total - free) / total) * 100.0))
    }

    private static func sampleThermalLabel() -> String {
        switch ProcessInfo.processInfo.thermalState {
        case .nominal: return "Nominal"
        case .fair: return "Warm"
        case .serious: return "Hot"
        case .critical: return "Critical"
        @unknown default: return "Nominal"
        }
    }

    static func capture(quick: Bool) -> WatchVitalsEntry {
        let cpu = sampleCpuPct(deltaDelayUs: quick ? 0 : 120_000)
        let mem = sampleMemoryPct()
        let bat = sampleBattery()
        let disk = sampleDiskPct()
        return WatchVitalsEntry(
            date: Date(),
            cpuPct: cpu,
            memPct: mem,
            batPct: bat.pct,
            diskPct: disk,
            charging: bat.charging,
            thermalLabel: sampleThermalLabel(),
            isPlaceholder: false
        )
    }
}

// MARK: - Timeline Provider

struct WatchRingsProvider: TimelineProvider {
    func placeholder(in context: Context) -> WatchVitalsEntry {
        .sample
    }

    func getSnapshot(in context: Context, completion: @escaping (WatchVitalsEntry) -> Void) {
        if context.isPreview {
            completion(.sample)
        } else {
            completion(WatchTelemetrySampler.capture(quick: true))
        }
    }

    func getTimeline(in context: Context, completion: @escaping (Timeline<WatchVitalsEntry>) -> Void) {
        DispatchQueue.global(qos: .utility).async {
            let entry = WatchTelemetrySampler.capture(quick: false)
            // Refresh every 15 minutes to stay well within watchOS WidgetKit budget.
            let nextRefresh = Calendar.current.date(byAdding: .minute, value: 15, to: entry.date)
                ?? entry.date.addingTimeInterval(900)
            let timeline = Timeline(entries: [entry], policy: .after(nextRefresh))
            completion(timeline)
        }
    }
}

// MARK: - Overview Concentric Rings Renderer

private struct OverviewRingsGraphic: View {
    let cpuPct: Double
    let memPct: Double
    let batPct: Double
    let size: CGFloat
    let lineWidth: CGFloat
    let gap: CGFloat
    let showCenterLabel: Bool
    let charging: Bool

    @Environment(\.widgetRenderingMode) private var renderingMode

    private var cpuColors: [Color] {
        [
            Color(red: 0.34, green: 0.62, blue: 1.00),
            Color(red: 0.61, green: 0.42, blue: 1.00),
            Color(red: 0.96, green: 0.38, blue: 0.56)
        ]
    }

    private var memColors: [Color] {
        [
            Color(red: 0.96, green: 0.36, blue: 0.58),
            Color(red: 0.99, green: 0.72, blue: 0.30)
        ]
    }

    private var batColors: [Color] {
        [
            Color(red: 0.25, green: 0.85, blue: 0.56),
            Color(red: 0.30, green: 0.84, blue: 0.78)
        ]
    }

    var body: some View {
        let outerD = size - lineWidth
        let midD = outerD - (lineWidth + gap) * 2
        let innerD = midD - (lineWidth + gap) * 2

        ZStack {
            ringLayer(
                fraction: cpuPct / 100.0,
                diameter: outerD,
                colors: cpuColors,
                accentOpacity: 1.0
            )
            ringLayer(
                fraction: memPct / 100.0,
                diameter: max(8, midD),
                colors: memColors,
                accentOpacity: 0.76
            )
            ringLayer(
                fraction: batPct / 100.0,
                diameter: max(4, innerD),
                colors: batColors,
                accentOpacity: 0.54
            )

            if showCenterLabel {
                VStack(spacing: -1) {
                    Text(String(format: "%.0f", cpuPct))
                        .font(.system(size: max(9, size * 0.22), weight: .bold, design: .monospaced))
                        .minimumScaleFactor(0.6)
                        .lineLimit(1)
                    if charging {
                        Image(systemName: "bolt.fill")
                            .font(.system(size: max(6, size * 0.13), weight: .bold))
                            .foregroundStyle(
                                renderingMode == .fullColor
                                    ? Color(red: 0.28, green: 0.88, blue: 0.58)
                                    : Color.primary
                            )
                    }
                }
            }
        }
        .frame(width: size, height: size)
    }

    @ViewBuilder
    private func ringLayer(
        fraction: Double,
        diameter: CGFloat,
        colors: [Color],
        accentOpacity: Double
    ) -> some View {
        let clamped = CGFloat(max(0.03, min(1.0, fraction)))
        ZStack {
            Circle()
                .stroke(
                    renderingMode == .fullColor
                        ? colors[0].opacity(0.20)
                        : Color.primary.opacity(0.16),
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

// MARK: - Complication Views per Family

struct WatchOverviewRingsEntryView: View {
    @Environment(\.widgetFamily) private var family
    @Environment(\.widgetRenderingMode) private var renderingMode
    let entry: WatchVitalsEntry

    var body: some View {
        switch family {
        case .accessoryCircular:
            circularView
        case .accessoryRectangular:
            rectangularView
        case .accessoryCorner:
            cornerView
        case .accessoryInline:
            inlineView
        @unknown default:
            circularView
        }
    }

    // Circular slot (Modular Ultra, Infograph, Metropolitan, Nike, etc.)
    private var circularView: some View {
        ZStack {
            AccessoryWidgetBackground()
            OverviewRingsGraphic(
                cpuPct: entry.cpuPct,
                memPct: entry.memPct,
                batPct: entry.batPct,
                size: 46,
                lineWidth: 4.4,
                gap: 1.4,
                showCenterLabel: true,
                charging: entry.charging
            )
        }
        .widgetLabel {
            Text("C\(Int(entry.cpuPct.rounded())) M\(Int(entry.memPct.rounded())) B\(Int(entry.batPct.rounded()))")
        }
    }

    // Rectangular slot (Modular Ultra center & Smart Stack!)
    private var rectangularView: some View {
        HStack(spacing: 10) {
            OverviewRingsGraphic(
                cpuPct: entry.cpuPct,
                memPct: entry.memPct,
                batPct: entry.batPct,
                size: 52,
                lineWidth: 5.0,
                gap: 1.5,
                showCenterLabel: true,
                charging: entry.charging
            )

            VStack(alignment: .leading, spacing: 2.5) {
                HStack(spacing: 4) {
                    Text("OPENSTAT")
                        .font(.system(size: 9, weight: .heavy, design: .rounded))
                        .foregroundStyle(
                            renderingMode == .fullColor
                                ? Color(red: 0.45, green: 0.68, blue: 1.0)
                                : Color.primary
                        )
                        .widgetAccentable()
                    Spacer(minLength: 0)
                    Text(entry.thermalLabel.uppercased())
                        .font(.system(size: 8, weight: .bold, design: .monospaced))
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }

                metricRow(
                    label: "CPU",
                    value: "\(Int(entry.cpuPct.rounded()))%",
                    tint: Color(red: 0.38, green: 0.65, blue: 1.0)
                )
                metricRow(
                    label: "MEM",
                    value: "\(Int(entry.memPct.rounded()))%",
                    tint: Color(red: 0.96, green: 0.38, blue: 0.58)
                )
                metricRow(
                    label: "BAT",
                    value: "\(Int(entry.batPct.rounded()))%\(entry.charging ? "⚡" : "")",
                    tint: Color(red: 0.25, green: 0.85, blue: 0.56)
                )
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.horizontal, 4)
    }

    private func metricRow(label: String, value: String, tint: Color) -> some View {
        HStack(spacing: 5) {
            Circle()
                .fill(renderingMode == .fullColor ? tint : Color.primary)
                .frame(width: 5.5, height: 5.5)
                .widgetAccentable()
            Text(label)
                .font(.system(size: 10.5, weight: .bold, design: .rounded))
                .foregroundStyle(.secondary)
            Spacer(minLength: 2)
            Text(value)
                .font(.system(size: 11.5, weight: .bold, design: .monospaced))
                .foregroundStyle(.primary)
                .lineLimit(1)
        }
    }

    // Corner slot (Wayfinder, Infograph, Modular Compact, Meridian)
    private var cornerView: some View {
        OverviewRingsGraphic(
            cpuPct: entry.cpuPct,
            memPct: entry.memPct,
            batPct: entry.batPct,
            size: 32,
            lineWidth: 3.3,
            gap: 1.0,
            showCenterLabel: false,
            charging: entry.charging
        )
        .widgetCurvesContent()
        .widgetLabel {
            Gauge(value: entry.cpuPct, in: 0...100) {
                Text("CPU")
            } currentValueLabel: {
                Text("\(Int(entry.cpuPct.rounded()))%")
            } minimumValueLabel: {
                Text("M\(Int(entry.memPct.rounded()))")
            } maximumValueLabel: {
                Text("B\(Int(entry.batPct.rounded()))")
            }
            .gaugeStyle(.accessoryLinear)
            .tint(
                Gradient(colors: [
                    Color(red: 0.34, green: 0.62, blue: 1.0),
                    Color(red: 0.96, green: 0.38, blue: 0.56),
                    Color(red: 0.25, green: 0.85, blue: 0.56)
                ])
            )
        }
    }

    // Inline top header slot
    private var inlineView: some View {
        Label(
            "C \(Int(entry.cpuPct.rounded()))% · M \(Int(entry.memPct.rounded()))% · B \(Int(entry.batPct.rounded()))%",
            systemImage: "circle.circle.fill"
        )
    }
}

// MARK: - Widget Definition & Bundle

struct OpenStatOverviewRingsWidget: Widget {
    let kind: String = "OpenStatOverviewRingsWidget"

    var body: some WidgetConfiguration {
        StaticConfiguration(kind: kind, provider: WatchRingsProvider()) { entry in
            WatchOverviewRingsEntryView(entry: entry)
                .containerBackground(.fill.tertiary, for: .widget)
        }
        .configurationDisplayName("Overview Rings")
        .description("Live CPU, Memory, and Battery concentric overview rings.")
        .supportedFamilies([
            .accessoryCircular,
            .accessoryRectangular,
            .accessoryCorner,
            .accessoryInline
        ])
    }
}

@main
struct OpenStatWatchComplicationBundle: WidgetBundle {
    var body: some Widget {
        OpenStatOverviewRingsWidget()
    }
}
