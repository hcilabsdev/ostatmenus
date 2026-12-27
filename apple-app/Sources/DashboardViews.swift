import SwiftUI
import UniformTypeIdentifiers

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
                        ? (isFocused ? accent.opacity(0.96) : accent)
                        : (isFocused ? accent.opacity(0.42) : Color.white.opacity(0.09))
                )
            )
            .overlay(
                shape.strokeBorder(
                    isFocused
                        ? Color.white
                        : (active ? Color.white.opacity(0.36) : Color.white.opacity(0.14)),
                    lineWidth: isFocused ? 3.0 : 1.0
                )
            )
            .shadow(
                color: isFocused ? accent.opacity(0.65) : .clear,
                radius: 16,
                y: 4
            )
            .scaleEffect(configuration.isPressed ? 0.97 : (isFocused ? focusScale : 1.0))
            .animation(.spring(response: 0.22, dampingFraction: 0.80), value: isFocused)
            .animation(.easeOut(duration: 0.12), value: configuration.isPressed)
    }
}

#if os(tvOS)
/// High-contrast tvOS focus wrapper for inline pill/card buttons that already paint their own background.
/// Prevents tvOS's default bright-white focus halo from blowing out white labels.
struct OStatTVControlFocusStyle: ButtonStyle {
    var cornerRadius: CGFloat = 999
    var focusScale: CGFloat = 1.04
    @Environment(\.isFocused) private var isFocused

    func makeBody(configuration: Configuration) -> some View {
        let shape = RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
        return configuration.label
            .overlay(
                shape.fill(isFocused ? Color.white.opacity(0.14) : Color.clear)
            )
            .overlay(
                shape.strokeBorder(
                    isFocused ? Color.white : Color.clear,
                    lineWidth: isFocused ? 3.0 : 0
                )
            )
            .shadow(
                color: isFocused ? Color(red: 0.35, green: 0.65, blue: 1.0).opacity(0.60) : .clear,
                radius: 14,
                y: 4
            )
            .scaleEffect(configuration.isPressed ? 0.97 : (isFocused ? focusScale : 1.0))
            .animation(.spring(response: 0.20, dampingFraction: 0.82), value: isFocused)
            .animation(.easeOut(duration: 0.10), value: configuration.isPressed)
    }
}
#endif

#if os(tvOS)
/// tvOS-aware TextField that switches to crisp black ink whenever Apple TV focuses it on a white pill.
struct OStatTextField: View {
    let placeholder: String
    @Binding var text: String
    let theme: OStatTheme
    var fontSize: CGFloat = 18
    @FocusState private var isFocused: Bool

    var body: some View {
        TextField(
            "",
            text: $text,
            prompt: Text(placeholder)
                .foregroundStyle(isFocused ? Color.black.opacity(0.55) : theme.secondaryText)
        )
        .focused($isFocused)
        .font(.system(size: fontSize, weight: .semibold, design: .monospaced))
        .foregroundStyle(isFocused ? Color.black : theme.primaryText)
        .tint(theme.accent)
    }
}
#endif

extension View {
    @ViewBuilder
    func tvGlassFocusClean() -> some View {
        #if os(tvOS)
        self.focusEffectDisabled()
        #else
        self
        #endif
    }

    @ViewBuilder
    func ostatButtonStyle(cornerRadius: CGFloat = 999, focusScale: CGFloat = 1.04) -> some View {
        #if os(tvOS)
        self
            .buttonStyle(OStatTVControlFocusStyle(cornerRadius: cornerRadius, focusScale: focusScale))
            .focusEffectDisabled()
        #else
        self.buttonStyle(.plain)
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
                    if engine.vpnActive {
                        tickerPill(
                            module: .network,
                            icon: "lock.shield.fill",
                            title: "VPN",
                            value: "ON",
                            tint: Color(red: 0.22, green: 0.86, blue: 0.64)
                        )
                    }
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
        let fontSize: CGFloat = 19
        let hPad: CGFloat = 20
        let vPad: CGFloat = 10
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
    var onSelectModule: ((OStatModule) -> Void)? = nil
    @State private var networkSubTab: Int = 0 // 0 = Traffic, 1 = Info, 2 = LAN, 3 = Tools, 4 = Speed, 5 = Open Ports
    @State private var trafficSankeyMode: Int = 0 // 0 Hosts (Default), 1 Interfaces (Boot), 2 Live Rate
    @State private var lanSubMode: Int = 0 // 0 = Hosts, 1 = Bonjour, 2 = UPnP
    @State private var lanSubnetInput: String = ""
    @State private var netToolKind: Int = 0 // 0 = Ping, 1 = Route, 2 = Ports, 3 = Whois, 4 = DNS
    @State private var portScanMode: String = "common" // "common" or "all"
    @State private var pingProtocol: String = "ICMP"
    @State private var pingCount: Int = 10 // 0 = continuous
    @State private var pingIntervalMs: Int = 500
    @State private var pingPayload: Int = 56
    @State private var pingDf: Bool = false
    @State private var pingPort: Int = 443
    @State private var netToolHost: String = "1.1.1.1"
    @State private var dnsRecordType: String = "ALL"
    @State private var dnsServerInput: String = ""
    @State private var showMacBrowserSheet: Bool = false
    @State private var macInput: String = "00:00:5e:00:53:01"
    @State private var showIpCalcSheet: Bool = false
    @State private var ipCalcInput: String = "198.51.100.10/24"
    @State private var ipCalcSplitPrefix: Int = 25
    @State private var ipCalcSupernetOther: String = ""
    @State private var ipCalcMemberTest: String = ""
    @State private var expandedLanHostIp: String? = nil
    @State private var expandedBonjourType: String? = nil
    @State private var expandedUpnpId: String? = nil
    @State private var selectedRouteHopId: String? = nil
    @State private var storageSubTab: Int = 0 // 0 = Overview, 1 = Space Map, 2 = File Locks, 3 = Speed Test
    @State private var cpuSubTab: Int = 0 // 0 = Overview, 1 = Activity Monitor, 2 = 5-Min Triage
    @State private var expandedTriageStep: Int? = nil
    @State private var benchVolIdx: Int = 0
    @State private var benchMode: String = "sequential" // sequential | random | mixed
    @State private var benchSizeMb: Int = 128
    @State private var benchDirectIo: Bool = true
    @State private var speedTestMode: Int = 0 // 0 = Internet (Cloudflare), 1 = LAN / iPerf3
    @State private var iperfHost: String = "127.0.0.1"
    @State private var iperfPort: String = "5201"
    @State private var iperfParallel: Int = 2
    @State private var iperfDuration: Int = 4
    @State private var iperfMode: String = "both" // "both" | "download" | "upload"
    @State private var procSort: Int = 0 // 0 = CPU, 1 = Size, 2 = Threads, 3 = Time
    @State private var expandedProcId: String? = nil
    @State private var selectedTreemapRect: TreemapRect? = nil
    @State private var fullscreenSankeyMode: Int? = nil // 0=FileLocks, 1=OpenPorts, 2=TrafficFlow
    @State private var showFullscreenTreemap: Bool = false
    @State private var showFolderPicker: Bool = false
    @State private var copiedHint: String? = nil
    #if os(tvOS)
    @FocusState private var tvLanCidrFocused: Bool
    @FocusState private var tvNetToolHostFocused: Bool
    #endif

    var body: some View {
        let t = engine.theme
        #if os(tvOS)
        let stackSpacing: CGFloat = 20
        let padH: CGFloat = 8
        let padV: CGFloat = 6
        Group {
            if module == .overview {
                tvOverviewCommandCenter
                    .padding(.horizontal, padH)
                    .padding(.vertical, padV)
            } else {
                ScrollView {
                    VStack(spacing: stackSpacing) {
                        switch module {
                        case .overview: tvOverviewCommandCenter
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
                    .padding(.horizontal, padH)
                    .padding(.vertical, padV)
                }
            }
        }
        .foregroundStyle(t.primaryText)
        #if targetEnvironment(simulator)
        .onAppear {
            if let subStr = ProcessInfo.processInfo.environment["OSTAT_AUDIT_SUBTAB"], let sub = Int(subStr) {
                cpuSubTab = sub
                storageSubTab = sub
                networkSubTab = sub
                if module == .network && sub == 1 { engine.refreshNetworkAnalyzerInfo() }
                if module == .network && sub == 5 { engine.runOnDemandInspect() }
                if module == .storage && sub == 1 { engine.runOnDemandSpaceMap() }
                if module == .storage && sub == 2 { engine.runOnDemandInspect() }
            }
        }
        #endif
        #else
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
        #endif
    }

    #if os(tvOS)
    /// Zero-scroll single-screen 3x2 Apple TV Living-Room Command Center.
    /// Every tile is a Siri-Remote-focusable button that jumps directly to its detail screen.
    private var tvOverviewCommandCenter: some View {
        let s = engine.snapshot
        let ins = s?.insights
        let score = ins?.health_score ?? 100
        let healthTint: Color = score >= 80
            ? Color(red: 0.30, green: 0.86, blue: 0.56)
            : (score >= 58 ? Color(red: 0.99, green: 0.78, blue: 0.28) : Color(red: 0.96, green: 0.36, blue: 0.48))
        let cpuSeries = engine.selectedRange == .live ? engine.cpuHistory : engine.rangeCpuSeries
        let netSeries = engine.selectedRange == .live ? engine.netHistory : engine.rangeNetSeries
        let mem = s?.memory
        let memTotal = Double(max(1, mem?.total_bytes ?? 1))
        let memSegs: [(Double, Color)] = [
            (Double(mem?.app_bytes ?? 0) / memTotal, engine.theme.accent),
            (Double(mem?.wired_bytes ?? 0) / memTotal, engine.theme.secondary),
            (Double(mem?.compressed_bytes ?? 0) / memTotal, Color(red: 0.96, green: 0.80, blue: 0.28)),
            (Double(mem?.cached_files_bytes ?? 0) / memTotal, Color(red: 0.28, green: 0.84, blue: 0.64)),
        ]
        let vol = s?.disks.volumes.first
        let thermTint: Color = engine.thermalFraction > 0.75 ? .red : (engine.thermalFraction > 0.45 ? .orange : Color(red: 0.32, green: 0.86, blue: 0.54))

        return VStack(spacing: 22) {
            // Row 1: Health · CPU & GPU · Memory
            HStack(spacing: 22) {
                tvOverviewTile(title: "System Health", trailing: ins?.grade ?? "Optimal", target: .cpu, subTab: 2) {
                    HStack(spacing: 18) {
                        RingGauge(
                            fraction: Double(score) / 100.0,
                            lineWidth: 12,
                            tint: healthTint,
                            track: Color.white.opacity(0.10),
                            valueText: "\(score)",
                            label: "HEALTH",
                            textColor: engine.theme.primaryText
                        )
                        .frame(width: 110, height: 110)

                        VStack(alignment: .leading, spacing: 8) {
                            Text(ins?.bottleneck ?? "Balanced")
                                .font(.system(size: 21, weight: .bold))
                                .foregroundStyle(engine.theme.primaryText)
                                .lineLimit(1)
                            Text(ins?.findings.first?.title ?? "All subsystems nominal")
                                .font(.system(size: 16, weight: .medium))
                                .foregroundStyle(engine.theme.secondaryText)
                                .lineLimit(2)
                            Text("10-Step Triage →")
                                .font(.system(size: 16, weight: .bold))
                                .foregroundStyle(engine.theme.accent)
                                .lineLimit(1)
                        }
                        Spacer(minLength: 0)
                    }
                }

                tvOverviewTile(title: "CPU & GPU", trailing: s.map { String(format: "%.0f%%", $0.cpu.total_pct) } ?? "--", target: .cpu, subTab: 0) {
                    VStack(alignment: .leading, spacing: 12) {
                        StackedHistogramView(
                            series: cpuSeries,
                            userColor: engine.theme.accent,
                            sysColor: engine.theme.secondary,
                            maxBars: 36
                        )
                        .frame(height: 112)
                        .padding(6)
                        .background(RoundedRectangle(cornerRadius: 12).fill(Color.black.opacity(0.28)))

                        HStack(spacing: 14) {
                            statDot("User", String(format: "%.0f%%", s?.cpu.user_pct ?? 0), engine.theme.accent)
                            statDot("Sys", String(format: "%.0f%%", s?.cpu.system_pct ?? 0), engine.theme.secondary)
                        }
                    }
                }

                tvOverviewTile(title: "Memory", trailing: mem.map { String(format: "%.0f%%", $0.used_pct) } ?? "--", target: .memory, subTab: 0) {
                    HStack(spacing: 16) {
                        MultiSegmentRingView(
                            segments: memSegs,
                            lineWidth: 12,
                            centerText: mem.map { String(format: "%.0f%%", $0.used_pct) } ?? "--",
                            subtitle: mem?.pressure_level ?? "Normal",
                            textColor: engine.theme.primaryText
                        )
                        .frame(width: 110, height: 110)

                        VStack(alignment: .leading, spacing: 6) {
                            statDot("App", OStatFmt.bytes(mem?.app_bytes ?? 0), engine.theme.accent)
                            statDot("Wired", OStatFmt.bytes(mem?.wired_bytes ?? 0), engine.theme.secondary)
                            statDot("Comp", OStatFmt.bytes(mem?.compressed_bytes ?? 0), Color(red: 0.96, green: 0.80, blue: 0.28))
                        }
                        Spacer(minLength: 0)
                    }
                }
            }
            .frame(maxHeight: .infinity)
            .focusSection()

            // Row 2: Storage · Network · Thermal & Weather
            HStack(spacing: 22) {
                tvOverviewTile(title: "Storage", trailing: vol?.fs_type ?? "APFS", target: .storage, subTab: 0) {
                    HStack(spacing: 18) {
                        RingGauge(
                            fraction: (vol?.used_pct ?? 0) / 100.0,
                            lineWidth: 12,
                            tint: Color(red: 0.30, green: 0.84, blue: 0.64),
                            track: Color.white.opacity(0.10),
                            valueText: vol.map { String(format: "%.0f%%", $0.used_pct) } ?? "--",
                            label: "USED",
                            textColor: engine.theme.primaryText
                        )
                        .frame(width: 110, height: 110)

                        VStack(alignment: .leading, spacing: 8) {
                            Text(vol.map { "\(OStatFmt.bytes($0.free_bytes)) Free" } ?? "--")
                                .font(.system(size: 21, weight: .bold))
                                .foregroundStyle(engine.theme.primaryText)
                                .lineLimit(1)
                            Text(vol.map { "of \(OStatFmt.bytes($0.total_bytes)) total" } ?? "")
                                .font(.system(size: 16, weight: .medium))
                                .foregroundStyle(engine.theme.secondaryText)
                            Text("Space Map & Speed Test →")
                                .font(.system(size: 15, weight: .bold))
                                .foregroundStyle(Color(red: 0.30, green: 0.84, blue: 0.64))
                        }
                        Spacer(minLength: 0)
                    }
                }

                tvOverviewTile(title: "Network", trailing: s?.network.primary_interface ?? "en0", target: .network, subTab: 0) {
                    VStack(alignment: .leading, spacing: 10) {
                        HStack {
                            Text("↓ \(OStatFmt.rate(s?.network.total_rx_bytes_per_sec ?? 0))")
                                .font(.system(size: 19, weight: .bold, design: .monospaced))
                                .foregroundStyle(engine.theme.accent)
                            Spacer()
                            Text("↑ \(OStatFmt.rate(s?.network.total_tx_bytes_per_sec ?? 0))")
                                .font(.system(size: 19, weight: .bold, design: .monospaced))
                                .foregroundStyle(engine.theme.secondary)
                        }
                        MirroredWaveformView(
                            series: netSeries,
                            topColor: engine.theme.accent,
                            bottomColor: engine.theme.secondary,
                            maxBars: 36
                        )
                        .frame(height: 100)
                        .padding(6)
                        .background(RoundedRectangle(cornerRadius: 12).fill(Color.black.opacity(0.28)))
                    }
                }

                tvOverviewTile(title: "Thermal & Weather", trailing: engine.thermalLabel, target: .thermal, subTab: 0) {
                    HStack(spacing: 18) {
                        RingGauge(
                            fraction: engine.thermalFraction,
                            lineWidth: 12,
                            tint: thermTint,
                            track: Color.white.opacity(0.10),
                            valueText: String(format: "%.0f%%", engine.thermalFraction * 100),
                            label: "THERM",
                            textColor: engine.theme.primaryText
                        )
                        .frame(width: 110, height: 110)

                        VStack(alignment: .leading, spacing: 8) {
                            if engine.weather.available {
                                Text("\(engine.weather.location) · \(OStatFmt.temp(engine.weather.tempC, fahrenheit: engine.fahrenheit))")
                                    .font(.system(size: 20, weight: .bold))
                                    .foregroundStyle(engine.theme.primaryText)
                                    .lineLimit(1)
                                Text(engine.weather.condition)
                                    .font(.system(size: 16, weight: .medium))
                                    .foregroundStyle(engine.theme.secondaryText)
                                    .lineLimit(1)
                            } else {
                                Text("Thermal: \(engine.thermalLabel)")
                                    .font(.system(size: 20, weight: .bold))
                                    .foregroundStyle(engine.theme.primaryText)
                            }
                            Text("Uptime: \(OStatFmt.uptime(s?.cpu.uptime_secs ?? 0))")
                                .font(.system(size: 15, weight: .semibold, design: .monospaced))
                                .foregroundStyle(engine.theme.accent)
                                .lineLimit(1)
                        }
                        Spacer(minLength: 0)
                    }
                }
            }
            .frame(maxHeight: .infinity)
            .focusSection()
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func tvOverviewTile<Content: View>(
        title: String,
        trailing: String,
        target: OStatModule,
        subTab: Int,
        @ViewBuilder content: @escaping () -> Content
    ) -> some View {
        Button {
            if target == .cpu { cpuSubTab = subTab }
            if target == .storage { storageSubTab = subTab }
            if target == .network { networkSubTab = subTab }
            if target == .cpu && subTab == 2 && engine.triageReport == nil {
                engine.runFirstFiveMinutesTriage()
            }
            onSelectModule?(target)
        } label: {
            GlassCard(theme: engine.theme, title: title, trailing: trailing) {
                VStack(alignment: .leading, spacing: 0) {
                    content()
                    Spacer(minLength: 0)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .ostatButtonStyle(cornerRadius: 24, focusScale: 1.03)
    }
    #endif

    // MARK: Overview (Responsive Multi-Column Grid for iPad/Vision Pro, Single Column for iPhone)

    private var overviewGrid: some View {
        #if os(tvOS)
        let cols = [
            GridItem(.flexible(), spacing: 24, alignment: .top),
            GridItem(.flexible(), spacing: 24, alignment: .top),
        ]
        let rowSpacing: CGFloat = 24
        #else
        let cols = [GridItem(.adaptive(minimum: 310), spacing: 14, alignment: .top)]
        let rowSpacing: CGFloat = 14
        #endif
        return LazyVGrid(columns: cols, spacing: rowSpacing) {
            insightsCard
            firstFiveMinutesTriageCard
            cpuCard
            memoryCard
            storageCard
            networkCard
            thermalCard
            #if !os(tvOS)
            powerCard
            #endif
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
                    lineWidth: {
                        #if os(tvOS)
                        return 12
                        #else
                        return 8
                        #endif
                    }(),
                    tint: tint,
                    track: Color.white.opacity(0.10),
                    valueText: "\(score)",
                    label: "HEALTH",
                    textColor: engine.theme.primaryText
                )
                #if os(tvOS)
                .frame(width: 112, height: 112)
                #else
                .frame(width: 72, height: 72)
                #endif

                VStack(alignment: .leading, spacing: 6) {
                    infoRow("Constraint", bottleneck)
                    if let first = findings.first {
                        HStack(alignment: .top, spacing: 8) {
                            Circle()
                                .fill(severityColor(first.severity))
                                .frame(width: 9, height: 9)
                                .padding(.top, 7)
                            VStack(alignment: .leading, spacing: 4) {
                                Text(first.title)
                                    #if os(tvOS)
                                    .font(.system(size: 20, weight: .semibold))
                                    #else
                                    .font(.system(size: 13, weight: .semibold))
                                    #endif
                                    .foregroundStyle(engine.theme.primaryText)
                                    .lineLimit(1)
                                Text(first.detail)
                                    #if os(tvOS)
                                    .font(.system(size: 17))
                                    #else
                                    .font(.system(size: 11))
                                    #endif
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

    private func triageStatusColor(_ status: String) -> Color {
        switch status {
        case "CRIT": return Color(red: 0.96, green: 0.36, blue: 0.48)
        case "WARN": return Color(red: 0.99, green: 0.74, blue: 0.26)
        case "LIMITED": return engine.theme.secondaryText
        default: return Color(red: 0.30, green: 0.86, blue: 0.56)
        }
    }

    /// Netflix "First 5 Minutes" (60s) 10-step USE-Method Triage Playbook Card
    private var firstFiveMinutesTriageCard: some View {
        let rep = engine.triageReport
        let trailing = rep.map { "\($0.overall_status) · \($0.health_score)/100" } ?? (engine.isRunningTriage ? "Running…" : "On-Demand")
        return GlassCard(theme: engine.theme, title: "First 5 Minutes · Analysis Playbook", trailing: trailing) {
            VStack(alignment: .leading, spacing: 10) {
                HStack(spacing: 12) {
                    VStack(alignment: .leading, spacing: 4) {
                        Text(rep?.primary_bottleneck ?? "10-Step USE Triage Playbook")
                            #if os(tvOS)
                            .font(.system(size: 20, weight: .bold))
                            #else
                            .font(.system(size: 13, weight: .bold))
                            #endif
                            .foregroundStyle(engine.theme.primaryText)
                            .lineLimit(1)
                        Text(rep?.summary ?? "10-step USE bottleneck & kernel triage on demand.")
                            #if os(tvOS)
                            .font(.system(size: 17))
                            #else
                            .font(.system(size: 11))
                            #endif
                            .foregroundStyle(engine.theme.secondaryText)
                            .lineLimit(2)
                    }
                    Spacer(minLength: 8)
                    Button {
                        engine.runFirstFiveMinutesTriage()
                    } label: {
                        HStack(spacing: 7) {
                            Image(systemName: engine.isRunningTriage ? "hourglass" : "play.fill")
                                #if os(tvOS)
                                .font(.system(size: 18, weight: .bold))
                                #else
                                .font(.system(size: 11, weight: .bold))
                                #endif
                            Text(engine.isRunningTriage ? "Running" : (rep == nil ? "Run 60s" : "Re-run"))
                                #if os(tvOS)
                                .font(.system(size: 19, weight: .bold))
                                #else
                                .font(.system(size: 12, weight: .bold))
                                #endif
                                .lineLimit(1)
                        }
                        #if os(tvOS)
                        .padding(.horizontal, 20)
                        .padding(.vertical, 12)
                        #else
                        .padding(.horizontal, 12)
                        .padding(.vertical, 8)
                        .background(Capsule().fill(engine.theme.accent))
                        #endif
                        .foregroundStyle(Color.white)
                        .fixedSize(horizontal: true, vertical: false)
                    }
                    #if os(tvOS)
                    .buttonStyle(LiquidGlassFocusButtonStyle(active: true, accent: engine.theme.accent, cornerRadius: 18, focusScale: 1.04))
                    .tvGlassFocusClean()
                    #else
                    .buttonStyle(.plain)
                    #endif
                }

                if let rep {
                    VStack(spacing: 6) {
                        ForEach(rep.checks) { chk in
                            let isOpen = expandedTriageStep == chk.step
                            let col = triageStatusColor(chk.status)
                            VStack(alignment: .leading, spacing: 6) {
                                Button {
                                    withAnimation(.easeInOut(duration: 0.18)) {
                                        expandedTriageStep = isOpen ? nil : chk.step
                                    }
                                } label: {
                                    HStack(spacing: 8) {
                                        Text(chk.status)
                                            .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                                            .foregroundStyle(col)
                                            .padding(.horizontal, 6)
                                            .padding(.vertical, 3)
                                            .background(RoundedRectangle(cornerRadius: 5).fill(col.opacity(0.18)))
                                            .fixedSize(horizontal: true, vertical: false)
                                        VStack(alignment: .leading, spacing: 1) {
                                            Text("\(chk.step). \(chk.command)")
                                                .font(.system(size: 12, weight: .bold, design: .monospaced))
                                                .foregroundStyle(engine.theme.primaryText)
                                                .lineLimit(1)
                                            Text(chk.headline)
                                                .font(.system(size: 10.5))
                                                .foregroundStyle(engine.theme.secondaryText)
                                                .lineLimit(1)
                                        }
                                        Spacer(minLength: 4)
                                        Image(systemName: isOpen ? "chevron.up" : "chevron.down")
                                            .font(.system(size: 10, weight: .semibold))
                                            .foregroundStyle(engine.theme.secondaryText)
                                    }
                                    .padding(.vertical, 6)
                                    .padding(.horizontal, 8)
                                    .background(RoundedRectangle(cornerRadius: 8).fill(Color.white.opacity(isOpen ? 0.09 : 0.04)))
                                }
                                #if os(tvOS)
                                .buttonStyle(LiquidGlassFocusButtonStyle(active: isOpen, accent: engine.theme.accent, cornerRadius: 8, focusScale: 1.0))
                                .tvGlassFocusClean()
                                #else
                                .buttonStyle(.plain)
                                #endif

                                if isOpen {
                                    VStack(alignment: .leading, spacing: 4) {
                                        ForEach(chk.metrics) { met in
                                            HStack {
                                                Text(met.key)
                                                    .font(.system(size: 11))
                                                    .foregroundStyle(engine.theme.secondaryText)
                                                Spacer()
                                                Text(met.value)
                                                    .font(.system(size: 11, weight: .semibold, design: .monospaced))
                                                    .foregroundStyle(engine.theme.primaryText)
                                                    .lineLimit(1)
                                            }
                                        }
                                        Text(chk.insight)
                                            .font(.system(size: 11))
                                            .foregroundStyle(engine.theme.accent)
                                            .padding(.top, 2)
                                        if let note = chk.scope_note {
                                            Text("Scope: \(note)")
                                                .font(.system(size: 10))
                                                .foregroundStyle(engine.theme.secondaryText)
                                        }
                                    }
                                    .padding(8)
                                    .background(RoundedRectangle(cornerRadius: 8).fill(Color.black.opacity(engine.theme.isLight ? 0.05 : 0.28)))
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // MARK: CPU & GPU (Overview + Activity Monitor + 5-Min Triage!)

    private var cpuSection: some View {
        #if os(tvOS)
        let iconSz: CGFloat = 20
        let textSz: CGFloat = 21
        let vPad: CGFloat = 14
        let hPad: CGFloat = 18
        let tabSpacing: CGFloat = 14
        #else
        let iconSz: CGFloat = 11
        let textSz: CGFloat = 11.5
        let vPad: CGFloat = 8
        let hPad: CGFloat = 5
        let tabSpacing: CGFloat = 6
        #endif
        return VStack(spacing: {
            #if os(tvOS)
            return 22
            #else
            return 14
            #endif
        }()) {
            HStack(spacing: tabSpacing) {
                ForEach([
                    (0, "Overview", "cpu"),
                    (1, "Activity", "list.bullet.rectangle.portrait"),
                    (2, "Triage", "stethoscope"),
                    (3, "Bench", "gauge.with.dots.needle.67percent"),
                ], id: \.0) { idx, title, icon in
                    let active = cpuSubTab == idx
                    Button {
                        withAnimation(.easeInOut(duration: 0.2)) {
                            cpuSubTab = idx
                        }
                        if idx == 2 && engine.triageReport == nil {
                            engine.runFirstFiveMinutesTriage()
                        }
                    } label: {
                        HStack(spacing: 8) {
                            Image(systemName: icon)
                                .font(.system(size: iconSz, weight: .semibold))
                            Text(title)
                                .font(.system(size: textSz, weight: .bold, design: .rounded))
                                .lineLimit(1)
                                .minimumScaleFactor(0.75)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, vPad)
                        .padding(.horizontal, hPad)
                        #if !os(tvOS)
                        .background(
                            Capsule().fill(active ? engine.theme.accent : Color.white.opacity(engine.theme.isLight ? 0.35 : 0.08))
                        )
                        #endif
                        .foregroundStyle(active ? Color.white : engine.theme.primaryText)
                    }
                    #if os(tvOS)
                    .buttonStyle(LiquidGlassFocusButtonStyle(active: active, accent: engine.theme.accent, cornerRadius: 18, focusScale: 1.03))
                    .tvGlassFocusClean()
                    #else
                    .buttonStyle(.plain)
                    #endif
                }
            }
            #if os(tvOS)
            .focusSection()
            #endif

            if cpuSubTab == 1 {
                activityMonitorSection
            } else if cpuSubTab == 2 {
                firstFiveMinutesTriageCard
            } else if cpuSubTab == 3 {
                systemBenchmarkSection
            } else {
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
                        VStack(spacing: 20) {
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
                            compactProcessPreviewCard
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
                        compactProcessPreviewCard
                        GlassCard(theme: engine.theme, title: "GPU & System", trailing: engine.metalGpuName) {
                            infoRow("Chip / Model", s.cpu.model_id)
                            infoRow("Load Average", String(format: "%.2f  %.2f  %.2f", s.cpu.load_1m, s.cpu.load_5m, s.cpu.load_15m))
                            infoRow("Uptime", OStatFmt.uptime(s.cpu.uptime_secs))
                        }
                    }
                }
                #endif
            }
        }
    }

    private func formatCpuTime(_ secs: Double) -> String {
        let s = max(0, Int(secs))
        if s >= 3600 { return String(format: "%dh%02dm", s / 3600, (s % 3600) / 60) }
        if s >= 60 { return String(format: "%dm%02ds", s / 60, s % 60) }
        return String(format: "%.1fs", max(0, secs))
    }

    private var compactProcessPreviewCard: some View {
        let procs = engine.snapshot?.processes
        let top = Array((procs?.top_cpu ?? []).prefix(5))
        return GlassCard(
            theme: engine.theme,
            title: "Processes & Threads",
            trailing: procs.map { "\($0.total_threads) threads" } ?? "—"
        ) {
            if top.isEmpty {
                Text("Sampling process & thread activity…")
                    .font(.caption)
                    .foregroundStyle(engine.theme.secondaryText)
            } else {
                VStack(spacing: 8) {
                    ForEach(top) { p in
                        HStack(spacing: 8) {
                            Circle()
                                .fill((p.state == "Running" || p.cpu_pct >= 0.5) ? Color(red: 0.28, green: 0.86, blue: 0.56) : engine.theme.secondaryText.opacity(0.5))
                                .frame(width: 6, height: 6)
                            VStack(alignment: .leading, spacing: 1) {
                                Text(p.name)
                                    .font(.system(size: 12, weight: .semibold))
                                    .lineLimit(1)
                                Text("PID \(p.pid) · \(p.threads)t · \(formatCpuTime(p.cpu_time_secs ?? 0))")
                                    .font(.system(size: 9.5, design: .monospaced))
                                    .foregroundStyle(engine.theme.secondaryText)
                            }
                            Spacer()
                            VStack(alignment: .trailing, spacing: 1) {
                                Text(String(format: "%.1f%%", p.cpu_pct))
                                    .font(.system(size: 12, weight: .bold, design: .monospaced))
                                    .foregroundStyle(p.cpu_pct >= 20 ? Color.orange : engine.theme.accent)
                                Text(OStatFmt.bytes(p.memory_bytes))
                                    .font(.system(size: 9.5, design: .monospaced))
                                    .foregroundStyle(engine.theme.secondaryText)
                            }
                        }
                    }
                    Button {
                        withAnimation(.easeInOut(duration: 0.2)) { cpuSubTab = 1 }
                    } label: {
                        HStack {
                            Text("Open Full Activity Monitor")
                                .font(.system(size: 12, weight: .semibold))
                            Spacer()
                            Image(systemName: "chevron.right").font(.system(size: 11, weight: .bold))
                        }
                        .padding(.horizontal, 10)
                        .padding(.vertical, 8)
                        .background(RoundedRectangle(cornerRadius: 10).fill(engine.theme.accent.opacity(0.15)))
                        .foregroundStyle(engine.theme.accent)
                    }
                    .ostatButtonStyle()
                }
            }
        }
    }

    private var activityMonitorSection: some View {
        let procs = engine.snapshot?.processes
        let rawList: [ProcessEntry] = {
            guard let p = procs else { return [] }
            switch procSort {
            case 1: return p.top_memory.sorted { $0.memory_bytes > $1.memory_bytes }
            case 2: return p.top_cpu.sorted { $0.threads > $1.threads }
            case 3: return p.top_cpu.sorted { ($0.cpu_time_secs ?? 0) > ($1.cpu_time_secs ?? 0) }
            default: return p.top_cpu.sorted { $0.cpu_pct > $1.cpu_pct }
            }
        }()
        let appProc = procs?.top_cpu.first
        return VStack(spacing: 14) {
            GlassCard(
                theme: engine.theme,
                title: "Activity Monitor",
                trailing: procs.map { "\($0.total_processes) proc · \($0.total_threads) thr" } ?? "—"
            ) {
                VStack(alignment: .leading, spacing: 10) {
                    if let app = appProc {
                        HStack(spacing: 8) {
                            inspectorStatPill(value: OStatFmt.bytes(app.memory_bytes), label: "FOOTPRINT", color: engine.theme.accent)
                            inspectorStatPill(value: String(format: "%.1f%%", app.cpu_pct), label: "CPU", color: Color(red: 0.28, green: 0.86, blue: 0.56))
                        }
                    }
                    // Sort pills
                    HStack(spacing: 6) {
                        ForEach([(0, "CPU %"), (1, "Size"), (2, "Threads"), (3, "Time")], id: \.0) { idx, lbl in
                            let on = procSort == idx
                            Button {
                                procSort = idx
                            } label: {
                                Text(lbl)
                                    .font(.system(size: 11, weight: .bold))
                                    .lineLimit(1)
                                    .fixedSize(horizontal: true, vertical: false)
                                    .frame(maxWidth: .infinity)
                                    .padding(.vertical, 6)
                                    .background(Capsule().fill(on ? engine.theme.accent : Color.white.opacity(0.08)))
                                    .foregroundStyle(on ? .white : engine.theme.secondaryText)
                            }
                            .ostatButtonStyle()
                        }
                    }
                }
            }

            GlassCard(
                theme: engine.theme,
                title: "Process & Thread Details",
                trailing: copiedHint ?? "Tap row for details"
            ) {
                VStack(spacing: 8) {
                    // Column header
                    HStack {
                        Text("PROCESS / THREAD")
                            .font(.system(size: 9, weight: .bold))
                            .foregroundStyle(engine.theme.secondaryText)
                        Spacer()
                        Text("CPU%")
                            .font(.system(size: 9, weight: .bold, design: .monospaced))
                            .foregroundStyle(engine.theme.secondaryText)
                            .frame(width: 48, alignment: .trailing)
                        Text("SIZE")
                            .font(.system(size: 9, weight: .bold, design: .monospaced))
                            .foregroundStyle(engine.theme.secondaryText)
                            .frame(width: 58, alignment: .trailing)
                        Text("TIME")
                            .font(.system(size: 9, weight: .bold, design: .monospaced))
                            .foregroundStyle(engine.theme.secondaryText)
                            .frame(width: 46, alignment: .trailing)
                    }
                    Divider().opacity(0.22)

                    ForEach(rawList) { p in
                        let isExp = expandedProcId == p.id
                        let running = p.state == "Running" || p.cpu_pct >= 0.5
                        VStack(alignment: .leading, spacing: 6) {
                            HStack(spacing: 6) {
                                Circle()
                                    .fill(running ? Color(red: 0.28, green: 0.86, blue: 0.56) : engine.theme.secondaryText.opacity(0.45))
                                    .frame(width: 6, height: 6)
                                VStack(alignment: .leading, spacing: 1) {
                                    Text(p.name)
                                        .font(.system(size: 12, weight: .semibold))
                                        .lineLimit(1)
                                    Text("ID \(p.pid) · \(p.threads)t · \(p.state ?? "Active")")
                                        .font(.system(size: 9.5, design: .monospaced))
                                        .foregroundStyle(engine.theme.secondaryText)
                                        .lineLimit(1)
                                }
                                Spacer(minLength: 4)
                                Text(String(format: "%.1f%%", p.cpu_pct))
                                    .font(.system(size: 11.5, weight: .bold, design: .monospaced))
                                    .foregroundStyle(p.cpu_pct >= 20 ? Color.orange : engine.theme.primaryText)
                                    .frame(width: 48, alignment: .trailing)
                                Text(OStatFmt.bytes(p.memory_bytes))
                                    .font(.system(size: 10.5, design: .monospaced))
                                    .foregroundStyle(engine.theme.primaryText)
                                    .frame(width: 58, alignment: .trailing)
                                Text(formatCpuTime(p.cpu_time_secs ?? 0))
                                    .font(.system(size: 10, design: .monospaced))
                                    .foregroundStyle(engine.theme.secondaryText)
                                    .frame(width: 46, alignment: .trailing)
                            }
                            if isExp {
                                VStack(alignment: .leading, spacing: 4) {
                                    infoRow("State & Kind", "\(p.state ?? "Active") · \(p.arch ?? "Apple")")
                                    infoRow("Physical Size", OStatFmt.bytes(p.memory_bytes))
                                    if let virt = p.virtual_bytes, virt > 0 {
                                        infoRow("Virtual Memory", OStatFmt.bytes(virt))
                                    }
                                    infoRow("Threads · User", "\(p.threads) · \(p.user ?? "mobile")")
                                    infoRow("CPU Time", formatCpuTime(p.cpu_time_secs ?? 0))
                                    if p.disk_read_bytes_per_sec > 0 || p.disk_write_bytes_per_sec > 0 {
                                        infoRow("Disk I/O", "R \(OStatFmt.rate(p.disk_read_bytes_per_sec)) / W \(OStatFmt.rate(p.disk_write_bytes_per_sec))")
                                    }
                                    #if canImport(UIKit) && !os(tvOS) && !os(watchOS)
                                    Button {
                                        UIPasteboard.general.string = "\(p.name) (ID \(p.pid)) CPU \(String(format: "%.1f%%", p.cpu_pct)) Size \(OStatFmt.bytes(p.memory_bytes)) Threads \(p.threads) Time \(formatCpuTime(p.cpu_time_secs ?? 0))"
                                        copiedHint = "Copied \(p.name)"
                                    } label: {
                                        Label("Copy Process Summary", systemImage: "doc.on.doc")
                                            .font(.system(size: 11, weight: .semibold))
                                            .padding(.horizontal, 10)
                                            .padding(.vertical, 5)
                                            .background(Capsule().fill(engine.theme.accent.opacity(0.18)))
                                            .foregroundStyle(engine.theme.accent)
                                    }
                                    .ostatButtonStyle()
                                    #endif
                                }
                                .padding(10)
                                .background(RoundedRectangle(cornerRadius: 10).fill(Color.white.opacity(engine.theme.isLight ? 0.45 : 0.06)))
                            }
                        }
                        .contentShape(Rectangle())
                        .onTapGesture {
                            withAnimation(.easeInOut(duration: 0.16)) {
                                expandedProcId = isExp ? nil : p.id
                            }
                        }
                    }

                    Text("iOS App Sandbox exposes this app's physical footprint & live Mach threads. macOS, Linux, Windows, and Android Power Edition display every host process.")
                        .font(.caption2)
                        .foregroundStyle(engine.theme.secondaryText)
                        .padding(.top, 4)
                }
            }
        }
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
                    lineWidth: {
                        #if os(tvOS)
                        return 12
                        #else
                        return 9
                        #endif
                    }(),
                    centerText: m.map { String(format: "%.0f%%", $0.used_pct) } ?? "--",
                    subtitle: m?.pressure_level ?? "Normal",
                    textColor: engine.theme.primaryText
                )
                #if os(tvOS)
                .frame(width: 112, height: 112)
                #else
                .frame(width: 86, height: 86)
                #endif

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

    // MARK: Storage (Overview + Gross Breakdown | Storage Treemap | File Locks Sankey)

    private var storageSection: some View {
        let storageTabs: [(Int, String, String)] = [
            (0, "Overview", "internaldrive"),
            (1, "Space Map", "square.grid.3x3.topleft.filled"),
            (2, "File Locks", "lock.doc.fill"),
            (3, "Speed Test", "gauge.with.dots.needle.67percent"),
        ]
        return VStack(spacing: {
            #if os(tvOS)
            return 22
            #else
            return 14
            #endif
        }()) {
            #if os(tvOS)
            HStack(spacing: 14) {
                ForEach(storageTabs, id: \.0) { idx, title, icon in
                    let active = storageSubTab == idx
                    Button {
                        withAnimation(.easeInOut(duration: 0.2)) {
                            storageSubTab = idx
                        }
                        if idx == 0 {
                            engine.loadStorageBreakdownIfNeeded()
                        } else if idx == 1 && engine.spaceMap == nil {
                            engine.runOnDemandSpaceMap()
                        } else if idx == 2 && engine.inspector == nil {
                            engine.runOnDemandInspect()
                        }
                    } label: {
                        HStack(spacing: 10) {
                            Image(systemName: icon)
                                .font(.system(size: 20, weight: .semibold))
                            Text(title)
                                .font(.system(size: 21, weight: .bold, design: .rounded))
                                .lineLimit(1)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 14)
                        .padding(.horizontal, 18)
                        .foregroundStyle(active ? Color.white : engine.theme.primaryText)
                    }
                    .buttonStyle(LiquidGlassFocusButtonStyle(active: active, accent: engine.theme.accent, cornerRadius: 18, focusScale: 1.03))
                    .tvGlassFocusClean()
                }
            }
            .focusSection()
            .onAppear {
                engine.loadStorageBreakdownIfNeeded()
            }
            #else
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    ForEach(storageTabs, id: \.0) { idx, title, icon in
                        let active = storageSubTab == idx
                        Button {
                            withAnimation(.easeInOut(duration: 0.2)) {
                                storageSubTab = idx
                            }
                            if idx == 0 {
                                engine.loadStorageBreakdownIfNeeded()
                            } else if idx == 1 && engine.spaceMap == nil {
                                engine.runOnDemandSpaceMap()
                            } else if idx == 2 && engine.inspector == nil {
                                engine.runOnDemandInspect()
                            }
                        } label: {
                            HStack(spacing: 5) {
                                Image(systemName: icon)
                                    .font(.system(size: 11, weight: .semibold))
                                Text(title)
                                    .font(.system(size: 12, weight: .semibold))
                                    .lineLimit(1)
                            }
                            .padding(.vertical, 8)
                            .padding(.horizontal, 11)
                            .background(
                                Capsule().fill(active ? engine.theme.accent : Color.white.opacity(engine.theme.isLight ? 0.35 : 0.08))
                            )
                            .foregroundStyle(active ? Color.white : engine.theme.primaryText)
                            .fixedSize(horizontal: true, vertical: false)
                        }
                        .ostatButtonStyle()
                    }
                }
            }
            .onAppear {
                engine.loadStorageBreakdownIfNeeded()
            }
            #endif

            if storageSubTab == 0 {
                #if os(tvOS)
                HStack(alignment: .top, spacing: 24) {
                    VStack(spacing: 16) {
                        storageCard
                        ssdSmartHealthCard
                    }.frame(maxWidth: .infinity)
                    grossStorageBreakdownCard.frame(maxWidth: .infinity)
                }
                #else
                storageCard
                grossStorageBreakdownCard
                ssdSmartHealthCard
                #endif
            } else if storageSubTab == 1 {
                spaceMapSection
            } else if storageSubTab == 2 {
                networkInspectorSection(isPorts: false)
            } else {
                diskSpeedTestSection
            }
        }
        #if !os(tvOS)
        .sheet(isPresented: $showFullscreenTreemap) {
            fullscreenTreemapSheet
        }
        .sheet(isPresented: Binding(
            get: { fullscreenSankeyMode != nil },
            set: { if !$0 { fullscreenSankeyMode = nil } }
        )) {
            fullscreenSankeySheet(mode: fullscreenSankeyMode ?? 0)
        }
        #endif
    }

    // MARK: System Performance Benchmark (CPU Single/Multi, Memory, Native Metal GPU)

    private var systemBenchmarkSection: some View {
        let t = engine.theme
        let running = engine.isRunningSysBench
        let prog = engine.sysBenchProgress
        let res = engine.sysBenchResult

        return VStack(spacing: 14) {
            GlassCard(
                theme: t,
                title: "Compute Benchmark",
                trailing: running ? "Running" : (res != nil ? "Grade \(res!.grade)" : "On-Demand")
            ) {
                VStack(alignment: .leading, spacing: 10) {
                    Text("Deterministic Single-Core CPU, Multi-Core CPU, STREAM Memory Bandwidth & Latency, and Native Metal GPU Compute workloads.")
                        #if os(tvOS)
                        .font(.system(size: 18, weight: .medium))
                        #else
                        .font(.system(size: 11.5, weight: .medium))
                        #endif
                        .foregroundStyle(t.secondaryText)

                    Button {
                        if running {
                            engine.cancelSystemBenchmark()
                        } else {
                            engine.runSystemBenchmark()
                        }
                    } label: {
                        HStack(spacing: 10) {
                            if running {
                                ProgressView().controlSize(.small).tint(.white)
                                Text("Stop Benchmark")
                                    #if os(tvOS)
                                    .font(.system(size: 23, weight: .bold))
                                    #else
                                    .font(.system(size: 13.5, weight: .bold))
                                    #endif
                                    .lineLimit(1)
                            } else {
                                Image(systemName: "play.fill")
                                    #if os(tvOS)
                                    .font(.system(size: 21, weight: .bold))
                                    #else
                                    .font(.system(size: 12, weight: .bold))
                                    #endif
                                Text(res == nil ? "Run Performance Benchmark" : "Re-Run Performance Benchmark")
                                    #if os(tvOS)
                                    .font(.system(size: 23, weight: .bold))
                                    #else
                                    .font(.system(size: 13.5, weight: .bold))
                                    #endif
                                    .lineLimit(1)
                            }
                        }
                        .frame(maxWidth: .infinity)
                        #if os(tvOS)
                        .padding(.vertical, 18)
                        #else
                        .padding(.vertical, 11)
                        #endif
                        .background(
                            Capsule().fill(running ? Color(red: 0.92, green: 0.30, blue: 0.42) : t.accent)
                        )
                        .foregroundStyle(.white)
                    }
                    .ostatButtonStyle(cornerRadius: 999, focusScale: 1.02)

                    if running, let p = prog {
                        VStack(alignment: .leading, spacing: 5) {
                            HStack {
                                Text(p.subtest.isEmpty ? p.phase.uppercased() : p.subtest)
                                    .font(.system(size: 11, weight: .semibold, design: .monospaced))
                                    .foregroundStyle(t.accent)
                                    .lineLimit(1)
                                Spacer()
                                Text(String(format: "%.0f%%", p.pct))
                                    .font(.system(size: 11, weight: .bold, design: .monospaced))
                                    .foregroundStyle(t.primaryText)
                            }
                            GeometryReader { g in
                                ZStack(alignment: .leading) {
                                    Capsule().fill(Color.white.opacity(0.10))
                                    Capsule()
                                        .fill(LinearGradient(colors: [t.accent, t.secondary], startPoint: .leading, endPoint: .trailing))
                                        .frame(width: max(8, g.size.width * CGFloat(min(1.0, max(0.02, p.pct / 100.0)))))
                                }
                            }
                            .frame(height: 6)
                        }
                    }
                }
            }

            if let r = res {
                GlassCard(
                    theme: t,
                    title: "Composite Score · \(r.composite_score)",
                    trailing: "Grade \(r.grade)"
                ) {
                    let cols = [GridItem(.flexible(), spacing: 10), GridItem(.flexible(), spacing: 10)]
                    LazyVGrid(columns: cols, spacing: 10) {
                        benchScoreTile(
                            label: "SINGLE-CORE",
                            score: "\(r.single_core_score)",
                            detail: "\(r.arch) · 1T",
                            tint: t.accent
                        )
                        benchScoreTile(
                            label: "MULTI-CORE",
                            score: "\(r.multi_core_score)",
                            detail: String(format: "%dT · %.2fx scale", r.logical_cores, r.scaling_ratio),
                            tint: t.secondary
                        )
                        benchScoreTile(
                            label: "MEMORY",
                            score: "\(r.memory_score)",
                            detail: String(format: "%.1f GB/s · %.1f ns", r.memory_bandwidth_gb_s, r.memory_latency_ns),
                            tint: Color(red: 0.99, green: 0.74, blue: 0.28)
                        )
                        benchScoreTile(
                            label: "GPU COMPUTE",
                            score: "\(r.gpu_score)",
                            detail: r.gpu_gflops >= 1000
                                ? String(format: "%.2f TFLOP/s", r.gpu_gflops / 1000.0)
                                : String(format: "%.1f GFLOP/s", r.gpu_gflops),
                            tint: Color(red: 0.26, green: 0.86, blue: 0.56)
                        )
                    }
                    HStack {
                        Text(r.gpu_backend)
                            .font(.system(size: 10.5, weight: .semibold, design: .monospaced))
                            .foregroundStyle(t.secondaryText)
                            .lineLimit(1)
                        Spacer()
                        Text(String(format: "%.2fs total", Double(r.elapsed_ms) / 1000.0))
                            .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                            .foregroundStyle(t.secondaryText)
                    }
                    .padding(.top, 4)
                }

                GlassCard(theme: t, title: "Workload Breakdown", trailing: "\(r.subtests.count) kernels") {
                    let maxScore = Double(r.subtests.map(\.score).max() ?? 1000)
                    VStack(spacing: 8) {
                        ForEach(r.subtests) { st in
                            let tint: Color = st.category == "CPU Single"
                                ? t.accent
                                : (st.category == "CPU Multi"
                                    ? t.secondary
                                    : (st.category == "Memory"
                                        ? Color(red: 0.99, green: 0.74, blue: 0.28)
                                        : Color(red: 0.26, green: 0.86, blue: 0.56)))
                            VStack(alignment: .leading, spacing: 3) {
                                HStack {
                                    Text(st.name)
                                        .font(.system(size: 11.5, weight: .semibold))
                                        .foregroundStyle(t.primaryText)
                                        .lineLimit(1)
                                    Spacer()
                                    Text(String(format: "%.1f %@", st.metric_value, st.metric_unit))
                                        .font(.system(size: 10.5, weight: .medium, design: .monospaced))
                                        .foregroundStyle(t.secondaryText)
                                    Text("\(st.score)")
                                        .font(.system(size: 11.5, weight: .bold, design: .monospaced))
                                        .foregroundStyle(tint)
                                        .frame(minWidth: 48, alignment: .trailing)
                                }
                                GeometryReader { g in
                                    ZStack(alignment: .leading) {
                                        Capsule().fill(Color.white.opacity(0.08))
                                        Capsule()
                                            .fill(tint)
                                            .frame(width: max(6, g.size.width * CGFloat(min(1.0, Double(st.score) / max(1.0, maxScore)))))
                                    }
                                }
                                .frame(height: 5)
                            }
                        }
                    }
                }

                // Score Comparison & Run History Card
                GlassCard(
                    theme: t,
                    title: "Score Comparison & History",
                    trailing: r.delta_pct.map { String(format: "%+.1f%% vs prev", $0) }
                        ?? "\(max(1, engine.sysBenchHistory.count)) saved run\(engine.sysBenchHistory.count == 1 ? "" : "s")"
                ) {
                    let refRows: [(String, Int, Color)] = {
                        var rows: [(String, Int, Color)] = [("This Run", r.composite_score, t.accent)]
                        if let prev = r.previous_composite {
                            rows.append(("Previous Run", prev, t.secondary))
                        }
                        rows.append(("Workstation Tier", 12000, Color(red: 0.26, green: 0.86, blue: 0.56)))
                        rows.append(("Pro Laptop Tier", 6500, Color(red: 0.99, green: 0.74, blue: 0.28)))
                        rows.append(("Ultrabook Tier", 2800, t.secondaryText))
                        return rows
                    }()
                    let maxRef = Double(refRows.map(\.1).max() ?? 1000)
                    VStack(spacing: 8) {
                        ForEach(Array(refRows.enumerated()), id: \.offset) { _, row in
                            VStack(alignment: .leading, spacing: 3) {
                                HStack {
                                    Text(row.0)
                                        .font(.system(size: 11.5, weight: row.0 == "This Run" ? .bold : .medium))
                                        .foregroundStyle(row.0 == "This Run" ? t.primaryText : t.secondaryText)
                                    Spacer()
                                    Text("\(row.1)")
                                        .font(.system(size: 11.5, weight: .bold, design: .monospaced))
                                        .foregroundStyle(row.2)
                                }
                                GeometryReader { g in
                                    ZStack(alignment: .leading) {
                                        Capsule().fill(Color.white.opacity(0.08))
                                        Capsule()
                                            .fill(row.2)
                                            .frame(width: max(8, g.size.width * CGFloat(min(1.0, Double(row.1) / max(1.0, maxRef)))))
                                    }
                                }
                                .frame(height: 5.5)
                            }
                        }
                    }
                }
            }
        }
    }

    private func benchScoreTile(label: String, score: String, detail: String, tint: Color) -> some View {
        let t = engine.theme
        return VStack(alignment: .leading, spacing: 3) {
            Text(label)
                .font(.system(size: 9.5, weight: .heavy, design: .rounded))
                .foregroundStyle(tint)
            Text(score)
                .font(.system(size: 24, weight: .bold, design: .monospaced))
                .foregroundStyle(t.primaryText)
                .lineLimit(1)
                .minimumScaleFactor(0.7)
            Text(detail)
                .font(.system(size: 10, weight: .medium, design: .monospaced))
                .foregroundStyle(t.secondaryText)
                .lineLimit(1)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(11)
        .background(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .fill(Color.white.opacity(t.isLight ? 0.45 : 0.06))
                .overlay(
                    RoundedRectangle(cornerRadius: 12, style: .continuous)
                        .strokeBorder(tint.opacity(0.28), lineWidth: 1)
                )
        )
    }

    // MARK: Disk Speed Test Section

    private var diskSpeedTestSection: some View {
        let vols = engine.snapshot?.disks.volumes ?? []
        let selVol = (benchVolIdx < vols.count) ? vols[benchVolIdx] : vols.first
        let res = engine.diskBenchResult
        let prog = engine.diskBenchProgress
        let liveWrite = engine.isRunningDiskBench ? (prog?.current_write_mb_s ?? 0) : (res?.write_mb_s ?? 0)
        let liveRead = engine.isRunningDiskBench ? (prog?.current_read_mb_s ?? 0) : (res?.read_mb_s ?? 0)
        let maxGauge: Double = (benchMode == "random") ? 400.0 : 3500.0
        let writeCol = Color(red: 0.99, green: 0.72, blue: 0.25)
        let readCol = Color(red: 0.30, green: 0.86, blue: 0.56)

        #if os(tvOS)
        let btnFont: CGFloat = 20
        let smallFont: CGFloat = 19
        let ctaFont: CGFloat = 24
        let vPad: CGFloat = 14
        let ctaVPad: CGFloat = 18
        let gaugeSize: CGFloat = 192
        let gaugeLine: CGFloat = 16
        let rowFont: CGFloat = 19
        #else
        let btnFont: CGFloat = 12
        let smallFont: CGFloat = 11
        let ctaFont: CGFloat = 13
        let vPad: CGFloat = 7
        let ctaVPad: CGFloat = 10
        let gaugeSize: CGFloat = 116
        let gaugeLine: CGFloat = 11
        let rowFont: CGFloat = 12
        #endif

        return VStack(spacing: {
            #if os(tvOS)
            return 22
            #else
            return 14
            #endif
        }()) {
            GlassCard(
                theme: engine.theme,
                title: "Disk Speed Test · Storage Benchmark",
                trailing: engine.isRunningDiskBench ? "\(Int(prog?.pct ?? 0))% \(prog?.phase ?? "")" : (res.map { "Grade \($0.grade)" } ?? "Ready")
            ) {
                VStack(alignment: .leading, spacing: {
                    #if os(tvOS)
                    return 16
                    #else
                    return 10
                    #endif
                }()) {
                    if !vols.isEmpty {
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: 10) {
                                ForEach(Array(vols.enumerated()), id: \.offset) { idx, v in
                                    let active = benchVolIdx == idx
                                    Button { benchVolIdx = idx } label: {
                                        Text("\(v.name) (\(OStatFmt.bytes(v.free_bytes)) free)")
                                            .font(.system(size: btnFont, weight: .semibold))
                                            .padding(.horizontal, 16)
                                            .padding(.vertical, vPad)
                                            .background(Capsule().fill(active ? engine.theme.accent : Color.white.opacity(0.08)))
                                            .foregroundStyle(active ? Color.white : engine.theme.primaryText)
                                            .fixedSize(horizontal: true, vertical: false)
                                    }
                                    .ostatButtonStyle()
                                }
                            }
                            .padding(.vertical, 4)
                        }
                    }

                    HStack(spacing: 10) {
                        ForEach([("sequential", "Seq 1MB"), ("random", "Rand 4K"), ("mixed", "Mixed 70/30")], id: \.0) { key, lbl in
                            let active = benchMode == key
                            Button { benchMode = key } label: {
                                Text(lbl)
                                    .font(.system(size: btnFont, weight: .semibold))
                                    .frame(maxWidth: .infinity)
                                    .padding(.vertical, vPad)
                                    .background(Capsule().fill(active ? engine.theme.accent : Color.white.opacity(0.08)))
                                    .foregroundStyle(active ? Color.white : engine.theme.primaryText)
                            }
                            .ostatButtonStyle()
                        }
                    }

                    HStack(spacing: 10) {
                        ForEach([64, 128, 256, 512], id: \.self) { sz in
                            let active = benchSizeMb == sz
                            Button { benchSizeMb = sz } label: {
                                Text("\(sz) MB")
                                    .font(.system(size: smallFont, weight: .semibold, design: .monospaced))
                                    .frame(maxWidth: .infinity)
                                    .padding(.vertical, vPad)
                                    .background(Capsule().fill(active ? engine.theme.accent.opacity(0.88) : Color.white.opacity(0.08)))
                                    .foregroundStyle(active ? Color.white : engine.theme.primaryText)
                            }
                            .ostatButtonStyle()
                        }
                        Button { benchDirectIo.toggle() } label: {
                            Text(benchDirectIo ? "NoCache ✓" : "Cached")
                                .font(.system(size: smallFont, weight: .bold))
                                .padding(.horizontal, 16)
                                .padding(.vertical, vPad)
                                .background(Capsule().fill(benchDirectIo ? readCol.opacity(0.25) : Color.white.opacity(0.08)))
                                .foregroundStyle(benchDirectIo ? readCol : engine.theme.secondaryText)
                                .fixedSize(horizontal: true, vertical: false)
                        }
                        .ostatButtonStyle()
                    }

                    Button {
                        if engine.isRunningDiskBench {
                            engine.cancelDiskSpeedTest()
                        } else {
                            let blk = benchMode == "random" ? 4 : (benchMode == "mixed" ? 64 : 1024)
                            engine.runDiskSpeedTest(
                                targetPath: selVol?.mount_point ?? "",
                                mode: benchMode,
                                sizeMb: benchSizeMb,
                                blockKb: blk,
                                directIo: benchDirectIo
                            )
                        }
                    } label: {
                        HStack(spacing: 10) {
                            Image(systemName: engine.isRunningDiskBench ? "stop.fill" : "play.fill")
                                .font(.system(size: ctaFont, weight: .bold))
                            Text(engine.isRunningDiskBench ? "Stop Speed Test (\(Int(prog?.pct ?? 0))%)" : "Start Disk Speed Test")
                                .font(.system(size: ctaFont, weight: .bold))
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, ctaVPad)
                        .background(Capsule().fill(engine.isRunningDiskBench ? Color(red: 0.96, green: 0.36, blue: 0.48) : Color(red: 0.14, green: 0.68, blue: 0.42)))
                        .foregroundStyle(Color.white)
                    }
                    .ostatButtonStyle(cornerRadius: 999, focusScale: 1.02)

                    if engine.isRunningDiskBench, let p = prog {
                        ProgressView(value: p.pct, total: 100.0)
                            .tint(p.phase == "writing" ? writeCol : readCol)
                    }
                }
            }

            GlassCard(theme: engine.theme, title: "Write & Read Speedometers", trailing: res.map { $0.cache_bypass_active ? "F_NOCACHE" : "fsync" } ?? "MB/s") {
                VStack(spacing: 16) {
                    HStack(spacing: 36) {
                        RingGauge(
                            fraction: min(1.0, max(0.03, liveWrite / maxGauge)),
                            lineWidth: gaugeLine,
                            tint: writeCol,
                            track: Color.white.opacity(0.10),
                            valueText: String(format: "%.0f", liveWrite),
                            label: "WRITE MB/s",
                            textColor: engine.theme.primaryText
                        )
                        .frame(width: gaugeSize, height: gaugeSize)

                        RingGauge(
                            fraction: min(1.0, max(0.03, liveRead / maxGauge)),
                            lineWidth: gaugeLine,
                            tint: readCol,
                            track: Color.white.opacity(0.10),
                            valueText: String(format: "%.0f", liveRead),
                            label: "READ MB/s",
                            textColor: engine.theme.primaryText
                        )
                        .frame(width: gaugeSize, height: gaugeSize)
                    }
                    .frame(maxWidth: .infinity)

                    if let res {
                        HStack(spacing: 12) {
                            benchMetricPill("Write IOPS", String(format: "%.0f", res.write_iops))
                            benchMetricPill("Read IOPS", String(format: "%.0f", res.read_iops))
                            benchMetricPill("p95 Lat", String(format: "%.2f ms", res.p95_latency_ms))
                        }
                        if let err = res.error {
                            Text(err)
                                .font(.system(size: smallFont))
                                .foregroundStyle(Color(red: 0.96, green: 0.36, blue: 0.48))
                        }
                    }
                }
            }

            if let res, !res.formats.isEmpty {
                GlassCard(theme: engine.theme, title: "Will It Work? · Pro Video Matrix", trailing: "Write · Read") {
                    VStack(spacing: 10) {
                        ForEach(res.formats) { fmt in
                            HStack(spacing: 12) {
                                Text(fmt.label)
                                    .font(.system(size: rowFont, weight: .medium))
                                    .foregroundStyle(engine.theme.primaryText)
                                    .lineLimit(1)
                                Spacer()
                                Text(fmt.write_ok ? "✓ W" : "✕ W")
                                    .font(.system(size: rowFont - 1, weight: .bold, design: .monospaced))
                                    .foregroundStyle(fmt.write_ok ? readCol : Color(red: 0.96, green: 0.36, blue: 0.48))
                                    .frame(width: 70, alignment: .trailing)
                                Text(fmt.read_ok ? "✓ R" : "✕ R")
                                    .font(.system(size: rowFont - 1, weight: .bold, design: .monospaced))
                                    .foregroundStyle(fmt.read_ok ? readCol : Color(red: 0.96, green: 0.36, blue: 0.48))
                                    .frame(width: 70, alignment: .trailing)
                            }
                        }
                    }
                }
            }
        }
    }

    private func benchMetricPill(_ title: String, _ value: String) -> some View {
        #if os(tvOS)
        let tSz: CGFloat = 15
        let vSz: CGFloat = 21
        let vPad: CGFloat = 12
        #else
        let tSz: CGFloat = 10
        let vSz: CGFloat = 12
        let vPad: CGFloat = 6
        #endif
        return VStack(spacing: 4) {
            Text(title)
                .font(.system(size: tSz, weight: .medium))
                .foregroundStyle(engine.theme.secondaryText)
            Text(value)
                .font(.system(size: vSz, weight: .bold, design: .monospaced))
                .foregroundStyle(engine.theme.primaryText)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, vPad)
        .background(RoundedRectangle(cornerRadius: 12).fill(Color.white.opacity(0.06)))
    }

    private var ssdSmartHealthCard: some View {
        let drives = engine.snapshot?.disks.smart_drives ?? []
        return GlassCard(
            theme: engine.theme,
            title: "SSD & Storage Health",
            trailing: "\(engine.editionName) Ed."
        ) {
            if drives.isEmpty {
                infoRow("Encryption", "APFS Hardware AES-XTS")
                infoRow("Status", "Healthy")
            } else {
                VStack(alignment: .leading, spacing: 10) {
                    ForEach(drives) { d in
                        VStack(alignment: .leading, spacing: 6) {
                            HStack {
                                VStack(alignment: .leading, spacing: 1) {
                                    Text(d.model)
                                        .font(.system(size: 13, weight: .bold))
                                        .lineLimit(1)
                                    Text(d.protocolName + (d.firmware.map { " · FW \($0)" } ?? ""))
                                        .font(.caption2.monospaced())
                                        .foregroundStyle(engine.theme.secondaryText)
                                }
                                Spacer()
                                let col: Color = (d.health_pct ?? 100) < 75 ? .red : ((d.health_pct ?? 100) < 90 ? .orange : Color(red: 0.28, green: 0.86, blue: 0.56))
                                Text(d.health_pct.map { String(format: "%.0f%% · %@", $0, d.status) } ?? d.status)
                                    .font(.system(size: 11, weight: .bold, design: .monospaced))
                                    .padding(.horizontal, 8)
                                    .padding(.vertical, 3)
                                    .background(Capsule().fill(col.opacity(0.18)))
                                    .foregroundStyle(col)
                            }
                            if let pctUsed = d.percentage_used {
                                infoRow("NAND Wear Used", "\(pctUsed)% (Spare: \(d.available_spare_pct.map { "\($0)%" } ?? "—"))")
                            }
                            if let temp = d.temperature_c {
                                infoRow("Drive Temperature", OStatFmt.temp(temp, fahrenheit: engine.fahrenheit))
                            }
                            if let wb = d.data_written_bytes {
                                infoRow("Total Data Written", OStatFmt.bytes(wb))
                            }
                            if let rb = d.data_read_bytes {
                                infoRow("Total Data Read", OStatFmt.bytes(rb))
                            }
                            if let poh = d.power_on_hours {
                                infoRow("Power-On Time", "\(poh) hrs (\(d.power_cycles ?? 0) cycles)")
                            }
                            if let err = d.media_errors {
                                infoRow("Media Errors", "\(err)")
                            }
                            if let note = d.capability_note {
                                Text(note)
                                    .font(.caption2)
                                    .foregroundStyle(engine.theme.secondaryText)
                                    .fixedSize(horizontal: false, vertical: true)
                            }
                        }
                    }
                }
            }
        }
    }

    private var grossStorageBreakdownCard: some View {
        GlassCard(
            theme: engine.theme,
            title: "Storage Breakdown",
            trailing: engine.storageBreakdown.map { OStatFmt.bytes($0.used_bytes) + " used" } ?? "Loading…"
        ) {
            if let br = engine.storageBreakdown {
                StorageBreakdownBarView(breakdown: br, theme: engine.theme)
                Divider().opacity(0.20)
                Button {
                    withAnimation(.easeInOut(duration: 0.2)) {
                        storageSubTab = 1
                    }
                    if engine.spaceMap == nil {
                        engine.runOnDemandSpaceMap()
                    }
                } label: {
                    HStack {
                        Image(systemName: "square.grid.3x3.topleft.filled")
                        Text("Deep Storage Treemap (On-Demand)")
                            .font(.system(size: 12, weight: .semibold))
                            .lineLimit(1)
                            .minimumScaleFactor(0.85)
                        Spacer()
                        Image(systemName: "chevron.right")
                            .font(.system(size: 11, weight: .bold))
                    }
                    .padding(.horizontal, 12)
                    .padding(.vertical, 9)
                    .background(RoundedRectangle(cornerRadius: 10).fill(engine.theme.accent.opacity(0.16)))
                    .foregroundStyle(engine.theme.accent)
                }
                .ostatButtonStyle()
            } else {
                HStack(spacing: 10) {
                    ProgressView()
                    Text("Calculating gross storage breakdown…")
                        .font(.caption)
                        .foregroundStyle(engine.theme.secondaryText)
                }
            }
        }
    }

    @ViewBuilder
    private var spaceMapSection: some View {
        let sm = engine.spaceMap
        #if os(tvOS)
        HStack(alignment: .top, spacing: 22) {
            // Left Column: Scan Controls + Squarified Treemap
            VStack(spacing: 18) {
                GlassCard(
                    theme: engine.theme,
                    title: "Space Map · On-Demand",
                    trailing: sm.map { "\(OStatFmt.bytes($0.total_bytes)) · \($0.total_files) files" } ?? "Ready"
                ) {
                    VStack(alignment: .leading, spacing: 14) {
                        HStack(spacing: 12) {
                            if !engine.spaceNavStack.isEmpty {
                                Button {
                                    selectedTreemapRect = nil
                                    engine.spaceMapGoUp()
                                } label: {
                                    HStack(spacing: 8) {
                                        Image(systemName: "arrow.up.left")
                                            .font(.system(size: 19, weight: .bold))
                                        Text("Up")
                                            .font(.system(size: 20, weight: .bold))
                                    }
                                    .padding(.horizontal, 22)
                                    .padding(.vertical, 14)
                                    .background(Capsule().fill(Color.white.opacity(0.14)))
                                    .foregroundStyle(engine.theme.primaryText)
                                }
                                .ostatButtonStyle()
                            }

                            Button {
                                let targetRoot = ((sm?.total_files ?? 0) > 0) ? sm?.root_path : nil
                                engine.runOnDemandSpaceMap(rootPath: targetRoot, pushNav: false)
                            } label: {
                                HStack(spacing: 10) {
                                    if engine.isScanningSpace {
                                        ProgressView().tint(.white)
                                    } else {
                                        Image(systemName: "arrow.clockwise")
                                            .font(.system(size: 20, weight: .bold))
                                    }
                                    Text(engine.isScanningSpace ? "Scanning…" : (sm == nil ? "Scan Storage" : "Rescan"))
                                        .font(.system(size: 20, weight: .bold))
                                }
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 14)
                                .background(Capsule().fill(engine.theme.accent))
                                .foregroundStyle(.white)
                            }
                            .ostatButtonStyle(cornerRadius: 999, focusScale: 1.02)

                            let viewingBundle = sm?.root_path == Bundle.main.bundlePath
                            Button {
                                selectedTreemapRect = nil
                                engine.runOnDemandSpaceMap(
                                    rootPath: viewingBundle ? NSHomeDirectory() : Bundle.main.bundlePath,
                                    pushNav: false
                                )
                            } label: {
                                Text(viewingBundle ? "Container" : "App Bundle")
                                    .font(.system(size: 18, weight: .bold))
                                    .lineLimit(1)
                                    .padding(.horizontal, 20)
                                    .padding(.vertical, 14)
                                    .background(Capsule().fill(Color.white.opacity(0.12)))
                                    .foregroundStyle(engine.theme.primaryText)
                            }
                            .ostatButtonStyle()
                        }
                        .focusSection()

                        if let sm {
                            Text(sm.root_path)
                                .font(.system(size: 15, design: .monospaced))
                                .foregroundStyle(engine.theme.secondaryText)
                                .lineLimit(1)
                                .truncationMode(.middle)
                        }
                    }
                }

                GlassCard(
                    theme: engine.theme,
                    title: "Storage Treemap",
                    trailing: sm.map { "\($0.rects.count) blocks · tvOS Sandbox" } ?? "tvOS Sandbox"
                ) {
                    SpaceTreemapView(
                        rects: sm?.rects ?? [],
                        theme: engine.theme,
                        height: 310,
                        selectedRect: $selectedTreemapRect,
                        onOpenTile: { _ in }
                    )

                    if let cats = sm?.categories, !cats.isEmpty {
                        HStack(spacing: 14) {
                            ForEach(cats.prefix(5)) { cat in
                                HStack(spacing: 6) {
                                    Circle()
                                        .fill(StorageCategoryPalette.color(for: cat.label))
                                        .frame(width: 9, height: 9)
                                    Text("\(cat.label) \(OStatFmt.bytes(cat.bytes))")
                                        .font(.system(size: 14, weight: .semibold, design: .monospaced))
                                        .foregroundStyle(engine.theme.secondaryText)
                                        .lineLimit(1)
                                }
                            }
                        }
                    }
                }
            }
            .frame(maxWidth: .infinity)

            // Right Column: Siri-Remote Focusable Largest Files & Folders
            GlassCard(
                theme: engine.theme,
                title: "Largest Files & Folders",
                trailing: sm.map { "\($0.largest_items.count) items" } ?? "Run Scan"
            ) {
                if let items = sm?.largest_items, !items.isEmpty {
                    let topMax = Double(max(1, items.first?.bytes ?? 1))
                    VStack(spacing: 10) {
                        ForEach(items.prefix(8)) { it in
                            let col = StorageCategoryPalette.color(for: it.category)
                            Button {
                                if it.is_dir {
                                    selectedTreemapRect = nil
                                    engine.runOnDemandSpaceMap(rootPath: it.path, pushNav: true)
                                }
                            } label: {
                                VStack(alignment: .leading, spacing: 6) {
                                    HStack(spacing: 10) {
                                        Image(systemName: it.is_dir ? "folder.fill" : "doc.fill")
                                            .font(.system(size: 17))
                                            .foregroundStyle(col)
                                        Text(it.name)
                                            .font(.system(size: 18, weight: .semibold))
                                            .foregroundStyle(engine.theme.primaryText)
                                            .lineLimit(1)
                                        Spacer()
                                        Text(OStatFmt.bytes(it.bytes))
                                            .font(.system(size: 17, weight: .bold, design: .monospaced))
                                            .foregroundStyle(engine.theme.primaryText)
                                        if it.is_dir {
                                            Image(systemName: "chevron.right")
                                                .font(.system(size: 14, weight: .bold))
                                                .foregroundStyle(engine.theme.secondaryText)
                                        }
                                    }
                                    GeometryReader { geo in
                                        ZStack(alignment: .leading) {
                                            Capsule().fill(Color.white.opacity(0.10))
                                            Capsule()
                                                .fill(col)
                                                .frame(width: max(6, geo.size.width * CGFloat(Double(it.bytes) / topMax)))
                                        }
                                    }
                                    .frame(height: 6)
                                }
                                .padding(.horizontal, 14)
                                .padding(.vertical, 10)
                                .background(RoundedRectangle(cornerRadius: 12).fill(Color.white.opacity(0.06)))
                            }
                            .ostatButtonStyle(cornerRadius: 12, focusScale: 1.02)
                        }
                    }
                    .focusSection()
                } else {
                    VStack(alignment: .leading, spacing: 10) {
                        Text("Press Scan Storage to map directory sizes on demand.")
                            .font(.system(size: 18, weight: .medium))
                            .foregroundStyle(engine.theme.secondaryText)
                        Text("0% background CPU overhead when idle.")
                            .font(.system(size: 15, design: .monospaced))
                            .foregroundStyle(engine.theme.accent)
                    }
                    .padding(.vertical, 20)
                }
            }
            .frame(width: 560)
        }
        .onAppear {
            if engine.spaceMap == nil && !engine.isScanningSpace {
                engine.runOnDemandSpaceMap()
            }
        }
        #else
        VStack(spacing: 14) {
            // 1. On-Demand Scan Summary + Controls (ZERO mid-word wrapping!)
            GlassCard(
                theme: engine.theme,
                title: "Space Map · On-Demand",
                trailing: sm.map { "\($0.scan_ms) ms · 0% idle" } ?? "Idle"
            ) {
                VStack(alignment: .leading, spacing: 10) {
                    HStack(spacing: 8) {
                        if let sm {
                            inspectorStatPill(
                                value: OStatFmt.bytes(sm.total_bytes),
                                label: "\(sm.total_files) FILES",
                                color: engine.theme.accent
                            )
                        } else {
                            Text("On-demand deep scan — 0% idle.")
                                .font(.caption)
                                .foregroundStyle(engine.theme.secondaryText)
                        }
                        Spacer(minLength: 4)
                        Button {
                            engine.runOnDemandSpaceMap(rootPath: sm?.root_path, pushNav: false)
                        } label: {
                            HStack(spacing: 5) {
                                if engine.isScanningSpace {
                                    ProgressView().scaleEffect(0.72)
                                } else {
                                    Image(systemName: "arrow.clockwise")
                                }
                                Text(engine.isScanningSpace ? "Scanning" : "Scan")
                                    .font(.system(size: 12, weight: .bold))
                                    .lineLimit(1)
                                    .fixedSize(horizontal: true, vertical: false)
                            }
                            .padding(.horizontal, 12)
                            .padding(.vertical, 7)
                            .background(Capsule().fill(engine.theme.accent))
                            .foregroundStyle(.white)
                        }
                        #if os(tvOS)
                        .buttonStyle(LiquidGlassFocusButtonStyle(active: true, accent: engine.theme.accent, cornerRadius: 16, focusScale: 1.0))
                        .tvGlassFocusClean()
                        #else
                        .buttonStyle(.plain)
                        #endif
                    }

                    if let sm {
                        HStack(spacing: 8) {
                            if !engine.spaceNavStack.isEmpty {
                                Button {
                                    selectedTreemapRect = nil
                                    engine.spaceMapGoUp()
                                } label: {
                                    HStack(spacing: 4) {
                                        Image(systemName: "arrow.up.left")
                                        Text("Up")
                                    }
                                    .font(.system(size: 11, weight: .bold))
                                    .padding(.horizontal, 9)
                                    .padding(.vertical, 4)
                                    .background(Capsule().fill(Color.white.opacity(0.12)))
                                }
                                .ostatButtonStyle()
                            }
                            Text(sm.root_path)
                                .font(.system(size: 10.5, design: .monospaced))
                                .foregroundStyle(engine.theme.secondaryText)
                                .lineLimit(1)
                                .truncationMode(.middle)
                            Spacer()
                            #if canImport(UIKit) && !os(tvOS) && !os(watchOS)
                            Button {
                                openInFilesApp(path: sm.root_path, isDir: true)
                            } label: {
                                Image(systemName: "folder")
                                    .font(.system(size: 11, weight: .bold))
                                    .padding(6)
                                    .background(Circle().fill(Color.white.opacity(0.10)))
                            }
                            .ostatButtonStyle()
                            Button {
                                UIPasteboard.general.string = sm.root_path
                                copiedHint = "Copied path"
                            } label: {
                                Image(systemName: "doc.on.doc")
                                    .font(.system(size: 11, weight: .bold))
                                    .padding(6)
                                    .background(Circle().fill(Color.white.opacity(0.10)))
                            }
                            .ostatButtonStyle()
                            #endif
                            #if !os(tvOS)
                            Button {
                                showFolderPicker = true
                            } label: {
                                HStack(spacing: 4) {
                                    Image(systemName: "folder.badge.plus")
                                    Text("Folder")
                                }
                                .font(.system(size: 10.5, weight: .bold))
                                .lineLimit(1)
                                .fixedSize(horizontal: true, vertical: false)
                                .padding(.horizontal, 8)
                                .padding(.vertical, 5)
                                .background(Capsule().fill(Color.white.opacity(0.10)))
                            }
                            .ostatButtonStyle()
                            Button {
                                showFullscreenTreemap = true
                            } label: {
                                Image(systemName: "arrow.up.left.and.arrow.down.right")
                                    .font(.system(size: 11, weight: .bold))
                                    .padding(6)
                                    .background(Circle().fill(Color.white.opacity(0.10)))
                            }
                            .ostatButtonStyle()
                            #endif
                        }
                    }
                }
            }
            #if !os(tvOS)
            .fileImporter(
                isPresented: $showFolderPicker,
                allowedContentTypes: [.folder],
                allowsMultipleSelection: false
            ) { result in
                if case .success(let urls) = result, let url = urls.first {
                    selectedTreemapRect = nil
                    engine.scanUserSelectedFolder(url: url)
                }
            }
            #endif

            // 2. Squarified Treemap Canvas (Selected Tile Banner ABOVE so it's immediately visible!)
            GlassCard(
                theme: engine.theme,
                title: "Storage Treemap",
                trailing: copiedHint ?? "Tap any tile"
            ) {
                if let sel = selectedTreemapRect {
                    VStack(alignment: .leading, spacing: 8) {
                        HStack(alignment: .top, spacing: 10) {
                            RoundedRectangle(cornerRadius: 4)
                                .fill(StorageCategoryPalette.color(for: sel.category))
                                .frame(width: 6, height: 38)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(sel.name)
                                    .font(.system(size: 13, weight: .bold))
                                    .lineLimit(2)
                                    .fixedSize(horizontal: false, vertical: true)
                                Text("\(OStatFmt.bytes(sel.bytes)) · \(String(format: "%.1f%%", sel.pct)) · \(sel.category)")
                                    .font(.system(size: 10.5, weight: .semibold, design: .monospaced))
                                    .foregroundStyle(engine.theme.accent)
                                    .lineLimit(1)
                                Text(sel.path)
                                    .font(.system(size: 9.5, design: .monospaced))
                                    .foregroundStyle(engine.theme.secondaryText)
                                    .lineLimit(1)
                                    .truncationMode(.middle)
                            }
                            Spacer(minLength: 4)
                            Button {
                                withAnimation(.easeInOut(duration: 0.15)) {
                                    selectedTreemapRect = nil
                                }
                            } label: {
                                Image(systemName: "xmark.circle.fill")
                                    .font(.system(size: 16))
                                    .foregroundStyle(engine.theme.secondaryText)
                            }
                            .ostatButtonStyle()
                        }

                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: 8) {
                                if sel.is_dir {
                                    Button {
                                        let targetPath = sel.path
                                        selectedTreemapRect = nil
                                        engine.runOnDemandSpaceMap(rootPath: targetPath, pushNav: true)
                                    } label: {
                                        Label("Drill In", systemImage: "folder.fill")
                                            .font(.system(size: 11, weight: .bold))
                                            .lineLimit(1)
                                            .fixedSize(horizontal: true, vertical: false)
                                            .padding(.horizontal, 11)
                                            .padding(.vertical, 6)
                                            .background(Capsule().fill(engine.theme.accent))
                                            .foregroundStyle(.white)
                                    }
                                    .ostatButtonStyle()
                                }
                                #if canImport(UIKit) && !os(tvOS) && !os(watchOS)
                                Button {
                                    openInFilesApp(path: sel.path, isDir: sel.is_dir)
                                } label: {
                                    Label("Open Files", systemImage: "folder.badge.gearshape")
                                        .font(.system(size: 11, weight: .bold))
                                        .lineLimit(1)
                                        .fixedSize(horizontal: true, vertical: false)
                                        .padding(.horizontal, 10)
                                        .padding(.vertical, 6)
                                        .background(Capsule().fill(Color(red: 0.28, green: 0.86, blue: 0.56).opacity(0.24)))
                                        .foregroundStyle(Color(red: 0.28, green: 0.86, blue: 0.56))
                                }
                                .ostatButtonStyle()
                                Button {
                                    UIPasteboard.general.string = sel.path
                                    copiedHint = "Copied path"
                                } label: {
                                    Label("Copy", systemImage: "doc.on.doc")
                                        .font(.system(size: 11, weight: .semibold))
                                        .lineLimit(1)
                                        .fixedSize(horizontal: true, vertical: false)
                                        .padding(.horizontal, 10)
                                        .padding(.vertical, 6)
                                        .background(Capsule().fill(Color.white.opacity(0.12)))
                                        .foregroundStyle(engine.theme.primaryText)
                                }
                                .ostatButtonStyle()
                                if !sel.is_dir {
                                    ShareLink(item: URL(fileURLWithPath: sel.path)) {
                                        Image(systemName: "square.and.arrow.up")
                                            .font(.system(size: 11, weight: .semibold))
                                            .padding(.horizontal, 9)
                                            .padding(.vertical, 6)
                                            .background(Capsule().fill(Color.white.opacity(0.12)))
                                            .foregroundStyle(engine.theme.primaryText)
                                    }
                                }
                                #endif
                            }
                        }
                    }
                    .padding(10)
                    .background(RoundedRectangle(cornerRadius: 12).fill(Color.white.opacity(engine.theme.isLight ? 0.55 : 0.10)))
                    .transition(.opacity.combined(with: .move(edge: .top)))
                }

                SpaceTreemapView(
                    rects: sm?.rects ?? [],
                    theme: engine.theme,
                    height: 244,
                    selectedRect: $selectedTreemapRect,
                    onOpenTile: { tile in
                        #if canImport(UIKit) && !os(tvOS) && !os(watchOS)
                        openInFilesApp(path: tile.path, isDir: tile.is_dir)
                        #endif
                    }
                )

                // Category Color Legend
                if let cats = sm?.categories, !cats.isEmpty {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 10) {
                            ForEach(cats) { cat in
                                HStack(spacing: 5) {
                                    Circle()
                                        .fill(StorageCategoryPalette.color(for: cat.label))
                                        .frame(width: 7, height: 7)
                                    Text("\(cat.label) \(OStatFmt.bytes(cat.bytes))")
                                        .font(.system(size: 10, weight: .semibold, design: .monospaced))
                                        .foregroundStyle(engine.theme.secondaryText)
                                        .lineLimit(1)
                                        .fixedSize(horizontal: true, vertical: false)
                                }
                            }
                        }
                    }
                }
            }

            // 3. Largest Files & Folders
            if let items = sm?.largest_items, !items.isEmpty {
                let topMax = Double(max(1, items.first?.bytes ?? 1))
                GlassCard(theme: engine.theme, title: "Largest Files & Folders", trailing: "\(items.count) items") {
                    VStack(spacing: 8) {
                        ForEach(items.prefix(12)) { it in
                            let col = StorageCategoryPalette.color(for: it.category)
                            VStack(alignment: .leading, spacing: 4) {
                                HStack(spacing: 8) {
                                    Image(systemName: it.is_dir ? "folder.fill" : "doc.fill")
                                        .font(.system(size: 11))
                                        .foregroundStyle(col)
                                    Text(it.name)
                                        .font(.system(size: 12, weight: .semibold))
                                        .lineLimit(1)
                                    Spacer()
                                    Text(OStatFmt.bytes(it.bytes))
                                        .font(.system(size: 11.5, weight: .bold, design: .monospaced))
                                        .foregroundStyle(engine.theme.primaryText)
                                }
                                GeometryReader { geo in
                                    ZStack(alignment: .leading) {
                                        Capsule().fill(Color.white.opacity(0.08))
                                        Capsule()
                                            .fill(col)
                                            .frame(width: max(4, geo.size.width * CGFloat(Double(it.bytes) / topMax)))
                                    }
                                }
                                .frame(height: 4)
                            }
                            .contentShape(Rectangle())
                            .onTapGesture {
                                if it.is_dir {
                                    selectedTreemapRect = nil
                                    engine.runOnDemandSpaceMap(rootPath: it.path, pushNav: true)
                                } else {
                                    #if canImport(UIKit) && !os(tvOS) && !os(watchOS)
                                    UIPasteboard.general.string = it.path
                                    copiedHint = "Copied path"
                                    #endif
                                }
                            }
                        }
                    }
                }
            }
        }
        #endif
    }

    #if !os(tvOS)
    private var fullscreenTreemapSheet: some View {
        NavigationStack {
            ZStack {
                LinearGradient(colors: engine.theme.bgGradient, startPoint: .topLeading, endPoint: .bottomTrailing)
                    .ignoresSafeArea()
                VStack(spacing: 12) {
                    SpaceTreemapView(
                        rects: engine.spaceMap?.rects ?? [],
                        theme: engine.theme,
                        height: 440,
                        selectedRect: $selectedTreemapRect,
                        onOpenTile: { tile in
                            #if canImport(UIKit) && !os(tvOS) && !os(watchOS)
                            openInFilesApp(path: tile.path, isDir: tile.is_dir)
                            #endif
                        }
                    )
                    if let sel = selectedTreemapRect {
                        VStack(alignment: .leading, spacing: 6) {
                            Text(sel.name).font(.headline)
                            Text(sel.path).font(.caption2.monospaced()).foregroundStyle(engine.theme.secondaryText)
                            Text("\(OStatFmt.bytes(sel.bytes)) · \(String(format: "%.1f%%", sel.pct)) · \(sel.category)")
                                .font(.caption.monospaced())
                                .foregroundStyle(engine.theme.accent)
                            #if canImport(UIKit) && !os(tvOS) && !os(watchOS)
                            HStack(spacing: 8) {
                                Button {
                                    openInFilesApp(path: sel.path, isDir: sel.is_dir)
                                } label: {
                                    Label("Open in Files", systemImage: "folder.fill")
                                        .font(.system(size: 11.5, weight: .bold))
                                        .lineLimit(1)
                                        .fixedSize(horizontal: true, vertical: false)
                                        .padding(.horizontal, 12)
                                        .padding(.vertical, 6)
                                        .background(Capsule().fill(engine.theme.accent))
                                        .foregroundStyle(.white)
                                }
                                .ostatButtonStyle()
                                Button {
                                    UIPasteboard.general.string = sel.path
                                    copiedHint = "Copied path"
                                } label: {
                                    Label("Copy Path", systemImage: "doc.on.doc")
                                        .font(.system(size: 11.5, weight: .semibold))
                                        .lineLimit(1)
                                        .fixedSize(horizontal: true, vertical: false)
                                        .padding(.horizontal, 11)
                                        .padding(.vertical, 6)
                                        .background(Capsule().fill(Color.white.opacity(0.12)))
                                        .foregroundStyle(engine.theme.primaryText)
                                }
                                .ostatButtonStyle()
                                Spacer()
                            }
                            #endif
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(12)
                        .background(RoundedRectangle(cornerRadius: 12).fill(engine.theme.cardFill))
                    }
                    Spacer()
                }
                .padding()
                .foregroundStyle(engine.theme.primaryText)
            }
            .navigationTitle("Storage Treemap")
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { showFullscreenTreemap = false }
                }
            }
        }
    }

    #if canImport(UIKit) && !os(tvOS) && !os(watchOS)
    /// Opens Apple's native Files.app directly to the folder containing `path`
    /// (or `path` itself when it is a directory) via `shareddocuments://`.
    private func openInFilesApp(path: String, isDir: Bool) {
        let dirPath = isDir ? path : (path as NSString).deletingLastPathComponent
        let cleanDir = dirPath.isEmpty ? "/" : dirPath
        let fileUrl = URL(fileURLWithPath: cleanDir)
        let sharedStr = "shareddocuments://" + fileUrl.path.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed)!
        if let url = URL(string: sharedStr) {
            UIApplication.shared.open(url) { ok in
                if !ok {
                    UIPasteboard.general.string = cleanDir
                    copiedHint = "Copied folder path"
                }
            }
        } else {
            UIPasteboard.general.string = cleanDir
            copiedHint = "Copied folder path"
        }
    }
    #endif

    private func fullscreenSankeySheet(mode: Int) -> some View {
        let flows: [SankeyFlow] = {
            switch mode {
            case 1: return engine.inspector?.port_flows ?? []
            case 2: return trafficSankeyFlows
            default: return engine.inspector?.file_flows ?? []
            }
        }()
        let title: String = {
            switch mode {
            case 1: return "Process ⇄ Port Sankey"
            case 2: return "Traffic Flow Sankey"
            default: return "Process ⇄ File Lock Sankey"
            }
        }()
        return NavigationStack {
            ZStack {
                LinearGradient(colors: engine.theme.bgGradient, startPoint: .topLeading, endPoint: .bottomTrailing)
                    .ignoresSafeArea()
                ScrollView {
                    VStack(spacing: 14) {
                        SankeyDiagramView(
                            flows: flows,
                            theme: engine.theme,
                            emptyMessage: mode == 2 ? "Waiting for active network flows." : "Tap Scan first.",
                            height: 390
                        )
                        if !flows.isEmpty {
                            GlassCard(theme: engine.theme, title: "Flow Breakdown", trailing: "\(flows.count) flows") {
                                ForEach(Array(flows.prefix(24).enumerated()), id: \.offset) { _, f in
                                    let col = SankeyDiagramView.tagColor(f.tag, theme: engine.theme)
                                    HStack(spacing: 8) {
                                        Text(f.source)
                                            .font(.system(size: 11.5, weight: .semibold))
                                            .lineLimit(1)
                                        Text("→")
                                            .font(.caption2)
                                            .foregroundStyle(engine.theme.secondaryText)
                                        Text(f.target)
                                            .font(.system(size: 11, weight: .bold, design: .monospaced))
                                            .lineLimit(1)
                                            .truncationMode(.middle)
                                        Spacer(minLength: 4)
                                        Text(f.tag)
                                            .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                                            .padding(.horizontal, 6)
                                            .padding(.vertical, 2)
                                            .background(Capsule().fill(col.opacity(0.18)))
                                            .foregroundStyle(col)
                                        Text("×\(f.weight)")
                                            .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                                            .foregroundStyle(engine.theme.secondaryText)
                                    }
                                }
                            }
                        }
                    }
                    .padding()
                }
                .foregroundStyle(engine.theme.primaryText)
            }
            .navigationTitle(title)
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { fullscreenSankeyMode = nil }
                }
            }
        }
    }
    #endif

    private var storageCard: some View {
        let vols = engine.snapshot?.disks.volumes ?? []
        return GlassCard(theme: engine.theme, title: "Storage", trailing: vols.first.map { $0.fs_type } ?? "APFS") {
            ForEach(vols) { v in
                HStack(spacing: 14) {
                    RingGauge(
                        fraction: v.used_pct / 100.0,
                        lineWidth: {
                            #if os(tvOS)
                            return 10
                            #else
                            return 7
                            #endif
                        }(),
                        tint: engine.theme.accent,
                        track: Color.white.opacity(0.10),
                        valueText: String(format: "%.0f%%", v.used_pct),
                        label: "",
                        textColor: engine.theme.primaryText
                    )
                    #if os(tvOS)
                    .frame(width: 96, height: 96)
                    #else
                    .frame(width: 58, height: 58)
                    #endif

                    VStack(alignment: .leading, spacing: 5) {
                        Text(v.name)
                            #if os(tvOS)
                            .font(.system(size: 21, weight: .bold))
                            #else
                            .font(.system(size: 14, weight: .semibold))
                            #endif
                        Text("\(OStatFmt.bytes(v.free_bytes)) available of \(OStatFmt.bytes(v.total_bytes))")
                            #if os(tvOS)
                            .font(.system(size: 18, weight: .medium))
                            #else
                            .font(.caption)
                            #endif
                            .foregroundStyle(engine.theme.secondaryText)
                        Text("Used: \(OStatFmt.bytes(v.used_bytes)) · \(v.fs_type)")
                            #if os(tvOS)
                            .font(.system(size: 17, design: .monospaced))
                            #else
                            .font(.caption2.monospaced())
                            #endif
                            .foregroundStyle(engine.theme.secondaryText)
                    }
                    Spacer()
                }
            }
        }
    }

    // MARK: Network

    private var vpnBannerCard: some View {
        let proto = engine.vpnProtocol ?? "VPN Tunnel"
        let iface = engine.vpnInterface ?? "tunnel"
        let tip = engine.vpnIpv4
        return HStack(spacing: 10) {
            Image(systemName: "lock.shield.fill")
                .font(.system(size: 18, weight: .bold))
                .foregroundStyle(Color(red: 0.22, green: 0.88, blue: 0.64))
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    Text("VPN ACTIVE")
                        .font(.system(size: 11, weight: .heavy, design: .rounded))
                        .foregroundStyle(Color(red: 0.22, green: 0.88, blue: 0.64))
                    Text("· \(proto) (\(iface))")
                        .font(.system(size: 11, weight: .semibold, design: .monospaced))
                        .foregroundStyle(engine.theme.primaryText)
                        .lineLimit(1)
                }
                Text(
                    (tip.map { "Tunnel \($0) · " } ?? "") +
                    "WAN IP, DNS, Ping, Route & Speed traverse VPN; LAN uses physical Wi-Fi."
                )
                .font(.system(size: 10, weight: .medium))
                .foregroundStyle(engine.theme.secondaryText)
                .lineLimit(2)
            }
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 9)
        .background(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .fill(Color(red: 0.14, green: 0.72, blue: 0.52).opacity(engine.theme.isLight ? 0.16 : 0.18))
                .overlay(
                    RoundedRectangle(cornerRadius: 14, style: .continuous)
                        .stroke(Color(red: 0.22, green: 0.88, blue: 0.64).opacity(0.45), lineWidth: 1)
                )
        )
    }

    private var networkSection: some View {
        let tabs: [(Int, String, String)] = [
            (0, "Traffic", "waveform.path.ecg"),
            (1, "Info", "info.circle"),
            (2, "LAN", "dot.radiowaves.left.and.right"),
            (3, "Tools", "wrench.and.screwdriver"),
            (4, "Speed", "gauge.with.dots.needle.67percent"),
            (5, "Ports", "network"),
        ]
        return VStack(spacing: {
            #if os(tvOS)
            return 22
            #else
            return 14
            #endif
        }()) {
            if engine.vpnActive {
                vpnBannerCard
            }
            #if os(tvOS)
            // Full-width 10-foot sub-tab bar with explicit focusSection so Siri Remote always lands here cleanly
            HStack(spacing: 12) {
                ForEach(tabs, id: \.0) { idx, title, icon in
                    let active = networkSubTab == idx
                    Button {
                        withAnimation(.easeInOut(duration: 0.2)) {
                            networkSubTab = idx
                        }
                        if idx == 1 && engine.netInfo == nil {
                            engine.refreshNetworkAnalyzerInfo()
                        } else if idx == 5 && engine.inspector == nil {
                            engine.runOnDemandInspect()
                        }
                    } label: {
                        HStack(spacing: 8) {
                            Image(systemName: icon)
                                .font(.system(size: 19, weight: .semibold))
                            Text(title)
                                .font(.system(size: 20, weight: .bold, design: .rounded))
                                .lineLimit(1)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 14)
                        .padding(.horizontal, 14)
                        .foregroundStyle(active ? Color.white : engine.theme.primaryText)
                    }
                    .buttonStyle(LiquidGlassFocusButtonStyle(active: active, accent: engine.theme.accent, cornerRadius: 18, focusScale: 1.03))
                    .tvGlassFocusClean()
                }
            }
            .focusSection()
            #else
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 7) {
                    ForEach(tabs, id: \.0) { idx, title, icon in
                        let active = networkSubTab == idx
                        Button {
                            withAnimation(.easeInOut(duration: 0.2)) {
                                networkSubTab = idx
                            }
                            if idx == 1 && engine.netInfo == nil {
                                engine.refreshNetworkAnalyzerInfo()
                            } else if idx == 5 && engine.inspector == nil {
                                engine.runOnDemandInspect()
                            }
                        } label: {
                            HStack(spacing: 5) {
                                Image(systemName: icon)
                                    .font(.system(size: 11.5, weight: .semibold))
                                Text(title)
                                    .font(.system(size: 12.5, weight: .semibold))
                                    .lineLimit(1)
                                    .fixedSize(horizontal: true, vertical: false)
                            }
                            .padding(.vertical, 8)
                            .padding(.horizontal, 12)
                            .background(
                                Capsule().fill(active ? engine.theme.accent : Color.white.opacity(engine.theme.isLight ? 0.35 : 0.08))
                            )
                            .foregroundStyle(active ? Color.white : engine.theme.primaryText)
                        }
                        .ostatButtonStyle()
                    }
                }
            }
            #endif

            switch networkSubTab {
            case 0:
                networkTrafficView
            case 1:
                networkInfoAnalyzerView
            case 2:
                networkLanDiscoveryView
            case 3:
                networkToolsQueryView
            case 4:
                networkSpeedTestView
            default:
                networkInspectorSection(isPorts: true)
            }
        }
        #if !os(tvOS)
        .sheet(isPresented: Binding(
            get: { fullscreenSankeyMode != nil },
            set: { if !$0 { fullscreenSankeyMode = nil } }
        )) {
            fullscreenSankeySheet(mode: fullscreenSankeyMode ?? 1)
        }
        #endif
        .sheet(isPresented: $showMacBrowserSheet) {
            macBrowserSheetView
        }
        .sheet(isPresented: $showIpCalcSheet) {
            ipCalculatorSheetView
        }
    }

    private func compactHostLabel(_ raw: String) -> String {
        var s = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        while s.hasSuffix(".") { s.removeLast() }
        for suffix in [".local", ".lan", ".home", ".localdomain"] {
            if s.lowercased().hasSuffix(suffix) {
                s = String(s.dropLast(suffix.count))
                break
            }
        }
        if s.count <= 18 { return s }
        let parts = s.split(separator: ".").map(String.init)
        if parts.count >= 3 {
            let tail2 = "\(parts[parts.count - 2]).\(parts[parts.count - 1])"
            if tail2.count <= 18 { return tail2 }
        }
        return String(s.prefix(18))
    }

    private func splitRemoteHostPort(_ remote: String) -> (String, Int)? {
        let trimmed = remote.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.isEmpty || trimmed == "*:*" { return nil }
        if trimmed.hasPrefix("["), let closeIdx = trimmed.range(of: "]:") {
            let ip = String(trimmed[trimmed.index(after: trimmed.startIndex)..<closeIdx.lowerBound])
            let port = Int(trimmed[closeIdx.upperBound...]) ?? 0
            if ip.isEmpty || ip == "::" || ip == "::1" { return nil }
            return (ip, port)
        }
        if let colon = trimmed.lastIndex(of: ":") {
            let ip = String(trimmed[..<colon])
            let port = Int(trimmed[trimmed.index(after: colon)...]) ?? 0
            if ip.isEmpty || ip == "*" || ip == "0.0.0.0" || ip == "127.0.0.1" || ip == "::1" || ip == "::" { return nil }
            return (ip, port)
        }
        return nil
    }

    private var trafficSankeyFlows: [SankeyFlow] {
        guard let net = engine.snapshot?.network else { return [] }
        if trafficSankeyMode == 0 {
            var out: [SankeyFlow] = []
            // 1. Live active peer sockets (from inspector if loaded)
            if let ports = engine.inspector?.ports {
                var agg: [String: (String, String, String, UInt32)] = [:]
                for p in ports {
                    guard let rem = p.remote_addr, let (ip, rport) = splitRemoteHostPort(rem) else { continue }
                    let tag: String = p.protocolName.hasPrefix("UDP")
                        ? (rport == 53 || rport == 853 ? "DNS" : "UDP")
                        : (rport == 443 || rport == 8443 ? "HTTPS" : (rport == 80 ? "HTTP" : (rport == 53 ? "DNS" : (rport == 22 ? "SSH" : "ESTABLISHED"))))
                    let hostLbl = compactHostLabel(ip)
                    let key = "\(p.process)|\(hostLbl)|\(tag)"
                    if let cur = agg[key] {
                        agg[key] = (cur.0, cur.1, cur.2, cur.3 + 1)
                    } else {
                        agg[key] = (p.process, hostLbl, tag, 2)
                    }
                }
                for (_, v) in agg.sorted(by: { $0.value.3 > $1.value.3 }).prefix(8) {
                    out.append(SankeyFlow(source: v.0, target: v.1, weight: v.3, tag: v.2))
                }
            }
            // 2. Active OS interface -> Gateway, DNS, Public Exit, Ping Target & Discovered LAN Hosts
            let prim = net.interfaces.first(where: { $0.is_primary }) ?? net.interfaces.first
            let srcLabel: String = {
                guard let name = prim?.name else { return "Active Link" }
                if name.hasPrefix("en") { return "Wi-Fi (\(name))" }
                if name.hasPrefix("pdp_ip") { return "Cellular (\(name))" }
                if name.hasPrefix("utun") { return "VPN (\(name))" }
                return name
            }()
            var lanNames: [String: String] = [:]
            if let hosts = engine.lanScan?.hosts {
                for h in hosts {
                    if let hn = h.hostname, !hn.isEmpty {
                        lanNames[h.ip] = compactHostLabel(hn)
                    }
                }
            }
            if let conn = engine.netInfo?.connection {
                if let gw = conn.default_gateway_v4, !gw.isEmpty {
                    let lbl = lanNames[gw].map { "GW · \($0)" } ?? "GW · \(compactHostLabel(gw))"
                    out.append(SankeyFlow(source: srcLabel, target: lbl, weight: 6, tag: "LAN"))
                }
                for dns in conn.dns_servers_v4.prefix(2) {
                    out.append(SankeyFlow(source: srcLabel, target: "DNS · \(compactHostLabel(dns))", weight: 4, tag: "DNS"))
                }
                if let ext4 = conn.external_ipv4, !ext4.isEmpty {
                    out.append(SankeyFlow(source: srcLabel, target: "WAN · \(compactHostLabel(ext4))", weight: 5, tag: "HTTPS"))
                }
            }
            out.append(SankeyFlow(source: srcLabel, target: "1.1.1.1", weight: 3, tag: "ESTABLISHED"))
            if let hosts = engine.lanScan?.hosts {
                for h in hosts.filter({ !$0.is_gateway }).sorted(by: { $0.open_ports.count > $1.open_ports.count }).prefix(4) {
                    let lbl = compactHostLabel((h.hostname?.isEmpty == false ? h.hostname! : h.ip))
                    out.append(SankeyFlow(source: srcLabel, target: lbl, weight: UInt32(max(2, h.open_ports.count + 1)), tag: "LAN"))
                }
            }
            return out
        }

        var out: [SankeyFlow] = []
        if trafficSankeyMode == 2 {
            let rxW = net.total_rx_bytes_per_sec > 0 ? max(1, UInt32(min(Double(UInt32.max / 2), net.total_rx_bytes_per_sec / 256.0))) : 0
            let txW = net.total_tx_bytes_per_sec > 0 ? max(1, UInt32(min(Double(UInt32.max / 2), net.total_tx_bytes_per_sec / 256.0))) : 0
            let src = net.interfaces.first(where: { $0.is_primary })?.name ?? "Active Link"
            if rxW > 0 { out.append(SankeyFlow(source: src, target: "↓ Download", weight: rxW, tag: "RX")) }
            if txW > 0 { out.append(SankeyFlow(source: src, target: "↑ Upload", weight: txW, tag: "TX")) }
            if !out.isEmpty { return out }
        }
        for iface in net.interfaces.prefix(7) {
            let rxKb = UInt32(min(UInt64(UInt32.max / 4), iface.total_rx_bytes / 1024))
            let txKb = UInt32(min(UInt64(UInt32.max / 4), iface.total_tx_bytes / 1024))
            let label = iface.name.hasPrefix("en") ? "Wi-Fi (\(iface.name))"
                : (iface.name.hasPrefix("pdp_ip") ? "Cellular (\(iface.name))"
                : (iface.name.hasPrefix("utun") ? "VPN (\(iface.name))" : iface.name))
            if rxKb > 0 { out.append(SankeyFlow(source: label, target: "↓ Download", weight: rxKb, tag: "RX")) }
            if txKb > 0 { out.append(SankeyFlow(source: label, target: "↑ Upload", weight: txKb, tag: "TX")) }
        }
        return out
    }

    @ViewBuilder
    private var trafficSankeyCard: some View {
        GlassCard(
            theme: engine.theme,
            title: "Traffic Flow Sankey",
            trailing: trafficSankeyMode == 0 ? "Active Hosts" : (trafficSankeyMode == 1 ? "Boot Volume" : "Live Rate")
        ) {
            HStack(spacing: 6) {
                ForEach([(0, "Hosts"), (1, "Ifaces"), (2, "Live")], id: \.0) { mode, lbl in
                    let act = trafficSankeyMode == mode
                    Button {
                        trafficSankeyMode = mode
                        if mode == 0 && engine.netInfo == nil {
                            engine.refreshNetworkAnalyzerInfo()
                        }
                    } label: {
                        Text(lbl)
                            .font(.system(size: 11.5, weight: .bold))
                            .lineLimit(1)
                            .fixedSize(horizontal: true, vertical: false)
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 6)
                            .background(Capsule().fill(act ? engine.theme.accent : Color.white.opacity(0.08)))
                            .foregroundStyle(act ? .white : engine.theme.primaryText)
                    }.ostatButtonStyle()
                }
                if trafficSankeyMode == 0 {
                    Button {
                        engine.refreshNetworkAnalyzerInfo()
                        engine.runOnDemandInspect()
                    } label: {
                        Image(systemName: "arrow.clockwise")
                            .font(.system(size: 11, weight: .bold))
                            .padding(.horizontal, 10)
                            .padding(.vertical, 6)
                            .background(Capsule().fill(Color.white.opacity(0.10)))
                            .foregroundStyle(engine.theme.primaryText)
                    }.ostatButtonStyle()
                }
                #if !os(tvOS)
                Button {
                    fullscreenSankeyMode = 2
                } label: {
                    Image(systemName: "arrow.up.left.and.arrow.down.right")
                        .font(.system(size: 11, weight: .bold))
                        .padding(.horizontal, 10)
                        .padding(.vertical, 6)
                        .background(Capsule().fill(Color.white.opacity(0.10)))
                        .foregroundStyle(engine.theme.primaryText)
                }.ostatButtonStyle()
                #endif
            }
            SankeyDiagramView(
                flows: trafficSankeyFlows,
                theme: engine.theme,
                emptyMessage: trafficSankeyMode == 0
                    ? "Inspecting active network hosts…"
                    : "Waiting for interface RX/TX traffic counters…"
            )
            #if !os(tvOS)
            .onTapGesture {
                fullscreenSankeyMode = 2
            }
            #endif
            if trafficSankeyMode == 0 {
                HStack(spacing: 12) {
                    ForEach([
                        ("HTTPS", Color(red: 0.28, green: 0.86, blue: 0.56)),
                        ("TCP / LAN", engine.theme.accent),
                        ("DNS", Color(red: 0.66, green: 0.54, blue: 0.98)),
                        ("UDP", Color(red: 0.98, green: 0.70, blue: 0.26)),
                    ], id: \.0) { lbl, col in
                        HStack(spacing: 4) {
                            Circle().fill(col).frame(width: 7, height: 7)
                            Text(lbl).font(.caption2).foregroundStyle(engine.theme.secondaryText)
                        }
                    }
                    Spacer()
                }
            } else {
                HStack(spacing: 14) {
                    HStack(spacing: 4) {
                        Circle().fill(engine.theme.accent).frame(width: 7, height: 7)
                        Text("↓ Download (RX)").font(.caption2).foregroundStyle(engine.theme.secondaryText)
                    }
                    HStack(spacing: 4) {
                        Circle().fill(engine.theme.secondary).frame(width: 7, height: 7)
                        Text("↑ Upload (TX)").font(.caption2).foregroundStyle(engine.theme.secondaryText)
                    }
                    Spacer()
                }
            }
        }
        .onAppear {
            if engine.netInfo == nil {
                engine.refreshNetworkAnalyzerInfo()
            }
            if engine.inspector == nil {
                engine.runOnDemandInspect()
            }
        }
    }

    @ViewBuilder
    private var networkTrafficView: some View {
        #if os(tvOS)
        VStack(spacing: 24) {
            networkCard
            trafficSankeyCard
            if let ifaces = engine.snapshot?.network.interfaces, !ifaces.isEmpty {
                GlassCard(theme: engine.theme, title: "Interfaces") {
                    ForEach(ifaces) { iface in
                        VStack(alignment: .leading, spacing: 8) {
                            HStack {
                                Text(iface.name + (iface.is_primary ? " ★" : ""))
                                    .font(.system(size: 22, weight: .bold))
                                Spacer()
                                Text(iface.ipv4 ?? iface.ipv6 ?? "No IP")
                                    .font(.system(size: 20, design: .monospaced))
                                    .foregroundStyle(engine.theme.secondaryText)
                            }
                            HStack {
                                Text("Total ↓ \(OStatFmt.bytes(iface.total_rx_bytes))")
                                Spacer()
                                Text("Total ↑ \(OStatFmt.bytes(iface.total_tx_bytes))")
                            }
                            .font(.system(size: 18, design: .monospaced))
                            .foregroundStyle(engine.theme.secondaryText)
                        }
                        .padding(.vertical, 8)
                    }
                }
            }
        }
        #else
        VStack(spacing: 14) {
            networkCard
            trafficSankeyCard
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

    // MARK: Network Analyzer — Info, MAC Browser, IP Calculator

    @ViewBuilder
    private var networkInfoAnalyzerView: some View {
        let info = engine.netInfo
        VStack(spacing: 14) {
            // Full-width 50/50 Primary Utility Buttons (zero truncation!)
            HStack(spacing: 12) {
                Button {
                    if let b = info?.wifi.bssid { macInput = b }
                    engine.runMacLookup(macInput)
                    showMacBrowserSheet = true
                } label: {
                    HStack(spacing: 8) {
                        Image(systemName: "barcode.viewfinder")
                            #if os(tvOS)
                            .font(.system(size: 20, weight: .semibold))
                            #else
                            .font(.system(size: 13, weight: .semibold))
                            #endif
                        Text("MAC Browser")
                            #if os(tvOS)
                            .font(.system(size: 20, weight: .bold))
                            #else
                            .font(.system(size: 13, weight: .semibold))
                            #endif
                            .lineLimit(1)
                            .minimumScaleFactor(0.85)
                    }
                    .frame(maxWidth: .infinity)
                    #if os(tvOS)
                    .padding(.vertical, 16)
                    #else
                    .padding(.vertical, 10)
                    #endif
                    .padding(.horizontal, 12)
                    .background(Capsule().fill(engine.theme.accent.opacity(0.22)))
                    .foregroundStyle(engine.theme.primaryText)
                }
                .ostatButtonStyle()

                Button {
                    if let ip = info?.wifi.ipv4 {
                        ipCalcInput = "\(ip)/24"
                        ipCalcSplitPrefix = 25
                    }
                    engine.runIpCalc(ipCalcInput, splitPrefix: ipCalcSplitPrefix, supernet: ipCalcSupernetOther, member: ipCalcMemberTest)
                    showIpCalcSheet = true
                } label: {
                    HStack(spacing: 8) {
                        Image(systemName: "number.square")
                            #if os(tvOS)
                            .font(.system(size: 20, weight: .semibold))
                            #else
                            .font(.system(size: 13, weight: .semibold))
                            #endif
                        Text("IP Calculator")
                            #if os(tvOS)
                            .font(.system(size: 20, weight: .bold))
                            #else
                            .font(.system(size: 13, weight: .semibold))
                            #endif
                            .lineLimit(1)
                            .minimumScaleFactor(0.85)
                    }
                    .frame(maxWidth: .infinity)
                    #if os(tvOS)
                    .padding(.vertical, 16)
                    #else
                    .padding(.vertical, 10)
                    #endif
                    .padding(.horizontal, 12)
                    .background(Capsule().fill(engine.theme.accent.opacity(0.22)))
                    .foregroundStyle(engine.theme.primaryText)
                }
                .ostatButtonStyle()
            }

            // Connection Card
            GlassCard(
                theme: engine.theme,
                title: "Connection",
                trailing: info.map { String($0.timestamp.suffix(8)) } ?? "On-Demand"
            ) {
                if let conn = info?.connection {
                    HStack(spacing: 8) {
                        Button {
                            engine.refreshNetworkAnalyzerInfo()
                        } label: {
                            HStack(spacing: 5) {
                                Image(systemName: "arrow.clockwise")
                                    .font(.system(size: 11, weight: .bold))
                                Text("Refresh")
                                    .font(.system(size: 11.5, weight: .semibold))
                                    .lineLimit(1)
                                    .fixedSize(horizontal: true, vertical: false)
                            }
                            .padding(.horizontal, 11)
                            .padding(.vertical, 6)
                            .background(Capsule().fill(Color.white.opacity(0.10)))
                            .foregroundStyle(engine.theme.primaryText)
                        }
                        .ostatButtonStyle()

                        #if !os(tvOS)
                        ShareLink(item: engine.buildNetworkReportText()) {
                            HStack(spacing: 5) {
                                Image(systemName: "square.and.arrow.up")
                                    .font(.system(size: 11, weight: .bold))
                                Text("Share Report")
                                    .font(.system(size: 11.5, weight: .semibold))
                                    .lineLimit(1)
                                    .fixedSize(horizontal: true, vertical: false)
                            }
                            .padding(.horizontal, 11)
                            .padding(.vertical, 6)
                            .background(Capsule().fill(engine.theme.accent.opacity(0.18)))
                            .foregroundStyle(engine.theme.accent)
                        }
                        #endif
                        Spacer()
                    }
                    Divider().opacity(0.16)
                    infoRow("Gateway IPv4", conn.default_gateway_v4 ?? "N/A")
                    infoRow("DNS Server IP", conn.dns_servers_v4.isEmpty ? "N/A" : conn.dns_servers_v4.joined(separator: ", "))
                    HStack(spacing: 8) {
                        Text("External IP")
                            .font(.caption)
                            .foregroundStyle(engine.theme.secondaryText)
                            .lineLimit(1)
                            .fixedSize(horizontal: true, vertical: false)
                        Spacer(minLength: 4)
                        if let ext4 = conn.external_ipv4, !ext4.isEmpty {
                            Button {
                                engine.lookupIpGeo(ext4)
                            } label: {
                                HStack(spacing: 4) {
                                    Text(ext4)
                                        .font(.caption.monospaced().bold())
                                        .lineLimit(1)
                                        .minimumScaleFactor(0.8)
                                    Image(systemName: "mappin.and.ellipse")
                                        .font(.system(size: 10, weight: .bold))
                                }
                                .padding(.horizontal, 8)
                                .padding(.vertical, 4)
                                .background(Capsule().fill(engine.theme.accent.opacity(0.18)))
                                .foregroundStyle(engine.theme.accent)
                            }
                            .ostatButtonStyle()
                        } else {
                            Text("N/A")
                                .font(.caption.monospaced())
                                .foregroundStyle(engine.theme.primaryText)
                        }
                        Button {
                            engine.fetchExternalIps()
                        } label: {
                            Text(engine.isFetchingExtIp ? "…" : "Reload")
                                .font(.caption2.bold())
                                .lineLimit(1)
                                .fixedSize(horizontal: true, vertical: false)
                                .padding(.horizontal, 9)
                                .padding(.vertical, 4)
                                .background(Capsule().fill(engine.theme.accent.opacity(0.22)))
                                .foregroundStyle(engine.theme.accent)
                        }
                        .ostatButtonStyle()
                    }
                    if let gw6 = conn.default_gateway_v6, gw6.count > 20 {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Gateway IPv6")
                                .font(.caption)
                                .foregroundStyle(engine.theme.secondaryText)
                            Text(gw6)
                                .font(.system(size: 11, design: .monospaced))
                                .foregroundStyle(engine.theme.primaryText)
                                .lineLimit(1)
                                .minimumScaleFactor(0.75)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    } else {
                        infoRow("Gateway IPv6", conn.default_gateway_v6 ?? "N/A")
                    }
                    infoRow("DNS IPv6", conn.dns_servers_v6.isEmpty ? "N/A" : conn.dns_servers_v6.joined(separator: ", "))
                    infoRow("External IPv6", conn.external_ipv6 ?? "N/A")
                    infoRow("HTTP Proxy", conn.http_proxy ?? "N/A")
                } else {
                    HStack(spacing: 8) {
                        ProgressView()
                        Text("Inspecting local routing, DNS, and interfaces…")
                            .font(.caption)
                            .foregroundStyle(engine.theme.secondaryText)
                    }
                }
            }

            // Public IP Geolocation & GPS Card (opened by tapping External IP)
            if let geo = engine.publicIpGeo {
                let loc = [geo.city, geo.region, geo.country_code ?? geo.country].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: ", ")
                GlassCard(theme: engine.theme, title: "Public IP · GPS & rDNS", trailing: geo.ip) {
                    if let lat = geo.lat, let lon = geo.lon {
                        GeoWorldRouteMapView(
                            pins: [GeoMapPinDTO(id: geo.ip, label: geo.hostname ?? geo.ip, subtitle: loc.isEmpty ? (geo.isp ?? geo.ip) : loc, lat: lat, lon: lon, hopNum: nil)],
                            selectedId: geo.ip,
                            theme: engine.theme,
                            onSelect: { _ in }
                        )
                        infoRow("Coordinates", String(format: "%.4f° %@, %.4f° %@", abs(lat), lat >= 0 ? "N" : "S", abs(lon), lon >= 0 ? "E" : "W"))
                    }
                    if let host = geo.hostname, !host.isEmpty { infoRow("Reverse DNS", host) }
                    if !loc.isEmpty { infoRow("Location", loc) }
                    if let isp = geo.isp, !isp.isEmpty { infoRow("ISP", isp) }
                    if let asn = geo.asn, !asn.isEmpty { infoRow("ASN", asn) }
                    if let tz = geo.timezone, !tz.isEmpty { infoRow("Timezone", tz) }
                }
            }

            // Wi-Fi Information Card
            if let wifi = info?.wifi {
                GlassCard(
                    theme: engine.theme,
                    title: "Wi-Fi Information",
                    trailing: wifi.connected ? "Connected · \(wifi.interface)" : "Disconnected"
                ) {
                    infoRow("Network Connected", wifi.connected ? "Yes" : "No")
                    if let ssid = wifi.ssid { infoRow("SSID", ssid) }
                    if let bssid = wifi.bssid { infoRow("BSSID", bssid) }
                    if let vendor = wifi.vendor { infoRow("Vendor", vendor) }
                    if let sec = wifi.security_type { infoRow("Security Type", sec) }
                    infoRow("IP Address", wifi.ipv4 ?? "N/A")
                    infoRow("Subnet Mask", wifi.subnet_mask ?? "N/A")
                    if !wifi.ipv6_addresses.isEmpty {
                        VStack(alignment: .leading, spacing: 3) {
                            Text("IPv6 Addresses")
                                .font(.caption)
                                .foregroundStyle(engine.theme.secondaryText)
                            ForEach(wifi.ipv6_addresses, id: \.self) { v6 in
                                Text(v6)
                                    .font(.system(size: 10.5, design: .monospaced))
                                    .foregroundStyle(engine.theme.primaryText)
                                    .lineLimit(1)
                                    .minimumScaleFactor(0.75)
                            }
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    infoRow("Received Since Boot", OStatFmt.bytes(wifi.rx_since_boot_bytes))
                    infoRow("Sent Since Boot", OStatFmt.bytes(wifi.tx_since_boot_bytes))
                }
            }

            // Data SIM Information Card
            if let sim = info?.data_sim {
                GlassCard(
                    theme: engine.theme,
                    title: "Data SIM Information",
                    trailing: sim.network_type ?? sim.interface
                ) {
                    infoRow("Network Connected", sim.connected ? "Yes" : "No")
                    if let nt = sim.network_type { infoRow("Network Type", nt) }
                    infoRow("IP Address", sim.ipv4 ?? "N/A")
                    if !sim.ipv6_addresses.isEmpty {
                        VStack(alignment: .leading, spacing: 3) {
                            Text("IPv6 Addresses")
                                .font(.caption)
                                .foregroundStyle(engine.theme.secondaryText)
                            ForEach(sim.ipv6_addresses, id: \.self) { v6 in
                                Text(v6)
                                    .font(.system(size: 10.5, design: .monospaced))
                                    .foregroundStyle(engine.theme.primaryText)
                                    .lineLimit(1)
                                    .minimumScaleFactor(0.75)
                            }
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    infoRow("Received Since Boot", OStatFmt.bytes(sim.rx_since_boot_bytes))
                    infoRow("Sent Since Boot", OStatFmt.bytes(sim.tx_since_boot_bytes))
                }
            }

            // Non-Data SIM Card
            if let nd = info?.non_data_sim_type {
                GlassCard(theme: engine.theme, title: "Non-Data SIM Information") {
                    infoRow("Network Type", nd)
                }
            }
        }
    }

    // MARK: Network Analyzer — LAN Hosts / Bonjour / UPnP Discovery

    @ViewBuilder
    private var networkLanDiscoveryView: some View {
        #if os(tvOS)
        HStack(alignment: .top, spacing: 22) {
            // Left Column: Controls (ZERO blown-out white TextField!)
            GlassCard(
                theme: engine.theme,
                title: "LAN Discovery",
                trailing: engine.isScanningLan ? "Scanning…" : "0% idle"
            ) {
                VStack(alignment: .leading, spacing: 14) {
                    // Mode Switcher
                    HStack(spacing: 8) {
                        ForEach([(0, "Hosts"), (1, "Bonjour"), (2, "UPnP")], id: \.0) { idx, lbl in
                            let active = lanSubMode == idx
                            Button {
                                lanSubMode = idx
                            } label: {
                                Text(lbl)
                                    .font(.system(size: 18, weight: .bold))
                                    .lineLimit(1)
                                    .frame(maxWidth: .infinity)
                                    .padding(.vertical, 12)
                                    .background(Capsule().fill(active ? engine.theme.accent : Color.white.opacity(0.09)))
                                    .foregroundStyle(active ? Color.white : engine.theme.primaryText)
                            }
                            .ostatButtonStyle()
                        }
                    }

                    // Custom CIDR Input + Quick-Pick Subnets (high-contrast on tvOS focus!)
                    if lanSubMode == 0 {
                        Text("TARGET SUBNET / CUSTOM CIDR")
                            .font(.system(size: 13, weight: .bold))
                            .foregroundStyle(engine.theme.secondaryText)
                            .tracking(0.6)

                        TextField(
                            "",
                            text: $lanSubnetInput,
                            prompt: Text("Auto (/24) or CIDR (e.g. 10.0.0.0/24)")
                                .foregroundStyle(tvLanCidrFocused ? Color.black.opacity(0.55) : engine.theme.secondaryText)
                        )
                        .focused($tvLanCidrFocused)
                        .font(.system(size: 18, weight: .semibold, design: .monospaced))
                        .foregroundStyle(tvLanCidrFocused ? Color.black : engine.theme.primaryText)
                        .tint(engine.theme.accent)
                        .submitLabel(.search)
                        .onSubmit {
                            engine.runLanDiscovery(mode: lanSubMode, subnet: lanSubnetInput)
                        }

                        let presetCols = [GridItem(.flexible(), spacing: 8), GridItem(.flexible(), spacing: 8)]
                        LazyVGrid(columns: presetCols, spacing: 8) {
                            ForEach([
                                ("Auto (/24)", ""),
                                ("192.168.1.0/24", "192.168.1.0/24"),
                                ("192.168.0.0/24", "192.168.0.0/24"),
                                ("192.168.2.0/24", "192.168.2.0/24"),
                                ("10.0.0.0/24", "10.0.0.0/24"),
                                ("172.16.0.0/24", "172.16.0.0/24"),
                            ], id: \.0) { lbl, val in
                                let active = lanSubnetInput.trimmingCharacters(in: .whitespaces) == val
                                Button {
                                    lanSubnetInput = val
                                } label: {
                                    Text(lbl)
                                        .font(.system(size: 16, weight: .bold, design: .monospaced))
                                        .lineLimit(1)
                                        .minimumScaleFactor(0.8)
                                        .frame(maxWidth: .infinity)
                                        .padding(.vertical, 11)
                                        .padding(.horizontal, 10)
                                        .background(Capsule().fill(active ? engine.theme.accent : Color.white.opacity(0.08)))
                                        .foregroundStyle(active ? Color.white : engine.theme.primaryText)
                                }
                                .ostatButtonStyle()
                            }
                        }
                    }

                    // Primary Scan CTA
                    Button {
                        engine.runLanDiscovery(mode: lanSubMode, subnet: lanSubnetInput)
                    } label: {
                        HStack(spacing: 10) {
                            if engine.isScanningLan {
                                ProgressView().tint(.white)
                            } else {
                                Image(systemName: "dot.radiowaves.left.and.right")
                                    .font(.system(size: 20, weight: .bold))
                            }
                            let modeLabel = lanSubMode == 0 ? "Scan LAN Hosts" : (lanSubMode == 1 ? "Scan Bonjour" : "Scan UPnP")
                            Text(engine.isScanningLan ? "Stop Scan" : modeLabel)
                                .font(.system(size: 21, weight: .bold))
                                .lineLimit(1)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 16)
                        .background(Capsule().fill(engine.isScanningLan ? Color(red: 0.90, green: 0.33, blue: 0.40) : Color(red: 0.14, green: 0.68, blue: 0.42)))
                        .foregroundStyle(.white)
                    }
                    .ostatButtonStyle(cornerRadius: 999, focusScale: 1.02)

                    if engine.isScanningLan {
                        let total = max(1, engine.lanProgressTotal)
                        let frac = min(1.0, max(0.03, Double(engine.lanProgressDone) / Double(total)))
                        VStack(alignment: .leading, spacing: 8) {
                            ProgressView(value: frac, total: 1.0)
                                .tint(engine.theme.accent)
                            Text(lanSubMode == 0 && !engine.lanProgressIp.isEmpty ? "Scanning \(engine.lanProgressIp) · \(engine.lanProgressFound) up" : engine.lanProgressStage)
                                .font(.system(size: 15, weight: .semibold, design: .monospaced))
                                .foregroundStyle(engine.theme.secondaryText)
                                .lineLimit(1)
                        }
                    }
                }
            }
            .frame(width: 450)
            .focusSection()

            // Right Column: Siri-Remote Focusable Devices List (press Right from Scan -> glide Up/Down through every device!)
            Group {
                if lanSubMode == 0 {
                    let res = engine.lanScan
                    GlassCard(
                        theme: engine.theme,
                        title: res.map { "\($0.subnet_cidr) (\($0.hosts.count) hosts)" } ?? "LAN Devices",
                        trailing: res.map { "\($0.scan_ms) ms" } ?? "Ready"
                    ) {
                        if let hosts = res?.hosts, !hosts.isEmpty {
                            ScrollView(.vertical, showsIndicators: true) {
                                LazyVStack(spacing: 10) {
                                    ForEach(hosts) { h in
                                        let expanded = expandedLanHostIp == h.ip
                                        VStack(alignment: .leading, spacing: 8) {
                                            Button {
                                                withAnimation(.easeInOut(duration: 0.16)) {
                                                    expandedLanHostIp = expanded ? nil : h.ip
                                                }
                                            } label: {
                                                HStack(spacing: 12) {
                                                    VStack(alignment: .leading, spacing: 3) {
                                                        Text(h.hostname ?? h.ip)
                                                            .font(.system(size: 19, weight: .bold))
                                                            .foregroundStyle(engine.theme.primaryText)
                                                            .lineLimit(1)
                                                        Text(h.ip + (h.vendor.map { " · \($0)" } ?? ""))
                                                            .font(.system(size: 16, design: .monospaced))
                                                            .foregroundStyle(engine.theme.secondaryText)
                                                            .lineLimit(1)
                                                    }
                                                    Spacer()
                                                    HStack(spacing: 6) {
                                                        if h.is_gateway { lanBadge("G", color: .red) }
                                                        if h.is_self { lanBadge("S", color: .orange) }
                                                        if h.has_web == true { lanBadge("W", color: .cyan) }
                                                        if h.has_bonjour == true { lanBadge("B", color: Color(red: 0.72, green: 0.48, blue: 0.24)) }
                                                        if h.latency_ms != nil { lanBadge("P", color: Color(red: 0.22, green: 0.78, blue: 0.48)) }
                                                    }
                                                    Image(systemName: expanded ? "chevron.down" : "chevron.right")
                                                        .font(.system(size: 15, weight: .bold))
                                                        .foregroundStyle(engine.theme.secondaryText)
                                                }
                                                .padding(.horizontal, 16)
                                                .padding(.vertical, 12)
                                                .background(RoundedRectangle(cornerRadius: 14).fill(expanded ? engine.theme.accent.opacity(0.22) : Color.white.opacity(0.06)))
                                            }
                                            .ostatButtonStyle(cornerRadius: 14, focusScale: 1.01)

                                            if expanded {
                                                HStack(spacing: 10) {
                                                    Button {
                                                        netToolHost = h.ip; netToolKind = 0; networkSubTab = 3
                                                        engine.runNetDiagnosticTool(kind: 0, host: h.ip)
                                                    } label: {
                                                        Text("Ping")
                                                            .font(.system(size: 16, weight: .bold))
                                                            .padding(.horizontal, 16).padding(.vertical, 9)
                                                            .background(Capsule().fill(engine.theme.accent))
                                                            .foregroundStyle(.white)
                                                    }.ostatButtonStyle()
                                                    Button {
                                                        netToolHost = h.ip; netToolKind = 2; portScanMode = "common"; networkSubTab = 3
                                                        engine.runNetDiagnosticTool(kind: 2, host: h.ip, portMode: "common")
                                                    } label: {
                                                        Text("Common Ports")
                                                            .font(.system(size: 16, weight: .bold))
                                                            .padding(.horizontal, 16).padding(.vertical, 9)
                                                            .background(Capsule().fill(Color(red: 0.14, green: 0.68, blue: 0.42)))
                                                            .foregroundStyle(.white)
                                                    }.ostatButtonStyle()
                                                    Button {
                                                        netToolHost = h.ip; netToolKind = 1; networkSubTab = 3
                                                        engine.runNetDiagnosticTool(kind: 1, host: h.ip)
                                                    } label: {
                                                        Text("Route")
                                                            .font(.system(size: 16, weight: .bold))
                                                            .padding(.horizontal, 16).padding(.vertical, 9)
                                                            .background(Capsule().fill(Color.white.opacity(0.14)))
                                                            .foregroundStyle(engine.theme.primaryText)
                                                    }.ostatButtonStyle()
                                                }
                                                .padding(.leading, 12)
                                                .padding(.bottom, 6)
                                            }
                                        }
                                    }
                                }
                                .padding(6)
                            }
                            .frame(maxHeight: 620)
                        } else {
                            Text("Select Scan LAN Hosts to discover routers, Macs, phones, TVs, and IoT devices on your network.")
                                .font(.system(size: 18, weight: .medium))
                                .foregroundStyle(engine.theme.secondaryText)
                                .padding(.vertical, 16)
                        }
                    }
                } else if lanSubMode == 1 {
                    let res = engine.bonjourScan
                    GlassCard(
                        theme: engine.theme,
                        title: "Bonjour Services",
                        trailing: res.map { "\($0.services.count) · \($0.scan_ms) ms" } ?? "Ready"
                    ) {
                        if let svcs = res?.services, !svcs.isEmpty {
                            ScrollView(.vertical, showsIndicators: true) {
                                LazyVStack(spacing: 10) {
                                    ForEach(svcs) { s in
                                        let expanded = expandedBonjourType == s.service_type
                                        Button {
                                            withAnimation(.easeInOut(duration: 0.16)) {
                                                expandedBonjourType = expanded ? nil : s.service_type
                                            }
                                        } label: {
                                            HStack(spacing: 12) {
                                                VStack(alignment: .leading, spacing: 3) {
                                                    Text(s.service_type)
                                                        .font(.system(size: 18, weight: .bold, design: .monospaced))
                                                        .foregroundStyle(engine.theme.primaryText)
                                                        .lineLimit(1)
                                                    Text("\(s.instances.count) instance\(s.instances.count == 1 ? "" : "s")")
                                                        .font(.system(size: 15))
                                                        .foregroundStyle(engine.theme.secondaryText)
                                                }
                                                Spacer()
                                                Image(systemName: expanded ? "chevron.down" : "chevron.right")
                                                    .foregroundStyle(engine.theme.secondaryText)
                                            }
                                            .padding(.horizontal, 16)
                                            .padding(.vertical, 12)
                                            .background(RoundedRectangle(cornerRadius: 14).fill(Color.white.opacity(0.06)))
                                        }
                                        .ostatButtonStyle(cornerRadius: 14, focusScale: 1.01)
                                    }
                                }
                                .padding(6)
                            }
                            .frame(maxHeight: 620)
                        } else {
                            Text("Select Scan Bonjour to query local mDNS / DNS-SD services (_airplay._tcp, _companion-link._tcp, etc.).")
                                .font(.system(size: 18, weight: .medium))
                                .foregroundStyle(engine.theme.secondaryText)
                                .padding(.vertical, 16)
                        }
                    }
                } else {
                    let res = engine.upnpScan
                    GlassCard(
                        theme: engine.theme,
                        title: "UPnP Devices",
                        trailing: res.map { "\($0.devices.count) · \($0.scan_ms) ms" } ?? "Ready"
                    ) {
                        if let devs = res?.devices, !devs.isEmpty {
                            ScrollView(.vertical, showsIndicators: true) {
                                LazyVStack(spacing: 10) {
                                    ForEach(devs) { d in
                                        Button {
                                            netToolHost = d.ip; netToolKind = 0; networkSubTab = 3
                                            engine.runNetDiagnosticTool(kind: 0, host: d.ip)
                                        } label: {
                                            HStack(spacing: 12) {
                                                VStack(alignment: .leading, spacing: 3) {
                                                    Text(d.friendly_name)
                                                        .font(.system(size: 19, weight: .bold))
                                                        .foregroundStyle(engine.theme.primaryText)
                                                        .lineLimit(1)
                                                    Text([d.ip, d.manufacturer, d.model_name].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · "))
                                                        .font(.system(size: 15, design: .monospaced))
                                                        .foregroundStyle(engine.theme.secondaryText)
                                                        .lineLimit(1)
                                                }
                                                Spacer()
                                                lanBadge("UPnP", color: .purple)
                                            }
                                            .padding(.horizontal, 16)
                                            .padding(.vertical, 12)
                                            .background(RoundedRectangle(cornerRadius: 14).fill(Color.white.opacity(0.06)))
                                        }
                                        .ostatButtonStyle(cornerRadius: 14, focusScale: 1.01)
                                    }
                                }
                                .padding(6)
                            }
                            .frame(maxHeight: 620)
                        } else {
                            Text("Select Scan UPnP to discover smart TVs, streamers, routers, and media renderers.")
                                .font(.system(size: 18, weight: .medium))
                                .foregroundStyle(engine.theme.secondaryText)
                                .padding(.vertical, 16)
                        }
                    }
                }
            }
            .frame(maxWidth: .infinity)
            .focusSection()
        }
        #else
        VStack(spacing: 14) {
            GlassCard(
                theme: engine.theme,
                title: "LAN Discovery",
                trailing: engine.isScanningLan ? "Scanning…" : "0% idle"
            ) {
                VStack(spacing: 10) {
                    // Row 1: Full-width 3-way segmented mode selector (zero squeezing!)
                    HStack(spacing: 8) {
                        ForEach([(0, "Hosts"), (1, "Bonjour"), (2, "UPnP")], id: \.0) { idx, lbl in
                            let active = lanSubMode == idx
                            Button {
                                lanSubMode = idx
                            } label: {
                                Text(lbl)
                                    .font(.system(size: 12.5, weight: .semibold))
                                    .lineLimit(1)
                                    .frame(maxWidth: .infinity)
                                    .padding(.vertical, 8)
                                    .background(Capsule().fill(active ? engine.theme.accent : Color.white.opacity(0.08)))
                                    .foregroundStyle(active ? Color.white : engine.theme.primaryText)
                            }
                            .ostatButtonStyle()
                        }
                    }

                    // Row 1b: Custom LAN Range / CIDR Input + Quick-Pick Subnets (Hosts mode)
                    if lanSubMode == 0 {
                        HStack(spacing: 6) {
                            Image(systemName: "network")
                                .font(.system(size: 11.5, weight: .semibold))
                                .foregroundStyle(engine.theme.secondaryText)
                            TextField("Auto (/24) or CIDR/Range (e.g. 10.0.0.0/24)", text: $lanSubnetInput)
                                .textFieldStyle(.plain)
                                .font(.system(size: 12, design: .monospaced))
                                .foregroundStyle(engine.theme.primaryText)
                                #if os(iOS)
                                .keyboardType(.numbersAndPunctuation)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                                #endif
                            if !lanSubnetInput.isEmpty {
                                Button {
                                    lanSubnetInput = ""
                                } label: {
                                    Image(systemName: "xmark.circle.fill")
                                        .font(.system(size: 13))
                                        .foregroundStyle(engine.theme.secondaryText)
                                }
                                .ostatButtonStyle()
                            }
                        }
                        .padding(.horizontal, 10)
                        .padding(.vertical, 7)
                        .background(RoundedRectangle(cornerRadius: 10).fill(Color.white.opacity(0.08)))

                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: 6) {
                                ForEach([
                                    ("Auto", ""),
                                    ("192.168.1.0/24", "192.168.1.0/24"),
                                    ("192.168.0.0/24", "192.168.0.0/24"),
                                    ("10.0.0.0/24", "10.0.0.0/24"),
                                    ("172.16.0.0/24", "172.16.0.0/24"),
                                ], id: \.0) { lbl, val in
                                    let active = lanSubnetInput.trimmingCharacters(in: .whitespaces) == val
                                    Button {
                                        lanSubnetInput = val
                                    } label: {
                                        Text(lbl)
                                            .font(.system(size: 10.5, weight: .semibold, design: .monospaced))
                                            .lineLimit(1)
                                            .fixedSize(horizontal: true, vertical: false)
                                            .padding(.horizontal, 9)
                                            .padding(.vertical, 5)
                                            .background(Capsule().fill(active ? engine.theme.accent.opacity(0.32) : Color.white.opacity(0.08)))
                                            .foregroundStyle(active ? engine.theme.accent : engine.theme.primaryText)
                                    }
                                    .ostatButtonStyle()
                                }
                            }
                        }
                    }

                    // Row 2: Dedicated full-width Scan / Stop action pill
                    Button {
                        engine.runLanDiscovery(mode: lanSubMode, subnet: lanSubnetInput)
                    } label: {
                        HStack(spacing: 7) {
                            if engine.isScanningLan {
                                ProgressView().controlSize(.mini).tint(.white)
                            } else {
                                Image(systemName: "dot.radiowaves.left.and.right")
                                    .font(.system(size: 12.5, weight: .bold))
                            }
                            let modeLabel = lanSubMode == 0 ? "Scan LAN Hosts" : (lanSubMode == 1 ? "Scan Bonjour Services" : "Scan UPnP Devices")
                            Text(engine.isScanningLan ? "Stop Scan" : modeLabel)
                                .font(.system(size: 13, weight: .bold))
                                .lineLimit(1)
                                .fixedSize(horizontal: true, vertical: false)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 9)
                        .background(Capsule().fill(engine.isScanningLan ? Color(red: 0.90, green: 0.33, blue: 0.40) : Color(red: 0.22, green: 0.78, blue: 0.48)))
                        .foregroundStyle(.white)
                    }
                    .ostatButtonStyle()

                    // Row 3: Live Progress Bar & Current IP / Remaining Counter while scanning
                    if engine.isScanningLan {
                        let total = max(1, engine.lanProgressTotal)
                        let frac = min(1.0, max(0.03, Double(engine.lanProgressDone) / Double(total)))
                        VStack(alignment: .leading, spacing: 6) {
                            GeometryReader { geo in
                                ZStack(alignment: .leading) {
                                    Capsule().fill(Color.white.opacity(0.12))
                                    Capsule()
                                        .fill(LinearGradient(colors: [engine.theme.accent, Color(red: 0.22, green: 0.78, blue: 0.48)], startPoint: .leading, endPoint: .trailing))
                                        .frame(width: max(8, geo.size.width * frac))
                                        .animation(.easeOut(duration: 0.14), value: frac)
                                }
                            }
                            .frame(height: 6)

                            HStack {
                                Text(lanSubMode == 0 && !engine.lanProgressIp.isEmpty ? "Current IP: \(engine.lanProgressIp)" : engine.lanProgressStage)
                                    .font(.system(size: 10.5, weight: .semibold, design: .monospaced))
                                    .foregroundStyle(engine.theme.primaryText)
                                    .lineLimit(1)
                                Spacer(minLength: 6)
                                let pct = Int(frac * 100.0)
                                Text(lanSubMode == 0 ? "\(max(0, total - engine.lanProgressDone)) left · \(engine.lanProgressFound) up" : "\(pct)%")
                                    .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                                    .foregroundStyle(engine.theme.accent)
                                    .lineLimit(1)
                            }
                        }
                        .padding(10)
                        .background(RoundedRectangle(cornerRadius: 10).fill(Color.white.opacity(0.07)))
                    }
                }
            }

            if lanSubMode == 0 {
                let res = engine.lanScan
                GlassCard(
                    theme: engine.theme,
                    title: res.map { "\($0.subnet_cidr) (\($0.hosts.count) hosts)" } ?? "LAN Devices",
                    trailing: res.map { "\($0.scan_ms) ms" } ?? "Tap Scan"
                ) {
                    if let hosts = res?.hosts, !hosts.isEmpty {
                        VStack(spacing: 8) {
                            ForEach(hosts) { h in
                                let expanded = expandedLanHostIp == h.ip
                                VStack(alignment: .leading, spacing: 5) {
                                    HStack(alignment: .top, spacing: 8) {
                                        VStack(alignment: .leading, spacing: 2) {
                                            Text(h.hostname ?? h.ip)
                                                .font(.system(size: 13, weight: .bold))
                                                .lineLimit(1)
                                            Text(h.ip + (h.vendor.map { " · \($0)" } ?? ""))
                                                .font(.system(size: 11, design: .monospaced))
                                                .foregroundStyle(engine.theme.secondaryText)
                                                .lineLimit(1)
                                        }
                                        Spacer()
                                        VStack(alignment: .trailing, spacing: 4) {
                                            if let mac = h.mac {
                                                Text(mac)
                                                    .font(.system(size: 10.5, design: .monospaced))
                                                    .foregroundStyle(engine.theme.secondaryText)
                                            }
                                            HStack(spacing: 4) {
                                                if h.is_gateway { lanBadge("G", color: .red) }
                                                if h.is_self { lanBadge("S", color: .orange) }
                                                if h.has_web == true { lanBadge("W", color: .cyan) }
                                                if h.has_bonjour == true { lanBadge("B", color: Color(red: 0.72, green: 0.48, blue: 0.24)) }
                                                if h.latency_ms != nil { lanBadge("P", color: Color(red: 0.22, green: 0.78, blue: 0.48)) }
                                            }
                                        }
                                    }
                                    if expanded {
                                        VStack(alignment: .leading, spacing: 6) {
                                            if let ms = h.latency_ms {
                                                infoRow("Latency", String(format: "%.1f ms", ms))
                                            }
                                            if !h.open_ports.isEmpty {
                                                infoRow("Open Ports", h.open_ports.map(String.init).joined(separator: ", "))
                                            }
                                            HStack(spacing: 8) {
                                                Button {
                                                    netToolHost = h.ip
                                                    netToolKind = 0
                                                    networkSubTab = 3
                                                    engine.runNetDiagnosticTool(kind: 0, host: h.ip)
                                                } label: {
                                                    Text("Ping")
                                                        .font(.caption2.bold())
                                                        .padding(.horizontal, 10).padding(.vertical, 5)
                                                        .background(Capsule().fill(engine.theme.accent.opacity(0.22)))
                                                        .foregroundStyle(engine.theme.accent)
                                                }.ostatButtonStyle()

                                                Button {
                                                    netToolHost = h.ip
                                                    netToolKind = 2
                                                    portScanMode = "common"
                                                    networkSubTab = 3
                                                    engine.runNetDiagnosticTool(kind: 2, host: h.ip, portMode: "common")
                                                } label: {
                                                    Text("Common (44)")
                                                        .font(.caption2.bold())
                                                        .padding(.horizontal, 9).padding(.vertical, 5)
                                                        .background(Capsule().fill(Color(red: 0.22, green: 0.78, blue: 0.48).opacity(0.24)))
                                                        .foregroundStyle(Color(red: 0.28, green: 0.86, blue: 0.56))
                                                }.ostatButtonStyle()

                                                Button {
                                                    netToolHost = h.ip
                                                    netToolKind = 2
                                                    portScanMode = "all"
                                                    networkSubTab = 3
                                                    engine.runNetDiagnosticTool(kind: 2, host: h.ip, portMode: "all")
                                                } label: {
                                                    Text("All 65,535")
                                                        .font(.caption2.bold())
                                                        .padding(.horizontal, 9).padding(.vertical, 5)
                                                        .background(Capsule().fill(Color.orange.opacity(0.24)))
                                                        .foregroundStyle(.orange)
                                                }.ostatButtonStyle()

                                                if let mac = h.mac {
                                                    Button {
                                                        macInput = mac
                                                        engine.runMacLookup(mac)
                                                        showMacBrowserSheet = true
                                                    } label: {
                                                        Text("MAC Lookup")
                                                            .font(.caption2.bold())
                                                            .padding(.horizontal, 10).padding(.vertical, 5)
                                                            .background(Capsule().fill(Color.white.opacity(0.12)))
                                                            .foregroundStyle(engine.theme.primaryText)
                                                    }.ostatButtonStyle()
                                                }
                                            }
                                        }
                                        .padding(8)
                                        .background(RoundedRectangle(cornerRadius: 10).fill(Color.white.opacity(0.06)))
                                    }
                                }
                                .padding(.vertical, 4)
                                .contentShape(Rectangle())
                                .onTapGesture {
                                    withAnimation(.easeInOut(duration: 0.16)) {
                                        expandedLanHostIp = expanded ? nil : h.ip
                                    }
                                }
                                Divider().opacity(0.14)
                            }
                        }
                    } else {
                        Text("Tap Scan to sweep your local /24 subnet for routers, Macs, phones, TVs, and IoT devices.")
                            .font(.caption)
                            .foregroundStyle(engine.theme.secondaryText)
                    }
                }
            } else if lanSubMode == 1 {
                let res = engine.bonjourScan
                GlassCard(
                    theme: engine.theme,
                    title: "Bonjour Services",
                    trailing: res.map { "\($0.services.count) · \($0.scan_ms) ms" } ?? "Idle"
                ) {
                    if let svcs = res?.services, !svcs.isEmpty {
                        VStack(alignment: .leading, spacing: 8) {
                            ForEach(svcs) { s in
                                let expanded = expandedBonjourType == s.service_type
                                let isUdp = s.service_type.contains("._udp")
                                VStack(alignment: .leading, spacing: 5) {
                                    HStack(alignment: .center, spacing: 6) {
                                        VStack(alignment: .leading, spacing: 2) {
                                            Text(s.service_type)
                                                .font(.system(size: 13, weight: .bold, design: .monospaced))
                                                .lineLimit(1)
                                            Text(s.description)
                                                .font(.caption)
                                                .foregroundStyle(engine.theme.secondaryText)
                                                .lineLimit(expanded ? 3 : 1)
                                        }
                                        Spacer()
                                        lanBadge(isUdp ? "UDP" : "TCP", color: isUdp ? .orange : .cyan)
                                        let cnt = max(s.instances.count, s.host_ips.count)
                                        if cnt > 0 { lanBadge("\(cnt)", color: Color(red: 0.22, green: 0.78, blue: 0.48)) }
                                        Image(systemName: expanded ? "chevron.down" : "chevron.right")
                                            .font(.system(size: 10, weight: .bold))
                                            .foregroundStyle(engine.theme.secondaryText)
                                    }
                                    if expanded {
                                        VStack(alignment: .leading, spacing: 6) {
                                            if !s.instances.isEmpty {
                                                Text("Instances (\(s.instances.count))")
                                                    .font(.caption2.bold())
                                                    .foregroundStyle(engine.theme.accent)
                                                ForEach(s.instances.prefix(10), id: \.self) { inst in
                                                    Text("• \(inst)")
                                                        .font(.caption2.monospaced())
                                                        .foregroundStyle(engine.theme.primaryText)
                                                }
                                            }
                                            let resolvedHosts: [BonjourHostDetail] = (s.hosts?.isEmpty == false)
                                                ? (s.hosts ?? [])
                                                : s.host_ips.map { BonjourHostDetail(ip: $0, hostname: nil, mac: nil, vendor: nil, port: nil) }
                                            if !resolvedHosts.isEmpty {
                                                Text("Hosts (\(resolvedHosts.count))")
                                                    .font(.caption2.bold())
                                                    .foregroundStyle(engine.theme.accent)
                                                ForEach(resolvedHosts.prefix(10)) { hd in
                                                    VStack(alignment: .leading, spacing: 4) {
                                                        HStack(alignment: .center, spacing: 6) {
                                                            VStack(alignment: .leading, spacing: 1) {
                                                                Text(hd.hostname ?? hd.ip)
                                                                    .font(.caption.bold())
                                                                    .lineLimit(1)
                                                                Text([hd.ip, hd.vendor].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · "))
                                                                    .font(.system(size: 10, design: .monospaced))
                                                                    .foregroundStyle(engine.theme.secondaryText)
                                                                    .lineLimit(1)
                                                            }
                                                            Spacer()
                                                            if let p = hd.port {
                                                                lanBadge(":\(p)", color: .cyan)
                                                            }
                                                            if let mac = hd.mac {
                                                                Text(mac)
                                                                    .font(.system(size: 9.5, design: .monospaced))
                                                                    .foregroundStyle(engine.theme.secondaryText)
                                                            }
                                                        }
                                                        HStack(spacing: 6) {
                                                            Button {
                                                                netToolHost = hd.ip; netToolKind = 2; portScanMode = "common"; networkSubTab = 3
                                                                engine.runNetDiagnosticTool(kind: 2, host: hd.ip, portMode: "common")
                                                            } label: {
                                                                Text("Common (44)")
                                                                    .font(.caption2.bold())
                                                                    .padding(.horizontal, 8).padding(.vertical, 4)
                                                                    .background(Capsule().fill(Color(red: 0.22, green: 0.78, blue: 0.48).opacity(0.24)))
                                                                    .foregroundStyle(Color(red: 0.28, green: 0.86, blue: 0.56))
                                                            }.ostatButtonStyle()
                                                            Button {
                                                                netToolHost = hd.ip; netToolKind = 2; portScanMode = "all"; networkSubTab = 3
                                                                engine.runNetDiagnosticTool(kind: 2, host: hd.ip, portMode: "all")
                                                            } label: {
                                                                Text("All 65,535")
                                                                    .font(.caption2.bold())
                                                                    .padding(.horizontal, 8).padding(.vertical, 4)
                                                                    .background(Capsule().fill(Color.orange.opacity(0.24)))
                                                                    .foregroundStyle(.orange)
                                                            }.ostatButtonStyle()
                                                            Button {
                                                                netToolHost = hd.ip; netToolKind = 0; networkSubTab = 3
                                                                engine.runNetDiagnosticTool(kind: 0, host: hd.ip)
                                                            } label: {
                                                                Text("Ping")
                                                                    .font(.caption2.bold())
                                                                    .padding(.horizontal, 8).padding(.vertical, 4)
                                                                    .background(Capsule().fill(engine.theme.accent.opacity(0.22)))
                                                                    .foregroundStyle(engine.theme.accent)
                                                            }.ostatButtonStyle()
                                                        }
                                                    }
                                                    .padding(6)
                                                    .background(RoundedRectangle(cornerRadius: 8).fill(Color.white.opacity(0.04)))
                                                }
                                            }
                                        }
                                        .padding(8)
                                        .background(RoundedRectangle(cornerRadius: 10).fill(Color.white.opacity(0.06)))
                                    }
                                }
                                .padding(8)
                                .background(RoundedRectangle(cornerRadius: 10).fill(expanded ? engine.theme.accent.opacity(0.12) : Color.white.opacity(0.04)))
                                .contentShape(Rectangle())
                                .onTapGesture {
                                    withAnimation(.easeInOut(duration: 0.16)) {
                                        expandedBonjourType = expanded ? nil : s.service_type
                                    }
                                }
                            }
                        }
                    } else {
                        Text("Tap Scan to query local mDNS / DNS-SD services (_airplay._tcp, _adisk._tcp, _companion-link._tcp, _googlecast._tcp, etc.).")
                            .font(.caption)
                            .foregroundStyle(engine.theme.secondaryText)
                    }
                }
            } else {
                let res = engine.upnpScan
                GlassCard(
                    theme: engine.theme,
                    title: "UPnP Devices",
                    trailing: res.map { "\($0.devices.count) · \($0.scan_ms) ms" } ?? "Idle"
                ) {
                    if let devs = res?.devices, !devs.isEmpty {
                        VStack(alignment: .leading, spacing: 8) {
                            ForEach(devs) { d in
                                let expanded = expandedUpnpId == d.id
                                VStack(alignment: .leading, spacing: 6) {
                                    HStack(alignment: .center, spacing: 6) {
                                        VStack(alignment: .leading, spacing: 2) {
                                            Text(d.friendly_name)
                                                .font(.system(size: 13.5, weight: .bold))
                                                .lineLimit(1)
                                            Text([d.ip, d.manufacturer, d.model_name].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · "))
                                                .font(.system(size: 10.5, design: .monospaced))
                                                .foregroundStyle(engine.theme.secondaryText)
                                                .lineLimit(1)
                                        }
                                        Spacer()
                                        lanBadge("UPnP", color: .purple)
                                        if !d.services.isEmpty { lanBadge("\(d.services.count)s", color: .cyan) }
                                        Image(systemName: expanded ? "chevron.down" : "chevron.right")
                                            .font(.system(size: 10, weight: .bold))
                                            .foregroundStyle(engine.theme.secondaryText)
                                    }
                                    if expanded {
                                        VStack(alignment: .leading, spacing: 4) {
                                            if let dt = d.device_type { upnpLine("deviceType", dt) }
                                            if let mf = d.manufacturer { upnpLine("manufacturer", mf) }
                                            if let mn = d.model_name { upnpLine("modelName", mn) }
                                            if let md = d.model_description { upnpLine("modelDescription", md) }
                                            if let sn = d.serial_number { upnpLine("serialNumber", sn) }
                                            if let udn = d.udn { upnpLine("UDN", udn) }
                                            if !d.services.isEmpty {
                                                Text("Services (\(d.services.count)): \(d.services.map { $0.split(separator: ":").dropLast().last.map(String.init) ?? $0 }.joined(separator: ", "))")
                                                    .font(.caption2.monospaced())
                                                    .foregroundStyle(engine.theme.accent)
                                            }
                                            HStack(spacing: 8) {
                                                Button {
                                                    netToolHost = d.ip; netToolKind = 2; portScanMode = "common"; networkSubTab = 3
                                                    engine.runNetDiagnosticTool(kind: 2, host: d.ip, portMode: "common")
                                                } label: {
                                                    Text("Common (44)")
                                                        .font(.caption2.bold())
                                                        .padding(.horizontal, 9).padding(.vertical, 5)
                                                        .background(Capsule().fill(Color(red: 0.22, green: 0.78, blue: 0.48).opacity(0.24)))
                                                        .foregroundStyle(Color(red: 0.28, green: 0.86, blue: 0.56))
                                                }.ostatButtonStyle()
                                                Button {
                                                    netToolHost = d.ip; netToolKind = 2; portScanMode = "all"; networkSubTab = 3
                                                    engine.runNetDiagnosticTool(kind: 2, host: d.ip, portMode: "all")
                                                } label: {
                                                    Text("All 65,535")
                                                        .font(.caption2.bold())
                                                        .padding(.horizontal, 9).padding(.vertical, 5)
                                                        .background(Capsule().fill(Color.orange.opacity(0.24)))
                                                        .foregroundStyle(.orange)
                                                }.ostatButtonStyle()
                                                Button {
                                                    netToolHost = d.ip; netToolKind = 0; networkSubTab = 3
                                                    engine.runNetDiagnosticTool(kind: 0, host: d.ip)
                                                } label: {
                                                    Text("Ping")
                                                        .font(.caption2.bold())
                                                        .padding(.horizontal, 10).padding(.vertical, 5)
                                                        .background(Capsule().fill(engine.theme.accent.opacity(0.22)))
                                                        .foregroundStyle(engine.theme.accent)
                                                }.ostatButtonStyle()
                                                Button {
                                                    netToolHost = d.ip; netToolKind = 1; networkSubTab = 3
                                                    engine.runNetDiagnosticTool(kind: 1, host: d.ip)
                                                } label: {
                                                    Text("Route")
                                                        .font(.caption2.bold())
                                                        .padding(.horizontal, 10).padding(.vertical, 5)
                                                        .background(Capsule().fill(engine.theme.accent.opacity(0.22)))
                                                        .foregroundStyle(engine.theme.accent)
                                                }.ostatButtonStyle()
                                            }
                                            .padding(.top, 3)
                                        }
                                        .padding(8)
                                        .background(RoundedRectangle(cornerRadius: 10).fill(Color.white.opacity(0.06)))
                                    }
                                }
                                .padding(10)
                                .background(RoundedRectangle(cornerRadius: 12).fill(expanded ? engine.theme.accent.opacity(0.12) : Color.white.opacity(0.05)))
                                .contentShape(Rectangle())
                                .onTapGesture {
                                    withAnimation(.easeInOut(duration: 0.16)) {
                                        expandedUpnpId = expanded ? nil : d.id
                                    }
                                }
                            }
                        }
                    } else {
                        Text("Tap Scan to discover UPnP/SSDP smart TVs, streamers, routers, and media renderers with XML metadata.")
                            .font(.caption)
                            .foregroundStyle(engine.theme.secondaryText)
                    }
                }
            }
        }
        #endif
    }

    private func lanBadge(_ letter: String, color: Color) -> some View {
        Text(letter)
            .font(.system(size: 9.5, weight: .black, design: .monospaced))
            .foregroundStyle(.white)
            .lineLimit(1)
            .fixedSize(horizontal: true, vertical: false)
            .padding(.horizontal, letter.count > 1 ? 5 : 0)
            .frame(minWidth: 17, minHeight: 17)
            .background(RoundedRectangle(cornerRadius: 4).fill(color))
    }

    private func upnpLine(_ k: String, _ v: String) -> some View {
        Text("\(k) = \(v)")
            .font(.system(size: 10.5, design: .monospaced))
            .foregroundStyle(engine.theme.secondaryText)
            .lineLimit(2)
    }

    // MARK: Network Analyzer — Query Tools (Ping, Route, Ports, Whois, DNS)

    @ViewBuilder
    private var networkToolsQueryView: some View {
        let toolKinds: [(Int, String)] = [(0, "Ping"), (1, "Route"), (2, "Ports"), (3, "Whois"), (4, "DNS")]
        VStack(spacing: 14) {
            GlassCard(theme: engine.theme, title: "Network Query Tools", trailing: engine.isRunningNetTool ? "Running…" : "On-Demand") {
                VStack(spacing: 10) {
                    HStack(spacing: 10) {
                        Image(systemName: "magnifyingglass")
                            #if os(tvOS)
                            .font(.system(size: 22, weight: .semibold))
                            #endif
                            .foregroundStyle(engine.theme.secondaryText)
                        #if os(tvOS)
                        TextField(
                            "",
                            text: $netToolHost,
                            prompt: Text("Domain Name or IP Address")
                                .foregroundStyle(tvNetToolHostFocused ? Color.black.opacity(0.55) : engine.theme.secondaryText)
                        )
                        .focused($tvNetToolHostFocused)
                        .font(.system(size: 21, weight: .semibold, design: .monospaced))
                        .foregroundStyle(tvNetToolHostFocused ? Color.black : engine.theme.primaryText)
                        .tint(engine.theme.accent)
                        .submitLabel(.go)
                        .onSubmit {
                            let pSpec = "\(pingCount)|\(pingProtocol)|\(pingIntervalMs)|\(pingPayload)|\(pingDf ? 1 : 0)|\(pingPort)"
                            engine.runNetDiagnosticTool(kind: netToolKind, host: netToolHost, dnsType: dnsRecordType, dnsServer: dnsServerInput, portMode: portScanMode, pingSpec: pSpec)
                        }
                        #else
                        TextField("Domain Name or IP Address", text: $netToolHost)
                            #if os(iOS)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            #endif
                            .font(.system(size: 14, design: .monospaced))
                            .submitLabel(.go)
                            .onSubmit {
                                let pSpec = "\(pingCount)|\(pingProtocol)|\(pingIntervalMs)|\(pingPayload)|\(pingDf ? 1 : 0)|\(pingPort)"
                                engine.runNetDiagnosticTool(kind: netToolKind, host: netToolHost, dnsType: dnsRecordType, dnsServer: dnsServerInput, portMode: portScanMode, pingSpec: pSpec)
                            }
                        #endif
                        Button {
                            let pSpec = "\(pingCount)|\(pingProtocol)|\(pingIntervalMs)|\(pingPayload)|\(pingDf ? 1 : 0)|\(pingPort)"
                            engine.runNetDiagnosticTool(kind: netToolKind, host: netToolHost, dnsType: dnsRecordType, dnsServer: dnsServerInput, portMode: portScanMode, pingSpec: pSpec)
                        } label: {
                            Text(engine.isRunningNetTool ? "…" : "Start")
                                #if os(tvOS)
                                .font(.system(size: 20, weight: .bold))
                                .padding(.horizontal, 24)
                                .padding(.vertical, 12)
                                #else
                                .font(.system(size: 12.5, weight: .bold))
                                .padding(.horizontal, 14)
                                .padding(.vertical, 7)
                                #endif
                                .lineLimit(1)
                                .fixedSize(horizontal: true, vertical: false)
                                .background(Capsule().fill(engine.theme.accent))
                                .foregroundStyle(.white)
                        }
                        .ostatButtonStyle()
                    }
                    .padding(.horizontal, 12)
                    .padding(.vertical, 9)
                    .background(RoundedRectangle(cornerRadius: 14).fill(Color.white.opacity(0.08)))

                    HStack(spacing: 8) {
                        ForEach(toolKinds, id: \.0) { idx, lbl in
                            let active = netToolKind == idx
                            Button {
                                netToolKind = idx
                            } label: {
                                Text(lbl)
                                    #if os(tvOS)
                                    .font(.system(size: 19, weight: .bold))
                                    .padding(.vertical, 13)
                                    #else
                                    .font(.system(size: 11.5, weight: .semibold))
                                    .padding(.vertical, 7)
                                    #endif
                                    .lineLimit(1)
                                    .minimumScaleFactor(0.82)
                                    .frame(maxWidth: .infinity)
                                    .background(Capsule().fill(active ? engine.theme.accent : Color.white.opacity(0.08)))
                                    .foregroundStyle(active ? Color.white : engine.theme.primaryText)
                            }
                            .ostatButtonStyle()
                        }
                    }

                    // Pro Ping Controls when Ping tool selected
                    if netToolKind == 0 {
                        VStack(spacing: 10) {
                            HStack(spacing: 8) {
                                ForEach(["ICMP", "TCP", "UDP"], id: \.self) { pr in
                                    let act = pingProtocol == pr
                                    Button {
                                        if !engine.isRunningPing { pingProtocol = pr }
                                    } label: {
                                        Text(pr)
                                            #if os(tvOS)
                                            .font(.system(size: 19, weight: .bold))
                                            .padding(.vertical, 12)
                                            #else
                                            .font(.system(size: 11.5, weight: .bold))
                                            .padding(.vertical, 6)
                                            #endif
                                            .frame(maxWidth: .infinity)
                                            .background(Capsule().fill(act ? engine.theme.accent : Color.white.opacity(0.08)))
                                            .foregroundStyle(act ? .white : engine.theme.primaryText)
                                    }.ostatButtonStyle()
                                }
                            }
                            ScrollView(.horizontal, showsIndicators: false) {
                                HStack(spacing: 8) {
                                    ForEach([(4, "4x"), (10, "10x"), (20, "20x"), (0, "∞ Live")], id: \.0) { c, l in
                                        let act = pingCount == c
                                        Button { if !engine.isRunningPing { pingCount = c } } label: {
                                            Text(l)
                                                #if os(tvOS)
                                                .font(.system(size: 17, weight: .bold))
                                                .padding(.horizontal, 16).padding(.vertical, 9)
                                                #else
                                                .font(.system(size: 10.5, weight: .bold))
                                                .padding(.horizontal, 9).padding(.vertical, 4)
                                                #endif
                                                .background(Capsule().fill(act ? Color(red: 0.14, green: 0.68, blue: 0.42) : Color.white.opacity(0.08)))
                                                .foregroundStyle(act ? .white : engine.theme.primaryText)
                                        }.ostatButtonStyle()
                                    }
                                    ForEach([(200, "0.2s"), (500, "0.5s"), (1000, "1s")], id: \.0) { ms, l in
                                        let act = pingIntervalMs == ms
                                        Button { if !engine.isRunningPing { pingIntervalMs = ms } } label: {
                                            Text(l)
                                                #if os(tvOS)
                                                .font(.system(size: 17, weight: .bold, design: .monospaced))
                                                .padding(.horizontal, 15).padding(.vertical, 9)
                                                #else
                                                .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                                                .padding(.horizontal, 8).padding(.vertical, 4)
                                                #endif
                                                .background(Capsule().fill(act ? engine.theme.accent.opacity(0.32) : Color.white.opacity(0.08)))
                                                .foregroundStyle(act ? Color.white : engine.theme.primaryText)
                                        }.ostatButtonStyle()
                                    }
                                }
                                .padding(.vertical, 4)
                            }
                            ScrollView(.horizontal, showsIndicators: false) {
                                HStack(spacing: 5) {
                                    if pingProtocol == "ICMP" {
                                        ForEach([(56, "56B"), (512, "512B"), (1472, "1472B MTU")], id: \.0) { sz, l in
                                            let act = pingPayload == sz
                                            Button { if !engine.isRunningPing { pingPayload = sz } } label: {
                                                Text(l)
                                                    .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                                                    .padding(.horizontal, 8).padding(.vertical, 4)
                                                    .background(Capsule().fill(act ? engine.theme.accent.opacity(0.26) : Color.white.opacity(0.06)))
                                                    .foregroundStyle(act ? engine.theme.accent : engine.theme.secondaryText)
                                            }.ostatButtonStyle()
                                        }
                                        Button { if !engine.isRunningPing { pingDf.toggle() } } label: {
                                            Text(pingDf ? "DF: ON" : "DF: OFF")
                                                .font(.system(size: 10.5, weight: .bold))
                                                .padding(.horizontal, 9).padding(.vertical, 4)
                                                .background(Capsule().fill(pingDf ? Color.orange.opacity(0.28) : Color.white.opacity(0.06)))
                                                .foregroundStyle(pingDf ? .orange : engine.theme.secondaryText)
                                        }.ostatButtonStyle()
                                    } else {
                                        ForEach([443, 80, 53, 22, 8080], id: \.self) { pt in
                                            let act = pingPort == pt
                                            Button { if !engine.isRunningPing { pingPort = pt } } label: {
                                                Text(":\(pt)")
                                                    .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                                                    .padding(.horizontal, 9).padding(.vertical, 4)
                                                    .background(Capsule().fill(act ? engine.theme.accent.opacity(0.26) : Color.white.opacity(0.06)))
                                                    .foregroundStyle(act ? engine.theme.accent : engine.theme.secondaryText)
                                            }.ostatButtonStyle()
                                        }
                                    }
                                    if engine.isRunningPing {
                                        Button { engine.cancelPing() } label: {
                                            Text("Stop")
                                                .font(.system(size: 10.5, weight: .bold))
                                                .padding(.horizontal, 10).padding(.vertical, 4)
                                                .background(Capsule().fill(Color.red.opacity(0.85)))
                                                .foregroundStyle(.white)
                                        }.ostatButtonStyle()
                                    }
                                }
                            }
                        }
                    }

                    // Port Scan Range Selector & Live Progress Bar when Ports tool selected
                    if netToolKind == 2 {
                        HStack(spacing: 8) {
                            ForEach([("common", "Common (44)"), ("all", "All 65,535 Ports")], id: \.0) { mode, lbl in
                                let act = portScanMode == mode
                                Button {
                                    if !engine.isScanningPorts { portScanMode = mode }
                                } label: {
                                    Text(lbl)
                                        .font(.system(size: 11.5, weight: .bold))
                                        .lineLimit(1)
                                        .frame(maxWidth: .infinity)
                                        .padding(.vertical, 7)
                                        .background(Capsule().fill(act ? engine.theme.accent : Color.white.opacity(0.08)))
                                        .foregroundStyle(act ? .white : engine.theme.primaryText)
                                }.ostatButtonStyle()
                            }
                        }
                        if engine.isScanningPorts {
                            let tot = max(1, engine.portScanTotal)
                            let frac = min(1.0, max(0.02, Double(engine.portScanDone) / Double(tot)))
                            VStack(alignment: .leading, spacing: 6) {
                                GeometryReader { geo in
                                    ZStack(alignment: .leading) {
                                        Capsule().fill(Color.white.opacity(0.12))
                                        Capsule()
                                            .fill(LinearGradient(colors: [.orange, Color(red: 0.22, green: 0.78, blue: 0.48)], startPoint: .leading, endPoint: .trailing))
                                            .frame(width: max(8, geo.size.width * frac))
                                            .animation(.easeOut(duration: 0.14), value: frac)
                                    }
                                }.frame(height: 6)
                                HStack {
                                    Text("Port \(engine.portScanCurrent > 0 ? engine.portScanCurrent : engine.portScanDone) / \(tot)")
                                        .font(.system(size: 10.5, weight: .semibold, design: .monospaced))
                                        .foregroundStyle(engine.theme.primaryText)
                                    Spacer()
                                    Text("\(Int(frac * 100))% · \(engine.portScanLiveOpen.count) open")
                                        .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                                        .foregroundStyle(Color(red: 0.28, green: 0.86, blue: 0.56))
                                    Button {
                                        engine.cancelPortScan()
                                    } label: {
                                        Text("Stop")
                                            .font(.caption2.bold())
                                            .padding(.horizontal, 8).padding(.vertical, 3)
                                            .background(Capsule().fill(Color.red.opacity(0.85)))
                                            .foregroundStyle(.white)
                                    }.ostatButtonStyle()
                                }
                                if !engine.portScanLiveOpen.isEmpty {
                                    ScrollView(.horizontal, showsIndicators: false) {
                                        HStack(spacing: 5) {
                                            ForEach(engine.portScanLiveOpen.suffix(12)) { sp in
                                                Text(":\(sp.port) \(sp.service)")
                                                    .font(.system(size: 10, weight: .bold, design: .monospaced))
                                                    .padding(.horizontal, 7).padding(.vertical, 3)
                                                    .background(RoundedRectangle(cornerRadius: 6).fill(Color(red: 0.22, green: 0.78, blue: 0.48).opacity(0.20)))
                                                    .foregroundStyle(Color(red: 0.28, green: 0.86, blue: 0.56))
                                            }
                                        }
                                    }
                                }
                            }
                            .padding(10)
                            .background(RoundedRectangle(cornerRadius: 10).fill(Color.white.opacity(0.07)))
                        }
                    }

                    // DNS Record Type Selector when DNS tool selected
                    if netToolKind == 4 {
                        let rtypes = ["ALL", "A", "AAAA", "CAA", "CNAME", "MX", "NS", "PTR", "SOA", "SRV", "TXT"]
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: 5) {
                                ForEach(rtypes, id: \.self) { rt in
                                    let active = dnsRecordType == rt
                                    Button {
                                        dnsRecordType = rt
                                    } label: {
                                        Text(rt)
                                            .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                                            .padding(.horizontal, 9)
                                            .padding(.vertical, 5)
                                            .background(Capsule().fill(active ? engine.theme.accent : Color.white.opacity(0.08)))
                                            .foregroundStyle(active ? .white : engine.theme.primaryText)
                                    }
                                    .ostatButtonStyle()
                                }
                            }
                        }
                        HStack(spacing: 8) {
                            Text("DNS Server")
                                .font(.caption)
                                .foregroundStyle(engine.theme.secondaryText)
                            #if os(tvOS)
                            OStatTextField(placeholder: "System / 1.1.1.1", text: $dnsServerInput, theme: engine.theme, fontSize: 18)
                            #else
                            TextField("System / 1.1.1.1", text: $dnsServerInput)
                                #if os(iOS)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                                #endif
                                .font(.caption.monospaced())
                                .padding(.horizontal, 8).padding(.vertical, 5)
                                .background(RoundedRectangle(cornerRadius: 8).fill(Color.white.opacity(0.07)))
                            #endif
                        }
                    }

                    // Quick History & Starred Chips
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 6) {
                            ForEach(engine.netToolHistory, id: \.self) { item in
                                HStack(spacing: 4) {
                                    Button {
                                        if engine.starredNetTargets.contains(item) {
                                            engine.starredNetTargets.remove(item)
                                        } else {
                                            engine.starredNetTargets.insert(item)
                                        }
                                    } label: {
                                        Image(systemName: engine.starredNetTargets.contains(item) ? "star.fill" : "star")
                                            .font(.system(size: 9.5))
                                            .foregroundStyle(engine.starredNetTargets.contains(item) ? .yellow : engine.theme.secondaryText)
                                    }.ostatButtonStyle()
                                    Button {
                                        netToolHost = item
                                        engine.runNetDiagnosticTool(kind: netToolKind, host: item, dnsType: dnsRecordType, dnsServer: dnsServerInput)
                                    } label: {
                                        Text(item)
                                            .font(.system(size: 11, design: .monospaced))
                                            .foregroundStyle(engine.theme.primaryText)
                                    }.ostatButtonStyle()
                                }
                                .padding(.horizontal, 9).padding(.vertical, 5)
                                .background(Capsule().fill(Color.white.opacity(0.08)))
                            }
                        }
                    }
                }
            }

            // Results card per tool
            if netToolKind == 0, let p = engine.pingTool {
                let grade = p.quality_grade ?? "Ready"
                let gradeCol: Color = grade == "Excellent" ? Color(red: 0.28, green: 0.86, blue: 0.56) : (grade == "Good" ? .cyan : (grade == "Fair" ? .orange : .red))
                GlassCard(theme: engine.theme, title: "Ping · \(p.host)", trailing: engine.isRunningPing ? "LIVE · \(p.method)" : "\(grade) · \(p.method)") {
                    HStack(spacing: 6) {
                        Text([p.resolved_ip, p.hostname].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · "))
                            .font(.caption.monospaced().bold())
                            .foregroundStyle(engine.theme.primaryText)
                            .lineLimit(1)
                        Spacer()
                        if let ttl = p.last_ttl { lanBadge("TTL \(ttl)", color: engine.theme.accent) }
                        lanBadge(engine.isRunningPing ? "LIVE" : grade, color: engine.isRunningPing ? Color(red: 0.22, green: 0.78, blue: 0.48) : gradeCol)
                    }
                    let pkts = p.packets ?? []
                    if !pkts.isEmpty {
                        let visible = Array(pkts.suffix(32))
                        let peak = max(10.0, (visible.compactMap(\.latency_ms).max() ?? 10.0) * 1.15)
                        Canvas { ctx, sz in
                            let n = max(8, visible.count)
                            let slot = sz.width / CGFloat(n)
                            let bw = max(3, slot * 0.56)
                            let off = n - visible.count
                            if let avg = p.avg_ms {
                                let avgY = sz.height - CGFloat(min(1.0, avg / peak)) * sz.height
                                var gl = Path()
                                gl.move(to: CGPoint(x: 0, y: avgY))
                                gl.addLine(to: CGPoint(x: sz.width, y: avgY))
                                ctx.stroke(gl, with: .color(Color.white.opacity(0.24)), lineWidth: 1)
                            }
                            var lp = Path()
                            var started = false
                            for (idx, pk) in visible.enumerated() {
                                let cx = CGFloat(off + idx) * slot + slot * 0.5
                                if let ms = pk.latency_ms {
                                    let bh = max(4, CGFloat(min(1.0, ms / peak)) * sz.height)
                                    let col: Color = ms < 30 ? Color(red: 0.28, green: 0.86, blue: 0.56) : (ms < 80 ? .cyan : (ms < 150 ? .orange : .red))
                                    ctx.fill(Path(roundedRect: CGRect(x: cx - bw * 0.5, y: sz.height - bh, width: bw, height: bh), cornerRadius: 3), with: .color(col.opacity(0.58)))
                                    let py = sz.height - bh
                                    if !started { lp.move(to: CGPoint(x: cx, y: py)); started = true } else { lp.addLine(to: CGPoint(x: cx, y: py)) }
                                    ctx.fill(Path(ellipseIn: CGRect(x: cx - 2, y: py - 2, width: 4, height: 4)), with: .color(.white))
                                } else {
                                    ctx.fill(Path(roundedRect: CGRect(x: cx - bw * 0.35, y: sz.height - 12, width: bw * 0.7, height: 12), cornerRadius: 2), with: .color(.red.opacity(0.85)))
                                    started = false
                                }
                            }
                            if visible.count > 1 {
                                ctx.stroke(lp, with: .color(engine.theme.accent), lineWidth: 1.8)
                            }
                        }
                        .frame(height: 86)
                        .padding(6)
                        .background(RoundedRectangle(cornerRadius: 10).fill(Color.black.opacity(0.28)))
                    }
                    infoRow("Packets", "\(p.received)/\(p.sent) received (\(String(format: "%.1f%%", p.loss_pct)) loss)")
                    if let avg = p.avg_ms {
                        infoRow("Avg / Median (p50)", String(format: "%.2f / %.2f ms", avg, p.median_ms ?? avg))
                        infoRow("Min / Max / p95", String(format: "%.1f / %.1f / %.1f ms", p.min_ms ?? avg, p.max_ms ?? avg, p.p95_ms ?? p.max_ms ?? avg))
                    }
                    if let j = p.jitter_ms {
                        infoRow("Jitter / StdDev (σ)", String(format: "±%.2f / %.2f ms", j, p.stddev_ms ?? 0))
                    }
                    if !pkts.isEmpty {
                        VStack(alignment: .leading, spacing: 3) {
                            Text("Packet Log (Latest)").font(.caption2.bold()).foregroundStyle(engine.theme.accent)
                            ForEach(Array(pkts.suffix(10).reversed())) { pk in
                                HStack {
                                    let meta = ["#\(pk.seq)", pk.bytes.flatMap { $0 > 0 ? "\($0)B" : nil }, pk.ttl.map { "ttl=\($0)" }].compactMap { $0 }.joined(separator: " · ")
                                    Text(meta).font(.system(size: 10, design: .monospaced)).foregroundStyle(engine.theme.secondaryText)
                                    Spacer()
                                    if let ms = pk.latency_ms {
                                        Text(String(format: "%.2f ms", ms)).font(.system(size: 10.5, weight: .bold, design: .monospaced)).foregroundStyle(Color(red: 0.28, green: 0.86, blue: 0.56))
                                    } else {
                                        Text(pk.status ?? "Timeout").font(.system(size: 10.5, weight: .bold, design: .monospaced)).foregroundStyle(.red)
                                    }
                                }
                            }
                        }
                    }
                }
            } else if netToolKind == 1, let tr = engine.tracerouteResult {
                let geoPins: [GeoMapPinDTO] = tr.hops.compactMap { hop in
                    guard let lat = hop.lat, let lon = hop.lon else { return nil }
                    let loc = [hop.city, hop.country_code].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: ", ")
                    return GeoMapPinDTO(
                        id: "\(hop.hop):\(hop.ip)",
                        label: "#\(hop.hop) · \(hop.hostname ?? hop.ip)",
                        subtitle: loc.isEmpty ? (hop.isp ?? hop.ip) : loc,
                        lat: lat,
                        lon: lon,
                        hopNum: Int(hop.hop)
                    )
                }
                GlassCard(theme: engine.theme, title: "Route · \(tr.host)", trailing: "\(tr.hops.count) hops · \(tr.elapsed_ms) ms") {
                    if !geoPins.isEmpty {
                        GeoWorldRouteMapView(
                            pins: geoPins,
                            selectedId: selectedRouteHopId,
                            theme: engine.theme,
                            onSelect: { selectedRouteHopId = $0.id }
                        )
                    }
                    ForEach(tr.hops) { hop in
                        let key = "\(hop.hop):\(hop.ip)"
                        let sel = selectedRouteHopId == key
                        let loc = [hop.city, hop.region, hop.country_code].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: ", ")
                        Button {
                            if hop.lat != nil && hop.lon != nil { selectedRouteHopId = key }
                        } label: {
                            VStack(alignment: .leading, spacing: 2) {
                                HStack {
                                    Text("#\(hop.hop)")
                                        .font(.caption.monospaced().bold())
                                        .foregroundStyle(sel ? Color.orange : engine.theme.accent)
                                        .frame(width: 28, alignment: .leading)
                                    Text(hop.ip)
                                        .font(.caption.monospaced().bold())
                                        .foregroundStyle(engine.theme.primaryText)
                                    Spacer()
                                    Text(hop.latency_ms.map { String(format: "%.1f ms", $0) } ?? "*")
                                        .font(.caption.monospaced())
                                        .foregroundStyle(engine.theme.secondaryText)
                                }
                                if let host = hop.hostname, !host.isEmpty, host != hop.ip {
                                    Text(host)
                                        .font(.system(size: 10, design: .monospaced))
                                        .foregroundStyle(engine.theme.secondaryText)
                                        .lineLimit(1)
                                }
                                if !loc.isEmpty {
                                    Text("📍 \(loc)" + (hop.isp.map { " · \($0)" } ?? ""))
                                        .font(.system(size: 10))
                                        .foregroundStyle(Color(red: 0.28, green: 0.86, blue: 0.56))
                                        .lineLimit(1)
                                } else if hop.is_private == true {
                                    Text("Local / Private Network")
                                        .font(.system(size: 10))
                                        .foregroundStyle(engine.theme.secondaryText)
                                }
                            }
                            .padding(.vertical, 4)
                            .padding(.horizontal, 6)
                            .background(RoundedRectangle(cornerRadius: 8).fill(sel ? Color.orange.opacity(0.14) : Color.white.opacity(0.03)))
                        }
                        .ostatButtonStyle()
                    }
                    if let note = tr.note {
                        Text(note).font(.caption2).foregroundStyle(engine.theme.secondaryText)
                    }
                }
            } else if netToolKind == 2, let ps = engine.portScan {
                GlassCard(theme: engine.theme, title: "Open Ports · \(ps.host)", trailing: "\(ps.open_ports.count)/\(ps.scanned_count) · \(ps.scan_ms) ms") {
                    if ps.open_ports.isEmpty {
                        Text("No open TCP ports detected among \(ps.scanned_count) common service ports.")
                            .font(.caption)
                            .foregroundStyle(engine.theme.secondaryText)
                    } else {
                        ForEach(ps.open_ports) { sp in
                            HStack {
                                Text(":\(sp.port)")
                                    .font(.caption.monospaced().bold())
                                    .foregroundStyle(Color(red: 0.25, green: 0.85, blue: 0.55))
                                    .frame(width: 58, alignment: .leading)
                                Text(sp.service)
                                    .font(.caption)
                                Spacer()
                                Text(String(format: "%.1f ms", sp.latency_ms))
                                    .font(.caption2.monospaced())
                                    .foregroundStyle(engine.theme.secondaryText)
                            }
                        }
                    }
                }
            } else if netToolKind == 3, let w = engine.whoisResult {
                GlassCard(theme: engine.theme, title: "WHOIS · \(w.query)", trailing: "\(w.server) · \(w.elapsed_ms) ms") {
                    if let err = w.error {
                        Text(err).font(.caption).foregroundStyle(.red)
                    } else {
                        VStack(alignment: .leading, spacing: 3) {
                            ForEach(Array(w.lines.prefix(24).enumerated()), id: \.offset) { _, line in
                                Text(line)
                                    .font(.system(size: 10.5, design: .monospaced))
                                    .foregroundStyle(engine.theme.primaryText)
                            }
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
            } else if netToolKind == 4, let d = engine.dnsLookup {
                GlassCard(theme: engine.theme, title: "DNS · \(d.host)", trailing: "\(d.server) · \(d.query_ms) ms") {
                    if let err = d.error {
                        Text(err).font(.caption).foregroundStyle(.red)
                    } else if d.records.isEmpty {
                        Text("No DNS records returned for \(dnsRecordType).")
                            .font(.caption)
                            .foregroundStyle(engine.theme.secondaryText)
                    } else {
                        ForEach(d.records) { r in
                            HStack(alignment: .top, spacing: 8) {
                                Text(r.rtype)
                                    .font(.system(size: 10, weight: .bold, design: .monospaced))
                                    .padding(.horizontal, 6).padding(.vertical, 2)
                                    .background(Capsule().fill(engine.theme.accent.opacity(0.20)))
                                    .foregroundStyle(engine.theme.accent)
                                Text(r.value)
                                    .font(.system(size: 11.5, design: .monospaced))
                                    .lineLimit(2)
                                Spacer()
                                Text("\(r.ttl)s")
                                    .font(.caption2.monospaced())
                                    .foregroundStyle(engine.theme.secondaryText)
                            }
                        }
                    }
                }
            }
        }
    }

    // MARK: Network Analyzer — Unified Speed Test Studio (Internet | LAN iPerf3)

    @ViewBuilder
    private var networkSpeedTestView: some View {
        let isLan = speedTestMode == 1
        let st = engine.speedTest
        let spProg = engine.speedTestProgress
        let ipRes = engine.iperf3Result
        let ipProg = engine.iperf3Progress
        let srvOn = engine.iperf3Server?.running == true
        let isRunning = isLan ? engine.isRunningIperf3 : engine.isRunningSpeedTest

        let dlCol = Color(red: 0.26, green: 0.86, blue: 0.56)
        let ulCol = Color(red: 0.96, green: 0.40, blue: 0.50)

        // Dynamically drive BOTH speedometer gauges and BOTH live area charts from the active test!
        let activeDlMbps: Double? = isLan
            ? (engine.isRunningIperf3 ? ipProg?.download_mbps : ipRes?.download_mbps)
            : (engine.isRunningSpeedTest ? (spProg.map { $0.current_down_mbps > 0 ? $0.current_down_mbps : nil } ?? nil) : st?.download_mbps)
        let activeUlMbps: Double? = isLan
            ? (engine.isRunningIperf3 ? ipProg?.upload_mbps : ipRes?.upload_mbps)
            : (engine.isRunningSpeedTest ? (spProg.map { $0.current_up_mbps > 0 ? $0.current_up_mbps : nil } ?? nil) : st?.upload_mbps)
        let activeDlBps: Double = isLan
            ? ((activeDlMbps ?? 0) * 125_000.0)
            : (engine.isRunningSpeedTest ? ((activeDlMbps ?? 0) * 125_000.0) : (st?.download_bytes_per_sec ?? 0))
        let activeUlBps: Double = isLan
            ? ((activeUlMbps ?? 0) * 125_000.0)
            : (engine.isRunningSpeedTest ? ((activeUlMbps ?? 0) * 125_000.0) : (st?.upload_bytes_per_sec ?? 0))
        let activeDlSamples: [Double] = isLan
            ? (engine.isRunningIperf3 ? (ipProg?.download_samples_mbps ?? []) : (ipRes?.download_samples_mbps ?? []))
            : (engine.isRunningSpeedTest ? (spProg?.download_samples_mbps ?? []) : (st?.download_samples_mbps ?? []))
        let activeUlSamples: [Double] = isLan
            ? (engine.isRunningIperf3 ? (ipProg?.upload_samples_mbps ?? []) : (ipRes?.upload_samples_mbps ?? []))
            : (engine.isRunningSpeedTest ? (spProg?.upload_samples_mbps ?? []) : (st?.upload_samples_mbps ?? []))
        let activeLatency: Double? = isLan
            ? (engine.isRunningIperf3 ? ipProg?.latency_ms : ipRes?.latency_ms)
            : (engine.isRunningSpeedTest ? spProg?.latency_ms : st?.latency_ms)
        let activeGrade: String = isLan
            ? (ipRes?.grade ?? (isRunning ? "LIVE" : "—"))
            : (engine.isRunningSpeedTest ? "LIVE" : {
                let d = activeDlMbps ?? 0
                if d >= 500 { return "S+" }
                if d >= 200 { return "A+" }
                if d >= 80 { return "A" }
                if d >= 25 { return "B" }
                if d > 0 { return "C" }
                return "—"
            }())
        let gaugeScale: Double = max(isLan ? 1000.0 : 500.0, max(activeDlMbps ?? 0, activeUlMbps ?? 0) * 1.15)
        let activeError: String? = isLan ? ipRes?.error : st?.error
        let gwIp = engine.netInfo?.connection.default_gateway_v4
        let myLanIp = engine.netInfo?.wifi.ipv4 ?? engine.snapshot?.network.interfaces.first(where: { $0.ipv4 != nil })?.ipv4 ?? "0.0.0.0"

        VStack(spacing: 14) {
            // 1. Unified Mode Switcher & Controls Card
            GlassCard(
                theme: engine.theme,
                title: isLan ? "LAN / iPerf3" : "Internet Speed",
                trailing: isRunning
                    ? (isLan
                        ? "\(Int(ipProg?.pct ?? 0))% \(ipProg?.phase.capitalized ?? "")"
                        : "\(Int(spProg?.pct ?? 0))% \(spProg?.phase.capitalized ?? "Testing")")
                    : (isLan ? "\(iperfHost):\(iperfPort)" : (st?.server ?? "Cloudflare 4x · 8s"))
            ) {
                VStack(alignment: .leading, spacing: 10) {
                    // Segmented Switcher: Internet vs LAN / iPerf3
                    HStack(spacing: 10) {
                        ForEach([(0, "Internet", "globe"), (1, "LAN / iPerf3", "bolt.horizontal.fill")], id: \.0) { idx, title, icon in
                            let active = speedTestMode == idx
                            Button {
                                withAnimation(.easeInOut(duration: 0.18)) { speedTestMode = idx }
                                if idx == 1 && iperfHost == "127.0.0.1", let gw = gwIp, !gw.isEmpty {
                                    iperfHost = gw
                                }
                            } label: {
                                HStack(spacing: 8) {
                                    #if os(tvOS)
                                    Image(systemName: icon).font(.system(size: 19, weight: .bold))
                                    Text(title).font(.system(size: 20, weight: .bold)).lineLimit(1)
                                    #else
                                    Image(systemName: icon).font(.system(size: 11, weight: .bold))
                                    Text(title).font(.system(size: 12.5, weight: .bold)).lineLimit(1)
                                    #endif
                                }
                                .frame(maxWidth: .infinity)
                                #if os(tvOS)
                                .padding(.vertical, 14)
                                #else
                                .padding(.vertical, 8)
                                #endif
                                .background(Capsule().fill(active ? engine.theme.accent : Color.white.opacity(engine.theme.isLight ? 0.35 : 0.08)))
                                .foregroundStyle(active ? Color.white : engine.theme.primaryText)
                            }
                            .ostatButtonStyle()
                        }
                    }

                    if isLan {
                        // Quick-pick LAN targets (Self-Test, Gateway, Discovered LAN hosts)
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: 6) {
                                Button {
                                    iperfHost = "127.0.0.1"
                                    if !srvOn { engine.toggleIperf3PeerServer(port: Int(iperfPort) ?? 5201) }
                                } label: {
                                    Text("Self-Test (Local)")
                                        .font(.system(size: 11, weight: .semibold))
                                        .padding(.horizontal, 9).padding(.vertical, 5)
                                        .background(Capsule().fill(iperfHost == "127.0.0.1" ? engine.theme.accent.opacity(0.30) : Color.white.opacity(0.08)))
                                        .foregroundStyle(engine.theme.primaryText)
                                }.ostatButtonStyle()
                                if let gw = gwIp, !gw.isEmpty {
                                    Button { iperfHost = gw } label: {
                                        Text("Gateway \(gw)")
                                            .font(.system(size: 11, weight: .semibold, design: .monospaced))
                                            .padding(.horizontal, 9).padding(.vertical, 5)
                                            .background(Capsule().fill(iperfHost == gw ? engine.theme.accent.opacity(0.30) : Color.white.opacity(0.08)))
                                            .foregroundStyle(engine.theme.primaryText)
                                    }.ostatButtonStyle()
                                }
                                ForEach((engine.lanScan?.hosts ?? []).filter { !$0.is_self && $0.ip != gwIp }.prefix(5)) { h in
                                    Button { iperfHost = h.ip } label: {
                                        Text(h.hostname ?? h.ip)
                                            .font(.system(size: 11, weight: .semibold))
                                            .padding(.horizontal, 9).padding(.vertical, 5)
                                            .background(Capsule().fill(iperfHost == h.ip ? engine.theme.accent.opacity(0.30) : Color.white.opacity(0.08)))
                                            .foregroundStyle(engine.theme.primaryText)
                                    }.ostatButtonStyle()
                                }
                            }
                        }

                        // Host + Port + Peer Server toggle
                        HStack(spacing: 6) {
                            #if os(tvOS)
                            OStatTextField(placeholder: "Host / LAN IP", text: $iperfHost, theme: engine.theme, fontSize: 18)
                            OStatTextField(placeholder: "5201", text: $iperfPort, theme: engine.theme, fontSize: 18)
                                .frame(width: 110)
                            #else
                            TextField("Host / LAN IP", text: $iperfHost)
                                .textFieldStyle(.plain)
                                .font(.system(size: 12.5, design: .monospaced))
                                .padding(.horizontal, 10).padding(.vertical, 7)
                                .background(RoundedRectangle(cornerRadius: 8).fill(Color.white.opacity(0.08)))
                                .foregroundStyle(engine.theme.primaryText)
                            TextField("5201", text: $iperfPort)
                                .textFieldStyle(.plain)
                                .font(.system(size: 12.5, design: .monospaced))
                                .frame(width: 54)
                                .padding(.horizontal, 7).padding(.vertical, 7)
                                .background(RoundedRectangle(cornerRadius: 8).fill(Color.white.opacity(0.08)))
                                .foregroundStyle(engine.theme.primaryText)
                            #endif
                            Button {
                                engine.toggleIperf3PeerServer(port: Int(iperfPort) ?? 5201)
                            } label: {
                                Text(srvOn ? "● Srv ON" : "Host Srv")
                                    .font(.system(size: 11, weight: .bold))
                                    .padding(.horizontal, 10).padding(.vertical, 7)
                                    .background(Capsule().fill(srvOn ? dlCol.opacity(0.28) : Color.white.opacity(0.10)))
                                    .foregroundStyle(srvOn ? dlCol : engine.theme.primaryText)
                                    .fixedSize(horizontal: true, vertical: false)
                            }.ostatButtonStyle()
                        }

                        if srvOn {
                            Text("Peer iPerf3 Server active at \(myLanIp):\(engine.iperf3Server?.port ?? 5201) · ready for `iperf3 -c \(myLanIp)`")
                                .font(.system(size: 10.5, design: .monospaced))
                                .foregroundStyle(dlCol)
                        }

                        // Direction (Both | -R Reverse | ↑ Send) + Parallel Streams (1P/2P/4P)
                        HStack(spacing: 5) {
                            ForEach([("both", "Both ↓↑"), ("download", "-R Rev ↓"), ("upload", "↑ Send")], id: \.0) { mk, ml in
                                let active = iperfMode == mk
                                Button { iperfMode = mk } label: {
                                    Text(ml)
                                        .font(.system(size: 10.5, weight: .bold))
                                        .lineLimit(1)
                                        .minimumScaleFactor(0.8)
                                        .frame(maxWidth: .infinity)
                                        .padding(.horizontal, 4)
                                        .padding(.vertical, 6)
                                        .background(Capsule().fill(active ? engine.theme.accent : Color.white.opacity(0.08)))
                                        .foregroundStyle(active ? Color.white : engine.theme.primaryText)
                                }.ostatButtonStyle()
                            }
                            ForEach([1, 2, 4], id: \.self) { p in
                                Button { iperfParallel = p } label: {
                                    Text("\(p)P")
                                        .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                                        .lineLimit(1)
                                        .fixedSize(horizontal: true, vertical: false)
                                        .padding(.horizontal, 7).padding(.vertical, 6)
                                        .background(Capsule().fill(iperfParallel == p ? engine.theme.accent.opacity(0.8) : Color.white.opacity(0.08)))
                                        .foregroundStyle(iperfParallel == p ? Color.white : engine.theme.primaryText)
                                }.ostatButtonStyle()
                            }
                        }
                    }

                    // Unified Primary Start / Stop Action Button
                    Button {
                        if isLan {
                            if engine.isRunningIperf3 {
                                engine.cancelIperf3Test()
                            } else {
                                engine.runIperf3Test(
                                    host: iperfHost,
                                    port: Int(iperfPort) ?? 5201,
                                    durationSecs: iperfDuration,
                                    parallel: iperfParallel,
                                    mode: iperfMode
                                )
                            }
                        } else {
                            if engine.isRunningSpeedTest {
                                engine.cancelInternetSpeedTest()
                            } else {
                                engine.runInternetSpeedTest()
                            }
                        }
                    } label: {
                        HStack(spacing: 10) {
                            if isRunning {
                                ProgressView().controlSize(.mini).tint(.white)
                            } else {
                                #if os(tvOS)
                                Image(systemName: isLan ? "bolt.horizontal.fill" : "play.fill").font(.system(size: 22, weight: .bold))
                                #else
                                Image(systemName: isLan ? "bolt.horizontal.fill" : "play.fill").font(.system(size: 12, weight: .bold))
                                #endif
                            }
                            Text(
                                isRunning
                                    ? (isLan
                                        ? "Stop iPerf3 (\(Int(ipProg?.pct ?? 0))% · \(ipProg?.phase.capitalized ?? ""))"
                                        : "Stop Speed Test (\(Int(spProg?.pct ?? 0))% · \(spProg?.phase.capitalized ?? "Starting"))")
                                    : (isLan ? "Start iPerf3 Speed Test" : "Start Internet Speed Test")
                            )
                            #if os(tvOS)
                            .font(.system(size: 23, weight: .bold))
                            #else
                            .font(.system(size: 13, weight: .bold))
                            #endif
                            .lineLimit(1)
                            .minimumScaleFactor(0.85)
                        }
                        .frame(maxWidth: .infinity)
                        #if os(tvOS)
                        .padding(.vertical, 18)
                        #else
                        .padding(.vertical, 10)
                        #endif
                        .background(Capsule().fill(isRunning ? ulCol : Color(red: 0.14, green: 0.68, blue: 0.42)))
                        .foregroundStyle(.white)
                    }
                    .ostatButtonStyle(cornerRadius: 999, focusScale: 1.02)

                    if isLan && engine.isRunningIperf3, let p = ipProg {
                        ProgressView(value: p.pct, total: 100.0)
                            .tint(p.phase == "upload" ? ulCol : dlCol)
                    } else if !isLan && engine.isRunningSpeedTest {
                        ProgressView(value: spProg?.pct ?? 2.0, total: 100.0)
                            .tint(spProg?.phase == "upload" ? ulCol : dlCol)
                    }

                    if let err = activeError {
                        Text(err)
                            .font(.system(size: 11))
                            .foregroundStyle(Color(red: 0.99, green: 0.58, blue: 0.30))
                    }
                }
            }

            // 2. Unified Live Dual Speedometer Gauges Card
            GlassCard(
                theme: engine.theme,
                title: isLan ? "LAN / iPerf3 Speedometers" : "Internet Speedometers",
                trailing: "Grade \(activeGrade)"
            ) {
                VStack(spacing: 12) {
                    HStack(spacing: {
                        #if os(tvOS)
                        return 36
                        #else
                        return 18
                        #endif
                    }()) {
                        RingGauge(
                            fraction: min(1.0, max(0.03, (activeDlMbps ?? 0) / gaugeScale)),
                            lineWidth: {
                                #if os(tvOS)
                                return 16
                                #else
                                return 11
                                #endif
                            }(),
                            tint: dlCol,
                            track: Color.white.opacity(0.10),
                            valueText: activeDlMbps.map { $0 >= 100 ? String(format: "%.0f", $0) : String(format: "%.1f", $0) } ?? "—",
                            label: "↓ DOWN Mbps",
                            textColor: engine.theme.primaryText
                        )
                        #if os(tvOS)
                        .frame(width: 192, height: 192)
                        #else
                        .frame(width: 118, height: 118)
                        #endif

                        RingGauge(
                            fraction: min(1.0, max(0.03, (activeUlMbps ?? 0) / gaugeScale)),
                            lineWidth: {
                                #if os(tvOS)
                                return 16
                                #else
                                return 11
                                #endif
                            }(),
                            tint: ulCol,
                            track: Color.white.opacity(0.10),
                            valueText: activeUlMbps.map { $0 >= 100 ? String(format: "%.0f", $0) : String(format: "%.1f", $0) } ?? "—",
                            label: "↑ UP Mbps",
                            textColor: engine.theme.primaryText
                        )
                        #if os(tvOS)
                        .frame(width: 192, height: 192)
                        #else
                        .frame(width: 118, height: 118)
                        #endif
                    }
                    .frame(maxWidth: .infinity)

                    HStack(spacing: 8) {
                        benchMetricPill(
                            "Latency",
                            activeLatency.map { String(format: "%.1f ms", $0) } ?? "—"
                        )
                        benchMetricPill(
                            isLan ? "Streams" : "Jitter",
                            isLan ? "\(iperfParallel)P · :\(iperfPort)" : (st?.jitter_ms.map { String(format: "%.1f ms", $0) } ?? "—")
                        )
                        benchMetricPill(
                            isLan ? "Transferred" : "Grade",
                            isLan
                                ? OStatFmt.bytes(engine.isRunningIperf3 ? (ipProg?.bytes_transferred ?? 0) : (ipRes?.bytes_transferred ?? 0))
                                : activeGrade
                        )
                    }
                }
            }

            // 3. Unified Live Updating Download & Upload Area Graphs
            speedChartCard(
                title: isLan ? "iPerf3 Download Throughput" : "Internet Download Throughput",
                mbps: activeDlMbps,
                bps: activeDlBps,
                samples: activeDlSamples,
                tint: dlCol
            )
            speedChartCard(
                title: isLan ? "iPerf3 Upload Throughput" : "Internet Upload Throughput",
                mbps: activeUlMbps,
                bps: activeUlBps,
                samples: activeUlSamples,
                tint: ulCol
            )
        }
    }

    private func speedChartCard(title: String, mbps: Double?, bps: Double, samples: [Double], tint: Color) -> some View {
        let peak = samples.max() ?? 0.0
        return GlassCard(
            theme: engine.theme,
            title: title,
            trailing: mbps.map { String(format: "%.1f Mbps", $0) } ?? "Idle"
        ) {
            VStack(spacing: 8) {
                let mx = max(10.0, peak * 1.18)
                GeometryReader { geo in
                    ZStack(alignment: .bottomLeading) {
                        VStack {
                            ForEach(0..<4, id: \.self) { _ in
                                Divider().opacity(0.14)
                                Spacer()
                            }
                        }
                        if samples.count >= 2 {
                            // Rich glowing gradient area fill
                            Path { path in
                                let stepX = geo.size.width / CGFloat(samples.count - 1)
                                path.move(to: CGPoint(x: 0, y: geo.size.height))
                                for (i, v) in samples.enumerated() {
                                    let x = CGFloat(i) * stepX
                                    let y = geo.size.height * (1.0 - CGFloat(min(v / mx, 1.0)))
                                    path.addLine(to: CGPoint(x: x, y: y))
                                }
                                path.addLine(to: CGPoint(x: geo.size.width, y: geo.size.height))
                                path.closeSubpath()
                            }
                            .fill(LinearGradient(colors: [tint.opacity(0.36), tint.opacity(0.02)], startPoint: .top, endPoint: .bottom))

                            // Crisp throughput stroke
                            Path { path in
                                let stepX = geo.size.width / CGFloat(samples.count - 1)
                                for (i, v) in samples.enumerated() {
                                    let x = CGFloat(i) * stepX
                                    let y = geo.size.height * (1.0 - CGFloat(min(v / mx, 1.0)))
                                    if i == 0 { path.move(to: CGPoint(x: x, y: y)) } else { path.addLine(to: CGPoint(x: x, y: y)) }
                                }
                            }
                            .stroke(tint, style: StrokeStyle(lineWidth: 2.4, lineCap: .round, lineJoin: .round))

                            // Live leading endpoint pulse dot
                            if let last = samples.last {
                                let ly = geo.size.height * (1.0 - CGFloat(min(last / mx, 1.0)))
                                Circle()
                                    .fill(tint)
                                    .frame(width: 7, height: 7)
                                    .position(x: geo.size.width - 2, y: ly)
                            }
                        } else if samples.count == 1, let only = samples.first {
                            let ly = geo.size.height * (1.0 - CGFloat(min(only / mx, 1.0)))
                            RoundedRectangle(cornerRadius: 4)
                                .fill(tint.opacity(0.45))
                                .frame(height: max(4, geo.size.height - ly))
                        } else {
                            Text("Start a test above to plot live throughput samples")
                                .font(.system(size: 11))
                                .foregroundStyle(engine.theme.secondaryText.opacity(0.75))
                                .frame(maxWidth: .infinity, maxHeight: .infinity)
                        }
                    }
                }
                .frame(height: 92)
                HStack {
                    HStack(spacing: 5) {
                        RoundedRectangle(cornerRadius: 3).fill(tint).frame(width: 9, height: 9)
                        Text(mbps.map { String(format: "Avg %.1f Mbps", $0) } ?? "0 Mbps")
                            .font(.caption.monospaced().bold())
                    }
                    Spacer()
                    if peak > 0 {
                        Text(String(format: "Peak %.1f · %@", peak, OStatFmt.rate(bps)))
                            .font(.caption.monospaced())
                            .foregroundStyle(engine.theme.secondaryText)
                    } else {
                        Text(OStatFmt.rate(bps))
                            .font(.caption.monospaced())
                            .foregroundStyle(engine.theme.secondaryText)
                    }
                }
            }
        }
    }

    // MARK: MAC Browser & IP Calculator Sheets (iOS, iPadOS, visionOS & tvOS)

    private var macBrowserSheetView: some View {
        NavigationStack {
            ZStack {
                LinearGradient(colors: engine.theme.bgGradient, startPoint: .topLeading, endPoint: .bottomTrailing).ignoresSafeArea()
                ScrollView {
                    VStack(spacing: 14) {
                        GlassCard(theme: engine.theme, title: "MAC Address") {
                            HStack(spacing: 8) {
                                TextField("00:00:5e:00:53:01", text: $macInput)
                                    #if os(iOS)
                                    .textInputAutocapitalization(.never)
                                    .autocorrectionDisabled()
                                    #endif
                                    .font(.system(size: 16, weight: .bold, design: .monospaced))
                                    .onChange(of: macInput) { _, newVal in engine.runMacLookup(newVal) }
                                Button("Lookup") { engine.runMacLookup(macInput) }
                                    .font(.caption.bold())
                                    .padding(.horizontal, 12).padding(.vertical, 6)
                                    .background(Capsule().fill(engine.theme.accent))
                                    .foregroundStyle(.white)
                                    .ostatButtonStyle()
                            }
                        }
                        if let m = engine.macLookup {
                            GlassCard(theme: engine.theme, title: "Information", trailing: m.oui) {
                                infoRow("Vendor", m.vendor)
                                infoRow("Registry", m.registry)
                                infoRow("Type", m.mac_type)
                                infoRow("Administration", m.administration)
                                infoRow("SLAP Quadrant", m.slap_quadrant)
                                infoRow("Known Use", m.known_use)
                                infoRow("Multicast Group", m.multicast_group)
                                infoRow("IPv6 Link-Local", m.ipv6_link_local)
                                infoRow("Base Vendor", m.base_vendor)
                            }
                        }
                    }
                    .padding()
                    .foregroundStyle(engine.theme.primaryText)
                }
            }
            .navigationTitle("MAC Browser")
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { showMacBrowserSheet = false }
                }
            }
        }
    }

    private var ipCalculatorSheetView: some View {
        NavigationStack {
            ZStack {
                LinearGradient(colors: engine.theme.bgGradient, startPoint: .topLeading, endPoint: .bottomTrailing).ignoresSafeArea()
                ScrollView {
                    VStack(spacing: 14) {
                        GlassCard(theme: engine.theme, title: "IP / CIDR Input") {
                            VStack(spacing: 10) {
                                HStack(spacing: 8) {
                                    TextField("198.51.100.10/24 or 2001:db8::/64", text: $ipCalcInput)
                                        #if os(iOS)
                                        .textInputAutocapitalization(.never)
                                        .autocorrectionDisabled()
                                        #endif
                                        .font(.system(size: 15, weight: .bold, design: .monospaced))
                                        .onSubmit {
                                            engine.runIpCalc(ipCalcInput, splitPrefix: ipCalcSplitPrefix, supernet: ipCalcSupernetOther, member: ipCalcMemberTest)
                                        }
                                    Button("Calc") {
                                        engine.runIpCalc(ipCalcInput, splitPrefix: ipCalcSplitPrefix, supernet: ipCalcSupernetOther, member: ipCalcMemberTest)
                                    }
                                    .font(.caption.bold())
                                    .padding(.horizontal, 12).padding(.vertical, 6)
                                    .background(Capsule().fill(engine.theme.accent))
                                    .foregroundStyle(.white)
                                    .ostatButtonStyle()
                                }
                            }
                        }

                        if let c = engine.ipCalc, c.valid {
                            GlassCard(theme: engine.theme, title: c.is_ipv6 ? "IPv6 Network" : "IPv4 Network", trailing: "/\(c.prefix_len)") {
                                infoRow("Network", c.network_cidr)
                                infoRow("Subnet Mask", c.subnet_mask)
                                infoRow("Wildcard Mask", c.wildcard_mask)
                                infoRow("Broadcast", c.broadcast)
                                infoRow("First Host", c.first_host)
                                infoRow("Last Host", c.last_host)
                                infoRow("Usable Hosts", c.usable_hosts)
                                infoRow("Total Addresses", c.total_addresses)
                            }
                            GlassCard(theme: engine.theme, title: "Address & Representation") {
                                infoRow("Address", c.address)
                                infoRow("Type", c.address_type)
                                infoRow("Registry Block", c.registry_block)
                                infoRow("Class", c.ip_class)
                                infoRow("Binary", c.binary_network + c.binary_host)
                                infoRow("Hexadecimal", c.hexadecimal)
                                infoRow("Decimal", c.decimal)
                                infoRow("Reverse DNS", c.reverse_dns)
                                if !c.is_ipv6 {
                                    infoRow("IPv4-Mapped", c.ipv4_mapped)
                                    infoRow("6to4", c.six_to_four)
                                    infoRow("NAT64", c.nat64)
                                }
                            }
                            GlassCard(theme: engine.theme, title: "Subnets (/\(c.subnet_split_prefix))", trailing: "\(c.subnet_count) subnets") {
                                HStack(spacing: 8) {
                                    Text("Subnet Prefix /\(ipCalcSplitPrefix)").font(.caption)
                                    Spacer()
                                    let minP = Int(c.prefix_len)
                                    let maxP = c.is_ipv6 ? 128 : 32
                                    HStack(spacing: 6) {
                                        Button {
                                            if ipCalcSplitPrefix > minP {
                                                ipCalcSplitPrefix -= 1
                                                engine.runIpCalc(ipCalcInput, splitPrefix: ipCalcSplitPrefix, supernet: ipCalcSupernetOther, member: ipCalcMemberTest)
                                            }
                                        } label: {
                                            Image(systemName: "minus")
                                                .font(.system(size: 11, weight: .bold))
                                                .frame(width: 28, height: 24)
                                                .background(Capsule().fill(Color.white.opacity(0.12)))
                                                .foregroundStyle(engine.theme.primaryText)
                                        }
                                        .ostatButtonStyle()
                                        Button {
                                            if ipCalcSplitPrefix < maxP {
                                                ipCalcSplitPrefix += 1
                                                engine.runIpCalc(ipCalcInput, splitPrefix: ipCalcSplitPrefix, supernet: ipCalcSupernetOther, member: ipCalcMemberTest)
                                            }
                                        } label: {
                                            Image(systemName: "plus")
                                                .font(.system(size: 11, weight: .bold))
                                                .frame(width: 28, height: 24)
                                                .background(Capsule().fill(Color.white.opacity(0.12)))
                                                .foregroundStyle(engine.theme.primaryText)
                                        }
                                        .ostatButtonStyle()
                                    }
                                }
                                ForEach(c.subnets.prefix(16)) { sub in
                                    Button {
                                        ipCalcInput = sub.cidr
                                        ipCalcSplitPrefix = min(Int(c.is_ipv6 ? 128 : 32), Int(c.subnet_split_prefix) + 1)
                                        engine.runIpCalc(sub.cidr, splitPrefix: ipCalcSplitPrefix, supernet: ipCalcSupernetOther, member: ipCalcMemberTest)
                                    } label: {
                                        HStack {
                                            Text(sub.cidr).font(.caption.monospaced().bold()).foregroundStyle(engine.theme.accent)
                                            Spacer()
                                            Text(sub.range).font(.caption2.monospaced()).foregroundStyle(engine.theme.secondaryText)
                                        }
                                    }
                                    .ostatButtonStyle()
                                }
                            }
                            GlassCard(theme: engine.theme, title: "Supernet & Membership Test") {
                                HStack {
                                    Text("Supernet With").font(.caption).foregroundStyle(engine.theme.secondaryText)
                                    TextField("e.g. 192.168.3.0/24", text: $ipCalcSupernetOther)
                                        .font(.caption.monospaced())
                                        .onSubmit {
                                            engine.runIpCalc(ipCalcInput, splitPrefix: ipCalcSplitPrefix, supernet: ipCalcSupernetOther, member: ipCalcMemberTest)
                                        }
                                }
                                infoRow("Supernet", c.supernet ?? "N/A")
                                Divider().opacity(0.16)
                                HStack {
                                    Text("Member Test").font(.caption).foregroundStyle(engine.theme.secondaryText)
                                    TextField("e.g. 192.168.2.99", text: $ipCalcMemberTest)
                                        .font(.caption.monospaced())
                                        .onSubmit {
                                            engine.runIpCalc(ipCalcInput, splitPrefix: ipCalcSplitPrefix, supernet: ipCalcSupernetOther, member: ipCalcMemberTest)
                                        }
                                }
                                infoRow("In Network", c.membership_result.map { $0 ? "Yes (Inside)" : "No (Outside)" } ?? "N/A")
                            }
                        }
                    }
                    .padding()
                    .foregroundStyle(engine.theme.primaryText)
                }
            }
            .navigationTitle("IP Calculator")
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { showIpCalcSheet = false }
                }
            }
        }
    }

    @ViewBuilder
    private func networkInspectorSection(isPorts: Bool) -> some View {
        let ins = engine.inspector
        VStack(spacing: 14) {
            // 1. On-Demand Summary + Scan Button (crisp single-line pills, zero wrapping!)
            GlassCard(
                theme: engine.theme,
                title: isPorts ? "Open Ports · On-Demand" : "File Locks · On-Demand",
                trailing: ins.map { "\($0.scan_ms) ms · 0% idle" } ?? "Idle"
            ) {
                HStack(spacing: 8) {
                    if let ins {
                        if isPorts {
                            inspectorStatPill(
                                value: "\(ins.total_listening_ports)",
                                label: "LISTEN",
                                color: Color(red: 0.28, green: 0.86, blue: 0.56)
                            )
                            inspectorStatPill(
                                value: "\(ins.total_active_ports)",
                                label: "ACTIVE",
                                color: engine.theme.accent
                            )
                        } else {
                            inspectorStatPill(
                                value: "\(ins.total_locked_files)",
                                label: "LOCKS",
                                color: Color(red: 0.96, green: 0.34, blue: 0.46)
                            )
                            inspectorStatPill(
                                value: "\(ins.total_open_write_files)",
                                label: "FDS",
                                color: Color(red: 0.98, green: 0.68, blue: 0.28)
                            )
                        }
                    } else {
                        Text("Zero idle polling — scans only on demand.")
                            .font(.caption)
                            .foregroundStyle(engine.theme.secondaryText)
                    }
                    Spacer(minLength: 4)
                    Button {
                        engine.runOnDemandInspect()
                    } label: {
                        HStack(spacing: 5) {
                            if engine.isInspecting {
                                ProgressView().scaleEffect(0.72)
                            } else {
                                Image(systemName: "arrow.clockwise")
                            }
                            Text(engine.isInspecting ? "Scanning" : "Scan")
                                .font(.system(size: 12, weight: .bold))
                                .lineLimit(1)
                                .fixedSize(horizontal: true, vertical: false)
                        }
                        .padding(.horizontal, 12)
                        .padding(.vertical, 7)
                        .background(Capsule().fill(engine.theme.accent))
                        .foregroundStyle(.white)
                    }
                    #if os(tvOS)
                    .buttonStyle(LiquidGlassFocusButtonStyle(active: true, accent: engine.theme.accent, cornerRadius: 16, focusScale: 1.0))
                    .tvGlassFocusClean()
                    #else
                    .buttonStyle(.plain)
                    #endif
                }
            }

            // 2. Interactive Sankey Ribbon Diagram Card + Expand Fullscreen Button
            GlassCard(
                theme: engine.theme,
                title: isPorts ? "Process ⇄ Port Sankey" : "Process ⇄ File Lock Sankey",
                trailing: isPorts ? "LSN · EST · UDP" : "LOCK · DB · RW"
            ) {
                #if !os(tvOS)
                HStack {
                    Text("Tap a chip to filter · Expand for full screen")
                        .font(.system(size: 10))
                        .foregroundStyle(engine.theme.secondaryText)
                    Spacer()
                    Button {
                        fullscreenSankeyMode = isPorts ? 1 : 0
                    } label: {
                        HStack(spacing: 4) {
                            Image(systemName: "arrow.up.left.and.arrow.down.right")
                            Text("Expand")
                        }
                        .font(.system(size: 10.5, weight: .bold))
                        .lineLimit(1)
                        .fixedSize(horizontal: true, vertical: false)
                        .padding(.horizontal, 9)
                        .padding(.vertical, 4)
                        .background(Capsule().fill(Color.white.opacity(0.10)))
                    }
                    .ostatButtonStyle()
                }
                #endif

                SankeyDiagramView(
                    flows: isPorts ? (ins?.port_flows ?? []) : (ins?.file_flows ?? []),
                    theme: engine.theme,
                    emptyMessage: isPorts
                        ? "No active app sockets right now. Tap Scan during live network activity (or on macOS/Linux/Windows for system-wide ports)."
                        : "Tap Scan to map locked databases & open file descriptors."
                )
                #if !os(tvOS)
                .onTapGesture {
                    fullscreenSankeyMode = isPorts ? 1 : 0
                }
                #endif
            }

            // 3. Detailed Ownership List (Tap to Copy on iOS)
            if let ins {
                GlassCard(
                    theme: engine.theme,
                    title: isPorts ? "Port & Socket Ownership" : "Locked & Open Files",
                    trailing: copiedHint ?? (isPorts ? "\(ins.ports.count) shown" : "\(ins.files.count) shown")
                ) {
                    if isPorts {
                        if ins.ports.isEmpty {
                            Text("iOS sandbox restricts visibility to this app's active sockets. macOS, Linux, and Windows inspect all host ports.")
                                .font(.caption)
                                .foregroundStyle(engine.theme.secondaryText)
                        } else {
                            VStack(spacing: 8) {
                                ForEach(ins.ports.prefix(18)) { p in
                                    let col = SankeyDiagramView.tagColor(p.state, theme: engine.theme)
                                    HStack(spacing: 8) {
                                        Circle().fill(col).frame(width: 7, height: 7)
                                        Text(p.protocolName == "UNIX" ? "IPC" : ":\(p.port)")
                                            .font(.system(size: 12, weight: .bold, design: .monospaced))
                                            .frame(width: 52, alignment: .leading)
                                        VStack(alignment: .leading, spacing: 1) {
                                            Text("\(p.process) (\(p.pid))")
                                                .font(.system(size: 12, weight: .semibold))
                                                .lineLimit(1)
                                            Text(p.remote_addr ?? p.local_addr)
                                                .font(.system(size: 10, design: .monospaced))
                                                .foregroundStyle(engine.theme.secondaryText)
                                                .lineLimit(1)
                                        }
                                        Spacer()
                                        Text("\(p.protocolName) · \(p.state == "ESTABLISHED" ? "EST" : p.state)")
                                            .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                                            .padding(.horizontal, 6)
                                            .padding(.vertical, 3)
                                            .background(Capsule().fill(col.opacity(0.18)))
                                            .foregroundStyle(col)
                                    }
                                    .contentShape(Rectangle())
                                    #if canImport(UIKit) && !os(tvOS) && !os(watchOS)
                                    .onTapGesture {
                                        UIPasteboard.general.string = "\(p.process) (PID \(p.pid)) \(p.protocolName) \(p.local_addr) [\(p.state)]"
                                        copiedHint = "Copied :\(p.port)"
                                    }
                                    #endif
                                }
                            }
                        }
                    } else if ins.files.isEmpty {
                        Text("No open or locked files discovered.")
                            .font(.caption)
                            .foregroundStyle(engine.theme.secondaryText)
                    } else {
                        VStack(spacing: 8) {
                            ForEach(ins.files.prefix(20)) { f in
                                let tag = f.is_locked ? "LOCK" : f.category
                                let col = SankeyDiagramView.tagColor(tag, theme: engine.theme)
                                HStack(spacing: 8) {
                                    Circle().fill(col).frame(width: 7, height: 7)
                                    VStack(alignment: .leading, spacing: 1) {
                                        Text(f.short_name)
                                            .font(.system(size: 12, weight: .semibold, design: .monospaced))
                                            .lineLimit(1)
                                        Text("\(f.process) · \(f.category)")
                                            .font(.system(size: 10))
                                            .foregroundStyle(engine.theme.secondaryText)
                                            .lineLimit(1)
                                    }
                                    Spacer()
                                    Text(f.is_locked ? "LOCK" : f.access)
                                        .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                                        .padding(.horizontal, 6)
                                        .padding(.vertical, 3)
                                        .background(Capsule().fill(col.opacity(0.18)))
                                        .foregroundStyle(col)
                                }
                                .contentShape(Rectangle())
                                #if canImport(UIKit) && !os(tvOS) && !os(watchOS)
                                .onTapGesture {
                                    UIPasteboard.general.string = f.path
                                    copiedHint = "Copied path"
                                }
                                #endif
                            }
                        }
                    }
                }
            }
        }
    }

    private func inspectorStatPill(value: String, label: String, color: Color) -> some View {
        HStack(spacing: 5) {
            Circle().fill(color).frame(width: 6, height: 6)
            Text(value)
                .font(.system(size: 12.5, weight: .bold, design: .monospaced))
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)
            Text(label)
                .font(.system(size: 9.5, weight: .semibold))
                .foregroundStyle(engine.theme.secondaryText)
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)
        }
        .fixedSize(horizontal: true, vertical: false)
        .padding(.horizontal, 9)
        .padding(.vertical, 5)
        .background(Capsule().fill(color.opacity(0.14)))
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
                VStack(alignment: .leading, spacing: 4) {
                    Text(OStatFmt.rate(net?.total_rx_bytes_per_sec ?? 0))
                        #if os(tvOS)
                        .font(.system(size: 24, weight: .bold, design: .monospaced))
                        #else
                        .font(.system(size: 15, weight: .bold, design: .monospaced))
                        #endif
                    Text("● Download")
                        #if os(tvOS)
                        .font(.system(size: 18, weight: .semibold))
                        #else
                        .font(.caption2)
                        #endif
                        .foregroundStyle(engine.theme.accent)
                }
                Spacer()
                VStack(alignment: .trailing, spacing: 4) {
                    Text(OStatFmt.rate(net?.total_tx_bytes_per_sec ?? 0))
                        #if os(tvOS)
                        .font(.system(size: 24, weight: .bold, design: .monospaced))
                        #else
                        .font(.system(size: 15, weight: .bold, design: .monospaced))
                        #endif
                    Text("● Upload")
                        #if os(tvOS)
                        .font(.system(size: 18, weight: .semibold))
                        #else
                        .font(.caption2)
                        #endif
                        .foregroundStyle(engine.theme.secondary)
                }
            }
            MirroredWaveformView(
                series: series,
                topColor: engine.theme.accent,
                bottomColor: engine.theme.secondary,
                maxBars: 48
            )
            #if os(tvOS)
            .frame(height: 112)
            #else
            .frame(height: 76)
            #endif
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
        VStack(spacing: 14) {
            powerCard
            batteryHealthCard
        }
        #endif
    }

    private var batteryHealthCard: some View {
        let bat = engine.snapshot?.battery
        let hasDeep = bat?.cycle_count != nil || bat?.health_pct != nil || bat?.design_capacity_mah != nil || bat?.voltage_v != nil
        return GlassCard(
            theme: engine.theme,
            title: "Battery Health & Cells",
            trailing: "\(engine.editionName) Ed."
        ) {
            VStack(alignment: .leading, spacing: 7) {
                if let h = bat?.health_pct {
                    infoRow("Maximum Capacity", String(format: "%.1f%%", h))
                }
                if let cyc = bat?.cycle_count {
                    infoRow("Cycle Count", "\(cyc) cycles")
                }
                if let mx = bat?.max_capacity_mah, let ds = bat?.design_capacity_mah {
                    infoRow("Capacity (Max / Design)", "\(mx) / \(ds) mAh")
                }
                if let temp = bat?.temperature_c {
                    infoRow("Cell Temperature", OStatFmt.temp(temp, fahrenheit: engine.fahrenheit))
                }
                if let v = bat?.voltage_v {
                    let wStr = bat?.power_watts.map { String(format: " · %+.1f W", $0) } ?? ""
                    infoRow("Voltage & Draw", String(format: "%.2f V%@", v, wStr))
                }
                if !hasDeep {
                    infoRow("Charge Level", String(format: "%.0f%% (%@)", engine.nativeBatteryPct, engine.nativeBatteryState))
                    infoRow("Thermal Headroom", engine.thermalLabel)
                    Text(engine.isPowerEdition
                         ? "Power Edition probed IOKit AppleSmartBattery; iOS kernel sandbox on this device restricts raw cell cycle/mAh registers. Full cell cycles & mAh are exposed on macOS, Linux, Windows, and Android."
                         : "Store Edition uses Apple public UIDevice & ProcessInfo APIs for App Store compliance. See iOS Settings → Battery → Battery Health for cycle count.")
                        .font(.caption2)
                        .foregroundStyle(engine.theme.secondaryText)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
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
                        .lineLimit(1)
                        .minimumScaleFactor(0.8)
                }
                Spacer(minLength: 8)
                if w.available {
                    VStack(alignment: .trailing, spacing: 4) {
                        Text("H: \(OStatFmt.temp(w.highC, fahrenheit: engine.fahrenheit))  L: \(OStatFmt.temp(w.lowC, fahrenheit: engine.fahrenheit))")
                            .lineLimit(1)
                            .minimumScaleFactor(0.75)
                        Text("Humidity \(w.humidity)% · \(String(format: "%.0f", w.windKmh)) km/h")
                            .lineLimit(1)
                            .minimumScaleFactor(0.75)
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

            GlassCard(theme: engine.theme, title: engine.tr("settings.language", "Language")) {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        ForEach(engine.i18nLanguages, id: \.code) { opt in
                            let selected = engine.languageCode == opt.code
                            Button(opt.name) {
                                engine.setLanguage(opt.code)
                            }
                            .font(.system(size: 12.5, weight: .semibold))
                            .padding(.horizontal, 12)
                            .padding(.vertical, 7)
                            .background(Capsule().fill(selected ? engine.theme.accent : Color.white.opacity(0.08)))
                            .foregroundStyle(selected ? Color.white : engine.theme.primaryText)
                            .ostatButtonStyle()
                        }
                    }
                }
            }

            GlassCard(theme: engine.theme, title: engine.tr("settings.general_title", "Units & Telemetry")) {
                Toggle("Use Fahrenheit (°F)", isOn: $engine.fahrenheit)
                    .tint(engine.theme.accent)
                infoRow("Edition", "\(engine.editionName) Edition (\(engine.isPowerEdition ? "Direct / Sideload" : "App Store"))")
                infoRow("Backend Engine", "Pure Rust (ostat-core + SQLite)")
                infoRow("License", "Apache-2.0 (100% Free)")
            }
        }
        #endif
    }

    // MARK: Helper Views

    private func statDot(_ label: String, _ value: String, _ color: Color) -> some View {
        #if os(tvOS)
        let dotSz: CGFloat = 11
        let fontSz: CGFloat = 19
        #else
        let dotSz: CGFloat = 6.5
        let fontSz: CGFloat = 11
        #endif
        return HStack(spacing: 8) {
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
        let fontSz: CGFloat = 20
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

struct GeoMapPinDTO: Identifiable {
    let id: String
    let label: String
    let subtitle: String
    let lat: Double
    let lon: Double
    let hopNum: Int?
}

struct GeoWorldRouteMapView: View {
    let pins: [GeoMapPinDTO]
    let selectedId: String?
    let theme: OStatTheme
    let onSelect: (GeoMapPinDTO) -> Void
    @State private var globalView: Bool = false

    private static let continents: [[(Double, Double)]] = [
        [(-166,60),(-162,70),(-135,69),(-110,70),(-82,63),(-60,53),(-66,44),(-76,35),(-81,25),(-83,30),(-97,26),(-96,19),(-87,21),(-83,10),(-78,8),(-85,10),(-93,15),(-105,20),(-112,24),(-117,32),(-124,41),(-125,49),(-138,59),(-152,60)],
        [(-52,60),(-42,60),(-22,71),(-20,81),(-45,83),(-68,77),(-56,68)],
        [(-78,9),(-70,12),(-52,4),(-35,-6),(-39,-18),(-48,-26),(-58,-38),(-68,-55),(-75,-48),(-72,-32),(-71,-18),(-81,-5),(-78,3)],
        [(-9,37),(-9,43),(-2,43),(-4,48),(2,51),(9,54),(10,58),(5,61),(18,70),(30,70),(42,66),(48,56),(40,47),(29,41),(23,37),(16,40),(12,44),(5,43),(-5,36)],
        [(-6,50),(2,51),(0,58),(-6,57)],
        [(-17,15),(-6,35),(10,37),(33,31),(43,12),(51,11),(41,-2),(40,-15),(33,-26),(20,-35),(14,-22),(9,4),(-8,5)],
        [(28,41),(42,42),(50,55),(68,70),(105,75),(142,72),(175,66),(162,55),(141,53),(130,42),(122,38),(121,23),(108,15),(103,2),(97,16),(88,22),(77,8),(68,23),(56,26),(48,30),(36,36)],
        [(130,31),(140,35),(145,44),(140,42),(136,36)],
        [(114,-22),(129,-14),(142,-11),(153,-27),(149,-37),(136,-35),(115,-34)],
        [(167,-46),(174,-41),(178,-37),(173,-35),(171,-43)]
    ]

    private var bounds: (Double, Double, Double, Double) {
        if globalView || pins.isEmpty { return (-180, 180, -58, 78) }
        if pins.count == 1, let p = pins.first {
            return (max(-180, p.lon - 36), min(180, p.lon + 36), max(-58, p.lat - 20), min(78, p.lat + 20))
        }
        let loMin0 = pins.map(\.lon).min() ?? -180
        let loMax0 = pins.map(\.lon).max() ?? 180
        let laMin0 = pins.map(\.lat).min() ?? -58
        let laMax0 = pins.map(\.lat).max() ?? 78
        let dLo = max(24.0, (loMax0 - loMin0) * 0.28)
        let dLa = max(14.0, (laMax0 - laMin0) * 0.32)
        var loMin = max(-180.0, loMin0 - dLo)
        var loMax = min(180.0, loMax0 + dLo)
        let laMin = max(-58.0, laMin0 - dLa)
        let laMax = min(78.0, laMax0 + dLa)
        if (loMax - loMin) < (laMax - laMin) * 1.6 {
            let pad = ((laMax - laMin) * 1.6 - (loMax - loMin)) * 0.5
            loMin = max(-180.0, loMin - pad)
            loMax = min(180.0, loMax + pad)
        }
        return (loMin, loMax, laMin, laMax)
    }

    var body: some View {
        let active = pins.first(where: { $0.id == selectedId }) ?? pins.last
        let b = bounds
        VStack(alignment: .leading, spacing: 6) {
            ZStack(alignment: .bottomLeading) {
                Canvas { ctx, sz in
                    let lonSpan = max(1.0, b.1 - b.0)
                    let latSpan = max(1.0, b.3 - b.2)
                    func proj(_ lon: Double, _ lat: Double) -> CGPoint {
                        CGPoint(x: (lon - b.0) / lonSpan * sz.width, y: (b.3 - lat) / latSpan * sz.height)
                    }
                    // Continents
                    for poly in Self.continents {
                        var p = Path()
                        for (i, pt) in poly.enumerated() {
                            let cg = proj(pt.0, pt.1)
                            if i == 0 { p.move(to: cg) } else { p.addLine(to: cg) }
                        }
                        p.closeSubpath()
                        ctx.fill(p, with: .color(Color(red: 0.14, green: 0.21, blue: 0.36).opacity(0.85)))
                        ctx.stroke(p, with: .color(Color(red: 0.35, green: 0.49, blue: 0.77).opacity(0.45)), lineWidth: 1)
                    }
                    // Route arcs
                    if pins.count > 1 {
                        for i in 0..<(pins.count - 1) {
                            let pa = proj(pins[i].lon, pins[i].lat)
                            let pb = proj(pins[i + 1].lon, pins[i + 1].lat)
                            let dist = hypot(pb.x - pa.x, pb.y - pa.y)
                            guard dist >= 2 else { continue }
                            let ctrl = CGPoint(x: (pa.x + pb.x) * 0.5, y: (pa.y + pb.y) * 0.5 - min(42, dist * 0.22))
                            var arc = Path()
                            arc.move(to: pa)
                            arc.addQuadCurve(to: pb, control: ctrl)
                            ctx.stroke(arc, with: .color(Color.cyan.opacity(0.28)), style: StrokeStyle(lineWidth: 5, lineCap: .round))
                            ctx.stroke(arc, with: .color(Color(red: 0.28, green: 0.86, blue: 0.56)), style: StrokeStyle(lineWidth: 2, lineCap: .round))
                        }
                    }
                    // Pins
                    for (idx, pin) in pins.enumerated() {
                        let pt = proj(pin.lon, pin.lat)
                        let isSel = pin.id == active?.id
                        let col: Color = isSel ? .orange : (idx == 0 ? .cyan : (idx == pins.count - 1 ? Color(red: 0.28, green: 0.86, blue: 0.56) : theme.accent))
                        let hr: CGFloat = isSel ? 12 : 7
                        ctx.fill(Path(ellipseIn: CGRect(x: pt.x - hr, y: pt.y - hr, width: hr * 2, height: hr * 2)), with: .color(col.opacity(0.32)))
                        let cr: CGFloat = isSel ? 4.5 : 3.5
                        ctx.fill(Path(ellipseIn: CGRect(x: pt.x - cr, y: pt.y - cr, width: cr * 2, height: cr * 2)), with: .color(.white))
                        let ir: CGFloat = isSel ? 3.0 : 2.2
                        ctx.fill(Path(ellipseIn: CGRect(x: pt.x - ir, y: pt.y - ir, width: ir * 2, height: ir * 2)), with: .color(col))
                    }
                }
                .frame(height: 176)
                .background(LinearGradient(colors: [Color(red: 0.04, green: 0.07, blue: 0.16), Color(red: 0.06, green: 0.10, blue: 0.22)], startPoint: .top, endPoint: .bottom))

                if let active {
                    HStack(spacing: 8) {
                        VStack(alignment: .leading, spacing: 1) {
                            Text(active.label).font(.system(size: 10.5, weight: .bold)).foregroundStyle(.white).lineLimit(1)
                            Text(String(format: "%@ · %.4f° %@, %.4f° %@", active.subtitle, abs(active.lat), active.lat >= 0 ? "N" : "S", abs(active.lon), active.lon >= 0 ? "E" : "W"))
                                .font(.system(size: 9.5, design: .monospaced)).foregroundStyle(Color(red: 0.72, green: 0.81, blue: 0.98)).lineLimit(1)
                        }
                        Spacer(minLength: 4)
                        Button {
                            globalView.toggle()
                        } label: {
                            Text(globalView ? "Focus" : "World")
                                .font(.system(size: 9.5, weight: .bold))
                                .padding(.horizontal, 8).padding(.vertical, 4)
                                .background(Capsule().fill(Color.white.opacity(0.18)))
                                .foregroundStyle(.white)
                        }
                        .ostatButtonStyle()
                    }
                    .padding(.horizontal, 9).padding(.vertical, 6)
                    .background(Color.black.opacity(0.54))
                }
            }
            .clipShape(RoundedRectangle(cornerRadius: 12))
            .overlay(RoundedRectangle(cornerRadius: 12).stroke(Color.white.opacity(0.14), lineWidth: 1))

            if pins.count > 1 {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 5) {
                        ForEach(pins) { pin in
                            let act = pin.id == active?.id
                            Button { onSelect(pin) } label: {
                                Text(pin.hopNum.map { "#\($0)" } ?? pin.label)
                                    .font(.system(size: 10, weight: .bold, design: .monospaced))
                                    .padding(.horizontal, 8).padding(.vertical, 4)
                                    .background(Capsule().fill(act ? Color.orange.opacity(0.26) : Color.white.opacity(0.08)))
                                    .foregroundStyle(act ? Color.orange : theme.secondaryText)
                            }
                            .ostatButtonStyle()
                        }
                    }
                }
            }
        }
    }
}
