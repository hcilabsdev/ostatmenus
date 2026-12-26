import Combine
import SwiftUI

@main
struct OStatMenusAppleApp: App {
    @StateObject private var engine = OStatEngine()

    var body: some Scene {
        #if os(visionOS)
        WindowGroup(id: "main-dashboard") {
            RootShellView(engine: engine)
        }
        .defaultSize(width: 1040, height: 680)

        WindowGroup(id: "spatial-status-bar") {
            VisionFloatingStatusBarView(engine: engine)
        }
        .windowStyle(.plain)
        .windowResizability(.contentSize)
        .defaultSize(width: 880, height: 64)
        #else
        WindowGroup {
            RootShellView(engine: engine)
        }
        #endif
    }
}

struct RootShellView: View {
    @ObservedObject var engine: OStatEngine
    @State private var selectedModule: OStatModule = .overview
    #if !os(watchOS)
    @Environment(\.horizontalSizeClass) private var sizeClass
    #endif
    #if os(visionOS)
    @Environment(\.openWindow) private var openWindow
    @Environment(\.dismissWindow) private var dismissWindow
    #endif

    var body: some View {
        #if os(watchOS)
        WatchDashboardView(engine: engine)
        #else
        ZStack {
            #if !os(visionOS)
            LinearGradient(
                colors: engine.theme.bgGradient,
                startPoint: .topLeading,
                endPoint: .bottomTrailing
            )
            .ignoresSafeArea()
            #endif

            #if os(visionOS)
            visionOSLayout
            #elseif os(tvOS)
            tvOSLayout
            #else
            if sizeClass == .regular {
                iPadLayout
            } else {
                iPhoneLayout
            }
            #endif
        }
        .preferredColorScheme(engine.theme.isLight ? .light : .dark)
        #endif
    }

    #if !os(watchOS)
    // MARK: iPhone Layout (Compact)

    private var iPhoneLayout: some View {
        VStack(spacing: 8) {
            HStack {
                Text("OpenStatMenus")
                    .font(.system(size: 20, weight: .bold, design: .rounded))
                    .foregroundStyle(engine.theme.primaryText)
                Spacer()
                Button {
                    selectedModule = selectedModule == .settings ? .overview : .settings
                } label: {
                    Image(systemName: "slider.horizontal.3")
                        .font(.system(size: 16, weight: .semibold))
                        .foregroundStyle(engine.theme.accent)
                        .padding(8)
                        .background(Circle().fill(.ultraThinMaterial))
                }
            }
            .padding(.horizontal, 16)
            .padding(.top, 6)

            LiveTickerStrip(engine: engine, selectedModule: $selectedModule)

            ModuleDetailView(engine: engine, module: selectedModule)

            // Floating Glass Bottom Navigation Pill
            ScrollViewReader { proxy in
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 6) {
                        ForEach(OStatModule.allCases) { mod in
                            let active = selectedModule == mod
                            Button {
                                withAnimation(.spring(response: 0.25, dampingFraction: 0.8)) {
                                    selectedModule = mod
                                    proxy.scrollTo(mod, anchor: .center)
                                }
                            } label: {
                                HStack(spacing: 5) {
                                    Image(systemName: mod.symbol)
                                        .font(.system(size: 12, weight: .semibold))
                                    if active {
                                        Text(mod.rawValue)
                                            .font(.system(size: 11, weight: .bold))
                                            .lineLimit(1)
                                            .fixedSize(horizontal: true, vertical: false)
                                    }
                                }
                                .foregroundStyle(active ? Color.white : engine.theme.secondaryText)
                                .padding(.horizontal, active ? 12 : 10)
                                .padding(.vertical, 8)
                                .background(Capsule().fill(active ? engine.theme.accent : Color.white.opacity(0.06)))
                            }
                            .buttonStyle(.plain)
                            .id(mod)
                        }
                    }
                    .padding(.horizontal, 10)
                    .padding(.vertical, 6)
                }
                .onChange(of: selectedModule) { _, next in
                    withAnimation(.easeInOut(duration: 0.22)) {
                        proxy.scrollTo(next, anchor: .center)
                    }
                }
            }
            .clipShape(Capsule(style: .continuous))
            .background(
                Capsule(style: .continuous)
                    .fill(.ultraThinMaterial)
                    .overlay(Capsule().strokeBorder(engine.theme.cardBorder, lineWidth: 1))
            )
            .padding(.horizontal, 12)
            .padding(.bottom, 6)
        }
    }

    // MARK: iPad Layout (Adaptive Split View for Stage Manager & Split Screen)

    private var iPadLayout: some View {
        NavigationSplitView {
            List(OStatModule.allCases, selection: Binding(
                get: { Optional(selectedModule) },
                set: { if let v = $0 { selectedModule = v } }
            )) { mod in
                Label(mod.rawValue, systemImage: mod.symbol)
                    .tag(mod)
            }
            .navigationTitle("OpenStatMenus")
        } detail: {
            VStack(spacing: 10) {
                LiveTickerStrip(engine: engine, selectedModule: $selectedModule)
                    .padding(.top, 8)
                ModuleDetailView(engine: engine, module: selectedModule)
            }
            .background(
                LinearGradient(
                    colors: engine.theme.bgGradient,
                    startPoint: .topLeading,
                    endPoint: .bottomTrailing
                )
                .ignoresSafeArea()
            )
            .navigationTitle(selectedModule.rawValue)
        }
    }

    // MARK: Apple TV 4K Living-Room Layout (tvOS Focus Engine + 10-Foot 4K Dashboard)

    #if os(tvOS)
    private var tvOSLayout: some View {
        VStack(spacing: 18) {
            // Header + Time Range Selector
            HStack(spacing: 24) {
                HStack(spacing: 14) {
                    Image(systemName: "appletv.fill")
                        .font(.system(size: 32, weight: .semibold))
                        .foregroundStyle(engine.theme.accent)
                    VStack(alignment: .leading, spacing: 2) {
                        Text("OpenStatMenus")
                            .font(.system(size: 34, weight: .bold, design: .rounded))
                            .foregroundStyle(engine.theme.primaryText)
                        Text(engine.deviceName)
                            .font(.system(size: 16, weight: .medium, design: .monospaced))
                            .foregroundStyle(engine.theme.secondaryText)
                    }
                }
                Spacer()
                RangePillBar(engine: engine)
            }
            .padding(.horizontal, 60)
            .padding(.top, 28)

            // Focus-navigable module bar — all 11 modules fit cleanly inside 1920pt safe area
            HStack(spacing: 10) {
                ForEach(OStatModule.allCases) { mod in
                    let active = selectedModule == mod
                    Button {
                        withAnimation(.spring(response: 0.28, dampingFraction: 0.82)) {
                            selectedModule = mod
                        }
                    } label: {
                        HStack(spacing: 6) {
                            Image(systemName: mod.symbol)
                                .font(.system(size: 15, weight: .semibold))
                            Text(mod.rawValue)
                                .font(.system(size: 16, weight: .semibold, design: .rounded))
                                .lineLimit(1)
                                .fixedSize(horizontal: true, vertical: false)
                        }
                        .foregroundStyle(active ? Color.white : engine.theme.primaryText.opacity(0.88))
                        .padding(.horizontal, 14)
                        .padding(.vertical, 9)
                    }
                    .buttonStyle(LiquidGlassFocusButtonStyle(active: active, accent: engine.theme.accent, focusScale: 1.04))
                    .tvGlassFocusClean()
                }
            }
            .padding(.horizontal, 60)
            .padding(.vertical, 4)

            // Read-only live status ticker (non-focusable on tvOS so Down jumps straight to page content)
            LiveTickerStrip(engine: engine, selectedModule: $selectedModule)
                .padding(.horizontal, 48)

            ModuleDetailView(engine: engine, module: selectedModule)
                .padding(.horizontal, 44)
        }
        .preferredColorScheme(engine.theme.isLight ? .light : .dark)
    }
    #endif

    // MARK: Apple Vision Pro Spatial Layout (visionOS Glass + Bottom Ornament)

    #if os(visionOS)
    private var visionOSLayout: some View {
        VStack(spacing: 12) {
            HStack(spacing: 12) {
                Label("OpenStatMenus Spatial", systemImage: "visionpro")
                    .font(.title2.bold())
                Spacer()
                Button {
                    openWindow(id: "spatial-status-bar")
                } label: {
                    Label("Float Bar", systemImage: "menubar.rectangle")
                        .font(.system(size: 13, weight: .semibold))
                        .padding(.horizontal, 12)
                        .padding(.vertical, 7)
                }
                .buttonStyle(.bordered)
                .help("Open a floating macOS-style spatial status bar")

                Button {
                    openWindow(id: "spatial-status-bar")
                    dismissWindow(id: "main-dashboard")
                } label: {
                    Label("Bar Only", systemImage: "arrow.down.right.and.arrow.up.left")
                        .font(.system(size: 13, weight: .semibold))
                        .padding(.horizontal, 12)
                        .padding(.vertical, 7)
                }
                .buttonStyle(.borderedProminent)
                .tint(engine.theme.accent)
                .help("Switch to floating status bar only")

                RangePillBar(engine: engine)
            }
            .padding(.horizontal, 24)
            .padding(.top, 18)

            LiveTickerStrip(engine: engine, selectedModule: $selectedModule)

            ModuleDetailView(engine: engine, module: selectedModule)
        }
        .glassBackgroundEffect()
        .ornament(attachmentAnchor: .scene(.bottom)) {
            HStack(spacing: 8) {
                ForEach(OStatModule.allCases) { mod in
                    let active = selectedModule == mod
                    Button {
                        withAnimation(.spring(response: 0.28, dampingFraction: 0.8)) {
                            selectedModule = mod
                        }
                    } label: {
                        Label(mod.rawValue, systemImage: mod.symbol)
                            .labelStyle(.iconOnly)
                            .font(.system(size: 16, weight: .semibold))
                            .padding(10)
                            .background(Circle().fill(active ? engine.theme.accent : Color.clear))
                    }
                    .buttonStyle(.plain)
                    .help(mod.rawValue)
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .glassBackgroundEffect()
        }
    }
    #endif
    #endif
}

#if os(visionOS)
// MARK: - visionOS Floating Spatial Status Bar (macOS Menu Bar Paradigm in 3D Space)

struct VisionFloatingStatusBarView: View {
    @ObservedObject var engine: OStatEngine
    @Environment(\.openWindow) private var openWindow
    @State private var activeFlyout: OStatModule? = nil
    @State private var now = Date()

    private let clockTimer = Timer.publish(every: 15, on: .main, in: .common).autoconnect()

    private func toggleFlyout(_ module: OStatModule) {
        withAnimation(.spring(response: 0.26, dampingFraction: 0.84)) {
            if activeFlyout == module {
                activeFlyout = nil
            } else {
                activeFlyout = module
            }
        }
    }

    var body: some View {
        let t = engine.theme
        let snap = engine.snapshot
        let cpuPct = snap?.cpu.total_pct ?? 0
        let memPct = snap?.memory.used_pct ?? 0
        let ssdPct = snap?.disks.volumes.first?.used_pct ?? 0
        let rxRate = snap?.network.total_rx_bytes_per_sec ?? 0
        let txRate = snap?.network.total_tx_bytes_per_sec ?? 0

        HStack(spacing: 4) {
            // Overview / Health button
            barSegment(module: .overview) {
                HStack(spacing: 5) {
                    Image(systemName: "square.grid.2x2.fill")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(t.accent)
                    if let score = snap?.insights?.health_score {
                        Text("\(score)")
                            .font(.system(size: 12, weight: .bold, design: .monospaced))
                    }
                }
            }

            barDivider

            // CPU + Live Stacked Mini Histogram (just like macOS menu bar)
            barSegment(module: .cpu) {
                HStack(spacing: 6) {
                    Image(systemName: "cpu")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(t.accent)
                    Text(String(format: "%.0f%%", cpuPct))
                        .font(.system(size: 12.5, weight: .bold, design: .monospaced))
                        .frame(minWidth: 32, alignment: .trailing)
                    miniCpuBars(accent: t.accent, secondary: t.secondary)
                }
            }

            // Memory
            barSegment(module: .memory) {
                HStack(spacing: 5) {
                    Image(systemName: "memorychip")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(Color(red: 0.94, green: 0.42, blue: 0.64))
                    Text(String(format: "%.0f%%", memPct))
                        .font(.system(size: 12.5, weight: .bold, design: .monospaced))
                }
            }

            // Storage
            barSegment(module: .storage) {
                HStack(spacing: 5) {
                    Image(systemName: "internaldrive")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(Color(red: 0.30, green: 0.84, blue: 0.64))
                    Text(String(format: "%.0f%%", ssdPct))
                        .font(.system(size: 12.5, weight: .bold, design: .monospaced))
                }
            }

            // Network + VPN badge
            barSegment(module: .network) {
                HStack(spacing: 5) {
                    Image(systemName: engine.vpnActive ? "lock.shield.fill" : "arrow.up.arrow.down")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(
                            engine.vpnActive
                                ? Color(red: 0.22, green: 0.88, blue: 0.64)
                                : t.accent
                        )
                    VStack(alignment: .trailing, spacing: 0) {
                        Text("↓\(OStatFmt.rate(rxRate))")
                            .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                        Text("↑\(OStatFmt.rate(txRate))")
                            .font(.system(size: 9.5, weight: .semibold, design: .monospaced))
                            .foregroundStyle(.secondary)
                    }
                }
            }

            // Thermal
            barSegment(module: .thermal) {
                HStack(spacing: 4) {
                    Image(systemName: "thermometer.medium")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(thermalTint)
                    Text(engine.thermalLabel)
                        .font(.system(size: 11.5, weight: .semibold, design: .rounded))
                }
            }

            // Battery
            barSegment(module: .power) {
                HStack(spacing: 4) {
                    Image(systemName: engine.nativeBatteryCharging ? "bolt.fill" : "battery.100")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(Color(red: 0.32, green: 0.86, blue: 0.54))
                    Text(String(format: "%.0f%%", engine.nativeBatteryPct))
                        .font(.system(size: 12.5, weight: .bold, design: .monospaced))
                }
            }

            // Weather (when available)
            if engine.weather.available {
                barSegment(module: .weather) {
                    HStack(spacing: 4) {
                        Image(systemName: engine.weather.isDay ? "sun.max.fill" : "moon.fill")
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(Color(red: 0.99, green: 0.82, blue: 0.30))
                        Text(OStatFmt.temp(engine.weather.tempC, fahrenheit: engine.fahrenheit))
                            .font(.system(size: 12, weight: .bold, design: .monospaced))
                    }
                }
            }

            // Clock
            barSegment(module: .time) {
                Text(now, style: .time)
                    .font(.system(size: 12.5, weight: .bold, design: .monospaced))
            }

            barDivider

            // Settings
            barSegment(module: .settings) {
                Image(systemName: "slider.horizontal.3")
                    .font(.system(size: 13, weight: .semibold))
            }

            // Expand to Full Dashboard Window
            Button {
                openWindow(id: "main-dashboard")
            } label: {
                Image(systemName: "macwindow")
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(.primary)
                    .padding(.horizontal, 10)
                    .padding(.vertical, 8)
                    .background(Capsule().fill(Color.white.opacity(0.08)))
            }
            .buttonStyle(.plain)
            .hoverEffect(.highlight)
            .help("Open Full OpenStatMenus Dashboard")
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .glassBackgroundEffect(in: Capsule())
        .preferredColorScheme(t.isLight ? .light : .dark)
        .onReceive(clockTimer) { tick in
            now = tick
        }
        .ornament(
            visibility: activeFlyout != nil ? .visible : .hidden,
            attachmentAnchor: .scene(.bottom),
            contentAlignment: .top
        ) {
            if let mod = activeFlyout {
                VisionFlyoutDetailCard(
                    engine: engine,
                    module: mod,
                    onOpenDashboard: { openWindow(id: "main-dashboard") },
                    onClose: {
                        withAnimation(.spring(response: 0.24, dampingFraction: 0.86)) {
                            activeFlyout = nil
                        }
                    }
                )
            }
        }
    }

    private var thermalTint: Color {
        if engine.thermalFraction >= 0.8 { return Color(red: 0.96, green: 0.34, blue: 0.44) }
        if engine.thermalFraction >= 0.55 { return Color(red: 0.99, green: 0.72, blue: 0.26) }
        return Color(red: 0.34, green: 0.84, blue: 0.60)
    }

    private var barDivider: some View {
        Rectangle()
            .fill(Color.white.opacity(0.18))
            .frame(width: 1, height: 22)
            .padding(.horizontal, 3)
    }

    @ViewBuilder
    private func barSegment<Label: View>(module: OStatModule, @ViewBuilder label: () -> Label) -> some View {
        let isActive = activeFlyout == module
        Button {
            toggleFlyout(module)
        } label: {
            label()
                .foregroundStyle(isActive ? Color.white : Color.primary)
                .padding(.horizontal, 10)
                .padding(.vertical, 7)
                .background(
                    Capsule()
                        .fill(isActive ? engine.theme.accent.opacity(0.85) : Color.clear)
                )
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .hoverEffect(.highlight)
        .help(module.rawValue)
    }

    private func miniCpuBars(accent: Color, secondary: Color) -> some View {
        let samples = Array(engine.cpuHistory.suffix(12))
        return HStack(alignment: .bottom, spacing: 1.5) {
            ForEach(0..<12, id: \.self) { idx in
                let offset = 12 - samples.count
                let pair: (Double, Double) = idx >= offset ? samples[idx - offset] : (0, 0)
                let total = min(100.0, max(0.0, pair.0 + pair.1))
                let sysH = max(0.0, min(18.0, (pair.1 / 100.0) * 18.0))
                let totalH = max(2.0, min(18.0, (total / 100.0) * 18.0))
                let userH = max(0.0, totalH - sysH)
                VStack(spacing: 0) {
                    if userH > 0.2 {
                        Rectangle()
                            .fill(accent)
                            .frame(width: 2.5, height: userH)
                    }
                    if sysH > 0.2 {
                        Rectangle()
                            .fill(secondary)
                            .frame(width: 2.5, height: sysH)
                    }
                }
                .clipShape(RoundedRectangle(cornerRadius: 1))
            }
        }
        .frame(height: 18, alignment: .bottom)
    }
}

private struct VisionFlyoutDetailCard: View {
    @ObservedObject var engine: OStatEngine
    let module: OStatModule
    let onOpenDashboard: () -> Void
    let onClose: () -> Void

    var body: some View {
        VStack(spacing: 0) {
            // macOS-style Liquid Glass Flyout Header
            HStack(spacing: 10) {
                Image(systemName: module.symbol)
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(engine.theme.accent)
                Text(module.rawValue)
                    .font(.system(size: 17, weight: .bold, design: .rounded))
                Spacer()
                RangePillBar(engine: engine)
                Button {
                    onOpenDashboard()
                } label: {
                    Image(systemName: "arrow.up.left.and.arrow.down.right")
                        .font(.system(size: 13, weight: .semibold))
                        .padding(7)
                        .background(Circle().fill(Color.white.opacity(0.10)))
                }
                .buttonStyle(.plain)
                .hoverEffect(.highlight)
                .help("Open Full Dashboard")

                Button {
                    onClose()
                } label: {
                    Image(systemName: "xmark")
                        .font(.system(size: 13, weight: .bold))
                        .padding(7)
                        .background(Circle().fill(Color.white.opacity(0.10)))
                }
                .buttonStyle(.plain)
                .hoverEffect(.highlight)
                .help("Close Flyout")
            }
            .padding(.horizontal, 18)
            .padding(.top, 14)
            .padding(.bottom, 10)

            Divider().opacity(0.25)

            ModuleDetailView(engine: engine, module: module)
                .padding(.top, 6)
        }
        .frame(width: 580, height: 600)
        .glassBackgroundEffect(in: RoundedRectangle(cornerRadius: 28, style: .continuous))
        .padding(.top, 14)
    }
}
#endif
