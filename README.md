# StateCraft

A native, offline economic strategy foundation for Apple Silicon macOS. Lead Aster
in a small fictional world with Marov and Veyra. Industry, shortages and trade use
physical stock, workers, electricity and actual counterpart payments.

This is a focused first milestone: **3 countries, 6 provinces, 6 settlements and
5 goods**. It includes a strategic 3D map, close settlement view, camera controls,
construction, AI investment, transport delays, a market, national accounts and
local checkpoints. Diplomacy, warfare, research, domestic freight networks and
the planned larger goods catalogue are future work.

## Run

Install Rust through [rustup](https://rustup.rs/) and Xcode Command Line Tools
(`xcode-select --install`) if needed. The repository pins Rust 1.97.1 and Bevy
0.20.1; Cargo.lock is committed. The first build downloads the toolchain and crates
and can take several minutes on an M1.

```sh
cargo run --locked
```

The game starts **paused**. Press Space or click Begin. Once dependencies are
cached, `cargo run --locked --offline` works. The built application needs no
network access, service, API key, browser, external asset directory or account.

To create a double-clickable application:

```sh
./scripts/bundle-macos.sh           # release build → dist/StateCraft.app
./scripts/bundle-macos.sh --debug   # faster iteration, optimized dependencies
open dist/StateCraft.app
```

The bundle is locally ad hoc signed; distribution signing/notarization is deferred.
The native build has been exercised on Apple M1 / 16 GB / macOS 15.7.4 / Metal.

## Play the foundation

Your initial tool works need Marov's steel. Veyra exports agricultural surplus.
Watch the market and stockpiles, commission capacity, and test closing Aster's
borders: stock already purchased will arrive, then new imports stop. Food, tools
and inputs can run short. There is no scripted win condition or economic boost.

1. Inspect Westhaven's industries, then press Space to run.
2. Click Greenfold (or press Tab) and commission a farm. Projects take five days
   and consume treasury cash plus real tools/materials.
3. Inspect other countries and compare their resource access, energy and accounts.
4. Enter a settlement, pan/orbit/zoom, then return to the world map.
5. Save before experimenting with borders or additional manufacturing capacity.

| Control | Action |
| --- | --- |
| Left click / Tab | Select / cycle provinces |
| WASD or arrows / right drag | Pan; Shift accelerates keyboard movement |
| Q/E / middle drag | Orbit; middle drag also tilts |
| Mouse wheel | Zoom |
| Home | Reset the current view |
| Enter / Escape | Toggle settlement/map / return to map |
| Space / `.` | Pause/resume / advance exactly one day |
| 1 / 2 / 3 | 1× / 4× / 12× (base speed: two days per second) |
| F / M / C / L / T / G | Commission farm / mine / food / steel / tools / grid |
| O | Open/close Aster's borders to new trade |
| F5 / F9 | Save / load checkpoint |

When a UI button has keyboard focus, Enter/Space activate that button; clicking
the map restores the global shortcuts.

The simulation stops advancing when the window loses focus. Sleep and slow frames
do not accumulate hours of catch-up. Viewing runs at about 30 updates/second,
camera input requests 60, and paused idle/unfocused work falls to about 1 Hz.
These are pacing targets, not a guarantee of minimum FPS.

Checkpoints default to `~/Library/Application Support/StateCraft/checkpoint.json`.
Loading restores paused. Writes atomically replace the current file and preserve
the previous valid checkpoint. A damaged current save falls back to that previous
file. Use `--save-dir /tmp/statecraft-test` for isolated experiments. Saves are
manual; there is no autosave or exit overwrite in this milestone.

## Test and measure

```sh
cargo test -p statecraft_sim --locked       # no Bevy/window/GPU required
./scripts/check.sh                        # formatting, workspace tests, strict Clippy
cargo run -p statecraft_sim --release --bin statecraft-headless -- --days 3650 --runs 5
cargo run -p statecraft_sim --release --bin statecraft-headless -- --copies 32 --days 365 --runs 5
cargo run --locked --offline -- --smoke --save-dir /tmp/statecraft-smoke
```

The headless runner prints tick p50/p95/max and exact repeated-run checksums.
`--copies 32` creates 96 countries and 192 provinces, with all real economies
executing and AI enabled. `--closed`, `--no-ai`, `--load FILE` and `--save FILE`
support reproducible experiments. The footer reports update FPS, last/peak tick
time and deferred work. `--smoke --capture /absolute/path.png` optionally records
a native frame after checking construction, view/camera changes, borders and saves.
Bring the smoke-test window to the foreground; its visual check waits for focus.

See the [visual map milestone](docs/map-milestone.md), the [Industrialise audit](docs/industrialise-audit.md),
[architecture and trade-offs](docs/architecture.md),
[verification record](docs/verification.md) and [next steps](docs/roadmap.md).

World meshes are procedural. The embedded DM Sans font is carried forward with
its [OFL licence and hash provenance](assets/fonts/provenance.json). Industrialise
source code, campaigns and other assets have not been copied or modified.
