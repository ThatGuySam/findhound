import AppKit
import SwiftUI

/// An app that can start a chat with what was found, as native/handoff.py lists it.
struct ChatApp: Codable, Equatable, Identifiable {
    let id: String
    let name: String
    let icon: String
    /// Always first.
    var pinned = false
    /// Whether the message arrives by itself. Otherwise it is on the clipboard.
    var fills = true
    /// Another side of an app that is listed too, such as Claude Code in Claude.
    var twin = false
}

/// What a new chat starts with.
struct Background: Equatable {
    let number: Int
    let rows: [Int]
    /// Whether these are the results of a search, rather than one conversation.
    var found = false

    var words: String { found ? rows.count == 1 ? "this result" : "these \(rows.count) results" : "this conversation" }

    func title(_ app: ChatApp) -> String {
        app.fills ? "New chat in \(app.name) with \(words)" : "Copy \(words) and open \(app.name)"
    }
}

extension Model {
    /// So many of the best results go along with a search.
    static let most = 5

    /// The best results, or the picked conversation when nothing was searched for.
    var background: Background? {
        guard phase == .results, !firstRead else { return nil }
        if query.allSatisfy(\.isWhitespace) {
            return current?.readable == true ? Background(number: now.number, rows: [picked]) : nil
        }
        let rows = hits.indices.filter { hits[$0].readable }.prefix(Self.most)
        return rows.isEmpty ? nil : Background(number: now.number, rows: Array(rows), found: true)
    }

    func loadChatApps() { handOff([:]) }

    /// Keep an app in the first place.
    func pin(_ app: ChatApp) { handOff(["pin": app.id]) }

    /// Open an app with a new chat that has these conversations in it. Nothing is sent.
    func start(_ app: ChatApp, with background: Background) {
        guard starting == nil else { return }
        starting = app.id
        labels.leave()
        let query = query
        let found = Found()
        for (n, row) in background.rows.enumerated() {
            engine.ask("preview:\(background.number)/\(row)") { reply in
                let facts = (try? JSONSerialization.jsonObject(with: Data((reply ?? "").utf8))) as? [String: Any]
                if let facts, let doc = facts["doc"] {
                    found.docs.append(doc)
                    found.about = facts["about"] as? String ?? ""
                    found.terms = facts["terms"] as? [String] ?? []
                }
                guard n == background.rows.count - 1 else { return }
                let request: [String: Any] = [
                    "to": app.id, "docs": found.docs, "about": found.about, "terms": found.terms, "query": query,
                ]
                DispatchQueue.main.async { MainActor.assumeIsolated { self.handOff(request) } }
            }
        }
    }

    /// Filled on the engine's queue, one reply after the other.
    private final class Found: @unchecked Sendable {
        var docs: [Any] = []
        var about = ""
        var terms: [String] = []
    }

    /// The reply lists the apps again, because their order follows what was used.
    private func handOff(_ request: [String: Any]) {
        guard let data = try? JSONSerialization.data(withJSONObject: request) else { return starting = nil }
        DispatchQueue.global(qos: .userInitiated).async {
            let child = Process()
            child.executableURL = Engine.finder
            child.arguments = ["handoff"]
            let (to, from) = (Pipe(), Pipe())
            child.standardInput = to
            child.standardOutput = from
            var apps: [ChatApp]?
            if (try? child.run()) != nil {
                try? to.fileHandleForWriting.write(contentsOf: data)
                try? to.fileHandleForWriting.close()
                apps = try? JSONDecoder().decode([ChatApp].self, from: from.fileHandleForReading.readDataToEndOfFile())
            }
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    if request["to"] != nil { self.starting = nil }
                    // The list can hold an app that was installed a moment ago.
                    self.icons.load("apps")
                    if let apps { self.chatApps = apps }
                }
            }
        }
    }
}

/// The apps from last time, so that the buttons are there when the window opens.
enum SavedApps {
    private static let key = "chatApps"
    private static let sample = ProcessInfo.processInfo.environment["FINDHOUND_DEMO"] == "1"

    static func load() -> [ChatApp] {
        guard !sample, let data = UserDefaults.standard.data(forKey: key) else { return [] }
        return (try? JSONDecoder().decode([ChatApp].self, from: data)) ?? []
    }

    static func save(_ apps: [ChatApp]) {
        if !sample { UserDefaults.standard.set(try? JSONEncoder().encode(apps), forKey: key) }
    }
}

/// Buttons that start a new chat: the pinned app, the three used last, and all others
/// in a menu.
struct AskButtons: View {
    let model: Model
    let background: Background
    var label = "Ask"
    /// Where the menu opens. Every place with these buttons has its own.
    let anchor: Anchor
    var main = false
    @Environment(\.look) private var look

    var body: some View {
        if !model.chatApps.isEmpty {
            HStack(spacing: 1) {
                Text(label).font(look.detail).foregroundStyle(look.quiet).padding(.trailing, 4).fixedSize()
                ForEach(Array(model.chatApps.prefix(4).enumerated()), id: \.element.id) { n, app in
                    IconButton(name: background.title(app) + (main && n == 0 ? "  ⌘N" : "")) {
                        model.start(app, with: background)
                    } icon: {
                        if model.starting == app.id {
                            if look.shad { ShadSpinner() } else { ProgressView().controlSize(.small) }
                        } else {
                            icon(app)
                        }
                    }
                    .disabled(model.starting != nil)
                }
                IconButton(name: "More apps") { model.askMenu(background, at: anchor) } icon: {
                    Glyph(symbol: "chevron.down", lucide: "chevron-down", size: 10, weight: .semibold)
                }
                .background(AnchorView(anchor: anchor))
            }
            // The rows that go along light up, so it is clear what is handed over.
            .onHover { model.reaching = $0 ? background : nil }
            .accessibilityElement(children: .contain)
            .accessibilityLabel("New chat with \(background.words)")
        }
    }

    /// Two sides of one app have the same icon, so the one for code gets a mark.
    @ViewBuilder private func icon(_ app: ChatApp) -> some View {
        let same = app.twin || ["claude-code", "codex"].contains(app.id)
        Group {
            if let image = model.icons.image(app.icon) {
                image
            } else {
                Text(app.name.prefix(1)).font(look.label).foregroundStyle(.secondary)
            }
        }
        .overlay(alignment: .bottomTrailing) {
            if same {
                Image(systemName: "chevron.left.forwardslash.chevron.right")
                    .font(.system(size: 6, weight: .heavy))
                    .foregroundStyle(.white)
                    .frame(width: 13, height: 9)
                    .background(.black.opacity(0.75), in: .soft(3))
                    .offset(x: 1, y: 1)
            }
        }
    }
}

extension Model {
    /// Every app that can start a chat, and which of them stays first.
    func askMenu(_ background: Background, at anchor: Anchor) {
        labels.leave()
        if look.shad {
            var entries: [ShadMenu.Entry] = [.label("New chat with \(background.words)")]
            for app in chatApps {
                entries.append(.item(name(app), image: icons.image(app.icon)) { [weak self] in
                    self?.start(app, with: background)
                })
            }
            let first = chatApps.map { app in
                ShadMenu.Entry.item(app.name, checked: app.pinned) { [weak self] in self?.pin(app) }
            }
            entries += [.separator, .item("Always First", children: first)]
            return popups.open(ShadMenu(entries: entries, anchor: anchor.frame, side: .top, align: .leading, width: 240))
        }
        let menu = NSMenu()
        menu.autoenablesItems = false
        menu.addItem(.sectionHeader(title: "New chat with \(background.words)"))
        for app in chatApps {
            let entry = MenuItem(name(app)) { [weak self] in self?.start(app, with: background) }
            entry.image = icons.picture(app.icon)
            menu.addItem(entry)
        }
        menu.addItem(.separator())
        let first = NSMenuItem(title: "Always First", action: nil, keyEquivalent: "")
        first.submenu = NSMenu()
        for app in chatApps {
            let entry = MenuItem(app.name) { [weak self] in self?.pin(app) }
            entry.state = app.pinned ? .on : .off
            first.submenu?.addItem(entry)
        }
        menu.addItem(first)
        anchor.open(menu, above: true)
    }

    private func name(_ app: ChatApp) -> String { app.fills ? app.name : "\(app.name) (copies, you paste)" }
}
