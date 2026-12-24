import SwiftUI

struct PairingCard: View {
    let code: String

    var body: some View {
        ZStack {
            Theme.background.opacity(0.85).ignoresSafeArea()
            VStack(spacing: 18) {
                Text("Allow on the computer")
                    .font(.title3.weight(.semibold))
                    .foregroundStyle(Theme.ink)
                Text(verbatim: code)
                    .font(.system(size: 52, weight: .semibold).monospacedDigit())
                    .foregroundStyle(Theme.led)
                    .lineLimit(1)
                    .minimumScaleFactor(0.5)
                    .accessibilityLabel(Text(verbatim: spelled))
                Text("Check that the code is the same there")
                    .font(.subheadline)
                    .foregroundStyle(Theme.dim)
            }
            .multilineTextAlignment(.center)
            .padding(28)
            .frame(maxWidth: .infinity)
            .background(Theme.panel, in: .rect(cornerRadius: 24))
            .overlay(RoundedRectangle(cornerRadius: 24).stroke(Theme.dim.opacity(0.3)))
            .padding(.horizontal, 28)
        }
        .accessibilityAddTraits(.isModal)
        .onAppear {
            AccessibilityNotification.Announcement(
                "\(String(localized: "Allow on the computer")). \(spelled)"
            ).post()
        }
    }

    private var spelled: String {
        code.filter(\.isNumber).map(String.init).joined(separator: " ")
    }
}
