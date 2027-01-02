"""Tabulate published measurements only. No third-party code is run."""
import csv
import hashlib
import io
from pathlib import Path
import statistics
import sys
import zipfile

archive = Path(sys.argv[1])
if hashlib.sha256(archive.read_bytes()).hexdigest() != "54b1ebc5260de39ba6d7011638f1403c2ad8d37d4487c691e439d4684168cdda":
    raise ValueError("expected the pinned measurements.zip")
out = csv.writer(sys.stdout, lineterminator="\n")
out.writerow("file workload variant runs median_ms min_ms max_ms median_absolute_deviation_ms".split())
with zipfile.ZipFile(archive) as files:
    for filename in ("v6-rg/timings.csv", "v6-rg/replay.csv",
                     "resize/trials.csv", "resize/replication/trials.csv"):
        search = filename.startswith("v6-rg/")
        groups = {}
        for row in csv.DictReader(io.StringIO(files.read(filename).decode())):
            i = int(row["round"])
            if i < (0 if search else 1):
                continue
            if search:
                if row["equal"] != "true" or row["status"] != "0":
                    raise ValueError(row)
                key = row["input"], row["mode"]
                elapsed = int(row["wall_ns"])
            else:
                if row["exact"] != "true":
                    raise ValueError(row)
                key = row["mode"] + "-" + row["workers"], row["language"]
                elapsed = int(row["elapsed_ns"])
            times = groups.setdefault(key, {})
            if i in times:
                raise ValueError("duplicate trial")
            times[i] = elapsed / 1e6
        for key, times in sorted(groups.items()):
            expected = range(24) if search else range(1, 13)
            if set(times) != set(expected):
                raise ValueError((filename, key, sorted(times)))
            values = times.values()
            median = statistics.median(values)
            mad = statistics.median(abs(x - median) for x in values)
            out.writerow([filename, *key, len(times), *[round(v, 4) for v in
                         (median, min(values), max(values), mad)]])
