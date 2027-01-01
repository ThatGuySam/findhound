#!/usr/bin/env python3
"""Writes lucide.blood from Lucide's SVG files (https://lucide.dev, ISC license).

    npm pack lucide-static@1.98.0 && tar xf lucide-static-1.98.0.tgz
    python3 native/blood/lucide.py package/icons > native/blood/lucide.blood

Blood has no SVG or path drawing, only strokes. So each icon becomes a list of lines,
circle arcs and cubic curves on Lucide's 24 by 24 grid.
"""
import math
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

NAMES = """
align-center align-justify align-left align-right app-window archive arrow-down arrow-left
arrow-right arrow-up arrow-up-down arrow-up-right audio-lines badge-check bell bold bookmark
bot brain calculator calendar chart-column chart-line check chevron-down chevron-left chevron-right
chevron-up chevrons-up-down circle circle-alert circle-check circle-plus circle-x clock command
copy corner-down-left credit-card download ellipsis external-link eye eye-off file file-code file-question-mark
file-text files folder folder-open frame globe grip-vertical heart history house image inbox info
italic keyboard layers link list loader-circle lock log-out mail map menu message-square mic minus
monitor moon octagon-x palette panel-left paperclip pencil play plus puzzle refresh-cw rotate-cw search send
settings settings-2 share slash smartphone smile square square-terminal star sun tag terminal trash-2
trending-down trending-up triangle-alert underline upload user users wrap-text x zap
""".split()

LINE, ARC, CURVE = 0, 1, 2
NUMBER = re.compile(r"[+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?")


def tokens(d):
    """Path data as (command, numbers). The two flags of an arc can touch the next number."""
    for command, rest in re.findall(r"([a-zA-Z])([^a-zA-Z]*)", d):
        numbers, at = [], 0
        while True:
            while at < len(rest) and rest[at] in " ,\n\t":
                at += 1
            if at >= len(rest):
                break
            if command in "aA" and len(numbers) % 7 in (3, 4):
                numbers.append(float(rest[at]))
                at += 1
                continue
            m = NUMBER.match(rest, at)
            numbers.append(float(m.group()))
            at = m.end()
        yield command, numbers


def arc(x1, y1, rx, ry, turn, large, sweep, x2, y2):
    """An SVG arc, by the formulas in the SVG 1.1 notes, F.6."""
    if (x1, y1) == (x2, y2):
        return
    if not rx or not ry:
        yield (LINE, x1, y1, x2, y2)
        return
    phi = math.radians(turn)
    c, s = math.cos(phi), math.sin(phi)
    dx, dy = (x1 - x2) / 2, (y1 - y2) / 2
    x, y = c * dx + s * dy, -s * dx + c * dy
    grow = x * x / (rx * rx) + y * y / (ry * ry)
    if grow > 1:
        rx, ry = rx * math.sqrt(grow), ry * math.sqrt(grow)
    top = max(0, rx * rx * ry * ry - rx * rx * y * y - ry * ry * x * x)
    k = math.sqrt(top / (rx * rx * y * y + ry * ry * x * x)) * (1 if large != sweep else -1)
    cx, cy = k * rx * y / ry, -k * ry * x / rx
    a = math.atan2((y - cy) / ry, (x - cx) / rx)
    b = math.atan2((-y - cy) / ry, (-x - cx) / rx)
    if sweep and b < a:
        b += 2 * math.pi
    if not sweep and b > a:
        b -= 2 * math.pi
    mx = c * cx - s * cy + (x1 + x2) / 2
    my = s * cx + c * cy + (y1 + y2) / 2
    if abs(rx - ry) < 1e-3:
        yield (ARC, mx, my, rx, min(a, b) + phi, max(a, b) + phi)
        return
    steps = math.ceil(abs(b - a) / (math.pi / 2) - 1e-6)
    step = (b - a) / steps
    k = 4 / 3 * math.tan(step / 4)

    def place(u, v):
        return mx + c * rx * u - s * ry * v, my + s * rx * u + c * ry * v

    for i in range(steps):
        p, q = a + i * step, a + (i + 1) * step
        yield (CURVE, *place(math.cos(p), math.sin(p)),
               *place(math.cos(p) - k * math.sin(p), math.sin(p) + k * math.cos(p)),
               *place(math.cos(q) + k * math.sin(q), math.sin(q) - k * math.cos(q)),
               *place(math.cos(q), math.sin(q)))


def path(d):
    x = y = sx = sy = 0
    last = None
    for command, n in tokens(d):
        relative = command.islower()
        kind = command.upper()
        if kind == "Z":
            if (x, y) != (sx, sy):
                yield (LINE, x, y, sx, sy)
            x, y, last = sx, sy, None
            continue
        size = {"M": 2, "L": 2, "H": 1, "V": 1, "C": 6, "S": 4, "Q": 4, "A": 7}[kind]
        for i in range(0, len(n), size):
            p = n[i:i + size]
            ox, oy = (x, y) if relative else (0, 0)
            if kind == "H":
                nx, ny = ox + p[0], y
            elif kind == "V":
                nx, ny = x, oy + p[0]
            else:
                nx, ny = ox + p[-2], oy + p[-1]
            after = None
            if kind == "M" and i == 0:
                sx, sy = nx, ny
            elif kind in "MLHV":
                yield (LINE, x, y, nx, ny)
            elif kind == "A":
                yield from arc(x, y, p[0], p[1], p[2], p[3], p[4], nx, ny)
            elif kind == "Q":
                q = ox + p[0], oy + p[1]
                yield (CURVE, x, y, x + 2 / 3 * (q[0] - x), y + 2 / 3 * (q[1] - y),
                       nx + 2 / 3 * (q[0] - nx), ny + 2 / 3 * (q[1] - ny), nx, ny)
            else:
                if kind == "C":
                    first, p = (ox + p[0], oy + p[1]), p[2:]
                else:
                    first = (2 * x - last[0], 2 * y - last[1]) if last else (x, y)
                after = ox + p[0], oy + p[1]
                yield (CURVE, x, y, *first, *after, nx, ny)
            x, y, last = nx, ny, after


def shapes(file):
    for e in ET.parse(file).getroot():
        tag = e.tag.split("}")[1]
        v = {k: float(e.get(k, 0)) for k in "x y width height rx ry cx cy r x1 x2 y1 y2".split()}
        if tag == "path":
            yield from path(e.get("d"))
        elif tag == "line":
            yield (LINE, v["x1"], v["y1"], v["x2"], v["y2"])
        elif tag == "circle":
            yield (ARC, v["cx"], v["cy"], v["r"], 0, 2 * math.pi)
        elif tag in ("polyline", "polygon"):
            p = [float(n) for n in NUMBER.findall(e.get("points"))]
            p = list(zip(p[::2], p[1::2]))
            if tag == "polygon":
                p.append(p[0])
            for a, b in zip(p, p[1:]):
                yield (LINE, *a, *b)
        elif tag == "rect":
            x, y, w, h = v["x"], v["y"], v["width"], v["height"]
            r = v["rx"] or v["ry"]
            yield from path(f"M{x + r} {y}H{x + w - r}A{r} {r} 0 0 1 {x + w} {y + r}V{y + h - r}"
                            f"A{r} {r} 0 0 1 {x + w - r} {y + h}H{x + r}A{r} {r} 0 0 1 {x} {y + h - r}"
                            f"V{y + r}A{r} {r} 0 0 1 {x + r} {y}Z")
        else:
            sys.exit(f"{file.name}: no support for {tag}")


def number(n):
    text = f"{n:.3f}".rstrip("0").rstrip(".")
    text = "0" if text in ("-0", "") else text
    return text if "." in text else text + ".0"


def main():
    folder = Path(sys.argv[1])
    data, ranges = [], []
    for name in NAMES:
        start = len(data)
        for shape in shapes(folder / f"{name}.svg"):
            data += [number(n) for n in shape]
        ranges.append((name, start, len(data)))
    title = {n: "".join(p.title() for p in n.split("-")) for n in NAMES}
    print("/// Lucide icons as strokes. Written by lucide.py, not by hand.")
    print("/// Lucide is ISC licensed, copyright Lucide Icons and Contributors. https://lucide.dev/license")
    print("namespace findhound.lucide\n")
    print("@derive(Copy, Eq, Show)\npub enum Icon {")
    line = "   "
    for n in NAMES:
        if len(line) + len(title[n]) > 110:
            print(line.rstrip())
            line = "   "
        line += f" {title[n]},"
    print(line.rstrip(","))
    print("}\n")
    print("/// Where an icon's shapes start and end in SHAPES.")
    print("fn range(icon: Icon) -> (u64, u64) {\n    match icon {")
    for n, a, b in ranges:
        print(f"        .{title[n]} => ({a}, {b})")
    print("    }\n}\n")
    print("/// Each shape is 0 and the two ends of a line, 1 and the center, radius and angles of an arc,")
    print("/// or 2 and the four points of a cubic curve.")
    print(f"const SHAPES: [f32; {len(data)}] = [")
    line = "   "
    for n in data:
        if len(line) + len(n) > 110:
            print(line)
            line = "   "
        line += f" {n},"
    print(line)
    print("]")


main()
