# StateCraft

A native, offline economic strategy foundation for Apple Silicon macOS. The
current campaign uses real Earth geography with **34 fictional starting nations**,
1,418 provinces drawn from real state/province borders and 112 goods, from
wheat and iron ore to semiconductors, warships and fighter jets. Select and lead any
nation, including independent Zanzibar and Madagascar; southern Africa is Azania.
Inspect any selected country without leading it: panels follow the selected
province owner while the top account bar and command authority stay with your nation.
Countries share the same production, account, AI and paid-trade rules.

The map combines global relief with a higher-resolution East African terrain and
resource slice. The simulation covers provincial production and freight, world
trade over sea lanes, companies and private investment, households, money,
government bonds and private credit, population, education, diplomacy, wars and
provincial battles. See [architecture](docs/architecture.md) for the rules and
[geographical data and limits](docs/geographical-data.md).

The presentation is due a full overhaul toward a realistic look; see
[the handoff](docs/handoff.md) and [the Ground view plan](docs/ground-visual-plan.md).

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

The bundle includes the supplied StateCraft logo as its multi-resolution macOS
app icon and is locally ad hoc signed; distribution signing/notarization is deferred.
The native build has been exercised on Apple M1 / 16 GB / macOS 15.7.4 / Metal.

## Play the foundation

Ground opens by default. Click a province to inspect it; use the Ground/World
buttons or **G** to change scene. **J** focuses the selected nation and **B** leads
it without resetting its assets. Management panels overlay the scene and preserve
the camera. The World country card has an **×** close button; selecting again
reopens it.

An isolated physical industrial chain is available with
`--provincial-slice --save-dir /tmp/statecraft-my-chain`. It has provincial stocks,
paid construction, delayed manual freight, link closure and paid expansion.
See [play instructions and experimental limits](docs/provincial-playable-slice.md).

On the **World** map, choose **Resources** in the bottom-left map-mode
toolbar for a plain political-style resource map: flat blue ocean, opaque
coloured provinces, clear borders, and **no** satellite imagery, terrain
detail or drifting clouds. Each province uses its dominant *mapped* resource.
Use the right-side filters to tint only provinces with iron, copper, coal, oil,
gas, etc. Stronger shades indicate a larger estimated reserve **relative to
other provinces of the same resource**. Provinces with no mapped deposits stay
neutral; this does not prove they are geologically barren. Click a province
to see all mapped resource types and totals in its World inspection card.
Zoom in to see smaller exact deposit markers. Country markers and trade lanes
are suppressed in this mode to keep the resource map readable.
The estimates come from geographically fixed district sites, **not** operating
mines or authenticated reserves. The initial atlas is selective rather than
exhaustive; see [resource atlas](docs/resource-atlas.md).

Construction tools place facilities on the ground; confirmation spends real
materials and treasury cash through the simulation validator. Projects take five
economic days. Road, rail and power drawings are saved **route plans**, with no
transport capacity or economic effect. Coastal harbour scenery is decorative;
physical maritime routing and paid port mechanics remain future work.

| Control | Action |
| --- | --- |
| Left click / Tab | Select territory / next province |
| Left or right drag / WASD or arrows | Pan; Shift accelerates keyboard movement |
| Q/E / middle drag | Orbit; middle drag also tilts |
| Wheel / two-finger vertical scroll / pinch | Zoom; cursor position is preserved during zoom |
| Home / A | Frame the current country |
| G | Toggle Ground/World |
| Escape / H | Close tool, catalogue or panel / peek at the scene |
| Space / `.` | Pause/resume / advance exactly one day |
| 1 / 2 / 3 | 1× / 4× / 12× (base speed: two days per second) |
| F / M / C / L / T | Choose farm / mine / food / steel / tools placement tool |
| R / Enter | Rotate placement / finish a route plan |
| B / J | Lead / focus the selected nation |
| P | Cycle map presentation |
| Alt+1–9 | Open management destinations |
| F1 / F8 / F3 | Menu / light–dark theme / diagnostics |
| F10 | Toggle continuous uncapped rendering for measurement |
| F5 / F9 | Save / load checkpoint |
| F1 → New game | Start a fresh campaign and replace the current checkpoint |

Use **Trade → Open borders / Close borders** to change automatic imports and
exports. The sidebar shows **Trade · Open** or **Trade · Closed**; pressing O
no longer changes border policy.

Ground movement stays within the **country being viewed** plus a small margin,
with a maximum camera distance of 24. Select another country's province in World
view and click **Go to the ground** in Provinces to visit its physical terrain.
Foreign Ground visits are inspection only: the top bar, construction authority and
simulation commands remain with the led nation. Neighbouring terrain remains visible,
darker than the visited country, with borders and geographically anchored country
names and flags. Switching back to World frames the inspected nation rather than
automatically snapping to the led nation's capital. This is camera framing, not
a fog-of-war or diplomatic-access rule.

When a UI button has keyboard focus, Enter/Space activate that button; clicking
the map restores the global shortcuts.

The simulation stops advancing when the window loses focus. Sleep and slow frames
do not accumulate hours of catch-up. Running views target 30 updates/second and
camera movement targets 60 with VSync. Paused Ground, paused World, menus and
background idle use a one-second update timer; input still wakes the game
immediately. Water and cloud animation stop while paused or unfocused. See the
[performance record](docs/performance-2026-11-08.md) for measurements and limits.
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

The original supplied factory-and-sun logos are preserved byte-for-byte. The app
icon is a resized derivative with export margins removed; provenance is recorded
in `assets/branding/provenance.json`. Work Sans is embedded under its
[OFL licence](assets/fonts/worksans-OFL.txt). Geographic assets and processed data
carry [attribution and licences](assets/world/ATTRIBUTION.md). Industrialise source,
campaigns, dependencies and caches remain untouched.

## Current visual state and captures

Ground has continuous relief, terrain-following settlement streets, population-based
capital scenery, domestic connecting roads and decorative coastal quays/piers.
Ocean water uses displaced travelling swells and fine analytic wave normals;
rivers use joined curved meshes with downstream ripple animation. Both are cosmetic
shaders, independent of the simulation clock and checksum. Neither is a fluid,
bathymetry or navigable transport simulation.

The art remains provisional: street grids, shoreline edging, river mouths/junctions,
coarse drainage and some terrain transitions still need work. Victoria 3 is visual
inspiration only; no assets or mappings were copied.

Current screenshot paths and validation are in [the visual review](docs/ground-visual-review.md).
A local screenshot pack is `artifacts/local/current-state/statecraft-current-screenshots.zip`;
it predates the latest river revision. Latest river captures are in
`artifacts/local/world-fix/river-sahelia-final.png` and `river-close-final.png`.
Local captures are development artifacts and may not exist in a fresh checkout.


Country controls: click **Your country** or your name in the top bar for the home
dashboard. **Budget & education** funds workforce training. **Development** explains
industrial requirements, **Production** shows operating plants, and **Upgrades**
contains optional earned-point bonuses. Upgrade points do not replace education.
The opening guide is opt-in. New factories require a road or railway drawn to the
port/warehouse; existing completed plants retain their prior service. See
[industrial progression](docs/industrial-progression-2026-11-08.md) for stage gates,
paid priority supply, saved-route timing and remaining transport limits.
