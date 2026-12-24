struct Frame: Equatable, Sendable {
    var gyro: SIMD3<Double>
    var accel: SIMD3<Double>
}

enum Packet {
    static let size = 14
    static let header: UInt8 = 0x22
    static let gyroUnit = 0.07
    static let accelUnitsPerG = 2048.0

    static func encode(_ frame: Frame, down: Bool) -> [UInt8] {
        var bytes: [UInt8] = [header, down ? 1 : 0]
        bytes.reserveCapacity(size)
        let values = [
            frame.gyro.x / gyroUnit, frame.gyro.y / gyroUnit, frame.gyro.z / gyroUnit,
            frame.accel.x * accelUnitsPerG, frame.accel.y * accelUnitsPerG, frame.accel.z * accelUnitsPerG,
        ]
        for value in values {
            let raw = UInt16(bitPattern: clamped(value))
            bytes.append(UInt8(truncatingIfNeeded: raw))
            bytes.append(UInt8(truncatingIfNeeded: raw >> 8))
        }
        return bytes
    }

    static func isDown(_ packet: [UInt8]) -> Bool {
        packet.count > 1 && packet[1] & 1 != 0
    }

    private static func clamped(_ value: Double) -> Int16 {
        guard !value.isNaN else { return 0 }
        return Int16(min(max(value.rounded(), Double(Int16.min)), Double(Int16.max)))
    }
}

enum Command: Equatable {
    case start, stop, enterTrackpad, leaveTrackpad, approved, notApproved

    init?(_ bytes: some Sequence<UInt8>) {
        switch Array(bytes.prefix(2)) {
        case [0x20, 0x10]: self = .start
        case [0x20, 0x00]: self = .stop
        case [0x21, 0x01]: self = .enterTrackpad
        case [0x21, 0x00]: self = .leaveTrackpad
        case [0x26, 0x01]: self = .approved
        case [0x26, 0x00]: self = .notApproved
        default: return nil
        }
    }

    static let answerHeader: UInt8 = 0x27

    static func userAnswer(approved: Bool) -> [UInt8] { [answerHeader, approved ? 1 : 0] }
}
