# Ground visual review log — 4–5 November 2026

This is a chronological log: later revisions supersede earlier descriptions and
captures. Current rendering is consolidated in [world-rendering.md](../world-rendering.md).
The latest code checkpoint is `a0ada7f`: continuous curved river ribbons with
animated downstream ripples, following population-scaled capitals/harbours, domestic
roads, fixed foreign labels and the macOS logo icon. The original civic tower and
blue stamped rivers described below are no longer current. Latest final river
captures are `artifacts/local/world-fix/river-sahelia-final.png` and
`artifacts/local/world-fix/river-close-final.png`; the current-state ZIP predates them.

## Initial terrain and settlement pass (4 November)

Presentation-only changes; no statecraft_sim files or Industrialise files changed.

- Removed district-wide height plateaus and their cliff edges. Roads are now narrow,
  terrain-draped strips; lot pads are removed. The shared road/lot plan bends gently.
- Replaced five overlapping coastal shelves with a continuous vertex-colour water
  gradient on a fixed 320-square grid (204,800 triangles).
- Softened both cultivated-ground texture passes and relief normals.
- Derived one visual capital per owner from largest population, breaking ties with
  lowest settlement ID. Capitals have wider districts, mid-rise cores, central
  paving and a civic tower. This has no economic or political simulation effect.
- Increased clustered vegetation and retained chunk streaming with a hard maximum
  of 6,000 live placements. The far forest texture remains an abstraction.

Rebuilt the macOS debug bundle and inspected native captures for Sahelia, Zanzibar,
Congo, and close Sahelia town/capital views. Final images are under
artifacts/local/world-fix/: final-sahelia.png, final-zanzibar.png, final-congo.png,
final-capital-close.png. Baseline: before-sahelia.png. Intermediate close view:
after-sahelia-close.png.

Remaining weaknesses: models still have a stylised toy-like palette and silhouettes;
district layouts retain a grid skeleton; coarse/detailed town switching can still
pop; rivers have repetitive rounded joins, and shoreline geometry is angular in
places. Dense forest composition still needs work, particularly on Zanzibar.
This is visibly cleaner than the baseline, but is not Victoria 3 visual quality.
No minimum FPS, power, thermal or long-session claims were measured.

Validation: cargo fmt --all --check; cargo test --workspace --locked;
cargo clippy --workspace --all-targets --locked -- -D warnings; debug app bundle.
Earth native smoke printed STATECRAFT_SMOKE_OK, day 5, checksum
3943df352b24701f before the final canopy-size/civic-square adjustment. The final
repeat could not complete: the smoke runner requires a focused native window, and
the desktop automation surface reported cgWindowNotFound. That repeat was stopped;
it must not be counted as a passing final smoke run. Final native captures did
report still-capture success. The final Rust test and lint checks passed.


# Close-view follow-up — 5 November 2026

Street ribbons now sample both edges against the actual rendered relief triangles.
The previous analytic height function differed from the coarse visible mesh, burying
sections of road on hills. Local streets and footpaths use the same shared geometry
at both building LODs; minor streets fade with camera distance. Trunk roads use
opaque ribbons instead of repeatedly overpainted texture caps. Open-water gaps
split road polylines so they cannot stretch onto another island.

Town plans orient their main axis along the local contour. House footprints must
be dry and have at most 0.022 ground-unit elevation difference; steeper plots stay
empty. Each retained house has a level foundation at the highest footprint corner,
a varied setback/scale, and a footpath to an actual connected road node.
The placement regression covers Sahelia, Congo and Zanzibar, including simulation
checksum preservation. This remains a bounded decorative street plan, not traffic,
land ownership or urban development simulation.

Foreign terrain receives a darker, cooler baked grade. National boundaries have a
warmer bright centre and a narrower halo, while internal province lines recede.
The ocean uses two generated 256-square mipmapped textures, for ripple colour and
normals, on the existing fixed grid. Moving UVs animate the water without moving
vertices or adding wave entities. Its 500-second phase wraps by whole texture
repeats. Ground targets 30 Hz while paused for this visual animation; this is a
pacing policy, not a measured minimum frame rate or energy claim.

Inspected captures in artifacts/local/close-fix/: town-v1.png, slope-final.png,
capital-final.png, nation-v3.png, zanzibar-final.png. Also inspected two live native
ocean views to confirm motion while economic time stayed paused.
The initial water pattern was too regular and was replaced with softer directional
ripples. The distant view retains subdued minor streets rather than a bright grid.

Remaining limits: Kenney roofs and silhouettes are still stylised, the town road
skeleton is still a warped grid, steep terrain can leave sparse hill settlements,
and coastal outlines and river joins remain visibly schematic at very close zoom.
No sustained render, thermal, power or long-session measurement was performed.

Final follow-up captures: town-final.png and nation-final.png in the same directory.
Final validation passed: cargo fmt --all --check, cargo test --workspace --locked,
cargo clippy --workspace --all-targets --locked -- -D warnings, and the debug bundle.
The foreground Earth smoke run printed STATECRAFT_SMOKE_OK at day 5 with unchanged
checksum 3943df352b24701f (isolated save directory /tmp/sc-close-last-smoke).

# Dedicated ocean shader — 5 November 2026

The earlier scrolling StandardMaterial water was rejected in visual review for its
obvious diagonal pattern. It is superseded by the embedded ocean.wesl custom Bevy
material. A seamless 512-square normal texture synthesises 32 wave directions.
The fragment shader blends two differently scaled, independently moving samples
with slow swells, Schlick Fresnel, procedural sky reflection, GGX sun glints,
RGB depth attenuation and broken coastal wash. Derivative-based roughness reduces
subpixel glint aliasing. The first specular setting was excessive; the final pass
substantially reduces and caps its energy.

This is original code informed by established techniques, with no copied shader
assets or runtime downloads. References:
- https://developer.nvidia.com/gpugems/gpugems/part-i-natural-effects/chapter-1-effective-water-simulation-physical-models
- https://developer.nvidia.com/gpugems/gpugems2/part-ii-shading-lighting-and-shadows/chapter-19-generic-refraction-simulation
- https://bevy.org/examples-webgpu/shaders/shader-material/

Inspected ocean-shader-v1/v2/v3.png and ocean-close-v3.png under
artifacts/local/close-fix/, plus Sahelia ocean-shader-sahelia-v2.png.
The final water uses the existing bounded ocean mesh and one small normal texture;
only a time uniform changes each update. World state and simulation rules are
untouched.

Limits: the sky reflection is procedural, not a reflected scene capture. Depth
is an artistic proxy derived from coast distance, not surveyed bathymetry.
Shallow colour approximates transmission; the shader does not sample refracted
terrain. Wave normals move; there is no FFT surface displacement or fluid solver.
Coastline wash is constrained by the coarse distance mesh. The current visual
passes do not establish sustained GPU cost, frame rate, power or thermal limits.

The final ripple frequency is finer than v3, reviewed in ocean-shader-final.png;
the larger curled highlights were still too obvious at national scale.
Additional primary references for future surface displacement:
- https://dev.epicgames.com/documentation/en-us/unreal-engine/simulating-waves-using-the-water-waves-asset-in-unreal-engine
- https://www.ubisoft.com/en-us/studio/laforge/news/5WHMK3tLGMGsqhxmWls1Jw/making-waves-in-ocean-surface-rendering-using-tiling-and-blending

The native shader compiled and rendered in Zanzibar and Sahelia captures. Rust
workspace tests, formatting and clippy passed. The live shader window was inspected,
but focus/desktop-window availability prevented a reliable final live motion check;
still captures establish appearance, not sustained animation performance.

Final shader smoke limitation: the foreground run reached the keyboard-driven
Ground switch but failed the game.detail assertion at runtime.rs:873. A fresh
retry then stalled without focus and was stopped. These runs are not passing
final native smoke results. The last passing smoke checksum, before the custom
material replacement, was 3943df352b24701f. The final shader has passing Rust
checks and successful native still captures; the native UI smoke failure remains
unresolved.

# Travelling waves and map-label follow-up — 5 November 2026

The glitter/speckle ocean and the subsequent soft surface were both rejected.
The current embedded shader replaces the generated random normal texture with
three displaced swell fields and up to 24 fine directional wave scales. A weak
second harmonic shapes the crests; height derivatives supply their normals.
Each wavelength fades individually when unresolved, retaining fine detail during
close zoom. Sky radiance is stronger so surface shape is legible without offshore
point highlights. There are no offshore foam dots or GGX sparkle terms.
The fixed mesh topology remains bounded; only its shader positions move. The old
flat sea backdrop is below all troughs, and the water does not cast shadow maps.

Reviewed waves-v3.png, waves-close-v4.png and waves-sahelia-v4.png under
artifacts/local/close-fix/. Earlier waves-v1.png exposed intersections with the
old backdrop; that broken iteration was fixed before acceptance.

Country-name collision allocation now uses stable player/selection/ID priority,
with separate retention and entry margins, and the displayed camera zoom.
This avoids names trading places because UI entities change iteration order or
a subpixel gap changes. The country card has a larger × button; dismissing it
preserves camera, scene and province, while a new selection reopens it.
Unit coverage checks the dismissal/reopen behavior and subpixel label margins.

The native smoke test now targets the persistent sidebar Ground button. Its old
query could focus a dynamic country-card button that was then despawned by the
workspace refresh. It also allows queued activation to drain under the existing
overall timeout, rather than assuming a single-frame event path.

Remaining water limits: finite analytic wave model, coast-distance depth proxy,
procedural sky reflection, and no refracted scene or simulated breaking surf.
No sustained FPS, power, thermal or long-session claim follows from these captures.

Final validation for the travelling-wave/card/label changes passed:
cargo fmt --all --check; cargo test --workspace --locked;
cargo clippy --workspace --all-targets --locked -- -D warnings; debug macOS bundle.
The traced native Earth smoke completed all stages and printed
STATECRAFT_SMOKE_OK day=5 checksum=3943df352b24701f. This supersedes the earlier
failed/interrupted smoke attempts; the progress trace records focus transitions
and the completed keyboard, save/load and scene checks.

Final wide water capture: ocean-final-wide.png. Fine water:
waves-close-v4.png. Sahelia: waves-sahelia-v4.png. Country card with its larger
close control: country-close-final.png. All are in artifacts/local/close-fix/.
The app must be restarted to load rebuilt embedded shaders; an already running
instance retains its previous executable and materials.

Foreign-name anchor correction: Ground labels now use a fixed national-frame
sample instead of the visible-camera sample. Panning/zooming cannot recompute
their geographic anchor. They move on screen with the land and leave the viewport
with it. The previous viewport-relative approach caused the unwanted sliding.
Formatting, workspace tests, clippy and the debug bundle passed for this change.

Capital/harbour revision: domestic road planning is now partitioned by settlement
owner, and paths stop at foreign territory and water gaps. Nearby coastal capitals
have a cosmetic quay, timber pier and small shore building; these grant no
production, route capacity, stock or income. The oversized civic obelisk is removed.
Capital house counts now grow from the existing population-derived visual count
instead of a fixed 420-lot plan, and low-population capitals keep low-rise houses.
The generated city remains a stylised, bounded street-plan abstraction.

The neighbouring country names/flags now have fixed national-frame anchors, as
requested, so scrolling cannot shift the anchor to a different visible land patch.
Formatting, workspace tests, clippy and the debug bundle passed.

### Continuous river rendering (2026-11-05)

Replaced separately stamped blue river segments with one batched water ribbon. Shared
endpoint tangents and four Hermite subdivisions per drainage edge smooth bends;
tributary starts taper. An embedded river shader animates subtle downstream ripples
using upstream distance. The existing deterministic presentation drainage graph and
simulation rules are unchanged. Banks retain a subdued baked tint. This is surface
animation, not simulated fluid: mouths, junctions and terrain incision still need
more work, and the low-resolution drainage layout remains visible in some bends.

Inspected Sahelia and Hindustan wide captures, then final Sahelia wide and close views:
`artifacts/local/world-fix/river-sahelia-final.png` and `river-close-final.png`.
Before: `artifacts/local/current-state/ground-sahelia.png`.
Formatting, locked workspace tests/clippy, debug bundle and native launch passed.
The initial concurrent smoke failed the construction-button assertion; rerunning
alone with the app focused passed `STATECRAFT_SMOKE_OK day=5 checksum=3943df352b24701f`.
No performance claim is inferred from these short captures.

### Settlement ownership and elevation seams (5 November, `8f5c2e0`)

User screenshots exposed a needle-like East African peak, a district extending
across the Swahilia–Nubia border and torn relief at an elevation coverage edge.
Earlier reviews did not cover those views. District relocation, road-cell/lot
footprints, capital paving and built-up texture now check the actual country owner.
Nearest-site searches avoid rivers; farm scenery skips water/foreign centres.
Original simulation settlement positions, ownership and economic rules are unchanged.

Ground now filters source heights once onto a cached lattice at mesh resolution,
blends detailed/global elevation across the East Africa coverage perimeter, compresses
exaggerated peaks and reduces decorative hill amplitude. Snow tint is restricted to
raised relief. This is a presentation filter, not a correction of authoritative
geographical data. A full-grid shoreline experiment produced sawtooth edges in
captures and was reverted; the existing coastal mesh is retained.

Regression checks cover plot samples/road centres for Swahilia, Zanzibar and Nordmark,
Swahilia national-border height continuity, DEM longitude seams and unchanged world
state during presentation generation. Fmt, locked workspace tests, strict clippy and
debug bundle passed. Final native views inspected: `gen-swahilia-final.png`,
`gen-swahilia-border-close.png`, `gen-swahilia-hills-final.png`, and
`gen-nordmark-final.png` in `artifacts/local/world-fix/`. Before:
`before-swahilia-border.png`; the user's supplied screenshots also document the hill
and torn-geometry failures. `world-generation-fixes.zip` packages these local captures.
A Hindustan intermediate was inspected but is not final evidence: it included the
rejected shoreline experiment. A close capture requesting Zambezia 01 failed because
that settlement is outside Swahilia's loaded region; the final border capture uses
an explicit camera position instead.

Remaining weaknesses: coarse coast shapes, schematic grids and river mouths still
look artificial. Broader boundary/LOD/placement review remains necessary; these
specific fixes do not establish that all geography is correct or performance stable.

Final isolated Earth smoke passed `STATECRAFT_SMOKE_OK day=5 checksum=3943df352b24701f`
(`/tmp/sc-gen-smoke-final.log`), after focusing the test process.

### Ground close-view coherence pass (13 November 2026)

Review finding: the close Ground view read as a placeholder diorama: mixed art
styles, inconsistent scale, buildings on separate grey pads, abrupt rigid streets,
blotchy terrain, a cartoon coast frill, streaky sea, and an opening camera on empty
fields with a "Capital" label beside a lone factory away from the town.

Changes (presentation only; `statecraft_sim` untouched): baked town ground with
fading dead-end tracks (`townground.rs`); one matte grade for all Kenney models and
no brown multiply or untextured towers; trees, cars and service buildings rescaled
to the street grid; plazas without loose fences; calmer cultivated tones plus fine
grass detail; narrower coast lip and fainter foam; wider ocean wave directions and
weaker reflection; opening on the capital's town, labels below their main town, and
works, depots and ports seeded at the main town's edge.

Native captures, before and after, in `artifacts/local/ground-look/`:
`before-wete.png` / `after-wete.png` (Zanzibar capital, distance 1.2),
`before-wete-far.png` / `after-wete-far.png` (distance 3.5),
`before-sahelia.png` / `after-sahelia.png` (default `--lead Sahelia` opening) and
`after-zanzibar.png` (default `--lead Zanzibar` opening). Note that `--capture-town
Wete` frames the Zanzibar province's capital town, the first town in that province.

Remaining limits: city-kit apartment blocks and suburban houses are still two
Kenney families (now one palette); street plans are still a bent grid; the port
compound is oversized; the coastline geometry itself is still scalloped; town ground
is soft on the region-wide fallback texture until close tiles stream in. Still
captures do not establish frame rate, power, thermal or long-session behaviour.
