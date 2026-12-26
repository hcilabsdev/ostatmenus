import SwiftUI
#if os(watchOS)
import WidgetKit
#endif

#if os(watchOS)
struct WatchDashboardView: View {
    @ObservedObject var engine: OStatEngine
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        let t = engine.theme
        TabView {
            // Page 1: Hero Triple Concentric Telemetry Rings (CPU · MEM · BAT)
            watchVitalsPage
                .containerBackground(
                    LinearGradient(colors: t.bgGradient, startPoint: .top, endPoint: .bottom),
                    for: .tabView
                )

            // Page 2: System Health Score & Live Insights
            watchInsightsPage
                .containerBackground(
                    LinearGradient(colors: t.bgGradient, startPoint: .top, endPoint: .bottom),
                    for: .tabView
                )

            // Page 2: CPU Live Stacked Histogram + Cores
            watchCpuPage
                .containerBackground(
                    LinearGradient(colors: t.bgGradient, startPoint: .top, endPoint: .bottom),
                    for: .tabView
                )

            // Page 3: Memory Pressure & Watch Storage
            watchMemoryStoragePage
                .containerBackground(
                    LinearGradient(colors: t.bgGradient, startPoint: .top, endPoint: .bottom),
                    for: .tabView
                )

            // Page 4: Power, Thermal & Network
            watchPowerNetworkPage
                .containerBackground(
                    LinearGradient(colors: t.bgGradient, startPoint: .top, endPoint: .bottom),
                    for: .tabView
                )

            // Page 5: Network Analyzer Glance (Gateway, DNS, Boot RX/TX, 1-Tap Ping)
            watchNetAnalyzerPage
                .containerBackground(
                    LinearGradient(colors: t.bgGradient, startPoint: .top, endPoint: .bottom),
                    for: .tabView
                )

            // Page 6: Weather & Astronomy Moon Disc
            watchWeatherSkyPage
                .containerBackground(
                    LinearGradient(colors: t.bgGradient, startPoint: .top, endPoint: .bottom),
                    for: .tabView
                )

            // Page 6: Liquid Glass Themes & Units
            watchSettingsPage
                .containerBackground(
                    LinearGradient(colors: t.bgGradient, startPoint: .top, endPoint: .bottom),
                    for: .tabView
                )
        }
        .tabViewStyle(.verticalPage)
        .preferredColorScheme(t.isLight ? .light : .dark)
        .onAppear {
            WidgetCenter.shared.reloadTimelines(ofKind: "OpenStatOverviewRingsWidget")
        }
        .onChange(of: scenePhase) { _, phase in
            if phase == .active || phase == .background {
                WidgetCenter.shared.reloadTimelines(ofKind: "OpenStatOverviewRingsWidget")
            }
        }
    }

    // MARK: Page 1 — Hero Triple Concentric Telemetry Rings

    private var watchVitalsPage: some View {
        let t = engine.theme
        let cpuPct = engine.snapshot?.cpu.total_pct ?? 0
        let memPct = engine.snapshot?.memory.used_pct ?? 0
        let batPct = engine.nativeBatteryPct

        return VStack(spacing: 8) {
            HStack {
                Text("OpenStatMenus")
                    .font(.system(size: 13, weight: .bold, design: .rounded))
                    .foregroundStyle(t.accent)
                Spacer()
                if engine.vpnActive {
                    Text("🔒 VPN")
                        .font(.system(size: 9.5, weight: .heavy, design: .monospaced))
                        .padding(.horizontal, 5).padding(.vertical, 1.5)
                        .background(Capsule().fill(Color(red: 0.22, green: 0.86, blue: 0.64).opacity(0.28)))
                        .foregroundStyle(Color(red: 0.22, green: 0.88, blue: 0.64))
                } else {
                    Text(engine.thermalLabel)
                        .font(.system(size: 10, weight: .semibold, design: .monospaced))
                        .foregroundStyle(Color(red: 0.32, green: 0.86, blue: 0.54))
                }
            }
            .padding(.horizontal, 6)

            ZStack {
                // Outer Ring: CPU (Sapphire -> Rose)
                watchRing(
                    fraction: cpuPct / 100.0,
                    size: 118,
                    lineWidth: 10,
                    gradient: [t.accent, Color(red: 0.61, green: 0.42, blue: 1.0), t.secondary]
                )
                // Middle Ring: Memory (Rose-Pink)
                watchRing(
                    fraction: memPct / 100.0,
                    size: 92,
                    lineWidth: 9,
                    gradient: [t.secondary, Color(red: 0.99, green: 0.72, blue: 0.30)]
                )
                // Inner Ring: Battery (Emerald)
                watchRing(
                    fraction: batPct / 100.0,
                    size: 68,
                    lineWidth: 8,
                    gradient: [Color(red: 0.25, green: 0.85, blue: 0.56), Color(red: 0.30, green: 0.84, blue: 0.78)]
                )

                VStack(spacing: 0) {
                    Text(String(format: "%.0f%%", cpuPct))
                        .font(.system(size: 17, weight: .bold, design: .monospaced))
                        .foregroundStyle(t.primaryText)
                    Text("CPU")
                        .font(.system(size: 9, weight: .bold, design: .rounded))
                        .foregroundStyle(t.secondaryText)
                }
            }
            .frame(height: 122)

            HStack(spacing: 6) {
                watchMiniPill("CPU", String(format: "%.0f%%", cpuPct), t.accent)
                watchMiniPill("MEM", String(format: "%.0f%%", memPct), t.secondary)
                watchMiniPill("BAT", String(format: "%.0f%%", batPct), Color(red: 0.32, green: 0.86, blue: 0.54))
            }
        }
        .padding(.horizontal, 4)
    }

    // MARK: Page 2 — System Health Score & Live Bottleneck Insights

    private var watchInsightsPage: some View {
        let t = engine.theme
        let ins = engine.snapshot?.insights
        let score = ins?.health_score ?? 100
        let grade = ins?.grade ?? "Optimal"
        let bottleneck = ins?.bottleneck ?? "Balanced"
        let tint: Color = score >= 80
            ? Color(red: 0.30, green: 0.86, blue: 0.56)
            : (score >= 58 ? Color(red: 0.99, green: 0.78, blue: 0.28) : Color(red: 0.96, green: 0.36, blue: 0.48))

        return VStack(spacing: 8) {
            HStack {
                Text("HEALTH")
                    .font(.system(size: 11, weight: .bold, design: .rounded))
                    .foregroundStyle(tint)
                Spacer()
                Text(grade)
                    .font(.system(size: 11, weight: .semibold, design: .monospaced))
                    .foregroundStyle(t.primaryText)
            }
            .padding(.horizontal, 6)

            ZStack {
                watchRing(
                    fraction: Double(score) / 100.0,
                    size: 92,
                    lineWidth: 9,
                    gradient: [tint, t.accent]
                )
                VStack(spacing: 0) {
                    Text("\(score)")
                        .font(.system(size: 22, weight: .bold, design: .monospaced))
                        .foregroundStyle(t.primaryText)
                    Text("/100")
                        .font(.system(size: 9, weight: .semibold, design: .monospaced))
                        .foregroundStyle(t.secondaryText)
                }
            }
            .frame(height: 96)

            VStack(spacing: 3) {
                Text(bottleneck)
                    .font(.system(size: 12, weight: .bold, design: .rounded))
                    .foregroundStyle(t.primaryText)
                    .lineLimit(1)
                if let top = ins?.findings.first {
                    Text(top.title)
                        .font(.system(size: 10, weight: .medium))
                        .foregroundStyle(t.secondaryText)
                        .lineLimit(1)
                        .multilineTextAlignment(.center)
                }
                Button {
                    engine.runFirstFiveMinutesTriage()
                } label: {
                    Text(engine.isRunningTriage ? "Running 5m…" : (engine.triageReport.map { "5m: \($0.overall_status) \($0.health_score)" } ?? "▶ 5-Min Triage"))
                        .font(.system(size: 10, weight: .bold, design: .rounded))
                        .padding(.horizontal, 8)
                        .padding(.vertical, 3)
                        .background(Capsule().fill(t.accent.opacity(0.28)))
                        .foregroundStyle(t.primaryText)
                }
                .buttonStyle(.plain)
            }
            .padding(.horizontal, 6)
        }
        .padding(.horizontal, 4)
    }

    // MARK: Page 2 — CPU Histogram & Cores

    private var watchCpuPage: some View {
        let t = engine.theme
        let cpu = engine.snapshot?.cpu
        return VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text("CPU")
                    .font(.system(size: 12, weight: .bold, design: .rounded))
                    .foregroundStyle(t.accent)
                Spacer()
                Text(cpu.map { String(format: "%.0f%% · %dC", $0.total_pct, $0.logical_cores) } ?? "--")
                    .font(.system(size: 12, weight: .bold, design: .monospaced))
                    .foregroundStyle(t.primaryText)
            }

            StackedHistogramView(
                series: engine.cpuHistory,
                userColor: t.accent,
                sysColor: t.secondary,
                maxBars: 28
            )
            .frame(height: 62)
            .padding(6)
            .background(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .fill(Color.black.opacity(t.isLight ? 0.08 : 0.36))
            )

            if let cpu {
                HStack {
                    Text(String(format: "● U %.0f%%", cpu.user_pct))
                        .font(.system(size: 10, weight: .bold, design: .monospaced))
                        .foregroundStyle(t.accent)
                    Spacer()
                    Text(String(format: "● S %.0f%%", cpu.system_pct))
                        .font(.system(size: 10, weight: .bold, design: .monospaced))
                        .foregroundStyle(t.secondary)
                }
                if let ps = engine.snapshot?.processes, let top = ps.top_cpu.first {
                    watchInfoRow("Top (\(ps.total_threads)t)", "\(OStatFmt.bytes(top.memory_bytes))")
                }

                // Compact per-core row (up to 4 cores)
                HStack(spacing: 6) {
                    ForEach(Array(cpu.cores.prefix(4))) { c in
                        RingGauge(
                            fraction: c.total_pct / 100.0,
                            lineWidth: 3.5,
                            tint: c.is_efficiency ? t.accent : t.secondary,
                            track: Color.white.opacity(0.14),
                            valueText: String(format: "%.0f", c.total_pct),
                            label: "C\(c.index)",
                            textColor: t.primaryText
                        )
                        .frame(width: 36, height: 36)
                    }
                }
                .frame(maxWidth: .infinity)
            }
        }
        .padding(.horizontal, 8)
    }

    // MARK: Page 3 — Memory & Storage

    private var watchMemoryStoragePage: some View {
        let t = engine.theme
        let m = engine.snapshot?.memory
        let vol = engine.snapshot?.disks.volumes.first

        return VStack(spacing: 10) {
            HStack {
                Text("MEMORY & SSD")
                    .font(.system(size: 11, weight: .bold, design: .rounded))
                    .foregroundStyle(t.accent)
                Spacer()
                Text(m?.pressure_level ?? "Normal")
                    .font(.system(size: 10, weight: .semibold, design: .monospaced))
                    .foregroundStyle(t.secondaryText)
            }

            HStack(spacing: 12) {
                if let m {
                    let tot = max(1.0, Double(m.total_bytes))
                    MultiSegmentRingView(
                        segments: [
                            (Double(m.app_bytes) / tot, t.accent),
                            (Double(m.wired_bytes) / tot, t.secondary),
                            (Double(m.compressed_bytes) / tot, Color(red: 0.99, green: 0.78, blue: 0.30)),
                        ],
                        lineWidth: 7,
                        centerText: String(format: "%.0f%%", m.used_pct),
                        subtitle: "RAM",
                        textColor: t.primaryText
                    )
                    .frame(width: 68, height: 68)
                }

                if let vol {
                    RingGauge(
                        fraction: vol.used_pct / 100.0,
                        lineWidth: 7,
                        tint: Color(red: 0.30, green: 0.84, blue: 0.64),
                        track: Color.white.opacity(0.12),
                        valueText: String(format: "%.0f%%", vol.used_pct),
                        label: "SSD",
                        textColor: t.primaryText
                    )
                    .frame(width: 68, height: 68)
                }
            }

            VStack(spacing: 3) {
                if let m {
                    watchInfoRow("RAM Used", OStatFmt.bytes(m.used_bytes))
                }
                if let vol {
                    watchInfoRow("SSD Free", OStatFmt.bytes(vol.free_bytes))
                }
                Button {
                    engine.runDiskSpeedTest(targetPath: "", mode: "sequential", sizeMb: 32, blockKb: 1024, directIo: true)
                } label: {
                    Text(engine.isRunningDiskBench ? "Testing…" : (engine.diskBenchResult.map { String(format: "W %.0f · R %.0f MB/s", $0.write_mb_s, $0.read_mb_s) } ?? "▶ Disk Speed Test"))
                        .font(.system(size: 10, weight: .bold, design: .monospaced))
                        .padding(.horizontal, 8)
                        .padding(.vertical, 3)
                        .background(Capsule().fill(Color(red: 0.30, green: 0.84, blue: 0.64).opacity(0.26)))
                        .foregroundStyle(t.primaryText)
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.horizontal, 8)
    }

    // MARK: Page 4 — Power, Thermal & Network

    private var watchPowerNetworkPage: some View {
        let t = engine.theme
        let net = engine.snapshot?.network
        return VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text("POWER & NET")
                    .font(.system(size: 11, weight: .bold, design: .rounded))
                    .foregroundStyle(t.accent)
                Spacer()
                Text(String(format: "%.0f%%", engine.nativeBatteryPct))
                    .font(.system(size: 12, weight: .bold, design: .monospaced))
                    .foregroundStyle(Color(red: 0.32, green: 0.86, blue: 0.54))
            }

            MirroredWaveformView(
                series: engine.netHistory,
                topColor: t.accent,
                bottomColor: t.secondary,
                maxBars: 28
            )
            .frame(height: 50)
            .padding(5)
            .background(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .fill(Color.black.opacity(t.isLight ? 0.08 : 0.36))
            )

            watchInfoRow("Down", net.map { OStatFmt.rate($0.total_rx_bytes_per_sec) } ?? "0 B/s")
            watchInfoRow("Up", net.map { OStatFmt.rate($0.total_tx_bytes_per_sec) } ?? "0 B/s")
            watchInfoRow("Thermal", engine.thermalLabel)
            watchInfoRow("Power", engine.nativeBatteryState)
        }
        .padding(.horizontal, 8)
    }

    // MARK: Page 5 — Network Analyzer Glance (On-Demand)

    private var watchNetAnalyzerPage: some View {
        let t = engine.theme
        let info = engine.netInfo
        return VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text("NET & HOSTS")
                    .font(.system(size: 10.5, weight: .bold, design: .rounded))
                    .foregroundStyle(t.accent)
                Spacer()
                Button {
                    engine.refreshNetworkAnalyzerInfo()
                    engine.runNetDiagnosticTool(kind: 0, host: "1.1.1.1", pingSpec: "4|ICMP|300|56|0|443")
                } label: {
                    Text(engine.isRunningNetTool ? "…" : "Ping")
                        .font(.system(size: 10, weight: .bold))
                        .padding(.horizontal, 8).padding(.vertical, 3)
                        .background(Capsule().fill(t.accent))
                        .foregroundStyle(.white)
                }
                .buttonStyle(.plain)
            }
            if engine.vpnActive {
                watchInfoRow("🔒 VPN", engine.vpnInterface ?? engine.vpnProtocol ?? "Active")
            }
            watchInfoRow("Gateway", info?.connection.default_gateway_v4 ?? "Tap Ping")
            watchInfoRow("DNS", info?.connection.dns_servers_v4.first ?? "—")
            watchInfoRow("Wi-Fi IP", info?.wifi.ipv4 ?? "—")
            watchInfoRow("Boot RX", info.map { OStatFmt.bytes($0.wifi.rx_since_boot_bytes) } ?? "—")
            if let p = engine.pingTool, let avg = p.avg_ms {
                let gr = (p.quality_grade ?? "").isEmpty ? "" : " · \(p.quality_grade ?? "")"
                watchInfoRow("1.1.1.1", String(format: "%.1fms%@", avg, gr))
            }
        }
        .padding(.horizontal, 8)
        .onAppear {
            if engine.netInfo == nil { engine.refreshNetworkAnalyzerInfo() }
        }
    }

    // MARK: Page 5 — Weather & Sky

    private var watchWeatherSkyPage: some View {
        let t = engine.theme
        let a = engine.snapshot?.astronomy
        return VStack(spacing: 8) {
            HStack {
                Text("WEATHER & SKY")
                    .font(.system(size: 11, weight: .bold, design: .rounded))
                    .foregroundStyle(t.accent)
                Spacer()
                Text(engine.weather.location)
                    .font(.system(size: 10, weight: .semibold))
                    .foregroundStyle(t.secondaryText)
                    .lineLimit(1)
            }

            HStack(spacing: 12) {
                MoonPhaseDisc(phase: a?.moon_phase ?? 0.5)
                    .frame(width: 48, height: 48)
                VStack(alignment: .leading, spacing: 2) {
                    Text(engine.weather.available ? OStatFmt.temp(engine.weather.tempC, fahrenheit: engine.fahrenheit) : "--°")
                        .font(.system(size: 22, weight: .bold, design: .rounded))
                        .foregroundStyle(t.primaryText)
                    Text(engine.weather.available ? engine.weather.condition : "Syncing...")
                        .font(.system(size: 11, weight: .medium))
                        .foregroundStyle(t.secondaryText)
                        .lineLimit(1)
                }
                Spacer()
            }

            if let a {
                watchInfoRow("Moon", a.moon_phase_name)
                watchInfoRow("Sun", "\(a.sunrise ?? "--") / \(a.sunset ?? "--")")
            }
        }
        .padding(.horizontal, 8)
    }

    // MARK: Page 6 — Themes & Units

    private var watchSettingsPage: some View {
        let t = engine.theme
        return ScrollView {
            VStack(alignment: .leading, spacing: 6) {
                Text("THEME & UNITS")
                    .font(.system(size: 11, weight: .bold, design: .rounded))
                    .foregroundStyle(t.accent)
                    .padding(.bottom, 2)

                Toggle("Fahrenheit (°F)", isOn: $engine.fahrenheit)
                    .font(.system(size: 12, weight: .medium))
                    .tint(t.accent)

                ForEach(OStatTheme.allCases) { th in
                    Button {
                        engine.theme = th
                    } label: {
                        HStack(spacing: 6) {
                            Circle().fill(th.accent).frame(width: 8, height: 8)
                            Circle().fill(th.secondary).frame(width: 8, height: 8)
                            Text(th.rawValue.replacingOccurrences(of: "Liquid Glass ", with: ""))
                                .font(.system(size: 11, weight: .semibold))
                                .foregroundStyle(t.primaryText)
                                .lineLimit(1)
                            Spacer()
                            if engine.theme == th {
                                Image(systemName: "checkmark")
                                    .font(.system(size: 10, weight: .bold))
                                    .foregroundStyle(t.accent)
                            }
                        }
                        .padding(.horizontal, 8)
                        .padding(.vertical, 6)
                        .background(
                            RoundedRectangle(cornerRadius: 8)
                                .fill(engine.theme == th ? t.accent.opacity(0.22) : Color.white.opacity(0.07))
                        )
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 6)
        }
    }

    // MARK: Helpers

    private func watchRing(fraction: Double, size: CGFloat, lineWidth: CGFloat, gradient: [Color]) -> some View {
        ZStack {
            Circle()
                .stroke(Color.white.opacity(0.12), lineWidth: lineWidth)
            Circle()
                .trim(from: 0, to: CGFloat(max(0.02, min(1.0, fraction))))
                .stroke(
                    LinearGradient(colors: gradient, startPoint: .topLeading, endPoint: .bottomTrailing),
                    style: StrokeStyle(lineWidth: lineWidth, lineCap: .round)
                )
                .rotationEffect(.degrees(-90))
                .animation(.easeOut(duration: 0.4), value: fraction)
        }
        .frame(width: size, height: size)
    }

    private func watchMiniPill(_ k: String, _ v: String, _ tint: Color) -> some View {
        VStack(spacing: 1) {
            Text(k)
                .font(.system(size: 8.5, weight: .bold))
                .foregroundStyle(tint)
            Text(v)
                .font(.system(size: 11, weight: .bold, design: .monospaced))
                .foregroundStyle(engine.theme.primaryText)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 4)
        .background(
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .fill(Color.white.opacity(engine.theme.isLight ? 0.55 : 0.08))
        )
    }

    private func watchInfoRow(_ k: String, _ v: String) -> some View {
        HStack {
            Text(k)
                .font(.system(size: 10, weight: .medium))
                .foregroundStyle(engine.theme.secondaryText)
            Spacer()
            Text(v)
                .font(.system(size: 10, weight: .bold, design: .monospaced))
                .foregroundStyle(engine.theme.primaryText)
                .lineLimit(1)
        }
    }
}
#endif
