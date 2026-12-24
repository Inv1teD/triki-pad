enum MouseButton: Int16, Equatable, Sendable {
    case left, right
}

enum ButtonAction: Int16, Equatable, Sendable {
    case up, down, drag
}

struct TouchEvent: Equatable, Sendable {
    enum Kind: Equatable, Sendable {
        case touch
        case move(SIMD2<Double>)
        case scroll(SIMD2<Double>)
        case scrollEnd(cancelled: Bool)
        case button(MouseButton, ButtonAction)
        case request(enter: Bool)
    }

    var time: Double
    var kind: Kind
}

struct Recognizer {
    static let slop = 1.5
    static let tapTime = 0.18
    static let dragGap = 0.3
    static let dragRadius = 8.0
    static let clickLength = 0.015
    static let palmRadius = 12.0

    struct Sample {
        var id: Int
        var point: SIMD2<Double>
        var radius: Double = 0
    }

    private struct Finger {
        var start: SIMD2<Double>
        var last: SIMD2<Double>
        var travel: Double { distance(start, last) }
    }

    private enum State: Equatable {
        case idle
        case pending(id: Int, drag: Bool)
        case moving(id: Int)
        case dragging(id: Int)
        case pair(liftedTravel: Double?)
        case scrolling(sent: Bool)
        case ignoring
    }

    private var state = State.idle
    private var fingers: [Int: Finger] = [:]
    private var palms: Set<Int> = []
    private var startTime = 0.0
    private var lastTap: (time: Double, point: SIMD2<Double>)?
    private var reanchor = false

    var isIdle: Bool { fingers.isEmpty && palms.isEmpty }

    var deadline: Double? {
        switch state {
        case .pending, .pair: startTime + Self.tapTime
        default: nil
        }
    }

    mutating func began(_ sample: Sample, time: Double) -> [TouchEvent] {
        guard sample.radius < Self.palmRadius else {
            palms.insert(sample.id)
            return []
        }
        var events = tick(time)
        fingers[sample.id] = Finger(start: sample.point, last: sample.point)
        reanchor = fingers.count > 1
        events.append(TouchEvent(time: time, kind: .touch))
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
        case .moving where fingers.count == 2:
            state = .scrolling(sent: false)
        case .dragging where fingers.count == 2, .ignoring:
            break
        default:
            events += release(time: time)
            state = .ignoring
        }
        return events
    }

    mutating func moved(_ samples: [Sample], time: Double) -> [TouchEvent] {
        var events = tick(time)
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
            fingers[sample.id] = finger
        }
        reanchor = false
        switch state {
        case let .pending(id, drag):
            if let finger = fingers[id], finger.travel >= Self.slop {
                events += startPointing(id: id, drag: drag, time: time)
            }
        case let .moving(id), let .dragging(id):
            if let delta = deltas[id], delta != .zero {
                events.append(TouchEvent(time: time, kind: .move(delta)))
            }
        case let .pair(lifted):
            let travel = fingers.values.reduce(lifted ?? 0) { $0 + $1.travel } / 2
            if travel >= Self.slop {
                state = lifted == nil ? .scrolling(sent: false) : .ignoring
            }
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
        case .moving:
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
            events += release(time: time, scrollCancelled: false)
            state = .ignoring
        case .dragging, .idle, .ignoring:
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
        guard let deadline, time >= deadline else { return [] }
        switch state {
        case let .pending(id, drag):
            return startPointing(id: id, drag: drag, time: deadline)
        case let .pair(lifted):
            state = lifted == nil ? .scrolling(sent: false) : .ignoring
        default:
            break
        }
        return []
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

    private func release(time: Double, scrollCancelled: Bool = true) -> [TouchEvent] {
        switch state {
        case .dragging: [TouchEvent(time: time, kind: .button(.left, .up))]
        case .scrolling(sent: true): [TouchEvent(time: time, kind: .scrollEnd(cancelled: scrollCancelled))]
        default: []
        }
    }
}

private func distance(_ a: SIMD2<Double>, _ b: SIMD2<Double>) -> Double {
    let delta = a - b
    return (delta * delta).sum().squareRoot()
}
