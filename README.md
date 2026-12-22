# Casio fx-CG50 Hardware Emulator & Built-in OS for iOS

True hardware-level Renesas **SH7305 (SH4AL-DSP, big-endian, no hardware FPU)** emulator **plus a built-in open-source Casio fx-CG50-compatible graphing OS** (`cg50-os`), delivered as two **100% offline** iOS targets sharing one Rust engine:

- **Native SwiftUI iOS 16+ App** (`ios/`) linked against static `Cg50Core.xcframework`
- **Offline-First iOS Safari PWA** (`web/`) running raw WebAssembly (`cg50_wasm.wasm`) with same-origin Service Worker caching and `IndexedDB` storage

Works immediately out of the box with the built-in Casio fx-CG50 OS (12-app Main Menu, Run-Matrix with exact fractions and `S↔D`, Graph with `TRACE`/`ZOOM`/`V-WIN`/`SKETCH`/`G-SLV`/`∫dx`, Table, Equation `SIML`/`POLY`/`SOLV`, Statistics, Conics, Spreadsheet, Dyna Graph, Recursion, eActivity, Program, System, and `SHIFT+MENU` Set Up). You can also import your own legally dumped 16 MiB (`fx-CG20`) or 32 MiB (`fx-CG50`) raw NOR flash image (`.bin`/`.rom`) inside **ROM Manager** to run Casio's firmware directly on the SH7305 core.

## Architecture

| Component | Path | Role |
|---|---|---|
| Built-in fx-CG50 OS | `crates/cg50-os` | `#![forbid(unsafe_code)]` open-source Casio fx-CG50-compatible OS with pixel-exact 384x216 display, 12 Main Menu apps, exact Casio `F1-F6`/`SHIFT`/`ALPHA`/`OPTN`/`VARS`/`SET UP` controls, rational/complex/matrix/solver/stats math engine, and unified `Cg50Engine` |
| Core emulator | `crates/sh7305-core` | `#![forbid(unsafe_code)]` SH7305 CPU + DSP, 64-entry MMU/UTLB + Store Queues, S29GL128P/256P CoW NOR Flash, R61524 384x216 LCD, KEYSC, DMAC, INTC, TMU/ETMU, RTC, CPG, ADC, versioned save states |
| Self-test ROM | `crates/sh7305-selftest-rom` | Open-source big-endian SH7305 ROM exercising ALU, SH4AL-DSP, ADC, CFI/CoW Flash, MMU TLB, TMU0 60 Hz IRQs, KEYSC matrix, DMAC -> R61524 rendering, and `SLEEP` |
| C99 iOS FFI | `crates/cg50-ffi` | Static library + `cg50_ffi.h` + `module.modulemap` for `Cg50Core.xcframework` |
| Raw WASM target | `crates/cg50-wasm` | Zero-`wasm-bindgen` `wasm32-unknown-unknown` binary (~335 KiB release) |
| Headless CLI | `crates/cg50-cli` | Boot diagnostics, scripted key input, RGBA PNG dump, save-state determinism checks |
| Offline PWA | `web/` | Zero-npm static iOS PWA with authentic portrait faceplate and landscape zoomed-LCD focus view |
| Native iOS app | `ios/` | SwiftUI iOS 16+ app (`XcodeGen` `ios/project.yml`) + GitHub Actions macOS `.ipa` workflow |
| Built-in iOS USB Installer | `crates/cg50-ios-installer` | Standalone Rust Windows/macOS/Linux USB installer (`usbmuxd` + multi-server Anisette v3 fallback + local web UI) to sign and install `FxCG50-unsigned.ipa` directly to iPhone |

## 1. Test Your Real Casio fx-CG50 Flash Dump Locally

Verify your workspace tests first:

```powershell
cargo test --workspace
```

Run the open-source SH7305 self-test ROM with save-state and overlay verification:

```powershell
cargo run --release -p cg50-cli -- --self-test --frames 120 --keys "20:F1:10,50:SHIFT+MENU:10,80:EXE:10" --dump-lcd selftest.png --verify-savestate --boot-report
```

Boot your own 32 MiB fx-CG50 (or 16 MiB fx-CG20) NOR flash dump and capture a 384x216 LCD screenshot plus MMIO diagnostic report:

```powershell
cargo run --release -p cg50-cli -- --rom "C:\path\to\fx-cg50.bin" --frames 300 --dump-lcd boot.png --boot-report
```

## 2. Build and Install the 100% Offline iOS PWA

Install the WASM target once (if not installed) and build `web/dist/`:

```powershell
rustup target add wasm32-unknown-unknown
powershell -ExecutionPolicy Bypass -File scripts/build-pwa.ps1
```

Preview locally (or host `web/dist/` over HTTPS or local LAN for initial install):

```powershell
node web/scripts/build.mjs --serve 4173
```

Install on iPhone for full offline Airplane Mode use:
1. Open the hosted URL in iOS Safari.
2. Tap **Share** then **Add to Home Screen**.
3. Launch the installed app once so the Service Worker precaches all 14 local assets (`sw.js`).
4. Open **Self-Test ROM** in the top bar to import your `.bin`/`.rom` flash dump locally into `IndexedDB`.
5. After installation and ROM import, the app runs 100% offline with zero network access.

## 3. Build and Sideload the Native SwiftUI iOS `.ipa`

### Option A: GitHub Actions macOS Runner (No Local Mac Needed)

Push this repository to GitHub and trigger `.github/workflows/ios-ipa.yml` (manual `workflow_dispatch` or push to `main`). The workflow:
1. Compiles `cg50-ffi` for `aarch64-apple-ios` and `aarch64-apple-ios-sim`.
2. Packages `ios/Frameworks/Cg50Core.xcframework`.
3. Generates the Xcode project via `xcodegen generate --spec ios/project.yml`.
4. Archives an unsigned `FxCG50-unsigned.ipa` artifact ready for AltStore, SideStore, TrollStore, or Xcode signing.

### Built-In USB Installer (Windows / macOS / Linux, No Third-Party Sideloader Needed)

Plug your iPhone in via USB (with Apple Mobile Device Service / `usbmuxd` running) and launch the built-in installer:

```powershell
cargo run --release -p cg50-ios-installer
```

It opens `http://127.0.0.1:4175/` with `dist-ios/FxCG50-unsigned.ipa` pre-selected, live USB iPhone detection, automatic 4-server Anisette v3 fallback, and interactive Apple 2FA verification.

### Option B: Local macOS + Xcode 15+

```bash
bash scripts/build-xcframework.sh
cd ios
xcodegen generate
open FxCG50.xcodeproj
```

Select your Apple Developer team in Signing & Capabilities and deploy directly to your iPhone.

## License

This project is open source under the [MIT License](LICENSE).
