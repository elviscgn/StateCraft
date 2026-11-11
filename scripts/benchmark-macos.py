#!/usr/bin/env python3
"""Record native rendered frames and per-process CPU/wakeup counters on macOS.

Launch with an isolated --save-dir. Raise the benchmark window for active phases;
switch away when STATECRAFT_MEASURE_AWAIT_BACKGROUND appears. No input is injected.
CPU percent is relative to one core, so a multithreaded process can exceed 100%.
Use native Python matching the game's architecture; Rosetta has a different clock.
"""
import argparse
import ctypes
import json
from pathlib import Path
import platform
import statistics
import struct
import subprocess
import time
import os


def resources(pid):
    buf = ctypes.create_string_buffer(1024)
    if LIBPROC.proc_pid_rusage(pid, 4, ctypes.byref(buf)) != 0:
        return None
    user, system, idle, interrupts = struct.unpack_from("=QQQQ", buf, 16)
    physical = struct.unpack_from("=Q", buf, 72)[0]
    # rusage_info reports Mach absolute-time units on Apple Silicon.
    cpu_ns = (user + system) * TIMEBASE.numer // TIMEBASE.denom
    return {"cpu_ns": cpu_ns, "idle_wakeups": idle,
            "interrupt_wakeups": interrupts, "physical_mib": physical / 1048576}


def percentile(values, p):
    values = sorted(values)
    return values[(len(values) - 1) * p // 100] if values else None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--save-dir", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--country")
    parser.add_argument("--scenario", default="earth")
    args = parser.parse_args()
    if platform.system() != "Darwin":
        parser.error("This recorder uses macOS proc_pid_rusage")
    translated = subprocess.run(["/usr/sbin/sysctl", "-in", "sysctl.proc_translated"], capture_output=True, text=True)
    if translated.stdout.strip() == "1":
        parser.error("Use native arm64 Python to record an arm64 game")
    if not (args.save_dir / "checkpoint.json").is_file():
        parser.error("Prepare an isolated checkpoint.json in --save-dir first")
    args.output.mkdir(parents=True, exist_ok=True)
    command = [str(args.binary.resolve()), "--measure", "--save-dir", str(args.save_dir.resolve())]
    if args.country:
        command += ["--focus-country", args.country]
    log = args.output / "native.log"
    env = dict(os.environ, RUST_LOG="statecraft=info,bevy_render=warn,bevy_winit=warn")
    rows = []
    seen = 0
    start = time.monotonic()
    previous = None
    with log.open("w") as stream, (args.output / "resources.jsonl").open("w") as raw:
        process = subprocess.Popen(command, stdout=stream, stderr=subprocess.STDOUT, env=env)
        print(f"NATIVE_BENCH_PID {process.pid}", flush=True)
        try:
            while process.poll() is None:
                now = time.time()
                current = resources(process.pid)
                if current:
                    row = dict(current, wall_s=now)
                    if previous:
                        elapsed = now - previous[0]
                        row["cpu_percent"] = (current["cpu_ns"] - previous[1]["cpu_ns"]) / 1e9 / elapsed * 100
                        row["idle_wakeups_s"] = (current["idle_wakeups"] - previous[1]["idle_wakeups"]) / elapsed
                        row["interrupt_wakeups_s"] = (current["interrupt_wakeups"] - previous[1]["interrupt_wakeups"]) / elapsed
                        row["midpoint_s"] = (now + previous[0]) / 2
                    previous = (now, current)
                    rows.append(row)
                    raw.write(json.dumps(row) + "\n")
                    raw.flush()
                lines = log.read_text(errors="replace").splitlines()
                for line in lines[seen:]:
                    if line.startswith("STATECRAFT_MEASURE"):
                        print(line, flush=True)
                seen = len(lines)
                if time.monotonic() - start > 300:
                    raise TimeoutError("Benchmark did not finish within five minutes")
                time.sleep(0.5)
        finally:
            if process.poll() is None:
                process.terminate()
            process.wait(timeout=15)
    starts = []
    phases = []
    for line in log.read_text(errors="replace").splitlines():
        if line.startswith("STATECRAFT_MEASURE_START "):
            starts.append(json.loads(line.split(" ", 1)[1]))
        elif line.startswith("STATECRAFT_MEASURE "):
            phases.append(json.loads(line.split(" ", 1)[1]))
    for phase in phases:
        begin = next((s.get("wall_s") for s in starts if s["phase"] == phase["phase"]), None)
        if begin is None:
            continue
        selected = [r for r in rows if begin <= r.get("midpoint_s", 0) < begin + phase["elapsed_s"] and "cpu_percent" in r]
        cpu = [r["cpu_percent"] for r in selected]
        phase.update(cpu_mean_percent=statistics.mean(cpu) if cpu else None,
                     cpu_p95_percent=percentile(cpu, 95),
                     cpu_peak_percent=max(cpu, default=None),
                     idle_wakeups_s=statistics.mean(r["idle_wakeups_s"] for r in selected) if selected else None,
                     physical_mib_peak=max((r["physical_mib"] for r in selected), default=None))
    result = {"scenario": args.scenario, "command": command, "macos": platform.mac_ver()[0],
              "machine": platform.machine(), "mach_timebase": [TIMEBASE.numer, TIMEBASE.denom], "exit_code": process.returncode,
              "valid": process.returncode == 0 and len(phases) == 6, "phases": phases,
              "power_watts": None, "power_note": "Watts require a separate authorised powermetrics recording; CPU and wakeups are not watts."}
    (args.output / "summary.json").write_text(json.dumps(result, indent=2) + "\n")
    print("NATIVE_BENCH_COMPLETE " + str(args.output / "summary.json"), flush=True)
    return process.returncode


LIBPROC = ctypes.CDLL("/usr/lib/libproc.dylib", use_errno=True)
LIBPROC.proc_pid_rusage.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_void_p]
LIBPROC.proc_pid_rusage.restype = ctypes.c_int
class MachTimebase(ctypes.Structure):
    _fields_ = [("numer", ctypes.c_uint32), ("denom", ctypes.c_uint32)]


TIMEBASE = MachTimebase()
assert ctypes.CDLL("/usr/lib/libSystem.B.dylib").mach_timebase_info(ctypes.byref(TIMEBASE)) == 0
if __name__ == "__main__":
    raise SystemExit(main())
