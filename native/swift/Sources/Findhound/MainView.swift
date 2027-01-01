import SwiftUI

struct MainView: View {
    @Bindable var model: Model
    @Environment(\.openSettings) private var openSettings
    private var look: Look { model.look }

    var body: some View {
        VStack(spacing: 0) {
            header
            Line()
            GeometryReader { space in
                HStack(spacing: 0) {
                    Results(model: model)
                        .frame(width: model.preview == nil ? space.size.width : Self.list(space.size.width))
                    if let preview = model.preview {
                        Line(vertical: true)
                        PreviewPane(model: model, preview: preview)
                    }
                }
            }
            Line()
            Footer(model: model)
        }
        .frame(minWidth: 560, minHeight: 320)
        .foregroundStyle(look.strong)
        .background { if look.shad { Shad.background } }
        .showsLabels(model.labels)
        .shadPopups(model.popups)
        .ignoresSafeArea()
        .environment(\.look, look)
    }

    /// How wide the list stays beside a preview.
    static func list(_ width: CGFloat) -> CGFloat { min(max(width * 0.38, 240), 380) }

    private var header: some View {
        HStack(spacing: 10) {
            Group {
                if look.shad {
                    Lucide("search", size: 20).opacity(0.5)
                } else {
                    Image(systemName: "magnifyingglass").font(.system(size: 16, weight: .medium)).foregroundStyle(.secondary)
                }
            }
            .accessibilityHidden(true)
            SearchField(text: $model.query, model: model)
                .frame(height: 24)
            HStack(spacing: 2) {
                if !model.query.isEmpty {
                    IconButton(name: "Clear the search") {
                        model.query = ""
                        SearchField.focus()
                    } icon: {
                        Glyph(symbol: "xmark.circle.fill", lucide: "x", style: .tertiary)
                    }
                }
                IconButton(name: "Recent searches  ⌘Y") {
                    model.showRecent(at: Self.recent)
                } icon: {
                    Glyph(symbol: "clock.arrow.circlepath", lucide: "history")
                }
                .background(AnchorView(anchor: Self.recent))
                IconButton(name: "Settings  ⌘,") { openSettings() } icon: {
                    Glyph(symbol: "gearshape", lucide: "settings")
                }
            }
        }
        // The window's own buttons sit at the left end of this row.
        .padding(.leading, 90)
        .padding(.trailing, 12)
        .frame(height: 52)
    }

    static let recent = Anchor()
}

extension View {
    /// An empty toolbar makes the title bar as tall as the search row, so the window's
    /// buttons line up with it.
    func tallTitleBar() -> some View {
        toolbar {
            // AppKit warns about an item without a size, and draws glass behind the others.
            let space = ToolbarItem { Color.clear.frame(width: 1, height: 1) }
            if #available(macOS 26, *) { space.sharedBackgroundVisibility(.hidden) } else { space }
        }
        .toolbarBackgroundVisibility(.hidden, for: .windowToolbar)
    }
}

struct Results: View {
    @Bindable var model: Model
    @Environment(\.look) private var look

    var body: some View {
        content
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { model.listFrame = $0 }
    }

    @ViewBuilder private var content: some View {
        switch model.phase {
        case .failed:
            Notice(
                title: "Search isn’t available", symbol: "exclamationmark.magnifyingglass", lucide: "circle-alert",
                text: "Findhound couldn’t reach its search engine."
            ) {
                Button("Try Again") { model.search() }
            }
        case .loading(let others): loading(others)
        case .results where model.hits.isEmpty:
            Notice(
                title: "No results", symbol: "magnifyingglass", lucide: "search-x",
                text: model.query.isEmpty
                    ? "Your conversations show up here once Findhound has read them."
                    : "Nothing matches “\(model.query)”. Try fewer words.")
        case .results where model.firstRead: FirstRead()
        case .results: list
        }
    }

    private func loading(_ others: Bool) -> some View {
        VStack(spacing: 0) {
            ForEach(0..<Layout.placeholders, id: \.self) { i in
                Placeholder(row: i).frame(height: Layout.row)
            }
            if others {
                Group {
                    if look.shad {
                        Button("Search This Device Only") { model.clickThisDevice() }.buttonStyle(.shad(.outline, .sm))
                    } else {
                        Button("Search This Device Only") { model.clickThisDevice() }.controlSize(.large)
                    }
                }
                .frame(height: Layout.row)
            }
            Spacer(minLength: 0)
        }
        .padding(Layout.inset)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Loading")
    }

    private var list: some View {
        ScrollViewReader { scroll in
            ScrollView {
                LazyVStack(spacing: 0) {
                    // Rows are told apart by place, so new results fill the same slots.
                    ForEach(Array(model.now.layout.entries.enumerated()), id: \.offset) { _, entry in
                        switch entry {
                        case .header(let name): header(name)
                        case .row(let i), .tall(let i): if model.hits.indices.contains(i) { Row(model: model, i: i).id(Slot(row: i)) }
                        }
                    }
                }
                .padding(Layout.inset)
                .id(Top())
            }
            .onScrollGeometryChange(for: CGFloat.self) { $0.contentOffset.y + $0.contentInsets.top } action: { _, y in
                model.offset = y
            }
            .onChange(of: model.reveal) {
                // The first row brings its heading along.
                if model.picked == 0 {
                    scroll.scrollTo(Top(), anchor: .top)
                } else {
                    scroll.scrollTo(Slot(row: model.picked))
                }
            }
            .onChange(of: model.toTop) { scroll.scrollTo(Top(), anchor: .top) }
        }
        .transaction { $0.animation = nil }
    }

    private struct Slot: Hashable { let row: Int }
    private struct Top: Hashable {}

    private func header(_ name: String) -> some View {
        Text(name)
            .font(look.label)
            .foregroundStyle(look.quiet)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 10)
            .padding(.bottom, 5)
            .frame(height: Layout.header, alignment: .bottom)
            .accessibilityAddTraits(.isHeader)
    }
}

/// What a new user sees until the first conversations are there.
struct FirstRead: View {
    @State private var since = Date.now
    @Environment(\.look) private var look

    var body: some View {
        VStack(spacing: 12) {
            if look.shad { ShadSpinner(size: 24) } else { ProgressView().controlSize(.regular) }
            Text("Reading your conversations")
                .font(look.shad ? Shad.lg.weight(.medium) : .system(size: 17, weight: .bold))
            Text("They show up here by themselves. This can take a few minutes, and nothing leaves this Mac.")
                .font(look.text)
                .foregroundStyle(look.quiet)
                .multilineTextAlignment(.center)
                .frame(maxWidth: 340)
            TimelineView(.periodic(from: since, by: 1)) { time in
                Text(Duration.seconds(max(0, time.date.timeIntervalSince(since))),
                    format: .time(pattern: .minuteSecond))
                    .font(look.detail)
                    .monospacedDigit()
                    .foregroundStyle(look.quiet)
                    .accessibilityHidden(true)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

struct Row: View {
    let model: Model
    let i: Int
    @Environment(\.look) private var look

    // When a search finds fewer results, SwiftUI can draw a row once more before it
    // takes the row away.
    private var item: Item { model.hits.indices.contains(i) ? model.hits[i] : Item() }
    private var picked: Bool { model.picked == i }
    private var over: Bool { model.showsHover && model.hovered == i }
    /// Goes along when the button under the pointer is pressed.
    private var reached: Bool { model.reaching?.number == model.now.number && model.reaching?.rows.contains(i) == true }

    /// Room for four buttons. It is always kept free, so a title never changes length.
    private var buttons: CGFloat { 4 * look.button + 3 * 2 }

    var body: some View {
        HStack(spacing: 12) {
            SourceIcon(item: item, icons: model.icons)
            VStack(alignment: .leading, spacing: 2) {
                Marked(pieces: item.pieces)
                    .font(look.title)
                    .foregroundStyle(item.missing.isEmpty ? look.strong : look.quiet)
                    .lineLimit(1)
                if !item.excerpt.isEmpty {
                    Marked(pieces: item.excerptPieces)
                        .font(look.excerpt)
                        .foregroundStyle(look.quiet)
                        .lineLimit(1)
                        .frame(height: 16)
                }
                details
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            // The preview has the buttons, and the list is narrow beside it.
            if model.preview == nil { trailing.frame(width: buttons, alignment: .trailing) }
        }
        .padding(.horizontal, 10)
        .frame(height: item.excerpt.isEmpty ? Layout.row : Layout.tall)
        .background(picked ? look.picked : over ? look.hover : .clear, in: .soft(look.corner))
        .overlay {
            RoundedRectangle.soft(look.corner)
                .strokeBorder(look.bar.opacity(reached ? 0.7 : 0), lineWidth: 1.5)
                .animation(look.fade, value: reached)
        }
        .contentShape(Rectangle())
        .onHover { inside in
            if inside { model.hovered = i } else if model.hovered == i { model.hovered = nil }
        }
        .onTapGesture { model.click(row: i) }
        .tooltip(item.missing)
        .contextMenu {
            let number = model.now.number
            if item.readable {
                Button("Preview") { model.show(number: number, row: i, item: item) }
                Divider()
            }
            ForEach(Array(item.actions.enumerated()), id: \.offset) { n, action in
                Button(action.title(for: item)) { model.open(number: number, row: i, action: n) }
            }
            if item.readable && !model.chatApps.isEmpty {
                Divider()
                Menu("New Chat About This In") {
                    ForEach(model.chatApps) { app in
                        Button(app.name) { model.start(app, with: Background(number: number, rows: [i])) }
                    }
                }
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("\(item.title), \(item.source)")
        .accessibilityAddTraits(picked ? .isSelected : [])
        .accessibilityAction { model.open(number: model.now.number, row: i, action: 0) }
        .accessibilityAction(named: "Preview") { model.show(number: model.now.number, row: i, item: item) }
    }

    private var details: some View {
        HStack(spacing: 6) {
            if let place = item.open {
                Badge(
                    text: "Live in \(place)", symbol: "circle.fill", color: .green,
                    mark: model.icons.mark(of: place), raised: picked)
            }
            if !item.missing.isEmpty && item.source != "Findhound" {
                Badge(text: "File missing", symbol: "exclamationmark.triangle.fill", color: .orange, warns: true)
            }
            Text(([item.source] + item.tags).joined(separator: "  ·  "))
                .font(look.detail)
                .foregroundStyle(look.quiet)
                .lineLimit(1)
        }
        // As tall as a badge, so titles sit at the same height with and without one.
        .frame(height: look.badge)
    }

    /// When it is from, or what can be done with it.
    @ViewBuilder private var trailing: some View {
        if picked || over {
            HStack(spacing: 2) {
                ForEach(Array(item.actions.enumerated()), id: \.offset) { n, action in
                    IconButton(name: action.title(for: item), raised: picked) {
                        model.pressedCount = item.actions.count
                        model.click(row: i, button: n)
                    } icon: {
                        ActionIcon(action: action, icons: model.icons)
                    }
                }
            }
        } else {
            // The heading already says today and yesterday.
            Text(model.now.layout.grouped && item.age.hasSuffix("day") && item.open == nil
                ? "" : Self.when(item.age))
                .font(look.detail)
                .foregroundStyle(look.quiet)
                .monospacedDigit()
        }
    }

    static func when(_ age: String) -> String {
        guard let unit = age.last, let count = Int(age.prefix(while: \.isNumber)) else {
            return age.prefix(1).uppercased() + age.dropFirst()
        }
        switch unit {
        case "d": return count == 1 ? "1 day ago" : "\(count) days ago"
        case "o": return count == 1 ? "1 month ago" : "\(count) months ago"
        default: return count == 1 ? "1 year ago" : "\(count) years ago"
        }
    }
}

struct ActionIcon: View {
    let action: Item.Action
    let icons: Icons
    @Environment(\.look) private var look

    private static let symbols = [
        "act-details": ("info.circle", "info"), "act-folder": ("folder", "folder"),
        "act-copy": ("doc.on.doc", "copy"), "act-show": ("list.bullet", "list"),
    ]

    var body: some View {
        if let (symbol, lucide) = Self.symbols[action.icon] {
            Glyph(symbol: symbol, lucide: lucide)
        } else if let image = icons.image(action.icon) {
            image
        } else {
            Text(action.label.prefix(1)).font(look.label).foregroundStyle(.secondary)
        }
    }
}

/// What the keys do for the picked result.
struct Footer: View {
    let model: Model
    @Environment(\.look) private var look

    var body: some View {
        HStack(spacing: 14) {
            Text(count).fontWeight(.regular).foregroundStyle(look.quiet).monospacedDigit().fixedSize()
            if model.filling {
                HStack(spacing: 6) {
                    if look.shad { ShadSpinner(size: 12) } else { ProgressView().controlSize(.mini) }
                    Text("Still reading").fontWeight(.regular).foregroundStyle(look.quiet).fixedSize()
                }
                .accessibilityElement(children: .combine)
            }
            if let background = model.background {
                AskButtons(model: model, background: background, anchor: Self.ask, main: true)
            }
            Spacer(minLength: 0)
            if model.phase == .results, !model.firstRead, let item = model.current {
                // A narrow window leaves out the second one, and then the first.
                ViewThatFits(in: .horizontal) {
                    hints(item, 2)
                    hints(item, 1)
                    Color.clear.frame(width: 0, height: 0)
                }
                hint("Actions", keys: ["⌘", "K"]) { Self.openActions(model) }
                    .background(AnchorView(anchor: Self.actions))
            }
        }
        .font(.system(size: 12, weight: .medium))
        .padding(.leading, 18)
        .padding(.trailing, 10)
        .frame(height: 40)
    }

    private func hints(_ item: Item, _ count: Int) -> some View {
        HStack(spacing: 14) {
            ForEach(Array(item.actions.prefix(count).enumerated()), id: \.offset) { i, action in
                hint(action.short(for: item), keys: i == 0 ? ["↩"] : ["⌥", "↩"]) { model.enter(i) }.fixedSize()
            }
        }
    }

    static let ask = Anchor()
    static let actions = Anchor()
    static func openActions(_ model: Model) {
        if model.look.shad {
            model.actionsMenu(row: model.picked, at: actions.frame, side: .top, align: .trailing)
        } else if let menu = model.actionsMenu() {
            actions.open(menu, above: true)
        }
    }

    private var count: String {
        guard model.phase == .results, !model.hits.isEmpty, !model.firstRead else { return "" }
        let records = model.hits.drop(while: { $0.actions.first?.label == "Complete" }).count
        if records >= 80 { return model.query.isEmpty ? "Newest 80" : "Best 80" }
        return records == 1 ? "1 result" : "\(records) results"
    }

    @ViewBuilder private func hint(_ text: String, keys: [String], run: @escaping () -> Void) -> some View {
        if look.shad {
            Button(action: run) {
                Text(text)
                HStack(spacing: 4) { ForEach(keys, id: \.self) { KeyCap($0) } }
            }
            .buttonStyle(.shad(.ghost, .xs, quiet: true))
            .accessibilityLabel(text)
        } else {
            Button(action: run) {
                HStack(spacing: 4) {
                    Text(text).foregroundStyle(look.quiet).padding(.trailing, 3)
                    ForEach(keys, id: \.self) { KeyCap($0) }
                }
                .padding(.horizontal, 6)
                .frame(height: 28)
            }
            .buttonStyle(QuietButton())
            .accessibilityLabel(text)
        }
    }
}
