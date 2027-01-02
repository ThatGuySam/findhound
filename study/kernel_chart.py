"""Compare all four kernels and host conversion costs from a complete trial."""
from pathlib import Path
import sys
from chart import Figure, read, teal, gold, blue, muted, ink

folder = Path(sys.argv[1])
rows = {r["variant"]: r for r in read(folder/"summary.csv")
        if r["workload"] == "page" and r["n"] == "200000"}
trials = [r for r in read(folder/"cost.csv") if r["stage"] == "trial"]
assert len(trials) == 1 and len(rows) == 8
cores = float(trials[0]["external_cores"])
fig = Figure("Trace lookup with 200,000 sessions",
             f"80 lookups per call   /   {rows['native']['rounds']} rounds   /   {cores:.2f} other CPU cores in use on average")
fig.text(34, 119, "Variant", 15, muted)
fig.text(736, 119, "Median ms", 15, muted, "end")
fig.text(923, 119, "Min – max ms", 15, muted, "end")
items = [("native", "Rust native map", ink),
         ("rust_plain", "Rust plain", blue), ("blood_plain", "Blood plain", gold),
         ("rust_optimized", "Rust optimized", blue), ("blood_optimized", "Blood optimized", gold),
         ("pack", "Pack only", muted), ("rust_with_pack", "Rust with packing", teal),
         ("blood_with_pack", "Blood with packing", teal)]
max_ns = max(float(r["median_ns"]) for r in rows.values())
for i, (key, label, color) in enumerate(items):
    r = rows[key]
    low, median, high = [float(r[k+"_ns"])/1e6 for k in ("min", "median", "max")]
    y = 155+38*i+14*(i>=3)+14*(i>=5)
    fig.text(34, y, label)
    fig.bar(235, y-14, 390*median*1e6/max_ns, 15, color)
    fig.text(736, y, f"{median:.2f}", 16, ink, "end", True)
    fig.text(923, y, f"{low:.2f} – {high:.2f}", 16, muted, "end")
fig.text(34, 501, "Plain and optimized calls use prepacked input. Native Rust borrows the original pairs.", 15, muted)
fig.text(34, 526, "The last two bars include packing and optimized lookup. These times exclude SQLite and ranking.", 15, muted)
fig.save(folder/"page.svg", 554)
