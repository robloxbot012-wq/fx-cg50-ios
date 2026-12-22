import SwiftUI
import UIKit

enum CasioFaceplateTheme {
    static let chassis = Color(red: 0x16 / 255.0, green: 0x18 / 255.0, blue: 0x1D / 255.0)
    static let panel = Color(red: 0x1F / 255.0, green: 0x22 / 255.0, blue: 0x29 / 255.0)
    static let bezel = Color(red: 0x09 / 255.0, green: 0x0B / 255.0, blue: 0x0E / 255.0)
    static let bezelStroke = Color(red: 0x35 / 255.0, green: 0x3B / 255.0, blue: 0x48 / 255.0)
    static let dpadDish = Color(red: 0x11 / 255.0, green: 0x13 / 255.0, blue: 0x18 / 255.0)
    static let dpadHub = Color(red: 0x24 / 255.0, green: 0x28 / 255.0, blue: 0x32 / 255.0)
    static let brandInk = Color(red: 0xDC / 255.0, green: 0xE2 / 255.0, blue: 0xEC / 255.0)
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
    let topFill: UIColor
    let fill: UIColor
    let pressedFill: UIColor
    let border: UIColor
    let pressedBorder: UIColor
    let topSheen: UIColor
    let ink: UIColor

    static let shiftLegendInk = rgb(0xF5C230)
    static let alphaLegendInk = rgb(0xE85A5A)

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
            return KeycapPalette(topFill: rgb(0xF4C52E), fill: rgb(0xDCA308), pressedFill: rgb(0xBA8804), border: rgb(0x8C6600), pressedBorder: rgb(0xFDE078), topSheen: UIColor(white: 1, alpha: 0.36), ink: rgb(0x14161B))
        case "alpha":
            return KeycapPalette(topFill: rgb(0xDC4648), fill: rgb(0xBE2A2E), pressedFill: rgb(0x9A1F22), border: rgb(0x78181A), pressedBorder: rgb(0xF07878), topSheen: UIColor(white: 1, alpha: 0.24), ink: rgb(0xF8FAFC))
        case "ac":
            // Authentic Casio fx-CG50 blue AC/ON key
            return KeycapPalette(topFill: rgb(0x2F74E0), fill: rgb(0x1953B8), pressedFill: rgb(0x133F8E), border: rgb(0x0E2F6B), pressedBorder: rgb(0x6BA4FA), topSheen: UIColor(white: 1, alpha: 0.28), ink: rgb(0xFFFFFF))
        case "num", "op", "exe":
            // Authentic Casio fx-CG50 light pearl-grey numeric, operator, and EXE keys
            return KeycapPalette(topFill: rgb(0xF5F7FA), fill: rgb(0xDFE3EA), pressedFill: rgb(0xC2C8D4), border: rgb(0x9DA5B4), pressedBorder: .white, topSheen: UIColor(white: 1, alpha: 0.80), ink: rgb(0x14171F))
        case "fn":
            // Authentic Casio fx-CG50 metallic graphite F1-F6 keys
            return KeycapPalette(topFill: rgb(0x474E5D), fill: rgb(0x2E333E), pressedFill: rgb(0x454C5C), border: rgb(0x171A22), pressedBorder: rgb(0x7A8499), topSheen: UIColor(white: 1, alpha: 0.22), ink: rgb(0xF4F6FA))
        case "del", "menu", "ctrl":
            return KeycapPalette(topFill: rgb(0x3F4655), fill: rgb(0x2A2F3A), pressedFill: rgb(0x41495A), border: rgb(0x161921), pressedBorder: rgb(0x707B92), topSheen: UIColor(white: 1, alpha: 0.18), ink: rgb(0xF5F7FA))
        case "dpad":
            return KeycapPalette(topFill: rgb(0x383E4C), fill: rgb(0x252A34), pressedFill: rgb(0x41485A), border: rgb(0x151820), pressedBorder: rgb(0x7A859C), topSheen: UIColor(white: 1, alpha: 0.16), ink: rgb(0xE8EDF5))
        default:
            return KeycapPalette(topFill: rgb(0x363B48), fill: rgb(0x232731), pressedFill: rgb(0x394050), border: rgb(0x14171E), pressedBorder: rgb(0x687388), topSheen: UIColor(white: 1, alpha: 0.16), ink: rgb(0xF5F7FA))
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
    private let keyGradient = CAGradientLayer()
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
        keyGradient.startPoint = CGPoint(x: 0.5, y: 0.0)
        keyGradient.endPoint = CGPoint(x: 0.5, y: 1.0)
        keycapView.layer.insertSublayer(keyGradient, at: 0)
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
        keyGradient.colors = isKeyPressed
            ? [palette.pressedFill.cgColor, palette.pressedFill.cgColor]
            : [palette.topFill.cgColor, palette.fill.cgColor]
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
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        keyGradient.frame = keycapView.bounds
        CATransaction.commit()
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
            self.keyGradient.colors = pressed
                ? [palette.pressedFill.cgColor, palette.pressedFill.cgColor]
                : [palette.topFill.cgColor, palette.fill.cgColor]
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
