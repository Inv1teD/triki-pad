import Foundation

/// How the phone lies in front of the user, in quarter turns counterclockwise from portrait.
struct Turn {
    static let hysteresis = 55.0
    static let still = 1.0
    static let leaning = 0.5

    private(set) var quarter = 0
    private var angle = 0.0

    mutating func update(gravity: SIMD3<Double>, yawRate: Double, dt: Double) {
        if hypot(gravity.x, gravity.y) > Self.leaning {
            angle = atan2(-gravity.x, -gravity.y) * 180 / .pi
        } else if abs(yawRate) > Self.still {
            angle += yawRate * min(max(dt, 0), 0.1)
        }
        let off = (angle - Double(quarter) * 90).remainder(dividingBy: 360)
        guard abs(off) > Self.hysteresis else { return }
        rotate(by: Int((off / 90).rounded(.toNearestOrAwayFromZero)))
    }

    mutating func rotateByHand() {
        rotate(by: 1)
        angle = Double(quarter) * 90
    }

    private mutating func rotate(by quarters: Int) {
        let steps = quarters == 0 ? 1 : quarters
        quarter = ((quarter + steps) % 4 + 4) % 4
    }
}
