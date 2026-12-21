import SwiftUI

@main
struct FxCG50App: App {
    @StateObject private var controller = EmulatorController()
    @Environment(\.scenePhase) private var scenePhase
    
    var body: some Scene {
        WindowGroup {
            ContentView()
                .environmentObject(controller)
        }
        .onChange(of: scenePhase) { newPhase in
            if newPhase != .active {
                controller.autoSaveAndPause()
            } else {
                controller.resumeOrBoot()
            }
        }
    }
}