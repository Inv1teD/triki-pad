import UIKit

final class AppDelegate: NSObject, UIApplicationDelegate {
    func application(
        _ application: UIApplication, supportedInterfaceOrientationsFor window: UIWindow?
    ) -> UIInterfaceOrientationMask {
        Orientation.mask
    }
}

/// Turns the interface by itself: iOS ignores a turn when the phone lies flat or rotation is locked.
@MainActor
enum Orientation {
    fileprivate(set) static var mask = UIInterfaceOrientationMask.portrait

    static func show(quarter: Int) {
        // iPhones without a Home button have no upside-down interface; the content is flipped instead.
        let wanted: UIInterfaceOrientationMask = switch quarter {
        case 1: .landscapeRight
        case 3: .landscapeLeft
        default: .portrait
        }
        guard wanted != mask else { return }
        mask = wanted
        for case let scene as UIWindowScene in UIApplication.shared.connectedScenes {
            scene.requestGeometryUpdate(.iOS(interfaceOrientations: wanted))
            for window in scene.windows {
                window.rootViewController?.setNeedsUpdateOfSupportedInterfaceOrientations()
            }
        }
    }
}
