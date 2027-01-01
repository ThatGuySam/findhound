import AppKit
import SwiftUI

/// The part of a conversation that a search found, as native/preview.py describes it.
struct Passage: Decodable, Equatable {
    struct Message: Decodable, Equatable {
        /// user, assistant, other, or nothing for a document.
        var who: String?
        var text: String?
        /// Where it starts in the file, or 0.
        var line: Int?
        var when: Int?
        var hit: Bool?
        /// How many messages are left out here. The rest is then empty.
        var skipped: Int?
    }
    var messages: [Message] = []
    var best = 0
    /// How many messages have the words. Only some of them are shown.
    var hits = 0
    var note = ""
}

/// What the preview shows, and where it can be opened.
@MainActor @Observable final class Preview {
    /// The result, by the number of its list and its place there.
    let number: Int
    let row: Int
    let item: Item
    fileprivate(set) var actions: [Item.Action]
    fileprivate(set) var terms: [String] = []
    fileprivate(set) var limits: [String] = []
    /// What a review result is about.
    fileprivate(set) var quote = ""
    fileprivate(set) var file: URL?
    /// Nil while it is being read.
    fileprivate(set) var passage: Passage?
    /// The message that was scrolled to last, as an index.
    private(set) var at = 0
    /// Goes up when the preview should scroll there.
    private(set) var reveal = 0

    init(number: Int, row: Int, item: Item) {
        (self.number, self.row, self.item, actions) = (number, row, item, item.actions)
    }

    fileprivate func show(_ passage: Passage) {
        self.passage = passage
        at = passage.best
        reveal += 1
    }

    var places: [Int] {
        (passage?.messages ?? []).indices.filter { passage?.messages[$0].hit == true }
    }
    /// Which of the messages with the words this is, from 1.
    var place: Int { (places.firstIndex(of: at) ?? 0) + 1 }

    func step(_ by: Int) {
        let places = places
        guard !places.isEmpty else { return }
        at = places[(place - 1 + by + places.count) % places.count]
        reveal += 1
    }

    /// The line to open the file at, when its app can go to one.
    var line: Int {
        guard let line = passage?.messages.indices.contains(at) == true ? passage?.messages[at].line : 0,
            let file, let app = NSWorkspace.shared.urlForApplication(toOpen: file)
        else { return 0 }
        return Bundle(url: app)?.bundleIdentifier == "com.microsoft.VSCode" ? line : 0
    }
}

extension Item {
    /// Whether there is something to read before opening it.
    var readable: Bool {
        !["Project", "Section", "Site", "Device", "Rex", "Findhound"].contains(source)
            && !actions.isEmpty && actions[0].label != "Complete"
    }
}

extension Model {
    /// Show what a result is about, next to the list.
    func show(number: Int, row: Int, item: Item) {
        guard item.readable else { return preview = nil }
        let shown = Preview(number: number, row: row, item: item)
        preview = shown
        labels.leave()
        engine.ask("preview:\(number)/\(row)") { reply in
            let data = Data((reply ?? "").utf8)
            let facts = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] ?? [:]
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    guard self.preview === shown else { return }
                    shown.terms = facts["terms"] as? [String] ?? []
                    shown.limits = facts["limits"] as? [String] ?? []
                    shown.actions = (facts["actions"] as? [[String: String]] ?? []).map {
                        Item.Action(label: $0["label"] ?? "", icon: $0["icon"] ?? "", hint: $0["hint"] ?? "")
                    }
                    let doc = facts["doc"] as? [String: Any] ?? [:]
                    if doc["rule"] != nil { shown.quote = doc["excerpt"] as? String ?? "" }
                    let link = (doc["links"] as? [String: Any])?["File"] as? String
                    shown.file = link.flatMap(URL.init(string:))
                    self.read(data, for: shown)
                }
            }
        }
    }

    private func read(_ request: Data, for shown: Preview) {
        reading?.terminate()
        let child = Process()
        child.executableURL = Engine.finder
        child.arguments = ["preview"]
        let (to, from) = (Pipe(), Pipe())
        child.standardInput = to
        child.standardOutput = from
        reading = child
        // Large transcripts take a moment, and searches go on meanwhile.
        DispatchQueue.global(qos: .userInitiated).async {
            var found: Passage?
            if (try? child.run()) != nil {
                try? to.fileHandleForWriting.write(contentsOf: request)
                try? to.fileHandleForWriting.close()
                let reply = from.fileHandleForReading.readDataToEndOfFile()
                found = try? JSONDecoder().decode(Passage.self, from: reply)
            }
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    guard self.preview === shown else { return }
                    shown.show(found ?? Passage(note: "This conversation could not be read."))
                }
            }
        }
    }

    /// Keep the preview on the picked result, once the picking pauses.
    func follow() {
        following?.cancel()
        guard preview != nil else { return }
        following = Task {
            try? await Task.sleep(for: .seconds(0.12))
            guard !Task.isCancelled, preview != nil, phase == .results, let item = current else { return }
            if preview?.number != now.number || preview?.row != picked {
                show(number: now.number, row: picked, item: item)
            }
        }
    }

    func showPicked() {
        guard phase == .results, let item = current else { return }
        show(number: now.number, row: picked, item: item)
    }

    func closePreview() {
        following?.cancel()
        reading?.terminate()
        preview = nil
        labels.leave()
    }

    /// Open the previewed result, at the passage where the app can go to one.
    func open(_ preview: Preview, action: Int) {
        guard preview.actions.indices.contains(action) else { return }
        let line = preview.actions[action].label == "File" ? preview.line : 0
        engine.tell("\(preview.number)/\(preview.row):\(action)" + (line > 0 ? "@\(line)" : ""))
    }
}

struct PreviewPane: View {
    let model: Model
    let preview: Preview
    @Environment(\.look) private var look
    private static let ask = Anchor()

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            header
            Line()
            content.frame(maxWidth: .infinity, maxHeight: .infinity)
            if !footnote.isEmpty {
                Line()
                Text(footnote)
                    .font(look.detail)
                    .foregroundStyle(look.quiet)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.horizontal, 16)
                    .padding(.vertical, 8)
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Preview of \(preview.item.title)")
    }

    private var header: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .top, spacing: 8) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(preview.item.title)
                        .font(.system(size: 14, weight: .semibold))
                        .lineLimit(2)
                        .textSelection(.enabled)
                    Text(facts).font(look.detail).foregroundStyle(look.quiet).lineLimit(1)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                IconButton(name: "Close the preview  esc") { model.closePreview() } icon: {
                    Glyph(symbol: "xmark", lucide: "x", size: 11, weight: .semibold)
                }
            }
            Flow(spacing: 6) {
                ForEach(Array(preview.actions.enumerated()), id: \.offset) { n, action in
                    OpenButton(
                        text: action.place(for: preview.item), name: action.title(for: preview.item),
                        icon: ActionIcon(action: action, icons: model.icons)
                    ) { model.open(preview, action: n) }
                }
            }
            // With nothing to read there is nothing to hand over.
            if preview.passage?.messages.isEmpty != true {
                AskButtons(
                    model: model, background: Background(number: preview.number, rows: [preview.row]),
                    label: "Ask about it in", anchor: Self.ask)
            }
        }
        .padding(.leading, 16)
        .padding(.trailing, 10)
        .padding(.vertical, 12)
    }

    private var facts: String {
        ([preview.item.source, preview.item.age.isEmpty ? "" : Row.when(preview.item.age)] + preview.item.tags)
            .filter { !$0.isEmpty }.joined(separator: "  ·  ")
    }

    /// Why a place is missing from the buttons, and what none of them can do.
    private var footnote: String {
        var lines = preview.limits
        let chat = preview.actions.contains { ["App", "Web", "Terminal", "Go to"].contains($0.label) }
        if chat && !(preview.passage?.messages.isEmpty ?? true) {
            lines.append("Apps and websites open a chat at its end, not at this passage.")
        }
        return lines.joined(separator: " ")
    }

    @ViewBuilder private var content: some View {
        if let passage = preview.passage {
            if passage.messages.isEmpty {
                Notice(
                    title: "Nothing to show", symbol: "text.page.slash", lucide: "file-text",
                    text: passage.note.isEmpty ? "Open it to read it." : passage.note)
            } else {
                VStack(spacing: 0) {
                    if preview.places.count > 0 || !passage.note.isEmpty { bar(passage) }
                    messages(passage)
                }
            }
        } else {
            Waiting()
        }
    }

    private func bar(_ passage: Passage) -> some View {
        HStack(spacing: 2) {
            Text(passage.note.isEmpty ? counter(passage) : passage.note)
                .font(look.detail)
                .foregroundStyle(look.quiet)
                .monospacedDigit()
                .frame(maxWidth: .infinity, alignment: .leading)
            if preview.places.count > 1 {
                IconButton(name: "Previous match  ⇧⌘G") { preview.step(-1) } icon: { chevron("chevron.up") }
                IconButton(name: "Next match  ⌘G") { preview.step(1) } icon: { chevron("chevron.down") }
            }
        }
        .padding(.leading, 16)
        .padding(.trailing, 10)
        .frame(minHeight: 32)
    }

    private func chevron(_ name: String) -> some View {
        Glyph(symbol: name, lucide: name.replacingOccurrences(of: ".", with: "-"), size: 11, weight: .semibold)
    }

    private func counter(_ passage: Passage) -> String {
        let shown = preview.places.count
        if passage.hits == 1 { return "1 match" }
        return "Match \(preview.place) of \(shown)" + (passage.hits > shown ? ", the best of \(passage.hits)" : "")
    }

    private func messages(_ passage: Passage) -> some View {
        ScrollViewReader { scroll in
            ScrollView {
                // All at once, so that scrolling to a message knows where it is.
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(Array(passage.messages.enumerated()), id: \.offset) { n, message in
                        if let count = message.skipped {
                            Gap(count: count, parts: passage.messages.contains { $0.who == "" })
                        } else {
                            MessageView(
                                message: message, speaker: speaker(n, passage), terms: preview.terms,
                                quote: preview.quote, current: n == preview.at && message.hit == true)
                        }
                    }
                }
                .padding(.vertical, 8)
            }
            .defaultScrollAnchor(.top)
            .onAppear { scroll.scrollTo(preview.at, anchor: .center) }
            .onChange(of: preview.reveal) {
                withAnimation(look.fade) { scroll.scrollTo(preview.at, anchor: .center) }
            }
        }
        // A new passage starts over, without sliding there from the last one.
        .id(ObjectIdentifier(preview))
    }

    /// Who wrote this, unless it is the same as right before.
    private func speaker(_ n: Int, _ passage: Passage) -> String {
        let who = passage.messages[n].who ?? ""
        if n > 0, passage.messages[n - 1].who == who { return "" }
        switch who {
        case "user": return "You"
        case "assistant": return ["Claude Code": "Claude", "Claude Cloud": "Claude"][preview.item.source] ?? preview.item.source
        case "other": return "Automatic message"
        default: return ""
        }
    }
}

private struct Gap: View {
    let count: Int
    let parts: Bool
    @Environment(\.look) private var look

    var body: some View {
        HStack(spacing: 8) {
            line
            Text("\(count) \(parts ? "paragraph" : "message")\(count == 1 ? "" : "s")")
                .font(.system(size: 11))
                .foregroundStyle(look.quiet)
                .monospacedDigit()
                .fixedSize()
            line
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 8)
        .accessibilityLabel("\(count) left out")
    }

    private var line: some View { Rectangle().fill(look.line).frame(height: 1) }
}

private struct MessageView: View {
    let message: Passage.Message
    let speaker: String
    let terms: [String]
    let quote: String
    let current: Bool
    @Environment(\.look) private var look

    var body: some View {
        VStack(alignment: .leading, spacing: 3) {
            if !speaker.isEmpty {
                HStack(spacing: 6) {
                    Text(speaker).font(look.label)
                    if let when = message.when, when > 0 {
                        Text(Date(timeIntervalSince1970: Double(when)), format: .dateTime.month().day().hour().minute())
                            .font(.system(size: 11))
                            .foregroundStyle(look.quiet)
                    }
                }
            }
            Text(Prose.render(message.text ?? "", terms: terms, quote: quote, color: look.mark))
                .font(look.text)
                .lineSpacing(2.5)
                .foregroundStyle(message.hit == true ? look.strong : look.quiet)
                .textSelection(.enabled)
                .fixedSize(horizontal: false, vertical: true)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.leading, 16)
        .padding(.trailing, 14)
        .padding(.vertical, 7)
        .background {
            if current {
                ZStack(alignment: .leading) {
                    look.hover
                    Rectangle().fill(look.bar).frame(width: 3)
                }
            }
        }
    }
}

/// Lines in place of text that is still being read. Short waits show nothing.
private struct Waiting: View {
    @State private var late = false
    @Environment(\.look) private var look

    var body: some View {
        VStack {
            if late { if look.shad { ShadSpinner() } else { ProgressView().controlSize(.small) } }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .task {
            try? await Task.sleep(for: .seconds(0.25))
            late = true
        }
        .accessibilityLabel("Loading")
    }
}

/// A button that names the place it opens, next to its icon.
private struct OpenButton: View {
    let text: String
    let name: String
    let icon: ActionIcon
    let action: () -> Void
    @Environment(\.look) private var look

    var body: some View {
        Group {
            if look.shad {
                Button(action: action) {
                    icon.frame(width: 24, height: 20)
                    Text(text)
                }
                .buttonStyle(.shad(.outline, .sm))
            } else {
                filled
            }
        }
        .named(name)
        .accessibilityLabel(name)
    }

    private var filled: some View {
        Button(action: action) {
            HStack(spacing: 5) {
                icon.frame(width: 24, height: 20)
                Text(text).font(.system(size: 12, weight: .medium)).lineLimit(1)
            }
            .padding(.leading, 5)
            .padding(.trailing, 9)
            .frame(height: 28)
            .background(look.control, in: .soft(look.small))
        }
        .buttonStyle(QuietButton())
    }
}

/// Views in a row that goes on below when it is full.
private struct Flow: SwiftUI.Layout {
    let spacing: CGFloat

    private func places(_ width: CGFloat, _ subviews: Subviews) -> (points: [CGPoint], size: CGSize) {
        var (points, at, height, widest) = ([CGPoint](), CGPoint.zero, CGFloat(0), CGFloat(0))
        for view in subviews {
            let size = view.sizeThatFits(.unspecified)
            if at.x > 0 && at.x + size.width > width { at = CGPoint(x: 0, y: at.y + height + spacing) }
            points.append(at)
            widest = max(widest, at.x + size.width)
            at.x += size.width + spacing
            height = size.height
        }
        return (points, CGSize(width: widest, height: at.y + height))
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        places(proposal.width ?? .infinity, subviews).size
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (view, point) in zip(subviews, places(bounds.width, subviews).points) {
            view.place(at: CGPoint(x: bounds.minX + point.x, y: bounds.minY + point.y), proposal: .unspecified)
        }
    }
}

/// Turns the Markdown that agents write into text, and marks the words searched for.
enum Prose {
    static func render(_ source: String, terms: [String], quote: String = "", color: Color = Look().mark) -> AttributedString {
        var out = AttributedString()
        var code = false
        for (n, line) in source.components(separatedBy: "\n").enumerated() {
            let bare = line.trimmingCharacters(in: .whitespaces)
            if bare.hasPrefix("```") {
                code.toggle()
                continue
            }
            if n > 0 && !out.characters.isEmpty { out += AttributedString("\n") }
            if code {
                var part = AttributedString(line)
                part.font = .system(size: 12, design: .monospaced)
                out += part
            } else {
                out += inline(line, bare)
            }
        }
        mark(&out, terms: terms, quote: quote, color: color)
        return out
    }

    private static func inline(_ line: String, _ bare: String) -> AttributedString {
        if bare == ">" || bare.hasPrefix("> ") {
            let said = String(bare.dropFirst(2))
            var out = AttributedString("▎ ")
            out.foregroundColor = Color.secondary.opacity(0.6)
            return out + inline(said, said)
        }
        var line = line
        let heading = bare.prefix { $0 == "#" }.count
        let titled = (1...6).contains(heading) && bare.dropFirst(heading).first == " "
        if titled {
            line = String(bare.dropFirst(heading + 1))
        } else if bare.hasPrefix("- ") || bare.hasPrefix("* ") {
            line = line.prefix { $0 == " " } + "•  " + bare.dropFirst(2)
        }
        let options = AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace)
        var out = (try? AttributedString(markdown: line, options: options)) ?? AttributedString(line)
        if titled { out.font = .system(size: 13, weight: .semibold) }
        for run in out.runs {
            // Text from a chat must not open anything but a website.
            if let link = run.link, !["https", "http"].contains(link.scheme ?? "") { out[run.range].link = nil }
            if run.inlinePresentationIntent?.contains(.code) == true {
                out[run.range].font = .system(size: 12, design: .monospaced)
            }
        }
        return out
    }

    private static func mark(_ text: inout AttributedString, terms: [String], quote: String, color: Color) {
        if !quote.isEmpty, let range = text.range(of: quote) ?? text.range(of: String(quote.prefix(60))) {
            text[range].backgroundColor = color
        }
        let plain = String(text.characters)
        for range in matches(plain, terms) {
            let start = text.characters.index(text.startIndex, offsetBy: range.lowerBound)
            let end = text.characters.index(start, offsetBy: range.count)
            text[start..<end].backgroundColor = color
        }
    }

    /// Where a word starts with one of the terms, in characters. Short terms have to be
    /// the whole word if there are others, as in src/preview.rs.
    static func matches(_ text: String, _ terms: [String]) -> [Range<Int>] {
        let letters = text.map { $0.lowercased() }
        let word = text.map { $0.isLetter || $0.isNumber }
        let terms = terms.map { $0.map(String.init) }.filter { !$0.isEmpty }.sorted { $0.count > $1.count }
        var out: [Range<Int>] = []
        for i in letters.indices where word[i] && (i == 0 || !word[i - 1]) {
            let hit = terms.first { term in
                let end = i + term.count
                return end <= letters.count && letters[i..<end].elementsEqual(term)
                    && (terms.count == 1 || term.count > 2 || end == letters.count || !word[end])
            }
            if let hit { out.append(i..<(i + hit.count)) }
        }
        return out
    }
}
