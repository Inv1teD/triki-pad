struct ButtonLatch {
    static let minPackets = 2
    private static let maxPending = 8

    private(set) var current = false
    private var pending: [Bool] = []
    private var held = minPackets

    var isSettled: Bool { pending.isEmpty && (!current || held >= Self.minPackets) }

    mutating func set(_ down: Bool) {
        guard down != (pending.last ?? current) else { return }
        pending.append(down)
        if pending.count > Self.maxPending { pending.removeFirst(2) }
    }

    mutating func next() -> Bool {
        if held >= Self.minPackets, !pending.isEmpty {
            current = pending.removeFirst()
            held = 0
        }
        held += 1
        return current
    }

    mutating func reset(to down: Bool) {
        current = down
        pending.removeAll()
        held = Self.minPackets
    }

    mutating func drain() -> [Bool] {
        set(false)
        var states: [Bool] = []
        while !isSettled { states.append(next()) }
        if !states.isEmpty { states.append(next()) }
        return states
    }
}
