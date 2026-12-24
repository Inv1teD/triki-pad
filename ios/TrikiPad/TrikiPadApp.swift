import SwiftUI

@main
struct TrikiPadApp: App {
    @UIApplicationDelegateAdaptor(AppDelegate.self) private var delegate
    @Environment(\.scenePhase) private var scenePhase
    @State private var model = PadModel()

    var body: some Scene {
        WindowGroup {
            PadScreen(model: model)
                .onChange(of: scenePhase, initial: true) { _, phase in
                    switch phase {
                    case .active: model.activate()
                    case .inactive: model.resignActive()
                    case .background: model.suspend()
                    @unknown default: break
                    }
                }
        }
    }
}
