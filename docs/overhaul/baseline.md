# Baseline before the overhaul (13 November 2026)

Measured on the owner's Mac before any overhaul change, so every step can be
compared against it. Raw results: `baseline-2026-11-13.json`. Pictures of the
same build: `docs/overhaul/references/current-game/` (local only).

- **Build:** debug bundle (`./scripts/bundle-macos.sh --debug`) of `main` at
  `6931852`; presentation identical to the visual pass `8b429eb`.
- **Machine:** Apple M1, 16 GB, macOS 15.7.4, window 2560×1536 physical pixels
  (scale 2), frame cap 60.
- **Save:** the day-16,778 Earth campaign (34 countries), about 21,000–22,000
  mesh entities, 5,200–7,400 visible.
- **One run.** Treat differences under about 10% as noise.

| Phase | Seconds | FPS | p50 ms | p95 ms | p99 ms | Worst ms | Frames over 33 ms | CPU mean | Memory peak |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| World, panning | 8 | 57.6 | 16.7 | 27.0 | 33.7 | 82 | 7 | 164% | 1.66 GB |
| World, zooming | 8 | 54.6 | 16.7 | 26.9 | 32.6 | 487 | 5 | 310% | 1.85 GB |
| Regional hold | 8 | 59.6 | 16.7 | 18.6 | 27.9 | 30 | 0 | 180% | 1.88 GB |
| Ground view | 12 | 59.0 | 16.7 | 18.9 | 28.5 | 108 | 1 | 202% | 1.94 GB |
| Paused (1 fps by design) | 8 | 3.0 | n/a | n/a | n/a | n/a | n/a | 8% | 1.92 GB |
| Background (1 fps by design) | 8 | 1.0 | n/a | n/a | n/a | n/a | n/a | 7% | 1.86 GB |

CPU is percent of one core. Paused and background deliberately update once a
second; their frame times are not comparable to the active phases.

## How to rerun

The benchmark needs an isolated save and the game window in front for the
first four phases, then behind it for the background phase. It aborts on any
focus change, so nothing else may take focus during the minute it runs.

```sh
mkdir -p /tmp/sc-bench
cp artifacts/local/overhaul-baseline/day-16778-checkpoint.json /tmp/sc-bench/checkpoint.json
python3 scripts/benchmark-macos.py \
  --binary dist/StateCraft.app/Contents/MacOS/statecraft \
  --save-dir /tmp/sc-bench --output /tmp/sc-bench-out --scenario earth-day-16778
```

Bring the game window to the front when it opens. When the log prints
`STATECRAFT_MEASURE_AWAIT_BACKGROUND`, switch to another app. The summary is
written to `--output`/`summary.json`. The day-16,778 save is kept in
`artifacts/local/overhaul-baseline/` in the owner's main checkout (not in
git). Use the same save and window size every time.
