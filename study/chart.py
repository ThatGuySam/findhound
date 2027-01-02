"""Render already collected, synthetic engine measurements as standalone SVG."""
import csv
from html import escape
from pathlib import Path
import sys

ink = "#132f45"
muted = "#4a6476"
teal = "#087f74"
gold = "#c67220"
blue = "#26599c"


def read(path):
    with path.open(newline="") as f:
        return list(csv.DictReader(f))


class Figure:
    def __init__(self, title, subtitle):
        self.title = title
        self.shapes = []
        self.text(36, 46, title, 26, bold=True)
        self.text(36, 76, subtitle, 16, muted)

    def text(self, x, y, value, size=16, color=ink, anchor="start", bold=False):
        weight = 700 if bold else 400
        self.shapes.append(f'<text x="{x}" y="{y}" font-size="{size}" font-weight="{weight}" '
                           f'fill="{color}" text-anchor="{anchor}">{escape(str(value))}</text>')

    def bar(self, x, y, width, height, color):
        self.shapes.append(f'<rect x="{x:.3f}" y="{y}" width="{width:.3f}" '
                           f'height="{height}" fill="{color}"/>')

    def save(self, path, h):
        body = "\n".join(self.shapes)
        path.write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 {h}" '
                        f'width="960" height="{h}" font-family="DejaVu Sans, sans-serif">\n'
                        f'<title>{escape(self.title)}</title>\n<rect width="960" height="{h}" fill="#fafbf9"/>\n'
                        +body+"\n</svg>\n")


def profile(folder, label):
    fig = Figure("Where the original engine spent time", label)
    fig.text(36, 124, "Share of warm search time", 19, bold=True)
    for i, (name, color) in enumerate([("Ranking", gold), ("Documents", blue), ("Trace join", teal)]):
        x = 409 + i*171
        fig.bar(x, 111, 13, 13, color)
        fig.text(x+21, 124, name, 15)
    for j, phase in enumerate(["initial", "delta"]):
        rows = [r for r in read(folder/(phase+".csv")) if int(r["round"]) > 0 and r["query"] != "audit:claude"]
        total = sum(int(r["total_ns"]) for r in rows)
        y = 153 + 73*j
        fig.text(36, y+17, ["Before edits", "After edits"][j], bold=True)
        fig.text(36, y+39, f"{len(rows)} queries", 14, muted)
        x = 192
        parts = []
        for field, color in zip(("rank_ns", "docs_ns", "trace_ns"), (gold, blue, teal)):
            value = sum(int(r[field]) for r in rows)
            parts.append(value)
            width = 731*value/total
            fig.bar(x, y, width, 23, color)
            x += width
        if sum(parts) != total:
            raise ValueError("phase accounting mismatch")
        fig.text(192, y+45, "   ·   ".join(f"{name}  {value/total:.2%}" for name, value in
                                         zip(["Ranking","Documents","Trace join"], parts)), 15)
    fig.bar(36, 301, 888, 1, "#cbd8de")
    fig.text(36, 343, "Indexing", 19, bold=True)
    fig.text(36, 371, "Elapsed time and CPU seconds on the same scale", 15, muted)
    for x, name, color in [(525,"Elapsed",ink),(660,"CPU",teal),(817,"Writes",muted)]:
        fig.text(x, 371, name, 15, color, bold=True)
    stages = {r["stage"]:r for r in read(folder/"stages.csv")}
    fields = [("audit_full", "Audit scan"), ("trace_full", "Trace scan"),
              ("trace_delta", "Three trace edits"), ("catalog","Catalog"),
              ("parse","JSONL parse"), ("build","Saved index")]
    scale = max(max(int(stages[k]["wall_ns"])/1e9, float(stages[k]["cpu_s"])) for k,_ in fields)
    for j,(k, name) in enumerate(fields):
        r = stages[k]
        y = 395 + 40*j
        fig.text(36, y+16, name)
        for i,(x,v,c) in enumerate([(525, int(r["wall_ns"])/1e9, ink),(660, float(r["cpu_s"]), teal)]):
            fig.bar(198, y+11*i, 294*v/scale, 9, c)
            fig.text(x, y+16, f"{v:.3f} s", 15, c)
        fig.text(817, y+16, f'{int(r["write_bytes"])/2**20:.1f} MiB', 15, muted)
    fig.text(36, 658, "Warm search excludes round zero and audit. The trace join includes matching and excerpts.", 15, muted)
    fig.text(36, 684, "Writes are Linux process counters. CPU covers the driver and waited children.", 15, muted)
    fig.text(36, 710, "Scheduling and I/O can both contribute to elapsed time. The gap does not isolate disk waits.", 15, muted)
    fig.save(folder/"profile.svg", 740)


def comparison(folder, label, population):
    rows = [r for r in read(folder/"latency.csv") if r["population"] == population and r["endpoint"] == "wall"]
    fig = Figure("Engine response time in milliseconds", label)
    y = 117
    for phase, heading in [("initial","Before edits"), ("delta","After three edits")]:
        if population != "all" and not any(r["phase"] == phase for r in rows):
            fig.text(36, y, f"{heading}   /   No complete block met the {population} screen", 17, bold=True)
            y += 54
            continue
        for group, title in [("typing","Calendar prefixes"), ("search","Warm search"),
                             ("launch_and_first","Launch and first response")]:
            subset = [r for r in rows if r["phase"] == phase and r["workload"] == group]
            if len(subset) < 2:
                raise ValueError("no complete comparison")
            fig.text(36, y, f"{heading}   /   {title}", 17, bold=True)
            for x, name in [(618,"p50"), (708,"p95"), (798,"p99"), (915,"n")]:
                fig.text(x, y, name, 15, muted, "end", bold=True)
            maximum = max(float(r["median_ms"]) for r in subset)
            for i, r in enumerate(subset):
                y += 31
                fig.text(36, y, r["variant"], 15)
                fig.bar(166, y-14, 354*float(r["median_ms"])/maximum, 15, ink if i == 0 else teal)
                for x, key in [(618,"median_ms"), (708,"p95_ms"), (798,"p99_ms")]:
                    fig.text(x, y, f"{float(r[key]):.2f}" if r[key] else "–", 15, ink, "end")
                fig.text(915, y, r["n"], 15, muted, "end")
            y += 47
    fig.text(36, y, f"Population {population}. Bars show medians with a separate linear scale for each group.", 15, muted)
    fig.text(36, y+25, "Warm search excludes audit. Dashes indicate too few samples to report a percentile.", 15, muted)
    fig.save(folder/f"comparison-{population}.svg", y+57)


if __name__ == "__main__":
    mode, folder, label = sys.argv[1:]
    if mode == "profile":
        profile(Path(folder), label)
    elif mode in ("quiet", "all", "idle"):
        comparison(Path(folder), label, mode)
    else:
        raise ValueError(mode)
