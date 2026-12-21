import SwiftUI
import Cg50Core
import QuartzCore

@MainActor
final class EmulatorController: ObservableObject {
    @Published var lcdImage: CGImage?
    @Published var isRunning = false
    @Published var activeRomSha256: String?
    @Published var activeBuiltinMode: String = LocalStorage.builtinOsNamespace
    @Published var lastError: String?
    @Published var stateRevision: Int = 0

    var storageNamespace: String {
        activeRomSha256 ?? activeBuiltinMode
    }

    var activeRomDisplayName: String {
        if let sha = activeRomSha256 {
            if let name = storage.romDisplayName(sha256: sha), !name.isEmpty { return name }
            return "ROM \(sha.prefix(8))"
        }
        return activeBuiltinMode == LocalStorage.selfTestNamespace ? "Self-Test" : "fx-CG50 OS"
    }

    private var machine: OpaquePointer?
    private var displayLink: CADisplayLink?
    private var framebuffer = [UInt8](repeating: 0, count: Int(CG50_RGBA_BYTES))
    private let colorSpace = CGColorSpaceCreateDeviceRGB()
    private let haptics = HapticsManager()
    private let storage = LocalStorage.shared
    private var lastOverlayRevision: UInt32 = 0
    private var overlayFlushTask: Task<Void, Never>?
    private var needsPauseSave = false

    private struct RtcWallClock {
        let year: UInt16
        let month: UInt8
        let day: UInt8
        let weekday: UInt8
        let hour: UInt8
        let minute: UInt8
        let second: UInt8
    }

    init() {
        resumeOrBoot()
    }

    deinit {
        overlayFlushTask?.cancel()
        displayLink?.invalidate()
        if let current = machine {
            cg50_destroy(current)
        }
    }

    func resumeOrBoot() {
        if machine != nil {
            resumeFromBackground()
            return
        }

        if let persistedSha = storage.lastActiveRomSha256 {
            if persistedSha == LocalStorage.selfTestNamespace {
                bootSelfTest(restoreAutoResume: true, clearError: true)
                return
            }
            if persistedSha != LocalStorage.builtinOsNamespace {
                if storage.romExists(sha256: persistedSha) {
                    if !bootRom(sha256: persistedSha, restoreAutoResume: true) {
                        bootBuiltinOs(restoreAutoResume: true, clearError: false)
                    }
                    return
                } else {
                    storage.lastActiveRomSha256 = nil
                    activeRomSha256 = nil
                }
            }
        }
        bootBuiltinOs(restoreAutoResume: true, clearError: true)
    }

    func resumeFromBackground() {
        guard let machine else { resumeOrBoot(); return }
        syncRtc(on: machine)
        refreshFramebuffer()
        startLoop()
    }

    func selectBuiltinOs() {
        if activeRomSha256 == nil, activeBuiltinMode == LocalStorage.builtinOsNamespace, machine != nil {
            if !isRunning { resumeFromBackground() }
            return
        }
        flushActiveSession()
        bootBuiltinOs(restoreAutoResume: true, clearError: true)
    }

    func selectSelfTest() {
        if activeRomSha256 == nil, activeBuiltinMode == LocalStorage.selfTestNamespace, machine != nil {
            if !isRunning { resumeFromBackground() }
            return
        }
        flushActiveSession()
        bootSelfTest(restoreAutoResume: true, clearError: true)
    }

    @discardableResult
    func importRom(from url: URL) -> Bool {
        do {
            let sha = try storage.importRom(from: url)
            selectRom(sha256: sha)
            return activeRomSha256 == sha && machine != nil
        } catch {
            lastError = error.localizedDescription
            return false
        }
    }

    func selectRom(sha256: String) {
        if activeRomSha256 == sha256, machine != nil {
            if !isRunning {
                resumeFromBackground()
            }
            return
        }
        flushActiveSession()
        let booted = bootRom(sha256: sha256, restoreAutoResume: true)
        if !booted && machine == nil {
            bootBuiltinOs(restoreAutoResume: true, clearError: false)
        }
    }

    func deleteRom(sha256: String) {
        let wasActive = (activeRomSha256 == sha256)
        if wasActive {
            destroyMachine()
            activeRomSha256 = nil
            storage.lastActiveRomSha256 = nil
        }
        storage.deleteRom(sha256: sha256)
        if wasActive {
            bootBuiltinOs(restoreAutoResume: true, clearError: true)
        } else {
            stateRevision &+= 1
        }
    }

    func setKey(id: Int, pressed: Bool) {
        guard id >= 0, id <= Int(UInt8.max) else { return }
        if pressed {
            haptics.trigger(for: id)
        }
        guard let machine else { return }
        let status = cg50_set_key(machine, UInt8(id), pressed ? 1 : 0)
        if status != CG50_OK {
            reportFfiError("Key input failed", status: status)
        }
    }

    func touchScreen(x: UInt16, y: UInt16) {
        guard let machine else { return }
        var handled: UInt8 = 0
        let status = cg50_touch_screen(machine, x, y, &handled)
        if status == CG50_OK, handled == 1 {
            haptics.trigger(for: 49)
            refreshFramebuffer()
        }
    }

    @discardableResult
    func saveSlot(_ slot: Int) -> Bool {
        guard let machine else {
            lastError = "No active calculator session to save."
            return false
        }
        var buf = Cg50OwnedBuffer(ptr: nil, len: 0)
        let status = cg50_save_state(machine, &buf)
        guard status == CG50_OK else {
            reportFfiError("Failed to save state", status: status)
            return false
        }
        defer { cg50_buffer_free(buf) }

        let data: Data
        if let ptr = buf.ptr, buf.len > 0 {
            data = Data(bytes: ptr, count: buf.len)
        } else {
            data = Data()
        }

        do {
            try storage.saveData(data, to: storage.stateURL(namespace: storageNamespace, slot: slot))
            stateRevision &+= 1
            return true
        } catch {
            lastError = "Failed to write save state: \(error.localizedDescription)"
            return false
        }
    }

    @discardableResult
    func loadSlot(_ slot: Int) -> Bool {
        guard let machine else {
            lastError = "No active calculator session to load into."
            return false
        }
        let url = storage.stateURL(namespace: storageNamespace, slot: slot)
        guard let data = storage.loadData(from: url), !data.isEmpty else {
            lastError = slot == 0 ? "No Auto-Resume state is available." : "Slot \(slot) is empty."
            return false
        }

        let status: Cg50Status = data.withUnsafeBytes { rawBuffer in
            guard let baseAddress = rawBuffer.bindMemory(to: UInt8.self).baseAddress else {
                return CG50_ERR_NULL_PTR
            }
            return cg50_load_state(machine, baseAddress, data.count)
        }

        guard status == CG50_OK else {
            reportFfiError("Failed to load save state", status: status)
            return false
        }

        lastOverlayRevision = cg50_overlay_revision(machine)
        refreshFramebuffer()
        return true
    }

    func deleteSlot(_ slot: Int) {
        storage.deleteState(namespace: storageNamespace, slot: slot)
        stateRevision &+= 1
    }

    @discardableResult
    func resetMachine() -> Bool {
        guard let machine else {
            lastError = "No active calculator session to reset."
            return false
        }
        let status = cg50_reset(machine)
        guard status == CG50_OK else {
            reportFfiError("Failed to reset calculator", status: status)
            return false
        }
        syncRtc(on: machine)
        refreshFramebuffer()
        return true
    }

    func autoSaveAndPause() {
        overlayFlushTask?.cancel()
        overlayFlushTask = nil
        if machine != nil && needsPauseSave {
            _ = saveSlot(0)
            exportAndPersistOverlay(namespace: storageNamespace)
            needsPauseSave = false
        }
        stopLoop()
    }

    func refreshFramebuffer() {
        guard let machine else { return }
        let status: Cg50Status = framebuffer.withUnsafeMutableBufferPointer { buffer in
            guard let baseAddress = buffer.baseAddress else {
                return CG50_ERR_NULL_PTR
            }
            return cg50_copy_rgba8888(machine, baseAddress, buffer.count)
        }
        guard status == CG50_OK else {
            reportFfiError("Failed to read LCD framebuffer", status: status)
            return
        }
        updateLCDImage()
    }

    // MARK: - Boot & Lifecycle Helpers

    @discardableResult
    private func bootRom(sha256: String, restoreAutoResume: Bool) -> Bool {
        guard let romData = storage.loadData(from: storage.romURL(sha256: sha256)), !romData.isEmpty else {
            lastError = "ROM image could not be read from local storage."
            return false
        }

        destroyMachine()
        lastError = nil

        let rtc = currentWallClock()
        var newMachine: OpaquePointer?
        let status: Cg50Status = romData.withUnsafeBytes { rawBuffer in
            guard let baseAddress = rawBuffer.bindMemory(to: UInt8.self).baseAddress else {
                return CG50_ERR_NULL_PTR
            }
            return cg50_create_with_rom(
                baseAddress,
                romData.count,
                rtc.year,
                rtc.month,
                rtc.day,
                rtc.weekday,
                rtc.hour,
                rtc.minute,
                rtc.second,
                &newMachine
            )
        }

        guard status == CG50_OK, let created = newMachine else {
            reportFfiError("Failed to boot ROM image", status: status)
            return false
        }

        machine = created
        activeRomSha256 = sha256
        storage.lastActiveRomSha256 = sha256

        importPersistedOverlay(on: created, namespace: sha256)
        if restoreAutoResume {
            importAutoResumeState(on: created, namespace: sha256)
        }
        lastOverlayRevision = cg50_overlay_revision(created)
        refreshFramebuffer()
        startLoop()
        stateRevision &+= 1
        return true
    }

    private func bootBuiltinOs(restoreAutoResume: Bool, clearError: Bool) {
        destroyMachine()
        if clearError { lastError = nil }

        let rtc = currentWallClock()
        var newMachine: OpaquePointer?
        let status = cg50_create_builtin_os(
            rtc.year, rtc.month, rtc.day, rtc.weekday, rtc.hour, rtc.minute, rtc.second, &newMachine
        )
        guard status == CG50_OK, let created = newMachine else {
            reportFfiError("Failed to boot Built-in fx-CG50 OS", status: status)
            return
        }

        machine = created
        activeRomSha256 = nil
        activeBuiltinMode = LocalStorage.builtinOsNamespace
        storage.lastActiveRomSha256 = LocalStorage.builtinOsNamespace
        if restoreAutoResume {
            importAutoResumeState(on: created, namespace: LocalStorage.builtinOsNamespace)
        }
        lastOverlayRevision = 0
        refreshFramebuffer()
        startLoop()
        stateRevision &+= 1
    }

    private func bootSelfTest(restoreAutoResume: Bool, clearError: Bool) {
        destroyMachine()
        if clearError { lastError = nil }

        let rtc = currentWallClock()
        var newMachine: OpaquePointer?
        let status = cg50_create_selftest(
            rtc.year, rtc.month, rtc.day, rtc.weekday, rtc.hour, rtc.minute, rtc.second, &newMachine
        )
        guard status == CG50_OK, let created = newMachine else {
            reportFfiError("Failed to boot Self-Test ROM", status: status)
            return
        }

        machine = created
        activeRomSha256 = nil
        activeBuiltinMode = LocalStorage.selfTestNamespace
        storage.lastActiveRomSha256 = LocalStorage.selfTestNamespace

        let namespace = LocalStorage.selfTestNamespace
        importPersistedOverlay(on: created, namespace: namespace)
        if restoreAutoResume {
            importAutoResumeState(on: created, namespace: namespace)
        }
        lastOverlayRevision = cg50_overlay_revision(created)
        refreshFramebuffer()
        startLoop()
        stateRevision &+= 1
    }

    private func flushActiveSession() {
        overlayFlushTask?.cancel()
        overlayFlushTask = nil
        guard machine != nil else { return }
        _ = saveSlot(0)
        exportAndPersistOverlay(namespace: storageNamespace)
        needsPauseSave = false
    }

    private func destroyMachine() {
        overlayFlushTask?.cancel()
        overlayFlushTask = nil
        stopLoop()
        if let current = machine {
            cg50_destroy(current)
            machine = nil
        }
        lastOverlayRevision = 0
        needsPauseSave = false
    }

    private func importPersistedOverlay(on machine: OpaquePointer, namespace: String) {
        let url = storage.overlayURL(namespace: namespace)
        guard let overlayData = storage.loadData(from: url), !overlayData.isEmpty else { return }
        let status: Cg50Status = overlayData.withUnsafeBytes { rawBuffer in
            guard let baseAddress = rawBuffer.bindMemory(to: UInt8.self).baseAddress else {
                return CG50_ERR_NULL_PTR
            }
            return cg50_import_overlay(machine, baseAddress, overlayData.count)
        }
        if status != CG50_OK {
            reportFfiError("Failed to restore flash overlay", status: status)
        }
    }

    private func importAutoResumeState(on machine: OpaquePointer, namespace: String) {
        let url = storage.stateURL(namespace: namespace, slot: 0)
        guard let autoData = storage.loadData(from: url), !autoData.isEmpty else { return }
        let status: Cg50Status = autoData.withUnsafeBytes { rawBuffer in
            guard let baseAddress = rawBuffer.bindMemory(to: UInt8.self).baseAddress else {
                return CG50_ERR_NULL_PTR
            }
            return cg50_load_state(machine, baseAddress, autoData.count)
        }
        if status == CG50_OK {
            syncRtc(on: machine)
        } else {
            reportFfiError("Failed to restore Auto-Resume state", status: status)
        }
    }

    private func exportAndPersistOverlay(namespace: String) {
        guard let machine else { return }
        var buf = Cg50OwnedBuffer(ptr: nil, len: 0)
        let status = cg50_export_overlay(machine, &buf)
        guard status == CG50_OK else {
            reportFfiError("Failed to export flash overlay", status: status)
            return
        }
        defer { cg50_buffer_free(buf) }
        guard let ptr = buf.ptr, buf.len > 0 else { return }

        let data = Data(bytes: ptr, count: buf.len)
        do {
            try storage.saveData(data, to: storage.overlayURL(namespace: namespace))
        } catch {
            lastError = "Failed to persist flash overlay: \(error.localizedDescription)"
        }
    }

    private func syncRtc(on machine: OpaquePointer) {
        let rtc = currentWallClock()
        let status = cg50_sync_rtc(
            machine,
            rtc.year,
            rtc.month,
            rtc.day,
            rtc.weekday,
            rtc.hour,
            rtc.minute,
            rtc.second
        )
        if status != CG50_OK {
            reportFfiError("Failed to synchronize clock", status: status)
        }
    }

    private func currentWallClock() -> RtcWallClock {
        let now = Date()
        let components = Calendar.current.dateComponents(
            [.year, .month, .day, .weekday, .hour, .minute, .second],
            from: now
        )
        let calendarWeekday = components.weekday ?? 1
        let weekday0 = UInt8((calendarWeekday - 1 + 7) % 7)
        return RtcWallClock(
            year: UInt16(clamping: components.year ?? 2026),
            month: UInt8(clamping: components.month ?? 1),
            day: UInt8(clamping: components.day ?? 1),
            weekday: weekday0,
            hour: UInt8(clamping: components.hour ?? 0),
            minute: UInt8(clamping: components.minute ?? 0),
            second: UInt8(clamping: components.second ?? 0)
        )
    }

    // MARK: - Display Loop & Rendering

    private func startLoop() {
        stopLoop()
        guard machine != nil else { return }

        let proxy = DisplayLinkProxy { [weak self] in
            self?.step()
        }
        let link = CADisplayLink(target: proxy, selector: #selector(DisplayLinkProxy.tick))
        link.preferredFrameRateRange = CAFrameRateRange(minimum: 30, maximum: 60, preferred: 60)
        link.add(to: .main, forMode: .common)
        displayLink = link
        isRunning = true
        needsPauseSave = true
    }

    private func stopLoop() {
        displayLink?.invalidate()
        displayLink = nil
        isRunning = false
    }

    private func step() {
        guard let machine else {
            stopLoop()
            return
        }

        var dirty: UInt8 = 0
        let status = cg50_step_frame(machine, &dirty)
        guard status == CG50_OK else {
            reportFfiError("Emulation step failed", status: status)
            stopLoop()
            return
        }

        if dirty != 0 {
            refreshFramebuffer()
        }

        let rev = cg50_overlay_revision(machine)
        if rev != lastOverlayRevision {
            lastOverlayRevision = rev
            scheduleOverlayFlush()
        }
    }

    private func scheduleOverlayFlush() {
        overlayFlushTask?.cancel()
        let namespace = storageNamespace
        overlayFlushTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: 2_000_000_000)
            guard !Task.isCancelled, let self, self.storageNamespace == namespace else { return }
            self.exportAndPersistOverlay(namespace: namespace)
        }
    }

    private func updateLCDImage() {
        let width = Int(CG50_LCD_WIDTH)
        let height = Int(CG50_LCD_HEIGHT)
        let bytesPerRow = width * 4
        let data = Data(framebuffer)
        guard let provider = CGDataProvider(data: data as CFData) else { return }

        let bitmapInfo = CGBitmapInfo(
            rawValue: CGImageAlphaInfo.noneSkipLast.rawValue | CGBitmapInfo.byteOrder32Big.rawValue
        )
        lcdImage = CGImage(
            width: width,
            height: height,
            bitsPerComponent: 8,
            bitsPerPixel: 32,
            bytesPerRow: bytesPerRow,
            space: colorSpace,
            bitmapInfo: bitmapInfo,
            provider: provider,
            decode: nil,
            shouldInterpolate: false,
            intent: .defaultIntent
        )
    }

    private func reportFfiError(_ prefix: String, status: Cg50Status) {
        lastError = "\(prefix): \(describeStatus(status))."
    }

    private func describeStatus(_ status: Cg50Status) -> String {
        switch status {
        case CG50_OK:
            return "OK"
        case CG50_ERR_NULL_PTR:
            return "null pointer"
        case CG50_ERR_INVALID_ROM:
            return "invalid ROM image"
        case CG50_ERR_SAVESTATE_INVALID:
            return "invalid save state"
        case CG50_ERR_ROM_HASH_MISMATCH:
            return "ROM hash mismatch"
        case CG50_ERR_BUFFER_TOO_SMALL:
            return "framebuffer buffer too small"
        case CG50_ERR_INTERNAL_PANIC:
            return "internal core fault"
        default:
            return "error code \(status.rawValue)"
        }
    }
}

@MainActor
private final class DisplayLinkProxy: NSObject {
    private let handler: @MainActor () -> Void

    init(handler: @escaping @MainActor () -> Void) {
        self.handler = handler
    }

    @objc func tick() {
        handler()
    }
}
