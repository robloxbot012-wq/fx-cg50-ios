import SwiftUI

struct SaveStateSheet: View {
    @EnvironmentObject var controller: EmulatorController
    @Environment(\.dismiss) private var dismiss
    @State private var statusTitle = ""
    @State private var statusMessage: String?
    @State private var showResetConfirm = false
    @State private var refreshTick = 0

    private var alertPresented: Binding<Bool> {
        Binding(get: { statusMessage != nil }, set: { if !$0 { statusMessage = nil } })
    }

    var body: some View {
        NavigationStack {
            List {
                Section {
                    stateRow(slot: 0, title: "Auto-Resume", allowSave: false)
                } header: {
                    Text("Auto-Resume")
                } footer: {
                    Text("Scoped to \(controller.activeRomDisplayName). Automatically updated when switching ROMs or leaving the app.")
                }

                Section("Save Slots") {
                    ForEach(1...4, id: \.self) { slot in
                        stateRow(slot: slot, title: "Slot \(slot)", allowSave: true)
                    }
                }

                Section {
                    Button("Reset Machine", role: .destructive) {
                        showResetConfirm = true
                    }
                }
            }
            .navigationTitle("Save States")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
        }
        .confirmationDialog(
            "Reset Calculator?",
            isPresented: $showResetConfirm,
            titleVisibility: .visible
        ) {
            Button("Reset Machine", role: .destructive) {
                if controller.resetMachine() {
                    dismiss()
                } else {
                    statusTitle = "Reset Failed"
                    statusMessage = controller.lastError ?? "Could not reset calculator."
                    controller.lastError = nil
                }
            }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("Unsaved RAM state will be cleared. Your saved slots and flash storage are preserved.")
        }
        .alert(statusTitle, isPresented: alertPresented) {
            Button("OK", role: .cancel) { statusMessage = nil }
        } message: {
            Text(statusMessage ?? "")
        }
        .onChange(of: controller.stateRevision) { _ in refreshTick &+= 1 }
    }

    @ViewBuilder
    private func stateRow(slot: Int, title: String, allowSave: Bool) -> some View {
        let _ = refreshTick
        let _ = controller.stateRevision
        let meta = LocalStorage.shared.slotMetadata(namespace: controller.storageNamespace, slot: slot)

        HStack(spacing: 6) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(.body.weight(.medium))
                Text(metadataSummary(meta)).font(.caption).foregroundColor(.secondary).lineLimit(1)
            }
            Spacer(minLength: 4)
            if allowSave {
                Button("Save") {
                    if controller.saveSlot(slot) {
                        refreshTick &+= 1
                    } else {
                        showError(title: "Save Failed", fallback: "Could not save to \(title).")
                    }
                }
                .buttonStyle(.bordered).controlSize(.small)
            }
            Button("Load") {
                if controller.loadSlot(slot) {
                    dismiss()
                } else {
                    showError(title: "Load Failed", fallback: "Could not load \(title).")
                }
            }
            .buttonStyle(.bordered).controlSize(.small).disabled(!meta.exists)

            Button(role: .destructive) {
                controller.deleteSlot(slot)
                refreshTick &+= 1
            } label: { Image(systemName: "trash") }
            .buttonStyle(.bordered).controlSize(.small).disabled(!meta.exists)
            .accessibilityLabel("Delete \(title)")
        }
    }

    private func showError(title: String, fallback: String) {
        statusTitle = title
        statusMessage = controller.lastError ?? fallback
        controller.lastError = nil
    }

    private func metadataSummary(_ meta: (exists: Bool, modifiedAt: Date?, byteCount: Int)) -> String {
        guard meta.exists else { return "Empty" }
        let sizeText = ByteCountFormatter.string(fromByteCount: Int64(meta.byteCount), countStyle: .file)
        if let modifiedAt = meta.modifiedAt {
            return "\(modifiedAt.formatted(date: .abbreviated, time: .shortened)) · \(sizeText)"
        }
        return sizeText
    }
}
