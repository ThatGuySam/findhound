import AppKit
import SwiftUI

/// Draws the window into a PNG without showing it: `Findhound --snap out.png`.
/// RECALL_QUERY, RECALL_KEYS, RECALL_VIEW=settings and RECALL_LOOK=light set the scene.
@MainActor enum Snapshot {
    static func write(to path: String) {
        let env = ProcessInfo.processInfo.environment
        let app = NSApplication.shared
        app.setActivationPolicy(.prohibited)
        app.appearance = NSAppearance(named: env["RECALL_LOOK"] == "light" ? .aqua : .darkAqua)
        let model = Model(query: env["RECALL_QUERY"] ?? "")
        let page = env["RECALL_VIEW"] == "settings"
        let root = page ? AnyView(SettingsView(model: model)) : AnyView(MainView(model: model))
        let size = page ? NSSize(width: 500, height: 640) : NSSize(width: 760, height: 580)
        let window = NSWindow(
            contentRect: NSRect(origin: .zero, size: size),
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
            backing: .buffered, defer: false)
        window.titlebarAppearsTransparent = true
        window.titleVisibility = .hidden
        if !page {
            window.toolbar = NSToolbar()
            window.toolbarStyle = .unified
        }
        let host = NSHostingView(rootView: root)
        host.sizingOptions = []
        window.contentView = host
        window.setContentSize(size)
        settle(0.4)
        if env["RECALL_SLOW"] == nil {
            for _ in 0..<100 {
                if case .loading = model.phase { settle(0.05) } else { break }
            }
        }
        for key in (env["RECALL_KEYS"] ?? "").split(separator: " ") {
            if key == "down" { model.move(1) }
            if key == "up" { model.move(-1) }
        }
        if let row = env["RECALL_HOVER"].flatMap(Int.init) {
            model.hovered = row
            model.pointing = true
        }
        settle(page ? 2 : 0.4)
        let view = host.superview ?? host
        let scale = CGFloat(2)
        let image = NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: Int(view.bounds.width * scale),
            pixelsHigh: Int(view.bounds.height * scale), bitsPerSample: 8, samplesPerPixel: 4,
            hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0,
            bitsPerPixel: 0)!
        image.size = view.bounds.size
        view.cacheDisplay(in: view.bounds, to: image)
        try! image.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: path))
    }

    private static func settle(_ seconds: Double) {
        RunLoop.main.run(until: Date().addingTimeInterval(seconds))
    }
}
