import SwiftUI

struct PairingCard: View {
    let pairing: Pairing
    let confirm: (String) -> Void
    let cancel: (String) -> Void
    @State private var armed = false

    var body: some View {
        ZStack {
            Theme.background.opacity(0.85).ignoresSafeArea()
            VStack(spacing: 18) {
                Text(title)
                    .font(.title3.weight(.semibold))
                    .foregroundStyle(Theme.ink)
                Text(verbatim: code)
                    .font(.system(size: 52, weight: .semibold).monospacedDigit())
                    .foregroundStyle(Theme.led)
                    .lineLimit(1)
                    .minimumScaleFactor(0.5)
                    .accessibilityLabel(Text(verbatim: spelled))
                if case .ask = pairing {
                    Text("Check that it shows the same code")
                        .font(.subheadline)
                        .foregroundStyle(Theme.dim)
                    ViewThatFits(in: .horizontal) {
                        HStack(spacing: 14) { buttons }
                        VStack(spacing: 12) { buttons }
                    }
                    .padding(.top, 4)
                }
            }
            .multilineTextAlignment(.center)
            .padding(28)
            .frame(maxWidth: .infinity)
            .background(Theme.panel, in: .rect(cornerRadius: 24))
            .overlay(RoundedRectangle(cornerRadius: 24).stroke(Theme.dim.opacity(0.3)))
            .padding(.horizontal, 28)
        }
        .accessibilityAddTraits(.isModal)
        .task {
            try? await Task.sleep(for: .seconds(Approval.armDelay))
            armed = true
        }
        .onChange(of: pairing, initial: true) {
            AccessibilityNotification.Announcement("\(String(localized: title)). \(spelled)").post()
        }
    }

    @ViewBuilder private var buttons: some View {
        CapsuleButton(title: "Cancel", tint: Theme.dim) { cancel(code) }
        CapsuleButton(title: "Same code") { confirm(code) }
            .allowsHitTesting(armed)
            .opacity(armed ? 1 : 0.4)
    }

    private var title: LocalizedStringResource {
        switch pairing {
        case .ask: "Allow this computer?"
        case .waiting: "Now allow it on the computer"
        }
    }

    private var code: String { pairing.code }

    private var spelled: String {
        code.filter(\.isNumber).map(String.init).joined(separator: " ")
    }
}
