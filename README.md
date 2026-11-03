# StateCraft

A native, offline economic strategy foundation for Apple Silicon macOS. The
current campaign uses real Earth geography with **34 fictional starting nations**,
609 provisional provinces and five working economic goods. Select and lead any
nation, including independent Zanzibar and Madagascar; southern Africa is Azania.
Countries share the same production, account, AI and paid-trade rules.

The map combines global relief with a higher-resolution East African terrain and
resource slice. Borders, settlements and the construction stage remain foundations
for a larger game. Diplomacy, warfare, companies and physical maritime routing are
future work. See [geographical data and limits](docs/geographical-data.md).

## Run

Install Rust through [rustup](https://rustup.rs/) and Xcode Command Line Tools
(`xcode-select --install`) if needed. The repository pins Rust 1.97.1 and Bevy
0.20.1; Cargo.lock is committed. The first build downloads the toolchain and crates
and can take several minutes on an M1.

```sh
cargo run --locked
```

The branded menu opens first. Choose **Enter world** (or press Enter), then
press Space or click Begin to advance the paused simulation. Once dependencies are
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

Click a territory to inspect it, use **H** to focus its country, and **B** to lead
that country without resetting its assets. Enter opens the selected province's
construction stage. Build controls there spend treasury cash and real materials;
projects take five economic days. Save before experimenting. Existing paid
shipments still arrive after a country closes to new trade.

| Control | Action |
| --- | --- |
| Left click / Tab | Select territory / cycle nations (Shift reverses) |
| WASD or arrows / right drag | Pan; Shift accelerates keyboard movement |
| Q/E / middle drag | Orbit; middle drag also tilts |
| Mouse wheel | Zoom |
| Home | Reset the current view |
| Enter / Escape | Toggle settlement/map / return to map |
| Space / `.` | Pause/resume / advance exactly one day |
| 1 / 2 / 3 | 1× / 4× / 12× (base speed: two days per second) |
| F / M / C / L / T / G | Commission farm / mine / food / steel / tools / grid |
| B / H | Lead / focus the selected nation |
| P | Cycle automatic, political and terrain presentation |
| F1 / F8 / F3 | Menu / light–dark theme / diagnostics |
| F10 | Toggle continuous uncapped rendering for measurement |
| O | Open/close the player's borders to new trade |
| F5 / F9 | Save / load checkpoint |

When a UI button has keyboard focus, Enter/Space activate that button; clicking
the map restores the global shortcuts.

The simulation stops advancing when the window loses focus. Sleep and slow frames
do not accumulate hours of catch-up. Viewing runs at about 30 updates/second,
camera input renders continuously with VSync, and paused idle/unfocused work falls to about 1 Hz.
These are pacing targets, not a guarantee of minimum FPS.

Checkpoints default to `~/Library/Application Support/StateCraft/earth-checkpoint.json`.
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
cargo run --locked --offline -- --earth-smoke --save-dir /tmp/statecraft-earth-smoke
```

The headless runner prints tick p50/p95/max and exact repeated-run checksums.
`--copies 32` creates 96 countries and 192 provinces, with all real economies
executing and AI enabled. `--closed`, `--no-ai`, `--load FILE` and `--save FILE`
support reproducible experiments. The FPS overlay counts acquired-surface render
frames over wall time; it is separate from simulation tick timing. F3 shows tick
time and deferred work. `--smoke --capture /absolute/path.png` optionally records
a native frame after checking construction, view/camera changes, borders and saves.
Bring the smoke-test window to the foreground; its visual check waits for focus.

See the [visual map milestone](docs/map-milestone.md), the [Industrialise audit](docs/industrialise-audit.md),
[architecture and trade-offs](docs/architecture.md),
[verification record](docs/verification.md) and [next steps](docs/roadmap.md).

The supplied factory-and-sun logos are preserved. Work Sans is embedded under its
[OFL licence](assets/fonts/worksans-OFL.txt). Geographic assets and processed data
carry [attribution and licences](assets/world/ATTRIBUTION.md). Industrialise source,
campaigns, dependencies and caches remain untouched.
