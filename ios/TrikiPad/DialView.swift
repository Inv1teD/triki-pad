import SwiftUI

struct DialView: View {
    let pressed: Bool
    let connected: Bool
    let angle: Double
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        ZStack {
            Ticks(lit: false)
            Ticks(lit: true).opacity(pressed ? 1 : 0)
            CapShape()
                .fill(Theme.panel)
                .overlay(CapShape().stroke(pressed ? Theme.led : Theme.dim.opacity(0.35), lineWidth: 2))
                .shadow(color: Theme.led.opacity(pressed ? 0.45 : 0), radius: 28)
                .padding(62)
                .scaleEffect(pressed && !reduceMotion ? 0.95 : 1)
            Circle()
                .fill(pressed || connected ? Theme.led : Theme.dim.opacity(0.5))
                .frame(width: 14, height: 14)
                .shadow(color: Theme.led.opacity(pressed || connected ? 0.8 : 0), radius: 10)
        }
        .rotationEffect(.degrees(reduceMotion ? 0 : angle))
        .animation(.easeOut(duration: pressed ? 0.05 : 0.25), value: pressed)
        .aspectRatio(1, contentMode: .fit)
        .accessibilityHidden(true)
    }
}

private struct Ticks: View {
    let lit: Bool
    private static let count = 120

    var body: some View {
        Canvas { context, size in
            let center = CGPoint(x: size.width / 2, y: size.height / 2)
            let radius = min(size.width, size.height) / 2 - 8
            for index in 0..<Self.count {
                let turn = Double(index) / Double(Self.count)
                let fromTop = min(turn, 1 - turn)
                let marker = max(0, 1 - fromTop / 0.16)
                let length = 10 + 8 * marker
                let direction = CGVector(dx: sin(turn * 2 * .pi), dy: -cos(turn * 2 * .pi))
                var path = Path()
                path.move(to: CGPoint(
                    x: center.x + direction.dx * (radius - length),
                    y: center.y + direction.dy * (radius - length)))
                path.addLine(to: CGPoint(
                    x: center.x + direction.dx * radius, y: center.y + direction.dy * radius))
                let color = lit
                    ? Theme.led.opacity(0.65 + 0.35 * marker)
                    : marker > 0 ? Theme.led.opacity(0.2 + 0.7 * marker) : Theme.dim.opacity(0.35)
                context.stroke(path, with: .color(color), style: StrokeStyle(lineWidth: 2.5, lineCap: .round))
            }
        }
    }
}

private struct CapShape: Shape {
    func path(in rect: CGRect) -> Path {
        let center = CGPoint(x: rect.midX, y: rect.midY)
        let radius = min(rect.width, rect.height) / 2
        var path = Path()
        for step in 0...360 {
            let theta = Double(step) * .pi / 180
            let r = radius * (0.965 + 0.035 * cos(theta * 12))
            let point = CGPoint(x: center.x + r * sin(theta), y: center.y - r * cos(theta))
            step == 0 ? path.move(to: point) : path.addLine(to: point)
        }
        path.closeSubpath()
        return path
    }
}

struct RippleView: View {
    let ripple: Ripple
    let done: () -> Void
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var progress = 0.0

    var body: some View {
        let shown = ripple.progress ?? progress
        let diameter = reduceMotion ? 110 : 60 + 620 * shown
        Circle()
            .stroke(Theme.led, lineWidth: 2)
            .frame(width: diameter, height: diameter)
            .opacity(0.7 * (1 - shown))
            .position(ripple.point)
            .onAppear {
                guard ripple.progress == nil else { return }
                withAnimation(.easeOut(duration: 0.6)) {
                    progress = 1
                } completion: {
                    done()
                }
            }
    }
}
