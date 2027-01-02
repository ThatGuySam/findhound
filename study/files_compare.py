"""Counterbalanced scanner trials with original, discovery, store and combined sources."""
import csv
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from run import repo


def revision(rev):
    return subprocess.check_output(["git","rev-parse","--verify",rev+"^{commit}"], text=True).strip()


def main():
    size, label, blocks = sys.argv[1:]
    if not label.isalnum() or int(blocks) < 4 or int(blocks)%4 or int(size) < 1000:
        raise ValueError("SIZE LABEL BLOCKS (multiple of four)")
    out = repo/"local/study"/label
    out.mkdir()
    original, candidate = map(revision, ["4d607632311c7a083bd293fcc78fed75bdc1c01f","1cbf659"])
    (out/"inputs.txt").write_text("\n".join([revision("HEAD"),original,candidate])+"\n")
    expected = None
    names = ["base","discover","store","both"]
    with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as scratch, (out/"times.csv").open("x", buffering=1) as f:
        for block in range(int(blocks)):
            # Each treatment precedes every other treatment once per four blocks.
            for position, step in enumerate([0,1,3,2]):
                variant = names[(step+block)%4]
                work = Path(scratch)/f"{block}-{variant}"
                (work/"study").mkdir(parents=True)
                for script in ["file_scan.py","host_load.py","run.py","python_cost.py"]:
                    shutil.copyfile(repo/"study"/script, work/"study"/script)
                for script in ["sources.py","store.py","tags.py","places.py","locate.py"]:
                    use = ((script=="sources.py" and variant in ("discover","both"))
                           or (script=="store.py" and variant in ("store","both")))
                    rev = candidate if use else original
                    (work/script).write_bytes(subprocess.check_output(["git","show",rev+":"+script]))
                (work/"local/study").mkdir(parents=True)
                subprocess.run([sys.executable,"-B","study/file_scan.py",size,"trial"],check=True,cwd=work)
                dest = work/"local/study/trial"
                with (dest/"check.csv").open() as check:
                    rows = list(csv.DictReader(check))
                actual = [(r["phase"],r["records"],r["changed"],r["rows_sha256"]) for r in rows]
                if expected is None:
                    expected = actual
                if actual != expected or len(rows)!=4:
                    raise ValueError("mismatched file scan")
                with (dest/"resources.csv").open() as data:
                    results = list(csv.DictReader(data))
                for r, result in zip(rows, results[1:], strict=True):
                    if r["phase"] != result["phase"]:
                        raise ValueError("phase mismatch")
                    info = dict(block=block,position=position,variant=variant,**r)
                    info.update(result)
                    if block==position==0 and r["phase"]=="full":
                        log = csv.DictWriter(f,fieldnames=list(info))
                        log.writeheader()
                    log.writerow(info)


if __name__ == "__main__":
    main()
