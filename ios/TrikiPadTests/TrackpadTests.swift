import Testing
@testable import TrikiPad

private typealias Kind = TouchEvent.Kind

private func finger(_ id: Int, _ x: Double, radius: Double = 4) -> Recognizer.Sample {
    Recognizer.Sample(id: id, point: SIMD2(x, 0), radius: radius)
}

private struct Script {
    var recognizer = Recognizer()
    var events: [TouchEvent] = []
    var kinds: [TouchEvent.Kind] { events.map(\.kind).filter { $0 != .touch } }

    mutating func down(_ id: Int, _ x: Double, at time: Double, radius: Double = 4) {
        events += recognizer.began(finger(id, x, radius: radius), time: time)
    }

    mutating func move(_ samples: (Int, Double)..., at time: Double) {
        events += recognizer.moved(samples.map { finger($0.0, $0.1) }, time: time)
    }

    mutating func up(_ id: Int, _ x: Double, at time: Double) {
        events += recognizer.ended(finger(id, x), time: time)
    }

    mutating func tick(_ time: Double) { events += recognizer.tick(time) }
}

private let leftClick: [Kind] = [.button(.left, .down), .button(.left, .up)]

private func scroll(_ x: Double) -> Kind { .scroll(SIMD2(x, 0)) }
private func move(_ x: Double) -> Kind { .move(SIMD2(x, 0)) }

struct PointerTests {
    @Test func tapClicks() {
        var script = Script()
        script.down(1, 10, at: 1)
        script.move((1, 11.25), at: 1.05)
        script.up(1, 11.25, at: 1.1)
        #expect(script.kinds == leftClick)
        #expect(script.events.map(\.time) == [1, 1.1, 1.1 + 0.015])
    }

    @Test func slopReanchorsWithoutJump() {
        var script = Script()
        script.down(1, 0, at: 0)
        script.move((1, 1.25), at: 0.01)
        script.move((1, 1.75), at: 0.02)
        script.move((1, 2.25), at: 0.03)
        #expect(script.kinds == [move(0.5)])
    }

    @Test func liftSampleSendsNoDelta() {
        var script = Script()
        script.down(1, 0, at: 0)
        script.move((1, 2), at: 0.01)
        script.up(1, 5, at: 0.02)
        #expect(script.kinds.isEmpty)
    }

    @Test func restingFingerDoesNotCreepThenMovesFromThere() {
        var script = Script()
        script.down(1, 0, at: 0)
        script.tick(0.18)
        script.move((1, 0.5), at: 0.2)
        script.move((1, 1), at: 0.25)
        script.move((1, 1.25), at: 0.3)
        script.move((1, 1.5), at: 0.31)
        script.tick(0.45)
        script.up(1, 1.5, at: 0.6)
        #expect(script.kinds == [move(0.25)])
    }

    @Test func slowPressIsNotATap() {
        var script = Script()
        script.down(1, 0, at: 0)
        script.up(1, 0, at: 0.3)
        #expect(script.kinds.isEmpty)
    }

    @Test func doubleTapIsTwoClicks() {
        var script = Script()
        script.down(1, 0, at: 0)
        script.up(1, 0, at: 0.05)
        script.down(2, 1, at: 0.15)
        script.up(2, 1, at: 0.2)
        #expect(script.kinds == leftClick + leftClick)
    }

    @Test(arguments: [true, false])
    func tapThenTouchDrags(byMoving: Bool) {
        var script = Script()
        script.down(1, 0, at: 0)
        script.up(1, 0, at: 0.05)
        script.down(2, 0, at: 0.34)
        if byMoving { script.move((2, 2), at: 0.36) } else { script.tick(0.34 + 0.18) }
        script.move((2, 3), at: 0.6)
        script.up(2, 3, at: 0.7)
        let start = byMoving ? 2.0 : 0
        #expect(script.kinds == leftClick + [.button(.left, .drag), move(3 - start), .button(.left, .up)])
    }

    @Test(arguments: [(0.4, 0.0), (0.2, 9.0)])
    func lateOrFarTouchDoesNotDrag(time: Double, x: Double) {
        var script = Script()
        script.down(1, 0, at: 0)
        script.up(1, 0, at: 0.05)
        script.down(2, x, at: time)
        script.move((2, x + 2), at: time + 0.02)
        script.up(2, x + 2, at: time + 0.05)
        #expect(script.kinds == leftClick)
    }

    @Test func palmIsIgnored() {
        var script = Script()
        script.down(1, 0, at: 0, radius: 20)
        script.down(2, 30, at: 0.01)
        script.up(2, 30, at: 0.08)
        script.up(1, 0, at: 0.09)
        #expect(script.kinds == leftClick)
        #expect(script.events.count == 3)
    }

    @Test func everyFingerAnnouncesItself() {
        var script = Script()
        script.down(1, 0, at: 0)
        script.down(2, 9, at: 0.01)
        #expect(script.events.map(\.kind) == [.touch, .touch])
    }
}

struct HoldTests {
    private let press: Kind = .button(.left, .drag)
    private let release: Kind = .button(.left, .up)

    @Test func holdingWithoutMovementPresses() {
        var script = Script()
        script.down(1, 0, at: 0)
        script.move((1, 0.5), at: 0.1)
        script.tick(0.18)
        #expect(script.recognizer.deadline == 0.45)
        script.tick(0.45)
        script.up(1, 0.5, at: 2)
        #expect(script.kinds == [press, release])
        #expect(script.events.map(\.time) == [0, 0.45, 2])
    }

    @Test func holdThenDrag() {
        var script = Script()
        script.down(1, 0, at: 0)
        script.tick(1)
        script.move((1, 0.25), at: 1.1)
        script.move((1, 3.25), at: 1.2)
        script.up(1, 3.25, at: 1.3)
        #expect(script.kinds == [press, move(0.25), move(3), release])
    }

    @Test(arguments: [0.1, 0.3])
    func slowStartIsNotAHold(movedAt: Double) {
        var script = Script()
        script.down(1, 0, at: 0)
        script.move((1, 1.2), at: movedAt)
        script.move((1, 0), at: movedAt + 0.01)
        script.tick(1)
        script.up(1, 0, at: 1.1)
        #expect(!script.kinds.contains(press))
    }

    @Test(arguments: [0.1, 0.3])
    func secondFingerBeforeTheDeadlineCancels(at time: Double) {
        var script = Script()
        script.down(1, 0, at: 0)
        script.down(2, 10, at: time)
        script.tick(1)
        script.up(1, 0, at: 1.1)
        script.up(2, 10, at: 1.2)
        #expect(!script.kinds.contains(press))
    }

    @Test func secondFingerDoesNotReleaseAHold() {
        var script = Script()
        script.down(1, 0, at: 0)
        script.tick(0.45)
        script.down(2, 10, at: 1)
        script.up(2, 10, at: 1.1)
        #expect(script.kinds == [press])
        script.up(1, 0, at: 1.2)
        #expect(script.kinds == [press, release])
    }

    @Test func abortReleasesAHold() {
        var script = Script()
        script.down(1, 0, at: 0)
        script.tick(0.45)
        script.events += script.recognizer.abort(time: 0.6)
        script.up(1, 0, at: 0.7)
        #expect(script.kinds == [press, release])
    }
}

struct TwoFingerTests {
    @Test(arguments: [true, false])
    func twoFingerTapRightClicks(firstLiftsFirst: Bool) {
        var script = Script()
        script.down(1, 0, at: 0)
        script.down(2, 10, at: 0.03)
        script.move((1, 1.25), (2, 11.25), at: 0.05)
        script.up(firstLiftsFirst ? 1 : 2, firstLiftsFirst ? 1.25 : 11.25, at: 0.1)
        script.up(firstLiftsFirst ? 2 : 1, firstLiftsFirst ? 11.25 : 1.25, at: 0.12)
        #expect(script.kinds == [.button(.right, .down), .button(.right, .up)])
    }

    @Test func scrollUsesTheMeanAndEnds() {
        var script = Script()
        script.down(1, 0, at: 0)
        script.down(2, 10, at: 0.01)
        script.move((1, 1.5), (2, 11.5), at: 0.02)
        script.move((1, 3.5), (2, 12.5), at: 0.03)
        script.up(1, 3.5, at: 0.04)
        script.move((2, 20), at: 0.05)
        script.up(2, 20, at: 0.06)
        #expect(script.kinds == [scroll(1.5), .scrollEnd(cancelled: false)])
    }

    @Test func scrolledGestureNeverRightClicks() {
        var script = Script()
        script.down(1, 0, at: 0)
        script.down(2, 10, at: 0.01)
        script.move((1, 2), (2, 12), at: 0.02)
        script.move((1, 0), (2, 10), at: 0.03)
        script.up(1, 0, at: 0.04)
        script.up(2, 10, at: 0.05)
        #expect(!script.kinds.contains(.button(.right, .down)))
    }

    @Test func fingerCountChangeNeverJumps() {
        var script = Script()
        script.down(1, 0, at: 0)
        script.move((1, 2), at: 0.01)
        script.move((1, 3), at: 0.02)
        script.down(2, 30, at: 0.03)
        script.move((1, 8), (2, 38), at: 0.04)
        script.move((1, 9), (2, 39), at: 0.05)
        script.up(2, 45, at: 0.06)
        script.move((1, 20), at: 0.07)
        script.up(1, 20, at: 0.08)
        #expect(script.kinds == [move(1), scroll(1), .scrollEnd(cancelled: false)])
    }

    @Test func thirdFingerEndsAScroll() {
        var script = Script()
        script.down(1, 0, at: 0)
        script.down(2, 10, at: 0.01)
        script.move((1, 2), (2, 12), at: 0.02)
        script.move((1, 3), (2, 13), at: 0.03)
        script.down(3, 20, at: 0.04)
        script.move((1, 6), (2, 16), at: 0.05)
        for id in 1...3 { script.up(id, 30, at: 0.1) }
        #expect(script.kinds == [scroll(1), .scrollEnd(cancelled: true)])
    }

    @Test func moreFingersDoNotInterruptAHeldButton() {
        var script = Script()
        script.down(1, 0, at: 0)
        script.tick(0.45)
        script.down(2, 10, at: 0.5)
        script.down(3, 20, at: 0.51)
        script.down(4, 30, at: 0.52)
        script.move((1, 3), (2, 13), (3, 23), (4, 33), at: 0.6)
        script.move((1, 5), (2, 15), (3, 25), (4, 35), at: 0.7)
        #expect(script.kinds == [.button(.left, .drag), move(2)])
        script.up(1, 5, at: 0.8)
        #expect(script.kinds.last == .button(.left, .up))
    }

    @Test func nextGestureWorksAfterAllFingersLift() {
        var script = Script()
        for id in 1...3 { script.down(id, Double(id) * 10, at: 0) }
        for id in 1...3 { script.up(id, Double(id) * 10, at: 0.05) }
        #expect(script.kinds.isEmpty)
        script.down(4, 0, at: 1)
        script.up(4, 0, at: 1.05)
        #expect(script.kinds == leftClick)
    }

    @Test func abortCancelsAScroll() {
        var script = Script()
        script.down(1, 0, at: 0)
        script.down(2, 10, at: 0.01)
        script.move((1, 2), (2, 12), at: 0.02)
        script.move((1, 3), (2, 13), at: 0.03)
        script.events += script.recognizer.abort(time: 0.04)
        script.up(1, 3, at: 0.05)
        script.up(2, 13, at: 0.06)
        #expect(script.kinds == [scroll(1), .scrollEnd(cancelled: true)])
    }

    @Test func systemCancelReleasesADrag() {
        var script = Script()
        script.down(1, 0, at: 0)
        script.up(1, 0, at: 0.05)
        script.down(2, 0, at: 0.1)
        script.move((2, 2), at: 0.12)
        script.events += script.recognizer.cancelled(2, time: 0.2)
        #expect(script.kinds.last == .button(.left, .up))
    }
}

struct TouchPacketTests {
    @Test func layoutAndWrap() {
        var encoder = TouchEncoder()
        let bytes = encoder.encode(TouchEvent(time: 65.537, kind: .button(.right, .drag)))
        #expect(bytes == [0x23, 4, 1, 0, 1, 0, 2, 0])
        let move = encoder.encode(TouchEvent(time: 1, kind: .move(SIMD2(0.5, -0.5))))
        #expect(move == [0x23, 1, 0xE8, 0x03, 100, 0, 156, 255])
        #expect(encoder.encode(TouchEvent(time: 0, kind: .request(enter: true))) == [0x23, 5, 0, 0, 1, 0, 0, 0])
        #expect(encoder.encode(TouchEvent(time: 0, kind: .request(enter: false))) == [0x23, 5, 0, 0, 0, 0, 0, 0])
    }

    @Test func slowMovementAddsUp() {
        var encoder = TouchEncoder()
        let sent = (0..<100).compactMap { _ in encoder.encode(TouchEvent(time: 0, kind: .move(SIMD2(0.0012, 0)))) }
        let total = sent.reduce(0) { $0 + Int(TouchPacket.value($1, 4)) }
        #expect((23...24).contains(total))
    }

    @Test func commands() {
        #expect(Command([0x21, 0x01]) == .enterTrackpad)
        #expect(Command([0x21, 0x00]) == .leaveTrackpad)
    }

    @Test func queueMergesMovesButNotAcrossButtons() {
        var queue = PacketQueue()
        queue.append(TouchPacket.make(TouchPacket.move, time: 1, a: 2, b: 3))
        queue.append(TouchPacket.make(TouchPacket.move, time: 2, a: 4, b: -5))
        queue.append(TouchPacket.make(TouchPacket.button, time: 3, b: 1))
        queue.append(TouchPacket.make(TouchPacket.button, time: 4))
        queue.append(TouchPacket.make(TouchPacket.move, time: 5, a: 1))
        queue.append(TouchPacket.make(TouchPacket.scroll, time: 6, a: 1))
        #expect(queue.touches.map { $0[1] } == [1, 4, 4, 1, 2])
        #expect(queue.touches.first == TouchPacket.make(TouchPacket.move, time: 2, a: 6, b: -2))
    }

    @Test func mergeDoesNotOverflow() {
        var queue = PacketQueue()
        for _ in 0..<2 { queue.append(TouchPacket.make(TouchPacket.move, time: 0, a: 30000)) }
        #expect(queue.touches.count == 2)
    }

    @Test func touchesLeaveFirstAndPacketsStayWhole() {
        var queue = PacketQueue()
        queue.append(Packet.encode(Frame(gyro: .zero, accel: .zero), down: false))
        queue.append(TouchPacket.make(TouchPacket.touch, time: 0))
        #expect(queue.batch(maxLength: 20).bytes.count == 8)
        #expect(queue.batch(maxLength: 22).bytes.first == TouchPacket.header)
        #expect(queue.batch(maxLength: 22).bytes.count == 22)
        queue.remove(queue.batch(maxLength: 20))
        #expect(queue.touches.isEmpty && queue.motion.count == 1)
    }

    @Test func motionOverflowKeepsTouches() {
        var queue = PacketQueue(capacity: 4)
        queue.append(TouchPacket.make(TouchPacket.button, time: 0, b: 1))
        for _ in 0..<20 { queue.append(Packet.encode(Frame(gyro: .zero, accel: .zero), down: false)) }
        #expect(queue.motion.count == 4 && queue.touches.count == 1)
    }
}
