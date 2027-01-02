"""Build and compare the two kernel files from reviewed, committed revisions."""
import csv
import host_load
import hashlib
import os
from pathlib import Path
from family_report import variants, report
from paired import busy
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time

repo = Path(__file__).resolve().parents[1]


def snapshot(rev, name, target):
    commit = subprocess.check_output(["git", "rev-parse", "--verify", "--end-of-options",
                                      rev+"^{commit}"], cwd=repo, text=True).strip()
    data = subprocess.check_output(["git", "show", commit+":study/"+name], cwd=repo)
    (target/name).write_bytes(data)
    return name, commit, hashlib.sha256(data).hexdigest()


def validate(text):
    header = " ".join(text.split())
    buf = r"const uint8_t\s*\*\s*\w*\s*,\s*(?:size_t|uintptr_t|uint64_t)\s*\w*"
    for name, ret, args in [
        ("family_plain","uint64_t",buf), ("family_optimized","uint64_t",buf),
        ("blood_thread_enter","(?:int|int32_t)","(?:void)?"),
        ("blood_thread_leave","void","(?:void)?"),
        ("blood_last_trap_code","(?:int|int32_t)","(?:void)?"),
    ]:
        if not re.search(rf"\b{ret}\s+{name}\s*\(\s*{args}\s*\)", header):
            raise ValueError("Inspect generated declaration of "+name)


def main():
    label, rust_rev, blood_rev, rounds = sys.argv[1:]
    if not label.isalnum() or int(rounds) <= 0 or int(rounds)%8:
        raise ValueError("use alphanumeric label and positive multiple of eight rounds")
    out = repo/"local"/"study"/label
    out.mkdir(parents=True)
    blood = str(Path.home()/".blood/toolchains/v0.0.19/blood")
    os.environ["PATH"] = str(Path.home()/".cargo/bin")+":"+os.environ["PATH"]
    llvm = Path(os.getenv("STUDY_LLVM", repo.parent/"findhound-blood/.toolchain/llvm/usr"))
    if not shutil.which("clang") and (llvm/"bin/clang").is_file():
        os.environ["PATH"] = str(llvm/"bin")+":"+os.environ["PATH"]
        os.environ["LD_LIBRARY_PATH"] = ":".join(filter(None, (str(llvm/"lib"), os.getenv("LD_LIBRARY_PATH"))))
        os.environ["BLOOD_CC"] = str(llvm/"bin/clang")
    with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as scratch, \
            (out/"cost.csv").open("x",buffering=1) as log:
        work = Path(scratch)
        files = [snapshot(rev, name, work) for rev,name in
                 [(rust_rev,"kernel.rs"), (blood_rev,"kernel.blood"), ("HEAD","family_host.rs")]]
        with (out/"sources.csv").open("x") as f:
            w = csv.writer(f,lineterminator="\n")
            w.writerow(["file","commit","sha256"])
            w.writerows(files)
        for command in [[blood,"--version"],["rustc","-Vv"],["clang","--version"]]:
            subprocess.run(command,check=True,cwd=work)
        writer = csv.writer(log,lineterminator="\n")
        writer.writerow("stage command exit wall_ns user_s system_s rss_kib in_blocks out_blocks other_busy_cores".split()+host_load.fields)

        def timed(stage, argv):
            with (out/(stage+".log")).open("xb") as err:
                host = host_load.snapshot()
                ticks = busy()
                start = time.monotonic_ns()
                with subprocess.Popen(argv, cwd=work, stdout=err, stderr=subprocess.STDOUT) as p:
                    _, status, usage = os.wait4(p.pid,0)
                    elapsed = time.monotonic_ns()-start
                    p.returncode = os.waitstatus_to_exitcode(status)
            other = ((busy()-ticks)/os.sysconf("SC_CLK_TCK") - usage.ru_utime - usage.ru_stime)*1e9/elapsed
            writer.writerow([stage, shlex.join([Path(argv[0]).name,*argv[1:]]), p.returncode, elapsed,
                             usage.ru_utime, usage.ru_stime, usage.ru_maxrss, usage.ru_inblock, usage.ru_oublock, other, *host_load.delta(host)])
            if p.returncode:
                raise RuntimeError("see "+stage+".log")

        (work/"package.blood").write_text(
            'Package { name: "kernel", ffi: Ffi { symbols: ["family_plain", "family_optimized"] } }\n')
        timed("blood-lock", [blood,"pkg","lock"])
        rust = ["rustc","--edition=2021","-C","opt-level=3"]
        timed("rust-check",rust+["--crate-type=lib","--emit=metadata","kernel.rs"])
        timed("blood-check",[blood,"check"])
        timed("blood-lib",[blood,"build","kernel","--release","--emit","staticlib",
                           "--emit-header","kernel.h","-o","libfamily.a"])
        (out/"kernel.h").write_bytes((work/"kernel.h").read_bytes())
        validate((work/"kernel.h").read_text())
        timed("rust-lib",rust+["--crate-type=staticlib","kernel.rs","-o","libnative.a"])
        timed("host",rust+["family_host.rs","-L",".","-l","static=family","-o","host"])
        with (out/"artifacts.csv").open("x") as f:
            sizes = csv.writer(f)
            sizes.writerow(["artifact","bytes"])
            for artifact in ["libfamily.a","libnative.a","host"]:
                sizes.writerow([artifact,(work/artifact).stat().st_size])
        print("load before",os.getloadavg(),flush=True)
        timed("trial",["./host",rounds])
        print("load after",os.getloadavg(),flush=True)
        (out/"trial.log").rename(out/"trials.csv")
        report(out, int(rounds))
        for name in variants:
            timed("resources-"+name, ["./host", rounds, name])


if __name__ == "__main__":
    main()
