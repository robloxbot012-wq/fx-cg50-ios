import UIKit

final class HapticsManager {
    private let lightGenerator = UIImpactFeedbackGenerator(style: .light)
    private let mediumGenerator = UIImpactFeedbackGenerator(style: .medium)
    
    init() {
        lightGenerator.prepare()
        mediumGenerator.prepare()
    }
    
    func trigger(for keyId: Int) {
        // 6: SHIFT, 9: MENU, 12: ALPHA, 34: AC_ON, 49: EXE
        if [6, 9, 12, 34, 49].contains(keyId) {
            mediumGenerator.impactOccurred()
        } else {
            lightGenerator.impactOccurred()
        }
    }
}