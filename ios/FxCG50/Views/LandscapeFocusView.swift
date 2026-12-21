import SwiftUI

struct LandscapeFocusView: View {
    @EnvironmentObject var controller: EmulatorController
    @Binding var showRomManager: Bool
    @Binding var showSaveStates: Bool

    private let keypad = KeypadSpec.shared

    var body: some View {
        ZStack {
            CasioFaceplateTheme.chassis.ignoresSafeArea()

            GeometryReader { geo in
                if let keypad {
                    landscapeBody(keypad: keypad, size: geo.size)
                        .frame(width: geo.size.width, height: geo.size.height)
                } else {
                    Text("Missing keypad-layout.json resource")
                        .font(.footnote)
                        .foregroundColor(.secondary)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
        }
    }

    @ViewBuilder
    private func landscapeBody(keypad: KeypadSpec, size: CGSize) -> some View {
        let aspect: CGFloat = 384.0 / 216.0
        let outerPadX: CGFloat = 8
        let outerPadY: CGFloat = 6
        let colGap: CGFloat = 10
        let availW = max(320, size.width - outerPadX * 2)
        let availH = max(200, size.height - outerPadY * 2)

        let railW = min(144, max(106, availW * 0.185))
        let centerAvailW = max(180, availW - railW * 2 - colGap * 2)
        let bezelPadX: CGFloat = 8
        let bezelPadY: CGFloat = 6
        let fnH = min(36, max(26, availH * 0.105))
        let fnGap: CGFloat = 5
        let maxLcdH = max(100, availH - bezelPadY * 2 - fnH - fnGap - 4)
        let maxLcdW = max(160, centerAvailW - bezelPadX * 2)

        let lcdW = min(maxLcdW, maxLcdH * aspect)
        let lcdH = lcdW / aspect

        HStack(alignment: .center, spacing: colGap) {
            leftThumbRail(keypad: keypad, width: railW, height: availH)
            centerLcdColumn(keypad: keypad, lcdW: lcdW, lcdH: lcdH, fnH: fnH, bezelPadX: bezelPadX, bezelPadY: bezelPadY, fnGap: fnGap)
            rightThumbRail(keypad: keypad, width: railW, height: availH)
        }
        .padding(.horizontal, outerPadX)
        .padding(.vertical, outerPadY)
    }
}

private extension LandscapeFocusView {
    func leftThumbRail(keypad: KeypadSpec, width: CGFloat, height: CGFloat) -> some View {
        let dpadSize = min(width, max(88, height * 0.45))
        let btnH = min(44, max(32, (height - dpadSize - 24) * 0.44))

        return VStack(spacing: 8) {
            ReplayDPadView(keypad: keypad, diameter: dpadSize) { id, pressed in
                controller.setKey(id: id, pressed: pressed)
            }
            if let menu = keypad.key(named: "MENU") {
                MultiTouchKeyPad(key: menu) { id, pressed in
                    controller.setKey(id: id, pressed: pressed)
                }
                .frame(height: btnH)
            }
            if let exit = keypad.key(named: "EXIT") {
                MultiTouchKeyPad(key: exit) { id, pressed in
                    controller.setKey(id: id, pressed: pressed)
                }
                .frame(height: btnH)
            }
        }
        .frame(width: width)
    }

    func centerLcdColumn(
        keypad: KeypadSpec,
        lcdW: CGFloat,
        lcdH: CGFloat,
        fnH: CGFloat,
        bezelPadX: CGFloat,
        bezelPadY: CGFloat,
        fnGap: CGFloat
    ) -> some View {
        VStack(spacing: fnGap) {
            LcdLayerView(image: $controller.lcdImage) { x, y in
                controller.touchScreen(x: x, y: y)
            }
                .aspectRatio(384.0 / 216.0, contentMode: .fit)
                .frame(width: lcdW, height: lcdH)
                .background(Color.black)
                .clipShape(RoundedRectangle(cornerRadius: 4, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 4, style: .continuous)
                        .strokeBorder(Color.white.opacity(0.10), lineWidth: 1)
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
                .overlay(
                    RoundedRectangle(cornerRadius: 12, style: .continuous)
                        .strokeBorder(CasioFaceplateTheme.bezelStroke, lineWidth: 1)
                )
        )
    }

    func rightThumbRail(keypad: KeypadSpec, width: CGFloat, height: CGFloat) -> some View {
        let utilityH: CGFloat = 30
        let keyH = min(46, max(30, (height - utilityH - 36) / 4.2))
        let railKeyNames = ["SHIFT", "ALPHA", "AC_ON", "EXE"]

        return VStack(spacing: 6) {
            HStack(spacing: 6) {
                Button { showRomManager = true } label: {
                    Label("ROMs", systemImage: "cpu")
                        .labelStyle(.iconOnly)
                        .font(.subheadline.weight(.semibold))
                        .foregroundColor(.white)
                        .frame(maxWidth: .infinity, minHeight: utilityH)
                        .background(CasioFaceplateTheme.panel, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                        .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(CasioFaceplateTheme.bezelStroke, lineWidth: 1))
                }
                .buttonStyle(.plain)
                .accessibilityLabel("ROM Manager")

                Button { showSaveStates = true } label: {
                    Label("States", systemImage: "square.stack.3d.up")
                        .labelStyle(.iconOnly)
                        .font(.subheadline.weight(.semibold))
                        .foregroundColor(.white)
                        .frame(maxWidth: .infinity, minHeight: utilityH)
                        .background(CasioFaceplateTheme.panel, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                        .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(CasioFaceplateTheme.bezelStroke, lineWidth: 1))
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Save States")
            }

            ForEach(railKeyNames, id: \.self) { name in
                if let key = keypad.key(named: name) {
                    MultiTouchKeyPad(key: key) { id, pressed in
                        controller.setKey(id: id, pressed: pressed)
                    }
                    .frame(height: name == "EXE" ? min(52, keyH * 1.12) : keyH)
                }
            }
        }
        .frame(width: width)
    }
}
