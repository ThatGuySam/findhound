import AppKit
import SwiftUI

struct FindhoundApp: App {
    @NSApplicationDelegateAdaptor(Delegate.self) private var delegate
    private let model = Delegate.model

    var body: some Scene {
        Window("Findhound", id: "main") {
            MainView(model: model)
                .containerBackground(.thickMaterial, for: .window)
                // An empty toolbar makes the title bar as tall as the search row, so the
                // window's buttons line up with it.
                .toolbar { ToolbarItem { Color.clear.frame(width: 0, height: 0) } }
                .toolbarBackgroundVisibility(.hidden, for: .windowToolbar)
        }
        .windowStyle(.hiddenTitleBar)
        .windowToolbarStyle(.unified)
        .defaultSize(width: 760, height: 580)
        .defaultPosition(UnitPoint(x: 0.5, y: 0.3))
        .commands {
            CommandGroup(replacing: .newItem) {}
            CommandMenu("Search") {
                Button("Find") { SearchField.focus() }.keyboardShortcut("f")
                Button("Recent Searches") { model.showRecent(at: MainView.recent) }.keyboardShortcut("y")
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
        query: ProcessInfo.processInfo.environment["RECALL_QUERY"] ?? "")

    func applicationWillFinishLaunching(_ note: Notification) {
        // The buttons are icons, so their names show quickly.
        UserDefaults.standard.register(defaults: ["NSInitialToolTipDelay": 250])
        NSWindow.allowsAutomaticWindowTabbing = false
    }

    func applicationDidFinishLaunching(_ note: Notification) {
        let kinds: NSEvent.EventTypeMask = [.leftMouseDown, .leftMouseUp, .mouseMoved, .scrollWheel]
        NSEvent.addLocalMonitorForEvents(matching: kinds) { event in
            MainActor.assumeIsolated { Self.track(event) }
            return event
        }
    }

    @MainActor private static func track(_ event: NSEvent) {
        switch event.type {
        case .leftMouseDown, .leftMouseUp:
            let height = event.window?.contentView?.bounds.height ?? 0
            let point = CGPoint(x: event.locationInWindow.x, y: height - event.locationInWindow.y)
            model.press(down: event.type == .leftMouseDown, at: point, time: event.timestamp)
        default:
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
