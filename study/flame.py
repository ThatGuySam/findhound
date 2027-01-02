"""Convert our own Linux x86-64 gperftools CPU profiles to folded stacks and SVG."""
from collections import Counter, defaultdict
from html import escape
from pathlib import Path
import re
import struct
import subprocess
import sys
import zlib


def samples(path):
    by_stack = Counter()
    with path.open("rb") as stream:
        count, size, version, period, _ = struct.unpack("<5Q", stream.read(40))
        assert (count, size, version) == (0, 3, 0)
        while True:
            count, depth = struct.unpack("<QQ", stream.read(16))
            assert 0 < depth <= 1024
            pcs = struct.unpack(f"<{depth}Q", stream.read(8*depth))
            if not count:
                assert pcs == (0,)
                break
            by_stack[pcs] += count
        maps = stream.read().decode().splitlines()
    names = {}
    needed = set(pc for pcs in by_stack for pc in pcs)
    for line in maps:
        fields = line.split(maxsplit=5)
        if len(fields) != 6 or "x" not in fields[1] or not fields[5].startswith("/"):
            continue
        lo, hi = (int(s, 16) for s in fields[0].split("-"))
        pcs = sorted(pc for pc in needed if lo <= pc < hi)
        if not pcs:
            continue
        obj = Path(fields[5])
        # ELF executable segments may have different file and virtual offsets.
        headers = subprocess.check_output(["readelf", "-lW", obj], text=True)
        offset = int(fields[2], 16)
        segment = next(row.split() for row in headers.splitlines()
                       if row.strip().startswith("LOAD ") and " E " in row
                       and int(row.split()[1], 16)//4096 == offset//4096)
        bias = offset + int(segment[2], 16) - int(segment[1], 16)
        addresses = "".join(f"{pc-lo+bias:x}\n" for pc in pcs)
        lines = subprocess.check_output(["addr2line", "-Cf", "-e", obj],
                                        input=addresses, text=True).splitlines()
        for pc, name in zip(pcs, lines[::2], strict=True):
            name = re.sub(r"::h[0-9a-f]{16}$", "", name)
            names[pc] = obj.name if name == "??" else name.replace(";", ",")
    result = Counter()
    for pcs, count in by_stack.items():
        result[tuple(names.get(pc, "unknown") for pc in reversed(pcs))] += count
    return result, period


def render(path):
    stacks, period = samples(path)
    counts = Counter()
    children = defaultdict(set)
    with path.with_suffix(".folded").open("w") as out:
        for stack, n in sorted(stacks.items()):
            print(";".join(stack), n, file=out)
            counts[()] += n
            for i, frame in enumerate(stack):
                counts[stack[:i+1]] += n
                children[stack[:i]].add(frame)
    total = counts[()]
    if not total:
        raise ValueError("No CPU samples")
    width = 1500
    height = max(map(len, stacks))*21+95
    scale = (width-32)/total
    svg = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" font-family="monospace" font-size="12">',
           '<rect width="100%" height="100%" fill="#fffaf1"/>',
           f'<text x="16" y="28" font-size="18">Findhound • {escape(path.stem)} • {total} CPU samples • {period} µs interval</text>',
           '<text x="16" y="49">Width shows inclusive CPU samples. Callers below, callees above. Hover for details.</text>']

    def draw(stack, x):
        n = counts[stack]
        y = height - 30 - len(stack)*21
        w = n*scale
        name = stack[-1] if stack else "All samples"
        color = 15+zlib.crc32(name.encode())%33
        title = escape(f"{name} ({n} samples, {100*n/total:.2f}%)")
        svg.append(f'<g><title>{title}</title><rect x="{x:.2f}" y="{y}" width="{w:.2f}" height="20" fill="hsl({color},90%,70%)" stroke="#fffaf1" stroke-width=".4"/>')
        if w > 25:
            length = int((w-9)/7.5)
            label = name if len(name) <= length else name[:length-1]+"…"
            svg.append(f'<text x="{x+4:.2f}" y="{y+14}">{escape(label)}</text>')
        svg.append("</g>")
        for child in sorted(children[stack]):
            prefix = stack+(child,)
            draw(prefix, x)
            x += counts[prefix]*scale

    draw((), 16)
    path.with_suffix(".svg").write_text("\n".join(svg)+"\n</svg>\n")
    print(path.stem, total, "samples", len(stacks), "distinct stacks")


if __name__ == "__main__":
    for file in sys.argv[1:]:
        render(Path(file))
