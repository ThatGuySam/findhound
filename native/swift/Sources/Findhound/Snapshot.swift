import AppKit
import SwiftUI

/// Draws the window into a PNG without showing it: `Findhound --snap out.png`.
/// FINDHOUND_QUERY, FINDHOUND_KEYS, FINDHOUND_VIEW=settings and FINDHOUND_LOOK=light set the scene.
/// FINDHOUND_PREVIEW previews that row, and FINDHOUND_SIZE=1000x680 sets the size.
/// FINDHOUND_SET=start-over presses the setting with that ID.
@MainActor enum Snapshot {
    static func write(to path: String) {
        let env = ProcessInfo.processInfo.environment
        let app = NSApplication.shared
        app.setActivationPolicy(.prohibited)
        app.appearance = NSAppearance(named: env["FINDHOUND_LOOK"] == "light" ? .aqua : .darkAqua)
        let model = Model(query: env["FINDHOUND_QUERY"] ?? "")
        let page = env["FINDHOUND_VIEW"] == "settings"
        let kit = env["FINDHOUND_VIEW"] == "kit"
        let sides = (env["FINDHOUND_SIZE"] ?? "").split(separator: "x").compactMap { Double($0) }
        let usual = page ? NSSize(width: 500, height: 640) : NSSize(width: 760, height: 600)
        let size = sides.count == 2 ? NSSize(width: sides[0], height: sides[1]) : usual
        let window = kit
            ? window(ShadGallery(), size: size, tall: false)
            : page
            ? window(SettingsView(model: model), size: size, tall: false)
            : window(MainView(model: model), size: size, tall: true)
        let host = window.contentView!
        settle(0.4)
        if env["FINDHOUND_SLOW"] == nil {
            for _ in 0..<100 {
                if case .loading = model.phase { settle(0.05) } else { break }
            }
        }
        for key in (env["FINDHOUND_KEYS"] ?? "").split(separator: " ") {
            if key == "down" { model.move(1) }
            if key == "up" { model.move(-1) }
        }
        if let row = env["FINDHOUND_PREVIEW"].flatMap(Int.init), model.hits.indices.contains(row) {
            model.picked = row
            model.showPicked()
            for _ in 0..<100 where model.preview?.passage == nil { settle(0.05) }
        }
        if let row = env["FINDHOUND_HOVER"].flatMap(Int.init) {
            model.hovered = row
            model.pointing = true
        }
        if env["FINDHOUND_FILLING"] != nil { model.filling = true }
        // A menu of the shadcn look. The standard ones are windows of their own.
        if env["FINDHOUND_MENU"] == "actions" { Footer.openActions(model) }
        if env["FINDHOUND_MENU"] == "ask", let background = model.background {
            for _ in 0..<200 where model.chatApps.isEmpty { settle(0.05) }
            model.askMenu(background, at: Footer.ask)
        }
        if env["FINDHOUND_REACH"] != nil {
            for _ in 0..<200 where model.chatApps.isEmpty { settle(0.05) }
            model.reaching = model.background
        }
        // The label of a button, with its middle in points from the window's top left.
        if let label = env["FINDHOUND_LABEL"]?.split(separator: ",", maxSplits: 2), label.count == 3,
            let x = Double(label[0]), let y = Double(label[1])
        {
            let frame = CGRect(x: x - 15, y: y - 14, width: 30, height: 28)
            model.labels.point(at: .init(id: UUID(), text: String(label[2]), frame: frame))
        }
        if page, let id = env["FINDHOUND_SET"] {
            for _ in 0..<200 where model.settings.isEmpty { settle(0.05) }
            if let setting = model.settings.first(where: { $0.id == id }) { model.set(setting, to: "") }
        }
        // A label waits before it fades in.
        settle(page ? 2 : env["FINDHOUND_LABEL"] == nil ? 0.4 : 1)
        let view = host.superview ?? host
        let scale = CGFloat(2)
        let image = NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: Int(view.bounds.width * scale),
            pixelsHigh: Int(view.bounds.height * scale), bitsPerSample: 8, samplesPerPixel: 4,
            hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0,
            bitsPerPixel: 0)!
        image.size = view.bounds.size
        view.cacheDisplay(in: view.bounds, to: image)
        do {
            try image.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: path))
        } catch {
            FileHandle.standardError.write(Data("Could not save \(path): \(error.localizedDescription)\n".utf8))
            exit(1)
        }
    }

    /// A window like the app's own, which is never shown.
    static func window(_ root: some View, size: NSSize, tall: Bool) -> NSWindow {
        let window = NSWindow(
            contentRect: NSRect(origin: .zero, size: size),
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
            backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.titlebarAppearsTransparent = true
        window.titleVisibility = .hidden
        let host = NSHostingView(rootView: tall ? AnyView(root.tallTitleBar()) : AnyView(root))
        host.sizingOptions = []
        if tall {
            host.sceneBridgingOptions = .toolbars
            window.toolbarStyle = .unified
        }
        window.contentView = host
        window.setContentSize(size)
        return window
    }

    private static func settle(_ seconds: Double) {
        RunLoop.main.run(until: Date().addingTimeInterval(seconds))
    }
}
