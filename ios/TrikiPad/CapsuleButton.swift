import SwiftUI

/// Fires only when the touch starts and ends on it; a system Button also accepts a lift nearby.
struct CapsuleButton: View {
    let title: LocalizedStringKey
    var icon: String?
    var tint = Theme.led
    let action: () -> Void
    @State private var size = CGSize.zero
    @GestureState private var held = false

    var body: some View {
        label
            .font(.headline)
            .foregroundStyle(tint)
            .padding(.horizontal, icon == nil ? 22 : 14)
            .frame(minHeight: 44)
            .background(Capsule().fill(tint.opacity(held ? 0.3 : 0.15)))
            .contentShape(Capsule())
            .onGeometryChange(for: CGSize.self, of: \.size) { size = $0 }
            .gesture(DragGesture(minimumDistance: 0)
                .updating($held) { value, held, _ in held = contains(value.location) }
                .onEnded {
                    if contains($0.location) { action() }
                })
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(title)
            .accessibilityAddTraits(.isButton)
            .accessibilityAction { action() }
    }

    @ViewBuilder private var label: some View {
        if let icon { Image(systemName: icon) } else { Text(title) }
    }

    private func contains(_ point: CGPoint) -> Bool {
        CGRect(origin: .zero, size: size).contains(point)
    }
}
