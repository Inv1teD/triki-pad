import Testing
@testable import TrikiPad

private let flat = Frame(gyro: .zero, accel: SIMD3(0, 0, 1))

private func run(_ resampler: inout Resampler, rate: Double, seconds: Double, from start: Double = 100) -> [Frame] {
    (0..<Int(rate * seconds)).flatMap {
        resampler.push(MotionSample(time: start + Double($0) / rate, frame: flat))
    }
}

private func packet(_ down: Bool) -> [UInt8] {
    Packet.encode(flat, down: down)
}

private func runs(_ states: [Bool]) -> [Bool] {
    states.reduce(into: []) { if $0.last != $1 { $0.append($1) } }
}

struct PacketTests {
    @Test func layout() {
        let bytes = Packet.encode(Frame(gyro: SIMD3(7, -7, 0), accel: SIMD3(0, -0.5, 1)), down: true)
        #expect(bytes == [0x22, 1, 100, 0, 156, 255, 0, 0, 0, 0, 0, 252, 0, 8])
    }

    @Test func clamps() {
        let bytes = Packet.encode(Frame(gyro: SIMD3(1e9, -1e9, .nan), accel: .zero), down: false)
        #expect(Array(bytes[1..<8]) == [0, 255, 127, 0, 128, 0, 0])
    }

    @Test func commands() {
        #expect(Command([0x20, 0x10, 0x00]) == .start)
        #expect(Command([0x20, 0x00]) == .stop)
        #expect(Command([0x20]) == nil)
        #expect(Command([0x21, 0x10]) == nil)
        #expect(Command([0x26, 0x01]) == .approved)
        #expect(Command([0x26, 0x00]) == .notApproved)
        #expect(Command.userAnswer(approved: true) == [0x27, 1])
        #expect(Command.userAnswer(approved: false) == [0x27, 0])
    }
}

struct ResamplerTests {
    @Test(arguments: [50.0, 60, 100, 104, 200])
    func keeps52PerSecond(rate: Double) {
        var resampler = Resampler()
        let count = run(&resampler, rate: rate, seconds: 10).count
        #expect((518...520).contains(count))
    }

    @Test func averagesGyroAndKeepsKnocks() {
        var resampler = Resampler()
        var frames: [Frame] = []
        for index in 0..<12 {
            var frame = flat
            frame.gyro.z = index.isMultiple(of: 2) ? 10 : 30
            if index == 6 { frame.accel.x = 3 }
            frames += resampler.push(MotionSample(time: Double(index) / 104 + 0.001, frame: frame))
        }
        #expect(frames.dropFirst().allSatisfy { abs($0.gyro.z - 20) < 0.001 })
        #expect(frames.filter { $0.accel.x == 3 }.count == 1)
    }

    @Test func skipsAStall() {
        var resampler = Resampler()
        _ = run(&resampler, rate: 104, seconds: 1)
        let resumed = resampler.push(MotionSample(time: 200, frame: flat))
        #expect(resumed.isEmpty)
        #expect(run(&resampler, rate: 104, seconds: 1, from: 200.01).count <= 53)
    }
}

struct ButtonTests {
    @Test func shortPressLastsTwoPackets() {
        var latch = ButtonLatch()
        latch.set(true)
        latch.set(false)
        #expect((0..<5).map { _ in latch.next() } == [true, true, false, false, false])
    }

    @Test func doublePressSurvives() {
        var latch = ButtonLatch()
        for state in [true, false, true, false] { latch.set(state) }
        #expect((0..<9).map { _ in latch.next() } == [true, true, false, false, true, true, false, false, false])
    }

    @Test func drainReleases() {
        var latch = ButtonLatch()
        latch.set(true)
        #expect(latch.drain() == [true, true, false, false])
        #expect(latch.drain().isEmpty)
    }

    @Test func queueDropsMotionNotPresses() {
        var queue = PacketQueue(capacity: 8)
        let states = [false, false, false, true, true, false, false] + Array(repeating: false, count: 40)
        for state in states { queue.append(packet(state)) }
        #expect(queue.motion.count == 8)
        #expect(runs(queue.motion.map(Packet.isDown)) == [false, true, false])
    }

    @Test func queueKeepsLastState() {
        var queue = PacketQueue(capacity: 4)
        for index in 0..<31 { queue.append(packet(index % 4 < 2)) }
        #expect(queue.motion.count <= 4)
        #expect(queue.motion.last.map(Packet.isDown) == (30 % 4 < 2))
    }

    @Test func batchesWholePacketsOnly() {
        var queue = PacketQueue()
        for _ in 0..<5 { queue.append(packet(false)) }
        #expect(queue.batch(maxLength: 13).bytes.isEmpty)
        #expect(queue.batch(maxLength: 20).bytes.count == 14)
        #expect(queue.batch(maxLength: 182).motion == 5)
        queue.remove(queue.batch(maxLength: 28))
        #expect(queue.motion.count == 3)
    }
}
