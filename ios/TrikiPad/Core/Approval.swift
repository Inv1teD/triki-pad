enum Pairing: Equatable {
    case ask(code: String)
    case waiting(code: String)

    var code: String {
        switch self {
        case let .ask(code), let .waiting(code): code
        }
    }
}

struct Approval {
    /// A tap meant for whatever was on screen before must not approve.
    static let armDelay = 0.7

    let code: String
    private(set) var trusted: Bool
    private(set) var card: Pairing?
    private var askedAt: Double
    private var computerApproved = false
    private var answered = false

    init(code: String, trusted: Bool, at now: Double) {
        self.code = code
        self.trusted = trusted
        askedAt = now
        card = trusted ? nil : .ask(code: code)
    }

    mutating func computerSays(approved: Bool, at now: Double) {
        computerApproved = approved
        if approved {
            if trusted { card = nil }
        } else if card == nil, !answered {
            card = .ask(code: code)
            askedAt = now
        }
    }

    mutating func confirm(_ shown: String, at now: Double) -> Bool {
        guard card == .ask(code: shown), shown == code, now - askedAt >= Self.armDelay else { return false }
        trusted = true
        answered = true
        card = computerApproved ? nil : .waiting(code: code)
        return true
    }

    mutating func cancel(_ shown: String) -> Bool {
        guard card == .ask(code: shown), shown == code else { return false }
        trusted = false
        answered = true
        card = nil
        return true
    }
}
