"""Write rune/src/kit/lucide.rs from a folder of Lucide SVG files.

Lucide publishes them as `npm pack lucide-static`. Usage: lucide.py ICONS_DIR NAME...
"""

from pathlib import Path
import re
import sys

OUT = Path(__file__).parent / "rune/src/kit/lucide.rs"


def main(folder, names):
    old = re.findall(r'name: "([^"]+)"', OUT.read_text()) if OUT.exists() else []
    out = [
        "//! Icons from Lucide (https://lucide.dev), written by native/lucide.py.",
        "//! ISC License, Copyright (c) Lucide Icons and Contributors. Some come from Feather,",
        "//! MIT License, Copyright (c) 2013-present Cole Bemis.",
        "#![allow(dead_code)]",
        "use rune::Icon;",
    ]
    for name in sorted({*old, *names}):
        svg = (Path(folder) / f"{name}.svg").read_text()
        body = re.search(r"<svg[^>]*>(.*)</svg>", svg, re.S)[1]
        body = re.sub(r"\s+", " ", body).strip()
        group = (
            '<g fill="none" stroke="currentColor" stroke-width="2" '
            f'stroke-linecap="round" stroke-linejoin="round">{body}</g>'
        )
        const = name.replace("-", "_").upper()
        out.append(
            f'pub static {const}: Icon = Icon {{ name: "{name}", view: 24., body: r##"{group}"## }};'
        )
    OUT.write_text("\n".join(out) + "\n")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2:])
