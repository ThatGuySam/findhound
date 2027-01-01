import SwiftUI

struct MainView: View {
    @Bindable var model: Model
    @Environment(\.openSettings) private var openSettings

    var body: some View {
        VStack(spacing: 0) {
            header
            Divider()
            GeometryReader { space in
                HStack(spacing: 0) {
                    Results(model: model)
                        .frame(width: model.preview == nil ? space.size.width : Self.list(space.size.width))
                    if let preview = model.preview {
                        Divider()
                        PreviewPane(model: model, preview: preview)
                    }
                }
            }
            Divider()
            Footer(model: model)
        }
        .frame(minWidth: 560, minHeight: 320)
        .showsLabels(model.labels)
        .ignoresSafeArea()
    }

    /// How wide the list stays beside a preview.
    static func list(_ width: CGFloat) -> CGFloat { min(max(width * 0.38, 240), 380) }

    private var header: some View {
        HStack(spacing: 10) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: 16, weight: .medium))
                .foregroundStyle(.secondary)
                .accessibilityHidden(true)
            SearchField(text: $model.query, model: model)
                .frame(height: 24)
            HStack(spacing: 2) {
                if !model.query.isEmpty {
                    IconButton(name: "Clear the search") {
                        model.query = ""
                        SearchField.focus()
                    } icon: {
                        Image(systemName: "xmark.circle.fill").foregroundStyle(.tertiary)
                    }
                }
                IconButton(name: "Recent searches  ⌘Y") {
                    model.showRecent(at: Self.recent)
                } icon: {
                    Image(systemName: "clock.arrow.circlepath").foregroundStyle(.secondary)
                }
                .background(AnchorView(anchor: Self.recent))
                IconButton(name: "Settings  ⌘,") { openSettings() } icon: {
                    Image(systemName: "gearshape").foregroundStyle(.secondary)
                }
            }
            .font(.system(size: 14, weight: .medium))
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

    var body: some View {
        content
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { model.listFrame = $0 }
    }

    @ViewBuilder private var content: some View {
        switch model.phase {
        case .failed:
            ContentUnavailableView {
                Label("Search isn’t available", systemImage: "exclamationmark.magnifyingglass")
            } description: {
                Text("Findhound couldn’t reach its search engine.")
            } actions: {
                Button("Try Again") { model.search() }
            }
        case .loading(let others): loading(others)
        case .results where model.hits.isEmpty:
            ContentUnavailableView {
                Label("No results", systemImage: "magnifyingglass")
            } description: {
                Text(model.query.isEmpty
                    ? "Your conversations show up here once Findhound has read them."
                    : "Nothing matches “\(model.query)”. Try fewer words.")
            }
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
                Button("Search This Device Only") { model.clickThisDevice() }
                    .controlSize(.large)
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
            .font(Look.label)
            .foregroundStyle(Look.quiet)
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

    var body: some View {
        ContentUnavailableView {
            Label {
                Text("Reading your conversations")
            } icon: {
                ProgressView().controlSize(.large)
            }
        } description: {
            TimelineView(.periodic(from: since, by: 1)) { time in
                VStack(spacing: 6) {
                    Text("They show up here by themselves. This can take a few minutes, and nothing leaves this Mac.")
                    Text(Duration.seconds(max(0, time.date.timeIntervalSince(since))),
                        format: .time(pattern: .minuteSecond))
                        .monospacedDigit()
                        .foregroundStyle(.tertiary)
                        .accessibilityHidden(true)
                }
            }
            .frame(maxWidth: 340)
        }
    }
}

struct Row: View {
    let model: Model
    let i: Int

    // When a search finds fewer results, SwiftUI can draw a row once more before it
    // takes the row away.
    private var item: Item { model.hits.indices.contains(i) ? model.hits[i] : Item() }
    private var picked: Bool { model.picked == i }
    private var over: Bool { model.showsHover && model.hovered == i }

    /// Room for four buttons. It is always kept free, so a title never changes length.
    private static let buttons: CGFloat = 4 * 30 + 3 * 2

    var body: some View {
        HStack(spacing: 12) {
            SourceIcon(item: item, icons: model.icons)
            VStack(alignment: .leading, spacing: 2) {
                Marked(pieces: item.pieces)
                    .font(Look.title)
                    .foregroundStyle(item.missing.isEmpty ? .primary : .secondary)
                    .lineLimit(1)
                if !item.excerpt.isEmpty {
                    Marked(pieces: item.excerptPieces)
                        .font(Look.excerpt)
                        .foregroundStyle(Look.quiet)
                        .lineLimit(1)
                        .frame(height: 16)
                }
                details
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            // The preview has the buttons, and the list is narrow beside it.
            if model.preview == nil { trailing.frame(width: Self.buttons, alignment: .trailing) }
        }
        .padding(.horizontal, 10)
        .frame(height: item.excerpt.isEmpty ? Layout.row : Layout.tall)
        .background(picked ? Look.picked : over ? Look.hover : .clear, in: .soft(Look.corner))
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
                    mark: model.icons.mark(of: place))
            }
            if !item.missing.isEmpty && item.source != "Findhound" {
                Badge(text: "File missing", symbol: "exclamationmark.triangle.fill", color: .orange)
            }
            Text(([item.source] + item.tags).joined(separator: "  ·  "))
                .font(Look.detail)
                .foregroundStyle(Look.quiet)
                .lineLimit(1)
        }
        // As tall as a badge, so titles sit at the same height with and without one.
        .frame(height: Badge.height)
    }

    /// When it is from, or what can be done with it.
    @ViewBuilder private var trailing: some View {
        if picked || over {
            HStack(spacing: 2) {
                ForEach(Array(item.actions.enumerated()), id: \.offset) { n, action in
                    IconButton(name: action.title(for: item)) {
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
                .font(Look.detail)
                .foregroundStyle(Look.quiet)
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

    private static let symbols = [
        "act-details": "info.circle", "act-folder": "folder", "act-copy": "doc.on.doc",
        "act-show": "list.bullet",
    ]

    var body: some View {
        if let symbol = Self.symbols[action.icon] {
            Image(systemName: symbol).font(.system(size: 14, weight: .medium)).foregroundStyle(.secondary)
        } else if let image = icons.image(action.icon) {
            image
        } else {
            Text(action.label.prefix(1)).font(Look.label).foregroundStyle(.secondary)
        }
    }
}

/// What the keys do for the picked result.
struct Footer: View {
    let model: Model

    var body: some View {
        HStack(spacing: 14) {
            Text(count).fontWeight(.regular).foregroundStyle(Look.quiet).monospacedDigit()
            Spacer()
            if model.phase == .results, !model.firstRead, let item = model.current {
                ForEach(Array(item.actions.prefix(2).enumerated()), id: \.offset) { i, action in
                    hint(action.short(for: item), keys: i == 0 ? ["↩"] : ["⌥", "↩"]) { model.enter(i) }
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

    static let actions = Anchor()
    static func openActions(_ model: Model) {
        if let menu = model.actionsMenu() { actions.open(menu, above: true) }
    }

    private var count: String {
        guard model.phase == .results, !model.hits.isEmpty, !model.firstRead else { return "" }
        let records = model.hits.drop(while: { $0.actions.first?.label == "Complete" }).count
        if records >= 80 { return model.query.isEmpty ? "Newest 80" : "Best 80" }
        return records == 1 ? "1 result" : "\(records) results"
    }

    private func hint(_ text: String, keys: [String], run: @escaping () -> Void) -> some View {
        Button(action: run) {
            HStack(spacing: 4) {
                Text(text).foregroundStyle(Look.quiet).padding(.trailing, 3)
                ForEach(keys, id: \.self) { KeyCap($0) }
            }
            .padding(.horizontal, 6)
            .frame(height: 28)
        }
        .buttonStyle(QuietButton())
        .accessibilityLabel(text)
    }
}
