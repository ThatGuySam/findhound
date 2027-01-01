import SwiftUI

// MARK: Button

struct ShadButtonStyle: ButtonStyle {
    enum Variant: String, CaseIterable { case primary, destructive, outline, secondary, ghost, link }
    enum Size: String, CaseIterable {
        case xs, sm, md, lg, iconXs, iconSm, icon, iconLg

        var height: CGFloat {
            switch self {
            case .xs, .iconXs: 24
            case .sm, .iconSm: 32
            case .md, .icon: 36
            case .lg, .iconLg: 40
            }
        }
        var padding: CGFloat? {
            switch self {
            case .xs: 8
            case .sm: 12
            case .md: 16
            case .lg: 24
            default: nil
            }
        }
        var gap: CGFloat { self == .xs ? 4 : self == .sm ? 6 : 8 }
    }

    var variant = Variant.primary
    var size = Size.md
    /// Muted text that turns to the normal color under the pointer.
    var quiet = false
    /// On a row that is already in the hover color.
    var raised = false
    /// Shown as under the pointer, such as while its menu is open.
    var on = false
    var shape = AnyShape(RoundedRectangle(soft: Shad.Radius.md))

    func makeBody(configuration: Configuration) -> some View {
        Face(style: self, configuration: configuration)
    }

    private struct Face: View {
        let style: ShadButtonStyle
        let configuration: Configuration
        @State private var over = false
        @Environment(\.isEnabled) private var enabled
        @Environment(\.isFocused) private var focused

        private var lit: Bool { over || style.on }

        var body: some View {
            HStack(spacing: style.size.gap) { configuration.label }
                .font(style.size == .xs ? Shad.xs.weight(.medium) : Shad.sm.weight(.medium))
                .underline(style.variant == .link && over)
                .lineLimit(1)
                .foregroundStyle(text)
                .padding(.horizontal, style.size.padding ?? 0)
                .frame(width: style.size.padding == nil ? style.size.height : nil, height: style.size.height)
                .background {
                    style.shape.fill(fill)
                        .overlay {
                            if style.variant == .outline { style.shape.stroke(border).padding(0.5) }
                        }
                        .compositingGroup()
                        .shadow(style.variant == .outline ? .xs : nil)
                }
                .shadRing(focused, radius: Shad.Radius.md)
                .contentShape(style.shape)
                .opacity(enabled ? 1 : 0.5)
                .animation(Shad.change, value: lit)
                .onHover { over = $0 && enabled }
                .focusEffectDisabled()
        }

        private var border: Color { Shad.tone(0xe5e5e5, 0xffffff, dark: 0.15) }

        private var text: Color {
            switch style.variant {
            case .primary: Shad.onPrimary
            case .destructive: .white
            case .secondary: Shad.onSecondary
            case .link: Shad.primary
            case .outline, .ghost: style.quiet && !lit ? Shad.onMuted : Shad.foreground
            }
        }

        private var fill: Color {
            switch style.variant {
            case .primary: Shad.primary.opacity(lit ? 0.9 : 1)
            case .destructive:
                lit ? Shad.tone(0xe7000b, 0xff6467, light: 0.9, dark: 0.54)
                    : Shad.tone(0xe7000b, 0xff6467, dark: 0.6)
            case .outline: lit ? Shad.fieldHover : Shad.tone(0xffffff, 0xffffff, dark: 0.045)
            case .secondary: Shad.secondary.opacity(lit ? 0.8 : 1)
            case .ghost: lit ? (style.raised ? Shad.raised : Shad.ghostHover) : .clear
            case .link: .clear
            }
        }
    }
}

extension ButtonStyle where Self == ShadButtonStyle {
    static func shad(
        _ variant: ShadButtonStyle.Variant = .primary, _ size: ShadButtonStyle.Size = .md,
        quiet: Bool = false, raised: Bool = false, on: Bool = false
    ) -> ShadButtonStyle {
        ShadButtonStyle(variant: variant, size: size, quiet: quiet, raised: raised, on: on)
    }
}

/// Which corners stay round when controls touch.
func shadJoined(_ i: Int, of count: Int, radius: CGFloat = Shad.Radius.md) -> UnevenRoundedRectangle {
    let (first, last) = (i == 0 ? radius : 0, i == count - 1 ? radius : 0)
    return UnevenRoundedRectangle(
        topLeadingRadius: first, bottomLeadingRadius: first, bottomTrailingRadius: last,
        topTrailingRadius: last, style: .continuous)
}

// MARK: Badge and keys

struct ShadBadge<Icon: View>: View {
    enum Variant: String, CaseIterable { case primary, secondary, destructive, outline, ghost, link }
    let text: String
    var variant = Variant.primary
    /// The text color, where the variant's own does not say enough.
    var tint: Color?
    /// On something that already has the badge's color.
    var raised = false
    var height: CGFloat = 22
    @ViewBuilder var icon: Icon
    @State private var over = false

    var body: some View {
        HStack(spacing: 4) {
            icon
            Text(text).underline(variant == .link && over)
        }
        .font(Shad.xs.weight(.medium))
        .foregroundStyle(tint ?? color)
        .padding(.horizontal, 8)
        .frame(height: height)
        .background(fill, in: .capsule)
        // A continuous capsule draws short straight lines beside its round ends.
        .overlay { if variant == .outline { Capsule(style: .circular).strokeBorder(Shad.border) } }
        .onHover { over = $0 }
        .fixedSize()
    }

    private var color: Color {
        switch variant {
        case .primary: Shad.onPrimary
        case .secondary: Shad.onSecondary
        case .destructive: .white
        case .outline, .ghost: Shad.foreground
        case .link: Shad.primary
        }
    }
    private var fill: Color {
        switch variant {
        case .primary: Shad.primary
        case .secondary: raised ? Shad.raised : Shad.secondary
        case .destructive: Shad.tone(0xe7000b, 0xff6467, dark: 0.6)
        case .ghost: over ? Shad.accent : .clear
        case .outline, .link: .clear
        }
    }
}

extension ShadBadge where Icon == EmptyView {
    init(_ text: String, _ variant: Variant = .primary) {
        self.init(text: text, variant: variant) { EmptyView() }
    }
}

struct ShadKbd: View {
    let key: String
    init(_ key: String) { self.key = key }

    var body: some View {
        Text(key)
            .font(Shad.xs.weight(.medium))
            .foregroundStyle(Shad.onMuted)
            .padding(.horizontal, 4)
            .frame(minWidth: 20)
            .frame(height: 20)
            .background(Shad.muted, in: .soft(Shad.Radius.sm))
            .accessibilityHidden(true)
    }
}

// MARK: Switch, checkbox, radio

struct ShadSwitch: View {
    @Binding var on: Bool
    var small = false
    var name = ""
    @FocusState private var focused: Bool
    @Environment(\.isEnabled) private var enabled

    var body: some View {
        let (width, height, thumb): (CGFloat, CGFloat, CGFloat) = small ? (24, 14, 12) : (32, 18.4, 16)
        Button { on.toggle() } label: {
            Capsule()
                .fill(on ? Shad.primary : Shad.tone(0xe5e5e5, 0xffffff, dark: 0.12))
                .shadow(.xs)
                .overlay(alignment: .leading) {
                    Circle()
                        .fill(on ? Shad.tone(0xffffff, 0x171717) : Shad.tone(0xffffff, 0xfafafa))
                        .frame(width: thumb, height: thumb)
                        .offset(x: on ? width - thumb - 1 : 1)
                }
                .frame(width: width, height: height)
                .shadRing(focused, radius: height / 2)
                .contentShape(Rectangle())
        }
        .buttonStyle(.shadPlain)
        .focused($focused)
        .focusEffectDisabled()
        .opacity(enabled ? 1 : 0.5)
        .animation(Shad.change, value: on)
        .accessibilityRepresentation { Toggle(name, isOn: $on) }
    }
}

/// Draws only its label, without the dimming that the plain style adds.
struct ShadPlainStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View { configuration.label }
}
extension ButtonStyle where Self == ShadPlainStyle {
    static var shadPlain: ShadPlainStyle { ShadPlainStyle() }
}

struct ShadCheckbox: View {
    @Binding var on: Bool
    var name = ""
    var invalid = false
    @FocusState private var focused: Bool
    @Environment(\.isEnabled) private var enabled

    var body: some View {
        Button { on.toggle() } label: {
            ZStack {
                if on { Lucide("check", size: 14).foregroundStyle(Shad.onPrimary) }
            }
            .frame(width: 16, height: 16)
            .shadSurface(on ? Shad.primary : Shad.field, radius: 4, border: on ? Shad.primary : Shad.input, shadow: .xs)
            .shadRing(focused, radius: 4, invalid: invalid)
        }
        .buttonStyle(.shadPlain)
        .focused($focused)
        .focusEffectDisabled()
        .opacity(enabled ? 1 : 0.5)
        .accessibilityRepresentation { Toggle(name, isOn: $on) }
    }
}

struct ShadRadioGroup: View {
    let options: [String]
    @Binding var value: String

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            ForEach(options, id: \.self) { option in
                Button { value = option } label: {
                    HStack(spacing: 12) {
                        Circle().fill(Shad.field)
                            .overlay { Circle().strokeBorder(Shad.input) }
                            .overlay {
                                if value == option { Circle().fill(Shad.primary).frame(width: 8, height: 8) }
                            }
                            .shadow(.xs)
                            .frame(width: 16, height: 16)
                        Text(option).font(Shad.sm.weight(.medium)).foregroundStyle(Shad.foreground)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.shadPlain)
                .accessibilityAddTraits(value == option ? .isSelected : [])
            }
        }
    }
}

// MARK: Toggle

struct ShadToggleStyle: ButtonStyle {
    let on: Bool
    var outline = false
    var size = ShadButtonStyle.Size.md
    var shape = AnyShape(RoundedRectangle(soft: Shad.Radius.md))

    func makeBody(configuration: Configuration) -> some View { Face(style: self, configuration: configuration) }

    private struct Face: View {
        let style: ShadToggleStyle
        let configuration: Configuration
        @State private var over = false
        @Environment(\.isFocused) private var focused

        var body: some View {
            HStack(spacing: 8) { configuration.label }
                .font(Shad.sm.weight(.medium))
                .foregroundStyle(style.on ? Shad.onAccent : over && !style.outline ? Shad.onMuted : Shad.foreground)
                .padding(.horizontal, style.size == .sm ? 6 : style.size == .lg ? 10 : 8)
                .frame(minWidth: style.size.height)
                .frame(height: style.size.height)
                .background(style.on || over ? Shad.accent : .clear, in: style.shape)
                .overlay { if style.outline { style.shape.stroke(Shad.input).padding(0.5) } }
                .shadRing(focused, radius: Shad.Radius.md)
                .contentShape(Rectangle())
                .animation(Shad.change, value: over)
                .onHover { over = $0 }
                .focusEffectDisabled()
        }
    }
}

struct ShadToggleGroup: View {
    let options: [String]
    @Binding var value: String
    var size = ShadButtonStyle.Size.md
    var name = ""

    var body: some View {
        // The borders lie on top of each other, so there is one line between two items.
        HStack(spacing: -1) {
            ForEach(Array(options.enumerated()), id: \.element) { i, option in
                Button { value = option } label: { Text(option).padding(.horizontal, 6) }
                    .buttonStyle(
                        ShadToggleStyle(
                            on: value == option, outline: true, size: size,
                            shape: AnyShape(shadJoined(i, of: options.count))))
                    .accessibilityAddTraits(value == option ? .isSelected : [])
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(name)
    }
}

// MARK: Select

/// A button that shows the chosen value and opens the list of all values.
struct ShadSelect: View {
    struct Option {
        let name: String
        var image: Image?
        /// Asks for something else, so it comes after a separator and is never chosen.
        var asks = false
    }

    let options: [Option]
    let value: String
    var placeholder = "Select"
    var size = ShadButtonStyle.Size.md
    var width: CGFloat?
    var name = ""
    let pick: (String) -> Void
    @Environment(Popups.self) private var popups
    @State private var frame = CGRect.zero
    @State private var over = false
    @FocusState private var focused: Bool
    @Environment(\.isEnabled) private var enabled

    var body: some View {
        let chosen = options.first { $0.name == value }
        Button(action: open) {
            HStack(spacing: 8) {
                chosen?.image
                Text(chosen?.name ?? placeholder)
                    .foregroundStyle(chosen == nil ? Shad.onMuted : Shad.foreground)
                    .lineLimit(1)
                if width != nil { Spacer(minLength: 0) }
                Lucide("chevron-down").opacity(0.5)
            }
            .font(Shad.sm)
            .foregroundStyle(Shad.foreground)
            .padding(.horizontal, 12)
            .frame(width: width, height: size.height)
            .shadSurface(
                over ? Shad.tone(0xffffff, 0xffffff, light: 0, dark: 0.075) : Shad.field,
                radius: Shad.Radius.md, border: Shad.input, shadow: .xs)
            .shadRing(focused, radius: Shad.Radius.md)
            .contentShape(Rectangle())
        }
        .buttonStyle(.shadPlain)
        .focused($focused)
        .focusEffectDisabled()
        .onHover { over = $0 }
        .opacity(enabled ? 1 : 0.5)
        .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { frame = $0 }
        .accessibilityLabel(name)
        .accessibilityValue(value)
    }

    private func open() {
        var entries: [ShadMenu.Entry] = options.filter { !$0.asks }.map { option in
            .item(option.name, image: option.image, checked: option.name == value) { pick(option.name) }
        }
        let asks = options.filter(\.asks)
        if !asks.isEmpty { entries.append(.separator) }
        entries += asks.map { option in .item(option.name, image: option.image) { pick(option.name) } }
        popups.open(ShadMenu(entries: entries, anchor: frame, width: frame.width, select: true))
    }
}

// MARK: Text fields

/// The shell all text fields share. `focused` comes from the field inside.
struct ShadInputShell: ViewModifier {
    let focused: Bool
    var invalid = false
    @Environment(\.isEnabled) private var enabled

    func body(content: Content) -> some View {
        content
            .textFieldStyle(.plain)
            .font(Shad.sm)
            .foregroundStyle(Shad.foreground)
            .shadSurface(Shad.field, radius: Shad.Radius.md, border: Shad.input, shadow: .xs)
            .shadRing(focused, radius: Shad.Radius.md, invalid: invalid)
            .opacity(enabled ? 1 : 0.5)
    }
}

struct ShadInput: View {
    let prompt: String
    @Binding var text: String
    var invalid = false
    var secure = false
    @FocusState private var focused: Bool

    var body: some View {
        Group {
            let hint = Text(prompt).foregroundStyle(Shad.onMuted)
            if secure {
                SecureField("", text: $text, prompt: hint)
            } else {
                TextField("", text: $text, prompt: hint)
            }
        }
        .focused($focused)
        .padding(.horizontal, 12)
        .frame(height: 36)
        .modifier(ShadInputShell(focused: focused, invalid: invalid))
        .accessibilityLabel(prompt)
    }
}

/// An input with something before or after the text, all inside one border.
struct ShadInputGroup<Before: View, After: View>: View {
    let prompt: String
    @Binding var text: String
    @ViewBuilder var before: Before
    @ViewBuilder var after: After
    @FocusState private var focused: Bool

    var body: some View {
        HStack(spacing: 8) {
            before.foregroundStyle(Shad.onMuted)
            TextField("", text: $text, prompt: Text(prompt).foregroundStyle(Shad.onMuted))
                .focused($focused)
            after.foregroundStyle(Shad.onMuted)
        }
        .padding(.horizontal, 12)
        .frame(height: 36)
        .modifier(ShadInputShell(focused: focused))
    }
}

struct ShadTextarea: View {
    let prompt: String
    @Binding var text: String
    @FocusState private var focused: Bool

    var body: some View {
        // It grows with its text.
        TextField("", text: $text, prompt: Text(prompt).foregroundStyle(Shad.onMuted), axis: .vertical)
            .focused($focused)
            .padding(.horizontal, 12)
            .padding(.vertical, 8)
            .frame(maxWidth: .infinity, minHeight: 64, alignment: .topLeading)
            .modifier(ShadInputShell(focused: focused))
    }
}

// MARK: Field, card, empty

/// A label with its description on the left and the control on the right.
struct ShadField<Label: View, Control: View>: View {
    @ViewBuilder var label: Label
    @ViewBuilder var control: Control

    var body: some View {
        HStack(spacing: 12) {
            label.font(Shad.sm.weight(.medium)).foregroundStyle(Shad.foreground)
            Spacer(minLength: 0)
            control
        }
    }
}

struct ShadCard<Content: View>: View {
    var padding: CGFloat = 24
    var spacing: CGFloat = 24
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: spacing) { content }
            .padding(padding)
            .frame(maxWidth: .infinity, alignment: .leading)
            .foregroundStyle(Shad.foreground)
            .shadSurface(Shad.card, radius: Shad.Radius.xl, shadow: .sm)
    }
}

struct ShadEmpty<Action: View>: View {
    let icon: String
    let title: String
    var text = ""
    @ViewBuilder var action: Action

    var body: some View {
        VStack(spacing: 24) {
            VStack(spacing: 8) {
                Lucide(icon, size: 24)
                    .frame(width: 40, height: 40)
                    .background(Shad.muted, in: .soft(Shad.Radius.lg))
                    .padding(.bottom, 8)
                Text(title).font(Shad.lg.weight(.medium)).tracking(-0.45)
                if !text.isEmpty {
                    Text(text)
                        .font(Shad.sm)
                        .lineSpacing(5)
                        .foregroundStyle(Shad.onMuted)
                        .multilineTextAlignment(.center)
                }
            }
            .frame(maxWidth: 384)
            action
        }
        .foregroundStyle(Shad.foreground)
        .padding(24)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

// MARK: Waiting

struct ShadPulse: ViewModifier {
    @State private var dim = false
    @Environment(\.accessibilityReduceMotion) private var still

    func body(content: Content) -> some View {
        content
            .opacity(dim ? 0.5 : 1)
            .onAppear {
                guard !still else { return }
                withAnimation(.timingCurve(0.4, 0, 0.6, 1, duration: 1).repeatForever()) { dim = true }
            }
            .accessibilityHidden(true)
    }
}

struct ShadSkeleton: View {
    var width: CGFloat?
    var height: CGFloat = 16
    var radius = Shad.Radius.md

    var body: some View {
        RoundedRectangle(soft: min(radius, height / 2)).fill(Shad.accent)
            .frame(width: width, height: height)
            .modifier(ShadPulse())
    }
}

struct ShadSpinner: View {
    var size: CGFloat = 16
    @State private var turned = false
    @Environment(\.accessibilityReduceMotion) private var still

    var body: some View {
        Lucide("loader-circle", size: size)
            .rotationEffect(.degrees(turned ? 360 : 0))
            .onAppear {
                guard !still else { return }
                withAnimation(.linear(duration: 1).repeatForever(autoreverses: false)) { turned = true }
            }
            .accessibilityElement()
            .accessibilityLabel("Loading")
    }
}
