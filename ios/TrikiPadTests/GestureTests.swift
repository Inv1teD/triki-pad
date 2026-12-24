import Testing
@testable import TrikiPad

private typealias Kind = TouchEvent.Kind
private typealias Point = SIMD2<Double>

private struct Hand {
    var recognizer = Recognizer()
    var events: [TouchEvent] = []
    var at: [Int: Point] = [:]
    var time = 0.0
    var kinds: [TouchEvent.Kind] { events.map(\.kind).filter { $0 != .touch } }

    private func sample(_ id: Int) -> Recognizer.Sample {
        let point = at[id] ?? .zero
        return Recognizer.Sample(id: id, point: point, radius: 4, fromRightEdge: 70 - point.x)
    }

    mutating func down(_ points: Point...) {
        for point in points {
            let id = (at.keys.max() ?? 0) + 1
            at[id] = point
            time += 0.005
            events += recognizer.began(sample(id), time: time)
        }
    }

    mutating func slide(_ x: Double, _ y: Double, frames: Int = 1) {
        for _ in 0..<frames {
            for id in at.keys { at[id, default: .zero] += Point(x, y) }
            frame()
        }
    }

    mutating func scale(_ factor: Double) {
        let center = at.values.reduce(Point.zero, +) / Double(at.count)
        for (id, point) in at { at[id] = center + (point - center) * factor }
        frame()
    }

    mutating func frame() {
        time += 0.008
        events += recognizer.moved(at.keys.sorted().map { sample($0) }, time: time)
    }

    mutating func lift(_ id: Int) {
        time += 0.008
        events += recognizer.ended(sample(id), time: time)
        at[id] = nil
    }

    mutating func liftAll() {
        for id in at.keys.sorted() { lift(id) }
    }

    var swipes: [(SwipeAxis, Double, Bool)] {
        events.compactMap {
            if case let .swipe(axis, amount, starts) = $0.kind { (axis, amount, starts) } else { nil }
        }
    }
}

private let three = [Point(20, 40), Point(35, 35), Point(50, 40)]

fileprivate func hand(_ fingers: Int = 3) -> Hand {
    var hand = Hand()
    let points = three + [Point(10, 55), Point(60, 55)]
    for point in points.prefix(fingers) { hand.down(point) }
    hand.frame()
    return hand
}

struct SwipeTests {
    @Test(arguments: [
        (Point(1, 0), SwipeAxis.horizontal, 1.0), (Point(-1, 0), .horizontal, -1),
        (Point(0, -1), .vertical, 1), (Point(0, 1), .vertical, -1),
    ])
    fileprivate func locksAtThreeMillimetres(step: Point, axis: SwipeAxis, sign: Double) {
        var hand = hand()
        hand.slide(step.x, step.y, frames: 2)
        #expect(hand.kinds.isEmpty)
        hand.slide(step.x, step.y, frames: 2)
        #expect(hand.swipes.map(\.0) == [axis, axis])
        #expect(hand.swipes.map(\.1) == [3 * sign, sign])
        #expect(hand.swipes.map(\.2) == [true, false])
        hand.liftAll()
        #expect(hand.kinds.last == .swipeEnd(axis, cancelled: false))
        #expect(hand.kinds.filter { $0 == .swipeEnd(axis, cancelled: false) }.count == 1)
        #expect(hand.kinds.count == 3)
    }

    @Test(arguments: [3, 4, 5])
    func anyNumberFromThreeBehavesTheSame(fingers: Int) {
        var hand = hand(fingers)
        hand.slide(4, 0)
        hand.liftAll()
        #expect(hand.kinds == [.swipe(.horizontal, 4, starts: true), .swipeEnd(.horizontal, cancelled: false)])
    }

    @Test(arguments: [(1.4, 1.0), (0.6, -1.0)])
    func pinchAndSpread(factor: Double, sign: Double) {
        var hand = hand()
        hand.scale(factor)
        #expect(hand.swipes.count == 1 && hand.swipes[0].0 == .pinch && hand.swipes[0].1 * sign >= 3)
    }

    @Test func diagonalDoesNotLockUntilAnAxisLeads() {
        var hand = hand()
        hand.slide(3, 3)
        #expect(hand.kinds.isEmpty)
        hand.slide(3, 0)
        #expect(hand.swipes.map(\.0) == [.horizontal])
        #expect(hand.swipes.map(\.1) == [6])
    }

    @Test func afterTheLockOnlyThatAxisIsSent() {
        var hand = hand()
        hand.slide(4, 0)
        hand.slide(0, 5)
        hand.scale(2)
        hand.slide(1, 9)
        #expect(hand.swipes.map(\.1) == [4, 1])
    }

    @Test func droppingBelowThreeEndsAtOnceAndSpendsTheContact() {
        var hand = hand()
        hand.slide(4, 0)
        hand.lift(1)
        #expect(hand.kinds.last == .swipeEnd(.horizontal, cancelled: false))
        hand.slide(5, 0, frames: 3)
        hand.down(Point(20, 60), Point(30, 60))
        hand.slide(5, 0, frames: 3)
        hand.liftAll()
        #expect(hand.kinds.count == 2)
    }

    @Test func fourToThreeKeepsSwipingWithoutAJump() {
        var hand = hand(4)
        hand.slide(4, 0)
        hand.lift(4)
        hand.frame()
        hand.slide(1, 0)
        #expect(hand.swipes.map(\.1) == [4, 1])
    }

    @Test func aFifthFingerDoesNotJumpTheCentroid() {
        var hand = hand()
        hand.slide(4, 0)
        hand.down(Point(0, 80))
        hand.frame()
        hand.slide(1, 0)
        #expect(hand.swipes.map(\.1) == [4, 1])
    }

    @Test func cancelledTouchesEndItOnce() {
        var hand = hand()
        hand.slide(4, 0)
        hand.events += hand.recognizer.cancelled(2, time: 1)
        hand.events += hand.recognizer.abort(time: 1)
        hand.liftAll()
        #expect(hand.kinds == [.swipe(.horizontal, 4, starts: true), .swipeEnd(.horizontal, cancelled: true)])
    }

    @Test func abortEndsItOnce() {
        var hand = hand()
        hand.slide(0, -4)
        hand.events += hand.recognizer.abort(time: 1)
        hand.liftAll()
        #expect(hand.kinds == [.swipe(.vertical, 4, starts: true), .swipeEnd(.vertical, cancelled: true)])
    }

    @Test func threeFingerTapAndHoldDoNothing() {
        var hand = hand()
        hand.events += hand.recognizer.tick(5)
        hand.liftAll()
        #expect(hand.kinds.isEmpty)
        #expect(hand.recognizer.isIdle)
    }

    @Test func aRunningScrollIsCancelledByTheThirdFinger() {
        var hand = Hand()
        hand.down(Point(20, 40), Point(30, 40))
        hand.slide(0, 2, frames: 2)
        hand.down(Point(40, 40))
        hand.slide(0, 4, frames: 3)
        #expect(hand.kinds == [
            .scroll(Point(0, 2)), .scrollEnd(cancelled: true),
            .swipe(.vertical, -4, starts: true), .swipe(.vertical, -4, starts: false),
        ])
    }
}

struct EdgeSwipeTests {
    private func atEdge() -> Hand {
        var hand = Hand()
        hand.down(Point(65, 40), Point(55, 55))
        return hand
    }

    @Test func twoFingersInFromTheRight() {
        var hand = atEdge()
        hand.slide(-2, 0, frames: 2)
        #expect(hand.kinds.isEmpty)
        hand.slide(-2, 0, frames: 4)
        hand.liftAll()
        #expect(hand.kinds == [.edgeSwipe])
    }

    @Test func verticalStartScrolls() {
        var hand = atEdge()
        hand.slide(0, 2, frames: 2)
        hand.slide(-5, 0, frames: 2)
        #expect(!hand.kinds.contains(.edgeSwipe))
        #expect(hand.kinds.first == .scroll(Point(0, 2)))
    }

    @Test func rightwardsOrSlantedStartScrolls() {
        for step in [Point(2, 0), Point(-3.5, 2.5)] {
            var hand = atEdge()
            hand.slide(step.x, step.y, frames: 3)
            #expect(!hand.kinds.contains(.edgeSwipe))
            #expect(hand.kinds.contains(.scroll(step)))
        }
    }

    @Test func awayFromTheEdgeLeftwardsScrolls() {
        var hand = Hand()
        hand.down(Point(61, 40), Point(50, 55))
        hand.slide(-2, 0, frames: 5)
        #expect(!hand.kinds.contains(.edgeSwipe))
        #expect(hand.kinds.first == .scroll(Point(-2, 0)))
    }

    @Test func firstFingerAlreadyMovingStillCounts() {
        var hand = Hand()
        hand.down(Point(68, 40))
        hand.slide(-2, 0)
        hand.down(Point(60, 55))
        hand.frame()
        hand.slide(-2, 0, frames: 4)
        #expect(hand.kinds == [.edgeSwipe])
    }

    @Test func tapAtTheEdgeStillRightClicks() {
        var hand = atEdge()
        hand.liftAll()
        #expect(hand.kinds == [.button(.right, .down), .button(.right, .up)])
    }
}

struct GesturePacketTests {
    private func packet(_ kind: TouchEvent.Kind) -> [UInt8]? {
        var encoder = TouchEncoder()
        return encoder.encode(TouchEvent(time: 0, kind: kind))
    }

    @Test func layout() {
        #expect(packet(.swipe(.vertical, 0.5, starts: true)) == [0x23, 7, 0, 0, 100, 0, 2, 0])
        #expect(packet(.swipe(.pinch, -0.5, starts: false)) == [0x23, 7, 0, 0, 156, 255, 3, 0])
        #expect(packet(.swipeEnd(.horizontal, cancelled: true)) == [0x23, 8, 0, 0, 1, 0, 1, 0])
        #expect(packet(.edgeSwipe) == [0x23, 9, 0, 0, 1, 0, 0, 0])
    }

    @Test func swipesMergeOnOneAxisAndKeepTheirEnd() {
        var queue = PacketQueue()
        let step = TouchPacket.make(TouchPacket.swipe, time: 1, a: 5, b: 1)
        queue.append(step)
        queue.append(step)
        queue.append(TouchPacket.make(TouchPacket.swipe, time: 2, a: 5, b: 2))
        queue.append(TouchPacket.make(TouchPacket.swipeEnd, time: 3, b: 2))
        #expect(queue.touches.map { TouchPacket.value($0, 4) } == [10, 5, 0])
        #expect(queue.touches.map { TouchPacket.value($0, 6) } == [1, 2, 2])
    }

    @Test func answersTravelAlone() {
        var queue = PacketQueue()
        queue.append(TouchPacket.make(TouchPacket.touch, time: 0))
        queue.append(Command.userAnswer(approved: true))
        queue.append(Packet.encode(Frame(gyro: .zero, accel: .zero), down: false))
        #expect(queue.batch(maxLength: 182).bytes.count == 8)
        queue.remove(queue.batch(maxLength: 182))
        #expect(queue.batch(maxLength: 182).bytes == [0x27, 1])
        queue.remove(queue.batch(maxLength: 182))
        #expect(queue.batch(maxLength: 182).bytes.count == 14)
    }
}
