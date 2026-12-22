import SwiftUI

struct PortraitFaceplateView: View {
    @EnvironmentObject var controller: EmulatorController
    @Binding var showRomManager: Bool
    @Binding var showSaveStates: Bool
    @State private var showOptions = false
    @State private var showResetConfirm = false

    private let keypad = KeypadSpec.shared

    var body: some View {
        ZStack {
            Color(red: 0.05, green: 0.055, blue: 0.07).ignoresSafeArea()
            GeometryReader { geo in
                if let keypad {
                    faceplateBody(keypad: keypad, size: geo.size)
                        .frame(width: geo.size.width, height: geo.size.height, alignment: .center)
                } else {
                    Text("Missing keypad-layout.json resource")
                        .font(.footnote)
                        .foregroundColor(.secondary)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
        }
        .confirmationDialog("fx-CG50 Options", isPresented: $showOptions, titleVisibility: .visible) {
            Button("ROM Manager (\(controller.activeRomDisplayName))") { showRomManager = true }
            Button("Save States") { showSaveStates = true }
            Button("Reset Calculator", role: .destructive) { showResetConfirm = true }
            Button("Cancel", role: .cancel) {}
        }
        .confirmationDialog("Reset Calculator?", isPresented: $showResetConfirm, titleVisibility: .visible) {
            Button("Reset", role: .destructive) { _ = controller.resetMachine() }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("Clears current RAM state. Saved slots and flash storage are preserved.")
        }
    }
}

private extension PortraitFaceplateView {
    func faceplateBody(keypad: KeypadSpec, size: CGSize) -> some View {
        let aspect: CGFloat = 384.0 / 216.0
        let calcAspect: CGFloat = 89.0 / 188.5
        let isPhoneSize = size.width <= 520
        let bodyW = isPhoneSize ? size.width : min(size.width, size.height * calcAspect)
        let bodyH = isPhoneSize ? size.height : min(size.height, bodyW / calcAspect)
        let outerPadX: CGFloat = 10
        let outerPadY: CGFloat = 8
        let innerW = max(240, bodyW - outerPadX * 2)
        let bezelPadX: CGFloat = 8
        let bezelPadY: CGFloat = 6
        let brandH: CGFloat = 15
        let fnGap: CGFloat = 6
        let fnH = min(34, max(24, bodyH * 0.040))

        let lcdW = max(180, innerW - bezelPadX * 2)
        let lcdH = lcdW / aspect
        let bezelTotalH = bezelPadY * 2 + brandH + lcdH + fnH + fnGap * 2

        let sectionGap = max(5, min(10, bodyH * 0.012))
        let keyGap = max(4, min(6, bodyH * 0.007))
        let availKeypadH = max(220, bodyH - outerPadY * 2 - bezelTotalH - sectionGap * 3)
        let unit = max(28, (availKeypadH - keyGap * 6) / 8.5)
        let ctrlRowH = unit
        let sciRowH = unit
        let numRowH = unit * 1.125
        let col6W = (innerW - keyGap * 5) / 6.0
        let dpadWidth = col6W * 2.0 + keyGap
        let dpadSize = min(dpadWidth, ctrlRowH * 2.0 + keyGap)

        return VStack(spacing: sectionGap) {
            lcdBezelSection(
                keypad: keypad, lcdW: lcdW, lcdH: lcdH, fnH: fnH,
                brandH: brandH, fnGap: fnGap, bezelPadX: bezelPadX, bezelPadY: bezelPadY
            )
            controlAndDpadSection(keypad: keypad, ctrlRowH: ctrlRowH, keyGap: keyGap, dpadWidth: dpadWidth, dpadSize: dpadSize)
            keyGridSection(rows: keypad.rows(in: "sci"), rowHeight: sciRowH, keyGap: keyGap)
            keyGridSection(rows: keypad.rows(in: "num"), rowHeight: numRowH, keyGap: keyGap)
        }
        .frame(width: innerW, height: bodyH - outerPadY * 2)
        .padding(.horizontal, outerPadX)
        .padding(.vertical, outerPadY)
        .background(
            RoundedRectangle(cornerRadius: isPhoneSize ? 0 : 20, style: .continuous)
                .fill(CasioFaceplateTheme.chassis)
        )
    }

    func lcdBezelSection(
        keypad: KeypadSpec,
        lcdW: CGFloat,
        lcdH: CGFloat,
        fnH: CGFloat,
        brandH: CGFloat,
        fnGap: CGFloat,
        bezelPadX: CGFloat,
        bezelPadY: CGFloat
    ) -> some View {
        VStack(spacing: fnGap) {
            HStack(spacing: 6) {
                Button { showOptions = true } label: {
                    HStack(spacing: 6) {
                        Text("CASIO").font(.system(size: 11.5, weight: .heavy, design: .default)).tracking(1.6)
                        Text("fx-CG50").font(.system(size: 10, weight: .bold, design: .rounded)).italic().foregroundColor(Color(red: 0.62, green: 0.78, blue: 1.0))
                    }
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Calculator Options")
                Spacer()
                LinearGradient(
                    colors: [Color(red: 0.90, green: 0.22, blue: 0.21), Color(red: 0.99, green: 0.85, blue: 0.21), Color(red: 0.26, green: 0.63, blue: 0.28), Color(red: 0.12, green: 0.53, blue: 0.90)],
                    startPoint: .leading,
                    endPoint: .trailing
                )
                .frame(width: 22, height: 3.5)
                .clipShape(Capsule())
                Text("COLOUR").font(.system(size: 8.5, weight: .bold, design: .rounded)).tracking(0.8).foregroundColor(Color(white: 0.76))
            }
            .foregroundColor(CasioFaceplateTheme.brandInk)
            .frame(width: lcdW, height: brandH)

            LcdLayerView(image: $controller.lcdImage) { x, y in
                controller.touchScreen(x: x, y: y)
            }
                .aspectRatio(384.0 / 216.0, contentMode: .fit)
                .frame(width: lcdW, height: lcdH)
                .background(Color.black)
                .clipShape(RoundedRectangle(cornerRadius: 4, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 4, style: .continuous)
                        .strokeBorder(
                            LinearGradient(
                                colors: [Color(white: 0.72), Color(white: 0.30), Color(white: 0.58)],
                                startPoint: .topLeading, endPoint: .bottomTrailing
                            ),
                            lineWidth: 1.5
                        )
                )

            HStack(spacing: 4) {
                ForEach(keypad.sortedKeys(in: "fn")) { key in
                    MultiTouchKeyPad(key: key) { id, pressed in
                        controller.setKey(id: id, pressed: pressed)
                    }
                    .frame(height: fnH)
                }
            }
            .frame(width: lcdW)
        }
        .padding(.horizontal, bezelPadX)
        .padding(.vertical, bezelPadY)
        .background(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .fill(CasioFaceplateTheme.bezel)
                .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(CasioFaceplateTheme.bezelStroke, lineWidth: 1))
        )
    }

    func controlAndDpadSection(
        keypad: KeypadSpec,
        ctrlRowH: CGFloat,
        keyGap: CGFloat,
        dpadWidth: CGFloat,
        dpadSize: CGFloat
    ) -> some View {
        HStack(alignment: .center, spacing: keyGap) {
            keyGridSection(rows: keypad.rows(in: "control"), rowHeight: ctrlRowH, keyGap: keyGap)
            ReplayDPadView(keypad: keypad, diameter: dpadSize) { id, pressed in
                controller.setKey(id: id, pressed: pressed)
            }
            .frame(width: dpadWidth)
        }
    }

    func keyGridSection(rows: [[KeyDefinition]], rowHeight: CGFloat, keyGap: CGFloat) -> some View {
        VStack(spacing: keyGap) {
            ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                HStack(spacing: keyGap) {
                    ForEach(row) { key in
                        MultiTouchKeyPad(key: key) { id, pressed in
                            controller.setKey(id: id, pressed: pressed)
                        }
                        .frame(height: rowHeight)
                    }
                }
            }
        }
    }
}
