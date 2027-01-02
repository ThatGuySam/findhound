"""Linux host pressure at trial boundaries. No process names or configuration."""
import os
from pathlib import Path
import resource
import time

fields = ("sample_ns external_cores cpu_stall_pct mem_stall_pct io_stall_pct "
          "swap_in_pages swap_out_pages").split()


def snapshot():
    pressure = []
    for name in ("cpu", "memory", "io"):
        with open("/proc/pressure/"+name) as f:
            line = f.readline()
            if not line.startswith("some "):
                raise ValueError("missing pressure counter")
            pressure.append(int(line.split("total=")[1]))
    vm = dict(line.split() for line in Path("/proc/vmstat").read_text().splitlines())
    with open("/proc/stat") as f:
        ticks = list(map(int, f.readline().split()[1:9]))
    busy_s = (sum(ticks)-ticks[3]-ticks[4])/os.sysconf("SC_CLK_TCK")
    children = resource.getrusage(resource.RUSAGE_CHILDREN)
    own_s = time.process_time()+children.ru_utime+children.ru_stime
    return (time.monotonic_ns(), busy_s-own_s, *pressure, int(vm["pswpin"]), int(vm["pswpout"]))


def delta(before):
    ns, cores, cpu, mem, io, reads, writes = (b-a for a,b in zip(before,snapshot()))
    return [ns, cores*1e9/ns, *(us*1e5/ns for us in (cpu,mem,io)), reads, writes]


def idle(row):
    # Short intervals cannot reliably distinguish host activity at tick resolution.
    return ("sample_ns" in row and int(row["sample_ns"]) >= 500_000_000
            and -0.1 <= float(row["external_cores"]) <= 0.25
            and 0 <= float(row["cpu_stall_pct"]) <= 2
            and 0 <= float(row["mem_stall_pct"]) <= 0.1
            and int(row["swap_in_pages"]) == int(row["swap_out_pages"]) == 0)
