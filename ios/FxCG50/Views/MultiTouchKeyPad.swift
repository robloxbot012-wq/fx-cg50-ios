import SwiftUI
import UIKit

enum CasioFaceplateTheme {
    static let chassis = Color(red: 0x18 / 255.0, green: 0x1A / 255.0, blue: 0x1F / 255.0)
    static let panel = Color(red: 0x20 / 255.0, green: 0x23 / 255.0, blue: 0x2A / 255.0)
    static let bezel = Color(red: 0x0E / 255.0, green: 0x10 / 255.0, blue: 0x14 / 255.0)
    static let bezelStroke = Color(red: 0x2E / 255.0, green: 0x33 / 255.0, blue: 0x40 / 255.0)
    static let dpadDish = Color(red: 0x13 / 255.0, green: 0x15 / 255.0, blue: 0x1B / 255.0)
    static let dpadHub = Color(red: 0x1F / 255.0, green: 0x23 / 255.0, blue: 0x2C / 255.0)
    static let brandInk = Color(red: 0xA8 / 255.0, green: 0xB0 / 255.0, blue: 0xBF / 255.0)
}

extension KeypadSpec {
    static let shared: KeypadSpec? = {
        guard let url = Bundle.main.url(forResource: "keypad-layout", withExtension: "json"),
              let data = try? Data(contentsOf: url) else { return nil }
        return try? JSONDecoder().decode(KeypadSpec.self, from: data)
    }()

    func key(named name: String) -> KeyDefinition? {
        keys.first { $0.name == name }
    }

    func sortedKeys(in section: String) -> [KeyDefinition] {
        keys.filter { $0.section == section }.sorted {
            $0.gridRow != $1.gridRow ? $0.gridRow < $1.gridRow : $0.gridCol < $1.gridCol
        }
    }

    func rows(in section: String) -> [[KeyDefinition]] {
        let grouped = Dictionary(grouping: keys.filter { $0.section == section }, by: \.gridRow)
        return grouped.keys.sorted().map { row in
            (grouped[row] ?? []).sorted { $0.gridCol < $1.gridCol }
        }
    }
}

struct ReplayDPadView: View {
    let keypad: KeypadSpec
    let diameter: CGFloat
    let onKey: (Int, Bool) -> Void

    var body: some View {
        let btn = max(24, diameter * 0.345)
        let off = diameter * 0.295
        let hub = max(14, diameter * 0.20)
        ZStack {
            Circle()
                .fill(RadialGradient(
                    colors: [Color(red: 0x3A / 255.0, green: 0x3E / 255.0, blue: 0x48 / 255.0), CasioFaceplateTheme.dpadDish],
                    center: .center, startRadius: diameter * 0.08, endRadius: diameter * 0.50
                ))
                .overlay(Circle().strokeBorder(
                    LinearGradient(
                        colors: [Color(white: 0.78), Color(white: 0.36), Color(white: 0.65)],
                        startPoint: .topLeading, endPoint: .bottomTrailing
                    ),
                    lineWidth: 2.0
                ))
            Circle()
                .fill(CasioFaceplateTheme.dpadHub)
                .frame(width: hub, height: hub)
                .overlay(Circle().strokeBorder(CasioFaceplateTheme.bezelStroke.opacity(0.8), lineWidth: 1))
            if let k = keypad.key(named: "UP") {
                MultiTouchKeyPad(key: k, showLegends: false, onKey: onKey).frame(width: btn, height: btn).offset(y: -off)
            }
            if let k = keypad.key(named: "DOWN") {
                MultiTouchKeyPad(key: k, showLegends: false, onKey: onKey).frame(width: btn, height: btn).offset(y: off)
            }
            if let k = keypad.key(named: "LEFT") {
                MultiTouchKeyPad(key: k, showLegends: false, onKey: onKey).frame(width: btn, height: btn).offset(x: -off)
            }
            if let k = keypad.key(named: "RIGHT") {
                MultiTouchKeyPad(key: k, showLegends: false, onKey: onKey).frame(width: btn, height: btn).offset(x: off)
            }
        }
        .frame(width: diameter, height: diameter)
    }
}

struct MultiTouchKeyPad: UIViewRepresentable {
    let key: KeyDefinition
    var showLegends: Bool = true
    let onKey: (Int, Bool) -> Void

    func makeUIView(context: Context) -> TouchDownKeyView {
        TouchDownKeyView(key: key, showLegends: showLegends, onKey: onKey)
    }

    func updateUIView(_ uiView: TouchDownKeyView, context: Context) {
        uiView.configure(key: key, showLegends: showLegends, onKey: onKey)
    }
}

private struct KeycapPalette {
    let fill: UIColor
    let pressedFill: UIColor
    let border: UIColor
    let pressedBorder: UIColor
    let topSheen: UIColor
    let ink: UIColor

    static let shiftLegendInk = rgb(0xF2C94C)
    static let alphaLegendInk = rgb(0xF26D6D)

    private static func rgb(_ hex: UInt32) -> UIColor {
        UIColor(
            red: CGFloat((hex >> 16) & 0xFF) / 255.0,
            green: CGFloat((hex >> 8) & 0xFF) / 255.0,
            blue: CGFloat(hex & 0xFF) / 255.0,
            alpha: 1.0
        )
    }

    static func forStyle(_ style: String) -> KeycapPalette {
        switch style {
        case "shift":
            return KeycapPalette(fill: rgb(0xE5B400), pressedFill: rgb(0xC49900), border: rgb(0xA88200), pressedBorder: rgb(0xFADC64), topSheen: UIColor(white: 1, alpha: 0.28), ink: rgb(0x111318))
        case "alpha":
            return KeycapPalette(fill: rgb(0xC93838), pressedFill: rgb(0xA62A2A), border: rgb(0x8D2222), pressedBorder: rgb(0xEA6B6B), topSheen: UIColor(white: 1, alpha: 0.20), ink: rgb(0xF5F7FA))
        case "menu", "exe":
            return KeycapPalette(fill: rgb(0x1D5FCC), pressedFill: rgb(0x164AA3), border: rgb(0x134291), pressedBorder: rgb(0x5592F2), topSheen: UIColor(white: 1, alpha: 0.22), ink: rgb(0xF5F7FA))
        case "num":
            return KeycapPalette(fill: rgb(0xEAECEF), pressedFill: rgb(0xCBD0D8), border: rgb(0xB2B8C4), pressedBorder: .white, topSheen: UIColor(white: 1, alpha: 0.65), ink: rgb(0x111318))
        case "del", "ac":
            return KeycapPalette(fill: rgb(0x3D4556), pressedFill: rgb(0x4E586D), border: rgb(0x262C38), pressedBorder: rgb(0x76839C), topSheen: UIColor(white: 1, alpha: 0.16), ink: rgb(0xF5F7FA))
        case "fn":
            return KeycapPalette(fill: rgb(0x252A34), pressedFill: rgb(0x3A4150), border: rgb(0x14171E), pressedBorder: rgb(0x626D82), topSheen: UIColor(white: 1, alpha: 0.12), ink: rgb(0xF5F7FA))
        case "dpad":
            return KeycapPalette(fill: rgb(0x2D323E), pressedFill: rgb(0x444C5E), border: rgb(0x181B23), pressedBorder: rgb(0x707B92), topSheen: UIColor(white: 1, alpha: 0.15), ink: rgb(0xF5F7FA))
        case "op":
            return KeycapPalette(fill: rgb(0x303542), pressedFill: rgb(0x454D5E), border: rgb(0x1B1E27), pressedBorder: rgb(0x6B768C), topSheen: UIColor(white: 1, alpha: 0.14), ink: rgb(0xF5F7FA))
        default:
            return KeycapPalette(fill: rgb(0x2B303A), pressedFill: rgb(0x404756), border: rgb(0x181B22), pressedBorder: rgb(0x667186), topSheen: UIColor(white: 1, alpha: 0.13), ink: rgb(0xF5F7FA))
        }
    }
}

final class TouchDownKeyView: UIView {
    private var key: KeyDefinition
    private var showLegends: Bool
    private var onKey: (Int, Bool) -> Void
    private var activeTouches = Set<UITouch>()
    private var isKeyPressed = false

    private let shiftLabel = UILabel()
    private let alphaLabel = UILabel()
    private let keyShadowView = UIView()
    private let keycapView = UIView()
    private let topSheenView = UIView()
    private let mainLabel = UILabel()

    init(key: KeyDefinition, showLegends: Bool, onKey: @escaping (Int, Bool) -> Void) {
        self.key = key
        self.showLegends = showLegends
        self.onKey = onKey
        super.init(frame: .zero)
        setupView()
        applyKeyStyle()
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

    func configure(key: KeyDefinition, showLegends: Bool, onKey: @escaping (Int, Bool) -> Void) {
        let needsRefresh = self.key.id != key.id || self.key.style != key.style
            || self.key.label != key.label || self.key.shiftLegend != key.shiftLegend
            || self.key.alphaLegend != key.alphaLegend || self.showLegends != showLegends
        self.key = key
        self.showLegends = showLegends
        self.onKey = onKey
        if needsRefresh {
            applyKeyStyle()
            setNeedsLayout()
        }
    }

    private func setupView() {
        backgroundColor = .clear
        isUserInteractionEnabled = true
        isMultipleTouchEnabled = true
        isExclusiveTouch = false
        clipsToBounds = false
        isAccessibilityElement = true
        accessibilityTraits = .button

        for (label, color, align) in [
            (shiftLabel, KeycapPalette.shiftLegendInk, NSTextAlignment.left),
            (alphaLabel, KeycapPalette.alphaLegendInk, NSTextAlignment.right)
        ] {
            label.textColor = color
            label.textAlignment = align
            label.adjustsFontSizeToFitWidth = true
            label.minimumScaleFactor = 0.62
            label.lineBreakMode = .byClipping
            label.isUserInteractionEnabled = false
            addSubview(label)
        }

        keyShadowView.backgroundColor = UIColor(red: 9 / 255.0, green: 11 / 255.0, blue: 15 / 255.0, alpha: 0.9)
        keyShadowView.isUserInteractionEnabled = false
        addSubview(keyShadowView)
        keycapView.layer.borderWidth = 1
        keycapView.clipsToBounds = true
        keycapView.isUserInteractionEnabled = false
        addSubview(keycapView)
        topSheenView.isUserInteractionEnabled = false
        keycapView.addSubview(topSheenView)
        mainLabel.textAlignment = .center
        mainLabel.numberOfLines = 1
        mainLabel.adjustsFontSizeToFitWidth = true
        mainLabel.minimumScaleFactor = 0.58
        mainLabel.lineBreakMode = .byClipping
        mainLabel.isUserInteractionEnabled = false
        keycapView.addSubview(mainLabel)
    }

    private func applyKeyStyle() {
        let palette = KeycapPalette.forStyle(key.style)
        let displaysLegends = showLegends && key.style != "dpad"

        shiftLabel.text = displaysLegends ? key.shiftLegend : nil
        shiftLabel.isHidden = !displaysLegends || key.shiftLegend.isEmpty
        alphaLabel.text = displaysLegends ? key.alphaLegend : nil
        alphaLabel.isHidden = !displaysLegends || key.alphaLegend.isEmpty

        mainLabel.text = key.label
        mainLabel.textColor = palette.ink
        keycapView.backgroundColor = isKeyPressed ? palette.pressedFill : palette.fill
        keycapView.layer.borderColor = (isKeyPressed ? palette.pressedBorder : palette.border).cgColor
        topSheenView.backgroundColor = palette.topSheen
        accessibilityLabel = key.name
        accessibilityValue = key.label
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        let w = bounds.width
        let h = bounds.height
        guard w > 1, h > 1 else { return }

        let displaysLegends = showLegends && key.style != "dpad"
        let legendH: CGFloat = displaysLegends ? min(11.5, max(8.0, h * 0.23)) : 0
        let legendGap: CGFloat = displaysLegends ? 1.5 : 0

        if displaysLegends {
            let legendFont = UIFont.systemFont(ofSize: max(7.5, min(9.5, legendH * 0.84)), weight: .bold)
            shiftLabel.font = legendFont
            alphaLabel.font = legendFont
            let insetX: CGFloat = 2
            let availW = max(0, w - insetX * 2)
            let hasShift = !key.shiftLegend.isEmpty
            let hasAlpha = !key.alphaLegend.isEmpty
            if hasShift && hasAlpha {
                let alphaW = min(availW * 0.42, max(12, availW * (key.alphaLegend.count > 2 ? 0.42 : 0.28)))
                shiftLabel.frame = CGRect(x: insetX, y: 0, width: max(0, availW - alphaW - 2), height: legendH)
                alphaLabel.frame = CGRect(x: w - insetX - alphaW, y: 0, width: alphaW, height: legendH)
            } else if hasShift {
                shiftLabel.frame = CGRect(x: insetX, y: 0, width: availW, height: legendH)
                alphaLabel.frame = .zero
            } else if hasAlpha {
                shiftLabel.frame = .zero
                alphaLabel.frame = CGRect(x: insetX, y: 0, width: availW, height: legendH)
            }
        }

        let capTop = legendH + legendGap
        let shadowDrop: CGFloat = key.style == "fn" ? 1.2 : 1.8
        let capRect: CGRect
        let cornerRadius: CGFloat
        if key.style == "dpad" {
            let side = min(w, max(14, h - shadowDrop))
            capRect = CGRect(x: (w - side) * 0.5, y: (h - side - shadowDrop) * 0.5, width: side, height: side)
            cornerRadius = side * 0.5
        } else {
            let capH = max(14, h - capTop - shadowDrop)
            capRect = CGRect(x: 0, y: capTop, width: w, height: capH)
            cornerRadius = key.style == "fn" ? min(capH * 0.38, 6.5) : min(capH * 0.26, 8.0)
        }

        keyShadowView.frame = capRect.offsetBy(dx: 0, dy: shadowDrop)
        keyShadowView.layer.cornerRadius = cornerRadius
        keycapView.bounds = CGRect(origin: .zero, size: capRect.size)
        keycapView.center = CGPoint(x: capRect.midX, y: capRect.midY)
        keycapView.layer.cornerRadius = cornerRadius
        topSheenView.frame = CGRect(x: 1, y: 0.5, width: max(0, capRect.width - 2), height: 1.5)
        topSheenView.isHidden = key.style == "dpad"

        let padX: CGFloat = key.style == "dpad" ? 2 : 3.5
        mainLabel.frame = CGRect(x: padX, y: 1, width: max(0, capRect.width - padX * 2), height: max(0, capRect.height - 2))
        mainLabel.font = mainFont(for: capRect.height)
    }

    private func mainFont(for capHeight: CGFloat) -> UIFont {
        switch key.style {
        case "num": return .systemFont(ofSize: min(19, max(11.5, capHeight * 0.50)), weight: .bold)
        case "op": return .systemFont(ofSize: min(19, max(12.5, capHeight * 0.52)), weight: .semibold)
        case "dpad": return .systemFont(ofSize: min(15, max(10, capHeight * 0.40)), weight: .bold)
        case "fn": return .systemFont(ofSize: min(12.5, max(9.5, capHeight * 0.52)), weight: .bold)
        case "shift", "alpha", "menu", "ctrl", "exe", "del", "ac":
            return .systemFont(ofSize: min(13, max(9, capHeight * 0.37)), weight: .bold)
        default: return .systemFont(ofSize: min(13.5, max(9.5, capHeight * 0.41)), weight: .semibold)
        }
    }

    private func setPressed(_ pressed: Bool) {
        guard isKeyPressed != pressed else { return }
        isKeyPressed = pressed
        let palette = KeycapPalette.forStyle(key.style)
        let shadowDrop: CGFloat = key.style == "fn" ? 1.1 : 1.6

        UIView.animate(
            withDuration: pressed ? 0.045 : 0.11,
            delay: 0,
            options: [.allowUserInteraction, .beginFromCurrentState, .curveEaseOut]
        ) {
            self.keycapView.backgroundColor = pressed ? palette.pressedFill : palette.fill
            self.keycapView.layer.borderColor = (pressed ? palette.pressedBorder : palette.border).cgColor
            self.keycapView.transform = pressed
                ? CGAffineTransform(translationX: 0, y: shadowDrop).scaledBy(x: 0.96, y: 0.95)
                : .identity
            self.keyShadowView.alpha = pressed ? 0.15 : 0.9
        }
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        let wasPressed = !activeTouches.isEmpty
        activeTouches.formUnion(touches)
        if !wasPressed && !activeTouches.isEmpty {
            setPressed(true)
            onKey(key.id, true)
        }
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        let wasPressed = !activeTouches.isEmpty
        activeTouches.subtract(touches)
        if wasPressed && activeTouches.isEmpty {
            setPressed(false)
            onKey(key.id, false)
        }
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        let wasPressed = !activeTouches.isEmpty
        activeTouches.subtract(touches)
        if wasPressed && activeTouches.isEmpty {
            setPressed(false)
            onKey(key.id, false)
        }
    }

    override func willMove(toWindow newWindow: UIWindow?) {
        super.willMove(toWindow: newWindow)
        if newWindow == nil && !activeTouches.isEmpty {
            activeTouches.removeAll()
            setPressed(false)
            onKey(key.id, false)
        }
    }
}
