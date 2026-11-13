# 01: Lighting, post-processing and terrain

Read `00-start-here.md` first. This step changes how everything already in
the game is lit and how the ground looks. It adds no building models.

## Goal

The same scenes, but lit and graded like the references: warm sun, soft
contact shadows where buildings meet the ground, depth haze in wide views,
and terrain with real material variation (grass, soil, rock, sand) instead of
blurry colour blotches. Compare against `references/target-best/` (especially
the Workers & Resources, Transport Fever 2 and Victoria 3 shots) and
`references/current-game/`.

## What is wrong now

`crates/statecraft/src/scene.rs` sets up the world camera and lights:

- `Tonemapping::None` and `DebandDither::Disabled`: colours clip and look flat.
- `Msaa::Sample4`, no ambient occlusion, no fog, no colour grading.
- `GlobalAmbientLight` brightness 540, pale blue: fills every shadow and
  flattens shape.
- One `DirectionalLight` at 9,000 lux with one shadow cascade out to 160
  units: soft, blurry shadows at close range.

`crates/statecraft/Cargo.toml` enables `bevy_pbr` and `bevy_core_pipeline` but
not `tonemapping_luts`, `bevy_anti_alias`, `smaa_luts` or `bevy_post_process`.

Terrain is drawn by `ground.rs` (Ground stage), `surface.rs` (one baked ground
texture), `landscape.rs` (terrain colour and height), `townground.rs` (paving
under towns), `worldtiles.rs` (World map tiles), `coast.rs`, `ocean.rs` and
`ocean.wesl`, `river.wesl`.

## Steps

1. **Post-processing.** Add the Bevy 0.20.1 features `tonemapping_luts`,
   `bevy_anti_alias`, `smaa_luts` and `bevy_post_process`. On the world camera:
   tonemapping `TonyMcMapface` or `AgX` (try both and compare), deband
   dithering on, `Msaa::Off` with `TemporalAntiAliasing` (or SMAA if TAA
   ghosts on moving cars or water), `ScreenSpaceAmbientOcclusion` (it requires
   MSAA off), `DistanceFog` tinted to the sky, and a light `ColorGrading`.
   Keep UI cameras unaffected.
2. **Lights.** Lower ambient to roughly 150–300 and warm it slightly; tune the
   sun's angle and colour toward late morning; use 3–4 shadow cascades sized
   to the camera's zoom range so close views get crisp shadows. Consider
   Bevy's `Atmosphere` (in `bevy_light`) for the sky if it costs little.
3. **Terrain materials.** Replace flat colour with tiled PBR ground materials
   (grass, dry grass, soil, rock, sand, snow) blended by slope, height and
   climate, at two scales so it reads well both close and far. Use Poly Haven
   or Megascans textures (see `sources.md`), compressed (KTX2 with zstd if it
   helps memory). Keep the World map readable: political colours must stay
   clear in political mode.
4. **Water and coast.** Calm the shoreline foam frill; tune water colour and
   reflections to match the references.

## Checks

- After each sub-step: capture the 14 views in `references/current-game/` at
  1920×1080 into `artifacts/local/overhaul-captures/01-<substep>/`, and build
  a before/after board.
- Run the benchmark (as in `docs/overhaul/baseline.md`) after steps 1 and 3.
  Report frame time per phase against the baseline. If any phase gets more
  than about 50% slower, stop and discuss trade-offs with the owner.
- `cargo fmt`, strict clippy and workspace tests pass; the smoke test passes
  (keep its window in front).

## Done when

The owner has seen the before/after boards and the frame times and approved.
Record what was chosen (tonemapper, anti-aliasing, texture sources) in
`docs/overhaul/decisions.md`.
