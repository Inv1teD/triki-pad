enum TouchPacket {
    static let size = 8
    static let header: UInt8 = 0x23
    static let move: UInt8 = 1
    static let scroll: UInt8 = 2
    static let scrollEnd: UInt8 = 3
    static let button: UInt8 = 4
    static let request: UInt8 = 5
    static let touch: UInt8 = 6
    static let unit = 0.005

    static func make(_ kind: UInt8, time: UInt16, a: Int16 = 0, b: Int16 = 0) -> [UInt8] {
        var bytes = [header, kind]
        for value in [time, UInt16(bitPattern: a), UInt16(bitPattern: b)] {
            bytes.append(UInt8(truncatingIfNeeded: value))
            bytes.append(UInt8(truncatingIfNeeded: value >> 8))
        }
        return bytes
    }

    static func merged(_ first: [UInt8], _ second: [UInt8]) -> [UInt8]? {
        let kind = second[1]
        guard first[0] == header, second[0] == header, first[1] == kind, kind == move || kind == scroll,
              let a = Int16(exactly: Int(value(first, 4)) + Int(value(second, 4))),
              let b = Int16(exactly: Int(value(first, 6)) + Int(value(second, 6)))
        else { return nil }
        return make(kind, time: UInt16(bitPattern: value(second, 2)), a: a, b: b)
    }

    static func value(_ packet: [UInt8], _ offset: Int) -> Int16 {
        Int16(bitPattern: UInt16(packet[offset]) | UInt16(packet[offset + 1]) << 8)
    }
}

struct TouchEncoder {
    private var moveRest = SIMD2<Double>.zero
    private var scrollRest = SIMD2<Double>.zero

    mutating func encode(_ event: TouchEvent) -> [UInt8]? {
        let time = UInt16(truncatingIfNeeded: Int64((event.time * 1000).rounded()))
        switch event.kind {
        case .touch:
            return TouchPacket.make(TouchPacket.touch, time: time)
        case let .move(delta):
            return Self.motion(TouchPacket.move, delta, rest: &moveRest, time: time)
        case let .scroll(delta):
            return Self.motion(TouchPacket.scroll, delta, rest: &scrollRest, time: time)
        case let .scrollEnd(cancelled):
            scrollRest = .zero
            return TouchPacket.make(TouchPacket.scrollEnd, time: time, a: cancelled ? 1 : 0)
        case let .button(button, action):
            return TouchPacket.make(TouchPacket.button, time: time, a: button.rawValue, b: action.rawValue)
        case let .request(enter):
            return TouchPacket.make(TouchPacket.request, time: time, a: enter ? 1 : 0)
        }
    }

    private static func motion(
        _ kind: UInt8, _ delta: SIMD2<Double>, rest: inout SIMD2<Double>, time: UInt16
    ) -> [UInt8]? {
        let exact = delta / TouchPacket.unit + rest
        let x = Int16(min(max(exact.x.rounded(), -32767), 32767))
        let y = Int16(min(max(exact.y.rounded(), -32767), 32767))
        rest = exact - SIMD2(Double(x), Double(y))
        return x == 0 && y == 0 ? nil : TouchPacket.make(kind, time: time, a: x, b: y)
    }
}
