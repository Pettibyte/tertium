// Draw the portfolio's read-only performance series with Swift Charts.
import A2UICore
import Charts
import OrderedJSON
import SwiftUI

@MainActor enum PerformancePlot {
    static func view(_ name: String, node: Node) -> AnyView {
        // This factory renders only the portfolio plot.
        AnyView(PerformancePlotView(node: node))
    }
}

private struct PerformancePlotView: View {
    let node: Node

    var body: some View {
        // The page supplies an accessible summary and data list instead of chart focus.
        if let json = node.jsonValue(for: "points"),
           let bytes = try? JSONEncoder().encode(json),
           let points = try? JSONDecoder().decode([Point].self, from: bytes), !points.isEmpty {
            Chart(points.indices, id: \.self) { index in
                let point = points[index]
                if points.count == 1 {
                    PointMark(x: .value("X", point.x), y: .value("Y", point.y))
                } else {
                    LineMark(x: .value("X", point.x), y: .value("Y", point.y))
                }
            }
            .chartXAxis(.hidden)
            .chartYAxis(.hidden)
            .frame(height: 120)
            .accessibilityHidden(true)
        }
    }

    private struct Point: Decodable { let x: Double; let y: Double }
}
