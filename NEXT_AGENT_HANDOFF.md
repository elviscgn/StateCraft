# Current review handoff — 5 November 2026

Review the provincial industrial slice and selection-based foreign inspection.
Start with `docs/provincial-playable-slice.md`, `docs/architecture.md`,
`docs/verification.md` and the four new simulation regressions in
`crates/statecraft_sim/tests/playable_provincial_slice.rs`. Native inspector
regressions live in `ui.rs` and `runtime.rs`.

The opt-in `--provincial-slice --save-dir DIRECTORY` uses the existing local freight
campaign authority, with funded construction, physical production, manual delayed
shipments, link closure and paid capacity expansion. Default Earth remains national.
International trade and AI construction remain disabled in the slice. Accounts and
working-buffer targets remain national; power is a fixed local daily budget.

Inspecting foreign nations does not require leading them: selected province owner
is the context for Country/Provinces/Economy panels. The top bar and command actor
remain the nation led. Foreign operating controls are hidden and commands retain
simulation ownership validation. Review this distinction throughout navigation.

A review ZIP is produced under `artifacts/local/`, with complete buildable source
and assets, diff, fixture checkpoints, native PNGs, capture manifest, check logs
and a separate `README-REVIEW.md`. It excludes `.git`, target caches and the binary
bundle. The foreign-freight fixture adds an explicitly authored Marov corridor
and dispatches actual Marov stock; it is review data, not player-built routing.

Prior handoff notes follow for historical context; the docs and actual Rust state
are authoritative for current behavior.

---

# StateCraft continuation handoff

Updated 5 November 2026 after `8f5c2e0` (settlement ownership and elevation seams),
`a0ada7f` (continuous rivers) and `4d48d07` (macOS icon).
Read this as current state; the former v10/uncompiled-construction handoff is obsolete.
The visual goal remains unfinished. The owner wants a much stronger Victoria 3-like
Ground view and has repeatedly rejected flat, cartoonish water and crude settlements.

## Start here

Read `AGENTS.md`, `docs/architecture.md`, `docs/industrialise-audit.md`,
`docs/world-rendering.md` and `docs/ground-visual-review.md`. Inspect current source
before changing anything. Industrialise at `../Industrialise` is read-only, including
its caches/dependencies/saves. The React prototype is a visual reference, not the app.
Keep `statecraft_sim` Bevy-free and deterministic. Do not invent income, stock,
transport capacity or unavailable gameplay to fill UI gaps.

## Current application

Native Rust 1.97.1 + Bevy 0.20.1, offline Earth campaign, 34 fictional countries,
609 provisional provinces and five economic goods. Ground opens by default. Native
panels overlay the scene without reframing it. Construction and construction UI
are compiled/scheduled: facility confirmation uses paid commands; local road/rail/
power drawings are saved route plans only. Layout sidecars are cosmetic metadata
bound to a world checksum, not authoritative local logistics.

World has political/physical presentations, national labels/flags and a dismissible
country summary (×). Ground shows darker neighbouring land, national borders and
foreign country names/flags at fixed national-frame anchors. Label priority and
collision margins reduce alternating visibility; do not replace anchors with
viewport-dependent samples. Ground navigation is constrained to national bounds
plus a margin, maximum distance 24, in interactive and still-capture paths.

Recent changes:

- District relocation, road/plot footprints, capital paving and built-up textures
  now check country ownership. A regression samples Swahilia, Zanzibar and Nordmark.
  Ground source heights are filtered/cached at mesh resolution and blend over DEM
  coverage boundaries; exaggerated narrow peaks are compressed. Border/DEM seam
  regressions cover the reported Swahilia failures. See the latest visual-review log.

- Terrain height queries match rendered triangles. Street edges sample terrain;
  buildings use dry/grade checks and level foundations. No town-wide green pads.
- Coarse/near settlements share street plans. Capitals derive from largest existing
  settlement per owner, with stable ties. Population-based cores are capped at 320;
  midrise centres require at least 2,000 people. Small civic model/plaza replaces
  the rejected oversized obelisk.
- Decorative roads stay within one owner and stop at water/foreign territory.
  Nearby coastal capitals have cosmetic quay/pier/shore buildings. These confer
  no shipping, trade income or port capacity. Physical maritime routing is absent.
- Ocean uses a custom embedded shader: displaced travelling swells, fine analytic
  wave normals, resolution fading and subdued sky reflection. No point-glitter or
  offshore white-speck foam layer. Not an FFT/fluid/refraction simulation.
- Rivers use joined curved ribbons, tapered sources and downstream animated ripples;
  former blue segment stamps are gone. River graph remains presentation drainage.
- Bundle script generates a full macOS ICNS from the supplied logo derivative.
  Original branding PNGs remain unchanged; provenance records the icon edits.

## What still needs work

The street grid is schematic, shore edging can look artificial, and rivers still
need better mouths, confluences and terrain incision. Coarse drainage/elevation and
some LOD transitions remain visible. Water is improved presentation, not a claim
of photorealism. Do not call the whole UI or Victoria-inspired goal complete.

Broader construction interaction, dense layouts, multi-zoom coastal clicks,
trackpad feel and label stability need human testing. No sustained FPS, thermal,
energy or long-session memory result is established. Keep counts bounded and use
batched meshes/LOD; do not add one entity per distant building/tree/wave.

## Capture and review

There is no hot reload: rebuild, launch/capture, inspect, fix and repeat. A running
old process does not update when the bundle is replaced. Use isolated save dirs.

```sh
cargo fmt --all --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
./scripts/bundle-macos.sh --debug

dist/StateCraft.app/Contents/MacOS/statecraft --lead Sahelia \
  --capture artifacts/local/world-fix/review.png --save-dir /tmp/sc-review

dist/StateCraft.app/Contents/MacOS/statecraft --lead Sahelia \
  --capture-town 'Sahelia 09' --capture-view 100,100,2.8 \
  --capture artifacts/local/world-fix/review-close.png --save-dir /tmp/sc-review-close

dist/StateCraft.app/Contents/MacOS/statecraft --world --lead Sahelia \
  --capture-view 10,-3,44 --capture artifacts/local/world-fix/review-world.png \
  --save-dir /tmp/sc-review-world

dist/StateCraft.app/Contents/MacOS/statecraft --smoke --earth-smoke \
  --save-dir /tmp/sc-review-smoke
```

`--capture-town` supplies the target; `--capture-view` supplies its distance when
combined. `--capture-size 1366x768`, `--capture-panel`, `--capture-menu`, `--light`
and `--capture-mode terrain|political` cover other reviews. Still captures suppress
interactive intents and cannot validate button/placement interactions. Run smoke
alone with its window focused; concurrent captures can disrupt native input checks.

## Latest evidence

River revision passed fmt, locked workspace tests, strict Clippy, debug bundling
and native captures. First concurrent smoke failed its construction-button assertion;
focused isolated rerun passed `STATECRAFT_SMOKE_OK day=5 checksum=3943df352b24701f`.
This does not certify all interaction or performance concerns.

Local screenshots (not guaranteed in a fresh clone):

- `artifacts/local/world-fix/river-sahelia-final.png` — latest wide river scene.
- `artifacts/local/world-fix/river-close-final.png` — latest close river/bridge scene.
- `artifacts/local/world-fix/river-hindustan-after.png` — first river ribbon pass,
  before final curve/source refinement.
- `artifacts/local/current-state/` — Zanzibar, capital/harbour, ocean, World,
  Sahelia, Nordmark and Hindustan; screenshot ZIP predates river revision.

The owner asked for screenshots and a downloadable ZIP including other countries.
Supply fresh files when reporting new visuals. Commit small coherent changes and
report limitations candidly. Do not treat old rejected captures as current evidence.
