import AppKit
import SwiftUI

/// What a menu shows and where it opens. The anchor is in the window, from its top left.
struct ShadMenu {
    struct Entry {
        enum Kind { case item, label, separator }
        var kind = Kind.item
        var title = ""
        var icon: String?
        var image: Image?
        var shortcut = ""
        /// Nil for items that can't be checked.
        var checked: Bool?
        var destructive = false
        var enabled = true
        var children: [Entry] = []
        var run: () -> Void = {}

        static let separator = Entry(kind: .separator)
        static func label(_ title: String) -> Entry { Entry(kind: .label, title: title) }
        static func item(
            _ title: String, icon: String? = nil, image: Image? = nil, shortcut: String = "",
            checked: Bool? = nil, destructive: Bool = false, children: [Entry] = [],
            run: @escaping () -> Void = {}
        ) -> Entry {
            Entry(
                title: title, icon: icon, image: image, shortcut: shortcut, checked: checked,
                destructive: destructive, children: children, run: run)
        }

        var usable: Bool { kind == .item && enabled }
    }

    var entries: [Entry]
    var anchor: CGRect
    var side = VerticalEdge.bottom
    var align = HorizontalAlignment.leading
    var width: CGFloat = 0
    /// A select marks its value on the right, a menu on the left.
    var select = false
}

/// Everything that floats above one window, but not tooltips, which are Labels: menus, popovers, dialogs, sheets
/// and toasts. A view inside `shadPopups()` finds it in its environment.
@MainActor @Observable final class Popups {
    struct Panel {
        let anchor: CGRect
        var padding: CGFloat = 16
        var width: CGFloat? = 288
        /// Hover cards stay out of the way and close by themselves.
        var passive = false
        var align = HorizontalAlignment.center
        let content: AnyView
    }
    struct Dialog {
        /// An alert waits for one of its buttons.
        var alert = false
        var plain = false
        let content: AnyView
    }
    struct Sheet {
        let edge: Edge
        let content: AnyView
    }
    struct Toast: Identifiable {
        let id = UUID()
        let title: String
        var text = ""
        var icon: String?
        var action: (label: String, run: () -> Void)?
    }

    private(set) var menu: ShadMenu?
    /// The row the pointer or the keys are on, and the same in the open submenu.
    var picked: Int?
    var pickedChild: Int?
    var child: Int?
    private(set) var panel: Panel?
    private(set) var dialog: Dialog?
    private(set) var sheet: Sheet?
    private(set) var toasts: [Toast] = []
    var toastsHeld = false

    @ObservationIgnored weak var window: NSWindow?
    @ObservationIgnored private var typed = ""
    @ObservationIgnored private var typedAt: TimeInterval = 0

    private static var all: [Weak] = []
    private struct Weak { weak var popups: Popups? }

    init() {
        Self.all.removeAll { $0.popups == nil }
        Self.all.append(Weak(popups: self))
    }

    static func of(_ window: NSWindow?) -> Popups? {
        guard let window else { return nil }
        return all.lazy.compactMap(\.popups).first { $0.window === window }
    }

    // MARK: Menus

    func open(_ menu: ShadMenu) {
        child = nil
        pickedChild = nil
        picked = menu.entries.firstIndex { $0.checked == true }
        withAnimation(Shad.pop) { self.menu = menu }
    }

    func closeMenu() {
        withAnimation(Shad.pop) { menu = nil }
        (picked, pickedChild, child) = (nil, nil, nil)
    }

    func choose(_ entry: ShadMenu.Entry) {
        guard entry.usable, entry.children.isEmpty else { return }
        closeMenu()
        entry.run()
    }

    // MARK: Panels

    func open(_ panel: Panel) {
        withAnimation(Shad.pop) { self.panel = panel }
    }
    func closePanel() { withAnimation(Shad.pop) { panel = nil } }

    func open(_ dialog: Dialog) {
        withAnimation(Shad.dialog) { self.dialog = dialog }
    }
    func closeDialog() { withAnimation(Shad.dialog) { dialog = nil } }

    func open(_ sheet: Sheet) {
        withAnimation(Shad.sheetIn) { self.sheet = sheet }
    }
    func closeSheet() { withAnimation(Shad.sheetOut) { sheet = nil } }

    func toast(_ toast: Toast) {
        withAnimation(Shad.dialog) { toasts.append(toast) }
        expire(toast.id)
    }
    func dismiss(_ id: UUID) { withAnimation(Shad.dialog) { toasts.removeAll { $0.id == id } } }

    private func expire(_ id: UUID) {
        DispatchQueue.main.asyncAfter(deadline: .now() + 4) {
            MainActor.assumeIsolated {
                // Nothing leaves while someone points at it.
                if self.toastsHeld { self.expire(id) } else { self.dismiss(id) }
            }
        }
    }

    // MARK: Keys

    /// Whether the key was for something that floats, so nothing else should get it.
    func handle(_ event: NSEvent) -> Bool {
        let escape = event.keyCode == 53
        guard let menu else {
            guard escape else { return false }
            if let panel, !panel.passive { closePanel() }
            else if dialog != nil { closeDialog() }
            else if sheet != nil { closeSheet() }
            else { return false }
            return true
        }
        let inside = child.flatMap { menu.entries.indices.contains($0) ? menu.entries[$0].children : nil }
        let list = inside ?? menu.entries
        let at = inside == nil ? picked : pickedChild
        switch event.keyCode {
        case 53: closeMenu()
        case 125: go(list, from: at, by: 1)
        case 126: go(list, from: at, by: -1)
        case 115, 116: go(list, from: nil, by: 1)
        case 119, 121: go(list, from: nil, by: -1)
        case 124:
            if inside == nil, let at, !list[at].children.isEmpty {
                child = at
                go(list[at].children, from: nil, by: 1)
            }
        case 123: (child, pickedChild) = (nil, nil)
        case 36, 49, 76:
            guard let at, list.indices.contains(at) else { break }
            if list[at].children.isEmpty {
                choose(list[at])
            } else {
                child = at
                go(list[at].children, from: nil, by: 1)
            }
        default:
            // A command closes the menu and then does what it does, unless it opens one.
            if event.modifierFlags.contains(.command) {
                closeMenu()
                return ["k", "y"].contains(event.charactersIgnoringModifiers?.lowercased())
            }
            jump(list, to: event)
        }
        return true
    }

    private func set(_ row: Int?) { if child == nil { picked = row } else { pickedChild = row } }

    private func go(_ list: [ShadMenu.Entry], from: Int?, by step: Int) {
        let rows = list.indices.filter { list[$0].usable }
        guard let last = rows.last else { return }
        guard let from, let i = rows.firstIndex(of: from) else { return set(step > 0 ? rows[0] : last) }
        set(rows[(i + step + rows.count) % rows.count])
    }

    /// A shortcut runs its item. Other letters move to the item that starts with them.
    private func jump(_ list: [ShadMenu.Entry], to event: NSEvent) {
        guard let key = event.charactersIgnoringModifiers?.lowercased(), !key.isEmpty else { return }
        if let entry = list.first(where: { $0.usable && $0.shortcut.lowercased() == key }) {
            return choose(entry)
        }
        typed = event.timestamp - typedAt < 1 ? typed + key : key
        typedAt = event.timestamp
        if let i = list.firstIndex(where: { $0.usable && $0.title.lowercased().hasPrefix(typed) }) { set(i) }
    }
}

// MARK: Placing

/// Puts its first view beside the anchor and inside the window, and a second one, the
/// arrow of a tooltip, between both.
struct Beside: SwiftUI.Layout {
    let anchor: CGRect
    var side = VerticalEdge.bottom
    var align = HorizontalAlignment.center
    var gap: CGFloat = 4

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        proposal.replacingUnspecifiedDimensions()
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard let first = subviews.first else { return }
        let room = ProposedViewSize(width: bounds.width - 16, height: nil)
        let size = first.sizeThatFits(room)
        var x = anchor.minX
        if align == .center { x = anchor.midX - size.width / 2 }
        if align == .trailing { x = anchor.maxX - size.width }
        x = max(8, min(x, bounds.width - size.width - 8))
        let below = anchor.maxY + gap
        let above = anchor.minY - gap - size.height
        var y = side == .bottom ? below : above
        // The other side, if there is more room.
        if side == .bottom, below + size.height > bounds.height - 8, above >= 8 { y = above }
        if side == .top, above < 8 { y = below }
        y = max(8, min(y, bounds.height - size.height - 8))
        first.place(
            at: CGPoint(x: bounds.minX + x, y: bounds.minY + y), anchor: .topLeading,
            proposal: ProposedViewSize(size))
        if subviews.count > 1 {
            let edge = y < anchor.minY ? y + size.height : y
            subviews[1].place(
                at: CGPoint(x: bounds.minX + anchor.midX, y: bounds.minY + edge), anchor: .center,
                proposal: .unspecified)
        }
    }
}

/// How a popup comes and goes: fade, 95% and 8 points from the side of its trigger.
private struct Pop: ViewModifier {
    let hidden: Bool
    var slide: CGFloat = 0
    var scale: CGFloat = 0.95
    var from = UnitPoint.top
    @Environment(\.accessibilityReduceMotion) private var still

    func body(content: Content) -> some View {
        content
            .scaleEffect(hidden && !still ? scale : 1, anchor: from)
            .offset(y: hidden && !still ? slide : 0)
            .opacity(hidden ? 0 : 1)
    }
}

extension AnyTransition {
    static func shadPop(below: Bool, slides: Bool = true) -> AnyTransition {
        let from: UnitPoint = below ? .top : .bottom
        return .asymmetric(
            insertion: .modifier(
                active: Pop(hidden: true, slide: slides ? (below ? -8 : 8) : 0, from: from),
                identity: Pop(hidden: false, from: from)),
            removal: .modifier(active: Pop(hidden: true, from: from), identity: Pop(hidden: false, from: from)))
    }
    static var shadZoom: AnyTransition {
        .modifier(active: Pop(hidden: true, from: .center), identity: Pop(hidden: false, from: .center))
    }
}

// MARK: Tooltip

struct ShadTooltip: View {
    let text: String

    var body: some View {
        Text(text)
            .font(Shad.xs)
            .foregroundStyle(Shad.background)
            .fixedSize()
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
            .background(Shad.foreground, in: .soft(Shad.Radius.md))
    }

    /// Its middle lies on the edge of the label.
    struct Arrow: View {
        let below: Bool

        var body: some View {
            RoundedRectangle(soft: 2).fill(Shad.foreground)
                .frame(width: 10, height: 10)
                .rotationEffect(.degrees(45))
                .offset(y: below ? 2 : -2)
        }
    }
}

// MARK: The layer

private struct WindowReader: NSViewRepresentable {
    let popups: Popups
    final class Probe: NSView {
        var popups: Popups?
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if let window { popups?.window = window }
        }
        override func hitTest(_ point: NSPoint) -> NSView? { nil }
    }
    func makeNSView(context: Context) -> Probe {
        let probe = Probe()
        probe.popups = popups
        return probe
    }
    func updateNSView(_ view: Probe, context: Context) {}
}

extension View {
    /// Lets popups open above this view. It should fill the window.
    func shadPopups(_ popups: Popups) -> some View {
        overlay { PopupLayer(popups: popups).ignoresSafeArea() }
            .background(WindowReader(popups: popups))
            .environment(popups)
    }
}

private struct PopupLayer: View {
    let popups: Popups

    var body: some View {
        ZStack {
            if let sheet = popups.sheet {
                dim.onTapGesture { popups.closeSheet() }
                ShadSheetView(sheet: sheet) { popups.closeSheet() }
            }
            if let dialog = popups.dialog {
                dim.onTapGesture { if !dialog.alert { popups.closeDialog() } }
                ShadDialogView(dialog: dialog) { popups.closeDialog() }.transition(.shadZoom)
            }
            if let panel = popups.panel {
                if !panel.passive { catcher { popups.closePanel() } }
                Beside(anchor: panel.anchor, align: panel.align) {
                    panel.content
                        .padding(panel.padding)
                        .frame(width: panel.width)
                        .foregroundStyle(Shad.foreground)
                        .shadSurface(Shad.popover, radius: Shad.Radius.md, shadow: .md)
                        .transition(.shadPop(below: true))
                }
                .allowsHitTesting(!panel.passive)
            }
            if let menu = popups.menu {
                catcher { popups.closeMenu() }
                Beside(anchor: menu.anchor, side: menu.side, align: menu.align) {
                    ShadMenuView(menu: menu, popups: popups)
                        .transition(.shadPop(below: menu.side == .bottom))
                }
            }
            if !popups.toasts.isEmpty { ShadToasts(popups: popups) }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var dim: some View { Color.black.opacity(0.5).transition(.opacity) }

    /// Takes the click that closes something, so it does nothing else.
    private func catcher(_ close: @escaping () -> Void) -> some View {
        Color.clear.contentShape(Rectangle()).onTapGesture(perform: close)
    }
}

// MARK: Menu

struct ShadMenuView: View {
    let menu: ShadMenu
    let popups: Popups

    var body: some View {
        ShadMenuList(
            entries: menu.entries, select: menu.select, picked: popups.picked, open: popups.child
        ) { i, inside in
            guard inside else { return }
            popups.picked = i
            popups.child = menu.entries[i].children.isEmpty ? nil : i
            popups.pickedChild = nil
        } choose: {
            popups.choose($0)
        }
        .frame(minWidth: max(128, menu.width))
        .overlayPreferenceValue(RowKey.self) { rows in
            GeometryReader { space in
                if let child = popups.child, let row = rows[child] {
                    let box = space[row]
                    ShadMenuList(
                        entries: menu.entries[child].children, select: false,
                        picked: popups.pickedChild, open: nil, shadow: .lg
                    ) { i, inside in
                        if inside { popups.pickedChild = i }
                    } choose: {
                        popups.choose($0)
                    }
                    .fixedSize()
                    .offset(x: box.maxX + 4, y: box.minY - 5)
                    .transition(.shadZoom)
                }
            }
        }
        .fixedSize()
    }
}

private struct RowKey: PreferenceKey {
    static let defaultValue: [Int: SwiftUI.Anchor<CGRect>] = [:]
    static func reduce(
        value: inout [Int: SwiftUI.Anchor<CGRect>], nextValue: () -> [Int: SwiftUI.Anchor<CGRect>]
    ) { value.merge(nextValue()) { $1 } }
}

/// The surface of a menu, also for lists that are always there.
struct ShadMenuList: View {
    let entries: [ShadMenu.Entry]
    let select: Bool
    let picked: Int?
    let open: Int?
    var shadow = ShadShadow.md
    let hover: (Int, Bool) -> Void
    let choose: (ShadMenu.Entry) -> Void

    private var checks: Bool { !select && entries.contains { $0.checked != nil } }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(entries.enumerated()), id: \.offset) { i, entry in
                switch entry.kind {
                case .separator: ShadSeparator().padding(.vertical, 4).padding(.horizontal, -4)
                case .label:
                    Text(entry.title)
                        .font(Shad.sm.weight(.medium))
                        .foregroundStyle(Shad.foreground)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 6)
                case .item: item(i, entry).anchorPreference(key: RowKey.self, value: .bounds) { [i: $0] }
                }
            }
        }
        .padding(4)
        .shadSurface(Shad.popover, radius: Shad.Radius.md, shadow: shadow)
        .accessibilityElement(children: .contain)
    }

    private func item(_ i: Int, _ entry: ShadMenu.Entry) -> some View {
        let lit = picked == i || open == i
        return HStack(spacing: 8) {
            if checks {
                Lucide("check").opacity(entry.checked == true ? 1 : 0)
            }
            if let icon = entry.icon {
                Lucide(icon).foregroundStyle(entry.destructive ? Shad.destructive : Shad.onMuted)
            }
            entry.image
            Text(entry.title).lineLimit(1)
            Spacer(minLength: select ? 0 : 16)
            if !entry.shortcut.isEmpty {
                Text(entry.shortcut).font(Shad.xs).tracking(1.2).foregroundStyle(Shad.onMuted)
            }
            if !entry.children.isEmpty { Lucide("chevron-right") }
            if select { Lucide("check").opacity(entry.checked == true ? 1 : 0) }
        }
        .font(Shad.sm)
        .foregroundStyle(entry.destructive ? Shad.destructive : lit ? Shad.onAccent : Shad.foreground)
        .padding(.horizontal, 8)
        .frame(height: 32)
        .background(
            !lit ? .clear
                : entry.destructive ? Shad.tone(0xe7000b, 0xff6467, light: 0.1, dark: 0.2) : Shad.accent,
            in: .soft(Shad.Radius.sm))
        .contentShape(Rectangle())
        .opacity(entry.enabled ? 1 : 0.5)
        .onHover { if entry.enabled { hover(i, $0) } }
        .onTapGesture { choose(entry) }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(entry.checked == true ? [.isButton, .isSelected] : .isButton)
        .accessibilityAction { choose(entry) }
    }
}

// MARK: Dialog, sheet, toast

/// The x in the corner of a dialog.
struct ShadClose: View {
    let run: () -> Void
    @State private var over = false

    var body: some View {
        Button(action: run) { Lucide("x").contentShape(Rectangle()) }
            .buttonStyle(.shadPlain)
            .foregroundStyle(Shad.foreground)
            .opacity(over ? 1 : 0.7)
            .animation(Shad.change, value: over)
            .onHover { over = $0 }
            .accessibilityLabel("Close")
    }
}

private struct ShadDialogView: View {
    let dialog: Popups.Dialog
    let close: () -> Void

    var body: some View {
        dialog.content
            .padding(dialog.plain ? 0 : 24)
            .frame(maxWidth: 512)
            .foregroundStyle(Shad.foreground)
            .shadSurface(Shad.background, radius: Shad.Radius.lg, shadow: .lg)
            .overlay(alignment: .topTrailing) {
                if !dialog.alert && !dialog.plain { ShadClose(run: close).padding(16) }
            }
            .padding(16)
            .accessibilityElement(children: .contain)
            .accessibilityAddTraits(.isModal)
    }
}

private struct ShadSheetView: View {
    let sheet: Popups.Sheet
    let close: () -> Void

    var body: some View {
        let sideways = sheet.edge == .leading || sheet.edge == .trailing
        let place: Alignment =
            switch sheet.edge {
            case .leading: .leading
            case .trailing: .trailing
            case .top: .top
            case .bottom: .bottom
            }
        sheet.content
            .padding(16)
            .frame(maxWidth: sideways ? 384 : .infinity, maxHeight: sideways ? .infinity : nil, alignment: .topLeading)
            .foregroundStyle(Shad.foreground)
            .background(Shad.background)
            .overlay(alignment: opposite) { ShadSeparator(vertical: sideways) }
            .overlay(alignment: .topTrailing) { ShadClose(run: close).padding(16) }
            .compositingGroup()
            .shadow(.lg)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: place)
            .transition(.move(edge: sheet.edge))
            .accessibilityAddTraits(.isModal)
    }

    private var opposite: Alignment {
        switch sheet.edge {
        case .leading: .trailing
        case .trailing: .leading
        case .top: .bottom
        case .bottom: .top
        }
    }
}

/// Toasts stack behind the newest one, and spread out under the pointer.
private struct ShadToasts: View {
    let popups: Popups

    var body: some View {
        let shown = Array(popups.toasts.suffix(3))
        ZStack(alignment: .bottom) {
            ForEach(Array(shown.enumerated()), id: \.element.id) { i, toast in
                let behind = CGFloat(shown.count - 1 - i)
                let open = popups.toastsHeld
                ShadToastView(toast: toast) { popups.dismiss(toast.id) }
                    .scaleEffect(open ? 1 : 1 - behind * 0.05, anchor: .bottom)
                    .offset(y: open ? -behind * 78 : -behind * 14)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
            }
        }
        .animation(Shad.dialog, value: popups.toastsHeld)
        .contentShape(Rectangle())
        .onHover { popups.toastsHeld = $0 }
        .padding(24)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing)
    }
}

struct ShadToastView: View {
    let toast: Popups.Toast
    var close: () -> Void = {}

    var body: some View {
        HStack(spacing: 6) {
            if let icon = toast.icon { Lucide(icon).padding(.trailing, 4) }
            VStack(alignment: .leading, spacing: 2) {
                Text(toast.title).font(.system(size: 13, weight: .medium))
                if !toast.text.isEmpty { Text(toast.text).font(.system(size: 13)).foregroundStyle(Shad.onMuted) }
            }
            Spacer(minLength: 0)
            if let action = toast.action {
                Button(action.label) {
                    close()
                    action.run()
                }
                .buttonStyle(.shad(.primary, .xs))
            }
        }
        .foregroundStyle(Shad.foreground)
        .padding(16)
        .frame(width: 356)
        .shadSurface(Shad.popover, radius: Shad.Radius.lg, shadow: .lg)
    }
}
