# Verification record

## Inventory grid and item purchasing — 7 November 2026

- Country Inventory now displays all 112 goods as illustrated slots with real
  stock quantities, including empty items. Item markets have a monthly/current
  quote graph and quantity/cost/delivery controls using the existing paid command.
  The redundant “Build on the ground” buttons were removed.
- Required checks passed with two jobs: workspace tests **187 passed, zero failed,
  four ignored**; clippy with warnings denied; formatting. New regressions verify
  every inventory item opens its market, previews leave the world unchanged,
  missing ports block orders, real purchases conserve money/goods, and charts
  contain only observed quotes. Simulation rules were not modified.
- `./scripts/bundle-macos.sh --debug` rebuilt and signed the app; strict signature
  verification passed. Isolated native Inventory and Markets captures were
  visually inspected, including the day-zero empty-history explanation and the
  missing-port purchase blocker. Local images/logs are under
  `artifacts/local/inventory-market-2026-11-07/` (ignored generated artifacts).
  These short captures establish layout/launch behavior, not sustained performance.

## Ports, generation and industrial parks — 6 November 2026

- Ports, power choices and industrial parks were committed separately on `main`.
  A separate storage change disables development debug information and incremental
  caches; the bundle script uses two build jobs and replaces executables by rename.
- Final required checks passed: `cargo fmt --all --check`,
  `cargo test --workspace --locked -j 2` (**183 passed, zero failed, four ignored**),
  and `cargo clippy --workspace --all-targets --locked -j 2 -- -D warnings`.
  Regressions cover sea/land access, paid port and generator construction, fuel
  shortages, renewable output, saved fuel remainders, intermediate fuel costs,
  serviced park preference, capacity, payments and exact save continuation.
- Final `econ-probe` runs completed in order at 30, 360 and 1,800 days (the example's
  one/five model years). Every month validates the checkpoint and reconciles each
  good including transit, production, inputs, consumption, construction and spoilage;
  total money remains constant. No twenty-year run of these new rules was performed.
  At day 1,800 available/installed power was 10,540/10,560 MW in Laurentia,
  5,744/5,744 MW in Rhenmark and 67,740/71,744 MW in Eastasia. Passive Zanzibar,
  which never builds its port, runs out of gas and falls to 10/32 MW: new fuel
  shortages are physical, not patched with free imports.
- `./scripts/bundle-macos.sh --debug` built and signed the final native bundle.
  The packaged mechanics build passed an isolated native `--smoke`; after the
  final GDP-reporting correction, the final executable also completed an isolated
  native capture. Logistics and Energy catalogue screenshots were inspected for
  readable controls, material requirements, port availability and generation choices.
  A fresh persistent campaign was opened in `saves/ports-power-parks-20261106`.
- Measured with `du -sh`: main `target` **2.7 GB**, packaged application **188 MB**
  (previously measured 58 GB and 681 MB respectively). These are artifact sizes,
  not estimates of other worktrees or system caches. Short native captures do not
  establish sustained FPS, temperature, energy use or long-session performance.

Local logs and inspected images are in
`artifacts/local/ports-power-parks-2026-11-06/` (ignored generated artifacts).
See [architecture](../architecture.md#ports) for model limits and
[build storage](build-storage.md) for the debugger/rebuild tradeoff.

## Retained UI and twenty-year campaign — 6 November 2026

Read the [full performance and economy report](performance-2026-11-06.md) for
measurement scope, before/after UI timings, demand/price diagnosis and remaining
simulation latency.

- Worked on `main`; no Industrialise changes, runtime network access or economic
  balance changes. Management panels now patch retained live entities, skip hidden
  publication and bound running economic refresh to 4 Hz. Unchanged visibility
  no longer invalidates layout. Freight BFS retains transient search buffers.
- Required checks passed: fmt, workspace tests (**162 passed, zero failures, three
  ignored**), and clippy with `-D warnings`. The ignored UI profiler was run
  explicitly. Regression tests cover text, focus, scrolling, commands, disabled
  activation, layout change detection and reference-BFS equivalence.
- Three full passive Zanzibar/Earth runs reached day 7,300 with byte-identical
  checkpoints, checksum `1d652925dde16ac8`. The latter two runs reconcile all goods
  including spoilage every year, conserve 9,621,488 Crowns, validate saves and
  verify full-World equality after a year-ten save/reload and 30-day continuation.
- `./scripts/bundle-macos.sh --debug` rebuilt and signed
  `dist/StateCraft.app`. The first rebuilt bundle's isolated `--smoke` exited zero
  with its command/save/renderer checks. The final bundle was launched in
  `/tmp/statecraft-final-ui-review`; native screenshots were inspected for Economy
  Today and Logistics over Ground. A direct native still of the completed
  day-7,300 checkpoint also passed its pixel/readback check and was visually
  inspected (`artifacts/local/performance-2026-11-06/economy-year20.png`). This is
  a short visual inspection, not a sustained-performance measurement.
- An **extra** `--earth-economy-smoke` run fails its existing `Congo corridor`
  assertion before issuing commands: the current campaign no longer has the
  assumed spoke with both an iron mine and steelworks. This script was not
  rewritten or the world altered to satisfy it. The headless Earth logistics
  tests use a newer scenario path and pass. A second capture-enabled small-world
  smoke was stopped while backgrounded: its focus guard prevented progression.
  The ordinary smoke above and direct still captures are separate evidence.
- `statecraft-headless --earth --days 7 --runs 2` reproduced checksum
  `e9714fbe4f344506`, with phase timing output and no changes to saved rules.

## Eight minerals added — 5 November 2026

- New resource types, appended to the enum so saved names are unchanged: Platinum,
  Chromium, Tantalum, Tin, Tungsten, Zirconium, Fluorspar and Potash. They are
  mapped to the six legend families.
- 32 new hand-checked African sites, for example the Bushveld and the Great Dyke
  for platinum and chromium, Kivu and Rwanda coltan, Bisie tin, Danakil potash and
  Vergenoeg fluorspar. The catalogue now has 2,698 sites.
- Commodities without an MCS world reserve total (silica, tantalum) are sized by
  output. Without this, tantalum appeared 57% Asian.
- Continent averages across all 32 resources: Asia 33%, Africa 21%, Oceania 15%,
  South America 14%, North America 10%, Europe 8%. Excluding fuels: Asia 30%,
  Africa 22%.
- fmt, clippy and workspace tests passed. `--earth-smoke` gave `c30502d7fc5688d4`,
  and `--earth-economy-smoke` gave `0ad3c2cb1e231653` with the Congo corridor intact.

## Reserve-based endowment for all resources — 5 November 2026

- All MCS commodities are now sized by country reserves, or 20 years of output where
  that is larger or no reserve is published. Silica stays on output because it has
  no reserve data. Fuels and uranium use authored reserve shares.
- `assets/world/african-deposits.json` adds 111 hand-checked African mines and districts as
  locations. The importer asserts each one is inside its Natural Earth country; this
  caught a wrong-sign longitude for Simandou and three offshore points.
- Rebuilt catalogue: 2,283 sites.
- Provinces with at least one site:

  | Nation | Before | After |
  |---|---|---|
  | Congo | 10 of 44 | 23 of 44 |
  | Sahelia | 32 of 138 | 41 of 138 |
  | Nubia | 7 of 63 | 14 of 63 |
  | Laurentia | 44 of 48 | 42 of 48 |

- Africa's share now includes phosphate 81%, cobalt 60%, manganese 38% and bauxite
  27%, but iron only 3% and coal 1%.
- Tests now check the new leaders (coal: Laurentia; phosphate: Maghreb; bauxite:
  Sahelia; manganese: Azania), at least 80 hand-checked sites, and at least 20
  Congo provinces with sites.
- `cargo fmt --check`, `cargo test --workspace --locked` and `cargo clippy` passed.
  `--earth-smoke` gave `22b5abced2a19072`, and `--earth-economy-smoke` gave
  `e4a9ff2c5b53ab03` with the Congo corridor intact. In one combined run the earth
  smoke printed nothing; a rerun on its own passed.
- A Resources capture shows most of Congo, East Africa, the Sahel and southern
  Africa coloured.

## African rare earths by geological resource — 5 November 2026

- `scripts/import-resources.py` rebuilt `resource-sites.json` with 1,978 sites. Rare
  earths now use MCS reserves, or 20 years of output where no reserve is published,
  plus 16 named African deposits sized by their published resources. The basis
  totals 108.8 Mt TREO, of which 18.5 Mt is the named African deposits.
- The importer asserts each named deposit is inside its stated Natural Earth country
  and inside a game province. Ampasindava had to move onshore to 48.15 E, 13.90 S.
- `cargo test --workspace --locked` passed. The new
  `african_rare_earths_follow_published_geological_resources` test checks all 12
  requested deposits, ordering and size ratios by contained oxide, the
  Proven/Surveyed/Reported states, grade and difficulty differences, Africa's share
  between 12% and 25%, and Eastasia's lead. `cargo clippy` and `cargo fmt --check`
  were clean.
- `--earth-smoke` gave checksum `1055cc4583f1426a`. `--earth-economy-smoke` gave
  `528cb07efb7dae76` with the Congo corridor intact. Both checksums changed because
  the catalogue changed.
- A Resources capture shows battery-family provinces in Tanzania, Malawi, Angola and
  South Africa. Nubia, Congo and the Sahel still look sparse. That is the MRDS
  location bias in the other commodities, which this change does not address.
## Map selection and Ground labels — 5 November 2026

- World map clicks pick in two steps: the first click in a country chooses the
  country (outline and country resource totals); a second click inside it picks the
  province (white outline, province totals, its deposit markers). Province lists,
  Tab and Ground clicks pick a province directly.
- Resources mode no longer draws every deposit marker when zoomed in. Markers are
  drawn and clickable only for the picked province; the province tint is the overview.
- Ground province labels follow the country being shown. Before this, viewing a
  foreign country placed the player's province labels at the frame centre.
- A selection change rebuilds only the selection outline, not every world border.
- fmt, strict Clippy and workspace tests passed. Native `--earth-smoke`:
  `checksum=70942c6ae2aa1688`, the same on the previous commit; the earlier
  `e4a97…` record below came from an intermediate build. `--earth-economy-smoke`:
  `checksum=f9e83d7b162903bf Congo=0,1,0,4 Zanzibar_import=1t_Tools`.
- Inspected still captures: Eastasia Ground, Swahilia Resources (country level).
  Not inspected: an interactive second click, frame time during selection.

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


## Schools/catalogue merge recovery (6 November 2026)

Recovered the interrupted merge of the schools branch into `claude/rankings-graphs`.
Schools and universities retain paid construction, provincial materials and seat
counts, while education retains national skill multipliers. Updated the construction
regression to consume the actual catalogue materials and compare exact save/load
continuation while a school is under construction. Classroom tests cover funded
progress, no education funding, convergence and university staffing requirements.

Earth household basic tool demand is now one unit per 2,000 residents per day,
rounded up. The small prototype retains its original basket, stock targets and
short recipes; its freight/construction experiments continue to test those rules.
The recipe catalogue is compiled into an immutable indexed table.

A three-second macOS `sample` of the one-year passive Earth campaign identified
repeated linear warehouse searches inside `replenish_provinces` as the dominant
sampled stack. `World::province_stock` now uses the existing direct warehouse
lookup, retaining its fallback for sparse/reordered fixtures. One-year checkpoints
before and after this lookup substitution compared byte-for-byte equal with `cmp`.
This establishes unchanged output for that campaign, not a general performance
bound. Sampling and short native checks establish no minimum FPS, power, thermal
or long-session guarantee.

Native checks use isolated directories under `/tmp/statecraft-takeover-*`.
The command smoke reported `STATECRAFT_SMOKE_OK` at day 5; a rendered Ground
capture and the rankings graph at day 365 were visually inspected. The latter
reported `STATECRAFT_STILL_OK`. Existing user saves and the running user session
were not modified. Logs, captures and diagnostic checkpoints are temporary local
artifacts, not packaged regression fixtures.

Final verification: `cargo fmt --all --check`,
`cargo test --workspace --locked` (**157 passed, 2 ignored**), and
`cargo clippy --workspace --all-targets --locked -- -D warnings` all passed.
`./scripts/bundle-macos.sh --debug` rebuilt and signed the arm64 bundle. The final
`--smoke --save-dir /tmp/statecraft-takeover-smoke-verified` run passed at day 5,
checksum `d1bdd71d8b5f5fec`.
