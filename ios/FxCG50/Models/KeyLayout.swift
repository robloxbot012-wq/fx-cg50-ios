import Foundation

struct KeypadSpec: Codable {
    let schemaVersion: Int
    let model: String
    let matrixFormula: String
    let keys: [KeyDefinition]
}

struct KeyDefinition: Codable, Identifiable {
    let id: Int
    let name: String
    let row: Int
    let col: Int
    let basicKeycode: Int
    let label: String
    let shiftLegend: String
    let alphaLegend: String
    let style: String
    let section: String
    let gridRow: Int
    let gridCol: Int
    let kbd: String
}

extension KeypadSpec {
    func keys(in section: String) -> [KeyDefinition] {
        keys.filter { $0.section == section }
    }
}