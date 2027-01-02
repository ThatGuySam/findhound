"""Summarize measured scanner times. One independent linear scale per pass."""
from pathlib import Path
from statistics import median
import sys

from chart import Figure, read, ink, muted, teal


def chart(folder):
    data = read(folder/"batches.csv")
    n = int(data[0]["n"])
    fig = Figure("SQLite transaction batching", f"{n:,} synthetic records   /   Four alternating blocks   /   Tiki under load")
    for name, x in [("Median ms",645),("CPU ms",780),("Writes MiB",918)]:
        fig.text(x,113,name,15,muted,"end",True)
    y = 128
    for phase, title in [("full","Full index"),("three","Three edits"),("unchanged","Unchanged")]:
        for kind in ("review","trace"):
            group = [r for r in data if r["phase"]==phase and r["kind"]==kind]
            if len(group)!=8 or {int(r["n"]) for r in group}!={n}:
                raise ValueError("incomplete comparison")
            fig.text(36,y,title+"   /   "+("Audit" if kind=="review" else "Trace"),17,bold=True)
            y += 29
            results = []
            for original in [True,False]:
                rows = [r for r in group if r["module"].startswith("original")==original]
                if [(int(r["block"]),int(r["position"])) for r in rows] != [
                        (b,(b+int(not original))%2) for b in range(4)]:
                    raise ValueError("unbalanced order")
                results.append((median(int(r["wall_ns"])/1e6 for r in rows),
                                median(int(r["parent_cpu_ns"])/1e6+float(r["children_cpu_s"])*1000 for r in rows),
                                median(int(r["write_bytes"])/2**20 for r in rows)))
            peak = max(r[0] for r in results)
            for i, values in enumerate(results):
                fig.text(36,y,"Batched" if i else "Original",15)
                fig.bar(137,y-13,366*values[0]/peak,13,teal if i else ink)
                for x,v in zip([645,780,918],values):
                    fig.text(x,y,f"{v:,.2f}",15,ink,"end")
                y += 27
            y += 21
    fig.text(36,y,"Bars show elapsed time on a separate linear scale for each pair. CPU includes reaped workers.",15,muted)
    fig.text(36,y+25,"Writes measure OS traffic. No complete block passed the idle screen.",15,muted)
    fig.save(folder/"scans.svg",y+53)


if __name__ == "__main__":
    chart(Path(sys.argv[1]))
