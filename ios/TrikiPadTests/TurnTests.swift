import Testing
@testable import TrikiPad

struct TurnTests {
    private let flat = SIMD3<Double>(0, 0, -1)

    private func spin(_ turn: inout Turn, _ degrees: Double, gravity: SIMD3<Double>? = nil) {
        for _ in 0..<100 {
            turn.update(gravity: gravity ?? flat, yawRate: degrees, dt: 0.01)
        }
    }

    @Test func turningOnTheTableChangesTheOrientation() {
        var turn = Turn()
        spin(&turn, 90)
        #expect(turn.quarter == 1)
        spin(&turn, -90)
        #expect(turn.quarter == 0)
        spin(&turn, -90)
        #expect(turn.quarter == 3)
        spin(&turn, -90)
        #expect(turn.quarter == 2)
    }

    @Test func smallTurnsAndSensorNoiseChangeNothing() {
        var turn = Turn()
        spin(&turn, 40)
        spin(&turn, -80)
        #expect(turn.quarter == 0)
        spin(&turn, 40)
        for _ in 0..<60 { spin(&turn, 0.8) }
        #expect(turn.quarter == 0)
    }

    @Test func orientationHoldsNearTheBoundary() {
        var turn = Turn()
        spin(&turn, 60)
        #expect(turn.quarter == 1)
        spin(&turn, -20)
        #expect(turn.quarter == 1)
    }

    @Test func gravityDecidesWhenThePhoneIsHeld() {
        var turn = Turn()
        for (gravity, quarter) in [
            (SIMD3(-0.9, 0, -0.4), 1), (SIMD3(0.9, 0, -0.4), 3), (SIMD3(0, 0.9, -0.4), 2), (SIMD3(0, -0.9, -0.4), 0),
        ] {
            turn.update(gravity: gravity, yawRate: 0, dt: 0.01)
            #expect(turn.quarter == quarter)
        }
    }

    @Test func turningByHandSticks() {
        var turn = Turn()
        turn.rotateByHand()
        #expect(turn.quarter == 1)
        spin(&turn, 30)
        #expect(turn.quarter == 1)
        spin(&turn, 60)
        #expect(turn.quarter == 2)
    }
}
