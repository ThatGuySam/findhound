import AppKit
import Observation

/// What the window shows and what a press means. native/search.rs holds the same rules
/// for Rune and GPUI, and native/README.md explains them under "Opening and loading".
@MainActor @Observable
final class Model {
    /// A press this soon after the list changes was aimed at what was there before.
    /// Nobody can see a new row, move to it and press in this time.
    static let late: TimeInterval = 0.2
    /// How often to ask again while a search waits.
    static let retry: TimeInterval = 0.05

    enum Phase: Equatable {
        case results
        /// Placeholders stand in for the results. Leaving out other computers may help.
        case loading(others: Bool)
        case failed
    }

    /// A list that is, or was, on screen.
    struct Shown {
        var since: TimeInterval
        var number: Int
        var hits: [Item] = []
        var phase = Phase.results
        var layout = Layout(rows: 0)
        var offset: CGFloat = 0
    }

    enum Aim: Equatable {
        case open(number: Int, row: Int, action: Int)
        case thisDevice
        case nothing
    }

    struct Press {
        var at: TimeInterval
        /// Distance from the top of the list area.
        var y: CGFloat
    }

    var query = "" {
        didSet { if query != oldValue { search() } }
    }
    private(set) var now = Shown(since: 0, number: 0)
    /// Lists that were on screen until a moment ago, oldest first.
    @ObservationIgnored private(set) var past: [Shown] = []
    var picked = 0
    var hovered: Int?
    /// Whether the mouse moved last, rather than the keys. Only then does hover show.
    var pointing = true
    /// Goes up when the list should scroll to the picked row, or to the top.
    private(set) var reveal = 0
    private(set) var toTop = 0

    var settings: [Setting] = []
    var settingsFailed = false
    /// The setting that is being applied, for those that take a while.
    private(set) var applying: String?
    /// The list changes soon without a new search, because the index was replaced.
    @ObservationIgnored private var expecting: TimeInterval = 0
    @ObservationIgnored let icons = Icons()
    @ObservationIgnored let labels = Labels()
    /// What floats above the window in the shadcn look.
    @ObservationIgnored let popups = Popups()
    /// Set in Settings and shared with the other apps.
    private(set) var look = Look()
    /// What is shown next to the list. See Preview.swift.
    var preview: Preview?
    @ObservationIgnored var reading: Process?
    @ObservationIgnored var following: Task<Void, Never>?
    private(set) var iconsLoaded = 0
    /// Where a new chat can start, in the order to show them. See Handoff.swift.
    var chatApps = SavedApps.load() {
        didSet { if chatApps != oldValue { SavedApps.save(chatApps) } }
    }
    /// The app that is being opened with a new chat.
    var starting: String?
    /// More conversations are still being added to a new index.
    var filling = false
    /// What the pointed at button would hand over.
    var reaching: Background?

    @ObservationIgnored var offset: CGFloat = 0
    @ObservationIgnored var listFrame = CGRect.zero
    @ObservationIgnored var pressed: Press?
    @ObservationIgnored private(set) var held = false
    @ObservationIgnored private var released: TimeInterval = 0
    /// Return was pressed before the results were there. Holds the action to run.
    @ObservationIgnored private var queued: Int?
    @ObservationIgnored private var asking = false
    @ObservationIgnored private var wanted: String?
    @ObservationIgnored private var run = 0
    @ObservationIgnored let engine = Engine()

    nonisolated static var clock: TimeInterval { ProcessInfo.processInfo.systemUptime }

    init(query: String = "") {
        self.query = query
        if let kit = engine.ask("kit", within: 0.5) { look = Self.look(kit) }
        asking = true
        // The palette reads the newest items in a few milliseconds, so the window can
        // open with them in place.
        engine.search(query, within: 0.25) { reply in
            MainActor.assumeIsolated { self.receive(reply, for: query) }
        }
        loadChatApps()
    }

    private static func look(_ kit: String) -> Look {
        Look(shad: kit.trimmingCharacters(in: .whitespacesAndNewlines) == "shadcn")
    }

    var hits: [Item] { now.hits }
    var phase: Phase { now.phase }
    /// Nothing is there yet, because the index is being filled for the first time.
    var firstRead: Bool { hits.count == 1 && hits[0].isFirstRead }
    var current: Item? { hits.indices.contains(picked) ? hits[picked] : nil }
    var showsHover: Bool { pointing }

    // MARK: Searching

    func search() {
        queued = nil
        wanted = query
        pump()
    }

    private func pump() {
        guard !asking, let query = wanted else { return }
        wanted = nil
        asking = true
        engine.search(query) { reply in
            DispatchQueue.main.async {
                MainActor.assumeIsolated { self.receive(reply, for: query) }
            }
        }
    }

    private func receive(_ reply: Engine.Reply?, for asked: String) {
        asking = false
        // The first launch of a packaged app draws the icons before it answers.
        if icons.isEmpty {
            icons.loadAll()
            iconsLoaded += 1
        }
        // Someone typed on, so go straight to the latest search.
        if wanted != nil { return pump() }
        var next = Shown(since: Self.clock, number: reply?.number ?? 0)
        if let reply {
            let lines = reply.text.split(separator: "\n")
            if let first = lines.first, first.hasPrefix("\tloading\t") {
                next.phase = .loading(others: first.hasSuffix("1"))
            } else {
                next.hits = lines.compactMap(Item.init(line:))
                if next.hits.count != lines.count {
                    next.phase = .failed
                    next.hits = []
                }
            }
        } else {
            next.phase = .failed
        }
        // Results replace the placeholders once, and not under a pressed mouse button.
        // The click itself can arrive just after the button comes up.
        if case .loading = now.phase, asked == shownQuery {
            if next.phase == now.phase || held || Self.clock - released < Self.retry {
                now.number = next.number
                return askAgain()
            }
        }
        let reading = next.hits.count == 1 && next.hits[0].isFirstRead
        if reading || Self.clock < expecting { lookAgain() }
        // Nothing new, so leave the list and what is picked in it alone.
        if asked == shownQuery, now.phase == .results, next.phase == .results, reply?.run == run,
            next.hits == now.hits, firstRead || Self.clock < expecting
        {
            now.number = next.number
            return
        }
        if let reply, reply.run != run {
            past = []
            run = reply.run
        } else if now.number > 0 {
            now.offset = offset
            past.append(now)
        }
        // Keep the lists shown within the last moment and the one before them.
        let first = past.firstIndex { next.since - $0.since < 2 * Self.late } ?? past.count
        past.removeFirst(max(0, first - 1))
        let blank = asked.allSatisfy(\.isWhitespace)
        if case .loading = next.phase {
            next.layout = Layout(rows: Layout.placeholders + 1)
        } else {
            next.layout = Layout(next.hits, grouped: blank)
        }
        if firstRead && !reading && !next.hits.isEmpty { fill() }
        shownQuery = asked
        now = next
        picked = 0
        offset = 0
        toTop += 1
        follow()
        if case .loading = next.phase {
            askAgain()
        } else if let action = queued {
            queued = nil
            enter(action)
        }
    }
    @ObservationIgnored private var shownQuery: String?

    private func askAgain() {
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.retry) {
            MainActor.assumeIsolated {
                guard case .loading = self.now.phase, !self.asking, self.wanted == nil else { return }
                self.wanted = self.query
                self.pump()
            }
        }
    }

    /// The first results show up by themselves, as does an index that was put back.
    private func lookAgain() {
        looking?.cancel()
        looking = Task { [weak self] in
            try? await Task.sleep(for: .seconds(1))
            guard let self, !Task.isCancelled, !self.asking, self.wanted == nil else { return }
            self.wanted = self.query
            self.pump()
        }
    }
    @ObservationIgnored private var looking: Task<Void, Never>?

    /// The first results are there, and the rest follow for a minute or two.
    private func fill() {
        filling = true
        engine.ask("reading") { reply in
            let going = reply?.hasPrefix("1") == true
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    if going { return DispatchQueue.main.asyncAfter(deadline: .now() + 2) { MainActor.assumeIsolated { self.fill() } } }
                    self.filling = false
                    // Show the rest, unless someone is already using the list.
                    if self.picked == 0, self.offset < 1, self.preview == nil { self.search() }
                }
            }
        }
    }

    // MARK: Keys

    func move(_ by: Int) {
        guard !hits.isEmpty else { return }
        pick((picked + by + hits.count) % hits.count)
    }

    /// Page keys stop at the ends instead of starting over.
    func page(_ by: Int) {
        guard !hits.isEmpty else { return }
        pick(min(max(picked + by, 0), hits.count - 1))
    }

    private func pick(_ row: Int) {
        picked = row
        pointing = false
        labels.leave()
        reveal += 1
        follow()
    }

    /// Return always means the latest search, so it waits if the results are not there yet.
    var canComplete: Bool {
        !asking && wanted == nil && shownQuery == query && current?.actions.first?.label == "Complete"
    }

    func enter(_ action: Int) {
        if asking || wanted != nil { return queued = action }
        if case .loading = phase { return queued = action }
        open(number: now.number, row: picked, action: action)
    }

    // MARK: Presses

    /// The mouse button went down or up. The point is in the window, from its top left.
    func press(down: Bool, at point: CGPoint, time: TimeInterval = Model.clock) {
        held = down
        if down {
            pressed = Press(at: time, y: point.y - listFrame.minY)
        } else {
            released = time
        }
    }

    /// A click on a row that is on screen now, or on one of its buttons.
    func click(row: Int, button: Int? = nil) {
        let aim = aim(takePress(), row: row, button: button)
        switch aim {
        case .open(let number, let row, let action):
            let list = past.last { $0.number == number } ?? now
            // A click shows what it is about. A second one opens it, as Return does.
            if button == nil, list.hits.indices.contains(row), list.hits[row].readable,
                Self.clicks < 2
            {
                if number == now.number { picked = row }
                return show(number: number, row: row, item: list.hits[row])
            }
            open(number: number, row: row, action: action)
        case .thisDevice: thisDevice()
        case .nothing: break
        }
    }

    /// Only mouse events have a count. Asking any other kind, such as a key, throws.
    private static var clicks: Int {
        guard let event = NSApp?.currentEvent, [.leftMouseDown, .leftMouseUp].contains(event.type) else { return 1 }
        return event.clickCount
    }

    /// A click on Search this device only.
    func clickThisDevice() { click(row: Layout.placeholders) }

    private func takePress() -> Press {
        defer { pressed = nil }
        // A press that was let go elsewhere has nothing to do with this click, which can
        // also come from the keyboard.
        if let pressed, held || Self.clock - released <= Self.late { return pressed }
        return Press(at: Self.clock, y: -1)
    }

    /// What a press was for. It counts for what was there when the button went down, if
    /// the list has just changed.
    func aim(_ press: Press, row: Int, button: Int?) -> Aim {
        let settled = { (list: Shown) in press.at - list.since >= Self.late }
        // The latest list that had been there long enough, or else the oldest one.
        let old = settled(now) ? nil : past.last(where: settled) ?? past.first
        let list = old ?? now
        var row = row
        if let old, press.y >= 0 {
            guard let hit = old.layout.row(at: press.y + old.offset) else { return .nothing }
            row = hit
        }
        if case .loading(let others) = list.phase {
            return row == Layout.placeholders && others ? .thisDevice : .nothing
        }
        guard list.hits.indices.contains(row) else { return .nothing }
        var action = 0
        if let button {
            // Buttons line up on the right, so count from there.
            let count = pressedCount ?? button + 1
            action = max(0, list.hits[row].actions.count + button - count)
        }
        return .open(number: list.number, row: row, action: action)
    }
    /// How many buttons the clicked row has.
    @ObservationIgnored var pressedCount: Int?

    func thisDevice() {
        query = query.trimmingCharacters(in: .whitespaces) + " device:this"
        query = query.trimmingCharacters(in: .whitespaces)
    }

    func open(number: Int, row: Int, action: Int) {
        let list = past.last { $0.number == number } ?? now
        guard list.number == number, list.hits.indices.contains(row) else { return }
        let item = list.hits[row]
        guard !item.actions.isEmpty else { return }
        let action = item.actions.indices.contains(action) ? action : 0
        // Show all lists what belongs to a project, section or device.
        if ["Show all", "Complete"].contains(item.actions[action].label) {
            engine.ask("show:\(number)/\(row)") { reply in
                DispatchQueue.main.async {
                    let next = (reply ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
                    if !next.isEmpty { self.query = next }
                }
            }
            return
        }
        engine.tell("\(number)/\(row):\(action)")
    }

    // MARK: Recent searches and settings

    /// Earlier searches, newest first, with the name to show for each.
    func recent(_ then: @escaping ([(label: String, query: String)]) -> Void) {
        engine.ask("recents") { reply in
            let rows = (reply ?? "").split(separator: "\n").compactMap { line -> (String, String)? in
                let v = line.split(separator: "\t", maxSplits: 1).map(String.init)
                return v.count == 2 ? (v[0], v[1]) : nil
            }
            DispatchQueue.main.async { then(rows) }
        }
    }

    func loadSettings() { settle("settings") }

    /// Apply a change. The reply holds the settings as they now stand.
    func set(_ setting: Setting, to value: String) {
        let rebuilds = ["start-now", "bring-back"].contains(setting.name)
        if rebuilds {
            guard applying == nil else { return }
            applying = setting.id
        }
        settle("set\t\(setting.id)\t\(value)")
        // The palette follows the store within a second or two.
        if rebuilds {
            preview = nil
            expecting = .infinity
            engine.ask("kit") { _ in
                DispatchQueue.main.async {
                    self.expecting = Self.clock + 6
                    self.search()
                }
            }
        }
    }

    private func settle(_ line: String) {
        engine.ask(line) { reply in
            let rows = (reply ?? "").split(separator: "\n").compactMap(Setting.init(line:))
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    self.applying = nil
                    self.settingsFailed = rows.isEmpty
                    if !rows.isEmpty { self.settings = rows }
                    if let kit = rows.first(where: { $0.name == "kit" }) { self.look = Self.look(kit.value) }
                    // Opening settings, or adding a browser there, can draw new icons.
                    self.icons.load("apps")
                    self.iconsLoaded += 1
                }
            }
        }
    }
}
