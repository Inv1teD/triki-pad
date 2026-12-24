enum MouseButton: Int16, Equatable, Sendable {
    case left, right
}

enum ButtonAction: Int16, Equatable, Sendable {
    case up, down, drag
}

enum SwipeAxis: Int16, Equatable, Sendable {
    case horizontal = 1, vertical, pinch
}

struct TouchEvent: Equatable, Sendable {
    enum Kind: Equatable, Sendable {
        case touch
        case move(SIMD2<Double>)
        case scroll(SIMD2<Double>)
        case scrollEnd(cancelled: Bool)
        case button(MouseButton, ButtonAction)
        case request(enter: Bool)
        case swipe(SwipeAxis, Double, starts: Bool)
        case swipeEnd(SwipeAxis, cancelled: Bool)
        case edgeSwipe
    }

    var time: Double
    var kind: Kind
}

struct Recognizer {
    static let slop = 1.5
    static let tapTime = 0.18
    static let holdTime = 0.45
    static let holdSlop = 1.0
    static let swipeLock = 3.0
    static let axisLead = 1.3
    static let pinchLead = 1.5
    static let edgeZone = 8.0
    static let edgeTravel = 6.0
    static let edgeLead = 2.0
    static let dragGap = 0.3
    static let dragRadius = 8.0
    static let clickLength = 0.015
    static let palmRadius = 12.0

    struct Sample {
        var id: Int
        var point: SIMD2<Double>
        var radius: Double = 0
        var fromRightEdge = Double.infinity
    }

    private struct Finger {
        var start: SIMD2<Double>
        var last: SIMD2<Double>
        var fromRightEdge = Double.infinity
        var farthest = 0.0
        var travel: Double { distance(start, last) }
    }

    private enum State: Equatable {
        case idle
        case pending(id: Int, drag: Bool)
        case resting(id: Int)
        case moving(id: Int)
        case dragging(id: Int)
        case pair(liftedTravel: Double?)
        case scrolling(sent: Bool)
        case edge
        case multi(axis: SwipeAxis?)
        case ignoring
    }

    private var state = State.idle
    private var fingers: [Int: Finger] = [:]
    private var palms: Set<Int> = []
    private var startTime = 0.0
    private var lastTap: (time: Double, point: SIMD2<Double>)?
    private var reanchor = false
    private var swipeTravel = SIMD2<Double>.zero
    private var swipeSpread = 0.0

    var isIdle: Bool { fingers.isEmpty && palms.isEmpty }

    var deadline: Double? {
        switch state {
        case .pending, .pair: startTime + Self.tapTime
        case .resting: startTime + Self.holdTime
        default: nil
        }
    }

    mutating func began(_ sample: Sample, time: Double) -> [TouchEvent] {
        guard sample.radius < Self.palmRadius else {
            palms.insert(sample.id)
            return []
        }
        var events = tick(time)
        fingers[sample.id] = Finger(start: sample.point, last: sample.point, fromRightEdge: sample.fromRightEdge)
        reanchor = fingers.count > 1
        events.append(TouchEvent(time: time, kind: .touch))
        if fingers.count >= 3 {
            switch state {
            case .dragging, .multi, .ignoring:
                break
            default:
                events += release(time: time)
                swipeTravel = .zero
                swipeSpread = 0
                state = .multi(axis: nil)
            }
            return events
        }
        switch state {
        case .idle:
            var drag = false
            if let tap = lastTap {
                drag = time - tap.time <= Self.dragGap && distance(tap.point, sample.point) <= Self.dragRadius
            }
            lastTap = nil
            startTime = time
            state = .pending(id: sample.id, drag: drag)
        case .pending where fingers.count == 2:
            state = .pair(liftedTravel: nil)
        case .moving where fingers.count == 2, .resting where fingers.count == 2:
            beginScroll()
        case .dragging, .ignoring:
            break
        default:
            events += release(time: time)
            state = .ignoring
        }
        return events
    }

    mutating func moved(_ samples: [Sample], time: Double) -> [TouchEvent] {
        var events = tick(time)
        let before = cluster()
        var deltas: [Int: SIMD2<Double>] = [:]
        for sample in samples {
            guard var finger = fingers[sample.id] else { continue }
            if sample.radius >= Self.palmRadius, deadline != nil {
                fingers[sample.id] = nil
                palms.insert(sample.id)
                events += abort(time: time)
                continue
            }
            if !reanchor { deltas[sample.id] = sample.point - finger.last }
            finger.last = sample.point
            finger.farthest = max(finger.farthest, finger.travel)
            fingers[sample.id] = finger
        }
        let skip = reanchor
        reanchor = false
        switch state {
        case let .pending(id, drag):
            if let finger = fingers[id], finger.travel >= Self.slop {
                events += startPointing(id: id, drag: drag, time: time)
            }
        case let .resting(id):
            if let finger = fingers[id], finger.farthest > Self.holdSlop {
                state = .moving(id: id)
            }
        case let .moving(id), let .dragging(id):
            if let delta = deltas[id], delta != .zero {
                events.append(TouchEvent(time: time, kind: .move(delta)))
            }
        case let .pair(lifted):
            let travel = fingers.values.reduce(lifted ?? 0) { $0 + $1.travel } / 2
            if travel >= Self.slop {
                if lifted == nil { beginScroll() } else { state = .ignoring }
            }
            if state == .edge { events += decideEdge(time: time) }
        case .edge:
            events += decideEdge(time: time)
        case let .multi(axis):
            if !skip { events += swipe(axis, from: before, time: time) }
        case .scrolling:
            let delta = deltas.values.reduce(SIMD2<Double>.zero, +) / 2
            if delta != .zero {
                state = .scrolling(sent: true)
                events.append(TouchEvent(time: time, kind: .scroll(delta)))
            }
        case .idle, .ignoring:
            break
        }
        return events
    }

    mutating func ended(_ sample: Sample, time: Double) -> [TouchEvent] {
        if palms.remove(sample.id) != nil { return [] }
        guard fingers[sample.id] != nil else { return [] }
        reanchor = true
        var events = moved([Sample(id: sample.id, point: sample.point)], time: time)
        guard let finger = fingers.removeValue(forKey: sample.id) else { return events }
        reanchor = !fingers.isEmpty
        switch state {
        case .pending:
            events += click(.left, time: time)
            lastTap = (time, sample.point)
            state = .ignoring
        case .resting, .moving:
            state = .ignoring
        case let .dragging(id) where id == sample.id:
            events.append(TouchEvent(time: time, kind: .button(.left, .up)))
            state = .ignoring
        case .pair(nil):
            state = .pair(liftedTravel: finger.travel)
        case .pair:
            events += click(.right, time: time)
            state = .ignoring
        case .scrolling:
            events += release(time: time, cancelled: false)
            state = .ignoring
        case .edge:
            state = .ignoring
        case .multi where fingers.count < 3:
            events += release(time: time, cancelled: false)
            state = .ignoring
        case .multi, .dragging, .idle, .ignoring:
            break
        }
        if fingers.isEmpty { state = .idle }
        return events
    }

    mutating func cancelled(_ id: Int, time: Double) -> [TouchEvent] {
        if palms.remove(id) != nil || fingers.removeValue(forKey: id) == nil { return [] }
        return abort(time: time)
    }

    mutating func abort(time: Double) -> [TouchEvent] {
        let events = release(time: time)
        lastTap = nil
        state = fingers.isEmpty ? .idle : .ignoring
        return events
    }

    mutating func tick(_ time: Double) -> [TouchEvent] {
        var events: [TouchEvent] = []
        while let deadline, time >= deadline {
            switch state {
            case let .pending(id, true):
                events += startPointing(id: id, drag: true, time: deadline)
            case let .pending(id, false):
                let still = (fingers[id]?.farthest ?? .infinity) <= Self.holdSlop
                state = still ? .resting(id: id) : .moving(id: id)
            case let .resting(id):
                events += startPointing(id: id, drag: true, time: deadline)
            case let .pair(lifted):
                if lifted == nil { beginScroll() } else { state = .ignoring }
            default:
                return events
            }
        }
        return events
    }

    private mutating func startPointing(id: Int, drag: Bool, time: Double) -> [TouchEvent] {
        state = drag ? .dragging(id: id) : .moving(id: id)
        return drag ? [TouchEvent(time: time, kind: .button(.left, .drag))] : []
    }

    private func click(_ button: MouseButton, time: Double) -> [TouchEvent] {
        [
            TouchEvent(time: time, kind: .button(button, .down)),
            TouchEvent(time: time + Self.clickLength, kind: .button(button, .up)),
        ]
    }

    private mutating func beginScroll() {
        let atEdge = fingers.values.contains { $0.fromRightEdge <= Self.edgeZone }
        state = atEdge ? .edge : .scrolling(sent: false)
    }

    private mutating func decideEdge(time: Double) -> [TouchEvent] {
        let travels = fingers.values.map { $0.last - $0.start }
        let mean = travels.reduce(SIMD2<Double>.zero, +) / Double(travels.count)
        let across = abs(mean.x), along = abs(mean.y)
        if travels.allSatisfy({ $0.x < 0 }), across >= Self.edgeTravel, across >= Self.edgeLead * along {
            state = .ignoring
            return [TouchEvent(time: time, kind: .edgeSwipe)]
        }
        let vertical = along >= Self.slop && along > across
        let rightwards = mean.x >= Self.slop
        let slanted = across >= Self.edgeTravel && across < Self.edgeLead * along
        if vertical || rightwards || slanted { state = .scrolling(sent: false) }
        return []
    }

    private func cluster() -> (center: SIMD2<Double>, spread: Double) {
        guard !fingers.isEmpty else { return (.zero, 0) }
        let count = Double(fingers.count)
        let center = fingers.values.reduce(SIMD2<Double>.zero) { $0 + $1.last } / count
        return (center, fingers.values.reduce(0) { $0 + distance($1.last, center) } / count)
    }

    private mutating func swipe(
        _ axis: SwipeAxis?, from before: (center: SIMD2<Double>, spread: Double), time: Double
    ) -> [TouchEvent] {
        let now = cluster()
        let step = now.center - before.center
        let change = now.spread - before.spread
        if let axis {
            let amount = Self.amount(axis, travel: step, spread: change)
            return amount == 0 ? [] : [TouchEvent(time: time, kind: .swipe(axis, amount, starts: false))]
        }
        swipeTravel += step
        swipeSpread += change
        let x = abs(swipeTravel.x), y = abs(swipeTravel.y), pinch = abs(swipeSpread)
        let travel = (swipeTravel * swipeTravel).sum().squareRoot()
        let locked: SwipeAxis
        if pinch >= Self.swipeLock, pinch > Self.pinchLead * travel {
            locked = .pinch
        } else if travel >= Self.swipeLock, x >= Self.axisLead * y, x > pinch {
            locked = .horizontal
        } else if travel >= Self.swipeLock, y >= Self.axisLead * x, y > pinch {
            locked = .vertical
        } else {
            return []
        }
        state = .multi(axis: locked)
        let amount = Self.amount(locked, travel: swipeTravel, spread: swipeSpread)
        return [TouchEvent(time: time, kind: .swipe(locked, amount, starts: true))]
    }

    private static func amount(_ axis: SwipeAxis, travel: SIMD2<Double>, spread: Double) -> Double {
        switch axis {
        case .horizontal: travel.x
        case .vertical: -travel.y
        case .pinch: spread
        }
    }

    private func release(time: Double, cancelled: Bool = true) -> [TouchEvent] {
        switch state {
        case .dragging: [TouchEvent(time: time, kind: .button(.left, .up))]
        case .scrolling(sent: true): [TouchEvent(time: time, kind: .scrollEnd(cancelled: cancelled))]
        case let .multi(axis?): [TouchEvent(time: time, kind: .swipeEnd(axis, cancelled: cancelled))]
        default: []
        }
    }
}

private func distance(_ a: SIMD2<Double>, _ b: SIMD2<Double>) -> Double {
    let delta = a - b
    return (delta * delta).sum().squareRoot()
}
