import SwiftUI

struct Ripple: Identifiable {
    let id = UUID()
    let point: CGPoint
    var progress: Double?
}

@MainActor
@Observable
final class PadModel {
    private(set) var status = LinkStatus.starting
    private(set) var pressed = false
    private(set) var presses = 0
    private(set) var angle = 0.0
    private(set) var ripples: [Ripple] = []
    private(set) var trackpad = false
    private(set) var flipped = false
    private(set) var trackpadSupported = false
    private(set) var trackpadHint = false
    private(set) var pairing: Pairing?

    @ObservationIgnored private let link = Link()
    @ObservationIgnored private let motion = Motion()
    @ObservationIgnored private var resampler = Resampler()
    @ObservationIgnored private var latch = ButtonLatch()
    @ObservationIgnored private var heading = 0.0
    @ObservationIgnored private var lastAccel = SIMD3<Double>(0, 0, 1)
    @ObservationIgnored private let downHaptic = UIImpactFeedbackGenerator(style: .medium)
    @ObservationIgnored private let upHaptic = UIImpactFeedbackGenerator(style: .light)
    @ObservationIgnored private var recognizer = Recognizer()
    @ObservationIgnored private var encoder = TouchEncoder()
    @ObservationIgnored private var turn = Turn()
    @ObservationIgnored private var lastMotion: Double?
    @ObservationIgnored private var tick: Task<Void, Never>?
    @ObservationIgnored private let clickHaptic = UIImpactFeedbackGenerator(style: .light)
    @ObservationIgnored private let dragHaptic = UIImpactFeedbackGenerator(style: .rigid)
    @ObservationIgnored private let enterHaptic = UINotificationFeedbackGenerator()
    @ObservationIgnored let demo: String? = {
        #if DEBUG
        UserDefaults.standard.string(forKey: "demo")
        #else
        nil
        #endif
    }()

    init() {
        link.onStatus = { [weak self] status in
            guard let self, self.demo == nil else { return }
            self.status = status
        }
        link.onTrackpad = { [weak self] signal in
            guard let self, self.demo == nil else { return }
            switch signal {
            case .enter: self.enterTrackpad()
            case .leave: self.exitTrackpad(send: true)
            case .reset: self.exitTrackpad(send: false)
            }
        }
        link.onPairing = { [weak self] pairing in
            guard let self, self.demo == nil else { return }
            if pairing != nil {
                self.release()
                self.touch { $0.abort(time: ProcessInfo.processInfo.systemUptime) }
            }
            self.pairing = pairing
        }
        link.onStreaming = { [weak self] streaming in
            guard let self, self.demo == nil, self.trackpadSupported != streaming else { return }
            self.trackpadSupported = streaming
        }
        #if DEBUG
        applyDemo()
        #endif
    }

    func activate() {
        UIApplication.shared.isIdleTimerDisabled = true
        guard demo == nil else { return }
        link.start()
        resampler = Resampler()
        motion.start { [weak self] sample in self?.receive(sample) }
        downHaptic.prepare()
    }

    func suspend() {
        UIApplication.shared.isIdleTimerDisabled = false
        guard demo == nil else { return }
        motion.stop()
        exitTrackpad(send: true)
        release()
        for down in latch.drain() {
            link.send(Packet.encode(Frame(gyro: .zero, accel: lastAccel), down: down))
        }
        link.stop()
    }

    func resignActive() {
        guard demo == nil else { return }
        release()
        touch { $0.abort(time: ProcessInfo.processInfo.systemUptime) }
    }

    func touch(_ step: (inout Recognizer) -> [TouchEvent]) {
        guard trackpad else { return }
        for event in step(&recognizer) { emit(event) }
        scheduleTick()
    }

    func requestTrackpad() {
        guard trackpadSupported, !trackpad else { return }
        release()
        emit(TouchEvent(time: ProcessInfo.processInfo.systemUptime, kind: .request(enter: true)))
    }

    func leaveTrackpad() {
        guard trackpad else { return }
        touch { $0.abort(time: ProcessInfo.processInfo.systemUptime) }
        emit(TouchEvent(time: ProcessInfo.processInfo.systemUptime, kind: .request(enter: false)))
        exitTrackpad(send: false)
    }

    func confirmPairing(_ code: String) {
        link.confirmPairing(code)
    }

    func cancelPairing(_ code: String) {
        link.cancelPairing(code)
    }

    func rotateByHand() {
        turn.rotateByHand()
        showTurn()
    }

    private func showTurn() {
        guard trackpad, recognizer.isIdle else { return }
        if flipped != (turn.quarter == 2) { flipped = turn.quarter == 2 }
        Orientation.show(quarter: turn.quarter)
    }

    private func enterTrackpad() {
        guard !trackpad else { return }
        release()
        ripples.removeAll()
        recognizer = Recognizer()
        encoder = TouchEncoder()
        let uses = UserDefaults.standard.integer(forKey: "trackpadUses")
        trackpadHint = uses < 3
        UserDefaults.standard.set(uses + 1, forKey: "trackpadUses")
        trackpad = true
        showTurn()
        enterHaptic.notificationOccurred(.success)
        clickHaptic.prepare()
    }

    private func exitTrackpad(send: Bool) {
        guard trackpad else { return }
        if send { touch { $0.abort(time: ProcessInfo.processInfo.systemUptime) } }
        tick?.cancel()
        trackpad = false
        Orientation.show(quarter: 0)
    }

    private func emit(_ event: TouchEvent) {
        if let packet = encoder.encode(event) { link.send(packet) }
        switch event.kind {
        case .button(_, .down):
            clickHaptic.impactOccurred()
            clickHaptic.prepare()
            dragHaptic.prepare()
        case .button(_, .drag):
            dragHaptic.impactOccurred()
        case .swipe(_, _, starts: true), .edgeSwipe:
            clickHaptic.impactOccurred()
            clickHaptic.prepare()
        default:
            break
        }
    }

    private func scheduleTick() {
        tick?.cancel()
        guard let deadline = recognizer.deadline else { return }
        // Waits a little past the deadline so a lift stamped before it is handled first.
        let delay = max(deadline - ProcessInfo.processInfo.systemUptime, 0) + 0.02
        tick = Task { [weak self] in
            try? await Task.sleep(for: .seconds(delay))
            guard !Task.isCancelled else { return }
            self?.touch { $0.tick(deadline) }
        }
    }

    func press(at point: CGPoint) {
        guard !pressed else { return }
        pressed = true
        presses += 1
        latch.set(true)
        downHaptic.impactOccurred()
        upHaptic.prepare()
        ripples.append(Ripple(point: point))
    }

    func release() {
        guard pressed else { return }
        pressed = false
        latch.set(false)
        upHaptic.impactOccurred(intensity: 0.7)
        downHaptic.prepare()
    }

    func remove(_ ripple: Ripple) {
        ripples.removeAll { $0.id == ripple.id }
    }

    private func receive(_ sample: MotionSample) {
        turn.update(
            gravity: sample.gravity, yawRate: sample.frame.gyro.z, dt: sample.time - (lastMotion ?? sample.time))
        lastMotion = sample.time
        showTurn()
        for frame in resampler.push(sample) {
            lastAccel = frame.accel
            heading += frame.gyro.z * Resampler.period
            if !trackpad, abs(heading - angle) > 0.15 { angle = heading }
            if trackpad {
                latch.reset(to: false)
                link.send(Packet.encode(frame, down: false))
            } else if link.isStreaming {
                link.send(Packet.encode(frame, down: latch.next()))
            } else {
                latch.reset(to: pressed)
            }
        }
    }

    #if DEBUG
    private func applyDemo() {
        guard let demo else { return }
        status = switch demo {
        case "waiting": .waiting
        case "denied": .noPermission
        case "outdated": .outdated
        case "bluetooth-error": .bluetoothError
        default: .connected
        }
        trackpadSupported = status == .connected
        if demo.hasPrefix("trackpad") {
            trackpad = true
            trackpadHint = demo == "trackpad"
            let quarter = UserDefaults.standard.integer(forKey: "turn")
            flipped = quarter == 2
            Task {
                try? await Task.sleep(for: .seconds(1))
                Orientation.show(quarter: quarter)
            }
        }
        if demo == "code" || demo == "code-wait" {
            trackpadSupported = false
            pairing = demo == "code" ? .ask(code: "540 581") : .waiting(code: "540 581")
        }
        if demo == "pressed" {
            pressed = true
            angle = 28
            ripples = [Ripple(point: CGPoint(x: 290, y: 640), progress: 0.35)]
        }
    }
    #endif
}
