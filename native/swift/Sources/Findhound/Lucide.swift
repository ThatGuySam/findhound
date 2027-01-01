import SwiftUI

/// The icons of the shadcn look, from https://lucide.dev (ISC License, 0.562.0).
/// They are 24 by 24 with strokes 2 wide. O is a circle and R a rounded rectangle,
/// everything else is SVG path data.
struct Lucide: View {
    let name: String
    var size: CGFloat = 16

    init(_ name: String, size: CGFloat = 16) {
        self.name = name
        self.size = size
    }

    var body: some View {
        Self.path(name)
            .applying(CGAffineTransform(scaleX: size / 24, y: size / 24))
            .stroke(style: StrokeStyle(lineWidth: size / 12, lineCap: .round, lineJoin: .round))
            .frame(width: size, height: size)
            .accessibilityHidden(true)
    }

    @MainActor private static var drawn: [String: Path] = [:]

    @MainActor static func path(_ name: String) -> Path {
        if let path = drawn[name] { return path }
        var reader = PathReader(shapes[name] ?? "")
        let path = reader.read()
        drawn[name] = path
        return path
    }

    static let shapes = [
        "arrow-down": "M12 5v14M19 12l-7 7-7-7",
        "arrow-left": "m12 19-7-7 7-7M19 12H5",
        "arrow-right": "M5 12h14M12 5l7 7-7 7",
        "arrow-up-right": "M7 7h10v10M7 17 17 7",
        "arrow-up": "m5 12 7-7 7 7M12 19V5",
        "bell": "M10.268 21a2 2 0 0 0 3.464 0M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326",
        "bold": "M6 12h9a4 4 0 0 1 0 8H7a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1h7a4 4 0 0 1 0 8",
        "calendar": "M8 2v4M16 2v4R3 4 18 18 2M3 10h18",
        "check": "M20 6 9 17l-5-5",
        "chevron-down": "m6 9 6 6 6-6",
        "chevron-left": "m15 18-6-6 6-6",
        "chevron-right": "m9 18 6-6-6-6",
        "chevron-up": "m18 15-6-6-6 6",
        "chevrons-up-down": "m7 15 5 5 5-5M7 9l5-5 5 5",
        "circle-alert": "O12 12 10M12 8L12 12M12 16L12.01 16",
        "circle-check": "O12 12 10M9 12l2 2 4-4",
        "copy": "R8 8 14 14 2M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2",
        "ellipsis": "O12 12 1O19 12 1O5 12 1",
        "file-text": "M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2zM14 2v5a1 1 0 0 0 1 1h5M10 9H8M16 13H8M16 17H8",
        "folder": "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z",
        "globe": "O12 12 10M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20M2 12h20",
        "grip-vertical": "O9 12 1O9 5 1O9 19 1O15 12 1O15 5 1O15 19 1",
        "history": "M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8M3 3v5h5M12 7v5l4 2",
        "inbox": "M22 12 16 12 14 15 10 15 8 12 2 12M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z",
        "info": "O12 12 10M12 16v-4M12 8h.01",
        "italic": "M19 4L10 4M14 20L5 20M15 4L9 20",
        "layers": "M12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83zM2 12a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 12M2 17a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 17",
        "list": "M3 5h.01M3 12h.01M3 19h.01M8 5h13M8 12h13M8 19h13",
        "loader-circle": "M21 12a9 9 0 1 1-6.219-8.56",
        "message-square": "M22 17a2 2 0 0 1-2 2H6.828a2 2 0 0 0-1.414.586l-2.202 2.202A.71.71 0 0 1 2 21.286V5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2z",
        "minus": "M5 12h14",
        "monitor": "R2 3 20 14 2M8 21L16 21M12 17L12 21",
        "octagon-x": "m15 9-6 6M2.586 16.726A2 2 0 0 1 2 15.312V8.688a2 2 0 0 1 .586-1.414l4.688-4.688A2 2 0 0 1 8.688 2h6.624a2 2 0 0 1 1.414.586l4.688 4.688A2 2 0 0 1 22 8.688v6.624a2 2 0 0 1-.586 1.414l-4.688 4.688a2 2 0 0 1-1.414.586H8.688a2 2 0 0 1-1.414-.586zM9 9l6 6",
        "panel-left": "R3 3 18 18 2M9 3v18",
        "plus": "M5 12h14M12 5v14",
        "search-x": "m13.5 8.5-5 5M8.5 8.5l5 5O11 11 8M21 21l-4.3-4.3",
        "search": "m21 21-4.34-4.34O11 11 8",
        "settings": "M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915O12 12 3",
        "terminal": "M12 19h8M4 17l6-6-6-6",
        "trash-2": "M10 11v6M14 11v6M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6M3 6h18M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2",
        "triangle-alert": "m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3M12 9v4M12 17h.01",
        "underline": "M6 4v6a6 6 0 0 0 12 0V4M4 20L20 20",
        "user": "M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2O12 7 4",
        "x": "M18 6 6 18M6 6l12 12",
    ]
}

/// Reads the part of SVG path data that Lucide uses. Its arcs are all parts of circles.
struct PathReader {
    private let text: [Character]
    private var at = 0
    private var path = Path()
    private var here = CGPoint.zero
    private var start = CGPoint.zero
    private var control: CGPoint?

    init(_ text: String) { self.text = Array(text) }

    mutating func read() -> Path {
        var command: Character = "M"
        while true {
            skip()
            guard at < text.count else { return path }
            if text[at].isLetter {
                command = text[at]
                at += 1
            } else if command == "M" {
                command = "L"
            } else if command == "m" {
                command = "l"
            }
            let from = at
            step(command)
            // Broken data must not hang the app.
            if at == from && !"Zz".contains(command) { return path }
        }
    }

    private mutating func step(_ command: Character) {
        let base = command.isLowercase ? here : .zero
        var next: CGPoint?
        switch command.uppercased() {
        case "M":
            here = point(base)
            start = here
            path.move(to: here)
        case "L": line(to: point(base))
        case "H": line(to: CGPoint(x: base.x + number(), y: here.y))
        case "V": line(to: CGPoint(x: here.x, y: base.y + number()))
        case "C":
            let (a, b, end) = (point(base), point(base), point(base))
            path.addCurve(to: end, control1: a, control2: b)
            (here, next) = (end, b)
        case "S":
            let a = control.map { CGPoint(x: 2 * here.x - $0.x, y: 2 * here.y - $0.y) } ?? here
            let (b, end) = (point(base), point(base))
            path.addCurve(to: end, control1: a, control2: b)
            (here, next) = (end, b)
        case "A":
            let radius = number()
            _ = (number(), number())
            let (large, sweep) = (flag(), flag())
            arc(to: point(base), radius: radius, large: large, sweep: sweep)
        case "Z":
            path.closeSubpath()
            here = start
        case "O":
            let (center, r) = (point(.zero), number())
            path.addEllipse(in: CGRect(x: center.x - r, y: center.y - r, width: 2 * r, height: 2 * r))
        case "R":
            let (origin, size) = (point(.zero), point(.zero))
            let r = number()
            path.addRoundedRect(
                in: CGRect(origin: origin, size: CGSize(width: size.x, height: size.y)),
                cornerSize: CGSize(width: r, height: r))
        default: break
        }
        control = next
    }

    private mutating func line(to end: CGPoint) {
        path.addLine(to: end)
        here = end
    }

    private mutating func arc(to end: CGPoint, radius: CGFloat, large: Bool, sweep: Bool) {
        let (dx, dy) = (end.x - here.x, end.y - here.y)
        let distance = hypot(dx, dy)
        guard distance > 0 else { return }
        let r = max(radius, distance / 2)
        // How far the center is from the middle of the line between both ends.
        let away = (r * r - distance * distance / 4).squareRoot() * (large == sweep ? -1 : 1)
        let center = CGPoint(
            x: (here.x + end.x) / 2 - away * dy / distance, y: (here.y + end.y) / 2 + away * dx / distance)
        path.addArc(
            center: center, radius: r,
            startAngle: .radians(atan2(here.y - center.y, here.x - center.x)),
            endAngle: .radians(atan2(end.y - center.y, end.x - center.x)), clockwise: !sweep)
        here = end
    }

    private mutating func point(_ base: CGPoint) -> CGPoint {
        let x = number()
        return CGPoint(x: base.x + x, y: base.y + number())
    }

    private mutating func skip() {
        while at < text.count, text[at] == " " || text[at] == "," { at += 1 }
    }

    private mutating func flag() -> Bool {
        skip()
        guard at < text.count else { return false }
        defer { at += 1 }
        return text[at] == "1"
    }

    private mutating func number() -> CGFloat {
        skip()
        let from = at
        var dot = false
        while at < text.count {
            let c = text[at]
            if c == "." {
                if dot { break }
                dot = true
            } else if !(c.isNumber || c == "-" && at == from) {
                break
            }
            at += 1
        }
        return CGFloat(Double(String(text[from..<at])) ?? 0)
    }
}
