import SwiftUI
import UniformTypeIdentifiers

struct RomManagerSheet: View {
    @EnvironmentObject var controller: EmulatorController
    @Environment(\.dismiss) private var dismiss
    @State private var showFileImporter = false
    @State private var roms: [String] = []
    @State private var errorMessage: String?

    private var alertPresented: Binding<Bool> {
        Binding(get: { errorMessage != nil }, set: { if !$0 { errorMessage = nil } })
    }

    var body: some View {
        NavigationStack {
            List {
                Section("Built-in") {
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Built-in fx-CG50 OS").font(.body.weight(.medium))
                            Text("Full open-source Casio-compatible graphing OS")
                                .font(.caption).foregroundColor(.secondary)
                        }
                        Spacer()
                        if controller.activeRomSha256 == nil && controller.activeBuiltinMode == LocalStorage.builtinOsNamespace {
                            Label("Active", systemImage: "checkmark.circle.fill")
                                .font(.caption.weight(.semibold)).foregroundColor(.accentColor)
                        } else {
                            Button("Load") { controller.selectBuiltinOs(); dismiss() }
                                .buttonStyle(.bordered).controlSize(.small)
                        }
                    }
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("SH7305 Self-Test ROM").font(.body.weight(.medium))
                            Text("Hardware CPU/MMU/LCD diagnostic firmware")
                                .font(.caption).foregroundColor(.secondary)
                        }
                        Spacer()
                        if controller.activeRomSha256 == nil && controller.activeBuiltinMode == LocalStorage.selfTestNamespace {
                            Label("Active", systemImage: "checkmark.circle.fill")
                                .font(.caption.weight(.semibold)).foregroundColor(.accentColor)
                        } else {
                            Button("Load") { controller.selectSelfTest(); dismiss() }
                                .buttonStyle(.bordered).controlSize(.small)
                        }
                    }
                }
                Section {
                    if roms.isEmpty {
                        Text("Import a 16 MiB or 32 MiB Casio fx-CG50 ROM image from Files to run Casio OS offline.")
                            .font(.subheadline).foregroundColor(.secondary)
                    } else {
                        ForEach(roms, id: \.self) { sha in romRow(sha: sha) }
                            .onDelete(perform: deleteRoms)
                    }
                } header: { Text("Imported ROMs") } footer: {
                    Text("ROMs, flash overlays, and save states are stored locally on this device.")
                }
            }
            .navigationTitle("ROM Manager")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Done") { dismiss() } }
                ToolbarItem(placement: .primaryAction) {
                    Button { showFileImporter = true } label: { Label("Import", systemImage: "plus") }
                }
            }
        }
        .fileImporter(isPresented: $showFileImporter, allowedContentTypes: [.data]) { handleImport($0) }
        .alert("ROM Import Failed", isPresented: alertPresented) {
            Button("OK", role: .cancel) { errorMessage = nil }
        } message: { Text(errorMessage ?? "") }
        .onAppear { roms = LocalStorage.shared.listRoms() }
    }

    private func handleImport(_ result: Result<URL, Error>) {
        switch result {
        case .success(let url):
            if controller.importRom(from: url) {
                roms = LocalStorage.shared.listRoms()
                dismiss()
            } else {
                errorMessage = controller.lastError ?? "Failed to import ROM image."
                controller.lastError = nil
            }
        case .failure(let error):
            errorMessage = error.localizedDescription
        }
    }

    @ViewBuilder
    private func romRow(sha: String) -> some View {
        let storage = LocalStorage.shared
        let title = storage.romDisplayName(sha256: sha) ?? "Casio fx-CG50 ROM"
        let sizeText = storage.romFileSize(sha256: sha).map {
            ByteCountFormatter.string(fromByteCount: Int64($0), countStyle: .binary)
        }
        let isActive = controller.activeRomSha256 == sha

        HStack(spacing: 8) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(.body.weight(.medium)).lineLimit(1)
                Text(sizeText.map { "\(sha.prefix(12)) · \($0)" } ?? String(sha.prefix(16)))
                    .font(.caption.monospaced())
                    .foregroundColor(.secondary)
            }
            Spacer(minLength: 4)
            if isActive {
                Image(systemName: "checkmark.circle.fill")
                    .foregroundColor(.accentColor)
                    .accessibilityLabel("Active ROM")
            } else {
                Button("Load") {
                    controller.selectRom(sha256: sha)
                    dismiss()
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
            }
            Button(role: .destructive) {
                controller.deleteRom(sha256: sha)
                roms = LocalStorage.shared.listRoms()
            } label: {
                Image(systemName: "trash")
            }
            .buttonStyle(.bordered)
            .controlSize(.small)
            .accessibilityLabel("Delete \(title)")
        }
    }

    private func deleteRoms(at offsets: IndexSet) {
        for index in offsets {
            controller.deleteRom(sha256: roms[index])
        }
        roms = LocalStorage.shared.listRoms()
    }
}
