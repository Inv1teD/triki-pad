struct MotionSample: Sendable {
    var time: Double
    var frame: Frame
    var gravity = SIMD3<Double>(0, 0, -1)
}

struct Resampler {
    static let rate = 52.0
    static let period = 1 / rate
    static let maxGap = 0.1

    private var nextTick: Double?
    private var last: MotionSample?
    private var bucket: [Frame] = []
    private var previousAccel: SIMD3<Double>?

    mutating func push(_ sample: MotionSample) -> [Frame] {
        guard let previous = last, var tick = nextTick,
              sample.time - previous.time <= Self.maxGap, sample.time >= previous.time
        else {
            nextTick = sample.time + Self.period
            last = sample
            bucket = [sample.frame]
            return []
        }
        var frames: [Frame] = []
        while sample.time >= tick {
            frames.append(close(holding: previous.frame))
            tick += Self.period
        }
        nextTick = tick
        last = sample
        bucket.append(sample.frame)
        return frames
    }

    private mutating func close(holding held: Frame) -> Frame {
        let samples = bucket.isEmpty ? [held] : bucket
        bucket.removeAll(keepingCapacity: true)
        let gyro = samples.reduce(SIMD3<Double>.zero) { $0 + $1.gyro } / Double(samples.count)
        var accel = samples[samples.count - 1].accel
        if let reference = previousAccel {
            var farthest = -1.0
            for candidate in samples {
                let delta = candidate.accel - reference
                let distance = (delta * delta).sum()
                if distance > farthest {
                    farthest = distance
                    accel = candidate.accel
                }
            }
        }
        previousAccel = accel
        return Frame(gyro: gyro, accel: accel)
    }
}
