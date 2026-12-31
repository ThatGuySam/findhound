// Draws one icon per destination into the given folder. The app comes from this
// Mac's installed icon and the shape around it says where the action opens:
// bare icon = native app, browser window = website, terminal = CLI, page = file.
import AppKit
import UniformTypeIdentifiers

let size = NSSize(width: 24, height: 20)
let scale = 3
let frames = URL(fileURLWithPath: CommandLine.arguments[1])
let out = URL(fileURLWithPath: CommandLine.arguments[2])
let space = NSWorkspace.shared

struct Mark {
    var app: URL?
    var letter = ""
    var color = NSColor.gray
    var symbol = ""
}

func named(_ name: String) -> URL? {
    let home = FileManager.default.homeDirectoryForCurrentUser.path
    return ["/Applications", home + "/Applications"]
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
            .applying(.init(paletteColors: [hex(0x59636f)]))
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
    "file": NSRect(x: 6.75, y: 1.75, width: 10.5, height: 10.5),
]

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
    if kind != "app" {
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
let t3 = Mark(app: named("T3 Code (Nightly)"), letter: "T", color: hex(0xa14c75))
let rex = Mark(
    app: space.urlForApplication(withBundleIdentifier: "com.superlogical.rex"), letter: "R",
    color: hex(0x3b4a5a))
let vscode = Mark(app: handler("vscode://file/x"), letter: "V", color: hex(0x2472c8))

var icons: [(String, Mark)] = [
    ("app-codex", codex), ("app-chatgpt", chatgpt), ("app-claude", claude),
    ("app-antigravity", antigravity), ("app-opencode", opencode), ("app-t3", t3),
    ("app-vscode", vscode), ("app-rex", rex),
    ("web-codex", codex), ("web-chatgpt", chatgpt), ("web-claude", claude),
    ("web-other", Mark(symbol: "globe")),
    ("cli-codex", codex), ("cli-claude", claude), ("cli-antigravity", antigravity),
    ("cli-opencode", opencode),
    ("file-other", Mark(symbol: "text.alignleft")),
]
for ext in ["md", "txt", "json", "jsonl"] {
    let app = UTType(filenameExtension: ext).flatMap { space.urlForApplication(toOpen: $0) }
    icons.append(("file-" + ext, Mark(app: app, symbol: "text.alignleft")))
}

try FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)
// GPUI reads the PNG files. Rune and Blood read one sheet of straight-alpha RGBA,
// in the order of the index, because neither needs an image decoder that way.
var sheet = Data()
for (name, mark) in icons {
    let rep = render(name.components(separatedBy: "-")[0], mark)
    try rep.representation(using: .png, properties: [:])!
        .write(to: out.appendingPathComponent(name + ".png"))
    for y in 0..<rep.pixelsHigh {
        for x in 0..<rep.pixelsWide {
            let p = rep.bitmapData! + y * rep.bytesPerRow + x * 4
            let a = Int(p[3])
            for c in 0..<3 { sheet.append(a == 0 ? 0 : UInt8(min(255, (Int(p[c]) * 255 + a / 2) / a))) }
            sheet.append(p[3])
        }
    }
}
try sheet.write(to: out.appendingPathComponent("sheet.rgba"))
try icons.map { $0.0 + "\n" }.joined().write(
    to: out.appendingPathComponent("index.txt"), atomically: true, encoding: .utf8)
print("Drew \(icons.count) destination icons")
