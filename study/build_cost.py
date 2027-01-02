"""Time Cargo on a tracked source snapshot with no access to an existing app home."""
import argparse
import csv
import hashlib
import os
from pathlib import Path
import shlex
import subprocess
import tempfile
import time


def measure(work, env, out, writer, stage, command):
    log = out / (stage + ".log")
    with log.open("xb") as stream:
        start = time.perf_counter_ns()
        with subprocess.Popen(command, cwd=work, env=env, stdout=stream, stderr=subprocess.STDOUT) as p:
            _, status, usage = os.wait4(p.pid, 0)
            elapsed = time.perf_counter_ns() - start
            p.returncode = os.waitstatus_to_exitcode(status)
    writer.writerow([stage, shlex.join(command), p.returncode, elapsed, usage.ru_utime,
                     usage.ru_stime, usage.ru_maxrss, usage.ru_inblock, usage.ru_oublock])
    print(stage, round(elapsed/1e9, 4), "s", flush=True)
    if p.returncode:
        raise RuntimeError(f"{stage} failed, see {log}")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("revision")
    parser.add_argument("label")
    args = parser.parse_args()
    if not args.label.isalnum():
        parser.error("use an alphanumeric label")
    sha = subprocess.check_output(["git", "rev-parse", "--verify", "--end-of-options",
                                   args.revision+"^{commit}"], text=True).strip()
    out = Path("local/study") / args.label
    out.mkdir(parents=True)
    with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as tmp:
        work = Path(tmp).resolve()
        paths = ["Cargo.toml", "Cargo.lock", "src", "completions", "native/icons.swift"]
        # The original source predates the ignored test module in study/probe.rs.
        if subprocess.check_output(["git", "ls-tree", sha, "--", "study/probe.rs"]):
            paths.append("study/probe.rs")
        exported = subprocess.check_output(["git", "archive", sha, "--", *paths])
        subprocess.run(["tar", "-xf", "-", "-C", work], input=exported, check=True)
        home = work / "home"
        home.mkdir()
        env = dict(HOME=str(home), FINDHOUND_HOME=str(home/"synthetic"),
                   PATH=str(Path.home()/".cargo/bin")+":/usr/bin:/bin",
                   CARGO_HOME=str(Path.home()/".cargo"), RUSTUP_HOME=str(Path.home()/".rustup"),
                   CARGO_TARGET_DIR=str(work/"target"), TMPDIR=str(work),
                   FINDHOUND_HOST="study", PYTHONDONTWRITEBYTECODE="1", LC_ALL="C")
        versions = [subprocess.check_output([tool, "-Vv"], env=env, cwd=work, text=True)
                    for tool in ("cargo", "rustc")]
        (out/"source.txt").write_text(sha+"\n"+"".join(versions))
        with (out/"cost.csv").open("x", buffering=1, newline="") as f:
            writer = csv.writer(f)
            writer.writerow("stage command exit wall_ns user_s system_s peak_kib in_blocks out_blocks".split())
            for action, flags in [("build", ["--release"]), ("check", []), ("test", ["--no-run"])]:
                cmd = ["cargo", action, "--offline", "--locked", "-j2", *flags]
                for phase in ("first", "unchanged"):
                    measure(work, env, out, writer, action+"-"+phase, cmd)
            measure(work, env, out, writer, "test-run",
                    ["cargo", "test", "--locked", "--offline", "-j2", "--", "--test-threads=1"])
        binary = work/"target/release/finder"
        (out/"binary.txt").write_text(f"{binary.stat().st_size} {hashlib.sha256(binary.read_bytes()).hexdigest()}\n")


if __name__ == "__main__":
    main()
