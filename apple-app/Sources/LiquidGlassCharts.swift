import SwiftUI

// MARK: - Liquid Glass Card Container

struct GlassCard<Content: View>: View {
    let theme: OStatTheme
    let title: String?
    let trailing: String?
    @ViewBuilder let content: () -> Content

    init(
        theme: OStatTheme,
        title: String? = nil,
        trailing: String? = nil,
        @ViewBuilder content: @escaping () -> Content
    ) {
        self.theme = theme
        self.title = title
        self.trailing = trailing
        self.content = content
    }

    var body: some View {
        #if os(tvOS)
        let cardPad: CGFloat = 26
        let cardSpacing: CGFloat = 18
        let cornerR: CGFloat = 24
        #elseif os(visionOS)
        let cardPad: CGFloat = 20
        let cardSpacing: CGFloat = 14
        let cornerR: CGFloat = 22
        #else
        let cardPad: CGFloat = 20
        let cardSpacing: CGFloat = 14
        let cornerR: CGFloat = 22
        #endif
        VStack(alignment: .leading, spacing: cardSpacing) {
            if title != nil || trailing != nil {
                HStack(alignment: .firstTextBaseline, spacing: 12) {
                    if let title {
                        #if os(tvOS)
                        Text(title)
                            .font(.system(size: 19, weight: .medium))
                            .foregroundStyle(theme.secondaryText)
                            .lineLimit(1)
                        #elseif os(visionOS)
                        Text(title)
                            .font(.system(size: 14, weight: .medium))
                            .foregroundStyle(theme.secondaryText)
                            .lineLimit(1)
                        #else
                        Text(title)
                            .font(.subheadline.weight(.medium))
                            .foregroundStyle(theme.secondaryText)
                            .lineLimit(1)
                        #endif
                    }
                    Spacer(minLength: 8)
                    if let trailing {
                        #if os(tvOS)
                        Text(trailing)
                            .font(.system(size: 17, weight: .regular))
                            .monospacedDigit()
                            .foregroundStyle(theme.secondaryText.opacity(0.85))
                            .lineLimit(1)
                        #elseif os(visionOS)
                        Text(trailing)
                            .font(.system(size: 13, weight: .regular))
                            .monospacedDigit()
                            .foregroundStyle(theme.secondaryText.opacity(0.85))
                            .lineLimit(1)
                        #else
                        Text(trailing)
                            .font(.footnote)
                            .monospacedDigit()
                            .foregroundStyle(theme.secondaryText.opacity(0.85))
                            .lineLimit(1)
                        #endif
                    }
                }
            }
            content()
        }
        .padding(cardPad)
        .background(
            Group {
                #if os(visionOS)
                RoundedRectangle(cornerRadius: cornerR, style: .continuous)
                    .fill(.ultraThinMaterial)
                    .overlay(
                        RoundedRectangle(cornerRadius: cornerR, style: .continuous)
                            .fill(theme.cardFill.opacity(0.56))
                    )
                #else
                RoundedRectangle(cornerRadius: cornerR, style: .continuous)
                    .fill(theme.cardFill)
                    .overlay(
                        RoundedRectangle(cornerRadius: cornerR, style: .continuous)
                            .strokeBorder(theme.cardBorder, lineWidth: 0.5)
                    )
                #endif
            }
        )
        .shadow(color: theme.isLight ? Color.black.opacity(0.04) : .clear, radius: 12, y: 4)
    }
}

// MARK: - Smooth Minimal Area Curve (Apple Weather / Health Restraint)

struct CalmAreaCurveView: View {
    let primary: [Double]
    var secondary: [Double]? = nil
    var maxValue: Double? = nil
    let accent: Color
    var secondaryTint: Color = .secondary.opacity(0.45)
    var maxPoints: Int = 48

    private func smoothPath(points: [CGPoint]) -> Path {
        var path = Path()
        guard let first = points.first else { return path }
        path.move(to: first)
        guard points.count > 1 else { return path }
        for i in 1..<points.count {
            let prev = points[i - 1]
            let curr = points[i]
            let midX = (prev.x + curr.x) * 0.5
            path.addCurve(
                to: curr,
                control1: CGPoint(x: midX, y: prev.y),
                control2: CGPoint(x: midX, y: curr.y)
            )
        }
        return path
    }

    var body: some View {
        Canvas { ctx, size in
            let w = size.width
            let h = size.height
            guard w > 4, h > 4 else { return }

            let pData = Array(primary.suffix(maxPoints))
            let sData = secondary.map { Array($0.suffix(maxPoints)) }
            let computedPeak = max(
                1.0,
                maxValue ?? max(pData.max() ?? 1.0, sData?.max() ?? 0.0) * 1.12
            )

            // Whisper-quiet horizontal baseline & midline
            for frac in [0.5, 1.0] {
                let y = h * frac - (frac == 1.0 ? 0.5 : 0)
                var rule = Path()
                rule.move(to: CGPoint(x: 0, y: y))
                rule.addLine(to: CGPoint(x: w, y: y))
                ctx.stroke(rule, with: .color(.primary.opacity(0.06)), lineWidth: 0.5)
            }

            func mapped(_ values: [Double]) -> [CGPoint] {
                guard !values.isEmpty else { return [] }
                let slots = max(2, min(maxPoints, values.count))
                let step = w / CGFloat(slots - 1)
                let offset = max(0, slots - values.count)
                return values.enumerated().map { idx, v in
                    let norm = max(0.0, min(1.0, v / computedPeak))
                    let x = CGFloat(offset + idx) * step
                    let y = h - CGFloat(norm) * (h - 6) - 3
                    return CGPoint(x: x, y: y)
                }
            }

            // Optional whisper-quiet secondary curve (e.g. upload)
            if let sData, sData.count >= 2 {
                let sPts = mapped(sData)
                let sLine = smoothPath(points: sPts)
                ctx.stroke(
                    sLine,
                    with: .color(secondaryTint),
                    style: StrokeStyle(lineWidth: 1.4, lineCap: .round, lineJoin: .round)
                )
            }

            // Primary silky area curve
            let pPts = mapped(pData)
            if pPts.count >= 2, let first = pPts.first, let last = pPts.last {
                let strokePath = smoothPath(points: pPts)
                var fillPath = strokePath
                fillPath.addLine(to: CGPoint(x: last.x, y: h))
                fillPath.addLine(to: CGPoint(x: first.x, y: h))
                fillPath.closeSubpath()

                ctx.fill(
                    fillPath,
                    with: .linearGradient(
                        Gradient(colors: [accent.opacity(0.20), accent.opacity(0.0)]),
                        startPoint: CGPoint(x: 0, y: 0),
                        endPoint: CGPoint(x: 0, y: h)
                    )
                )
                ctx.stroke(
                    strokePath,
                    with: .color(accent),
                    style: StrokeStyle(lineWidth: 2.0, lineCap: .round, lineJoin: .round)
                )

                // Subtle glowing live endpoint dot
                let dotR: CGFloat = 3.0
                let dotRect = CGRect(x: last.x - dotR, y: last.y - dotR, width: dotR * 2, height: dotR * 2)
                ctx.fill(Path(ellipseIn: dotRect), with: .color(accent))
            } else if let only = pPts.first {
                // Single-sample live state: calm flat baseline + live point
                var flat = Path()
                flat.move(to: CGPoint(x: 0, y: only.y))
                flat.addLine(to: only)
                ctx.stroke(flat, with: .color(accent.opacity(0.55)), lineWidth: 1.5)
                let dotRect = CGRect(x: only.x - 3, y: only.y - 3, width: 6, height: 6)
                ctx.fill(Path(ellipseIn: dotRect), with: .color(accent))
            }
        }
    }
}

// MARK: - Minimal Tonal Capacity Bar (Monochrome Ramp — Zero Rainbow)

struct CalmTonalBar: View {
    let segments: [(Double, Color)]
    let track: Color
    var height: CGFloat = 6

    var body: some View {
        GeometryReader { geo in
            let w = geo.size.width
            ZStack(alignment: .leading) {
                Capsule().fill(track)
                HStack(spacing: 1.5) {
                    ForEach(Array(segments.enumerated()), id: \.offset) { _, seg in
                        if seg.0 > 0.005 {
                            Capsule()
                                .fill(seg.1)
                                .frame(width: max(4, w * CGFloat(min(1.0, seg.0))))
                        }
                    }
                    Spacer(minLength: 0)
                }
                .clipShape(Capsule())
            }
        }
        .frame(height: height)
    }
}

// MARK: - Quiet 4-Step Thermal Warmth Indicator (Replaces "% THERM" Ring)

struct CalmThermalSteps: View {
    let fraction: Double
    let activeColor: Color
    let trackColor: Color

    private var activeSteps: Int {
        if fraction >= 0.75 { return 4 }
        if fraction >= 0.50 { return 3 }
        if fraction >= 0.25 { return 2 }
        return 1
    }

    var body: some View {
        HStack(spacing: 6) {
            ForEach(1...4, id: \.self) { step in
                Capsule()
                    .fill(step <= activeSteps ? activeColor : trackColor)
                    .frame(height: 5)
            }
        }
    }
}

// MARK: - Studio Workflow Primitives (Target -> Job -> Action Visual Grammar)

/// Quiet labeled step wrapper for Target and Job selectors (never competes with primary Run CTA).
struct StudioStepGroup<Content: View>: View {
    let label: String
    let theme: OStatTheme
    @ViewBuilder let content: () -> Content

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            #if os(tvOS)
            Text(label)
                .font(.system(size: 14, weight: .medium))
                .foregroundStyle(theme.secondaryText)
            #elseif os(visionOS)
            Text(label)
                .font(.system(size: 12, weight: .medium))
                .foregroundStyle(theme.secondaryText)
            #else
            Text(label)
                .font(.caption.weight(.medium))
                .foregroundStyle(theme.secondaryText)
            #endif
            content()
        }
    }
}

/// Recessed tonal track holding quiet neutral filter/selector options.
struct StudioSegmentTrack<Content: View>: View {
    let theme: OStatTheme
    @ViewBuilder let content: () -> Content

    var body: some View {
        HStack(spacing: 4) {
            content()
        }
        .padding(4)
        .background(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .fill(theme.surfaceWell)
        )
    }
}

/// Quiet neutral filter option inside a StudioSegmentTrack (elevated neutral pill when selected — NEVER solid accent).
struct StudioFilterOption: View {
    let label: String
    let selected: Bool
    let theme: OStatTheme
    var fullWidth: Bool = true
    let action: () -> Void

    var body: some View {
        #if os(tvOS)
        let fontSize: CGFloat = 15
        let vPad: CGFloat = 10
        let hPad: CGFloat = 14
        #elseif os(visionOS)
        let fontSize: CGFloat = 13
        let vPad: CGFloat = 8
        let hPad: CGFloat = 12
        #else
        let fontSize: CGFloat = 13
        let vPad: CGFloat = 8
        let hPad: CGFloat = 10
        #endif
        Button(action: action) {
            Text(label)
                .font(.system(size: fontSize, weight: selected ? .semibold : .regular))
                .foregroundStyle(selected ? theme.primaryText : theme.secondaryText)
                .lineLimit(1)
                .minimumScaleFactor(0.82)
                .padding(.horizontal, hPad)
                .padding(.vertical, vPad)
                .frame(maxWidth: fullWidth ? .infinity : nil)
                .background(
                    RoundedRectangle(cornerRadius: 9, style: .continuous)
                        .fill(selected ? (theme.isLight ? Color.white : Color.white.opacity(0.14)) : Color.clear)
                )
                .shadow(color: selected && theme.isLight ? Color.black.opacity(0.06) : .clear, radius: 4, y: 1)
        }
        .buttonStyle(.plain)
    }
}

/// Unmistakable solid-accent primary action button (visually separated from quiet Target/Job selectors).
struct StudioRunButton: View {
    let title: String
    let runningTitle: String
    let isRunning: Bool
    var icon: String = "play.fill"
    let theme: OStatTheme
    let action: () -> Void

    var body: some View {
        #if os(tvOS)
        let fontSize: CGFloat = 19
        let vPad: CGFloat = 15
        #elseif os(visionOS)
        let fontSize: CGFloat = 15
        let vPad: CGFloat = 12
        #else
        let fontSize: CGFloat = 15
        let vPad: CGFloat = 13
        #endif
        VStack(spacing: 12) {
            Rectangle()
                .fill(theme.cardBorder)
                .frame(height: 0.5)
            Button(action: action) {
                HStack(spacing: 9) {
                    if isRunning {
                        ProgressView().controlSize(.small).tint(.white)
                    } else {
                        Image(systemName: icon)
                            .font(.system(size: fontSize - 2, weight: .semibold))
                    }
                    Text(isRunning ? runningTitle : title)
                        .font(.system(size: fontSize, weight: .semibold))
                        .lineLimit(1)
                        .minimumScaleFactor(0.85)
                }
                .foregroundStyle(Color.white)
                .frame(maxWidth: .infinity)
                .padding(.vertical, vPad)
                .background(
                    Capsule().fill(isRunning ? theme.critical : theme.accent)
                )
            }
            .buttonStyle(.plain)
        }
        .padding(.top, 4)
    }
}

// MARK: - Glowing Ring Gauge

struct RingGauge: View {
    let fraction: Double
    let lineWidth: CGFloat
    let tint: Color
    let track: Color
    let valueText: String
    let label: String
    let textColor: Color
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        ZStack {
            Circle()
                .stroke(track, lineWidth: lineWidth)
            Circle()
                .trim(from: 0, to: CGFloat(max(0, min(1, fraction))))
                .stroke(tint, style: StrokeStyle(lineWidth: lineWidth, lineCap: .round))
                .rotationEffect(.degrees(-90))
                .animation(reduceMotion ? nil : .easeOut(duration: 0.35), value: fraction)
            VStack(spacing: 2) {
                #if os(tvOS)
                Text(valueText)
                    .font(.system(size: 24, weight: .bold, design: .monospaced))
                    .foregroundStyle(textColor)
                    .lineLimit(1)
                    .minimumScaleFactor(0.55)
                if !label.isEmpty {
                    Text(label)
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(textColor.opacity(0.68))
                        .lineLimit(1)
                        .minimumScaleFactor(0.7)
                }
                #elseif os(visionOS)
                Text(valueText)
                    .font(.system(size: 18, weight: .bold, design: .monospaced))
                    .foregroundStyle(textColor)
                    .lineLimit(1)
                    .minimumScaleFactor(0.55)
                if !label.isEmpty {
                    Text(label)
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(textColor.opacity(0.68))
                        .lineLimit(1)
                        .minimumScaleFactor(0.7)
                }
                #else
                Text(valueText)
                    .font(.callout.weight(.bold).monospacedDigit())
                    .foregroundStyle(textColor)
                    .lineLimit(1)
                    .minimumScaleFactor(0.7)
                if !label.isEmpty {
                    Text(label)
                        .font(.caption2.weight(.medium))
                        .foregroundStyle(textColor.opacity(0.65))
                        .lineLimit(1)
                        .minimumScaleFactor(0.75)
                }
                #endif
            }
            .padding(.horizontal, 6)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(label.isEmpty ? valueText : "\(label) \(valueText)")
    }
}

// MARK: - Interactive Stacked Histogram (CPU User + System)

struct StackedHistogramView: View {
    let series: [(Double, Double)]
    let userColor: Color
    let sysColor: Color
    let maxBars: Int
    @State private var scrubIdx: Int? = nil

    var body: some View {
        GeometryReader { geo in
            let data = Array(series.suffix(maxBars))
            ZStack(alignment: .top) {
                Canvas { ctx, size in
                    let bars = max(1, maxBars)
                    let slot = size.width / CGFloat(bars)
                    let bw = max(2, slot - 1.6)
                    let offset = max(0, bars - data.count)

                    // Subtle horizontal grid (adapts to Light & Dark)
                    for g in [0.33, 0.66] {
                        let y = size.height * (1.0 - g)
                        var p = Path()
                        p.move(to: CGPoint(x: 0, y: y))
                        p.addLine(to: CGPoint(x: size.width, y: y))
                        ctx.stroke(p, with: .color(.primary.opacity(0.08)), lineWidth: 0.6)
                    }

                    for (i, pair) in data.enumerated() {
                        let x = CGFloat(offset + i) * slot + 0.5
                        let uh = CGFloat(min(100, max(0, pair.0)) / 100.0) * size.height
                        let sh = CGFloat(min(100 - pair.0, max(0, pair.1)) / 100.0) * size.height
                        if uh > 0.5 {
                            let r = CGRect(x: x, y: size.height - uh, width: bw, height: uh)
                            ctx.fill(Path(roundedRect: r, cornerRadius: 1.5), with: .color(userColor))
                        }
                        if sh > 0.5 {
                            let r = CGRect(x: x, y: size.height - uh - sh, width: bw, height: sh)
                            ctx.fill(Path(roundedRect: r, cornerRadius: 1.5), with: .color(sysColor))
                        }
                    }

                    if let idx = scrubIdx, idx < data.count {
                        let cx = CGFloat(offset + idx) * slot + bw * 0.5
                        var line = Path()
                        line.move(to: CGPoint(x: cx, y: 0))
                        line.addLine(to: CGPoint(x: cx, y: size.height))
                        ctx.stroke(line, with: .color(.white.opacity(0.65)), lineWidth: 1)
                    }
                }
                #if !os(tvOS) && !os(watchOS)
                .gesture(
                    DragGesture(minimumDistance: 0)
                        .onChanged { val in
                            let bars = max(1, maxBars)
                            let offset = max(0, bars - data.count)
                            let raw = Int((val.location.x / max(1, geo.size.width)) * CGFloat(bars)) - offset
                            if raw >= 0 && raw < data.count {
                                scrubIdx = raw
                            }
                        }
                        .onEnded { _ in scrubIdx = nil }
                )
                #endif

                if let idx = scrubIdx, idx < data.count {
                    let u = data[idx].0
                    let s = data[idx].1
                    Text(String(format: "%.0f%% CPU (U %.0f%% · S %.0f%%)", u + s, u, s))
                        .font(.system(size: 10, weight: .bold, design: .monospaced))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 3)
                        .background(Capsule().fill(Color.black.opacity(0.75)))
                        .padding(.top, 2)
                }
            }
        }
    }
}

// MARK: - Centered Mirrored Waveform (Network Down/Up)

struct MirroredWaveformView: View {
    let series: [(Double, Double)]
    let topColor: Color
    let bottomColor: Color
    let maxBars: Int

    var body: some View {
        Canvas { ctx, size in
            let midY = size.height * 0.5
            var mid = Path()
            mid.move(to: CGPoint(x: 0, y: midY))
            mid.addLine(to: CGPoint(x: size.width, y: midY))
            ctx.stroke(mid, with: .color(.primary.opacity(0.12)), lineWidth: 0.7)

            let data = Array(series.suffix(maxBars))
            let peak = max(1024.0, data.flatMap { [$0.0, $0.1] }.max() ?? 1024.0)
            let bars = max(1, maxBars)
            let slot = size.width / CGFloat(bars)
            let bw = max(2, slot - 1.5)
            let offset = max(0, bars - data.count)
            let halfH = midY - 2

            for (i, pair) in data.enumerated() {
                let x = CGFloat(offset + i) * slot + 0.5
                let th = CGFloat(min(1, pair.0 / peak)) * halfH
                let bh = CGFloat(min(1, pair.1 / peak)) * halfH
                if th > 0.5 {
                    let r = CGRect(x: x, y: midY - th - 0.5, width: bw, height: th)
                    ctx.fill(Path(roundedRect: r, cornerRadius: 1.5), with: .color(topColor))
                }
                if bh > 0.5 {
                    let r = CGRect(x: x, y: midY + 0.5, width: bw, height: bh)
                    ctx.fill(Path(roundedRect: r, cornerRadius: 1.5), with: .color(bottomColor))
                }
            }
        }
    }
}

// MARK: - Multi-Segment Memory Ring

struct MultiSegmentRingView: View {
    let segments: [(Double, Color)]
    let lineWidth: CGFloat
    let centerText: String
    let subtitle: String
    let textColor: Color

    var body: some View {
        ZStack {
            Circle()
                .stroke(Color.white.opacity(0.10), lineWidth: lineWidth)
            ForEach(Array(segments.enumerated()), id: \.offset) { idx, seg in
                let start = segments.prefix(idx).reduce(0.0) { $0 + $1.0 }
                Circle()
                    .trim(from: CGFloat(start), to: CGFloat(min(1.0, start + seg.0)))
                    .stroke(seg.1, style: StrokeStyle(lineWidth: lineWidth, lineCap: .butt))
                    .rotationEffect(.degrees(-90))
            }
            VStack(spacing: 1) {
                Text(centerText)
                    .font(.system(size: 16, weight: .bold, design: .monospaced))
                    .foregroundStyle(textColor)
                Text(subtitle)
                    .font(.system(size: 10, weight: .semibold))
                    .foregroundStyle(textColor.opacity(0.65))
            }
        }
    }
}

// MARK: - Astronomical Moon Phase Disc

struct MoonPhaseDisc: View {
    let phase: Double // 0 = New, 0.5 = Full

    var body: some View {
        Canvas { ctx, size in
            let r = min(size.width, size.height) * 0.45
            let cx = size.width * 0.5
            let cy = size.height * 0.5
            let circle = Path(ellipseIn: CGRect(x: cx - r, y: cy - r, width: r * 2, height: r * 2))
            ctx.fill(circle, with: .color(Color(red: 0.14, green: 0.16, blue: 0.24)))

            let p = phase.truncatingRemainder(dividingBy: 1.0)
            let cosP = cos(2.0 * .pi * p)
            let steps = Int(r * 2)
            for i in -steps...steps {
                let dy = (Double(i) / Double(steps)) * Double(r)
                let halfW = sqrt(max(0, Double(r * r) - dy * dy))
                if halfW < 0.3 { continue }
                let termX = halfW * cosP
                let lx = p < 0.5 ? Double(cx) + termX : Double(cx) - halfW
                let rx = p < 0.5 ? Double(cx) + halfW : Double(cx) - termX
                if rx > lx {
                    let rect = CGRect(x: lx, y: Double(cy) + dy - 0.5, width: rx - lx, height: 1.1)
                    ctx.fill(Path(rect), with: .color(Color(red: 0.98, green: 0.90, blue: 0.62)))
                }
            }
            ctx.stroke(circle, with: .color(Color.white.opacity(0.35)), lineWidth: 1)
        }
    }
}

// MARK: - Interactive Liquid Glass Sankey Ribbon Diagram

struct SankeyDiagramView: View {
    let flows: [SankeyFlow]
    let theme: OStatTheme
    let emptyMessage: String
    var height: CGFloat = 236
    @State private var selectedNode: String? = nil

    private static let nodePalette: [Color] = [
        Color(red: 0.40, green: 0.56, blue: 1.0),
        Color(red: 0.30, green: 0.85, blue: 0.56),
        Color(red: 0.72, green: 0.48, blue: 0.98),
        Color(red: 0.98, green: 0.68, blue: 0.28),
        Color(red: 0.94, green: 0.40, blue: 0.62),
        Color(red: 0.32, green: 0.82, blue: 0.92),
        Color(red: 0.96, green: 0.50, blue: 0.36),
    ]

    static func tagColor(_ tag: String, theme: OStatTheme) -> Color {
        switch tag {
        case "LISTEN", "HTTPS": return Color(red: 0.28, green: 0.86, blue: 0.56)
        case "ESTABLISHED", "RX", "LAN": return theme.accent
        case "HTTP": return Color(red: 0.30, green: 0.82, blue: 0.90)
        case "UDP", "SSH": return Color(red: 0.98, green: 0.70, blue: 0.26)
        case "LOCK": return Color(red: 0.96, green: 0.34, blue: 0.46)
        case "Database": return Color(red: 0.98, green: 0.68, blue: 0.28)
        case "DNS": return Color(red: 0.66, green: 0.54, blue: 0.98)
        case "Workspace": return theme.accent
        case "RW", "TX": return theme.secondary
        default: return Color(red: 0.66, green: 0.54, blue: 0.98)
        }
    }

    private struct Layout {
        let leftNodes: [(String, Double)]
        let rightNodes: [(String, Double)]
        let activeFlows: [SankeyFlow]
    }

    private func computeLayout() -> Layout {
        var lTotals: [String: Double] = [:]
        for f in flows {
            lTotals[f.source, default: 0] += Double(max(1, f.weight))
        }
        var leftNodes = lTotals.sorted { $0.value == $1.value ? $0.key < $1.key : $0.value > $1.value }
        if leftNodes.count > 7 { leftNodes = Array(leftNodes.prefix(7)) }
        let lSet = Set(leftNodes.map(\.key))

        var active = flows.filter { lSet.contains($0.source) }
        var rTotals: [String: Double] = [:]
        for f in active {
            rTotals[f.target, default: 0] += Double(max(1, f.weight))
        }
        var rightNodes = rTotals.sorted { $0.value == $1.value ? $0.key < $1.key : $0.value > $1.value }
        if rightNodes.count > 7 { rightNodes = Array(rightNodes.prefix(7)) }
        let rSet = Set(rightNodes.map(\.key))
        active = active.filter { rSet.contains($0.target) }

        var lSum: [String: Double] = [:]
        var rSum: [String: Double] = [:]
        for f in active {
            lSum[f.source, default: 0] += Double(max(1, f.weight))
            rSum[f.target, default: 0] += Double(max(1, f.weight))
        }
        var finalLeft: [(String, Double)] = []
        for entry in leftNodes {
            if let sum = lSum[entry.key] {
                finalLeft.append((entry.key, sum))
            }
        }
        finalLeft.sort { a, b in
            a.1 == b.1 ? a.0 < b.0 : a.1 > b.1
        }
        var lIdx: [String: Int] = [:]
        for (idx, item) in finalLeft.enumerated() {
            lIdx[item.0] = idx
        }

        // Barycenter sort right nodes to minimize ribbon crossings
        func bary(_ name: String) -> Double {
            var num = 0.0
            var den = 0.0
            for f in active where f.target == name {
                if let i = lIdx[f.source] {
                    let w = Double(max(1, f.weight))
                    num += Double(i) * w
                    den += w
                }
            }
            return den > 0 ? num / den : 0
        }
        var finalRight: [(String, Double)] = []
        for entry in rightNodes {
            if let sum = rSum[entry.key] {
                finalRight.append((entry.key, sum))
            }
        }
        finalRight.sort { a, b in
            let ba = bary(a.0)
            let bb = bary(b.0)
            return abs(ba - bb) > 0.001 ? ba < bb : a.1 > b.1
        }
        var rIdx: [String: Int] = [:]
        for (idx, item) in finalRight.enumerated() {
            rIdx[item.0] = idx
        }
        active.sort {
            let la = lIdx[$0.source] ?? 99, lb = lIdx[$1.source] ?? 99
            if la != lb { return la < lb }
            return (rIdx[$0.target] ?? 99) < (rIdx[$1.target] ?? 99)
        }
        return Layout(leftNodes: finalLeft, rightNodes: finalRight, activeFlows: active)
    }

    private func fitText(_ text: String, maxChars: Int) -> String {
        if text.count <= maxChars { return text }
        return String(text.prefix(max(3, maxChars - 1))) + "…"
    }

    var body: some View {
        let layout = computeLayout()
        if layout.activeFlows.isEmpty {
            VStack(spacing: 8) {
                Image(systemName: "arrow.triangle.branch")
                    .font(.system(size: 24))
                    .foregroundStyle(theme.secondaryText.opacity(0.65))
                Text(emptyMessage)
                    .font(.caption)
                    .multilineTextAlignment(.center)
                    .foregroundStyle(theme.secondaryText)
            }
            .frame(maxWidth: .infinity, minHeight: 150)
            .padding()
            .background(RoundedRectangle(cornerRadius: 14).fill(Color.black.opacity(theme.isLight ? 0.05 : 0.25)))
        } else {
            VStack(spacing: 8) {
                Canvas { ctx, size in
                    let padY: CGFloat = 10
                    let padX: CGFloat = 6
                    let gap: CGFloat = 6
                    let availH = max(40, size.height - padY * 2)
                    // Spacious side columns so labels NEVER clip off left or right edges on iPhone!
                    let leftColW = max(78, min(140, size.width * 0.34))
                    let rightColW = max(92, min(168, size.width * 0.38))
                    let barW: CGFloat = 5.5
                    let lBarX = padX + leftColW
                    let rBarX = size.width - padX - rightColW - barW
                    let x0 = lBarX + barW + 1.5
                    let x1 = max(x0 + 24, rBarX - 1.5)
                    let mx = (x0 + x1) * 0.5
                    let maxLeftChars = max(9, Int((leftColW - 8) / 6.2))
                    let maxRightChars = max(10, Int((rightColW - 8) / 5.8))

                    func colRects(_ nodes: [(String, Double)]) -> [(CGFloat, CGFloat)] {
                        let n = max(1, nodes.count)
                        let usable = max(16, availH - gap * CGFloat(n - 1))
                        let minH = min(usable / CGFloat(n), 15)
                        let tot = max(1.0, nodes.reduce(0.0) { $0 + $1.1 })
                        var hs = nodes.map { max(minH, CGFloat($0.1 / tot) * usable) }
                        let sumH = hs.reduce(0, +)
                        if sumH > usable {
                            let s = usable / sumH
                            hs = hs.map { $0 * s }
                        }
                        var out: [(CGFloat, CGFloat)] = []
                        var cur = padY
                        for h in hs {
                            out.append((cur, cur + h))
                            cur += h + gap
                        }
                        return out
                    }

                    let lPos = colRects(layout.leftNodes)
                    let rPos = colRects(layout.rightNodes)
                    let lIdx = Dictionary(uniqueKeysWithValues: layout.leftNodes.enumerated().map { ($0.element.0, $0.offset) })
                    let rIdx = Dictionary(uniqueKeysWithValues: layout.rightNodes.enumerated().map { ($0.element.0, $0.offset) })
                    var lCur = lPos.map(\.0)
                    var rCur = rPos.map(\.0)

                    // 1. Draw smooth cubic Bézier ribbons
                    for f in layout.activeFlows {
                        guard let li = lIdx[f.source], let ri = rIdx[f.target] else { continue }
                        let wt = Double(max(1, f.weight))
                        let lSpan = (lPos[li].1 - lPos[li].0) * CGFloat(wt / max(1, layout.leftNodes[li].1))
                        let rSpan = (rPos[ri].1 - rPos[ri].0) * CGFloat(wt / max(1, layout.rightNodes[ri].1))
                        let y0t = lCur[li]
                        let y0b = min(lPos[li].1, y0t + lSpan)
                        lCur[li] = y0b
                        let y1t = rCur[ri]
                        let y1b = min(rPos[ri].1, y1t + rSpan)
                        rCur[ri] = y1b

                        let isFocused = selectedNode == nil || selectedNode == f.source || selectedNode == f.target
                        let baseColor = Self.tagColor(f.tag, theme: theme)
                        let fillOpacity = isFocused ? 0.46 : 0.09
                        let edgeOpacity = isFocused ? 0.88 : 0.16

                        var ribbon = Path()
                        ribbon.move(to: CGPoint(x: x0, y: y0t))
                        ribbon.addCurve(to: CGPoint(x: x1, y: y1t), control1: CGPoint(x: mx, y: y0t), control2: CGPoint(x: mx, y: y1t))
                        ribbon.addLine(to: CGPoint(x: x1, y: y1b))
                        ribbon.addCurve(to: CGPoint(x: x0, y: y0b), control1: CGPoint(x: mx, y: y1b), control2: CGPoint(x: mx, y: y0b))
                        ribbon.closeSubpath()
                        ctx.fill(ribbon, with: .color(baseColor.opacity(fillOpacity)))

                        var topEdge = Path()
                        topEdge.move(to: CGPoint(x: x0, y: y0t))
                        topEdge.addCurve(to: CGPoint(x: x1, y: y1t), control1: CGPoint(x: mx, y: y0t), control2: CGPoint(x: mx, y: y1t))
                        ctx.stroke(topEdge, with: .color(baseColor.opacity(edgeOpacity)), lineWidth: 1.0)
                    }

                    // 2. Draw glowing node bars & cleanly fitted labels inside clipped bounds
                    for (i, node) in layout.leftNodes.enumerated() {
                        let (yt, yb) = lPos[i]
                        let col = Self.nodePalette[i % Self.nodePalette.count]
                        let dim = selectedNode != nil && selectedNode != node.0
                        let rect = CGRect(x: lBarX, y: yt, width: barW, height: max(5, yb - yt))
                        ctx.fill(Path(roundedRect: rect, cornerRadius: 2.5), with: .color(col.opacity(dim ? 0.35 : 1.0)))
                        let lbl = fitText(node.0, maxChars: maxLeftChars)
                        let txt = Text(lbl)
                            .font(.system(size: 10.5, weight: .semibold))
                            .foregroundStyle(theme.primaryText.opacity(dim ? 0.42 : 0.96))
                        let resolved = ctx.resolve(txt)
                        let midY = (yt + yb) * 0.5
                        let labelRect = CGRect(x: padX, y: midY - 9, width: max(20, leftColW - 6), height: 18)
                        ctx.drawLayer { lctx in
                            lctx.clip(to: Path(labelRect))
                            lctx.draw(resolved, at: CGPoint(x: lBarX - 6, y: midY), anchor: .trailing)
                        }
                    }

                    for (i, node) in layout.rightNodes.enumerated() {
                        let (yt, yb) = rPos[i]
                        let tag = layout.activeFlows.first(where: { $0.target == node.0 })?.tag ?? ""
                        let col = Self.tagColor(tag, theme: theme)
                        let dim = selectedNode != nil && selectedNode != node.0
                        let rect = CGRect(x: rBarX, y: yt, width: barW, height: max(5, yb - yt))
                        ctx.fill(Path(roundedRect: rect, cornerRadius: 2.5), with: .color(col.opacity(dim ? 0.35 : 1.0)))
                        let lbl = fitText(node.0, maxChars: maxRightChars)
                        let txt = Text(lbl)
                            .font(.system(size: 9.8, weight: .bold, design: .monospaced))
                            .foregroundStyle(theme.primaryText.opacity(dim ? 0.42 : 0.96))
                        let resolved = ctx.resolve(txt)
                        let midY = (yt + yb) * 0.5
                        let labelRect = CGRect(x: rBarX + barW + 6, y: midY - 9, width: max(20, rightColW - 6), height: 18)
                        ctx.drawLayer { rctx in
                            rctx.clip(to: Path(labelRect))
                            rctx.draw(resolved, at: CGPoint(x: rBarX + barW + 6, y: midY), anchor: .leading)
                        }
                    }
                }
                .frame(height: height)
                .padding(6)
                .background(RoundedRectangle(cornerRadius: 14).fill(Color.black.opacity(theme.isLight ? 0.05 : 0.28)))

                // Interactive filter chips to isolate any Process node's ribbons
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: {
                        #if os(tvOS)
                        return 10
                        #else
                        return 6
                        #endif
                    }()) {
                        Button {
                            selectedNode = nil
                        } label: {
                            Text("All")
                                #if os(tvOS)
                                .font(.system(size: 15, weight: .bold))
                                .padding(.horizontal, 14)
                                .padding(.vertical, 8)
                                #else
                                .font(.system(size: 11, weight: .semibold))
                                .padding(.horizontal, 10)
                                .padding(.vertical, 5)
                                #endif
                                .lineLimit(1)
                                .fixedSize(horizontal: true, vertical: false)
                                .background(Capsule().fill(selectedNode == nil ? theme.accent : Color.white.opacity(0.09)))
                                .foregroundStyle(selectedNode == nil ? .white : theme.primaryText)
                        }
                        .ostatButtonStyle()
                        ForEach(layout.leftNodes, id: \.0) { name, _ in
                            let on = selectedNode == name
                            Button {
                                selectedNode = on ? nil : name
                            } label: {
                                Text(name)
                                    #if os(tvOS)
                                    .font(.system(size: 15, weight: .bold))
                                    .padding(.horizontal, 14)
                                    .padding(.vertical, 8)
                                    #else
                                    .font(.system(size: 11, weight: .semibold))
                                    .padding(.horizontal, 10)
                                    .padding(.vertical, 5)
                                    #endif
                                    .lineLimit(1)
                                    .fixedSize(horizontal: true, vertical: false)
                                    .background(Capsule().fill(on ? theme.accent : Color.white.opacity(0.09)))
                                    .foregroundStyle(on ? .white : theme.primaryText)
                            }
                            .ostatButtonStyle()
                        }
                    }
                    .padding(.vertical, 4)
                    .padding(.horizontal, 2)
                }

                // Clear readable summary when a node is selected
                if let sel = selectedNode {
                    let matched = layout.activeFlows.filter { $0.source == sel || $0.target == sel }
                    VStack(alignment: .leading, spacing: 4) {
                        Text("\(sel) → \(matched.count) connected")
                            #if os(tvOS)
                            .font(.system(size: 15, weight: .bold))
                            #else
                            .font(.system(size: 11, weight: .bold))
                            #endif
                            .foregroundStyle(theme.accent)
                        Text(matched.map(\.target).joined(separator: "  ·  "))
                            #if os(tvOS)
                            .font(.system(size: 14, design: .monospaced))
                            #else
                            .font(.system(size: 10.5, design: .monospaced))
                            #endif
                            .foregroundStyle(theme.secondaryText)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(10)
                    .background(RoundedRectangle(cornerRadius: 10).fill(theme.accent.opacity(0.10)))
                }
            }
        }
    }
}

// MARK: - Storage Category Palette + Gross Storage Breakdown Bar

enum StorageCategoryPalette {
    static func color(for category: String) -> Color {
        switch category.lowercased() {
        case let s where s.contains("system") && !s.contains("data"):
            return Color(red: 0.48, green: 0.56, blue: 0.98)
        case let s where s.contains("app"):
            return Color(red: 0.24, green: 0.66, blue: 1.0)
        case let s where s.contains("dev") || s.contains("history") || s.contains("db"):
            return Color(red: 0.72, green: 0.46, blue: 0.98)
        case let s where s.contains("doc"):
            return Color(red: 0.28, green: 0.84, blue: 0.58)
        case let s where s.contains("media"):
            return Color(red: 0.96, green: 0.42, blue: 0.64)
        case let s where s.contains("cache") || s.contains("temp"):
            return Color(red: 0.98, green: 0.68, blue: 0.26)
        case let s where s.contains("archive"):
            return Color(red: 0.30, green: 0.82, blue: 0.90)
        default:
            return Color(red: 0.62, green: 0.66, blue: 0.76)
        }
    }
}

struct StorageBreakdownBarView: View {
    let breakdown: StorageBreakdown
    let theme: OStatTheme

    var body: some View {
        let total = Double(max(1, breakdown.total_bytes))
        VStack(alignment: .leading, spacing: 10) {
            GeometryReader { geo in
                HStack(spacing: 1.5) {
                    ForEach(breakdown.categories) { cat in
                        let frac = max(0.015, Double(cat.bytes) / total)
                        RoundedRectangle(cornerRadius: 3, style: .continuous)
                            .fill(StorageCategoryPalette.color(for: cat.label))
                            .frame(width: max(4, (geo.size.width - CGFloat(breakdown.categories.count) * 1.5) * CGFloat(frac)))
                    }
                    Spacer(minLength: 0)
                }
                .padding(2)
                .background(
                    RoundedRectangle(cornerRadius: 7, style: .continuous)
                        .fill(Color.white.opacity(theme.isLight ? 0.4 : 0.10))
                )
            }
            .frame(height: {
                #if os(tvOS)
                return 24
                #elseif os(visionOS)
                return 20
                #else
                return 18
                #endif
            }())

            // Clean 2-column legend grid
            LazyVGrid(columns: [GridItem(.flexible(), spacing: 12), GridItem(.flexible(), spacing: 12)], alignment: .leading, spacing: {
                #if os(tvOS)
                return 14
                #elseif os(visionOS)
                return 11
                #else
                return 8
                #endif
            }()) {
                ForEach(breakdown.categories) { cat in
                    let dispLabel: String = {
                        #if os(tvOS)
                        return cat.label.replacingOccurrences(of: "iOS System", with: "tvOS System")
                        #elseif os(visionOS)
                        return cat.label.replacingOccurrences(of: "iOS System", with: "visionOS System")
                        #else
                        return cat.label
                        #endif
                    }()
                    HStack(spacing: {
                        #if os(tvOS)
                        return 10
                        #else
                        return 6
                        #endif
                    }()) {
                        Circle()
                            .fill(StorageCategoryPalette.color(for: cat.label))
                            #if os(tvOS)
                            .frame(width: 12, height: 12)
                            #else
                            .frame(width: 8, height: 8)
                            #endif
                        VStack(alignment: .leading, spacing: 2) {
                            Text(dispLabel)
                                #if os(tvOS)
                                .font(.system(size: 18, weight: .bold))
                                #elseif os(visionOS)
                                .font(.system(size: 13.5, weight: .bold))
                                #else
                                .font(.system(size: 11, weight: .semibold))
                                #endif
                                .lineLimit(1)
                            Text("\(OStatFmt.bytes(cat.bytes)) · \(String(format: "%.1f%%", cat.pct))")
                                #if os(tvOS)
                                .font(.system(size: 15, weight: .medium, design: .monospaced))
                                #elseif os(visionOS)
                                .font(.system(size: 11.5, weight: .medium, design: .monospaced))
                                #else
                                .font(.system(size: 10, design: .monospaced))
                                #endif
                                .foregroundStyle(theme.secondaryText)
                                .lineLimit(1)
                        }
                    }
                }
                // Free space entry
                HStack(spacing: {
                    #if os(tvOS)
                    return 10
                    #else
                    return 6
                    #endif
                }()) {
                    Circle()
                        .fill(Color.white.opacity(0.28))
                        #if os(tvOS)
                        .frame(width: 12, height: 12)
                        #else
                        .frame(width: 8, height: 8)
                        #endif
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Free Space")
                            #if os(tvOS)
                            .font(.system(size: 18, weight: .bold))
                            #elseif os(visionOS)
                            .font(.system(size: 13.5, weight: .bold))
                            #else
                            .font(.system(size: 11, weight: .semibold))
                            #endif
                            .lineLimit(1)
                        let freePct = (Double(breakdown.free_bytes) / total) * 100.0
                        Text("\(OStatFmt.bytes(breakdown.free_bytes)) · \(String(format: "%.1f%%", freePct))")
                            #if os(tvOS)
                            .font(.system(size: 15, weight: .medium, design: .monospaced))
                            #elseif os(visionOS)
                            .font(.system(size: 11.5, weight: .medium, design: .monospaced))
                            #else
                            .font(.system(size: 10, design: .monospaced))
                            #endif
                            .foregroundStyle(theme.secondaryText)
                            .lineLimit(1)
                    }
                }
            }
        }
    }
}

// MARK: - Interactive Squarified Storage Treemap

struct SpaceTreemapView: View {
    let rects: [TreemapRect]
    let theme: OStatTheme
    var height: CGFloat = 250
    @Binding var selectedRect: TreemapRect?
    var onOpenTile: ((TreemapRect) -> Void)? = nil

    var body: some View {
        if rects.isEmpty {
            VStack(spacing: 8) {
                Image(systemName: "square.grid.3x3.topleft.filled")
                    .font(.system(size: 26))
                    .foregroundStyle(theme.secondaryText.opacity(0.65))
                #if os(tvOS)
                Text("Select Scan Storage to build an interactive storage treemap.")
                    .font(.system(size: 18, weight: .medium))
                    .multilineTextAlignment(.center)
                    .foregroundStyle(theme.secondaryText)
                #else
                Text("Tap Scan to build an interactive storage treemap.")
                    .font(.caption)
                    .multilineTextAlignment(.center)
                    .foregroundStyle(theme.secondaryText)
                #endif
            }
            .frame(maxWidth: .infinity, minHeight: 160)
            .padding()
            .background(RoundedRectangle(cornerRadius: 14).fill(Color.black.opacity(theme.isLight ? 0.05 : 0.25)))
        } else {
            GeometryReader { geo in
                let sz = geo.size
                ZStack {
                    Canvas { ctx, size in
                        for r in rects {
                            let rx = CGFloat(r.x) * size.width
                            let ry = CGFloat(r.y) * size.height
                            let rw = max(2, CGFloat(r.w) * size.width)
                            let rh = max(2, CGFloat(r.h) * size.height)
                            let tile = CGRect(x: rx + 1, y: ry + 1, width: max(1, rw - 2), height: max(1, rh - 2))
                            let base = StorageCategoryPalette.color(for: r.category)
                            let isSel = selectedRect?.id == r.id

                            let path = Path(roundedRect: tile, cornerRadius: min(5, min(tile.width, tile.height) * 0.18))
                            // Cushioned Liquid Glass tile gradient
                            let grad = Gradient(colors: [
                                base.opacity(isSel ? 0.98 : 0.86),
                                base.opacity(isSel ? 0.72 : 0.48),
                            ])
                            ctx.fill(
                                path,
                                with: .linearGradient(
                                    grad,
                                    startPoint: CGPoint(x: tile.minX, y: tile.minY),
                                    endPoint: CGPoint(x: tile.maxX, y: tile.maxY)
                                )
                            )
                            // Specular top highlight rim
                            ctx.stroke(
                                path,
                                with: .color(isSel ? Color.white : Color.white.opacity(0.28)),
                                lineWidth: isSel ? 2.0 : 0.8
                            )

                            // Crisp label inside tiles large enough to read
                            if tile.width >= 52 && tile.height >= 26 {
                                let maxChars = max(5, Int((tile.width - 10) / 6.2))
                                let shortName = r.name.count > maxChars
                                    ? String(r.name.prefix(maxChars - 1)) + "…"
                                    : r.name
                                let nameTxt = Text(shortName)
                                    .font(.system(size: tile.height > 44 ? 10.5 : 9.0, weight: .bold))
                                    .foregroundStyle(.white)
                                let sizeTxt = Text(OStatFmt.bytes(r.bytes))
                                    .font(.system(size: 8.5, weight: .semibold, design: .monospaced))
                                    .foregroundStyle(Color.white.opacity(0.86))
                                ctx.drawLayer { tctx in
                                    tctx.clip(to: Path(tile.insetBy(dx: 3, dy: 2)))
                                    tctx.draw(tctx.resolve(nameTxt), at: CGPoint(x: tile.minX + 5, y: tile.minY + 5), anchor: .topLeading)
                                    if tile.height >= 36 {
                                        tctx.draw(tctx.resolve(sizeTxt), at: CGPoint(x: tile.minX + 5, y: tile.minY + 19), anchor: .topLeading)
                                    }
                                }
                            }
                        }
                    }
                    .contentShape(Rectangle())
                    #if !os(tvOS)
                    .onTapGesture { location in
                        let nx = Double(location.x / max(1, sz.width))
                        let ny = Double(location.y / max(1, sz.height))
                        if let hit = rects.first(where: { nx >= $0.x && nx <= $0.x + $0.w && ny >= $0.y && ny <= $0.y + $0.h }) {
                            if selectedRect?.path == hit.path, let onOpenTile {
                                onOpenTile(hit)
                            } else {
                                withAnimation(.easeInOut(duration: 0.16)) {
                                    selectedRect = hit
                                }
                            }
                        }
                    }
                    #endif
                }
            }
            .frame(height: height)
            .padding(6)
            .background(RoundedRectangle(cornerRadius: 14).fill(Color.black.opacity(theme.isLight ? 0.08 : 0.35)))
        }
    }
}

#if os(watchOS)
extension View {
    func ostatButtonStyle(cornerRadius: CGFloat = 999, focusScale: CGFloat = 1.04) -> some View {
        self.buttonStyle(.plain)
    }
}
#endif
