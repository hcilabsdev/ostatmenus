import SwiftUI

// MARK: - Custom Liquid Glass Focus Button Style (replaces ugly tvOS white halo)

struct LiquidGlassFocusButtonStyle: ButtonStyle {
    var active: Bool = false
    var accent: Color
    var cornerRadius: CGFloat = 999
    var focusScale: CGFloat = 1.04

    #if os(tvOS)
    @Environment(\.isFocused) private var isFocused
    #else
    private var isFocused: Bool { false }
    #endif

    func makeBody(configuration: Configuration) -> some View {
        let shape = RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
        return configuration.label
            .background(
                shape.fill(
                    active
                        ? accent
                        : (isFocused ? accent.opacity(0.32) : Color.white.opacity(0.08))
                )
            )
            .overlay(
                shape.strokeBorder(
                    isFocused
                        ? Color.white.opacity(0.95)
                        : (active ? Color.white.opacity(0.30) : Color.white.opacity(0.12)),
                    lineWidth: isFocused ? 2.5 : 1.0
                )
            )
            .shadow(
                color: isFocused ? accent.opacity(0.50) : .clear,
                radius: 12,
                y: 3
            )
            .scaleEffect(configuration.isPressed ? 0.98 : (isFocused ? focusScale : 1.0))
            .animation(.spring(response: 0.22, dampingFraction: 0.80), value: isFocused)
            .animation(.easeOut(duration: 0.12), value: configuration.isPressed)
    }
}

extension View {
    @ViewBuilder
    func tvGlassFocusClean() -> some View {
        #if os(tvOS)
        self.focusEffectDisabled()
        #else
        self
        #endif
    }
}

// MARK: - Live Composable Top Telemetry Strip (iPhone / iPad / Vision Pro)

struct LiveTickerStrip: View {
    @ObservedObject var engine: OStatEngine
    @Binding var selectedModule: OStatModule

    var body: some View {
        let t = engine.theme
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 10) {
                if let s = engine.snapshot {
                    tickerPill(
                        module: .cpu,
                        icon: "cpu",
                        title: "CPU",
                        value: String(format: "%.0f%%", s.cpu.total_pct),
                        tint: t.accent
                    )
                    tickerPill(
                        module: .memory,
                        icon: "memorychip",
                        title: "MEM",
                        value: String(format: "%.0f%%", s.memory.used_pct),
                        tint: Color(red: 0.92, green: 0.40, blue: 0.62)
                    )
                    if let vol = s.disks.volumes.first {
                        tickerPill(
                            module: .storage,
                            icon: "internaldrive",
                            title: "SSD",
                            value: String(format: "%.0f%%", vol.used_pct),
                            tint: Color(red: 0.30, green: 0.84, blue: 0.64)
                        )
                    }
                    tickerPill(
                        module: .network,
                        icon: "arrow.up.arrow.down",
                        title: "NET",
                        value: "↓\(OStatFmt.rate(s.network.total_rx_bytes_per_sec))",
                        tint: t.accent
                    )
                    tickerPill(
                        module: .power,
                        icon: engine.nativeBatteryCharging ? "bolt.fill" : "battery.100",
                        title: "BAT",
                        value: String(format: "%.0f%%", engine.nativeBatteryPct),
                        tint: Color(red: 0.32, green: 0.86, blue: 0.54)
                    )
                    if engine.weather.available {
                        tickerPill(
                            module: .weather,
                            icon: engine.weather.isDay ? "sun.max.fill" : "moon.fill",
                            title: engine.weather.location,
                            value: OStatFmt.temp(engine.weather.tempC, fahrenheit: engine.fahrenheit),
                            tint: Color(red: 0.99, green: 0.82, blue: 0.30)
                        )
                    }
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
        }
        .clipShape(Capsule(style: .continuous))
        .background(
            Capsule(style: .continuous)
                .fill(.ultraThinMaterial)
                .overlay(Capsule().fill(t.cardFill))
                .overlay(Capsule().strokeBorder(t.cardBorder, lineWidth: 1))
        )
        .padding(.horizontal, 12)
    }

    @ViewBuilder
    private func tickerPill(module: OStatModule, icon: String, title: String, value: String, tint: Color) -> some View {
        let active = selectedModule == module
        #if os(tvOS)
        // Non-focusable read-only status strip on Apple TV so Siri Remote Down skips straight to page content
        HStack(spacing: 8) {
            Image(systemName: icon)
                .font(.system(size: 14, weight: .bold))
                .foregroundStyle(tint)
            Text(title)
                .font(.system(size: 13, weight: .bold))
                .foregroundStyle(engine.theme.secondaryText)
            Text(value)
                .font(.system(size: 15, weight: .bold, design: .monospaced))
                .foregroundStyle(engine.theme.primaryText)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 7)
        .background(
            Capsule().fill(active ? engine.theme.accent.opacity(0.26) : Color.white.opacity(0.06))
        )
        .overlay(
            Capsule().strokeBorder(active ? engine.theme.accent.opacity(0.8) : Color.white.opacity(0.10), lineWidth: 1)
        )
        #else
        Button {
            withAnimation(.spring(response: 0.28, dampingFraction: 0.82)) {
                selectedModule = module
            }
        } label: {
            HStack(spacing: 6) {
                Image(systemName: icon)
                    .font(.system(size: 11, weight: .bold))
                    .foregroundStyle(tint)
                VStack(alignment: .leading, spacing: 0) {
                    Text(title)
                        .font(.system(size: 8.5, weight: .bold))
                        .foregroundStyle(engine.theme.secondaryText)
                    Text(value)
                        .font(.system(size: 11.5, weight: .bold, design: .monospaced))
                        .foregroundStyle(engine.theme.primaryText)
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 5)
        }
        .buttonStyle(LiquidGlassFocusButtonStyle(active: active, accent: engine.theme.accent.opacity(0.32)))
        .tvGlassFocusClean()
        #endif
    }
}

// MARK: - History Range Bar

struct RangePillBar: View {
    @ObservedObject var engine: OStatEngine

    var body: some View {
        #if os(tvOS)
        let fontSize: CGFloat = 15
        let hPad: CGFloat = 15
        let vPad: CGFloat = 7
        #else
        let fontSize: CGFloat = 11
        let hPad: CGFloat = 11
        let vPad: CGFloat = 5
        #endif
        HStack(spacing: 8) {
            ForEach(HistoryWindow.allCases) { r in
                let active = engine.selectedRange == r
                Button {
                    engine.selectRange(r)
                } label: {
                    Text(r.rawValue)
                        .font(.system(size: fontSize, weight: .semibold, design: .rounded))
                        .foregroundStyle(active ? Color.white : engine.theme.secondaryText)
                        .padding(.horizontal, hPad)
                        .padding(.vertical, vPad)
                }
                .buttonStyle(LiquidGlassFocusButtonStyle(active: active, accent: engine.theme.accent, focusScale: 1.04))
                .tvGlassFocusClean()
            }
        }
    }
}

// MARK: - Module Content Router

struct ModuleDetailView: View {
    @ObservedObject var engine: OStatEngine
    let module: OStatModule

    var body: some View {
        let t = engine.theme
        ScrollView {
            VStack(spacing: 14) {
                switch module {
                case .overview: overviewGrid
                case .cpu: cpuSection
                case .memory: memorySection
                case .storage: storageSection
                case .network: networkSection
                case .thermal: thermalSection
                case .power: powerSection
                case .weather: weatherSection
                case .astronomy: astronomySection
                case .time: timeSection
                case .settings: settingsSection
                }
            }
            .padding(16)
        }
        .foregroundStyle(t.primaryText)
    }

    // MARK: Overview (Responsive Multi-Column Grid for iPad/Vision Pro, Single Column for iPhone)

    private var overviewGrid: some View {
        #if os(tvOS)
        let cols = [GridItem(.adaptive(minimum: 480), spacing: 24, alignment: .top)]
        #else
        let cols = [GridItem(.adaptive(minimum: 310), spacing: 14, alignment: .top)]
        #endif
        return LazyVGrid(columns: cols, spacing: 14) {
            insightsCard
            cpuCard
            memoryCard
            storageCard
            networkCard
            thermalCard
            powerCard
            weatherCard
            astronomyCard
        }
    }

    // MARK: System Health & Bottleneck Insights

    private var insightsCard: some View {
        let ins = engine.snapshot?.insights
        let score = ins?.health_score ?? 100
        let grade = ins?.grade ?? "Optimal"
        let bottleneck = ins?.bottleneck ?? "Balanced"
        let findings = ins?.findings ?? []
        let tint: Color = score >= 80
            ? Color(red: 0.30, green: 0.86, blue: 0.56)
            : (score >= 58 ? Color(red: 0.99, green: 0.78, blue: 0.28) : Color(red: 0.96, green: 0.36, blue: 0.48))

        return GlassCard(theme: engine.theme, title: "System Health & Insights", trailing: grade) {
            HStack(spacing: 16) {
                RingGauge(
                    fraction: Double(score) / 100.0,
                    lineWidth: 8,
                    tint: tint,
                    track: Color.white.opacity(0.10),
                    valueText: "\(score)",
                    label: "HEALTH",
                    textColor: engine.theme.primaryText
                )
                .frame(width: 72, height: 72)

                VStack(alignment: .leading, spacing: 6) {
                    infoRow("Constraint", bottleneck)
                    if let first = findings.first {
                        HStack(alignment: .top, spacing: 6) {
                            Circle()
                                .fill(severityColor(first.severity))
                                .frame(width: 7, height: 7)
                                .padding(.top, 5)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(first.title)
                                    .font(.system(size: 13, weight: .semibold))
                                    .foregroundStyle(engine.theme.primaryText)
                                    .lineLimit(1)
                                Text(first.detail)
                                    .font(.system(size: 11))
                                    .foregroundStyle(engine.theme.secondaryText)
                                    .lineLimit(2)
                            }
                        }
                    }
                    if findings.count > 1 {
                        let second = findings[1]
                        HStack(spacing: 6) {
                            Circle()
                                .fill(severityColor(second.severity))
                                .frame(width: 6, height: 6)
                            Text("\(second.title)")
                                .font(.system(size: 11.5, weight: .medium))
                                .foregroundStyle(engine.theme.secondaryText)
                                .lineLimit(1)
                        }
                    }
                }
            }
        }
    }

    private func severityColor(_ sev: String) -> Color {
        switch sev {
        case "Critical": return Color(red: 0.96, green: 0.36, blue: 0.48)
        case "Warning": return Color(red: 0.99, green: 0.74, blue: 0.26)
        case "Watch": return engine.theme.accent
        default: return Color(red: 0.30, green: 0.86, blue: 0.56)
        }
    }

    // MARK: CPU & GPU

    private var cpuSection: some View {
        #if os(tvOS)
        HStack(alignment: .top, spacing: 24) {
            VStack(spacing: 20) {
                cpuCard
                if let s = engine.snapshot {
                    GlassCard(theme: engine.theme, title: "GPU & System", trailing: engine.metalGpuName) {
                        infoRow("Chip / Model", s.cpu.model_id)
                        infoRow("Load Average", String(format: "%.2f  %.2f  %.2f", s.cpu.load_1m, s.cpu.load_5m, s.cpu.load_15m))
                        infoRow("Uptime", OStatFmt.uptime(s.cpu.uptime_secs))
                    }
                }
            }
            .frame(maxWidth: .infinity)

            if let s = engine.snapshot {
                GlassCard(theme: engine.theme, title: "Per-Core Activity", trailing: "\(s.cpu.logical_cores) Cores") {
                    let colCount = s.cpu.cores.count <= 4 ? max(1, s.cpu.cores.count) : 3
                    let cols = Array(repeating: GridItem(.flexible(), spacing: 18), count: colCount)
                    LazyVGrid(columns: cols, spacing: 20) {
                        ForEach(s.cpu.cores) { c in
                            RingGauge(
                                fraction: c.total_pct / 100.0,
                                lineWidth: 8,
                                tint: c.is_efficiency ? engine.theme.accent : engine.theme.secondary,
                                track: Color.white.opacity(0.12),
                                valueText: String(format: "%.0f%%", c.total_pct),
                                label: c.is_efficiency ? "E\(c.index)" : "P\(c.index)",
                                textColor: engine.theme.primaryText
                            )
                            .frame(width: 96, height: 96)
                        }
                    }
                    HStack {
                        Label("Performance (\(s.cpu.performance_cores))", systemImage: "circle.fill")
                            .font(.system(size: 16, weight: .medium)).foregroundStyle(engine.theme.secondary)
                        Spacer()
                        Label("Efficiency (\(s.cpu.efficiency_cores))", systemImage: "circle.fill")
                            .font(.system(size: 16, weight: .medium)).foregroundStyle(engine.theme.accent)
                    }
                    .padding(.top, 8)
                }
                .frame(maxWidth: .infinity)
            }
        }
        #else
        VStack(spacing: 14) {
            cpuCard
            if let s = engine.snapshot {
                GlassCard(theme: engine.theme, title: "Per-Core Activity", trailing: "\(s.cpu.logical_cores) Cores") {
                    let colCount = s.cpu.cores.count == 6 ? 3 : (s.cpu.cores.count <= 4 ? s.cpu.cores.count : 4)
                    let cols = Array(repeating: GridItem(.flexible(), spacing: 10), count: max(1, colCount))
                    LazyVGrid(columns: cols, spacing: 12) {
                        ForEach(s.cpu.cores) { c in
                            RingGauge(
                                fraction: c.total_pct / 100.0,
                                lineWidth: 5,
                                tint: c.is_efficiency ? engine.theme.accent : engine.theme.secondary,
                                track: Color.white.opacity(0.10),
                                valueText: String(format: "%.0f", c.total_pct),
                                label: c.is_efficiency ? "E\(c.index)" : "P\(c.index)",
                                textColor: engine.theme.primaryText
                            )
                            .frame(width: 56, height: 56)
                        }
                    }
                    HStack {
                        Label("Performance (\(s.cpu.performance_cores))", systemImage: "circle.fill")
                            .font(.caption2).foregroundStyle(engine.theme.secondary)
                        Spacer()
                        Label("Efficiency (\(s.cpu.efficiency_cores))", systemImage: "circle.fill")
                            .font(.caption2).foregroundStyle(engine.theme.accent)
                    }
                }
                GlassCard(theme: engine.theme, title: "GPU & System", trailing: engine.metalGpuName) {
                    infoRow("Chip / Model", s.cpu.model_id)
                    infoRow("Load Average", String(format: "%.2f  %.2f  %.2f", s.cpu.load_1m, s.cpu.load_5m, s.cpu.load_15m))
                    infoRow("Uptime", OStatFmt.uptime(s.cpu.uptime_secs))
                }
            }
        }
        #endif
    }

    private var cpuCard: some View {
        let s = engine.snapshot
        let series = engine.selectedRange == .live ? engine.cpuHistory : engine.rangeCpuSeries
        return GlassCard(
            theme: engine.theme,
            title: "CPU & GPU",
            trailing: s.map { String(format: "%.0f%%", $0.cpu.total_pct) } ?? "--"
        ) {
            #if !os(tvOS)
            RangePillBar(engine: engine)
            #endif
            StackedHistogramView(
                series: series,
                userColor: engine.theme.accent,
                sysColor: engine.theme.secondary,
                maxBars: 48
            )
            #if os(tvOS)
            .frame(height: 140)
            #else
            .frame(height: 92)
            #endif
            .padding(8)
            .background(RoundedRectangle(cornerRadius: 12).fill(Color.black.opacity(engine.theme.isLight ? 0.06 : 0.28)))

            if let cpu = s?.cpu {
                HStack(spacing: 6) {
                    statDot("User", String(format: "%.1f%%", cpu.user_pct), engine.theme.accent)
                    Spacer(minLength: 4)
                    statDot("Sys", String(format: "%.1f%%", cpu.system_pct), engine.theme.secondary)
                    Spacer(minLength: 4)
                    statDot("Idle", String(format: "%.1f%%", cpu.idle_pct), Color.gray)
                }
            }
        }
    }

    // MARK: Memory

    private var memorySection: some View {
        #if os(tvOS)
        HStack(alignment: .top, spacing: 24) {
            memoryCard.frame(maxWidth: .infinity)
            if let m = engine.snapshot?.memory {
                GlassCard(theme: engine.theme, title: "Memory Pressure & Paging", trailing: m.pressure_level) {
                    infoRow("Total RAM", OStatFmt.bytes(m.total_bytes))
                    infoRow("Used Memory", OStatFmt.bytes(m.used_bytes))
                    infoRow("Free / Available", OStatFmt.bytes(m.free_bytes))
                    infoRow("Page-ins / sec", String(format: "%.1f /s", m.pageins_per_sec))
                    infoRow("Page-outs / sec", String(format: "%.1f /s", m.pageouts_per_sec))
                }
                .frame(maxWidth: .infinity)
            }
        }
        #else
        VStack(spacing: 14) {
            memoryCard
            if let m = engine.snapshot?.memory {
                GlassCard(theme: engine.theme, title: "Memory Pressure & Paging", trailing: m.pressure_level) {
                    infoRow("Total RAM", OStatFmt.bytes(m.total_bytes))
                    infoRow("Used Memory", OStatFmt.bytes(m.used_bytes))
                    infoRow("Free / Available", OStatFmt.bytes(m.free_bytes))
                    infoRow("Page-ins / sec", String(format: "%.1f /s", m.pageins_per_sec))
                    infoRow("Page-outs / sec", String(format: "%.1f /s", m.pageouts_per_sec))
                }
            }
        }
        #endif
    }

    private var memoryCard: some View {
        let m = engine.snapshot?.memory
        let total = Double(max(1, m?.total_bytes ?? 1))
        let segs: [(Double, Color)] = [
            (Double(m?.app_bytes ?? 0) / total, engine.theme.accent),
            (Double(m?.wired_bytes ?? 0) / total, engine.theme.secondary),
            (Double(m?.compressed_bytes ?? 0) / total, Color(red: 0.96, green: 0.80, blue: 0.28)),
            (Double(m?.cached_files_bytes ?? 0) / total, Color(red: 0.28, green: 0.84, blue: 0.64)),
        ]
        return GlassCard(
            theme: engine.theme,
            title: "Memory",
            trailing: m.map { "\(OStatFmt.bytes($0.used_bytes)) / \(OStatFmt.bytes($0.total_bytes))" } ?? "--"
        ) {
            HStack(spacing: 16) {
                MultiSegmentRingView(
                    segments: segs,
                    lineWidth: 9,
                    centerText: m.map { String(format: "%.0f%%", $0.used_pct) } ?? "--",
                    subtitle: m?.pressure_level ?? "Normal",
                    textColor: engine.theme.primaryText
                )
                .frame(width: 86, height: 86)

                VStack(alignment: .leading, spacing: 6) {
                    statDot("App", OStatFmt.bytes(m?.app_bytes ?? 0), engine.theme.accent)
                    statDot("Wired", OStatFmt.bytes(m?.wired_bytes ?? 0), engine.theme.secondary)
                    statDot("Compressed", OStatFmt.bytes(m?.compressed_bytes ?? 0), Color(red: 0.96, green: 0.80, blue: 0.28))
                    statDot("Cached", OStatFmt.bytes(m?.cached_files_bytes ?? 0), Color(red: 0.28, green: 0.84, blue: 0.64))
                }
                Spacer()
            }
        }
    }

    // MARK: Storage

    private var storageSection: some View {
        #if os(tvOS)
        storageCard.frame(maxWidth: 960)
        #else
        storageCard
        #endif
    }

    private var storageCard: some View {
        let vols = engine.snapshot?.disks.volumes ?? []
        return GlassCard(theme: engine.theme, title: "Storage", trailing: vols.first.map { $0.fs_type } ?? "APFS") {
            ForEach(vols) { v in
                HStack(spacing: 14) {
                    RingGauge(
                        fraction: v.used_pct / 100.0,
                        lineWidth: 7,
                        tint: engine.theme.accent,
                        track: Color.white.opacity(0.10),
                        valueText: String(format: "%.0f%%", v.used_pct),
                        label: "",
                        textColor: engine.theme.primaryText
                    )
                    .frame(width: 58, height: 58)

                    VStack(alignment: .leading, spacing: 3) {
                        Text(v.name)
                            .font(.system(size: 14, weight: .semibold))
                        Text("\(OStatFmt.bytes(v.free_bytes)) available of \(OStatFmt.bytes(v.total_bytes))")
                            .font(.caption)
                            .foregroundStyle(engine.theme.secondaryText)
                        Text("Used: \(OStatFmt.bytes(v.used_bytes)) · \(v.fs_type)")
                            .font(.caption2.monospaced())
                            .foregroundStyle(engine.theme.secondaryText)
                    }
                    Spacer()
                }
            }
        }
    }

    // MARK: Network

    private var networkSection: some View {
        #if os(tvOS)
        HStack(alignment: .top, spacing: 24) {
            networkCard.frame(maxWidth: .infinity)
            if let ifaces = engine.snapshot?.network.interfaces, !ifaces.isEmpty {
                GlassCard(theme: engine.theme, title: "Interfaces") {
                    ForEach(ifaces) { iface in
                        VStack(alignment: .leading, spacing: 6) {
                            HStack {
                                Text(iface.name + (iface.is_primary ? " ★" : ""))
                                    .font(.system(size: 18, weight: .bold))
                                Spacer()
                                Text(iface.ipv4 ?? iface.ipv6 ?? "No IP")
                                    .font(.system(size: 16, design: .monospaced))
                                    .foregroundStyle(engine.theme.secondaryText)
                            }
                            HStack {
                                Text("Total ↓ \(OStatFmt.bytes(iface.total_rx_bytes))")
                                Spacer()
                                Text("Total ↑ \(OStatFmt.bytes(iface.total_tx_bytes))")
                            }
                            .font(.system(size: 14, design: .monospaced))
                            .foregroundStyle(engine.theme.secondaryText)
                        }
                        .padding(.vertical, 6)
                    }
                }
                .frame(maxWidth: .infinity)
            }
        }
        #else
        VStack(spacing: 14) {
            networkCard
            if let ifaces = engine.snapshot?.network.interfaces, !ifaces.isEmpty {
                GlassCard(theme: engine.theme, title: "Interfaces") {
                    ForEach(ifaces) { iface in
                        VStack(alignment: .leading, spacing: 4) {
                            HStack {
                                Text(iface.name + (iface.is_primary ? " ★" : ""))
                                    .font(.system(size: 13, weight: .bold))
                                Spacer()
                                Text(iface.ipv4 ?? iface.ipv6 ?? "No IP")
                                    .font(.system(size: 12, design: .monospaced))
                                    .foregroundStyle(engine.theme.secondaryText)
                            }
                            HStack {
                                Text("Total ↓ \(OStatFmt.bytes(iface.total_rx_bytes))")
                                Spacer()
                                Text("Total ↑ \(OStatFmt.bytes(iface.total_tx_bytes))")
                            }
                            .font(.caption2.monospaced())
                            .foregroundStyle(engine.theme.secondaryText)
                        }
                        .padding(.vertical, 4)
                    }
                }
            }
        }
        #endif
    }

    private var networkCard: some View {
        let net = engine.snapshot?.network
        let series = engine.selectedRange == .live ? engine.netHistory : engine.rangeNetSeries
        return GlassCard(
            theme: engine.theme,
            title: "Network",
            trailing: net?.primary_interface ?? "Offline"
        ) {
            HStack {
                VStack(alignment: .leading) {
                    Text(OStatFmt.rate(net?.total_rx_bytes_per_sec ?? 0))
                        .font(.system(size: 15, weight: .bold, design: .monospaced))
                    Text("● Download").font(.caption2).foregroundStyle(engine.theme.accent)
                }
                Spacer()
                VStack(alignment: .trailing) {
                    Text(OStatFmt.rate(net?.total_tx_bytes_per_sec ?? 0))
                        .font(.system(size: 15, weight: .bold, design: .monospaced))
                    Text("● Upload").font(.caption2).foregroundStyle(engine.theme.secondary)
                }
            }
            MirroredWaveformView(
                series: series,
                topColor: engine.theme.accent,
                bottomColor: engine.theme.secondary,
                maxBars: 48
            )
            .frame(height: 76)
            .padding(6)
            .background(RoundedRectangle(cornerRadius: 12).fill(Color.black.opacity(engine.theme.isLight ? 0.06 : 0.28)))

            if let ip = engine.publicIp {
                infoRow("Public IP", ip)
            }
        }
    }

    // MARK: Thermal & Sensors

    private var thermalSection: some View {
        #if os(tvOS)
        HStack(alignment: .top, spacing: 24) {
            thermalCard.frame(maxWidth: .infinity)
            powerCard.frame(maxWidth: .infinity)
        }
        #else
        thermalCard
        #endif
    }

    private var thermalCard: some View {
        let tint: Color = engine.thermalFraction > 0.75 ? .red : (engine.thermalFraction > 0.45 ? .orange : Color(red: 0.32, green: 0.86, blue: 0.54))
        return GlassCard(theme: engine.theme, title: "Thermal & GPU", trailing: engine.thermalLabel) {
            HStack(spacing: 16) {
                RingGauge(
                    fraction: engine.thermalFraction,
                    lineWidth: 7,
                    tint: tint,
                    track: Color.white.opacity(0.10),
                    valueText: String(format: "%.0f%%", engine.thermalFraction * 100),
                    label: "THERM",
                    textColor: engine.theme.primaryText
                )
                .frame(width: 68, height: 68)

                VStack(alignment: .leading, spacing: 6) {
                    infoRow("Thermal State", engine.thermalLabel)
                    infoRow("Metal GPU", engine.metalGpuName)
                    infoRow("Device", engine.deviceName)
                }
            }
        }
    }

    // MARK: Battery & Power

    private var powerSection: some View {
        #if os(tvOS)
        powerCard.frame(maxWidth: 960)
        #else
        powerCard
        #endif
    }

    private var powerCard: some View {
        let tint: Color = engine.nativeBatteryPct < 20 ? .red : Color(red: 0.32, green: 0.86, blue: 0.54)
        return GlassCard(theme: engine.theme, title: "Battery & Power", trailing: engine.nativeBatteryState) {
            HStack(spacing: 16) {
                RingGauge(
                    fraction: engine.nativeBatteryPct / 100.0,
                    lineWidth: 8,
                    tint: tint,
                    track: Color.white.opacity(0.10),
                    valueText: String(format: "%.0f%%", engine.nativeBatteryPct),
                    label: engine.nativeBatteryCharging ? "CHG" : "BAT",
                    textColor: engine.theme.primaryText
                )
                .frame(width: 72, height: 72)

                VStack(alignment: .leading, spacing: 6) {
                    infoRow("Power Source", engine.nativeBatteryState)
                    infoRow("Low Power Mode", engine.lowPowerMode ? "Enabled" : "Off")
                    if let up = engine.snapshot?.cpu.uptime_secs {
                        infoRow("Session Uptime", OStatFmt.uptime(up))
                    }
                }
            }
        }
    }

    // MARK: Weather

    private var weatherSection: some View {
        #if os(tvOS)
        HStack(alignment: .top, spacing: 24) {
            VStack(spacing: 20) {
                weatherCard
                astronomyCard
            }
            .frame(maxWidth: .infinity)
            if !engine.weather.daily.isEmpty {
                GlassCard(theme: engine.theme, title: "7-Day Forecast") {
                    ForEach(Array(engine.weather.daily.enumerated()), id: \.offset) { _, day in
                        HStack {
                            Text(day.0).font(.system(size: 18, weight: .semibold)).frame(width: 90, alignment: .leading)
                            Spacer()
                            Text("\(day.3)% 💧").font(.system(size: 16, design: .monospaced)).foregroundStyle(engine.theme.accent)
                            Spacer()
                            Text("\(OStatFmt.temp(day.1, fahrenheit: engine.fahrenheit)) / \(OStatFmt.temp(day.2, fahrenheit: engine.fahrenheit))")
                                .font(.system(size: 17, weight: .semibold, design: .monospaced))
                        }
                        .padding(.vertical, 4)
                    }
                }
                .frame(maxWidth: .infinity)
            }
        }
        #else
        VStack(spacing: 14) {
            weatherCard
            if !engine.weather.daily.isEmpty {
                GlassCard(theme: engine.theme, title: "7-Day Forecast") {
                    ForEach(Array(engine.weather.daily.enumerated()), id: \.offset) { _, day in
                        HStack {
                            Text(day.0).font(.system(size: 13, weight: .semibold)).frame(width: 64, alignment: .leading)
                            Spacer()
                            Text("\(day.3)% 💧").font(.caption.monospaced()).foregroundStyle(engine.theme.accent)
                            Spacer()
                            Text("\(OStatFmt.temp(day.1, fahrenheit: engine.fahrenheit)) / \(OStatFmt.temp(day.2, fahrenheit: engine.fahrenheit))")
                                .font(.system(size: 12, weight: .semibold, design: .monospaced))
                        }
                    }
                }
            }
        }
        #endif
    }

    private var weatherCard: some View {
        let w = engine.weather
        return GlassCard(theme: engine.theme, title: "Weather", trailing: w.location) {
            HStack(spacing: 14) {
                Image(systemName: w.isDay ? "sun.max.fill" : "moon.stars.fill")
                    .font(.system(size: 36))
                    .foregroundStyle(Color(red: 0.99, green: 0.82, blue: 0.30))
                VStack(alignment: .leading, spacing: 2) {
                    Text(w.available ? OStatFmt.temp(w.tempC, fahrenheit: engine.fahrenheit) : "--")
                        .font(.system(size: 28, weight: .bold, design: .rounded))
                    Text(w.condition)
                        .font(.subheadline)
                        .foregroundStyle(engine.theme.secondaryText)
                }
                Spacer()
                if w.available {
                    VStack(alignment: .trailing, spacing: 4) {
                        Text("H: \(OStatFmt.temp(w.highC, fahrenheit: engine.fahrenheit))  L: \(OStatFmt.temp(w.lowC, fahrenheit: engine.fahrenheit))")
                        Text("Humidity \(w.humidity)% · \(String(format: "%.0f", w.windKmh)) km/h")
                    }
                    .font(.caption.monospaced())
                    .foregroundStyle(engine.theme.secondaryText)
                }
            }
        }
    }

    // MARK: Astronomy

    private var astronomySection: some View {
        #if os(tvOS)
        astronomyCard.frame(maxWidth: 960)
        #else
        astronomyCard
        #endif
    }

    private var astronomyCard: some View {
        let a = engine.snapshot?.astronomy
        return GlassCard(theme: engine.theme, title: "Astronomy", trailing: a?.moon_phase_name ?? "Moon") {
            HStack(spacing: 16) {
                MoonPhaseDisc(phase: a?.moon_phase ?? 0.5)
                    .frame(width: 66, height: 66)
                VStack(alignment: .leading, spacing: 6) {
                    infoRow("Illumination", a.map { String(format: "%.0f%%", $0.moon_illumination_pct) } ?? "--")
                    infoRow("Sunrise", a?.sunrise ?? "--")
                    infoRow("Sunset", a?.sunset ?? "--")
                    infoRow("Golden Hour", a?.golden_hour_evening ?? "--")
                }
            }
        }
    }

    // MARK: Time & World Clocks

    private var timeSection: some View {
        let zones: [(String, Int)] = [
            ("Cupertino", -8),
            ("New York", -5),
            ("London", 0),
            ("Tokyo", 9),
            ("Sydney", 11),
        ]
        return GlassCard(theme: engine.theme, title: "World Clocks") {
            TimelineView(.periodic(from: .now, by: 1)) { ctx in
                VStack(spacing: 10) {
                    Text(ctx.date, style: .time)
                        .font(.system(size: 34, weight: .bold, design: .monospaced))
                    Text(ctx.date.formatted(date: .complete, time: .omitted))
                        .font(.caption)
                        .foregroundStyle(engine.theme.secondaryText)
                    Divider().opacity(0.25)
                    ForEach(zones, id: \.0) { city, off in
                        let tz = TimeZone(secondsFromGMT: off * 3600) ?? .current
                        let df = DateFormatter()
                        let formatted: String = {
                            df.timeZone = tz
                            df.dateFormat = "HH:mm"
                            return df.string(from: ctx.date)
                        }()
                        infoRow(city, formatted)
                    }
                }
            }
        }
        #if os(tvOS)
        .frame(maxWidth: 960)
        #endif
    }

    // MARK: Settings Studio

    private var settingsSection: some View {
        #if os(tvOS)
        HStack(alignment: .top, spacing: 28) {
            GlassCard(theme: engine.theme, title: "Liquid Glass Theme") {
                VStack(spacing: 10) {
                    ForEach(OStatTheme.allCases) { th in
                        let selected = engine.theme == th
                        Button {
                            withAnimation(.easeInOut(duration: 0.25)) {
                                engine.theme = th
                            }
                        } label: {
                            HStack(spacing: 14) {
                                Circle()
                                    .fill(th.accent)
                                    .overlay(Circle().strokeBorder(Color.white.opacity(0.65), lineWidth: 1.5))
                                    .frame(width: 18, height: 18)
                                Circle()
                                    .fill(th.secondary)
                                    .overlay(Circle().strokeBorder(Color.white.opacity(0.65), lineWidth: 1.5))
                                    .frame(width: 18, height: 18)
                                Text(th.rawValue)
                                    .font(.system(size: 20, weight: .semibold, design: .rounded))
                                    .foregroundStyle(selected ? Color.white : engine.theme.primaryText)
                                Spacer()
                                if selected {
                                    Image(systemName: "checkmark.circle.fill")
                                        .font(.system(size: 20))
                                        .foregroundStyle(Color.white)
                                }
                            }
                            .padding(.horizontal, 18)
                            .padding(.vertical, 14)
                        }
                        .buttonStyle(LiquidGlassFocusButtonStyle(active: selected, accent: engine.theme.accent, cornerRadius: 14, focusScale: 1.0))
                        .tvGlassFocusClean()
                    }
                }
            }
            .frame(maxWidth: .infinity)

            GlassCard(theme: engine.theme, title: "Units & Telemetry") {
                VStack(alignment: .leading, spacing: 18) {
                    HStack {
                        Text("Temperature Scale")
                            .font(.system(size: 18, weight: .medium))
                            .foregroundStyle(engine.theme.secondaryText)
                        Spacer()
                        HStack(spacing: 12) {
                            Button {
                                engine.fahrenheit = false
                            } label: {
                                Text("°C")
                                    .font(.system(size: 18, weight: .bold, design: .rounded))
                                    .foregroundStyle(!engine.fahrenheit ? Color.white : engine.theme.primaryText)
                                    .padding(.horizontal, 22)
                                    .padding(.vertical, 10)
                            }
                            .buttonStyle(LiquidGlassFocusButtonStyle(active: !engine.fahrenheit, accent: engine.theme.accent, cornerRadius: 12, focusScale: 1.04))
                            .tvGlassFocusClean()

                            Button {
                                engine.fahrenheit = true
                            } label: {
                                Text("°F")
                                    .font(.system(size: 18, weight: .bold, design: .rounded))
                                    .foregroundStyle(engine.fahrenheit ? Color.white : engine.theme.primaryText)
                                    .padding(.horizontal, 22)
                                    .padding(.vertical, 10)
                            }
                            .buttonStyle(LiquidGlassFocusButtonStyle(active: engine.fahrenheit, accent: engine.theme.accent, cornerRadius: 12, focusScale: 1.04))
                            .tvGlassFocusClean()
                        }
                    }
                    Divider().opacity(0.22)
                    infoRow("Backend Engine", "Pure Rust (ostat-core + SQLite)")
                    infoRow("Device", engine.deviceName)
                    infoRow("Metal GPU", engine.metalGpuName)
                    infoRow("License", "Apache-2.0 (100% Free)")
                }
            }
            .frame(maxWidth: .infinity)
        }
        #else
        VStack(spacing: 14) {
            GlassCard(theme: engine.theme, title: "Liquid Glass Theme") {
                ForEach(OStatTheme.allCases) { th in
                    let selected = engine.theme == th
                    Button {
                        withAnimation(.easeInOut(duration: 0.25)) {
                            engine.theme = th
                        }
                    } label: {
                        HStack {
                            Circle().fill(th.accent).frame(width: 12, height: 12)
                            Circle().fill(th.secondary).frame(width: 12, height: 12)
                            Text(th.rawValue)
                                .font(.system(size: 14, weight: .medium))
                                .foregroundStyle(selected ? Color.white : engine.theme.primaryText)
                            Spacer()
                            if selected {
                                Image(systemName: "checkmark.circle.fill")
                                    .foregroundStyle(Color.white)
                            }
                        }
                        .padding(.horizontal, 12)
                        .padding(.vertical, 8)
                    }
                    .buttonStyle(LiquidGlassFocusButtonStyle(active: selected, accent: engine.theme.accent.opacity(0.55), cornerRadius: 12, focusScale: 1.0))
                    .tvGlassFocusClean()
                }
            }

            GlassCard(theme: engine.theme, title: "Units & Telemetry") {
                Toggle("Use Fahrenheit (°F)", isOn: $engine.fahrenheit)
                    .tint(engine.theme.accent)
                infoRow("Backend Engine", "Pure Rust (ostat-core + SQLite)")
                infoRow("License", "Apache-2.0 (100% Free)")
            }
        }
        #endif
    }

    // MARK: Helper Views

    private func statDot(_ label: String, _ value: String, _ color: Color) -> some View {
        #if os(tvOS)
        let dotSz: CGFloat = 9
        let fontSz: CGFloat = 15
        #else
        let dotSz: CGFloat = 6.5
        let fontSz: CGFloat = 11
        #endif
        return HStack(spacing: 6) {
            Circle().fill(color).frame(width: dotSz, height: dotSz)
            Text(label)
                .font(.system(size: fontSz, weight: .medium))
                .foregroundStyle(engine.theme.secondaryText)
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)
            Text(value)
                .font(.system(size: fontSz, weight: .bold, design: .monospaced))
                .foregroundStyle(engine.theme.primaryText)
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)
        }
    }

    private func infoRow(_ label: String, _ value: String) -> some View {
        #if os(tvOS)
        let fontSz: CGFloat = 16
        #else
        let fontSz: CGFloat = 12
        #endif
        return HStack(spacing: 12) {
            Text(label)
                .font(.system(size: fontSz, weight: .medium))
                .foregroundStyle(engine.theme.secondaryText)
                .lineLimit(1)
            Spacer(minLength: 8)
            Text(value)
                .font(.system(size: fontSz, weight: .semibold, design: .monospaced))
                .foregroundStyle(engine.theme.primaryText)
                .lineLimit(1)
                .minimumScaleFactor(0.8)
        }
    }
}
