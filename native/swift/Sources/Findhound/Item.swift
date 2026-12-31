import Foundation

/// One result, as the palette describes it.
struct Item: Equatable {
    struct Action: Equatable {
        let label: String
        let icon: String
        let hint: String
    }

    var title = ""
    /// Byte ranges of the title that matched the search.
    var marks: [Range<Int>] = []
    var source = ""
    /// Where it is open now, such as Rex.
    var open: String?
    var age = ""
    /// Project, repository, status and other tags.
    var tags: [String] = []
    var actions: [Action] = []
    var key = ""
    /// Why nothing can open this conversation. Empty when it can be opened.
    var missing = ""

    /// Nil when the line does not have the nine columns this version knows.
    init?(line: Substring) {
        let v = line.split(separator: "\t", omittingEmptySubsequences: false).map(String.init)
        guard v.count == 9 else { return nil }
        title = v[0]
        key = v[5]
        missing = v[8]
        // Four icon names, then the matched ranges, such as 3-7 12-15, then four hints.
        let extra = v[7].split(separator: ",", omittingEmptySubsequences: false).map(String.init)
        let at = { (i: Int) in extra.indices.contains(i) ? extra[i] : "" }
        marks = at(4).split(separator: " ").compactMap { mark in
            let ends = mark.split(separator: "-").compactMap { Int($0) }
            guard ends.count == 2, ends[0] < ends[1], ends[1] <= v[0].utf8.count else { return nil }
            return ends[0]..<ends[1]
        }
        for (i, label) in [v[2], v[3], v[4], v[6]].enumerated() where !label.isEmpty {
            actions.append(Action(label: label, icon: at(i), hint: at(5 + i)))
        }
        var parts = v[1].components(separatedBy: "  ·  ")
        if let first = parts.first, first.hasPrefix("Open in ") {
            open = String(first.dropFirst(8))
            parts.removeFirst()
            if parts.isEmpty { source = open! }
        }
        if !parts.isEmpty { source = parts.removeFirst() }
        if parts.first == "File missing" { parts.removeFirst() }
        if let first = parts.first, Self.isAge(first) { age = parts.removeFirst() }
        tags = parts
    }

    private static func isAge(_ s: String) -> Bool {
        s == "today" || s == "yesterday" || s.wholeMatch(of: #/\d+(d|mo|y)/#) != nil
    }

    /// The heading this belongs under before anything is typed.
    func group(leading: Bool) -> String {
        if leading && source == "Findhound" { return "Needs you" }
        // Open results lead, except in the list a window opens with. There the date counts.
        if leading && open != nil { return "Open now" }
        switch age {
        case "today": return "Today"
        case "yesterday": return "Yesterday"
        case "": return "Other"
        default:
            guard age.hasSuffix("d"), let days = Int(age.dropLast()) else { return "Older" }
            return days <= 7 ? "Past week" : "Past month"
        }
    }

    /// The title in pieces, each with whether it matched.
    var pieces: [(text: String, matched: Bool)] {
        let bytes = Array(title.utf8)
        var out: [(String, Bool)] = []
        var at = 0
        let add = { (range: Range<Int>, matched: Bool) in
            if !range.isEmpty { out.append((String(decoding: bytes[range], as: UTF8.self), matched)) }
        }
        for mark in marks where mark.lowerBound >= at {
            add(at..<mark.lowerBound, false)
            add(mark, true)
            at = mark.upperBound
        }
        add(at..<bytes.count, false)
        return out
    }
}

extension Item.Action {
    /// What this does, in words that make sense without the icon.
    func title(for item: Item) -> String {
        // The palette explains the cases that need it, such as which tab Go to means.
        if !hint.isEmpty && hint != label { return hint }
        switch label {
        case "App": return "Open in \(app(item))"
        case "Web": return "Open on the web"
        case "Terminal": return item.source == "Device" ? "Connect in the terminal" : "Resume in the terminal"
        case "File": return "Open the file"
        case "Folder": return "Show in Finder"
        case "Editor": return "Open in the editor"
        case "Details": return "Show what happened"
        default: return label
        }
    }

    /// A short form for the bar at the bottom.
    func short(for item: Item) -> String {
        switch label {
        case "App": return "Open in \(app(item))"
        case "Web": return "Open on Web"
        case "Terminal": return "Terminal"
        case "File": return "Open File"
        case "Folder": return "Show in Finder"
        case "Go to": return "Go to \(item.open ?? "Tab")"
        default: return label
        }
    }

    private func app(_ item: Item) -> String {
        switch icon {
        case "app-claude": "Claude"
        case "app-codex": "Codex"
        case "app-chatgpt": "ChatGPT"
        default: item.source
        }
    }
}

/// One row of the settings, as native/settings.py describes it.
struct Setting: Equatable {
    let kind, id, label, detail, value: String
    let options, icons: [String]

    init?(line: Substring) {
        let v = line.split(separator: "\t", omittingEmptySubsequences: false).map(String.init)
        guard v.count > 5 else { return nil }
        (kind, id, label, detail, value) = (v[0], v[1], v[2], v[3], v[4])
        options = Array(v[5...].prefix { !$0.isEmpty })
        let at = 6 + options.count
        icons = v.indices.contains(at) ? v[at].components(separatedBy: ",") : []
    }

    func icon(_ i: Int) -> String { icons.indices.contains(i) ? icons[i] : "" }
}

/// Where each heading and row is. The list draws with these heights, so a press can be
/// matched to a list that is no longer on screen.
struct Layout: Equatable {
    static let row: CGFloat = 50
    static let header: CGFloat = 30
    static let inset: CGFloat = 8
    /// Rows drawn while a search waits. The button takes the slot after them.
    static let placeholders = 6

    enum Entry: Equatable {
        case header(String)
        case row(Int)
        var height: CGFloat { if case .header = self { Layout.header } else { Layout.row } }
    }
    var entries: [Entry] = []
    private static let first = ["Needs you", "Open now"]
    var grouped: Bool { if case .header = entries.first { true } else { false } }

    init(rows: Int) { entries = (0..<rows).map(Entry.row) }

    /// Headings only help while the groups are in order. A ranked search has none.
    init(_ hits: [Item], grouped: Bool) {
        self.init(rows: hits.count)
        guard grouped else { return }
        var seen: [String] = []
        var out: [Entry] = []
        for (i, item) in hits.enumerated() {
            let group = item.group(leading: seen.allSatisfy(Self.first.contains))
            if group != seen.last {
                if seen.contains(group) { return }
                seen.append(group)
                out.append(.header(group))
            }
            out.append(.row(i))
        }
        entries = out
    }

    /// The row at this distance from the top of the content.
    func row(at y: CGFloat) -> Int? {
        var top = Self.inset
        for entry in entries {
            if y >= top && y < top + entry.height {
                if case .row(let i) = entry { return i }
                return nil
            }
            top += entry.height
        }
        return nil
    }
}
