import AppKit
import SwiftUI

struct FindhoundApp: App {
    @NSApplicationDelegateAdaptor(Delegate.self) private var delegate
    private let model = Delegate.model

    var body: some Scene {
        Window("Findhound", id: "main") {
            MainView(model: model)
                .containerBackground(model.look.shad ? AnyShapeStyle(Shad.background) : AnyShapeStyle(.thickMaterial), for: .window)
                .tallTitleBar()
        }
        .windowStyle(.hiddenTitleBar)
        .windowToolbarStyle(.unified)
        .defaultSize(width: 760, height: 600)
        .defaultPosition(UnitPoint(x: 0.5, y: 0.3))
        .commands {
            CommandGroup(replacing: .newItem) {
                Button("New Chat with Results") {
                    if let app = model.chatApps.first, let background = model.background {
                        model.start(app, with: background)
                    }
                }
                .keyboardShortcut("n")
                .disabled(model.chatApps.isEmpty || model.background == nil)
            }
            CommandMenu("Search") {
                Button("Find") { SearchField.focus() }.keyboardShortcut("f")
                Button("Recent Searches") { model.showRecent(at: MainView.recent) }.keyboardShortcut("y")
                Divider()
                Button(model.preview == nil ? "Show Preview" : "Close Preview") {
                    if model.preview == nil { model.showPicked() } else { model.closePreview() }
                }
                .keyboardShortcut("p")
                Button("Next Match") { model.preview?.step(1) }.keyboardShortcut("g")
                Button("Previous Match") { model.preview?.step(-1) }.keyboardShortcut("g", modifiers: [.command, .shift])
                Divider()
                Button("Actions") { Footer.openActions(model) }.keyboardShortcut("k")
                ForEach(0..<4) { i in
                    Button("Run Action \(i + 1)") {
                        if let item = model.current, item.actions.indices.contains(i) { model.enter(i) }
                    }
                    .keyboardShortcut(KeyEquivalent(Character("\(i + 1)")))
                }
            }
        }
        Settings { SettingsView(model: model) }
    }
}

final class Delegate: NSObject, NSApplicationDelegate {
    @MainActor static let model = Model(
        query: ProcessInfo.processInfo.environment["FINDHOUND_QUERY"] ?? "")

    func applicationWillFinishLaunching(_ note: Notification) {
        NSWindow.allowsAutomaticWindowTabbing = false
    }

    func applicationDidFinishLaunching(_ note: Notification) {
        // The first launch prepares icons, and the terminal it came from can stay in front.
        NSApp.activate()
        let kinds: NSEvent.EventTypeMask = [
            .leftMouseDown, .leftMouseUp, .rightMouseDown, .mouseMoved, .scrollWheel, .keyDown,
        ]
        NSEvent.addLocalMonitorForEvents(matching: kinds) { event in
            MainActor.assumeIsolated { Self.takes(event) } ? nil : event
        }
    }

    /// Whether this was for a menu of the shadcn look, so nothing else should get it.
    @MainActor private static func takes(_ event: NSEvent) -> Bool {
        if event.type == .keyDown { return Popups.of(event.window)?.handle(event) ?? false }
        let second = event.type == .rightMouseDown
            || event.type == .leftMouseDown && event.modifierFlags.contains(.control)
        if second, model.look.shad, event.window === model.popups.window, model.popups.menu == nil {
            let spot = place(event)
            let y = spot.y - model.listFrame.minY + model.offset
            if model.listFrame.contains(spot), let row = model.now.layout.row(at: y) {
                model.actionsMenu(row: row, at: CGRect(origin: spot, size: .zero))
                return true
            }
        }
        if event.type != .rightMouseDown { track(event) }
        return false
    }

    /// In the window, from its top left.
    @MainActor private static func place(_ event: NSEvent) -> CGPoint {
        let height = event.window?.contentView?.bounds.height ?? 0
        return CGPoint(x: event.locationInWindow.x, y: height - event.locationInWindow.y)
    }

    @MainActor private static func track(_ event: NSEvent) {
        switch event.type {
        case .leftMouseDown, .leftMouseUp:
            model.press(down: event.type == .leftMouseDown, at: place(event), time: event.timestamp)
        default:
            // A label would stay behind when its button scrolls away.
            if event.type == .scrollWheel { model.labels.leave() }
            // Rows that move under a resting pointer do not light up.
            if !model.pointing { model.pointing = true }
        }
    }

    func applicationShouldHandleReopen(_ app: NSApplication, hasVisibleWindows: Bool) -> Bool {
        // Opening the window again starts with what is newest now.
        if !hasVisibleWindows { MainActor.assumeIsolated { Self.model.search() } }
        return true
    }

    func applicationDidBecomeActive(_ note: Notification) {
        MainActor.assumeIsolated { SearchField.focus() }
    }
}
