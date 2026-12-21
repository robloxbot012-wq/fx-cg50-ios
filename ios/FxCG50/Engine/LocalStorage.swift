import Foundation
import CryptoKit

enum LocalStorageError: LocalizedError, Equatable {
    case invalidRomSize(actualBytes: Int)

    var errorDescription: String? {
        switch self {
        case .invalidRomSize(let actualBytes):
            let formatted = ByteCountFormatter.string(
                fromByteCount: Int64(actualBytes),
                countStyle: .binary
            )
            return "Invalid Casio fx-CG50 ROM size (\(formatted), \(actualBytes) bytes). Expected a 16 MiB (16,777,216 bytes) or 32 MiB (33,554,432 bytes) ROM image."
        }
    }
}

final class LocalStorage {
    static let shared = LocalStorage()
    static let builtinOsNamespace = "builtin-os"
    static let selfTestNamespace = "selftest"
    static let validRomSizes: Set<Int> = [16_777_216, 33_554_432]

    private static let lastActiveRomKey = "fx_cg50.last_active_rom_sha256"
    private static let romDisplayNamesKey = "fx_cg50.rom_display_names"

    private let fileManager = FileManager.default
    private let userDefaults = UserDefaults.standard
    private let baseURL: URL

    private init() {
        let paths = fileManager.urls(for: .applicationSupportDirectory, in: .userDomainMask)
        let appSupport = paths.first ?? fileManager.temporaryDirectory
        baseURL = appSupport.appendingPathComponent("FxCG50", isDirectory: true)
        try? fileManager.createDirectory(at: baseURL, withIntermediateDirectories: true)
        try? fileManager.createDirectory(at: baseURL.appendingPathComponent("roms", isDirectory: true), withIntermediateDirectories: true)
        try? fileManager.createDirectory(at: baseURL.appendingPathComponent("overlays", isDirectory: true), withIntermediateDirectories: true)
        try? fileManager.createDirectory(at: baseURL.appendingPathComponent("states", isDirectory: true), withIntermediateDirectories: true)
    }

    var lastActiveRomSha256: String? {
        get {
            userDefaults.string(forKey: Self.lastActiveRomKey)
        }
        set {
            if let newValue, !newValue.isEmpty {
                userDefaults.set(newValue, forKey: Self.lastActiveRomKey)
            } else {
                userDefaults.removeObject(forKey: Self.lastActiveRomKey)
            }
        }
    }

    func romURL(sha256: String) -> URL {
        baseURL
            .appendingPathComponent("roms", isDirectory: true)
            .appendingPathComponent("\(sha256).bin")
    }

    func overlayURL(namespace: String) -> URL {
        baseURL
            .appendingPathComponent("overlays", isDirectory: true)
            .appendingPathComponent("\(namespace).ovl")
    }

    func stateURL(namespace: String, slot: Int) -> URL {
        let dir = baseURL
            .appendingPathComponent("states", isDirectory: true)
            .appendingPathComponent(namespace, isDirectory: true)
        let filename = slot == 0 ? "auto.cg50s" : "slot\(slot).cg50s"
        return dir.appendingPathComponent(filename)
    }

    func saveData(_ data: Data, to url: URL) throws {
        let parentDir = url.deletingLastPathComponent()
        if !fileManager.fileExists(atPath: parentDir.path) {
            try fileManager.createDirectory(at: parentDir, withIntermediateDirectories: true)
        }
        try data.write(to: url, options: .atomic)
    }

    func loadData(from url: URL) -> Data? {
        try? Data(contentsOf: url)
    }

    func importRom(from sourceURL: URL) throws -> String {
        let granted = sourceURL.startAccessingSecurityScopedResource()
        defer {
            if granted {
                sourceURL.stopAccessingSecurityScopedResource()
            }
        }

        let data = try Data(contentsOf: sourceURL)
        guard Self.validRomSizes.contains(data.count) else {
            throw LocalStorageError.invalidRomSize(actualBytes: data.count)
        }

        let digest = SHA256.hash(data: data)
        let hashString = digest.map { String(format: "%02x", $0) }.joined()
        let destURL = romURL(sha256: hashString)
        try saveData(data, to: destURL)

        let filename = sourceURL.lastPathComponent
        if !filename.isEmpty {
            setRomDisplayName(filename, for: hashString)
        }

        return hashString
    }

    func listRoms() -> [String] {
        let romsDir = baseURL.appendingPathComponent("roms", isDirectory: true)
        guard let contents = try? fileManager.contentsOfDirectory(
            at: romsDir,
            includingPropertiesForKeys: nil,
            options: [.skipsHiddenFiles]
        ) else {
            return []
        }
        return contents
            .filter { $0.pathExtension.lowercased() == "bin" }
            .map { $0.deletingPathExtension().lastPathComponent }
            .sorted()
    }

    func romExists(sha256: String) -> Bool {
        fileManager.fileExists(atPath: romURL(sha256: sha256).path)
    }

    func romFileSize(sha256: String) -> Int? {
        guard let attrs = try? fileManager.attributesOfItem(atPath: romURL(sha256: sha256).path),
              let size = attrs[.size] as? NSNumber else {
            return nil
        }
        return size.intValue
    }

    func romDisplayName(sha256: String) -> String? {
        let map = userDefaults.dictionary(forKey: Self.romDisplayNamesKey) as? [String: String]
        return map?[sha256]
    }

    private func setRomDisplayName(_ name: String, for sha256: String) {
        var map = (userDefaults.dictionary(forKey: Self.romDisplayNamesKey) as? [String: String]) ?? [:]
        map[sha256] = name
        userDefaults.set(map, forKey: Self.romDisplayNamesKey)
    }

    private func removeRomDisplayName(for sha256: String) {
        var map = (userDefaults.dictionary(forKey: Self.romDisplayNamesKey) as? [String: String]) ?? [:]
        map.removeValue(forKey: sha256)
        userDefaults.set(map, forKey: Self.romDisplayNamesKey)
    }

    func deleteRom(sha256: String) {
        try? fileManager.removeItem(at: romURL(sha256: sha256))
        try? fileManager.removeItem(at: overlayURL(namespace: sha256))
        try? fileManager.removeItem(
            at: baseURL
                .appendingPathComponent("states", isDirectory: true)
                .appendingPathComponent(sha256, isDirectory: true)
        )
        removeRomDisplayName(for: sha256)
        if lastActiveRomSha256 == sha256 {
            lastActiveRomSha256 = nil
        }
    }

    func slotMetadata(namespace: String, slot: Int) -> (exists: Bool, modifiedAt: Date?, byteCount: Int) {
        let url = stateURL(namespace: namespace, slot: slot)
        guard fileManager.fileExists(atPath: url.path),
              let attrs = try? fileManager.attributesOfItem(atPath: url.path) else {
            return (exists: false, modifiedAt: nil, byteCount: 0)
        }
        let modifiedAt = attrs[.modificationDate] as? Date
        let byteCount = (attrs[.size] as? NSNumber)?.intValue ?? 0
        return (exists: true, modifiedAt: modifiedAt, byteCount: byteCount)
    }

    func deleteState(namespace: String, slot: Int) {
        let url = stateURL(namespace: namespace, slot: slot)
        guard fileManager.fileExists(atPath: url.path) else { return }
        try? fileManager.removeItem(at: url)
    }
}
