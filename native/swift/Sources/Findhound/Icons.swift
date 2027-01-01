import AppKit
import SwiftUI

/// App icons that native/icons.swift drew, 24 by 20 points at 3x, stacked in one sheet.
final class Icons {
    private static let size = (width: 72, height: 60)
    private var images: [String: CGImage] = [:]

    init() { loadAll() }

    var isEmpty: Bool { images.isEmpty }

    func loadAll() {
        load("index", sheet: "sheet")
        load("apps")
    }

    func load(_ index: String, sheet: String? = nil) {
        let folder = Self.folder
        let sheet = folder.appendingPathComponent("\(sheet ?? index).rgba")
        guard
            let names = try? String(
                contentsOf: folder.appendingPathComponent("\(index).txt"), encoding: .utf8),
            let data = try? Data(contentsOf: sheet, options: .mappedIfSafe)
        else { return }
        let count = Self.size.width * Self.size.height * 4
        for (i, name) in names.split(separator: "\n").enumerated() where (i + 1) * count <= data.count {
            let pixels = Data(data[i * count..<(i + 1) * count])
            let image = CGDataProvider(data: pixels as CFData).flatMap {
                CGImage(
                    width: Self.size.width, height: Self.size.height, bitsPerComponent: 8,
                    bitsPerPixel: 32, bytesPerRow: Self.size.width * 4,
                    space: CGColorSpace(name: CGColorSpace.sRGB)!,
                    bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue),
                    provider: $0, decode: nil, shouldInterpolate: true, intent: .defaultIntent)
            }
            images[String(name)] = image
        }
    }

    /// The whole canvas, 24 by 20 points.
    func image(_ name: String) -> Image? {
        images[name].map { Image(decorative: $0, scale: 3) }
    }

    /// The same for a menu.
    func picture(_ name: String) -> NSImage? {
        images[name].map { NSImage(cgImage: $0, size: NSSize(width: 24, height: 20)) }
    }

    /// Only the app itself, 20 by 20 points.
    func app(_ name: String) -> Image? {
        images[name]?.cropping(to: CGRect(x: 6, y: 0, width: 60, height: 60))
            .map { Image(decorative: $0, scale: 3) }
    }

    /// The one-color mark that an app brings for the menu bar, or nil if it has none.
    func mark(of place: String) -> Image? {
        if let known = marks[place] { return known }
        let found = Self.marks[place].flatMap { link, name -> Image? in
            let apps = NSWorkspace.shared
            let app = link.contains(":")
                ? URL(string: link).flatMap(apps.urlForApplication(toOpen:))
                : apps.urlForApplication(withBundleIdentifier: link)
            return app.flatMap(Bundle.init(url:))?.image(forResource: name).map(Self.trimmed)
        }
        marks[place] = .some(found)
        return found
    }
    private var marks: [String: Image?] = [:]
    /// Menu bar images are 18 points. Claude's has an empty border around that.
    private static func trimmed(_ mark: NSImage) -> Image {
        let edge = (mark.size.width - 18) / 2
        guard edge > 0, mark.size.width == mark.size.height else { return Image(nsImage: mark) }
        return Image(nsImage: NSImage(size: NSSize(width: 18, height: 18), flipped: false) { _ in
            mark.draw(in: NSRect(x: -edge, y: -edge, width: mark.size.width, height: mark.size.height))
            return true
        })
    }
    /// What opens each app, and what the app calls its mark.
    private static let marks = [
        "Rex": ("com.superlogical.rex", "RexieGlyph"),
        "Claude": ("claude://", "TrayIconTemplate"),
        "Codex": ("codex://", "chatgptTemplate"),
    ]

    private static var folder: URL {
        if let path = ProcessInfo.processInfo.environment["FINDHOUND_ICONS"] {
            return URL(fileURLWithPath: path)
        }
        // Keep in step with home() in src/store.rs.
        if Engine.beside != nil { return Engine.support.appendingPathComponent("Findhound/icons") }
        let old = Engine.support.appendingPathComponent("Recall/local")
        return FileManager.default.fileExists(atPath: old.path)
            ? old.appendingPathComponent("icons")
            : Engine.support.appendingPathComponent("Findhound Dev/icons")
    }
}
