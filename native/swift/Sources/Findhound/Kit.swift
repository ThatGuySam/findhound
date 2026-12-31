import SwiftUI

// The building blocks of the window, and the only place that decides how they look.
// Everything else is a standard macOS control.

enum Look {
    static let corner: CGFloat = 10
    static let small: CGFloat = 7
    static let edge: CGFloat = 8
    static let title = Font.system(size: 13.5, weight: .medium)
    static let detail = Font.system(size: 11.5)
    static let label = Font.system(size: 11, weight: .semibold)
    /// Fast and without bounce. Selection and new results do not animate at all.
    static let fade = Animation.timingCurve(0.23, 1, 0.32, 1, duration: 0.16)

    /// Small text. The system's secondary grey is too light for it in light mode.
    static let quiet = Color.primary.opacity(0.68)
    static let hover = Color.primary.opacity(0.05)
    static let picked = Color.primary.opacity(0.1)
    static let control = Color.primary.opacity(0.09)
    static let pressed = Color.primary.opacity(0.16)
    static let mark = Color.yellow.opacity(0.3)
}

extension Shape where Self == RoundedRectangle {
    static func soft(_ radius: CGFloat) -> RoundedRectangle {
        RoundedRectangle(cornerRadius: radius, style: .continuous)
    }
}

/// A button with only an icon. It lights up under the pointer and its name shows as a tooltip.
struct IconButton<Icon: View>: View {
    let name: String
    let action: () -> Void
    @ViewBuilder let icon: Icon

    var body: some View {
        Button(action: action) { icon.frame(width: 30, height: 28) }
            .buttonStyle(QuietButton())
            .help(name)
            .accessibilityLabel(name)
    }
}

struct QuietButton: ButtonStyle {
    @State private var over = false

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background(
                configuration.isPressed ? Look.pressed : over ? Look.control : .clear,
                in: .soft(Look.small)
            )
            .contentShape(.soft(Look.small))
            .animation(Look.fade, value: over)
            .onHover { over = $0 }
    }
}

/// A key as it is printed on the keyboard.
struct KeyCap: View {
    let key: String
    init(_ key: String) { self.key = key }

    var body: some View {
        Text(key)
            .font(.system(size: 11, weight: .medium))
            .foregroundStyle(.secondary)
            .frame(minWidth: 20, minHeight: 20)
            .padding(.horizontal, key.count > 1 ? 3 : 0)
            .background(Look.control, in: .soft(5))
            .accessibilityHidden(true)
    }
}

/// A short state in front of the details, such as Open in Rex.
struct Badge: View {
    let text: String
    let symbol: String
    let color: Color
    static let height: CGFloat = 16

    var body: some View {
        HStack(spacing: 3) {
            Image(systemName: symbol).font(.system(size: 8, weight: .bold))
            Text(text).font(.system(size: 10.5, weight: .semibold))
        }
        // Towards black or white, so it stays readable in light and dark.
        .foregroundStyle(color.mix(with: .primary, by: 0.35))
        .padding(.horizontal, 5)
        .frame(height: Self.height)
        .background(color.opacity(0.15), in: .soft(5))
        .fixedSize()
    }
}

/// The app a result comes from, or what kind of thing it is.
struct SourceIcon: View {
    let item: Item
    let icons: Icons

    var body: some View {
        Group {
            if let image = Self.names[item.source].flatMap(icons.app) {
                image.resizable().interpolation(.high)
            } else {
                Image(systemName: Self.symbols[item.source] ?? "text.bubble")
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(Look.control, in: .soft(6.5))
            }
        }
        .frame(width: 28, height: 28)
        .opacity(item.missing.isEmpty ? 1 : 0.5)
        .accessibilityHidden(true)
    }

    private static let names = [
        "Codex": "app-codex", "Codex Cloud": "app-codex", "ChatGPT": "app-chatgpt",
        "Claude Code": "app-claude", "Claude Cloud": "app-claude", "Claude": "app-claude",
        "Antigravity": "app-antigravity", "OpenCode": "app-opencode", "T3": "app-t3",
        "Rex": "app-rex",
    ]
    private static let symbols = [
        "Project": "square.stack.3d.up", "Section": "tray.full", "Site": "globe",
        "Device": "desktopcomputer", "Files": "doc.text", "Findhound": "exclamationmark.triangle",
    ]
}

/// Text with a soft highlight behind the words that matched.
struct Marked: View {
    let pieces: [(text: String, matched: Bool)]

    var body: some View {
        pieces.reduce(Text(verbatim: "")) { line, piece in
            let text = Text(verbatim: piece.text)
            return Text("\(line)\(piece.matched ? text.customAttribute(Match()) : text)")
        }
        .textRenderer(Highlighter())
    }

    struct Match: TextAttribute {}

    struct Highlighter: TextRenderer {
        // Room for the highlight to stick out of the text.
        var displayPadding: EdgeInsets { EdgeInsets(top: 2, leading: 3, bottom: 2, trailing: 3) }

        func draw(layout: Text.Layout, in context: inout GraphicsContext) {
            for line in layout {
                for run in line where run[Match.self] != nil {
                    let box = run.typographicBounds.rect.insetBy(dx: -1.5, dy: -0.5)
                    context.fill(Path(roundedRect: box, cornerRadius: 3.5), with: .color(Look.mark))
                }
                for run in line { context.draw(run) }
            }
        }
    }
}

/// Rows that stand in for results while a search waits.
struct Placeholder: View {
    let row: Int
    @State private var dim = false
    @Environment(\.accessibilityReduceMotion) private var still

    var body: some View {
        HStack(spacing: 12) {
            RoundedRectangle(cornerRadius: 6.5, style: .continuous).frame(width: 28, height: 28)
            VStack(alignment: .leading, spacing: 7) {
                Capsule().frame(width: 190 + CGFloat(row * 67 % 130), height: 9)
                Capsule().frame(width: 120, height: 7)
            }
            Spacer()
        }
        .foregroundStyle(Look.control)
        .padding(.horizontal, 10)
        .opacity(dim ? 0.45 : 1)
        .onAppear {
            guard !still else { return }
            withAnimation(.easeInOut(duration: 0.7).repeatForever()) { dim = true }
        }
        .accessibilityHidden(true)
    }
}
