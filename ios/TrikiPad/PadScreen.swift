import SwiftUI

struct PadScreen: View {
    let model: PadModel
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        ZStack {
            Theme.background.ignoresSafeArea()
            if model.trackpad {
                TrackpadScreen(model: model)
                    .rotationEffect(.degrees(model.flipped ? 180 : 0))
                    .transition(.opacity)
            } else {
                CapScreen(model: model).transition(.opacity)
            }
            if let pairing = model.pairing {
                PairingCard(pairing: pairing, confirm: model.confirmPairing, cancel: model.cancelPairing)
                    // A new code is a new card: a press begun on the old one is dropped.
                    .id(pairing.code)
            }
        }
        .animation(reduceMotion ? nil : .easeInOut(duration: 0.2), value: model.trackpad)
        .defersSystemGestures(on: .all)
        .persistentSystemOverlays(.hidden)
        .preferredColorScheme(.dark)
    }
}

private struct CapScreen: View {
    let model: PadModel
    private static let hintPresses = 3

    var body: some View {
        ZStack {
            DialView(pressed: model.pressed, connected: model.status == .connected, angle: model.angle)
                .padding(24)
                .ignoresSafeArea()
            ZStack {
                ForEach(model.ripples) { ripple in
                    RippleView(ripple: ripple) { model.remove(ripple) }
                }
            }
            .ignoresSafeArea()
            .allowsHitTesting(false)
            .accessibilityHidden(true)
            PressSurface(onDown: model.press(at:), onUp: model.release)
                .ignoresSafeArea()
            VStack {
                StatusLine(status: model.status)
                Spacer()
                if model.trackpadSupported {
                    CapsuleButton(title: "Trackpad", action: model.requestTrackpad)
                        .padding(.bottom, 8)
                }
                Text(model.trackpadSupported
                    ? "Press anywhere. Double tap turns the phone into a trackpad."
                    : "Press anywhere. Turn the phone like the cap.")
                    .font(.subheadline)
                    .foregroundStyle(Theme.dim)
                    .multilineTextAlignment(.center)
                    .opacity(model.presses < Self.hintPresses ? 1 : 0)
                    .animation(.easeOut(duration: 0.6), value: model.presses)
                    .accessibilityHidden(model.presses >= Self.hintPresses)
                    .allowsHitTesting(false)
            }
            .padding(.horizontal, 32)
            .padding(.vertical, 20)
        }
    }
}

struct StatusLine: View {
    let status: LinkStatus
    @Environment(\.openURL) private var openURL

    var body: some View {
        VStack(spacing: 14) {
            HStack(spacing: 8) {
                Circle()
                    .fill(color)
                    .frame(width: 8, height: 8)
                    .accessibilityHidden(true)
                Text(title)
                    .font(.headline)
                    .foregroundStyle(Theme.ink)
                    .multilineTextAlignment(.center)
            }
            .allowsHitTesting(false)
            .accessibilityElement(children: .combine)
            if status == .noPermission {
                Button("Open Settings") {
                    if let url = URL(string: UIApplication.openSettingsURLString) { openURL(url) }
                }
                .buttonStyle(.bordered)
                .tint(Theme.led)
                .controlSize(.large)
            }
        }
        .onChange(of: status) {
            AccessibilityNotification.Announcement(String(localized: title)).post()
        }
    }

    private var title: LocalizedStringResource {
        switch status {
        case .starting: "Starting Bluetooth"
        case .unsupported: "Bluetooth is not available"
        case .noPermission: "No Bluetooth permission"
        case .bluetoothOff: "Bluetooth is off"
        case .waiting: "Waiting for the computer"
        case .connected: "Connected"
        case .outdated: "Update Triki Pad on the computer"
        case .bluetoothError: "Bluetooth error"
        }
    }

    private var color: Color {
        switch status {
        case .connected: Theme.led
        case .waiting, .starting: Theme.dim
        case .unsupported, .noPermission, .bluetoothOff, .outdated, .bluetoothError: Theme.amber
        }
    }
}
