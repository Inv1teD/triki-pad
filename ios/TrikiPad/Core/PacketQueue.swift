struct PacketQueue {
    static let touchCapacity = 64

    struct Batch {
        var bytes: [UInt8] = []
        var touches = 0
        var motion = 0
    }

    let capacity: Int
    private(set) var touches: [[UInt8]] = []
    private(set) var motion: [[UInt8]] = []

    init(capacity: Int = 26) {
        self.capacity = capacity
    }

    var isEmpty: Bool { touches.isEmpty && motion.isEmpty }

    mutating func append(_ packet: [UInt8]) {
        if packet.first != Packet.header {
            appendTouch(packet)
        } else {
            motion.append(packet)
            while motion.count > capacity { dropMotion() }
        }
    }

    func batch(maxLength: Int) -> Batch {
        var batch = Batch()
        for packet in touches {
            // An answer about approval travels alone in its frame.
            if packet.first == Command.answerHeader {
                if batch.bytes.isEmpty, packet.count <= maxLength {
                    batch.bytes = packet
                    batch.touches = 1
                }
                return batch
            }
            guard batch.bytes.count + packet.count <= maxLength else { return batch }
            batch.bytes += packet
            batch.touches += 1
        }
        for packet in motion {
            guard batch.bytes.count + packet.count <= maxLength else { break }
            batch.bytes += packet
            batch.motion += 1
        }
        return batch
    }

    mutating func remove(_ batch: Batch) {
        touches.removeFirst(min(batch.touches, touches.count))
        motion.removeFirst(min(batch.motion, motion.count))
    }

    mutating func clear() {
        touches.removeAll()
        motion.removeAll()
    }

    private mutating func appendTouch(_ packet: [UInt8]) {
        if let last = touches.last, let sum = TouchPacket.merged(last, packet) {
            touches[touches.count - 1] = sum
            return
        }
        touches.append(packet)
        let expendable = [TouchPacket.move, TouchPacket.scroll, TouchPacket.touch]
        if touches.count > Self.touchCapacity, let index = touches.firstIndex(where: { $0[0] == TouchPacket.header && expendable.contains($0[1]) }) {
            touches.remove(at: index)
        }
    }

    private mutating func dropMotion() {
        for length in [ButtonLatch.minPackets + 1, 2] {
            if let index = firstRun(atLeast: length) {
                motion.remove(at: index)
                return
            }
        }
        motion.removeFirst(min(2, motion.count))
    }

    private func firstRun(atLeast length: Int) -> Int? {
        var start = 0
        for index in motion.indices {
            if Packet.isDown(motion[index]) != Packet.isDown(motion[start]) { start = index }
            if index - start + 1 >= length { return start }
        }
        return nil
    }
}
