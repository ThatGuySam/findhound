import AppKit
import SwiftUI

// The shadcn look: shadcn/ui in its New York v4 style with the neutral theme. The values
// are listed in docs/looks.md. Controls are in ShadControls.swift, everything that floats
// is in ShadPopups.swift, and the parts Findhound does not use yet are in ShadBlocks.swift
// and ShadChat.swift.

enum Shad {
    // MARK: Colors

    static let background = tone(0xffffff, 0x0a0a0a)
    static let foreground = tone(0x0a0a0a, 0xfafafa)
    static let card = tone(0xffffff, 0x171717)
    static let popover = card
    static let primary = tone(0x171717, 0xe5e5e5)
    static let onPrimary = tone(0xfafafa, 0x171717)
    static let secondary = tone(0xf5f5f5, 0x262626)
    static let onSecondary = tone(0x171717, 0xfafafa)
    static let muted = secondary
    static let onMuted = tone(0x737373, 0xa1a1a1)
    static let accent = secondary
    static let onAccent = onSecondary
    static let destructive = tone(0xe7000b, 0xff6467)
    static let border = tone(0xe5e5e5, 0xffffff, dark: 0.1)
    static let input = tone(0xe5e5e5, 0xffffff, dark: 0.15)
    static let ring = tone(0xa1a1a1, 0x737373)
    static let sidebar = tone(0xfafafa, 0x171717)
    static let sidebarPrimary = tone(0x171717, 0x1447e6)
    static let charts = [0xd4d4d4, 0x737373, 0x525252, 0x404040, 0x262626].map { tone($0, $0) }

    /// Inside an input: clear in light, input at 30% in dark.
    static let field = tone(0xffffff, 0xffffff, light: 0, dark: 0.045)
    static let fieldHover = tone(0xf5f5f5, 0xffffff, dark: 0.075)
    static let ghostHover = tone(0xf5f5f5, 0x262626, dark: 0.5)
    /// A hover that shows on top of accent, where accent itself would not.
    static let raised = tone(0x0a0a0a, 0xffffff, light: 0.08, dark: 0.1)
    static let mark = tone(0x171717, 0xe5e5e5, light: 0.15, dark: 0.25)
    static let online = tone(0x22c55e, 0x22c55e)

    static func tone(_ light: Int, _ dark: Int, light a: Double = 1, dark b: Double = 1) -> Color {
        func color(_ hex: Int, _ alpha: Double) -> NSColor {
            NSColor(
                srgbRed: CGFloat(hex >> 16 & 255) / 255, green: CGFloat(hex >> 8 & 255) / 255,
                blue: CGFloat(hex & 255) / 255, alpha: alpha)
        }
        let (day, night) = (color(light, a), color(dark, b))
        return Color(
            nsColor: NSColor(name: nil) {
                $0.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua ? night : day
            })
    }

    // MARK: Type and corners

    static let xs = Font.system(size: 12)
    static let sm = Font.system(size: 14)
    static let base = Font.system(size: 16)
    static let lg = Font.system(size: 18)

    enum Radius {
        static let xs: CGFloat = 2
        static let sm: CGFloat = 6
        static let md: CGFloat = 8
        static let lg: CGFloat = 10
        static let xl: CGFloat = 14
    }

    // MARK: Motion

    /// Colors, borders, shadows and switches.
    static let change = Animation.timingCurve(0.4, 0, 0.2, 1, duration: 0.15)
    /// Whatever pops up, in CSS `ease`.
    static let pop = Animation.timingCurve(0.25, 0.1, 0.25, 1, duration: 0.15)
    static let dialog = Animation.timingCurve(0.25, 0.1, 0.25, 1, duration: 0.2)
    static let sheetIn = Animation.timingCurve(0.42, 0, 0.58, 1, duration: 0.5)
    static let sheetOut = Animation.timingCurve(0.42, 0, 0.58, 1, duration: 0.3)
    static let turn = Animation.easeOut(duration: 0.2)
}

// MARK: Shadows

enum ShadShadow {
    case xs, sm, md, lg

    fileprivate var layers: [(opacity: Double, blur: CGFloat, y: CGFloat)] {
        // CSS blurs over twice the distance that SwiftUI's radius means.
        switch self {
        case .xs: [(0.05, 1, 1)]
        case .sm: [(0.1, 1.5, 1), (0.06, 0.5, 1)]
        case .md: [(0.1, 2.5, 4), (0.07, 1, 2)]
        case .lg: [(0.1, 6, 10), (0.07, 1.5, 4)]
        }
    }
}

extension View {
    @ViewBuilder func shadow(_ shadow: ShadShadow?) -> some View {
        if let layers = shadow?.layers {
            let first = self.shadow(
                color: .black.opacity(layers[0].opacity), radius: layers[0].blur, y: layers[0].y)
            if layers.count > 1 {
                first.shadow(
                    color: .black.opacity(layers[1].opacity), radius: layers[1].blur, y: layers[1].y)
            } else {
                first
            }
        } else {
            self
        }
    }

    /// Fill, border and shadow of a surface. Only the fill casts the shadow, not the text.
    func shadSurface(
        _ fill: Color, radius: CGFloat, border: Color? = Shad.border, shadow: ShadShadow? = nil
    ) -> some View {
        background {
            RoundedRectangle(soft: radius).fill(fill)
                .overlay { if let border { RoundedRectangle(soft: radius).strokeBorder(border) } }
                .compositingGroup()
                .shadow(shadow)
        }
    }

    /// The ring around what the keyboard is on, or around a wrong value.
    func shadRing(_ focused: Bool, radius: CGFloat, invalid: Bool = false) -> some View {
        overlay {
            if focused || invalid {
                RoundedRectangle(soft: radius).strokeBorder(invalid ? Shad.destructive : Shad.ring)
                    .background {
                        RoundedRectangle(soft: radius + 3)
                            .strokeBorder(
                                invalid
                                    ? Shad.tone(0xe7000b, 0xff6467, light: 0.2, dark: 0.4)
                                    : Shad.ring.opacity(0.5),
                                lineWidth: 3)
                            .padding(-3)
                    }
                    .allowsHitTesting(false)
            }
        }
        .animation(Shad.change, value: focused)
    }
}


extension RoundedRectangle {
    init(soft radius: CGFloat) { self.init(cornerRadius: radius, style: .continuous) }
}

/// A one pixel line.
struct ShadSeparator: View {
    var vertical = false

    var body: some View {
        Shad.border
            .frame(width: vertical ? 1 : nil, height: vertical ? nil : 1)
            .accessibilityHidden(true)
    }
}
