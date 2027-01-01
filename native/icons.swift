// findhound-apps FRAMES OUT
// Draws one icon per destination into OUT. The app comes from this Mac's installed
// icon and the shape around it says where the action opens:
// bare icon = native app, browser window = website, terminal = CLI, page = file,
// terminal with an arrow = a tab that is already open. Actions that stay in Findhound
// or copy something have a plain symbol.
//
// findhound-apps list OUT [BROWSER.app ...]
// Prints the browsers, terminals and AI apps on this Mac as JSON for settings.py,
// with the time each was last opened, and draws their icons into OUT.
//
// findhound-apps pick
// Shows the macOS app picker and prints the chosen path. Cancel exits with 1.
//
// findhound-apps pick folder MESSAGE
// The same for a folder. Most apps keep their data in a hidden one.
import AppKit
import UniformTypeIdentifiers

if CommandLine.arguments.dropFirst().first == "pick" {
    let app = NSApplication.shared
    app.setActivationPolicy(.accessory)
    let panel = NSOpenPanel()
    let words = Array(CommandLine.arguments.dropFirst(2))
    if words.first == "folder" {
        panel.message = words.count > 1 ? words[1] : "Choose a folder"
        panel.canChooseFiles = false
        panel.canChooseDirectories = true
        panel.showsHiddenFiles = true
        panel.directoryURL = FileManager.default.homeDirectoryForCurrentUser
    } else {
        panel.message = "Choose a browser"
        panel.allowedContentTypes = [.applicationBundle]
        panel.directoryURL = URL(fileURLWithPath: "/Applications")
    }
    // macOS may refuse to bring this process forward, so float above Findhound instead.
    app.activate(ignoringOtherApps: true)
    panel.level = .modalPanel
    panel.orderFrontRegardless()
    guard panel.runModal() == .OK, let picked = panel.url else { exit(1) }
    print(picked.path)
    exit(0)
}

let size = NSSize(width: 24, height: 20)
let scale = 3
let listing = CommandLine.arguments[1] == "list"
let frames = URL(fileURLWithPath: CommandLine.arguments[1])
let out = URL(fileURLWithPath: CommandLine.arguments[2])
let space = NSWorkspace.shared

struct Mark {
    var app: URL?
    var letter = ""
    var color = NSColor.gray
    var symbol = ""
    var tint = 0x59636f
}

let home = FileManager.default.homeDirectoryForCurrentUser.path

func named(_ name: String) -> URL? {
    ["/Applications", home + "/Applications"]
        .map { URL(fileURLWithPath: "\($0)/\(name).app") }
        .first { FileManager.default.fileExists(atPath: $0.path) }
}

func handler(_ link: String) -> URL? { space.urlForApplication(toOpen: URL(string: link)!) }

func hex(_ v: Int) -> NSColor {
    NSColor(
        srgbRed: CGFloat(v >> 16 & 255) / 255, green: CGFloat(v >> 8 & 255) / 255,
        blue: CGFloat(v & 255) / 255, alpha: 1)
}

func draw(_ mark: Mark, _ box: NSRect) {
    if let app = mark.app {
        // macOS icons leave a margin of about 100 in 1024 for the shadow. Fill the box instead.
        let grow = box.width * (1024.0 / 824.0 - 1) / 2
        let icon = space.icon(forFile: app.path)
        icon.size = NSSize(width: 256, height: 256)
        icon.draw(in: box.insetBy(dx: -grow, dy: -grow))
    } else if !mark.symbol.isEmpty {
        let style = NSImage.SymbolConfiguration(pointSize: box.height, weight: .medium)
            .applying(.init(paletteColors: [hex(mark.tint)]))
        guard
            let image = NSImage(systemSymbolName: mark.symbol, accessibilityDescription: nil)?
                .withSymbolConfiguration(style)
        else { return }
        let fit = min(box.width / image.size.width, box.height / image.size.height)
        let w = image.size.width * fit
        let h = image.size.height * fit
        image.draw(in: NSRect(x: box.midX - w / 2, y: box.midY - h / 2, width: w, height: h))
    } else {
        mark.color.setFill()
        let r = box.width * 0.24
        NSBezierPath(roundedRect: box, xRadius: r, yRadius: r).fill()
        let text = NSAttributedString(
            string: mark.letter,
            attributes: [
                .font: NSFont.systemFont(ofSize: box.height * 0.68, weight: .bold),
                .foregroundColor: NSColor.white,
            ])
        let s = text.size()
        text.draw(at: NSPoint(x: box.midX - s.width / 2, y: box.midY - s.height / 2))
    }
}

// Boxes use a bottom-left origin inside the 24 by 20 canvas.
let boxes: [String: NSRect] = [
    "app": NSRect(x: 2, y: 0, width: 20, height: 20),
    "web": NSRect(x: 6.25, y: 1.75, width: 11.5, height: 11.5),
    "cli": NSRect(x: 8.75, y: 3.5, width: 13, height: 13),
    "go": NSRect(x: 8.75, y: 3.5, width: 13, height: 13),
    "act": NSRect(x: 4, y: 2, width: 16, height: 16),
    "file": NSRect(x: 6.75, y: 1.75, width: 10.5, height: 10.5),
]

func web() -> [URL] {
    space.urlsForApplications(toOpen: URL(string: "https://example.org")!).map(\.standardizedFileURL)
}

/// Browsers claim both web links and web pages. Editors and mail apps claim one.
/// Tools such as Hammerspoon claim both, but say they are developer tools.
func browsers() -> [URL] {
    let pages = Set(space.urlsForApplications(toOpen: UTType.html).map(\.standardizedFileURL))
    return web().filter(pages.contains)
        .filter {
            Bundle(url: $0)?.infoDictionary?["LSApplicationCategoryType"] as? String
                != "public.app-category.developer-tools"
        }
}

/// Leaves out disk images, the Trash and copies that tools download for tests.
func installed(_ app: URL) -> Bool {
    let away = [
        "/.Trash/", "/Library/Caches/", "/.cache/", "/Library/Developer/",
        "/node_modules/", "/private/", "/tmp/", "/pw-browsers/", " for Testing.app",
    ]
    // Safari lives under /System/Volumes, so look for disk images only at the start.
    return !app.path.hasPrefix("/Volumes/") && !away.contains { app.path.contains($0) }
        && FileManager.default.fileExists(atPath: app.path)
}

func running(_ app: URL) -> Bool {
    let id = Bundle(url: app)?.bundleIdentifier ?? ""
    return !NSRunningApplication.runningApplications(withBundleIdentifier: id).isEmpty
}

/// Seconds since 1970, or 0 when Spotlight does not know.
func opened(_ app: URL) -> Double {
    let used = NSMetadataItem(url: app)?.value(forAttribute: "kMDItemLastUsedDate") as? Date
    return used?.timeIntervalSince1970 ?? 0
}

func render(_ kind: String, _ mark: Mark) -> NSBitmapImageRep {
    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: Int(size.width) * scale,
        pixelsHigh: Int(size.height) * scale, bitsPerSample: 8, samplesPerPixel: 4,
        hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0,
        bitsPerPixel: 0)!.retagging(with: .sRGB)!
    rep.size = size
    NSGraphicsContext.saveGraphicsState()
    let context = NSGraphicsContext(bitmapImageRep: rep)!
    context.imageInterpolation = .high
    NSGraphicsContext.current = context
    if kind != "app" && kind != "act" {
        guard let frame = NSImage(contentsOf: frames.appendingPathComponent(kind + ".svg")) else {
            fatalError("Missing frame \(kind)")
        }
        frame.draw(in: NSRect(origin: .zero, size: size))
    }
    draw(mark, boxes[kind]!)
    NSGraphicsContext.restoreGraphicsState()
    return rep
}

let codex = Mark(app: handler("codex://threads/x"), letter: "C", color: hex(0x293d53))
let chatgpt = Mark(app: named("ChatGPT"), letter: "G", color: hex(0x17816d))
let claude = Mark(app: handler("claude://x") ?? named("Claude"), letter: "C", color: hex(0xc35b35))
let antigravity = Mark(app: named("Antigravity"), letter: "A", color: hex(0x7455af))
let opencode = Mark(app: named("OpenCode"), letter: "O", color: hex(0x444444))
let t3App = ["T3 Code (Nightly)", "T3 Code", "T3 Code (Alpha)"].lazy.compactMap(named).first
let t3 = Mark(app: t3App, letter: "T", color: hex(0xa14c75))
let rex = Mark(
    app: space.urlForApplication(withBundleIdentifier: "com.superlogical.rex"), letter: "R",
    color: hex(0x3b4a5a))
let vscode = Mark(app: handler("vscode://file/x"), letter: "V", color: hex(0x2472c8))

var icons: [(String, Mark)] = []
var found: [[String: Any]] = []
if listing {
    func add(_ kind: String, _ app: URL, _ known: String? = nil) {
        let name = known ?? app.deletingPathExtension().lastPathComponent
        let id = Bundle(url: app)?.bundleIdentifier ?? name
        let safe = id.map { $0.isASCII && ($0.isLetter || $0.isNumber || $0 == ".") ? $0 : "-" }
        let icon = "pick-" + String(safe)
        // One row per app. The first is the copy macOS prefers.
        let repeated = found.contains {
            ($0["kind"] as? String == "terminal") == (kind == "terminal")
                && ($0["icon"] as? String == icon || $0["name"] as? String == name)
        }
        if repeated || name.rangeOfCharacter(from: .controlCharacters) != nil { return }
        found.append([
            "kind": kind, "name": name, "path": app.path, "icon": icon,
            "running": running(app), "used": opened(app),
        ])
        icons.append((icon, Mark(app: app)))
    }
    // Apps someone added by hand come first, so the filters do not apply to them.
    for path in CommandLine.arguments.dropFirst(3) { add("browser", URL(fileURLWithPath: path)) }
    for app in browsers() where installed(app) { add("browser", app) }
    // Less likely ones that More… shows: they open links, but are not plainly browsers.
    for app in web() where !["/Volumes/", "/.Trash/", "/Library/Caches/"].contains(where: app.path.contains) {
        add("maybe", app)
    }
    // Keep in step with TERMINALS in actions.py.
    for (id, name) in [
        ("com.superlogical.rex", "Rex"), ("com.mitchellh.ghostty", "Ghostty"),
        ("com.googlecode.iterm2", "iTerm"), ("dev.warp.Warp-Stable", "Warp"),
        ("com.github.wez.wezterm", "WezTerm"), ("net.kovidgoyal.kitty", "kitty"),
        ("org.alacritty", "Alacritty"), ("com.raphaelamorim.rio", "Rio"),
        ("com.apple.Terminal", "Terminal"),
    ] {
        if let app = space.urlsForApplications(withBundleIdentifier: id).first(where: installed) {
            add("terminal", app, name)
        }
    }
    // Drawn again here, because these can be installed after the build.
    for (name, mark) in [
        ("codex", codex), ("chatgpt", chatgpt), ("claude", claude), ("opencode", opencode),
        ("t3", t3), ("antigravity", antigravity),
    ] {
        icons.append(("app-" + name, mark))
        if let app = mark.app {
            found.append(["kind": "ai", "name": name, "path": app.path, "used": opened(app)])
        }
    }
} else {
    icons = [
        ("app-codex", codex), ("app-chatgpt", chatgpt), ("app-claude", claude),
        ("app-antigravity", antigravity), ("app-opencode", opencode), ("app-t3", t3),
        ("app-vscode", vscode), ("app-rex", rex),
        ("web-codex", codex), ("web-chatgpt", chatgpt), ("web-claude", claude),
        ("web-other", Mark(symbol: "globe")),
        ("cli-codex", codex), ("cli-claude", claude), ("cli-antigravity", antigravity),
        ("cli-opencode", opencode),
        ("cli-other", Mark(symbol: "network", tint: 0xe6e9ef)),
        ("go-codex", codex), ("go-claude", claude), ("go-antigravity", antigravity),
        ("go-opencode", opencode), ("go-rex", rex),
        ("app-finder", Mark(app: URL(fileURLWithPath: "/System/Library/CoreServices/Finder.app"))),
        ("act-details", Mark(symbol: "info.circle", tint: 0xe6e9ef)),
        ("act-folder", Mark(symbol: "folder", tint: 0xe6e9ef)),
        ("act-copy", Mark(symbol: "doc.on.doc", tint: 0xe6e9ef)),
        ("act-show", Mark(symbol: "list.bullet", tint: 0xe6e9ef)),
        ("file-other", Mark(symbol: "text.alignleft")),
    ]
    for ext in ["md", "txt", "json", "jsonl"] {
        let app = UTType(filenameExtension: ext).flatMap { space.urlForApplication(toOpen: $0) }
        icons.append(("file-" + ext, Mark(app: app, symbol: "text.alignleft")))
    }
}

try FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)
// GPUI reads the PNG files. Rune and Blood read one sheet of straight-alpha RGBA,
// in the order of the index, because neither needs an image decoder that way.
var sheet = Data()
for (name, mark) in icons {
    let rep = render(listing ? "app" : name.components(separatedBy: "-")[0], mark)
    try rep.representation(using: .png, properties: [:])!
        .write(to: out.appendingPathComponent(name + ".png"), options: .atomic)
    for y in 0..<rep.pixelsHigh {
        for x in 0..<rep.pixelsWide {
            let p = rep.bitmapData! + y * rep.bytesPerRow + x * 4
            let a = Int(p[3])
            for c in 0..<3 { sheet.append(a == 0 ? 0 : UInt8(min(255, (Int(p[c]) * 255 + a / 2) / a))) }
            sheet.append(p[3])
        }
    }
}
let sheetName = listing ? "apps.rgba" : "sheet.rgba"
let indexName = listing ? "apps.txt" : "index.txt"
try sheet.write(to: out.appendingPathComponent(sheetName), options: .atomic)
try icons.map { $0.0 + "\n" }.joined().write(
    to: out.appendingPathComponent(indexName), atomically: true, encoding: .utf8)
if listing {
    FileHandle.standardOutput.write(try JSONSerialization.data(withJSONObject: found))
} else {
    print("Drew \(icons.count) destination icons")
}
