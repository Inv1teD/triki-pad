struct Seat<ID: Equatable> {
    static var timeout: Double { 10 }

    private enum State {
        case empty
        case subscribed(ID, deadline: Double)
        case handshaking(ID, deadline: Double)
        case held(ID)
        case released
    }

    private var state = State.empty

    var isOpen: Bool {
        switch state {
        case .empty, .released: true
        default: false
        }
    }

    var deadline: Double? {
        switch state {
        case let .subscribed(_, deadline), let .handshaking(_, deadline): deadline
        default: nil
        }
    }

    func admits(_ newcomer: ID, at now: Double) -> Bool {
        switch state {
        case .empty, .released, .subscribed: true
        case let .handshaking(id, deadline): id == newcomer || now >= deadline
        case let .held(id): id == newcomer
        }
    }

    mutating func subscribe(_ id: ID, at now: Double) {
        state = .subscribed(id, deadline: now + Self.timeout)
    }

    mutating func startHandshake(at now: Double) {
        if case let .subscribed(id, _) = state { state = .handshaking(id, deadline: now + Self.timeout) }
    }

    mutating func finishHandshake() {
        if case let .handshaking(id, _) = state { state = .held(id) }
    }

    mutating func release() {
        state = .released
    }

    mutating func expire(at now: Double) -> Bool {
        guard let deadline, now >= deadline else { return false }
        state = .released
        return true
    }

    mutating func clear() {
        state = .empty
    }
}
