import SwiftUI

// The building blocks of the window, and the only place that decides how they look.
// Everything else is a standard macOS control.

enum Look {
    static let corner: CGFloat = 10
    static let small: CGFloat = 7
    static let edge: CGFloat = 8
    static let title = Font.system(size: 13.5, weight: .medium)
    static let excerpt = Font.system(size: 12)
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

/// A button with only an icon. It lights up under the pointer, and a label says its name.
struct IconButton<Icon: View>: View {
    let name: String
    let action: () -> Void
    @ViewBuilder let icon: Icon

    var body: some View {
        Button(action: action) { icon.frame(width: 30, height: 28) }
            .buttonStyle(QuietButton())
            .named(name)
            .accessibilityLabel(name)
    }
}

/// The label of the button under the pointer. System tooltips need a pointer that rests
/// on a view that was there before. Buttons that appear under the pointer never get one.
@MainActor @Observable final class Labels {
    struct Shown: Equatable {
        let id: UUID
        let text: String
        /// The button, in the window.
        let frame: CGRect
    }
    private(set) var shown: Shown?
    @ObservationIgnored private var next: Task<Void, Never>?
    @ObservationIgnored private var hidden = Date.distantPast

    nonisolated static let space = "window"
    static let delay = 0.3

    func point(at label: Shown) {
        next?.cancel()
        // Going from one button to the next does not wait again.
        if shown != nil || Date().timeIntervalSince(hidden) < 0.25 { return shown = label }
        next = Task {
            try? await Task.sleep(for: .seconds(Self.delay))
            if !Task.isCancelled { shown = label }
        }
    }

    /// Without an ID, whatever is shown goes.
    func leave(_ id: UUID? = nil) {
        if let id, let shown, shown.id != id { return }
        next?.cancel()
        if shown != nil { hidden = id == nil ? .distantPast : Date() }
        shown = nil
    }
}

private struct Named: ViewModifier {
    let name: String
    @Environment(Labels.self) private var labels: Labels?
    @State private var id = UUID()
    @State private var frame = CGRect.zero

    func body(content: Content) -> some View {
        content
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(Labels.space)) } action: { frame = $0 }
            .onHover { inside in
                if inside { labels?.point(at: .init(id: id, text: name, frame: frame)) } else { labels?.leave(id) }
            }
            .simultaneousGesture(TapGesture().onEnded { labels?.leave() })
            .onDisappear { labels?.leave(id) }
    }
}

extension View {
    /// Show this name while the pointer is on the view.
    func named(_ name: String) -> some View { modifier(Named(name: name)) }

    /// Draw the labels of everything inside, on top of it.
    func showsLabels(_ labels: Labels) -> some View {
        overlay { LabelLayer(labels: labels) }
            .coordinateSpace(.named(Labels.space))
            .environment(labels)
    }

    /// A system tooltip, unless there is nothing to say. An empty one hides those inside.
    @ViewBuilder func tooltip(_ text: String) -> some View {
        if text.isEmpty { self } else { help(text) }
    }
}

private struct LabelLayer: View {
    let labels: Labels
    @Environment(\.accessibilityReduceMotion) private var still

    var body: some View {
        ZStack {
            if let label = labels.shown {
                Beside(target: label.frame) {
                    Text(label.text)
                        .font(.system(size: 11.5, weight: .medium))
                        .lineLimit(1)
                        .padding(.horizontal, 8)
                        .frame(height: 24)
                        .background(.thickMaterial, in: .soft(Look.small))
                        .overlay { RoundedRectangle.soft(Look.small).strokeBorder(Color.primary.opacity(0.12)) }
                        .shadow(color: .black.opacity(0.18), radius: 6, y: 2)
                }
                .transition(still ? .opacity : .opacity.combined(with: .offset(y: 2)))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .animation(Look.fade, value: labels.shown == nil)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// Puts a small view under a target and centered on it, but always inside the window.
private struct Beside: SwiftUI.Layout {
    let target: CGRect
    private static let gap: CGFloat = 4
    private static let edge: CGFloat = 8

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        proposal.replacingUnspecifiedDimensions()
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for view in subviews {
            let size = view.sizeThatFits(.unspecified)
            let x = min(max(target.midX - size.width / 2, Self.edge), bounds.width - size.width - Self.edge)
            var y = target.maxY + Self.gap
            if y + size.height > bounds.height - Self.edge { y = target.minY - Self.gap - size.height }
            view.place(at: CGPoint(x: bounds.minX + x, y: bounds.minY + y), proposal: .unspecified)
        }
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

/// A short state in front of the details, such as Live in Rex.
struct Badge: View {
    let text: String
    let symbol: String
    let color: Color
    /// A one-color mark to show in place of the symbol.
    var mark: Image?
    static let height: CGFloat = 16

    var body: some View {
        HStack(spacing: 3) {
            if let mark {
                mark.renderingMode(.template).resizable().scaledToFit().frame(width: 11, height: 11)
            } else {
                Image(systemName: symbol).font(.system(size: 8, weight: .bold))
            }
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
