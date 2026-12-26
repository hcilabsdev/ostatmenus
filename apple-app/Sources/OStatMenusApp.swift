import SwiftUI

@main
struct OStatMenusAppleApp: App {
    @StateObject private var engine = OStatEngine()

    var body: some Scene {
        WindowGroup {
            RootShellView(engine: engine)
        }
        #if os(visionOS)
        .defaultSize(width: 1040, height: 680)
        #endif
    }
}

struct RootShellView: View {
    @ObservedObject var engine: OStatEngine
    @State private var selectedModule: OStatModule = .overview
    #if !os(watchOS)
    @Environment(\.horizontalSizeClass) private var sizeClass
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
            HStack {
                Label("OpenStatMenus Spatial", systemImage: "visionpro")
                    .font(.title2.bold())
                Spacer()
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
