#!/usr/bin/env python3
"""Observe a benchmark app launched through the normal macOS application API.

benchmark-launcher.c supplies native.pid and redirects the unchanged game's log.
This recorder never activates windows or injects input.
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import platform
import signal
import statistics
import subprocess
import sys
import time

sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("native_counters", Path(__file__).with_name("benchmark-macos.py"))
counters = importlib.util.module_from_spec(spec)
spec.loader.exec_module(counters)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--directory", type=Path, required=True)
    parser.add_argument("--scenario", required=True)
    args = parser.parse_args()
    # libproc CPU counters use the target's Mach clock units. A Rosetta recorder's
    # timebase is 1/1 while this arm64 game uses 125/3 on M1: do not mix them.
    translated = subprocess.run(["/usr/sbin/sysctl", "-in", "sysctl.proc_translated"], capture_output=True, text=True)
    if translated.stdout.strip() == "1":
        parser.error("Use native arm64 Python for the arm64 benchmark (for example /opt/homebrew/bin/python3)")
    folder = args.directory
    folder.mkdir(parents=True, exist_ok=True)
    start = time.monotonic()
    print("WAITING_FOR_BENCHMARK_APP", flush=True)
    while not (folder / "native.pid").exists():
        if time.monotonic() - start > 600:
            raise TimeoutError("Benchmark app did not launch")
        time.sleep(0.2)
    pid = int((folder / "native.pid").read_text())
    start = time.monotonic()
    awake = subprocess.Popen(["/usr/bin/caffeinate", "-d", "-i", "-w", str(pid)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    print(f"NATIVE_BENCH_PID {pid}", flush=True)
    rows, seen, previous, sleeps = [], 0, None, 0
    log = folder / "native.log"
    try:
        with (folder / "resources.jsonl").open("w") as raw:
            while True:
                current = counters.resources(pid)
                if current is None:
                    break
                wall, monotonic = time.time(), time.monotonic()
                row = dict(current, wall_s=wall)
                if previous:
                    elapsed = monotonic - previous[1]
                    sleeps += abs((wall - previous[0]) - elapsed) > 0.25
                    row.update(cpu_percent=(current["cpu_ns"] - previous[2]["cpu_ns"]) / 1e9 / elapsed * 100,
                               idle_wakeups_s=(current["idle_wakeups"] - previous[2]["idle_wakeups"]) / elapsed,
                               interrupt_wakeups_s=(current["interrupt_wakeups"] - previous[2]["interrupt_wakeups"]) / elapsed,
                               midpoint_s=(wall + previous[0]) / 2)
                previous = wall, monotonic, current
                rows.append(row)
                raw.write(json.dumps(row) + "\n")
                raw.flush()
                lines = log.read_text(errors="replace").splitlines() if log.exists() else []
                for line in lines[seen:]:
                    if line.startswith("STATECRAFT_MEASURE"):
                        print(line, flush=True)
                seen = len(lines)
                if monotonic - start > 600:
                    os.kill(pid, signal.SIGTERM)
                    raise TimeoutError("Benchmark did not finish")
                time.sleep(0.5)
    finally:
        awake.terminate()
        awake.wait(timeout=10)
    starts, phases = [], []
    text = log.read_text(errors="replace")
    for line in text.splitlines():
        if line.startswith("STATECRAFT_MEASURE_START "):
            starts.append(json.loads(line.split(" ", 1)[1]))
        elif line.startswith("STATECRAFT_MEASURE "):
            phases.append(json.loads(line.split(" ", 1)[1]))
    for phase in phases:
        begin = next(s["wall_s"] for s in starts if s["phase"] == phase["phase"])
        selected = [r for r in rows if begin <= r.get("midpoint_s", 0) < begin + phase["elapsed_s"] and "cpu_percent" in r]
        cpu = [r["cpu_percent"] for r in selected]
        phase.update(cpu_mean_percent=statistics.mean(cpu) if cpu else None,
                     cpu_p95_percent=counters.percentile(cpu, 95), cpu_peak_percent=max(cpu, default=None),
                     idle_wakeups_s=statistics.mean(r["idle_wakeups_s"] for r in selected) if selected else None,
                     physical_mib_peak=max((r["physical_mib"] for r in selected), default=None))
    result = {"scenario": args.scenario, "valid": len(phases) == 6 and "MEASURE_ABORT" not in text and sleeps == 0,
              "suspension_gaps": sleeps, "phases": phases, "macos": platform.mac_ver()[0],
              "checkpoint_sha256": hashlib.sha256((folder / "checkpoint.json").read_bytes()).hexdigest(),
              "mach_timebase": [counters.TIMEBASE.numer, counters.TIMEBASE.denom],
              "power_watts": None, "power_note": "powermetrics requires administrator access on this host; CPU and wakeups are not watts."}
    (folder / "summary.json").write_text(json.dumps(result, indent=2) + "\n")
    print("NATIVE_BENCH_COMPLETE " + str(folder / "summary.json"), flush=True)
    return 0 if result["valid"] else 2


if __name__ == "__main__":
    raise SystemExit(main())
