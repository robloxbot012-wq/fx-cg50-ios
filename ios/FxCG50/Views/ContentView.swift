import SwiftUI

struct ContentView: View {
    @EnvironmentObject var controller: EmulatorController
    @State private var showRomManager = false
    @State private var showSaveStates = false

    private var errorAlertPresented: Binding<Bool> {
        Binding(
            get: { controller.lastError != nil && !showRomManager && !showSaveStates },
            set: { isPresented in
                if !isPresented {
                    controller.lastError = nil
                }
            }
        )
    }

    var body: some View {
        GeometryReader { geometry in
            if geometry.size.width > geometry.size.height {
                LandscapeFocusView(
                    showRomManager: $showRomManager,
                    showSaveStates: $showSaveStates
                )
            } else {
                PortraitFaceplateView(
                    showRomManager: $showRomManager,
                    showSaveStates: $showSaveStates
                )
            }
        }
        .sheet(isPresented: $showRomManager) {
            RomManagerSheet()
        }
        .sheet(isPresented: $showSaveStates) {
            SaveStateSheet()
        }
        .alert("Emulator Error", isPresented: errorAlertPresented) {
            Button("OK", role: .cancel) {
                controller.lastError = nil
            }
        } message: {
            Text(controller.lastError ?? "")
        }
    }
}
