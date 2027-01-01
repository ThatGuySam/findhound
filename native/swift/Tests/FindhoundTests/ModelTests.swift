import AppKit
import XCTest

@testable import Findhound

/// Run with FINDHOUND_DEMO=1 and FINDHOUND_FINDER set to a built finder.
@MainActor final class ModelTests: XCTestCase {
    private func wait(_ model: Model, _ done: (Model) -> Bool) {
        let end = Date().addingTimeInterval(8)
        while !done(model) && Date() < end { RunLoop.main.run(until: Date().addingTimeInterval(0.01)) }
        XCTAssertTrue(done(model))
    }

    private func sleep(_ seconds: Double) { RunLoop.main.run(until: Date().addingTimeInterval(seconds)) }

    private func model() -> Model {
        let model = Model()
        model.listFrame = CGRect(x: 0, y: 53, width: 760, height: 480)
        wait(model) { !$0.hits.isEmpty }
        return model
    }

    /// The middle of a row, from the top of the list area.
    private func y(_ row: Int, _ layout: Layout) -> CGFloat {
        (0..<4000).map(CGFloat.init).first { layout.row(at: $0) == row }! + Layout.row / 2
    }

    func testRowsOfThePalette() throws {
        let line = "Café venue\tOpen in Rex  ·  Codex  ·  2d  ·  settled  ·  3d prints\tGo to\tApp\t\tk1\t\tgo-codex,app-codex,,,6-11,Go to its open tab in Rex,App,,\t"
        let item = try XCTUnwrap(Item(line: line[...]))
        XCTAssertEqual(item.source, "Codex")
        XCTAssertEqual(item.open, "Rex")
        XCTAssertEqual(item.age, "2d")
        XCTAssertEqual(item.tags, ["settled", "3d prints"])
        XCTAssertEqual(item.pieces.map(\.text), ["Café ", "venue"])
        XCTAssertEqual(item.pieces.map(\.matched), [false, true])
        XCTAssertEqual(item.actions.map { $0.title(for: item) }, ["Go to its open tab in Rex", "Open in Codex"])
        let tab = try XCTUnwrap(Item(line: "Server\tOpen in Rex\tGo to\t\t\tk\t\tgo-rex,,,,,,,,\t"))
        XCTAssertEqual([tab.source, tab.open], ["Rex", "Rex"])
        XCTAssertNil(Item(line: "too\tshort"))
        let tall = try XCTUnwrap(Item(line: "Plan\tCodex  ·  2d\tApp\t\t\tk\t\tapp-codex,,,,,App,,,\t\t…ask Anna\t7-11"))
        XCTAssertEqual(tall.excerptPieces.map(\.text), ["…ask ", "Anna"])
        let layout = Layout([tab, tall, tab], grouped: false)
        XCTAssertEqual(layout.entries, [.row(0), .tall(1), .row(2)])
        XCTAssertEqual(layout.row(at: Layout.inset + Layout.row + Layout.tall - 1), 1)
        XCTAssertEqual(layout.row(at: Layout.inset + Layout.row + Layout.tall + 1), 2)
    }

    func testQuotesAndTheFirstRead() {
        XCTAssertEqual(String(Prose.render("> Hello **you**\n>", terms: []).characters), "▎ Hello you\n▎ ")
        let first = Item(line: "Reading your conversations for the first time\tType again\t\t\t\t\t\t,,,,\t\t\t")
        XCTAssertEqual(first?.isFirstRead, true)
        XCTAssertEqual(Item(line: "Reading your conversations\tCodex\tApp\t\t\tk\t\t,,,,\t")?.isFirstRead, false)
    }

    func testWhatANewChatGets() {
        let model = model()
        wait(model) { !$0.chatApps.isEmpty }
        XCTAssertEqual(model.chatApps.first?.id, "claude")
        XCTAssertEqual(model.chatApps.filter(\.pinned).count, 1)
        XCTAssertEqual(model.background.map { [$0.rows.count, $0.found ? 1 : 0] }, [1, 0])
        model.query = "venue"
        wait(model) { $0.background?.found == true }
        let background = model.background!
        XCTAssertLessThanOrEqual(background.rows.count, Model.most)
        XCTAssertTrue(background.rows.allSatisfy { model.hits[$0].readable })
        let copied = ChatApp(id: "x", name: "Other", icon: "", fills: false)
        XCTAssertTrue(background.title(copied).hasPrefix("Copy "))
        // Sample data opens nothing.
        model.start(model.chatApps[0], with: background)
        XCTAssertEqual(model.starting, "claude")
        wait(model) { $0.starting == nil }
    }

    func testLucideDrawsInsideItsBox() {
        for name in Lucide.shapes.keys {
            let box = Lucide.path(name).boundingRect
            XCTAssertGreaterThan(box.width + box.height, 4, name)
            XCTAssertTrue(CGRect(x: 0, y: 0, width: 24, height: 24).contains(box), "\(name) \(box)")
        }
    }

    func testHeadingsOnlyWhenInOrder() {
        func item(_ age: String) -> Item { Item(line: "T\tCodex  ·  \(age)\t\t\t\tk\t\t,,,,\t")! }
        let sorted = Layout([item("today"), item("2d"), item("3d")], grouped: true)
        XCTAssertEqual(sorted.entries, [.header("Today"), .row(0), .header("Past week"), .row(1), .row(2)])
        XCTAssertEqual(sorted.row(at: Layout.inset + 1), nil)
        XCTAssertEqual(sorted.row(at: Layout.inset + Layout.header + 1), 0)
        var open = [item("today"), item("2d")]
        open[1].open = "Rex"
        XCTAssertEqual(
            Layout(open, grouped: true).entries, [.header("Today"), .row(0), .header("Past week"), .row(1)])
        XCTAssertEqual(
            Layout(open.reversed(), grouped: true).entries,
            [.header("Open now"), .row(0), .header("Today"), .row(1)])
        let mixed = Layout([item("today"), item("2d"), item("today")], grouped: true)
        XCTAssertEqual(mixed.entries, [.row(0), .row(1), .row(2)])
    }

    func testSearchAndKeys() {
        let model = model()
        model.move(-1)
        XCTAssertEqual(model.picked, model.hits.count - 1)
        model.query = "zzzzzzabsent8438581"
        wait(model) { $0.hits.isEmpty }
        XCTAssertEqual(model.phase, .results)
        // Typing fast ends with the last search.
        for query in ["c", "co", "conference"] { model.query = query }
        wait(model) { !$0.hits.isEmpty }
        XCTAssertTrue(model.hits.contains { $0.marks.isEmpty == false })
    }

    func testLateClicks() throws {
        try XCTSkipIf(ProcessInfo.processInfo.environment["FINDHOUND_SLOW"] != nil)
        let model = model()
        sleep(Model.late)
        let old = model.now
        model.query = "conference"
        wait(model) { $0.now.number > old.number }
        let new = model.now
        let press = { (after: Double, row: Int) in
            Model.Press(at: new.since + after, y: self.y(row, old.layout))
        }
        // Just after the change, the press was aimed at the first list. Later it was not.
        XCTAssertEqual(model.aim(press(0.05, 1), row: 0, button: nil), .open(number: old.number, row: 1, action: 0))
        XCTAssertEqual(model.aim(press(0.25, 1), row: 0, button: nil), .open(number: new.number, row: 0, action: 0))
        // A press on a heading of the old list opens nothing.
        if case .header = old.layout.entries[0] {
            let heading = Model.Press(at: new.since + 0.05, y: Layout.inset + 2)
            XCTAssertEqual(model.aim(heading, row: 0, button: nil), .nothing)
        }
        // Buttons count from the right.
        model.pressedCount = 1
        let last = old.hits[1].actions.count - 1
        XCTAssertEqual(model.aim(press(0.05, 1), row: 0, button: 0), .open(number: old.number, row: 1, action: last))
    }

    func testClickPreviews() throws {
        try XCTSkipIf(ProcessInfo.processInfo.environment["FINDHOUND_SLOW"] != nil)
        let model = model()
        model.query = "conference rate"
        wait(model) { $0.hits.contains { $0.title == "Venue shortlist" } }
        sleep(Model.late)
        let row = try XCTUnwrap(model.hits.firstIndex { $0.title == "Venue shortlist" })
        model.click(row: row)
        wait(model) { $0.preview?.passage != nil }
        let preview = try XCTUnwrap(model.preview)
        XCTAssertEqual(model.picked, row)
        XCTAssertEqual(preview.terms, ["conference", "rate"])
        XCTAssertEqual(preview.places.count, 2)
        XCTAssertEqual(preview.place, 2)
        preview.step(1)
        XCTAssertEqual(preview.place, 1)
        XCTAssertFalse(preview.actions.isEmpty)
        // It follows the picked row.
        model.move(model.hits.count > row + 1 ? 1 : -1)
        wait(model) { $0.preview !== preview && $0.preview?.row == $0.picked }
        model.closePreview()
        XCTAssertNil(model.preview)
    }

    func testProse() {
        let shown = Prose.render("## Plan\n- the **Venue** [x](file:///y)\n```\nvenue = 1\n```", terms: ["ven"])
        XCTAssertEqual(String(shown.characters), "Plan\n•  the Venue x\nvenue = 1")
        XCTAssertTrue(shown.runs.allSatisfy { $0.link == nil })
        XCTAssertEqual(shown.runs.filter { $0.backgroundColor != nil }.count, 2)
        XCTAssertEqual(Prose.matches("Anna and Savannah", ["ann"]), [0..<3])
        XCTAssertEqual(Prose.matches("to do today", ["to", "do"]), [0..<2, 3..<5])
    }

    func testLabels() {
        let labels = Labels()
        let label = { (name: String) in Labels.Shown(id: UUID(), text: name, frame: .zero) }
        let (app, web) = (label("App"), label("Web"))
        labels.point(at: app)
        XCTAssertNil(labels.shown)
        sleep(Labels.delay + 0.2)
        XCTAssertEqual(labels.shown, app)
        // The next one shows at once, and the first has no say in it any more.
        labels.point(at: web)
        labels.leave(app.id)
        XCTAssertEqual(labels.shown, web)
        labels.leave()
        XCTAssertNil(labels.shown)
    }

    /// The header sits under an empty toolbar, which must not take its clicks.
    func testHeaderTakesClicks() throws {
        let window = Snapshot.window(
            MainView(model: model()), size: NSSize(width: 760, height: 580), tall: true)
        sleep(0.4)
        XCTAssertFalse(window.isVisible)
        let host = try XCTUnwrap(window.contentView)
        let frame = try XCTUnwrap(host.superview)
        XCTAssertNotNil(window.toolbar)
        XCTAssertEqual(host.bounds.height - window.contentLayoutRect.height, 52)
        for (name, x) in [("field", 300.0), ("clock", 701), ("gear", 733)] {
            let hit = frame.hitTest(NSPoint(x: x, y: frame.bounds.height - 26))
            XCTAssertTrue(hit?.isDescendant(of: host) == true, "\(name) hits \(String(describing: hit))")
            if name == "field" { XCTAssertTrue(hit is NSTextField) }
        }
    }

    func testSettings() {
        let model = model()
        model.loadSettings()
        wait(model) { !$0.settings.isEmpty }
        let browser = model.settings.first { $0.id == "browser" }!
        XCTAssertEqual(browser.value, "System default")
        model.set(browser, to: "Safari")
        wait(model) { $0.settings.first { $0.id == "browser" }?.value == "Safari" }
    }

    /// Run with FINDHOUND_SLOW=400, which loads the sample data in two steps.
    func testWaitingForOtherComputers() throws {
        try XCTSkipIf(ProcessInfo.processInfo.environment["FINDHOUND_SLOW"] == nil)
        let model = Model(query: "conference")
        model.listFrame = CGRect(x: 0, y: 53, width: 760, height: 480)
        wait(model) { $0.phase == .loading(others: true) }
        // Nothing changes under a pressed button.
        model.press(down: true, at: CGPoint(x: 10, y: 60))
        sleep(1.2)
        XCTAssertEqual(model.phase, .loading(others: true))
        model.press(down: false, at: CGPoint(x: 10, y: 60))
        wait(model) { $0.phase == .results && !$0.hits.isEmpty }

        let second = Model(query: "conference")
        second.listFrame = model.listFrame
        wait(second) { $0.phase == .loading(others: true) }
        sleep(Model.late)
        second.clickThisDevice()
        XCTAssertEqual(second.query, "conference device:this")
        wait(second) { $0.phase == .results && !$0.hits.isEmpty }
    }
}
