import SwiftUI
import UIKit

struct LcdLayerView: UIViewRepresentable {
    @Binding var image: CGImage?
    var onTouch: ((UInt16, UInt16) -> Void)? = nil

    func makeUIView(context: Context) -> LcdUIView {
        let view = LcdUIView()
        view.layer.magnificationFilter = .nearest
        view.layer.minificationFilter = .nearest
        view.isUserInteractionEnabled = true
        view.onTouch = onTouch
        return view
    }

    func updateUIView(_ uiView: LcdUIView, context: Context) {
        uiView.image = image
        uiView.onTouch = onTouch
    }
}

final class LcdUIView: UIView {
    var onTouch: ((UInt16, UInt16) -> Void)?
    var image: CGImage? {
        didSet { layer.contents = image }
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard let touch = touches.first, bounds.width > 0, bounds.height > 0 else { return }
        let pt = touch.location(in: self)
        let x = UInt16(max(0, min(383, Int((pt.x / bounds.width) * 384.0))))
        let y = UInt16(max(0, min(215, Int((pt.y / bounds.height) * 216.0))))
        onTouch?(x, y)
    }
}
