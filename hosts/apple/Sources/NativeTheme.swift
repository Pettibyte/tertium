// Maps checked shared theme tokens to native SwiftUI and A2UI style hooks.
import BasicCatalogSwiftUI
import SwiftUI

struct NativeTheme: Decodable {
    enum Density: String, Decodable { case comfortable, compact }
    struct Colors: Decodable, Sendable {
        let primary: String
        let onPrimary: String

        func color(_ hex: String) -> Color {
            // The compiler checks the token shape and contrast before generation.
            let rgb = UInt32(hex.dropFirst(), radix: 16) ?? 0
            return Color(red: Double((rgb >> 16) & 255) / 255,
                         green: Double((rgb >> 8) & 255) / 255, blue: Double(rgb & 255) / 255)
        }
    }

    let mode: ThemeMode?
    let light: Colors?
    let dark: Colors?
    let density: Density?
    let textScale: Double?

}

extension ThemeMode {
    var scheme: ColorScheme? {
        // System restores the platform preference, not the manifest override.
        switch self {
        case .light: .light
        case .dark: .dark
        case .system: nil
        }
    }
}

struct NativeThemeModifier: ViewModifier {
    let theme: NativeTheme?
    @ScaledMetric(relativeTo: .body) private var bodySize = 17.0

    func body(content: Content) -> some View {
        // Preserve Dynamic Type. Only apply tokens to hooks the host can control.
        if let theme {
            content
                .font(.system(size: bodySize * (theme.textScale ?? 1)))
                .a2uiButtonStyle(PrimaryStyle(light: theme.light, dark: theme.dark,
                                             compact: theme.density == .compact))
        } else {
            content
        }
    }
}

private struct PrimaryStyle: A2UIButtonStyle {
    let light: NativeTheme.Colors?
    let dark: NativeTheme.Colors?
    let compact: Bool
    @Environment(\.colorScheme) private var scheme

    func makeBody(configuration: Configuration) -> some View {
        // Do not restyle other button variants. Keep at least a 44-point tap target.
        if configuration.variant == .primary, let colors = scheme == .dark ? dark : light {
            configuration.label
                .padding(.horizontal, compact ? 12 : 16)
                .padding(.vertical, compact ? 6 : 10)
                .frame(minHeight: 44)
                .foregroundStyle(colors.color(colors.onPrimary))
                .background(colors.color(colors.primary), in: .rect(cornerRadius: 8))
                .opacity(configuration.isDisabled ? 0.5 : (configuration.isPressed ? 0.75 : 1))
        } else {
            DefaultA2UIButtonStyle().makeBody(configuration: configuration)
        }
    }
}
