# Verification record

## Admin-1 province borders — 5 November 2026

Replaced the 8-degree grid (609 provinces) with 1,418 Natural Earth admin-1 provinces.
Also fixed the Resources-map compile error (`earth.rs`, missing `mut`) and an unused
`Land::from_world` that failed strict Clippy. `cargo fmt --all` reformatted several
files that were unformatted at the previous HEAD.

- `cargo fmt --all --check`, `cargo test --workspace --locked` (all passed) and
  strict Clippy: passed.
- Native `--earth-smoke`: `STATECRAFT_SMOKE_OK day=5 checksum=e4a976724dc79ff0`.
- Native `--earth-economy-smoke`: `STATECRAFT_EARTH_ECONOMY_OK day=13
  checksum=2ecc27cc0703d0a3 Congo=0,1,0,4`.
- The small-fixture `--smoke` was not rerun to completion; its first concurrent run
  timed out at the focus-sensitive stage 5, as previously recorded.
- Inspected native still captures: Resources over Congo, Political over Rhenmark.
- Importer checks: every polygon valid, no border segment shared by three provinces,
  coast-edge length 4,196° (grid catalogue 4,232°), union of each nation's provinces
  equal to its source outline within 7e-6 relative area.
- Rule bounds raised for the larger map: world population 4B (u32 national sums stay
  exact) and daily market orders 10M t. Developed-Earth peak bids are 1,418,000 t.
- The Congo test and native smoke now pick a hub-to-spoke link whose spoke already
  mines iron and makes steel, the precondition the scenario always assumed.
- `crates/statecraft_sim/tests/earth.rs` takes about 80 s in a debug test build.

Not measured: frame rate or memory with 15× more border vertices, Ground view in
every nation, label collisions at all zooms, long-session performance.

## Current checkpoint — 5 November 2026

Latest native visual revision: `8f5c2e0` (ownership and elevation seams), following
`a0ada7f` (continuous rivers), `4d48d07`
(macOS logo icon) and `89af93f` (domestic roads and coastal capital scenery).

- `cargo fmt --all --check`: passed.
- `cargo test --workspace --locked`: passed; do not use historical test totals below
  as the current count.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: passed.
- `./scripts/bundle-macos.sh --debug`: passed; bundle plist and ad hoc signature
  were also verified after icon integration.
- Native captures inspected: Sahelia and Hindustan wide river ribbons, then final
  Sahelia wide and close curved/tapered channels. Icon revision also launched and
  produced an inspected native frame.
- Initial concurrent river smoke failed its construction-button assertion. The
  isolated rerun with the window focused passed:
  `STATECRAFT_SMOKE_OK day=5 checksum=3943df352b24701f`.

Logs for that run are local `/tmp/sc-river-tests.log`, `/tmp/sc-river-clippy.log`,
`/tmp/sc-river-build.log` and `/tmp/sc-river-smoke-alone.log`; temporary files are
not durable repository evidence. Captures: `artifacts/local/world-fix/river-sahelia-final.png`
and `river-close-final.png`. These are bounded still/command checks, not proof of
smooth animation, all-camera label stability, all construction interactions or
long-session performance. Shader water is presentation-only; no simulation rules
were edited by these visual revisions.

The ownership/elevation revision also passed fmt, locked workspace tests, strict
Clippy, debug bundling and isolated Earth smoke with the same day-5 checksum
`3943df352b24701f` (`/tmp/sc-gen-smoke-final.log`). Inspected final native Swahilia
wide, hill and close-border captures plus Nordmark. Regression tests sample country
ownership across plots, national-border/DEM height continuity and unchanged world
state. This covers the reported scenarios, not every possible border or slope.

## Historical verification records

The remainder records earlier milestones and their original test counts,
checksums and measurements. It is not a statement of the current build's test
count or renderer performance. Later corrections supersede earlier claims.


Apple M1, 16 GB RAM, macOS 15.7.4, Metal; Rust 1.97.1, Bevy 0.20.1.

- `cargo fmt --all --check`: passed.
- `cargo test --workspace --locked`: 34 tests passed (19 economy, 4 Earth geography, 3 natural data, 8 presentation).
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: passed.
- Native arm64 debug bundle built with optimized dependencies and local ad hoc signing.
- The native smoke workflow exercises paid construction, focused Enter activation,
  local/world cameras, border policy and validated checkpoint continuation. GPU
  captures are asynchronous, checked for visible pixels, and awaited before exit.
- Industrialise: all 456 tracked files match their audit-start SHA-256 values;
  its Git working tree remained clean. Reference tests ran only from a separate
  copy: 265 passed, two existing fuel-recovery failures, one skipped.

The independent headless release benchmark repeated exact state checksums across
10 runs. Three countries over 3,650 days recorded p50 0.71 µs and p95 1.00 µs per
day (`a5047d9dd0bd175f`). The 96-country / 192-province fixture over 365 days recorded
p50 66.42 µs and p95 108.71 µs (`65e387c56ddbfaa4`). These are simulation measurements,
not renderer performance or predictions for a complete 104-good world. They precede
the visual changes, which do not alter economic rules.

The renderer has been launched and inspected on this M1. Detailed screenshots and
native-check logs are local development artifacts, not golden-image regression
specifications. Desktop automation's coordinate actions intermittently reported
`noWindowsAvailable`; focused widget activation is additionally covered inside the
native smoke workflow. Multi-hour memory, thermal, GPU latency, energy and broad
human interaction testing remain necessary before claiming production readiness.

Map milestone: native Metal map and separate construction captures were inspected.
The final smoke check waits for all three nonblank GPU readbacks, including retries
when occlusion or a scene switch precedes presentation. Shader startup is provisional;
a synchronous compilation experiment was removed to avoid blocking interactive startup.

Terrain refinement: inspected native regional and political Metal captures, including
forests, fields, town roofs, border hierarchy and the surrounding coast. The check
also exercises the P map-mode key and a camera change from regional to far zoom.
The unchanged economic smoke state remains day 5, checksum `6eed92d40e5fbc55`.
Noise continuity and sRGB-to-linear vertex conversion now have regression coverage.
Terrain preparation logs CPU milliseconds and terrain/vegetation vertex counts.
These bounded-region counters are instrumentation, not a claim about full-world GPU
cost or long-session battery/thermal behaviour. 4x MSAA is a deliberate readability
trade-off that still needs sustained energy/GPU profiling on developed regions.

The fixed geographical still workflow was also run from a fresh isolated save
directory and its native capture inspected (`artifacts/local/geography-reviewed.png`).
It fixes framing independently of scripted smoke transitions. Initial paused
startup now receives bounded redraw warmup; normal reactive pacing follows.
Latest format, 25 workspace tests, strict Clippy and arm64 debug bundle all pass.

FPS pass: replaced reciprocal update-delta smoothing with render-schedule throughput
sampling, added a readable counter and mean frame interval, and provided F10 uncapped
mode. Indexed map geometry has colour-seam regression coverage. The native smoke
check asserts that the render counter advances and uncapped presentation is enabled.
Earlier screenshot FPS numbers used the old update-loop estimator and must not be
used as before/after performance measurements. No sustained FPS claim is made.

Native FPS smoke passed on Metal with checksum `6eed92d40e5fbc55`; all three
readbacks completed, the render counter advanced, and AutoNoVsync was asserted.
The FPS overlay was visually inspected. Indexed playable terrain has 36,700 unique
vertices versus 213,084 source entries (same triangle count); this is a geometry
reduction, not an assertion of an equivalent FPS improvement.

## Earth and regional data verification, 3 November 2026

The `earth::update` startup panic (Bevy B0001) was caused by two mutable
`Visibility` queries whose filters didn't prove disjointness. Territory patches
now exclude markers, and markers exclude patches. A regression test initializes
and executes that actual system with both component groups and checks visibility
in world/local transitions. Ordinary `cargo run --locked` stayed alive without
a panic; the rebuilt native app was brought forward and its Earth map inspected.

Format, 34 workspace tests and strict Clippy passed after the terrain/border
fixes. The debug arm64 bundle was rebuilt. The isolated `--earth-smoke` check
passed on Metal with day 5 checksum `2654c093e3f70cfa`: all 34 leadership choices,
paid construction, focused button activation, camera transitions, save/load,
trade closure, political mode and AutoNoVsync were exercised. The optional
three-capture Earth smoke run previously timed out awaiting nonblank readbacks;
that workflow is not counted as a pass. Separate fixed native still captures
are used to inspect regional rendering without those transitions.

The East African cached pipeline rebuilt identically (including manifest hashes).
A data test caught WorldCover open-ocean nodata being treated as land; preprocessing
now checks those cells' zero elevation before normalizing them to water. Native
Zanzibar inspection exposed overly wide borders, which now use bounded zoom
categories. Coarse regional colours follow the global raster; detailed colours
remain local. Geographic reserve depletion, ownership independence, money
conservation and exact save continuation are covered by tests.

The FPS counter now counts render schedules with an acquired surface, rather than
all render-schedule invocations. It is throughput, not display-present latency or
GPU execution time. Short still captures and smoke runs establish neither minimum
FPS nor long-session thermal/energy behaviour. Native automation continues to
intermittently report `noWindowsAvailable`; scripted widget activation covers
commands, while actual Metal pixels are inspected separately.

Final fixed native stills of the dark menu and Zanzibar regional terrain were
inspected. The final close view confirms narrower borders and visible terrain
without the earlier wide coastal ribbons. The menu readiness message no longer
uses instantaneous FPS as a loading flag: a sleeping static menu can legitimately
report zero render throughput after startup. Bundle signature verification passed;
font/data notices and editable geographic sources are included in Resources.

## Native UI continuation, 4 November 2026

The banner and panel changes in `1a73ada` were followed by a world-map coast pass.
`cargo fmt --all --check`, `cargo test --workspace --locked` (83 tests),
`cargo clippy --workspace --all-targets --locked -- -D warnings`, and
`./scripts/bundle-macos.sh --debug` passed. The bundle includes all shipped OFL
font notices and font provenance, including Cinzel and Playfair Display.

Native Metal stills were inspected for regional settlement banners, the textured
Economy dock, and 1024 × 768 layout. The narrow top bar fits without wrapping money
into the map; metric rows grow when their labels wrap. A live, isolated Earth
campaign was used to click Economy and Production, scroll the workspace, and close
the dock. The visible town and selected province were preserved on closing.
These checks cover those interactions, not every construction tool or a physical
trackpad. Unit coverage checks banner ownership/name/position refresh and stable
population ties, plus whole-label exclusion at edges and under panels.

The coastline pass was inspected at camera distances 12 and 11.99, including a
1366 × 768 native still. Regression coverage checks approximate screen-space line
width across the former 3/12-unit thresholds and transparent outer halo vertices.
Captures are local artifacts in `artifacts/local/continuation/`; they are not
golden-image tests or evidence of sustained rendering performance.

The small-fixture `--smoke` run reached paid construction and checkpoint load but
failed its `renderer frame counter must advance` assertion after focus changes.
A retry was stopped when the owner requested the actual Earth map back on screen;
neither run is counted as a native command-smoke pass. The visible app was restored
to an isolated Earth world view. No normal player checkpoint was used or written.

## Unified editing pass (2026-11-04)

Both chats' changes were retained in one checkout. Workspace tests, fmt and
Clippy with warnings denied pass, including peak-fixture conservation and
checkpoint continuation, gesture ownership, cursor anchoring and scroll DPI/event
batching tests. The arm64 debug app bundle builds and signs. A native Metal peak
city still was inspected at `artifacts/local/unified/peak-city-close.png`.

Two short scripted M1 runs compared synchronous with asynchronous coastline
rebuilds, after tile feature filtering and bounded upload changes. Zoom mean/p95/max
frame times were 19.17/79.80/121.05 ms before and 13.45/32.25/63.38 ms after.
Machine load was uncontrolled; these are diagnostic runs, not sustained FPS claims.
With new bakes paused during zoom, a third run measured 16.81/30.83/53.27 ms.
Different pan timings between runs confirm variable background load. Remaining
30 ms tail frames mean this is not a locked 60 FPS zoom result.

Earth command-smoke attempts did not produce a success record: a separate native
test window appeared blank and focus gating prevented acceptance from completing.
They are not counted as passes. Physical trackpad pinch smoothness and sustained
zoom responsiveness remain unverified.

The subsequent country-label pass keeps a fixed glyph atlas, uses hysteresis for
straight/curved switching and wraps whole words consistently. Its regression test,
workspace tests, fmt, Clippy and arm64 bundle build pass. Registration of the frame
counter moved to plugin finalization because Bevy replaces the root render graph
schedule during its own finalization. The isolated native Earth command smoke then
completed successfully: `STATECRAFT_SMOKE_OK day=5 checksum=3943df352b24701f`
(`/tmp/statecraft-acceptance-final.log`). This supersedes the earlier incomplete
command checks, not the stated limits on physical trackpad/long-session testing.

Correction: later rendered-frame logging showed zero presented frames during the
background world phases of those timing runs. Their numbers describe app-update
throughput and must not be treated as rendering FPS improvements. The measurement
now requires a focused window, samples rendered-frame advancement, resets when
focus is lost, and rejects phases without actual rendered frames. The reported
45 FPS zoom complaint therefore has no valid before/after result yet.

## Native provincial chain — 5 November 2026

The opt-in [playable provincial slice](provincial-playable-slice.md) passed:

- `cargo fmt --all --check`.
- `cargo test --workspace --locked`: 92 tests passed, including four new slice
  regressions. No failing/ignored tests.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`.
- `./scripts/bundle-macos.sh --debug`: signed local debug arm64 bundle built.
- Native provincial acceptance on Apple M1 / Metal:
  `STATECRAFT_PROVINCIAL_SMOKE_OK day=10 checksum=c17cdc57016aed88`.
  The real native intent queue constructed both factories, checked missing steel,
  dispatched delayed cargo, saved/loaded in transit, closed/reopened the corridor,
  paid for expansion and checked tool batch counts 0 → 1 → 0 → 2.
  Log: `/tmp/statecraft-provincial-final.log`; visually inspected capture:
  `/tmp/statecraft-provincial-final/chain.png`. The capture shows Ground behind
  Logistics, local inventories, resource use and the recovered two-batch toolworks.
- Existing national native smoke also passed:
  `STATECRAFT_SMOKE_OK day=5 checksum=2973f3017bd2ced7`
  (`/tmp/statecraft-default-native.log`).

An intermediate screenshot showed Markets instead of Logistics; the smoke now
explicitly selects the intended panel before capture. A subsequent first GPU
readback was blank; the bounded retry now waits for a visible native frame before
saving and accepting it. The final capture passed that check. Computer Use app
inspection timed out, so no manual clicking/scrolling acceptance is claimed.
The native scripted acceptance and rendered screenshot are the verified coverage.
No sustained performance, energy, thermal or long-session claim follows from these
short checks. Remaining campaign and transport limitations are in the slice document.

## Foreign inspection and complete review captures — 5 November 2026

Selection-based inspection now covers Country and its four tabs, Provinces, all
Economy tabs, enterprise accounts, trade and provincial logistics. The panel names
the selected province owner's country while the account bar and command authority
remain the nation led. Foreign summaries expose inspection directly; foreign
operating controls are hidden. Province cycling follows the inspected country.

Final checks passed: formatting, **93 workspace tests**, Clippy with warnings
rejected, and the debug arm64 macOS bundle build. The additional native UI regression
checks foreign rows and hidden controls; the navigation acceptance checks that
foreign inspection preserves the authoritative world, leadership and camera.
A final provincial native command smoke passed again at day 10 with checksum
`c17cdc57016aed88` after the inspection changes.

The review directory `artifacts/local/statecraft-review-2026-11-05/` contains
**37 native PNGs**: 15 panels/tabs/summary views for Aster and Marov, four local
freight states (starved, transit, disconnected and recovered), a foreign-cargo
inspector, Ground logistics and the menu. All report `STATECRAFT_STILL_OK`.
Tall captures include complete inspector contents. The foreign-cargo fixture adds
an explicitly authored Marov link and dispatches real starting ore; it does not
claim player-built route geometry. The capture manifest records fixtures and CLI
arguments; the offline gallery links original-resolution PNGs.

Representative foreign summary/production/cargo and local transit/Ground recovery
captures were visually inspected. This is rendered panel coverage, not exhaustive
manual clicking, scrolling, accessibility or trackpad acceptance. A further national
foreground smoke attempt lost focus during the parallel capture run and remained
incomplete; its log is explicitly labelled and is not counted as a new pass. The
previous successful national native smoke remains the verified national command
check. Computer Use inspection had timed out as recorded above.

`artifacts/local/StateCraft-review-2026-11-05.zip` packages full buildable source and
embedded assets/licences, the base commit and complete patch, updated docs, fixture
checkpoints, screenshots/gallery, reproduction scripts, check logs and a review
brief for another agent. It excludes build caches, the executable bundle, Git
history and unrelated `.DS_Store` data. Each delivered file has a SHA256 entry;
ZIP integrity is checked after writing. No performance claims are inferred.
