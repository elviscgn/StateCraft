# Power-conscious presentation and freight throughput — 8 November 2026

Recipes, prices, paid costs, iteration order and checkpoint format are unchanged.
This work removes repeated reservation scans and inventory copies, reduces
unnecessary presentation updates, and corrects shared warehouse reservations for
secondary ports. Industrialise was not modified or executed. Existing uncommitted
game-development work was preserved.

## Simulation profile and comparison

A five-second macOS `sample` of the original headless Earth run found about half
of its samples in domestic dispatch, especially repeated scans of incoming cargo.
Supplier loops also copied all 112 inventory quantities just to inspect one good.

Daily replenishment now borrows stocks and reuses the incoming-cargo table built
after plant dispatch. It includes domestic, international and plant cargo;
state stockpiles also occupy destination capacity. Successful departures update
the table immediately. Ownership, actual stock, path continuity, shared route
capacity, cargo count, arrival dates and destination storage are still validated.
The table is transient, rebuilt after loading, and preserves rotating supplier,
good and destination order. Manual commands retain live reservation validation.

Normal Earth, passive Zanzibar leadership, 365 days, two repeated runs, development
profile with simulation optimization level 3, on the same Apple Silicon machine.
The machine was actively in use, including other compilation/test work. These are
short wall-time observations under contention, not isolated hardware benchmarks.

| Measurement | Before | After |
| --- | ---: | ---: |
| Daily tick median | 153.720 ms | 47.331 ms |
| Daily tick p95 | 584.291 ms | 363.886 ms |
| Slowest daily tick | 2,001.892 ms | 1,745.178 ms |
| Mean market/freight phase | 150.865 ms | 30.673 ms |
| Entire two-run workload | 168.016 s | 88.583 s |

The observed median is 3.25 times faster and the market/freight mean is about 80%
lower. Expensive individual days still cause native update-thread hitches; this
does not establish a minimum frame rate or sustained performance.

Both repeated runs were deterministic. The before/after final checkpoint files
are byte-identical:

- World checksum: `9a605e3a6312ad9f`.
- Checkpoint SHA-256: `08d122fa2109cad2387be0ef7fa987385dda9db81c4bbe6b33c80a7ea0628953`.
- Total money: 220,954,738 Crowns in both builds.

The focused reservation regression compares cached dispatch with fresh world
cargo scans over successive Earth days, checks goods and money, validates saves,
and reconstructs the simulation from a checkpoint mid-run.

A further thirty-day continuation from the same day-365 checkpoint also produced
byte-identical checkpoints (day-395 checksum `3a326da78abb80de`, SHA-256
`91286344d2e2c596da5637e722dd70f20625c2bdcc331c051dc98ed3fea6541d`).
`/usr/bin/time -lp` recorded user plus system CPU time of 6.52 s before and 4.35 s
after, about 33% lower for this short workload, including checkpoint I/O. Wall
time was 7.16 s and 4.82 s. This is CPU time, not electrical energy.

Review also found that the live incoming query only counted the first port's
plant cargo, while the phase table counted every port. All port endpoints share
one provincial warehouse. The live query now includes them all, so manual orders,
automatic dispatch and save validation agree. A separate regression fills a
warehouse with cargo through its second port and verifies that another domestic
order is rejected atomically, with goods and money conserved.

The final executable, including that correction, also replayed the complete
365-day fixture and produced the same byte-identical checkpoint. Its single-run
median was 47.378 ms, p95 368.430 ms and maximum 964.359 ms, with the same caveats
about host contention. The final signed bundle loaded an isolated copy of that
day-365 save and rendered Ground with the Country inspector successfully.

## Presentation and idle behavior

- Paused Ground joins paused World on a one-second idle timer, replacing its
  former 30 Hz timer. Menus also use the one-second timer, including after an
  uncapped session. Input/window events still wake updates immediately.
- Focused pacing ignores unrelated raw device events. Running views retained a
  30 Hz timer (raised to 60 Hz on 12 November, below) and camera movement a 60 Hz timer with VSync. Events may trigger
  extra redraws; these are scheduling targets, not hard FPS caps.
- The presentation clock stops water and cloud animation on pause, menus and
  focus loss. Resuming uses a bounded frame delta and never catches up time away.
  Economic stepping and explicit single-day commands keep their existing rules.
- Unchanged camera projections, transforms, cargo visibility and cloud positions
  avoid component writes. Hidden settlement labels skip terrain/projection work.
- Ground freight skips unchanged/hidden presentation and projects route points
  through the loaded region's frame instead of rescanning national geometry.
- F10 still enables foreground uncapped benchmarking. Focus loss restores VSync
  and background pacing; opening a menu also leaves continuous rendering.

The shadow map, MSAA, native resolution and asset detail have not been reduced.
No watt, battery-life, thermal or long-session measurement was made. Reduced
idle work and CPU time are the implemented mechanisms; actual energy savings
require an Instruments/Metal/power measurement on representative play sessions.

## Reproduction and verification

```sh
cargo test -p statecraft_sim --lib --locked cached_freight_reservations_match_live_cargo_scans_and_survive_reload
cargo test -p statecraft --locked --bin statecraft
cargo build -p statecraft_sim --bin statecraft-headless --locked -j 2
nice -n 10 target/debug/statecraft-headless --earth --days 365 --runs 2 --save /tmp/statecraft-performance/checkpoint.json
./scripts/bundle-macos.sh --debug
cargo fmt --all --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

Focused native tests: **77 passed, zero failures, one ignored**. The cached-dispatch
and shared-port reservation regressions passed. The playable debug bundle was
built and its signature verified before the full low-priority workspace checks.
Hidden native captures of Ground and World with Markets were rendered and visually
inspected using isolated `/tmp` saves. The final bundle, including the shared-port
correction, was rebuilt, signed, verified and inspected with the day-365 save.

Final required checks passed: `cargo fmt --all --check`,
`cargo test --workspace --locked` (**253 passed, zero failures, four ignored**),
and `cargo clippy --workspace --all-targets --locked -- -D warnings`. Workspace
checks ran in the background at lower CPU priority after the playable bundle was
available. No interactive smoke window interrupted the existing game session.

Local, ignored evidence is under `artifacts/local/performance-2026-11-08/`:
before/after benchmark logs, the CPU sample, regression logs and the identical
final checkpoint. Measurements exclude native rendering and GPU presentation.

## Running cadence raised to 60 Hz (12 November)

A player reported 16 FPS in Ground while running at 1×. The scripted `--measure`
run on a copy of that day-11,882 save, debug bundle, 2560×1536 at scale 2, gave:

| Phase | 60 Hz cap: FPS, p50, p99 | 30 Hz cap: FPS, p50, p99 |
| --- | --- | --- |
| World pan | 33.1, 16.7 ms, 241 ms | 14.5, 33.3 ms, 280 ms |
| Regional hold | 50.2, 16.7 ms, 175 ms | 25.5, 33.3 ms, 206 ms |
| Ground | 47.9, 16.7 ms, 182 ms | 25.4, 33.4 ms, 202 ms |

Frames fit 16.7 ms, so the 30 Hz running cap halved smoothness without saving
render work that was needed. Running views now use the 60 Hz timer. The 30 Hz run
is reproducible with `STATECRAFT_MEASURE_CADENCE=30 statecraft --measure`.

Not fixed: 175–280 ms p99 hitches remain while running, most likely simulation
days on the main thread. These are short single-machine runs, not sustained,
thermal or energy measurements; the higher cadence uses more power while running.

## Economic days off the frame (12 November)

On the same day-11,882 save, a simulated day took a median of about 190–210 ms
(p90 about 260 ms), all on the frame. Plant freight dispatch was about 87% of it.
Three changes cut a day to about 85 ms with byte-identical results (30-day world
checksum unchanged): the plant top-up pass skips goods whose stock already meets
the target before scanning cargo in transit; dispatch keeps a per-depot in-transit
table instead of rescanning every shipment; labour ranking caches its sort keys;
public-project procurement skips goods the project does not use.

Days now run on a worker. The live `Simulation` moves there with its warm caches
and the frame shows `Simulation::snapshot()`, a copy that keeps the fixed province
adjacency. Finished days replace the copy unless a command changed it, in which
case they are run again from the changed world (a snapshot continues exactly like
its original; see `tests/snapshot.rs`). Scripted smoke and capture runs still step
on the frame. The frame now pays a world copy and comparison, about 10–15 ms a day.

`--measure` on that save, 60 Hz cap:

| Phase | Before: FPS, p99 | After: FPS, p99 |
| --- | --- | --- |
| World pan | 33.1, 241 ms | 42.1, 35 ms |
| Regional hold | 50.2, 175 ms | 59.5, 33 ms |
| Ground | 47.9, 182 ms | 57.0, 38 ms |

Single frames of 100–250 ms still occur about once per phase from other causes.
These are short runs on one busy machine, not sustained or energy measurements.
