#if os(iOS)
import AVFoundation
import AVKit
import CoreGraphics
import CoreMedia
import CoreVideo
import Foundation
import SwiftUI
import UIKit

/// Always-On-Top Picture-in-Picture (PiP) Floating Telemetry HUD for iPadOS & iOS (Power Edition).
/// Renders live 1 Hz Liquid Glass status bar frames (Overview Rings, stacked CPU histogram,
/// Memory, Storage, Network ↓/↑, VPN badge, and Battery) into an AVSampleBufferDisplayLayer
/// hosted by AVPictureInPictureController so telemetry floats over ANY fullscreen app.
@MainActor
final class PipHudManager: NSObject, ObservableObject {
    static let shared = PipHudManager()

    @Published private(set) var isActive: Bool = false
    @Published private(set) var isSupported: Bool = AVPictureInPictureController.isPictureInPictureSupported()
    @Published private(set) var lastError: String? = nil

    private var pipController: AVPictureInPictureController?
    private var displayLayer: AVSampleBufferDisplayLayer?
    private var hostView: UIView?
    private var renderTimer: Timer?
    private weak var boundEngine: OStatEngine?

    // 1280x400 crisp retina wide HUD aspect ratio (3.2:1 — sleek floating status bar pill)
    private let pixelWidth = 1280
    private let pixelHeight = 400
    private var frameCount: Int64 = 0

    private override init() {
        super.init()
    }

    func toggle(engine: OStatEngine) {
        if isActive {
            stop()
        } else {
            start(engine: engine)
        }
    }

    func start(engine: OStatEngine) {
        guard AVPictureInPictureController.isPictureInPictureSupported() else {
            lastError = "Picture-in-Picture is not supported on this device."
            return
        }
        boundEngine = engine
        lastError = nil

        // Mix with others so Music / YouTube / Podcasts are NEVER paused or ducked.
        do {
            let session = AVAudioSession.sharedInstance()
            try session.setCategory(.playback, mode: .default, options: [.mixWithOthers])
            try session.setActive(true)
        } catch {
            lastError = "Audio session setup failed: \(error.localizedDescription)"
        }

        ensureHostAndController()

        // Enqueue 2 initial frames so the sample buffer display layer is immediately ready
        enqueueCurrentFrame()
        enqueueCurrentFrame()

        startRenderTimer()

        // Slight delay ensures AVPictureInPictureController registers the newly enqueued frame
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.12) { [weak self] in
            guard let self, let pip = self.pipController else { return }
            if pip.isPictureInPicturePossible {
                pip.startPictureInPicture()
            } else {
                // Retry once after AVKit finishes validating the sample buffer layer
                self.enqueueCurrentFrame()
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) { [weak self] in
                    guard let self, let pip = self.pipController else { return }
                    if pip.isPictureInPicturePossible {
                        pip.startPictureInPicture()
                    } else {
                        self.lastError = "PiP unavailable (check Settings → Multitasking & Gestures → Start PiP Automatically)."
                        self.stopRenderTimer()
                    }
                }
            }
        }
    }

    func stop() {
        stopRenderTimer()
        if let pip = pipController, pip.isPictureInPictureActive {
            pip.stopPictureInPicture()
        }
        teardownController()
        isActive = false
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }

    private func teardownController() {
        pipController?.delegate = nil
        pipController = nil
        displayLayer?.sampleBufferRenderer.flush(removingDisplayedImage: true)
        displayLayer?.removeFromSuperlayer()
        displayLayer = nil
        hostView?.removeFromSuperview()
        hostView = nil
    }

    private func ensureHostAndController() {
        guard let window = activeKeyWindow() else { return }

        if hostView == nil || hostView?.window == nil {
            hostView?.removeFromSuperview()
            let view = UIView(frame: CGRect(x: 0, y: 0, width: 160, height: 50))
            view.backgroundColor = .clear
            view.isUserInteractionEnabled = false
            view.alpha = 0.01 // Non-zero alpha required for UIKit to treat layer as renderable for PiP

            let layer = AVSampleBufferDisplayLayer()
            layer.frame = view.bounds
            layer.videoGravity = .resizeAspect
            view.layer.addSublayer(layer)

            window.addSubview(view)
            self.hostView = view
            self.displayLayer = layer

            let contentSource = AVPictureInPictureController.ContentSource(
                sampleBufferDisplayLayer: layer,
                playbackDelegate: self
            )
            let controller = AVPictureInPictureController(contentSource: contentSource)
            controller.delegate = self
            controller.requiresLinearPlayback = true
            // Strictly explicit-only: NEVER auto-start PiP when switching away from OpenStatMenus!
            controller.canStartPictureInPictureAutomaticallyFromInline = false
            self.pipController = controller
        }
    }

    private func activeKeyWindow() -> UIWindow? {
        UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .filter { $0.activationState == .foregroundActive || $0.activationState == .foregroundInactive }
            .flatMap { $0.windows }
            .first { $0.isKeyWindow }
            ?? UIApplication.shared.connectedScenes
                .compactMap { $0 as? UIWindowScene }
                .flatMap { $0.windows }
                .first
    }

    private func startRenderTimer() {
        stopRenderTimer()
        let timer = Timer.scheduledTimer(withTimeInterval: 1.0, repeats: true) { [weak self] _ in
            Task { @MainActor in
                self?.enqueueCurrentFrame()
            }
        }
        RunLoop.main.add(timer, forMode: .common)
        renderTimer = timer
    }

    private func stopRenderTimer() {
        renderTimer?.invalidate()
        renderTimer = nil
    }

    private func enqueueCurrentFrame() {
        guard let layer = displayLayer else { return }
        if layer.status == .failed {
            layer.flush()
        }
        guard let pb = renderHudPixelBuffer() else { return }
        guard let sample = makeSampleBuffer(from: pb) else { return }
        layer.sampleBufferRenderer.enqueue(sample)
    }

    // MARK: - CoreGraphics Liquid Glass HUD Renderer

    private func renderHudPixelBuffer() -> CVPixelBuffer? {
        let attrs: [CFString: Any] = [
            kCVPixelBufferCGImageCompatibilityKey: true,
            kCVPixelBufferCGBitmapContextCompatibilityKey: true,
            kCVPixelBufferIOSurfacePropertiesKey: [:]
        ]
        var pixelBuffer: CVPixelBuffer?
        let status = CVPixelBufferCreate(
            kCFAllocatorDefault,
            pixelWidth,
            pixelHeight,
            kCVPixelFormatType_32BGRA,
            attrs as CFDictionary,
            &pixelBuffer
        )
        guard status == kCVReturnSuccess, let pb = pixelBuffer else { return nil }

        CVPixelBufferLockBaseAddress(pb, [])
        defer { CVPixelBufferUnlockBaseAddress(pb, []) }

        guard let base = CVPixelBufferGetBaseAddress(pb) else { return nil }
        let bytesPerRow = CVPixelBufferGetBytesPerRow(pb)
        let colorSpace = CGColorSpaceCreateDeviceRGB()
        let bitmapInfo = CGBitmapInfo.byteOrder32Little.rawValue | CGImageAlphaInfo.premultipliedFirst.rawValue

        guard let ctx = CGContext(
            data: base,
            width: pixelWidth,
            height: pixelHeight,
            bitsPerComponent: 8,
            bytesPerRow: bytesPerRow,
            space: colorSpace,
            bitmapInfo: bitmapInfo
        ) else { return nil }

        // Flip to top-left coordinate system for crisp UIKit text drawing
        ctx.translateBy(x: 0, y: CGFloat(pixelHeight))
        ctx.scaleBy(x: 1, y: -1)

        UIGraphicsPushContext(ctx)
        defer { UIGraphicsPopContext() }

        drawHud(in: ctx, size: CGSize(width: pixelWidth, height: pixelHeight))
        return pb
    }

    private func drawHud(in ctx: CGContext, size: CGSize) {
        let w = size.width
        let h = size.height

        let snap = boundEngine?.snapshot
        let cpuPct = snap?.cpu.total_pct ?? 0
        let memPct = snap?.memory.used_pct ?? 0
        let ssdPct = snap?.disks.volumes.first?.used_pct ?? 0
        let batPct = boundEngine?.nativeBatteryPct ?? 100
        let charging = boundEngine?.nativeBatteryCharging ?? false
        let rxRate = snap?.network.total_rx_bytes_per_sec ?? 0
        let txRate = snap?.network.total_tx_bytes_per_sec ?? 0
        let vpnOn = boundEngine?.vpnActive ?? false
        let thermal = boundEngine?.thermalLabel ?? "Nominal"
        let cpuHist = Array((boundEngine?.cpuHistory ?? []).suffix(18))

        // Background: Deep Liquid Glass midnight sapphire gradient
        let bgColors = [
            UIColor(red: 0.05, green: 0.07, blue: 0.14, alpha: 1).cgColor,
            UIColor(red: 0.09, green: 0.11, blue: 0.21, alpha: 1).cgColor
        ]
        if let grad = CGGradient(colorsSpace: CGColorSpaceCreateDeviceRGB(), colors: bgColors as CFArray, locations: [0, 1]) {
            ctx.drawLinearGradient(grad, start: .zero, end: CGPoint(x: w, y: h), options: [])
        }

        // Specular top glass highlight
        let cardRect = CGRect(x: 16, y: 16, width: w - 32, height: h - 32)
        let cardPath = UIBezierPath(roundedRect: cardRect, cornerRadius: 42)
        UIColor(white: 1.0, alpha: 0.05).setFill()
        cardPath.fill()
        UIColor(red: 0.42, green: 0.68, blue: 1.0, alpha: 0.28).setStroke()
        cardPath.lineWidth = 3
        cardPath.stroke()

        // 1. Left Hero: Triple Concentric Overview Rings (CPU · MEM · BAT)
        let ringCenter = CGPoint(x: 158, y: h * 0.5)
        drawRing(ctx: ctx, center: ringCenter, radius: 108, width: 20, fraction: cpuPct / 100.0,
                 color: UIColor(red: 0.36, green: 0.64, blue: 1.0, alpha: 1))
        drawRing(ctx: ctx, center: ringCenter, radius: 80, width: 18, fraction: memPct / 100.0,
                 color: UIColor(red: 0.96, green: 0.38, blue: 0.58, alpha: 1))
        drawRing(ctx: ctx, center: ringCenter, radius: 54, width: 16, fraction: batPct / 100.0,
                 color: UIColor(red: 0.26, green: 0.86, blue: 0.56, alpha: 1))

        drawCenteredText(
            String(format: "%.0f%%", cpuPct),
            center: CGPoint(x: ringCenter.x, y: ringCenter.y - 8),
            font: .monospacedSystemFont(ofSize: 34, weight: .bold),
            color: .white
        )
        drawCenteredText(
            "CPU",
            center: CGPoint(x: ringCenter.x, y: ringCenter.y + 22),
            font: .systemFont(ofSize: 17, weight: .bold),
            color: UIColor(white: 0.72, alpha: 1)
        )

        // 2. Top-Middle: Brand + Thermal + VPN Pill
        drawText(
            "OpenStatMenus",
            at: CGPoint(x: 306, y: 40),
            font: .systemFont(ofSize: 28, weight: .bold),
            color: UIColor(red: 0.52, green: 0.75, blue: 1.0, alpha: 1)
        )

        var badgeX: CGFloat = 560
        if vpnOn {
            drawPillBadge(
                text: "VPN ON",
                origin: CGPoint(x: badgeX, y: 42),
                bg: UIColor(red: 0.20, green: 0.84, blue: 0.58, alpha: 0.24),
                fg: UIColor(red: 0.32, green: 0.92, blue: 0.66, alpha: 1)
            )
            badgeX += 132
        }
        drawPillBadge(
            text: thermal.uppercased(),
            origin: CGPoint(x: badgeX, y: 42),
            bg: UIColor(white: 1.0, alpha: 0.09),
            fg: UIColor(white: 0.82, alpha: 1)
        )

        // Clock at top-right
        let df = DateFormatter()
        df.timeStyle = .short
        let timeStr = df.string(from: Date())
        drawRightText(
            timeStr,
            rightTop: CGPoint(x: w - 44, y: 44),
            font: .monospacedSystemFont(ofSize: 26, weight: .bold),
            color: UIColor(white: 0.85, alpha: 1)
        )

        // 3. Middle Row: Live 18-Bar Stacked CPU Histogram + Metric Cards (MEM · SSD · BAT)
        let sparkRect = CGRect(x: 306, y: 102, width: 310, height: 148)
        let sparkPath = UIBezierPath(roundedRect: sparkRect, cornerRadius: 22)
        UIColor(white: 1.0, alpha: 0.06).setFill()
        sparkPath.fill()

        drawText(
            String(format: "CPU  %.0f%%", cpuPct),
            at: CGPoint(x: sparkRect.minX + 18, y: sparkRect.minY + 12),
            font: .monospacedSystemFont(ofSize: 23, weight: .bold),
            color: UIColor(red: 0.42, green: 0.68, blue: 1.0, alpha: 1)
        )

        let barArea = CGRect(x: sparkRect.minX + 16, y: sparkRect.minY + 48, width: sparkRect.width - 32, height: 86)
        let bars = 18
        let gap: CGFloat = 5
        let barW = (barArea.width - CGFloat(bars - 1) * gap) / CGFloat(bars)
        for i in 0..<bars {
            let offset = bars - cpuHist.count
            let pair: (Double, Double) = i >= offset ? cpuHist[i - offset] : (0, 0)
            let total = min(100.0, max(0.0, pair.0 + pair.1))
            let totalH = max(5.0, (CGFloat(total) / 100.0) * barArea.height)
            let sysH = min(totalH, (CGFloat(pair.1) / 100.0) * barArea.height)
            let userH = max(0, totalH - sysH)
            let bx = barArea.minX + CGFloat(i) * (barW + gap)

            // Track
            UIColor(white: 1.0, alpha: 0.06).setFill()
            UIBezierPath(roundedRect: CGRect(x: bx, y: barArea.minY, width: barW, height: barArea.height), cornerRadius: 3).fill()

            if userH > 0.5 {
                UIColor(red: 0.36, green: 0.64, blue: 1.0, alpha: 1).setFill()
                UIBezierPath(roundedRect: CGRect(x: bx, y: barArea.maxY - totalH, width: barW, height: userH), cornerRadius: 3).fill()
            }
            if sysH > 0.5 {
                UIColor(red: 0.96, green: 0.38, blue: 0.58, alpha: 1).setFill()
                UIBezierPath(roundedRect: CGRect(x: bx, y: barArea.maxY - sysH, width: barW, height: sysH), cornerRadius: 3).fill()
            }
        }

        // Metric Tiles: MEM · SSD · BAT
        let tileW: CGFloat = 194
        let tileY: CGFloat = 102
        let tileH: CGFloat = 148
        drawMetricTile(
            rect: CGRect(x: 634, y: tileY, width: tileW, height: tileH),
            label: "MEMORY",
            value: String(format: "%.0f%%", memPct),
            fraction: memPct / 100.0,
            tint: UIColor(red: 0.96, green: 0.38, blue: 0.58, alpha: 1)
        )
        drawMetricTile(
            rect: CGRect(x: 842, y: tileY, width: tileW, height: tileH),
            label: "STORAGE",
            value: String(format: "%.0f%%", ssdPct),
            fraction: ssdPct / 100.0,
            tint: UIColor(red: 0.30, green: 0.84, blue: 0.64, alpha: 1)
        )
        drawMetricTile(
            rect: CGRect(x: 1050, y: tileY, width: tileW, height: tileH),
            label: charging ? "BATTERY ⚡" : "BATTERY",
            value: String(format: "%.0f%%", batPct),
            fraction: batPct / 100.0,
            tint: UIColor(red: 0.26, green: 0.86, blue: 0.56, alpha: 1)
        )

        // 4. Bottom Strip: Live Network ↓ / ↑ Throughput + Health Score
        let bottomRect = CGRect(x: 306, y: 268, width: w - 342, height: 84)
        UIColor(white: 1.0, alpha: 0.06).setFill()
        UIBezierPath(roundedRect: bottomRect, cornerRadius: 20).fill()

        drawText(
            "NET  ↓ \(OStatFmt.rate(rxRate))   ·   ↑ \(OStatFmt.rate(txRate))",
            at: CGPoint(x: bottomRect.minX + 24, y: bottomRect.minY + 24),
            font: .monospacedSystemFont(ofSize: 28, weight: .bold),
            color: .white
        )

        if let score = snap?.insights?.health_score {
            let grade = snap?.insights?.grade ?? "Optimal"
            drawRightText(
                "HEALTH \(score) · \(grade)",
                rightTop: CGPoint(x: bottomRect.maxX - 24, y: bottomRect.minY + 26),
                font: .monospacedSystemFont(ofSize: 24, weight: .bold),
                color: score >= 80
                    ? UIColor(red: 0.30, green: 0.88, blue: 0.58, alpha: 1)
                    : UIColor(red: 0.99, green: 0.76, blue: 0.28, alpha: 1)
            )
        }
    }

    private func drawRing(ctx: CGContext, center: CGPoint, radius: CGFloat, width: CGFloat, fraction: Double, color: UIColor) {
        let start = -CGFloat.pi / 2
        let clamped = CGFloat(max(0.02, min(1.0, fraction)))
        let end = start + clamped * 2 * .pi

        ctx.saveGState()
        ctx.setLineWidth(width)
        ctx.setLineCap(.round)

        // Track
        ctx.setStrokeColor(color.withAlphaComponent(0.18).cgColor)
        ctx.addArc(center: center, radius: radius, startAngle: 0, endAngle: 2 * .pi, clockwise: false)
        ctx.strokePath()

        // Active arc
        ctx.setStrokeColor(color.cgColor)
        ctx.addArc(center: center, radius: radius, startAngle: start, endAngle: end, clockwise: false)
        ctx.strokePath()
        ctx.restoreGState()
    }

    private func drawMetricTile(rect: CGRect, label: String, value: String, fraction: Double, tint: UIColor) {
        UIColor(white: 1.0, alpha: 0.06).setFill()
        UIBezierPath(roundedRect: rect, cornerRadius: 22).fill()

        drawText(label, at: CGPoint(x: rect.minX + 18, y: rect.minY + 14),
                 font: .systemFont(ofSize: 19, weight: .bold), color: tint)
        drawText(value, at: CGPoint(x: rect.minX + 18, y: rect.minY + 46),
                 font: .monospacedSystemFont(ofSize: 44, weight: .bold), color: .white)

        let barRect = CGRect(x: rect.minX + 18, y: rect.maxY - 28, width: rect.width - 36, height: 12)
        UIColor(white: 1.0, alpha: 0.12).setFill()
        UIBezierPath(roundedRect: barRect, cornerRadius: 6).fill()

        let fillW = max(8, barRect.width * CGFloat(max(0, min(1, fraction))))
        tint.setFill()
        UIBezierPath(roundedRect: CGRect(x: barRect.minX, y: barRect.minY, width: fillW, height: barRect.height), cornerRadius: 6).fill()
    }

    private func drawPillBadge(text: String, origin: CGPoint, bg: UIColor, fg: UIColor) {
        let font = UIFont.monospacedSystemFont(ofSize: 19, weight: .heavy)
        let attrs: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: fg]
        let sz = (text as NSString).size(withAttributes: attrs)
        let pill = CGRect(x: origin.x, y: origin.y, width: sz.width + 24, height: sz.height + 10)
        bg.setFill()
        UIBezierPath(roundedRect: pill, cornerRadius: pill.height / 2).fill()
        (text as NSString).draw(at: CGPoint(x: pill.minX + 12, y: pill.minY + 5), withAttributes: attrs)
    }

    private func drawText(_ text: String, at pt: CGPoint, font: UIFont, color: UIColor) {
        let attrs: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: color]
        (text as NSString).draw(at: pt, withAttributes: attrs)
    }

    private func drawCenteredText(_ text: String, center: CGPoint, font: UIFont, color: UIColor) {
        let attrs: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: color]
        let sz = (text as NSString).size(withAttributes: attrs)
        (text as NSString).draw(at: CGPoint(x: center.x - sz.width / 2, y: center.y - sz.height / 2), withAttributes: attrs)
    }

    private func drawRightText(_ text: String, rightTop: CGPoint, font: UIFont, color: UIColor) {
        let attrs: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: color]
        let sz = (text as NSString).size(withAttributes: attrs)
        (text as NSString).draw(at: CGPoint(x: rightTop.x - sz.width, y: rightTop.y), withAttributes: attrs)
    }

    private func makeSampleBuffer(from pixelBuffer: CVPixelBuffer) -> CMSampleBuffer? {
        var formatDesc: CMVideoFormatDescription?
        let fmtStatus = CMVideoFormatDescriptionCreateForImageBuffer(
            allocator: kCFAllocatorDefault,
            imageBuffer: pixelBuffer,
            formatDescriptionOut: &formatDesc
        )
        guard fmtStatus == noErr, let desc = formatDesc else { return nil }

        frameCount += 1
        let now = CMTime(seconds: CACurrentMediaTime(), preferredTimescale: 600)
        var timing = CMSampleTimingInfo(
            duration: CMTime(value: 1, timescale: 1),
            presentationTimeStamp: now,
            decodeTimeStamp: .invalid
        )

        var sampleBuffer: CMSampleBuffer?
        let sbStatus = CMSampleBufferCreateForImageBuffer(
            allocator: kCFAllocatorDefault,
            imageBuffer: pixelBuffer,
            dataReady: true,
            makeDataReadyCallback: nil,
            refcon: nil,
            formatDescription: desc,
            sampleTiming: &timing,
            sampleBufferOut: &sampleBuffer
        )
        guard sbStatus == noErr, let sb = sampleBuffer else { return nil }

        if let attachments = CMSampleBufferGetSampleAttachmentsArray(sb, createIfNecessary: true) {
            let dict = unsafeBitCast(CFArrayGetValueAtIndex(attachments, 0), to: CFMutableDictionary.self)
            CFDictionarySetValue(
                dict,
                Unmanaged.passUnretained(kCMSampleAttachmentKey_DisplayImmediately).toOpaque(),
                Unmanaged.passUnretained(kCFBooleanTrue).toOpaque()
            )
        }
        return sb
    }
}

extension PipHudManager: AVPictureInPictureControllerDelegate {
    nonisolated func pictureInPictureControllerDidStartPictureInPicture(_ pictureInPictureController: AVPictureInPictureController) {
        Task { @MainActor in
            self.isActive = true
        }
    }

    nonisolated func pictureInPictureControllerDidStopPictureInPicture(_ pictureInPictureController: AVPictureInPictureController) {
        Task { @MainActor in
            self.isActive = false
            self.stopRenderTimer()
            self.teardownController()
            try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
        }
    }

    nonisolated func pictureInPictureController(_ pictureInPictureController: AVPictureInPictureController, failedToStartPictureInPictureWithError error: Error) {
        Task { @MainActor in
            self.isActive = false
            self.lastError = error.localizedDescription
            self.stopRenderTimer()
            self.teardownController()
        }
    }

    nonisolated func pictureInPictureController(
        _ pictureInPictureController: AVPictureInPictureController,
        restoreUserInterfaceForPictureInPictureStopWithCompletionHandler completionHandler: @escaping (Bool) -> Void
    ) {
        completionHandler(true)
    }
}

extension PipHudManager: AVPictureInPictureSampleBufferPlaybackDelegate {
    nonisolated func pictureInPictureController(_ pictureInPictureController: AVPictureInPictureController, setPlaying playing: Bool) {}

    nonisolated func pictureInPictureControllerTimeRangeForPlayback(_ pictureInPictureController: AVPictureInPictureController) -> CMTimeRange {
        CMTimeRange(start: .negativeInfinity, duration: .positiveInfinity)
    }

    nonisolated func pictureInPictureControllerIsPlaybackPaused(_ pictureInPictureController: AVPictureInPictureController) -> Bool {
        false
    }

    nonisolated func pictureInPictureController(_ pictureInPictureController: AVPictureInPictureController, didTransitionToRenderSize newRenderSize: CMVideoDimensions) {}

    nonisolated func pictureInPictureController(_ pictureInPictureController: AVPictureInPictureController, skipByInterval skipInterval: CMTime, completion completionHandler: @escaping () -> Void) {
        completionHandler()
    }
}
#endif
