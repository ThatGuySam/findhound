import SwiftUI

// The building blocks of the window, in both looks that docs/looks.md describes. The
// Swift look is drawn here, with standard macOS controls for everything else. The
// shadcn look takes its parts from the files that start with Shad.

struct Look: Equatable {
    /// Whether this is the shadcn look.
    var shad = false

    var corner: CGFloat { shad ? Shad.Radius.sm : 10 }
    var small: CGFloat { shad ? Shad.Radius.md : 7 }
    var title: Font { .system(size: shad ? 14 : 13.5, weight: .medium) }
    var excerpt: Font { .system(size: 12) }
    var detail: Font { .system(size: shad ? 12 : 11.5) }
    var label: Font { shad ? Shad.xs.weight(.medium) : .system(size: 11, weight: .semibold) }
    var text: Font { .system(size: shad ? 14 : 13) }
    /// Fast and without bounce. Selection and new results do not animate at all.
    var fade: Animation { shad ? Shad.change : .timingCurve(0.23, 1, 0.32, 1, duration: 0.16) }

    var strong: Color { shad ? Shad.foreground : .primary }
    /// Small text. The system's secondary grey is too light for it in light mode.
    var quiet: Color { shad ? Shad.onMuted : .primary.opacity(0.68) }
    var hover: Color { shad ? Shad.ghostHover : .primary.opacity(0.05) }
    var picked: Color { shad ? Shad.accent : .primary.opacity(0.1) }
    var control: Color { shad ? Shad.muted : .primary.opacity(0.09) }
    var pressed: Color { .primary.opacity(0.16) }
    var mark: Color { shad ? Shad.mark : .yellow.opacity(0.3) }
    var line: Color { shad ? Shad.border : .primary.opacity(0.09) }
    var bar: Color { shad ? Shad.primary : .accentColor }

    /// A row's buttons and the space between them.
    var button: CGFloat { shad ? 32 : 30 }
    var badge: CGFloat { shad ? 18 : 16 }
}

private struct LookKey: EnvironmentKey { static let defaultValue = Look() }
extension EnvironmentValues {
    var look: Look {
        get { self[LookKey.self] }
        set { self[LookKey.self] = newValue }
    }
}

/// An icon in both looks: a symbol of the system, or one of Lucide's.
struct Glyph: View {
    let symbol: String
    let lucide: String
    var size: CGFloat = 14
    var weight = Font.Weight.medium
    var style = HierarchicalShapeStyle.secondary
    @Environment(\.look) private var look

    var body: some View {
        if look.shad {
            Lucide(lucide)  // In the color of the button around it.
        } else {
            Image(systemName: symbol).font(.system(size: size, weight: weight)).foregroundStyle(style)
        }
    }
}

/// A line between two parts.
struct Line: View {
    var vertical = false
    @Environment(\.look) private var look

    var body: some View {
        if look.shad { ShadSeparator(vertical: vertical) } else { Divider() }
    }
}

/// What stands in an empty place, with something to press if that helps.
struct Notice<Action: View>: View {
    let title: String
    let symbol: String
    let lucide: String
    let text: String
    @ViewBuilder var action: Action
    @Environment(\.look) private var look

    var body: some View {
        if look.shad {
            ShadEmpty(icon: lucide, title: title, text: text) { action.buttonStyle(.shad(.outline, .sm)) }
        } else {
            ContentUnavailableView {
                Label(title, systemImage: symbol)
            } description: {
                Text(text)
            } actions: {
                action
            }
        }
    }
}

extension Notice where Action == EmptyView {
    init(title: String, symbol: String, lucide: String, text: String) {
        self.init(title: title, symbol: symbol, lucide: lucide, text: text) { EmptyView() }
    }
}

extension Shape where Self == RoundedRectangle {
    static func soft(_ radius: CGFloat) -> RoundedRectangle {
        RoundedRectangle(cornerRadius: radius, style: .continuous)
    }
}

/// A button with only an icon. It lights up under the pointer, and a label says its name.
struct IconButton<Icon: View>: View {
    let name: String
    /// On the selected row, whose color is the one that hovering has elsewhere.
    var raised = false
    let action: () -> Void
    @ViewBuilder let icon: Icon
    @Environment(\.look) private var look

    var body: some View {
        Group {
            if look.shad {
                Button(action: action) { icon }.buttonStyle(.shad(.ghost, .iconSm, quiet: true, raised: raised))
            } else {
                Button(action: action) { icon.frame(width: 30, height: 28) }.buttonStyle(QuietButton())
            }
        }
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
    @Environment(\.look) private var look
    @Environment(\.accessibilityReduceMotion) private var still

    var body: some View {
        ZStack {
            if let label = labels.shown, look.shad {
                // Below the search row's buttons there is room, above all others.
                let below = label.frame.minY < 60
                Beside(anchor: label.frame, side: below ? .bottom : .top, gap: 6) {
                    ShadTooltip(text: label.text).transition(.shadPop(below: below))
                    ShadTooltip.Arrow(below: below).transition(.opacity)
                }
            } else if let label = labels.shown {
                Beside(anchor: label.frame) {
                    Text(label.text)
                        .font(.system(size: 11.5, weight: .medium))
                        .lineLimit(1)
                        .padding(.horizontal, 8)
                        .frame(height: 24)
                        .background(.thickMaterial, in: .soft(look.small))
                        .overlay { RoundedRectangle.soft(look.small).strokeBorder(Color.primary.opacity(0.12)) }
                        .shadow(color: .black.opacity(0.18), radius: 6, y: 2)
                }
                .transition(still ? .opacity : .opacity.combined(with: .offset(y: 2)))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .animation(look.shad ? Shad.pop : look.fade, value: labels.shown == nil)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

struct QuietButton: ButtonStyle {
    @Environment(\.look) private var look
    @State private var over = false

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background(
                configuration.isPressed ? look.pressed : over ? look.control : .clear,
                in: .soft(look.small)
            )
            .contentShape(.soft(look.small))
            .animation(look.fade, value: over)
            .onHover { over = $0 }
    }
}

/// A key as it is printed on the keyboard.
struct KeyCap: View {
    let key: String
    init(_ key: String) { self.key = key }
    @Environment(\.look) private var look

    var body: some View {
        if look.shad { ShadKbd(key) } else { cap }
    }

    private var cap: some View {
        Text(key)
            .font(.system(size: 11, weight: .medium))
            .foregroundStyle(.secondary)
            .frame(minWidth: 20, minHeight: 20)
            .padding(.horizontal, key.count > 1 ? 3 : 0)
            .background(look.control, in: .soft(5))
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
    /// Something is wrong, which the shadcn look shows in its own color.
    var warns = false
    /// On the selected row.
    var raised = false
    @Environment(\.look) private var look

    var body: some View {
        if !look.shad {
            tinted
        } else if warns {
            ShadBadge(text: text, variant: .outline, tint: Shad.destructive, height: look.badge) {
                Lucide("triangle-alert", size: 12)
            }
        } else {
            ShadBadge(text: text, variant: .secondary, raised: raised, height: look.badge) {
                if let mark {
                    mark.renderingMode(.template).resizable().scaledToFit().frame(width: 11, height: 11)
                        .foregroundStyle(Shad.online)
                } else {
                    Circle().fill(Shad.online).frame(width: 6, height: 6)
                }
            }
        }
    }

    private var tinted: some View {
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
        .frame(height: look.badge)
        .background(color.opacity(0.15), in: .soft(5))
        .fixedSize()
    }
}

/// The app a result comes from, or what kind of thing it is.
struct SourceIcon: View {
    let item: Item
    let icons: Icons
    @Environment(\.look) private var look

    var body: some View {
        Group {
            if let image = Self.names[item.source].flatMap(icons.app) {
                image.resizable().interpolation(.high)
            } else if look.shad {
                Lucide(Self.lucide[item.source] ?? "message-square")
                    .foregroundStyle(Shad.foreground)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .shadSurface(Shad.muted, radius: Shad.Radius.sm)
            } else {
                Image(systemName: Self.symbols[item.source] ?? "text.bubble")
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(look.control, in: .soft(6.5))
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
    private static let lucide = [
        "Project": "layers", "Section": "inbox", "Site": "globe", "Device": "monitor",
        "Files": "file-text", "Findhound": "triangle-alert",
    ]
    private static let symbols = [
        "Project": "square.stack.3d.up", "Section": "tray.full", "Site": "globe",
        "Device": "desktopcomputer", "Files": "doc.text", "Findhound": "exclamationmark.triangle",
    ]
}

/// Text with a soft highlight behind the words that matched.
struct Marked: View {
    let pieces: [(text: String, matched: Bool)]
    @Environment(\.look) private var look

    var body: some View {
        pieces.reduce(Text(verbatim: "")) { line, piece in
            let text = Text(verbatim: piece.text)
            return Text("\(line)\(piece.matched ? text.customAttribute(Match()) : text)")
        }
        .textRenderer(Highlighter(color: look.mark))
    }

    struct Match: TextAttribute {}

    struct Highlighter: TextRenderer {
        let color: Color
        // Room for the highlight to stick out of the text.
        var displayPadding: EdgeInsets { EdgeInsets(top: 2, leading: 3, bottom: 2, trailing: 3) }

        func draw(layout: Text.Layout, in context: inout GraphicsContext) {
            for line in layout {
                for run in line where run[Match.self] != nil {
                    let box = run.typographicBounds.rect.insetBy(dx: -1.5, dy: -0.5)
                    context.fill(Path(roundedRect: box, cornerRadius: 3.5), with: .color(color))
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
    @Environment(\.look) private var look

    private var long: CGFloat { 190 + CGFloat(row * 67 % 130) }

    var body: some View {
        if look.shad { skeleton } else { bars }
    }

    private var skeleton: some View {
        HStack(spacing: 12) {
            ShadSkeleton(width: 28, height: 28)
            VStack(alignment: .leading, spacing: 7) {
                ShadSkeleton(width: long, height: 12)
                ShadSkeleton(width: 120, height: 10)
            }
            Spacer()
        }
        .padding(.horizontal, 10)
    }

    private var bars: some View {
        HStack(spacing: 12) {
            RoundedRectangle(cornerRadius: 6.5, style: .continuous).frame(width: 28, height: 28)
            VStack(alignment: .leading, spacing: 7) {
                Capsule().frame(width: long, height: 9)
                Capsule().frame(width: 120, height: 7)
            }
            Spacer()
        }
        .foregroundStyle(look.control)
        .padding(.horizontal, 10)
        .opacity(dim ? 0.45 : 1)
        .onAppear {
            guard !still else { return }
            withAnimation(.easeInOut(duration: 0.7).repeatForever()) { dim = true }
        }
        .accessibilityHidden(true)
    }
}
