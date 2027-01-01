import SwiftUI

// Parts of the shadcn look that Findhound does not use yet, for the next screens.

/// Buttons that touch and share one border.
struct ShadButtonGroup: View {
    struct Part {
        let title: String
        var icon: String?
        var run: () -> Void = {}
    }
    let parts: [Part]
    var size = ShadButtonStyle.Size.md

    var body: some View {
        HStack(spacing: -1) {
            ForEach(Array(parts.enumerated()), id: \.offset) { i, part in
                Button(action: part.run) {
                    if let icon = part.icon { Lucide(icon) }
                    if !part.title.isEmpty { Text(part.title) }
                }
                .buttonStyle(
                    ShadButtonStyle(variant: .outline, size: size, shape: AnyShape(shadJoined(i, of: parts.count))))
            }
        }
    }
}

struct ShadAlert: View {
    let title: String
    var text = ""
    var icon: String?
    var destructive = false

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            if let icon { Lucide(icon).padding(.top, 1) }
            VStack(alignment: .leading, spacing: 4) {
                Text(title).fontWeight(.medium)
                if !text.isEmpty {
                    Text(text).foregroundStyle(destructive ? Shad.destructive.opacity(0.9) : Shad.onMuted)
                }
            }
            Spacer(minLength: 0)
        }
        .font(Shad.sm)
        .foregroundStyle(destructive ? Shad.destructive : Shad.foreground)
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
        .shadSurface(Shad.card, radius: Shad.Radius.lg)
        .accessibilityElement(children: .combine)
    }
}

/// A picture or icon, a title with a description, and something to press.
struct ShadItem<Actions: View>: View {
    enum Variant { case plain, outline, muted }
    let title: String
    var text = ""
    var icon: String?
    var variant = Variant.outline
    var small = false
    @ViewBuilder var actions: Actions

    var body: some View {
        HStack(spacing: small ? 10 : 16) {
            if let icon {
                Lucide(icon).frame(width: 32, height: 32).shadSurface(Shad.muted, radius: Shad.Radius.sm)
            }
            VStack(alignment: .leading, spacing: 4) {
                Text(title).font(Shad.sm.weight(.medium))
                if !text.isEmpty { Text(text).font(Shad.sm).foregroundStyle(Shad.onMuted) }
            }
            Spacer(minLength: 0)
            actions
        }
        .foregroundStyle(Shad.foreground)
        .padding(.horizontal, 16)
        .padding(.vertical, small ? 12 : 16)
        .shadSurface(
            variant == .muted ? Shad.muted.opacity(0.5) : .clear, radius: Shad.Radius.md,
            border: variant == .outline ? Shad.border : nil)
    }
}

struct ShadTabs: View {
    let tabs: [String]
    @Binding var value: String
    /// A line under the chosen tab in place of the filled list.
    var line = false
    @Namespace private var space

    var body: some View {
        HStack(spacing: line ? 4 : 0) {
            ForEach(tabs, id: \.self) { tab in
                let on = tab == value
                Button { withAnimation(Shad.change) { value = tab } } label: {
                    Text(tab)
                        .font(Shad.sm.weight(.medium))
                        .foregroundStyle(on ? Shad.foreground : Shad.foreground.opacity(0.6))
                        .padding(.horizontal, 8)
                        .frame(maxWidth: line ? nil : .infinity)
                        .frame(height: line ? 36 : 30)
                        .background {
                            if on && !line {
                                Color.clear
                                    .shadSurface(
                                        Shad.tone(0xffffff, 0xffffff, dark: 0.045), radius: Shad.Radius.md,
                                        border: Shad.tone(0xffffff, 0xffffff, light: 0, dark: 0.15), shadow: .sm)
                                    .matchedGeometryEffect(id: "on", in: space)
                            }
                        }
                        .overlay(alignment: .bottom) {
                            if on && line {
                                Shad.foreground.frame(height: 2).matchedGeometryEffect(id: "on", in: space)
                            }
                        }
                        .contentShape(Rectangle())
                }
                .buttonStyle(.shadPlain)
                .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
            }
        }
        .padding(line ? 0 : 3)
        .background { if !line { RoundedRectangle(soft: Shad.Radius.lg).fill(Shad.muted) } }
        .accessibilityElement(children: .contain)
    }
}

/// Questions that open one answer at a time.
struct ShadAccordion: View {
    let parts: [(title: String, text: String)]
    @State var open: Int?

    var body: some View {
        VStack(spacing: 0) {
            ForEach(Array(parts.enumerated()), id: \.offset) { i, part in
                if i > 0 { ShadSeparator() }
                Part(title: part.title, text: part.text, open: open == i) {
                    withAnimation(Shad.turn) { open = open == i ? nil : i }
                }
            }
        }
    }

    private struct Part: View {
        let title: String
        let text: String
        let open: Bool
        let press: () -> Void
        @State private var over = false

        var body: some View {
            VStack(alignment: .leading, spacing: 0) {
                Button(action: press) {
                    HStack {
                        Text(title).font(Shad.sm.weight(.medium)).underline(over)
                        Spacer()
                        Lucide("chevron-down").foregroundStyle(Shad.onMuted).rotationEffect(.degrees(open ? 180 : 0))
                    }
                    .padding(.vertical, 16)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.shadPlain)
                .onHover { over = $0 }
                .accessibilityValue(open ? "Open" : "Closed")
                if open {
                    Text(text)
                        .font(Shad.sm)
                        .fixedSize(horizontal: false, vertical: true)
                        .padding(.bottom, 16)
                        .transition(.opacity)
                }
            }
            .foregroundStyle(Shad.foreground)
            .clipped()
        }
    }
}

struct ShadSlider: View {
    @Binding var value: Double
    var range: ClosedRange<Double> = 0...100
    var step: Double = 1
    var name = ""
    @State private var over = false
    @State private var held = false
    @FocusState private var focused: Bool

    var body: some View {
        GeometryReader { space in
            let way = space.size.width - 16
            let part = (value - range.lowerBound) / (range.upperBound - range.lowerBound)
            ZStack(alignment: .leading) {
                Capsule().fill(Shad.muted).frame(height: 6)
                Capsule().fill(Shad.primary).frame(width: 8 + way * part, height: 6)
                Circle().fill(.white)
                    .overlay { Circle().strokeBorder(Shad.primary) }
                    .shadow(.sm)
                    .background {
                        Circle().fill(Shad.ring.opacity(0.5)).padding(-4).opacity(over || held || focused ? 1 : 0)
                    }
                    .frame(width: 16, height: 16)
                    .offset(x: way * part)
                    .onHover { over = $0 }
            }
            .frame(maxHeight: .infinity)
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { drag in
                        held = true
                        set(range.lowerBound + (drag.location.x - 8) / way * (range.upperBound - range.lowerBound))
                    }
                    .onEnded { _ in held = false })
        }
        .frame(height: 16)
        .animation(Shad.change, value: over || held)
        .focusable()
        .focused($focused)
        .focusEffectDisabled()
        .onMoveCommand { way in
            if way == .left || way == .down { set(value - step) }
            if way == .right || way == .up { set(value + step) }
        }
        .accessibilityRepresentation { Slider(value: $value, in: range, step: step) { Text(name) } }
    }

    private func set(_ new: Double) {
        value = min(max((new / step).rounded() * step, range.lowerBound), range.upperBound)
    }
}

struct ShadProgress: View {
    /// From 0 to 1.
    let value: Double

    var body: some View {
        GeometryReader { space in
            Shad.primary.frame(width: space.size.width * min(max(value, 0), 1))
        }
        .frame(height: 8)
        .background(Shad.primary.opacity(0.2))
        .clipShape(.capsule)
        .animation(Shad.change, value: value)
        .accessibilityElement()
        .accessibilityValue(Text(value, format: .percent.precision(.fractionLength(0))))
    }
}

struct ShadAvatar: View {
    let letters: String
    var image: Image?
    var size: CGFloat = 32

    var body: some View {
        ZStack {
            Shad.muted
            if let image {
                image.resizable().scaledToFill()
            } else {
                Text(letters).font(size < 32 ? Shad.xs : Shad.sm).foregroundStyle(Shad.onMuted)
            }
        }
        .frame(width: size, height: size)
        .clipShape(.circle)
    }

    struct Stack: View {
        let letters: [String]

        var body: some View {
            HStack(spacing: -8) {
                ForEach(letters, id: \.self) { name in
                    ShadAvatar(letters: name).background { Circle().fill(Shad.background).padding(-2) }
                }
            }
        }
    }
}

struct ShadBreadcrumb: View {
    let parts: [(title: String, run: () -> Void)]

    var body: some View {
        HStack(spacing: 10) {
            ForEach(Array(parts.enumerated()), id: \.offset) { i, part in
                if i > 0 { Lucide("chevron-right", size: 14).foregroundStyle(Shad.onMuted) }
                if i == parts.count - 1 {
                    Text(part.title).foregroundStyle(Shad.foreground)
                } else {
                    Crumb(title: part.title, run: part.run)
                }
            }
        }
        .font(Shad.sm)
    }

    private struct Crumb: View {
        let title: String
        let run: () -> Void
        @State private var over = false

        var body: some View {
            Button(title, action: run)
                .buttonStyle(.shadPlain)
                .foregroundStyle(over ? Shad.foreground : Shad.onMuted)
                .animation(Shad.change, value: over)
                .onHover { over = $0 }
        }
    }
}

struct ShadTable: View {
    let head: [String]
    let rows: [[String]]
    @State private var over: Int?

    var body: some View {
        VStack(spacing: 0) {
            line(head).font(Shad.sm.weight(.medium)).frame(height: 40)
            ForEach(Array(rows.enumerated()), id: \.offset) { i, row in
                ShadSeparator()
                line(row)
                    .font(Shad.sm)
                    .padding(.vertical, 8)
                    .background(over == i ? Shad.muted.opacity(0.5) : .clear)
                    .contentShape(Rectangle())
                    .onHover { if $0 { over = i } else if over == i { over = nil } }
            }
        }
        .foregroundStyle(Shad.foreground)
        .animation(Shad.change, value: over)
    }

    private func line(_ cells: [String]) -> some View {
        HStack(spacing: 0) {
            ForEach(Array(cells.enumerated()), id: \.offset) { i, cell in
                Text(cell)
                    .lineLimit(1)
                    .padding(.horizontal, 8)
                    .frame(maxWidth: .infinity, alignment: i > 0 && i == cells.count - 1 ? .trailing : .leading)
            }
        }
        .accessibilityElement(children: .combine)
    }
}

struct ShadPagination: View {
    let count: Int
    @Binding var page: Int

    var body: some View {
        HStack(spacing: 4) {
            Button { page -= 1 } label: {
                Lucide("chevron-left")
                Text("Previous")
            }
            .buttonStyle(.shad(.ghost))
            .disabled(page <= 1)
            ForEach(1...max(count, 1), id: \.self) { n in
                Button("\(n)") { page = n }.buttonStyle(.shad(n == page ? .outline : .ghost, .icon))
            }
            Button { page += 1 } label: {
                Text("Next")
                Lucide("chevron-right")
            }
            .buttonStyle(.shad(.ghost))
            .disabled(page >= count)
        }
    }
}

/// Details that show while the pointer rests on something.
struct ShadHoverCard<Trigger: View, Content: View>: View {
    @ViewBuilder var trigger: Trigger
    @ViewBuilder var content: Content
    @Environment(Popups.self) private var popups
    @State private var frame = CGRect.zero
    @State private var wait: Task<Void, Never>?

    var body: some View {
        trigger
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { frame = $0 }
            .onHover { inside in
                wait?.cancel()
                wait = Task {
                    try? await Task.sleep(for: .seconds(inside ? 0.5 : 0.15))
                    guard !Task.isCancelled else { return }
                    if inside {
                        popups.open(Popups.Panel(anchor: frame, width: 256, passive: true, content: AnyView(content)))
                    } else {
                        popups.closePanel()
                    }
                }
            }
    }
}
