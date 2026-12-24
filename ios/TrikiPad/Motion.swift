import CoreMotion

@MainActor
final class Motion {
    private let manager = CMMotionManager()

    func start(_ handler: @escaping @MainActor (MotionSample) -> Void) {
        guard manager.isDeviceMotionAvailable, !manager.isDeviceMotionActive else { return }
        manager.deviceMotionUpdateInterval = 1.0 / 104
        manager.startDeviceMotionUpdates(to: .main) { motion, _ in
            guard let motion else { return }
            let rate = motion.rotationRate
            let gravity = motion.gravity
            let user = motion.userAcceleration
            // A MEMS accelerometer reads +1 g upwards at rest; CoreMotion's gravity points down.
            let sample = MotionSample(
                time: motion.timestamp,
                frame: Frame(
                    gyro: SIMD3(rate.x, rate.y, rate.z) * (180 / .pi),
                    accel: -SIMD3(gravity.x + user.x, gravity.y + user.y, gravity.z + user.z)),
                gravity: SIMD3(gravity.x, gravity.y, gravity.z))
            MainActor.assumeIsolated { handler(sample) }
        }
    }

    func stop() {
        manager.stopDeviceMotionUpdates()
    }
}
