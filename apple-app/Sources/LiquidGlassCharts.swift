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
        let titleSize: CGFloat = 15
        let trailingSize: CGFloat = 16
        let cardPad: CGFloat = 22
        let cardSpacing: CGFloat = 14
        let cornerR: CGFloat = 22
        #else
        let titleSize: CGFloat = 11
        let trailingSize: CGFloat = 12
        let cardPad: CGFloat = 14
        let cardSpacing: CGFloat = 10
        let cornerR: CGFloat = 18
        #endif
        VStack(alignment: .leading, spacing: cardSpacing) {
            if title != nil || trailing != nil {
                HStack {
                    if let title {
                        Text(title.uppercased())
                            .font(.system(size: titleSize, weight: .bold, design: .rounded))
                            .foregroundStyle(theme.accent)
                            .tracking(0.8)
                    }
                    Spacer()
                    if let trailing {
                        Text(trailing)
                            .font(.system(size: trailingSize, weight: .semibold, design: .monospaced))
                            .foregroundStyle(theme.primaryText)
                            .lineLimit(1)
                    }
                }
            }
            content()
        }
        .padding(cardPad)
        .background(
            RoundedRectangle(cornerRadius: cornerR, style: .continuous)
                .fill(.ultraThinMaterial)
                .overlay(
                    RoundedRectangle(cornerRadius: cornerR, style: .continuous)
                        .fill(theme.cardFill)
                )
                .overlay(
                    RoundedRectangle(cornerRadius: cornerR, style: .continuous)
                        .strokeBorder(
                            LinearGradient(
                                colors: [Color.white.opacity(theme.isLight ? 0.9 : 0.32), theme.cardBorder.opacity(0.4)],
                                startPoint: .top,
                                endPoint: .bottom
                            ),
                            lineWidth: 1
                        )
                )
        )
        .shadow(color: Color.black.opacity(theme.isLight ? 0.08 : 0.25), radius: 14, y: 6)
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

    var body: some View {
        ZStack {
            Circle()
                .stroke(track, lineWidth: lineWidth)
            Circle()
                .trim(from: 0, to: CGFloat(max(0, min(1, fraction))))
                .stroke(tint, style: StrokeStyle(lineWidth: lineWidth, lineCap: .round))
                .rotationEffect(.degrees(-90))
                .animation(.easeOut(duration: 0.35), value: fraction)
            VStack(spacing: 1) {
                Text(valueText)
                    .font(.system(size: 13, weight: .bold, design: .monospaced))
                    .foregroundStyle(textColor)
                if !label.isEmpty {
                    Text(label)
                        .font(.system(size: 9, weight: .semibold))
                        .foregroundStyle(textColor.opacity(0.65))
                }
            }
        }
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

                    // Subtle horizontal grid
                    for g in [0.33, 0.66] {
                        let y = size.height * (1.0 - g)
                        var p = Path()
                        p.move(to: CGPoint(x: 0, y: y))
                        p.addLine(to: CGPoint(x: size.width, y: y))
                        ctx.stroke(p, with: .color(.white.opacity(0.08)), lineWidth: 0.6)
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
            ctx.stroke(mid, with: .color(.white.opacity(0.14)), lineWidth: 0.7)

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
