import SwiftUI

struct PressSurface: UIViewRepresentable {
    let onDown: (CGPoint) -> Void
    let onUp: () -> Void

    func makeUIView(context: Context) -> PressUIView {
        let view = PressUIView()
        view.isMultipleTouchEnabled = true
        view.isAccessibilityElement = true
        view.accessibilityTraits = [.button, .allowsDirectInteraction]
        view.accessibilityLabel = String(localized: "Press area")
        view.accessibilityHint = String(localized: "Works like the button on the cap")
        updateUIView(view, context: context)
        return view
    }

    func updateUIView(_ view: PressUIView, context: Context) {
        view.onDown = onDown
        view.onUp = onUp
    }
}

final class PressUIView: UIView {
    var onDown: (CGPoint) -> Void = { _ in }
    var onUp: () -> Void = {}
    private var fingers: Set<UITouch> = []

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        let first = fingers.isEmpty
        fingers.formUnion(touches)
        if first, let touch = touches.first { onDown(touch.location(in: self)) }
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        lift(touches)
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        lift(touches)
    }

    override func accessibilityActivate() -> Bool {
        onDown(CGPoint(x: bounds.midX, y: bounds.midY))
        Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(120))
            self?.onUp()
        }
        return true
    }

    private func lift(_ touches: Set<UITouch>) {
        guard !fingers.isEmpty else { return }
        fingers.subtract(touches)
        if fingers.isEmpty { onUp() }
    }
}
