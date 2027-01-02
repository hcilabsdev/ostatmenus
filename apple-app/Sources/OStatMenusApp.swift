import Combine
import SwiftUI
#if os(iOS)
import WidgetKit
#endif

@main
struct OStatMenusAppleApp: App {
    @StateObject private var engine = OStatEngine()

    var body: some Scene {
        #if os(visionOS)
        WindowGroup(id: "main-dashboard") {
            RootShellView(engine: engine)
        }
        .defaultSize(width: 1220, height: 780)
        .defaultWindowPlacement { _, context in
            if let bar = context.windows.first(where: { $0.id == "spatial-status-bar" }) {
                return WindowPlacement(.leading(bar))
            }
            return WindowPlacement()
        }

        WindowGroup(id: "spatial-status-bar") {
            VisionFloatingStatusBarView(engine: engine)
        }
        .windowStyle(.plain)
        .windowResizability(.contentSize)
        .defaultSize(width: 1020, height: 56)
        .defaultWindowPlacement { _, context in
            if let main = context.windows.first(where: { $0.id == "main-dashboard" }) {
                return WindowPlacement(.trailing(main))
            }
            return WindowPlacement()
        }
        #elseif os(iOS)
        WindowGroup(id: "main-dashboard") {
            RootShellView(engine: engine)
        }

        WindowGroup(id: "ipad-status-bar") {
            IPadFloatingStatusBarView(engine: engine)
        }
        .defaultSize(width: 780, height: 112)
        #else
        WindowGroup {
            RootShellView(engine: engine)
        }
        #endif
    }
}

enum AppleSidebarItem: Hashable {
    case hub(AppleHub)
    case settings
}

struct RootShellView: View {
    @ObservedObject var engine: OStatEngine
    @State private var selectedModule: OStatModule = .overview
    @State private var selectedHub: AppleHub = .overview
    @State private var systemSubTab: Int = 0 // 0 CPU, 1 Memory, 2 Thermal, 3 Power
    @State private var skySubTab: Int = 0    // 0 Weather, 1 Sky & Clocks
    @State private var showSettingsSheet: Bool = false
    @State private var showPeersSheet: Bool = false
    @State private var iPadSidebarSelection: AppleSidebarItem? = .hub(.overview)
    @State private var visionSettingsOpen: Bool = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    #if !os(watchOS)
    @Environment(\.horizontalSizeClass) private var sizeClass
    #endif
    #if os(visionOS) || os(iOS)
    @Environment(\.openWindow) private var openWindow
    @Environment(\.dismissWindow) private var dismissWindow
    #endif
    #if os(iOS)
    @ObservedObject private var pipHud = PipHudManager.shared
    @Environment(\.scenePhase) private var scenePhase
    #endif

    private func navigateTo(hub: AppleHub, subIndex: Int = 0) {
        let perform = {
            selectedHub = hub
            iPadSidebarSelection = .hub(hub)
            visionSettingsOpen = false
            if hub == .system { systemSubTab = subIndex }
            if hub == .sky { skySubTab = subIndex }
        }
        if reduceMotion {
            perform()
        } else {
            withAnimation(.easeOut(duration: 0.22)) { perform() }
        }
    }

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
            GeometryReader { geo in
                if geo.size.height < 260 && UIDevice.current.userInterfaceIdiom == .pad {
                    IPadFloatingStatusBarView(engine: engine)
                } else if sizeClass == .regular && geo.size.width >= 680 {
                    iPadLayout
                } else {
                    iPhoneLayout
                }
            }
            #endif
        }
        .tint(engine.theme.accent)
        .preferredColorScheme(engine.theme.isLight ? .light : .dark)
        #if targetEnvironment(simulator)
        .onAppear {
            let env = ProcessInfo.processInfo.environment
            if let th = env["OSTAT_AUDIT_THEME"]?.lowercased(), !th.isEmpty {
                switch th {
                case "light": engine.theme = .liquidGlassLight
                case "oled": engine.theme = .midnightOled
                case "nord": engine.theme = .nordFrost
                case "sunset": engine.theme = .sunsetGlass
                default: engine.theme = .liquidGlassDark
                }
            }
            if let target = env["OSTAT_AUDIT_MODULE"]?.lowercased(), !target.isEmpty {
                if let matched = OStatModule.allCases.first(where: { $0.rawValue.lowercased().contains(target) }) {
                    selectedModule = matched
                    let routed = AppleHub.route(from: matched)
                    if routed.isSettings {
                        showSettingsSheet = true
                        iPadSidebarSelection = .settings
                        visionSettingsOpen = true
                    } else {
                        selectedHub = routed.hub
                        iPadSidebarSelection = .hub(routed.hub)
                        visionSettingsOpen = false
                        if routed.hub == .system { systemSubTab = routed.subIndex }
                        if routed.hub == .sky { skySubTab = routed.subIndex }
                    }
                }
            }
        }
        #endif
        #if os(iOS)
        .onChange(of: scenePhase) { _, phase in
            if phase == .active {
                engine.resumePeerStreamIfNeeded()
                WidgetCenter.shared.reloadTimelines(ofKind: "OpenStatHomeWidgets")
            } else if phase == .background {
                engine.pausePeerStreamForBackground()
                WidgetCenter.shared.reloadTimelines(ofKind: "OpenStatHomeWidgets")
            }
        }
        #endif
        #if !os(watchOS)
        .sheet(isPresented: $showPeersSheet) {
            PeerDevicesSheetView(engine: engine)
                .preferredColorScheme(engine.theme.isLight ? .light : .dark)
                .tint(engine.theme.accent)
        }
        #endif
        #endif
    }

    #if !os(watchOS)
    // MARK: iPhone Layout — 100% Native SwiftUI TabView (5 Calm Hubs + Native Large Titles + Settings Sheet)

    private var iPhoneLayout: some View {
        TabView(selection: $selectedHub) {
            ForEach(AppleHub.allCases) { hub in
                NavigationStack {
                    AppleHubDetailView(
                        engine: engine,
                        hub: hub,
                        systemSubTab: $systemSubTab,
                        skySubTab: $skySubTab,
                        onNavigate: { targetHub, sub in
                            navigateTo(hub: targetHub, subIndex: sub)
                        }
                    )
                    .background(
                        LinearGradient(
                            colors: engine.theme.bgGradient,
                            startPoint: .topLeading,
                            endPoint: .bottomTrailing
                        )
                        .ignoresSafeArea()
                    )
                    .navigationTitle(hub == .overview ? "OpenStatMenus" : hub.rawValue)
                    #if os(iOS)
                    .navigationBarTitleDisplayMode(.large)
                    .toolbar {
                        ToolbarItem(placement: .topBarLeading) {
                            Button {
                                showPeersSheet = true
                            } label: {
                                HStack(spacing: 6) {
                                    Circle()
                                        .fill(engine.activePeer != nil ? (engine.peerConnected ? Color.green : Color.orange) : engine.theme.accent)
                                        .frame(width: 7, height: 7)
                                    Text(engine.activePeer?.name ?? "This Device")
                                        .font(.caption.weight(.semibold))
                                        .lineLimit(1)
                                    Image(systemName: "chevron.down")
                                        .font(.caption2.weight(.semibold))
                                }
                                .padding(.horizontal, 10)
                                .padding(.vertical, 5)
                                .background(.ultraThinMaterial, in: Capsule())
                            }
                            .accessibilityLabel("Switch Monitored Device")
                        }
                        ToolbarItemGroup(placement: .topBarTrailing) {
                            if engine.isPowerEdition && pipHud.isSupported {
                                Button {
                                    pipHud.toggle(engine: engine)
                                } label: {
                                    Image(systemName: pipHud.isActive ? "pip.exit" : "pip.enter")
                                        .accessibilityLabel(pipHud.isActive ? "Stop PiP HUD" : "Start PiP HUD")
                                }
                            }
                            Button {
                                showSettingsSheet = true
                            } label: {
                                Image(systemName: "gearshape")
                                    .accessibilityLabel("Settings")
                            }
                        }
                    }
                    #endif
                }
                .tabItem {
                    Label(hub.rawValue, systemImage: hub.symbol)
                }
                .tag(hub)
            }
        }
        .sheet(isPresented: $showSettingsSheet) {
            NavigationStack {
                ModuleDetailView(engine: engine, module: .settings)
                    .background(
                        LinearGradient(
                            colors: engine.theme.bgGradient,
                            startPoint: .topLeading,
                            endPoint: .bottomTrailing
                        )
                        .ignoresSafeArea()
                    )
                    .navigationTitle("Settings")
                    #if os(iOS)
                    .navigationBarTitleDisplayMode(.inline)
                    .toolbar {
                        ToolbarItem(placement: .confirmationAction) {
                            Button("Done") { showSettingsSheet = false }
                        }
                    }
                    #endif
            }
            .preferredColorScheme(engine.theme.isLight ? .light : .dark)
            .tint(engine.theme.accent)
        }
    }

    // MARK: iPad Layout — Native NavigationSplitView (Clean 5-Hub Sidebar, Zero Ticker Clutter)

    private var iPadLayout: some View {
        NavigationSplitView {
            List(selection: $iPadSidebarSelection) {
                Section("Device Source") {
                    Button {
                        showPeersSheet = true
                    } label: {
                        HStack {
                            Image(systemName: engine.activePeer == nil ? "ipad" : "desktopcomputer")
                            Text(engine.activePeer?.name ?? "This Device")
                            Spacer()
                            if engine.activePeer != nil {
                                Circle()
                                    .fill(engine.peerConnected ? Color.green : Color.orange)
                                    .frame(width: 8, height: 8)
                            }
                        }
                    }
                }
                Section("Monitors") {
                    ForEach(AppleHub.allCases) { hub in
                        Label(hub.rawValue, systemImage: hub.symbol)
                            .tag(AppleSidebarItem.hub(hub))
                    }
                }
                Section("Preferences") {
                    Label("Settings", systemImage: "gearshape")
                        .tag(AppleSidebarItem.settings)
                }
            }
            .navigationTitle("OpenStatMenus")
        } detail: {
            let activeItem = iPadSidebarSelection ?? .hub(.overview)
            Group {
                switch activeItem {
                case .hub(let hub):
                    AppleHubDetailView(
                        engine: engine,
                        hub: hub,
                        systemSubTab: $systemSubTab,
                        skySubTab: $skySubTab,
                        onNavigate: { targetHub, sub in
                            navigateTo(hub: targetHub, subIndex: sub)
                        }
                    )
                    .navigationTitle(hub == .overview ? "Overview" : hub.rawValue)
                case .settings:
                    ModuleDetailView(engine: engine, module: .settings)
                        .navigationTitle("Settings")
                }
            }
            .background(
                LinearGradient(
                    colors: engine.theme.bgGradient,
                    startPoint: .topLeading,
                    endPoint: .bottomTrailing
                )
                .ignoresSafeArea()
            )
            #if os(iOS)
            .toolbar {
                ToolbarItemGroup(placement: .topBarTrailing) {
                    Button {
                        openWindow(id: "ipad-status-bar")
                    } label: {
                        Label("Float Bar", systemImage: "menubar.rectangle")
                    }
                    .help("Open a compact floating status bar window")

                    if engine.isPowerEdition && pipHud.isSupported {
                        Button {
                            pipHud.toggle(engine: engine)
                        } label: {
                            Label(
                                pipHud.isActive ? "Stop PiP HUD" : "PiP HUD",
                                systemImage: pipHud.isActive ? "pip.exit" : "pip.enter"
                            )
                        }
                        .tint(pipHud.isActive ? engine.theme.accent : nil)
                        .help("Float Always-On-Top telemetry HUD over all apps")
                    }
                }
            }
            #endif
        }
    }

    // MARK: Apple TV 4K Living-Room Layout (10-Foot Left Sidebar Rail + Overscan Safe Area)

    #if os(tvOS)
    private var tvModules: [OStatModule] {
        // Apple TV is AC-powered (no battery), so keep the sidebar clean and focused
        OStatModule.allCases.filter { $0 != .power }
    }

    private var tvOSLayout: some View {
        HStack(alignment: .top, spacing: 36) {
            // Left 10-Foot Navigation Sidebar Rail
            VStack(alignment: .leading, spacing: 20) {
                // Brand Header
                HStack(spacing: 14) {
                    Image(systemName: "appletv.fill")
                        .font(.system(size: 34, weight: .semibold))
                        .foregroundStyle(engine.theme.accent)
                    VStack(alignment: .leading, spacing: 2) {
                        Text("OpenStatMenus")
                            .font(.system(size: 28, weight: .bold, design: .rounded))
                            .foregroundStyle(engine.theme.primaryText)
                            .lineLimit(1)
                            .minimumScaleFactor(0.8)
                        Text(engine.deviceName)
                            .font(.system(size: 16, weight: .regular))
                            .foregroundStyle(engine.theme.secondaryText)
                            .lineLimit(1)
                    }
                }
                .padding(.horizontal, 14)
                .padding(.bottom, 10)

                // Effortless Apple TV+ style borderless vertical sidebar
                ScrollView(.vertical, showsIndicators: false) {
                    VStack(spacing: 6) {
                        ForEach(tvModules) { mod in
                            let active = selectedModule == mod
                            Button {
                                withAnimation(.easeOut(duration: 0.22)) {
                                    selectedModule = mod
                                }
                            } label: {
                                HStack(spacing: 16) {
                                    Image(systemName: mod.symbol)
                                        .font(.system(size: 21, weight: .medium))
                                        .foregroundStyle(active ? engine.theme.primaryText : engine.theme.secondaryText)
                                        .frame(width: 28, alignment: .center)
                                    Text(mod.rawValue)
                                        .font(.system(size: 22, weight: active ? .semibold : .regular))
                                        .lineLimit(1)
                                    Spacer()
                                }
                                .foregroundStyle(active ? engine.theme.primaryText : engine.theme.primaryText.opacity(0.76))
                                .padding(.horizontal, 18)
                                .padding(.vertical, 14)
                                .frame(maxWidth: .infinity, alignment: .leading)
                            }
                            .buttonStyle(LiquidGlassFocusButtonStyle(active: active, accent: engine.theme.accent, cornerRadius: 16, focusScale: 1.02, borderlessInactive: true))
                            .tvGlassFocusClean()
                        }
                    }
                    .padding(.vertical, 4)
                    .padding(.horizontal, 4)
                }
            }
            .frame(width: 310)
            .focusSection()

            // Right Main Content Stage
            VStack(alignment: .leading, spacing: 20) {
                HStack(alignment: .center, spacing: 20) {
                    Text(selectedModule.rawValue)
                        .font(.system(size: 40, weight: .semibold))
                        .foregroundStyle(engine.theme.primaryText)
                        .lineLimit(1)
                    Spacer()
                    RangePillBar(engine: engine)
                }
                .frame(maxWidth: .infinity)
                .focusSection()

                ModuleDetailView(
                    engine: engine,
                    module: selectedModule,
                    onSelectModule: { mod in
                        withAnimation(.spring(response: 0.25, dampingFraction: 0.85)) {
                            selectedModule = mod
                        }
                    }
                )
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .focusSection()
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .padding(.horizontal, 68)
        .padding(.vertical, 36)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .preferredColorScheme(engine.theme.isLight ? .light : .dark)
    }

    private func tvGlanceChip(_ title: String, _ value: String, _ tint: Color) -> some View {
        HStack(spacing: 6) {
            Circle().fill(tint).frame(width: 8, height: 8)
            Text(title)
                .font(.system(size: 14, weight: .bold))
                .foregroundStyle(engine.theme.secondaryText)
            Spacer(minLength: 2)
            Text(value)
                .font(.system(size: 16, weight: .bold, design: .monospaced))
                .foregroundStyle(engine.theme.primaryText)
                .lineLimit(1)
                .minimumScaleFactor(0.75)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 9)
        .background(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .fill(engine.theme.surfaceWell)
        )
    }
    #endif

    // MARK: Apple Vision Pro Spatial Layout (visionOS Glass + Bottom Ornament)

    #if os(visionOS)
    private func visionShortLabel(_ mod: OStatModule) -> String {
        switch mod {
        case .overview: return "Overview"
        case .cpu: return "CPU"
        case .memory: return "Memory"
        case .storage: return "Storage"
        case .network: return "Network"
        case .thermal: return "Thermal"
        case .power: return "Power"
        case .weather: return "Weather"
        case .astronomy: return "Astro"
        case .time: return "Time"
        case .settings: return "Settings"
        }
    }

    private var visionOSLayout: some View {
        VStack(spacing: 14) {
            HStack(spacing: 14) {
                HStack(spacing: 10) {
                    Image(systemName: "visionpro")
                        .font(.system(size: 20, weight: .semibold))
                        .foregroundStyle(engine.theme.accent)
                    Text(visionSettingsOpen ? "Settings" : (selectedHub == .overview ? "OpenStatMenus" : selectedHub.rawValue))
                        .font(.system(size: 24, weight: .semibold))
                }
                Spacer()
                Button {
                    if engine.isSpatialBarOpen {
                        dismissWindow(id: "spatial-status-bar")
                    } else {
                        openWindow(id: "spatial-status-bar")
                    }
                } label: {
                    Label(engine.isSpatialBarOpen ? "Hide Bar" : "Float Bar", systemImage: "menubar.rectangle")
                        .font(.system(size: 13, weight: .semibold, design: .rounded))
                        .foregroundStyle(Color.white)
                        .padding(.horizontal, 14)
                        .frame(minHeight: 38)
                        .background(
                            Capsule().fill(engine.isSpatialBarOpen ? engine.theme.accent : Color.black.opacity(0.26))
                        )
                }
                .buttonStyle(.plain)
                .hoverEffect(.highlight)
                .help("Toggle the floating spatial status bar")

                Button {
                    if !engine.isSpatialBarOpen {
                        openWindow(id: "spatial-status-bar")
                    }
                    dismissWindow(id: "main-dashboard")
                } label: {
                    Label("Bar Only", systemImage: "arrow.down.right.and.arrow.up.left")
                        .font(.system(size: 13, weight: .semibold, design: .rounded))
                        .foregroundStyle(Color.white)
                        .padding(.horizontal, 14)
                        .frame(minHeight: 38)
                        .background(
                            Capsule().fill(Color.black.opacity(0.26))
                        )
                }
                .buttonStyle(.plain)
                .hoverEffect(.highlight)
                .help("Switch to floating status bar only")

                RangePillBar(engine: engine)
                    .frame(maxWidth: 280)
            }
            .padding(.horizontal, 26)
            .padding(.top, 20)

            Group {
                if visionSettingsOpen {
                    ModuleDetailView(engine: engine, module: .settings)
                } else {
                    AppleHubDetailView(
                        engine: engine,
                        hub: selectedHub,
                        systemSubTab: $systemSubTab,
                        skySubTab: $skySubTab,
                        onNavigate: { targetHub, sub in
                            navigateTo(hub: targetHub, subIndex: sub)
                        }
                    )
                }
            }
            .padding(.horizontal, 12)
            .padding(.bottom, 34)
        }
        .glassBackgroundEffect()
        .ornament(attachmentAnchor: .scene(.bottom)) {
            HStack(spacing: 8) {
                ForEach(AppleHub.allCases) { hub in
                    let active = !visionSettingsOpen && selectedHub == hub
                    Button {
                        navigateTo(hub: hub)
                    } label: {
                        HStack(spacing: 8) {
                            Image(systemName: hub.symbol)
                                .font(.system(size: 16, weight: .semibold))
                            Text(hub.rawValue)
                                .font(.system(size: 15, weight: active ? .bold : .semibold, design: .rounded))
                                .lineLimit(1)
                        }
                        .foregroundStyle(active ? Color.white : Color.primary)
                        .padding(.horizontal, 16)
                        .frame(minHeight: 48)
                        .background(
                            Capsule().fill(active ? engine.theme.accent : Color.clear)
                        )
                    }
                    .buttonStyle(.plain)
                    .hoverEffect(.highlight)
                }
                Divider().frame(height: 24).padding(.horizontal, 4)
                Button {
                    if reduceMotion {
                        visionSettingsOpen = true
                    } else {
                        withAnimation(.easeOut(duration: 0.22)) { visionSettingsOpen = true }
                    }
                } label: {
                    HStack(spacing: 8) {
                        Image(systemName: "gearshape")
                            .font(.system(size: 16, weight: .semibold))
                        Text("Settings")
                            .font(.system(size: 15, weight: visionSettingsOpen ? .bold : .semibold, design: .rounded))
                            .lineLimit(1)
                    }
                    .foregroundStyle(visionSettingsOpen ? Color.white : Color.primary)
                    .padding(.horizontal, 16)
                    .frame(minHeight: 48)
                    .background(
                        Capsule().fill(visionSettingsOpen ? engine.theme.accent : Color.clear)
                    )
                }
                .buttonStyle(.plain)
                .hoverEffect(.highlight)
            }
            .padding(.horizontal, 12)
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

        VStack(spacing: 14) {
            HStack(spacing: 2) {
                // Overview / Health button (fixed width -> zero jitter)
                barSegment(module: .overview) {
                    HStack(spacing: 5) {
                        Image(systemName: "square.grid.2x2.fill")
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(t.accent)
                        Text(snap?.insights.map { "\($0.health_score)" } ?? "--")
                            .font(.system(size: 12, weight: .bold, design: .monospaced))
                            .monospacedDigit()
                            .lineLimit(1)
                            .frame(width: 26, alignment: .trailing)
                    }
                }

                barDivider

                // CPU + Live Stacked Mini Histogram (fixed widths -> zero overlap)
                barSegment(module: .cpu) {
                    HStack(spacing: 6) {
                        Image(systemName: "cpu")
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(t.accent)
                        Text(String(format: "%.0f%%", cpuPct))
                            .font(.system(size: 12.5, weight: .bold, design: .monospaced))
                            .monospacedDigit()
                            .lineLimit(1)
                            .frame(width: 34, alignment: .trailing)
                        miniCpuBars(accent: t.accent, secondary: t.secondary)
                            .frame(width: 48, height: 18, alignment: .bottom)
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
                            .monospacedDigit()
                            .lineLimit(1)
                            .frame(width: 34, alignment: .trailing)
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
                            .monospacedDigit()
                            .lineLimit(1)
                            .frame(width: 34, alignment: .trailing)
                    }
                }

                // Network + VPN badge (fixed width so KB/s <-> MB/s never shifts the bar!)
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
                                .monospacedDigit()
                                .lineLimit(1)
                                .minimumScaleFactor(0.8)
                            Text("↑\(OStatFmt.rate(txRate))")
                                .font(.system(size: 9.5, weight: .semibold, design: .monospaced))
                                .monospacedDigit()
                                .foregroundStyle(.secondary)
                                .lineLimit(1)
                                .minimumScaleFactor(0.8)
                        }
                        .frame(width: 68, alignment: .trailing)
                    }
                }

                // Thermal (fixed width so Nominal/Serious/Critical never shifts the bar)
                barSegment(module: .thermal) {
                    HStack(spacing: 4) {
                        Image(systemName: "thermometer.medium")
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(thermalTint)
                        Text(engine.thermalLabel)
                            .font(.system(size: 11.5, weight: .semibold, design: .rounded))
                            .lineLimit(1)
                            .frame(width: 54, alignment: .leading)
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
                            .monospacedDigit()
                            .lineLimit(1)
                            .frame(width: 38, alignment: .trailing)
                    }
                }

                // Weather (always reserved with fixed width so startup never shifts or overlaps icons!)
                barSegment(module: .weather) {
                    HStack(spacing: 4) {
                        Image(systemName: engine.weather.isDay ? "sun.max.fill" : "moon.fill")
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(Color(red: 0.99, green: 0.82, blue: 0.30))
                        Text(engine.weather.available ? OStatFmt.temp(engine.weather.tempC, fahrenheit: engine.fahrenheit) : "--°")
                            .font(.system(size: 12, weight: .bold, design: .monospaced))
                            .monospacedDigit()
                            .lineLimit(1)
                            .frame(width: 36, alignment: .trailing)
                    }
                }

                // Clock (fixed width)
                barSegment(module: .time) {
                    Text(now, style: .time)
                        .font(.system(size: 12.5, weight: .bold, design: .monospaced))
                        .monospacedDigit()
                        .lineLimit(1)
                        .frame(width: 68, alignment: .center)
                }

                barDivider

                // Settings
                barSegment(module: .settings) {
                    Image(systemName: "slider.horizontal.3")
                        .font(.system(size: 13, weight: .semibold))
                }

                // Expand to Full Dashboard Window (opens cleanly to the side!)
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
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .frame(width: 1020, height: 54)
            .glassBackgroundEffect(in: Capsule())

            if let mod = activeFlyout {
                VisionFlyoutDetailCard(
                    engine: engine,
                    module: mod,
                    onSelectModule: { target in
                        withAnimation(.spring(response: 0.26, dampingFraction: 0.84)) {
                            activeFlyout = target
                        }
                    },
                    onOpenDashboard: {
                        activeFlyout = nil
                        openWindow(id: "main-dashboard")
                    },
                    onClose: {
                        withAnimation(.spring(response: 0.24, dampingFraction: 0.86)) {
                            activeFlyout = nil
                        }
                    }
                )
                .transition(.opacity.combined(with: .scale(scale: 0.97, anchor: .top)))
            }
        }
        .preferredColorScheme(t.isLight ? .light : .dark)
        .onAppear {
            engine.isSpatialBarOpen = true
        }
        .onDisappear {
            engine.isSpatialBarOpen = false
        }
        .onReceive(clockTimer) { tick in
            now = tick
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
    let onSelectModule: (OStatModule) -> Void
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
            .padding(.horizontal, 20)
            .padding(.top, 14)
            .padding(.bottom, 10)

            Divider().opacity(0.25)

            ModuleDetailView(engine: engine, module: module, onSelectModule: onSelectModule)
                .padding(.top, 6)
                .padding(.bottom, 10)
        }
        .frame(width: 1120, height: 660)
        .glassBackgroundEffect(in: RoundedRectangle(cornerRadius: 28, style: .continuous))
    }
}
#endif

#if os(iOS)
// MARK: - iPadOS Floating Status Bar Window (Stage Manager / Windowed Apps / Slide Over)

struct IPadFloatingStatusBarView: View {
    @ObservedObject var engine: OStatEngine
    @ObservedObject private var pipHud = PipHudManager.shared
    @Environment(\.openWindow) private var openWindow
    @State private var activeFlyout: OStatModule? = nil
    @State private var sheetFlyout: OStatModule? = nil
    @State private var now = Date()

    private let clockTimer = Timer.publish(every: 15, on: .main, in: .common).autoconnect()

    private func selectSegment(_ module: OStatModule, compactHeight: Bool) {
        if compactHeight {
            sheetFlyout = (sheetFlyout == module) ? nil : module
        } else {
            withAnimation(.spring(response: 0.25, dampingFraction: 0.85)) {
                activeFlyout = (activeFlyout == module) ? nil : module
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

        GeometryReader { geo in
            let isCompactStrip = geo.size.height < 280

            VStack(spacing: 8) {
                ScrollView(.horizontal, showsIndicators: false) {
        HStack(spacing: 4) {
                        ipadSegment(module: .overview, compactHeight: isCompactStrip) {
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

                        ipadDivider

                        // CPU + Live 12-bar stacked histogram
                        ipadSegment(module: .cpu, compactHeight: isCompactStrip) {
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
                        ipadSegment(module: .memory, compactHeight: isCompactStrip) {
                            HStack(spacing: 5) {
                                Image(systemName: "memorychip")
                                    .font(.system(size: 12, weight: .semibold))
                                    .foregroundStyle(Color(red: 0.94, green: 0.42, blue: 0.64))
                                Text(String(format: "%.0f%%", memPct))
                                    .font(.system(size: 12.5, weight: .bold, design: .monospaced))
                            }
                        }

                        // Storage
                        ipadSegment(module: .storage, compactHeight: isCompactStrip) {
                            HStack(spacing: 5) {
                                Image(systemName: "internaldrive")
                                    .font(.system(size: 12, weight: .semibold))
                                    .foregroundStyle(Color(red: 0.30, green: 0.84, blue: 0.64))
                                Text(String(format: "%.0f%%", ssdPct))
                                    .font(.system(size: 12.5, weight: .bold, design: .monospaced))
                            }
                        }

                        // Network + VPN
                        ipadSegment(module: .network, compactHeight: isCompactStrip) {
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
                                        .foregroundStyle(t.secondaryText)
                                }
                            }
                        }

                        // Thermal
                        ipadSegment(module: .thermal, compactHeight: isCompactStrip) {
        HStack(spacing: 4) {
                                Image(systemName: "thermometer.medium")
                                    .font(.system(size: 12, weight: .semibold))
                                    .foregroundStyle(thermalTint)
                                Text(engine.thermalLabel)
                                    .font(.system(size: 11.5, weight: .semibold, design: .rounded))
                            }
                        }

                        // Battery
                        ipadSegment(module: .power, compactHeight: isCompactStrip) {
        HStack(spacing: 4) {
                                Image(systemName: engine.nativeBatteryCharging ? "bolt.fill" : "battery.100")
                                    .font(.system(size: 12, weight: .semibold))
                                    .foregroundStyle(Color(red: 0.32, green: 0.86, blue: 0.54))
                                Text(String(format: "%.0f%%", engine.nativeBatteryPct))
                                    .font(.system(size: 12.5, weight: .bold, design: .monospaced))
                            }
                        }

                        // Weather
                        if engine.weather.available {
                            ipadSegment(module: .weather, compactHeight: isCompactStrip) {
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
                        ipadSegment(module: .time, compactHeight: isCompactStrip) {
                            Text(now, style: .time)
                                .font(.system(size: 12.5, weight: .bold, design: .monospaced))
                        }

                        ipadDivider

                        // Always-On-Top PiP HUD toggle (Power Edition)
                        if engine.isPowerEdition && pipHud.isSupported {
                            Button {
                                pipHud.toggle(engine: engine)
                            } label: {
        HStack(spacing: 4) {
                                    Image(systemName: pipHud.isActive ? "pip.exit" : "pip.enter")
                                        .font(.system(size: 12.5, weight: .semibold))
                                    Text(pipHud.isActive ? "PiP On" : "PiP")
                                        .font(.system(size: 11.5, weight: .bold))
                                        .lineLimit(1)
                                        .fixedSize(horizontal: true, vertical: false)
                                }
                                .foregroundStyle(pipHud.isActive ? Color.white : t.accent)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 7)
                                .background(
                                    Capsule().fill(pipHud.isActive ? t.accent : Color.white.opacity(0.08))
                                )
                            }
                            .buttonStyle(.plain)
                        }

                        // Expand Full Dashboard Window
                        Button {
                            openWindow(id: "main-dashboard")
                        } label: {
                            Image(systemName: "macwindow")
                                .font(.system(size: 13, weight: .semibold))
                                .foregroundStyle(t.primaryText)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 7)
                                .background(Capsule().fill(Color.white.opacity(0.08)))
                        }
                        .buttonStyle(.plain)
                    }
                    .padding(.horizontal, 10)
                    .padding(.vertical, 7)
                }
                .background(
                    Capsule(style: .continuous)
                        .fill(.ultraThinMaterial)
                        .overlay(Capsule().strokeBorder(t.cardBorder, lineWidth: 1))
                )
                .padding(.horizontal, 10)
                .padding(.top, 8)

                // Inline macOS-style Detail Flyout when window has vertical room
                if !isCompactStrip, let mod = activeFlyout {
                    VStack(spacing: 0) {
                        HStack(spacing: 10) {
                            Image(systemName: mod.symbol)
                                .font(.system(size: 15, weight: .semibold))
                                .foregroundStyle(t.accent)
                            Text(mod.rawValue)
                                .font(.system(size: 16, weight: .bold, design: .rounded))
                                .foregroundStyle(t.primaryText)
                            Spacer()
                            RangePillBar(engine: engine)
                            Button {
                                withAnimation(.spring(response: 0.22, dampingFraction: 0.85)) {
                                    activeFlyout = nil
                                }
                            } label: {
                                Image(systemName: "xmark")
                                    .font(.system(size: 12, weight: .bold))
                                    .foregroundStyle(t.primaryText)
                                    .padding(7)
                                    .background(Circle().fill(Color.white.opacity(0.10)))
                            }
                            .buttonStyle(.plain)
                        }
                        .padding(.horizontal, 16)
                        .padding(.vertical, 10)

                        Divider().opacity(0.22)

                        ModuleDetailView(engine: engine, module: mod)
                    }
                    .background(
                        RoundedRectangle(cornerRadius: 22, style: .continuous)
                            .fill(.ultraThinMaterial)
                            .overlay(
                                RoundedRectangle(cornerRadius: 22, style: .continuous)
                                    .strokeBorder(t.cardBorder, lineWidth: 1)
                            )
                    )
                    .padding(.horizontal, 10)
                    .padding(.bottom, 10)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            .background(
                LinearGradient(colors: t.bgGradient, startPoint: .topLeading, endPoint: .bottomTrailing)
                    .ignoresSafeArea()
            )
            .sheet(item: $sheetFlyout) { mod in
                NavigationStack {
                    ModuleDetailView(engine: engine, module: mod)
                        .background(
                            LinearGradient(colors: t.bgGradient, startPoint: .topLeading, endPoint: .bottomTrailing)
                                .ignoresSafeArea()
                        )
                        .navigationTitle(mod.rawValue)
                        .navigationBarTitleDisplayMode(.inline)
                        .toolbar {
                            ToolbarItem(placement: .topBarLeading) {
                                RangePillBar(engine: engine)
                            }
                            ToolbarItem(placement: .topBarTrailing) {
                                Button("Done") { sheetFlyout = nil }
                            }
                        }
                }
                .presentationDetents([.medium, .large])
                .presentationDragIndicator(.visible)
                .preferredColorScheme(t.isLight ? .light : .dark)
            }
        }
        .preferredColorScheme(t.isLight ? .light : .dark)
        .onReceive(clockTimer) { tick in
            now = tick
        }
    }

    private var thermalTint: Color {
        if engine.thermalFraction >= 0.8 { return Color(red: 0.96, green: 0.34, blue: 0.44) }
        if engine.thermalFraction >= 0.55 { return Color(red: 0.99, green: 0.72, blue: 0.26) }
        return Color(red: 0.34, green: 0.84, blue: 0.60)
    }

    private var ipadDivider: some View {
        Rectangle()
            .fill(Color.white.opacity(0.18))
            .frame(width: 1, height: 20)
            .padding(.horizontal, 2)
    }

    @ViewBuilder
    private func ipadSegment<Label: View>(
        module: OStatModule,
        compactHeight: Bool,
        @ViewBuilder label: () -> Label
    ) -> some View {
        let isActive = compactHeight ? (sheetFlyout == module) : (activeFlyout == module)
        Button {
            selectSegment(module, compactHeight: compactHeight)
        } label: {
            label()
                .foregroundStyle(isActive ? Color.white : engine.theme.primaryText)
                .padding(.horizontal, 9)
                .padding(.vertical, 6)
                .background(
                    Capsule()
                        .fill(isActive ? engine.theme.accent.opacity(0.9) : Color.clear)
                )
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
    }

    private func miniCpuBars(accent: Color, secondary: Color) -> some View {
        let samples = Array(engine.cpuHistory.suffix(12))
        return HStack(alignment: .bottom, spacing: 1.5) {
            ForEach(0..<12, id: \.self) { idx in
                let offset = 12 - samples.count
                let pair: (Double, Double) = idx >= offset ? samples[idx - offset] : (0, 0)
                let total = min(100.0, max(0.0, pair.0 + pair.1))
                let sysH = max(0.0, min(16.0, (pair.1 / 100.0) * 16.0))
                let totalH = max(2.0, min(16.0, (total / 100.0) * 16.0))
                let userH = max(0.0, totalH - sysH)
                VStack(spacing: 0) {
                    if userH > 0.2 {
                        Rectangle().fill(accent).frame(width: 2.5, height: userH)
                    }
                    if sysH > 0.2 {
                        Rectangle().fill(secondary).frame(width: 2.5, height: sysH)
                    }
                }
                .clipShape(RoundedRectangle(cornerRadius: 1))
            }
        }
        .frame(height: 16, alignment: .bottom)
    }
}
#endif

#if !os(watchOS)
/// Liquid Glass Device Switcher & Peer Pairing Sheet (Bonjour `_ostatmenus._tcp` + Tailscale/Manual IP).
struct PeerDevicesSheetView: View {
    @ObservedObject var engine: OStatEngine
    @Environment(\.dismiss) private var dismiss

    @State private var manualHost: String = ""
    @State private var manualPort: String = "47821"
    @State private var pinInput: String = ""
    @State private var selectedDiscovered: DiscoveredBonjourPeer? = nil
    @State private var statusMessage: String? = nil

    var body: some View {
        NavigationStack {
            List {
                Section {
                    Toggle(isOn: Binding(
                        get: { engine.isSharingLocalPeer },
                        set: { engine.setLocalPeerSharing($0) }
                    )) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Share This Device")
                                .font(.headline)
                            Text(engine.isSharingLocalPeer
                                 ? "Advertising _ostatmenus._tcp · \(engine.localPeerHostHint):\(engine.localPeerPort) · \(engine.localPeerConnectedClients) live"
                                 : "Allow your Mac, iPad, TV & other devices to view this device while open")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                    }
                    if engine.isSharingLocalPeer {
                        if let pin = engine.localPeerPin {
                            HStack {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text("Pairing PIN (valid \(engine.localPeerPinTtl)s)")
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                    Text(pin)
                                        .font(.title2.bold().monospacedDigit())
                                        .foregroundStyle(Color.green)
                                }
                                Spacer()
                                Button("New PIN") {
                                    engine.startLocalPeerPairing()
                                }
                                .buttonStyle(.bordered)
                            }
                        } else {
                            Button {
                                engine.startLocalPeerPairing()
                            } label: {
                                Label("Generate 6-Digit Pairing PIN", systemImage: "key.fill")
                            }
                        }
                    }
                } header: {
                    Text("Host Mode (Read-Only E2EE)")
                }

                Section("Active Device") {
                    Button {
                        engine.selectPeer(nil)
                        dismiss()
                    } label: {
                        HStack {
                            Image(systemName: "iphone")
                                .foregroundStyle(engine.theme.accent)
                            VStack(alignment: .leading, spacing: 2) {
                                Text("This Device")
                                    .font(.headline)
                                Text("Local real-time telemetry")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                            Spacer()
                            if engine.activePeer == nil {
                                Image(systemName: "checkmark.circle.fill")
                                    .foregroundStyle(engine.theme.accent)
                            }
                        }
                    }
                }

                if !engine.pairedPeers.isEmpty {
                    Section("Paired Devices (Read-Only E2EE)") {
                        ForEach(engine.pairedPeers) { peer in
                            HStack {
                                Button {
                                    engine.selectPeer(peer)
                                    dismiss()
                                } label: {
                                    HStack {
                                        Image(systemName: peer.os == "macos" ? "desktopcomputer" : "server.rack")
                                            .foregroundStyle(engine.theme.accent)
                                        VStack(alignment: .leading, spacing: 2) {
                                            Text(peer.name)
                                                .font(.headline)
                                            Text("\(peer.last_host):\(peer.last_port) · \(peer.os.uppercased())/\(peer.arch)")
                                                .font(.caption)
                                                .foregroundStyle(.secondary)
                                        }
                                        Spacer()
                                        if engine.activePeer?.id == peer.id {
                                            HStack(spacing: 4) {
                                                Circle()
                                                    .fill(engine.peerConnected ? Color.green : Color.orange)
                                                    .frame(width: 8, height: 8)
                                                Text(engine.peerConnected ? "\(engine.peerLatencyMs)ms" : "Connecting")
                                                    .font(.caption.monospacedDigit())
                                                    .foregroundStyle(.secondary)
                                            }
                                        }
                                    }
                                }
                                Button(role: .destructive) {
                                    engine.revokePeer(peer)
                                } label: {
                                    Image(systemName: "trash")
                                }
                                .buttonStyle(.borderless)
                            }
                        }
                    }
                }

                Section {
                    if engine.discoveredPeers.isEmpty {
                        HStack(spacing: 10) {
                            ProgressView()
                            Text("Scanning Bonjour (_ostatmenus._tcp)…")
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                        }
                    } else {
                        ForEach(engine.discoveredPeers) { peer in
                            Button {
                                selectedDiscovered = peer
                                manualHost = peer.host
                                manualPort = "\(peer.port)"
                                statusMessage = "Enter the 6-digit PIN shown on \(peer.name)"
                            } label: {
                                HStack {
                                    Image(systemName: "bonjour")
                                        .foregroundStyle(engine.theme.accent)
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(peer.name)
                                            .font(.headline)
                                        Text("\(peer.host):\(peer.port) · \(peer.os.uppercased())")
                                            .font(.caption)
                                            .foregroundStyle(.secondary)
                                    }
                                    Spacer()
                                    Text("Pair")
                                        .font(.caption.weight(.semibold))
                                        .padding(.horizontal, 10)
                                        .padding(.vertical, 4)
                                        .background(engine.theme.accent.opacity(0.18), in: Capsule())
                                }
                            }
                        }
                    }
                } header: {
                    Text("Discovered on Local Network")
                }

                Section("Pair via PIN (LAN or Tailscale IP)") {
                    TextField("Host or Tailscale IP (e.g. 192.168.1.50)", text: $manualHost)
                        #if os(iOS)
                        .keyboardType(.URL)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        #endif
                    TextField("Port (default 47821)", text: $manualPort)
                        #if os(iOS)
                        .keyboardType(.numberPad)
                        #endif
                    TextField("6-Digit Pairing PIN", text: $pinInput)
                        #if os(iOS)
                        .keyboardType(.numberPad)
                        #endif
                    if let msg = statusMessage ?? engine.peerError {
                        Text(msg)
                            .font(.caption)
                            .foregroundStyle(engine.peerError != nil ? .red : .secondary)
                    }
                    Button {
                        let p = UInt16(manualPort.trimmingCharacters(in: .whitespaces)) ?? 47821
                        statusMessage = nil
                        engine.pairPeer(host: manualHost, port: p, pin: pinInput) { peer, err in
                            if peer != nil {
                                dismiss()
                            } else if let err {
                                statusMessage = err
                            }
                        }
                    } label: {
                        HStack {
                            Spacer()
                            if engine.isPairingPeer {
                                ProgressView()
                            } else {
                                Text("Pair & Connect")
                                    .fontWeight(.semibold)
                            }
                            Spacer()
                        }
                    }
                    .disabled(engine.isPairingPeer || manualHost.trimmingCharacters(in: .whitespaces).isEmpty || pinInput.trimmingCharacters(in: .whitespaces).count != 6)
                }
            }
            .navigationTitle("Devices & Peers")
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
            .onAppear {
                engine.refreshPairedPeers()
                engine.startBonjourPeerDiscovery()
            }
            .onDisappear {
                engine.stopBonjourPeerDiscovery()
            }
        }
    }
}
#endif
