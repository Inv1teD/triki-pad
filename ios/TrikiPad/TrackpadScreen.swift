import SwiftUI

struct TrackpadScreen: View {
    let model: PadModel
    @State private var help: Bool

    init(model: PadModel) {
        self.model = model
        _help = State(initialValue: model.demo == "trackpad-help")
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 10) {
                StatusLine(status: model.status)
                Spacer()
                CapsuleButton(title: "Gestures", icon: "questionmark") { help.toggle() }
                CapsuleButton(title: "Rotate", icon: "rotate.left", action: model.rotateByHand)
                CapsuleButton(title: "Done", action: model.leaveTrackpad)
            }
            .padding(.horizontal, 20)
            .padding(.vertical, 12)
            .zIndex(1)
            TrackpadSurface(model: model)
                .ignoresSafeArea(edges: [.bottom, .horizontal])
                .overlay(alignment: .bottom) {
                    if model.trackpadHint {
                        Text("Tap to click. Two fingers to scroll or right-click.")
                            .font(.subheadline)
                            .foregroundStyle(Theme.dim)
                            .multilineTextAlignment(.center)
                            .padding(.horizontal, 32)
                            .padding(.bottom, 20)
                            .allowsHitTesting(false)
                    }
                }
                .overlay {
                    if help { GestureList { help = false } }
                }
        }
    }
}

private struct GestureList: View {
    let close: () -> Void

    private static let rows: [(LocalizedStringKey, LocalizedStringKey)] = [
        ("Slide one finger", "Move the pointer"),
        ("Tap", "Click"),
        ("Tap with two fingers", "Right-click"),
        ("Hold one finger still", "Press and drag"),
        ("Slide two fingers", "Scroll"),
        ("Three fingers up", "Mission Control"),
        ("Three fingers down", "App windows"),
        ("Three fingers left or right", "Switch desktops"),
        ("Pinch with three fingers", "Apps"),
        ("Spread three fingers", "Show desktop"),
        ("Two fingers from the right edge", "Notification Center"),
    ]

    var body: some View {
        ScrollView {
            Grid(alignment: .leading, horizontalSpacing: 16, verticalSpacing: 14) {
                ForEach(Self.rows.indices, id: \.self) { index in
                    GridRow {
                        Text(Self.rows[index].0).foregroundStyle(Theme.dim)
                        Text(Self.rows[index].1).foregroundStyle(Theme.ink)
                    }
                    .accessibilityElement(children: .combine)
                }
            }
            .font(.subheadline)
            .padding(24)
            .frame(maxWidth: .infinity)
            .contentShape(.rect)
            .onTapGesture(perform: close)
        }
        .scrollBounceBehavior(.basedOnSize)
        .background(Theme.panel)
        .onTapGesture(perform: close)
        .accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape, close)
        .accessibilityAction(named: Text("Close"), close)
    }
}

private struct TrackpadSurface: UIViewRepresentable {
    let model: PadModel

    func makeUIView(context: Context) -> TrackpadUIView {
        TrackpadUIView(model: model)
    }

    func updateUIView(_ view: TrackpadUIView, context: Context) {}
}

final class TrackpadUIView: UIView {
    private static let millimetresPerPoint = 25.4 * 3 / 460
    private static let glowSize = 130.0

    private let model: PadModel
    private var ids: [ObjectIdentifier: Int] = [:]
    private var glows: [Int: CALayer] = [:]
    private var nextID = 0

    init(model: PadModel) {
        self.model = model
        super.init(frame: .zero)
        isMultipleTouchEnabled = true
        backgroundColor = UIColor(patternImage: Self.dot)
        isAccessibilityElement = true
        accessibilityTraits = .allowsDirectInteraction
        accessibilityLabel = String(localized: "Trackpad")
        accessibilityCustomActions = [
            UIAccessibilityCustomAction(name: String(localized: "Leave trackpad")) { [weak model] _ in
                model?.leaveTrackpad()
                return true
            }
        ]
        #if DEBUG
        addDemoGlows()
        #endif
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError()
    }

    // Three-finger undo and copy gestures would swallow swipes; UIKit asks the first responder.
    override var editingInteractionConfiguration: UIEditingInteractionConfiguration { .none }

    override var canBecomeFirstResponder: Bool { true }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window != nil { becomeFirstResponder() }
    }

    override func accessibilityPerformEscape() -> Bool {
        model.leaveTrackpad()
        return true
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        for touch in touches.sorted(by: { $0.timestamp < $1.timestamp }) {
            nextID += 1
            ids[ObjectIdentifier(touch)] = nextID
            let sample = sample(touch, id: nextID)
            model.touch { $0.began(sample, time: touch.timestamp) }
            if sample.radius < Recognizer.palmRadius { glows[nextID] = addGlow(at: touch.location(in: self)) }
        }
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        var frames: [TimeInterval: [Recognizer.Sample]] = [:]
        for touch in touches {
            guard let id = ids[ObjectIdentifier(touch)] else { continue }
            for coalesced in event?.coalescedTouches(for: touch) ?? [touch] {
                frames[coalesced.timestamp, default: []].append(sample(coalesced, id: id))
            }
            move(glows[id], to: touch.location(in: self))
        }
        send(frames)
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        var frames: [TimeInterval: [Recognizer.Sample]] = [:]
        for touch in touches {
            guard let id = ids[ObjectIdentifier(touch)] else { continue }
            for coalesced in event?.coalescedTouches(for: touch) ?? [] where coalesced.timestamp < touch.timestamp {
                frames[coalesced.timestamp, default: []].append(sample(coalesced, id: id))
            }
        }
        send(frames)
        for touch in touches {
            guard let id = lift(touch) else { continue }
            let sample = sample(touch, id: id)
            model.touch { $0.ended(sample, time: touch.timestamp) }
        }
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        for touch in touches {
            guard let id = lift(touch) else { continue }
            model.touch { $0.cancelled(id, time: touch.timestamp) }
        }
    }

    private func send(_ frames: [TimeInterval: [Recognizer.Sample]]) {
        for (time, samples) in frames.sorted(by: { $0.key < $1.key }) {
            model.touch { $0.moved(samples, time: time) }
        }
    }

    private func sample(_ touch: UITouch, id: Int) -> Recognizer.Sample {
        let point = touch.preciseLocation(in: self)
        let scale = Self.millimetresPerPoint
        return Recognizer.Sample(
            id: id, point: SIMD2(point.x, point.y) * scale, radius: touch.majorRadius * scale,
            fromRightEdge: (bounds.width - point.x) * scale)
    }

    private func lift(_ touch: UITouch) -> Int? {
        guard let id = ids.removeValue(forKey: ObjectIdentifier(touch)) else { return nil }
        if let glow = glows.removeValue(forKey: id) {
            CATransaction.begin()
            CATransaction.setAnimationDuration(0.18)
            CATransaction.setCompletionBlock { glow.removeFromSuperlayer() }
            glow.opacity = 0
            CATransaction.commit()
        }
        return id
    }

    private func addGlow(at point: CGPoint) -> CALayer {
        let glow = CAGradientLayer()
        let led = UIColor(Theme.led)
        glow.type = .radial
        glow.colors = [0.42, 0.12, 0].map { led.withAlphaComponent($0).cgColor }
        glow.locations = [0, 0.45, 1]
        glow.startPoint = CGPoint(x: 0.5, y: 0.5)
        glow.endPoint = CGPoint(x: 1, y: 1)
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        glow.frame = CGRect(x: 0, y: 0, width: Self.glowSize, height: Self.glowSize)
        glow.position = point
        layer.addSublayer(glow)
        CATransaction.commit()
        return glow
    }

    private func move(_ glow: CALayer?, to point: CGPoint) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        glow?.position = point
        CATransaction.commit()
    }

    private static let dot = UIGraphicsImageRenderer(size: CGSize(width: 18, height: 18)).image { context in
        UIColor(white: 1, alpha: 0.07).setFill()
        context.cgContext.fillEllipse(in: CGRect(x: 8, y: 8, width: 2, height: 2))
    }

    #if DEBUG
    private func addDemoGlows() {
        let points: [CGPoint] = switch model.demo {
        case "trackpad1": [CGPoint(x: 220, y: 380)]
        case "trackpad2": [CGPoint(x: 160, y: 430), CGPoint(x: 265, y: 400)]
        default: []
        }
        for point in points { _ = addGlow(at: point) }
    }
    #endif
}
