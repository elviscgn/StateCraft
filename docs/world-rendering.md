# World and Ground rendering

Current presentation guide, 5 November 2026, including river revision `a0ada7f`.
Visuals never grant population, inventory, money, production or transport capacity.
Historical implementation experiments are recorded in
[ground-visual-review.md](archive/ground-visual-review.md), not current specifications.

## Scene and camera

Ground is the normal opening scene; `--world` starts World. Ground/World buttons
and G switch scenes. The orthographic scene camera excludes the permanent rail
and top bar; a separate full-window UI camera draws overlays. Opening a management
panel, closing it or peeking does not change the camera.

Wheel/two-finger vertical scroll and pinch zoom; left/right dragging pans. Zoom
interpolation preserves the cursor's world position. Measured overlay rectangles
block map gestures; panel scrolling stays with the workspace under the pointer.
Ground targets are constrained to the player's national bounds plus a margin and
camera distance is capped at 24, including in still captures. Close Ground zoom
reaches 0.45. Neighbouring land is visible context, not unrestricted global Ground
navigation or a simulated fog-of-war system.

World uses three horizontally wrapped copies of shared geography, not three sets
of economic entities. Picks and labels wrap with them. Vertical framing is limited
to the playable band, 84°N to 58°S. Maximum distance depends on viewport aspect.

## World layers and labels

The offline 1800 × 900 Natural Earth raster supplies the global base on a flat
90 × 45 equirectangular map. `worldtiles.rs` bakes procedural relief/canopy,
farmland, roads and roofs at several zoom levels. Bounded background work and
texture uploads limit contention; tile budgets are not process-memory guarantees.
The East Africa window also contains packaged elevation and land-cover data.
Finer procedural texels elsewhere do not supply finer geographic evidence.

Political fills use country colours with bold national outlines and owner glow.
Terrain/Satellite retain their physical-map treatments. Trade lanes and coastal
markers are indicative overlays, not navigable paths or functioning port facilities.
Country names and flags share UI roots with fixed font sizes; each root projects
from a geographic anchor. Stable priority and separate retained/new collision
margins reduce labels alternating on/off at marginal zoom. Ground foreign-country
anchors are sampled in a fixed national frame, independent of camera target/zoom,
so scrolling does not reposition their underlying map locations.

The World country summary has an × close control. Dismissal preserves selection
and camera; selecting a country again or entering World reopens it. Settlement
banners derive from the most populous existing simulation settlement per country,
with stable ID tie-breaking. They do not invent population or economic status.
Work Sans is the current map/interface font; earlier curved Cinzel glyph layouts
are historical implementations.

## Ground terrain and water

The player's country and nearby neighbours share a continuous terrain surface.
Foreign territory has a darker/cooler tint, national borders are emphasized, and
internal province boundaries are subdued. Relief combines offline source heights
with presentation variation. Ground height queries interpolate the rendered
triangles so streets and foundations agree with the visible surface. Source
coastlines and drainage remain coarse, particularly at close zoom. Source elevation
is filtered onto a shared cached height lattice; regional/global DEM coverage blends
over its perimeter to prevent abrupt height jumps. Peak exaggeration is compressed.

`ocean.rs` registers two embedded materials:

- `ocean.wesl`: fixed-topology mesh with travelling displaced swells, multiple fine
  wave scales (a wide spread of directions and gentle steepness, so crests do not
  line up into white streaks) with derivative-based resolution fading, analytic normals, procedural
  sky reflection and coastal colour variation. No offshore point-glitter/foam
  overlay is used. It is not an FFT ocean, scene refraction or surveyed bathymetry.
- `river.wesl`: continuous ribbons follow the existing flow-accumulation drainage
  graph. Shared endpoint tangents and four Hermite subdivisions per edge smooth
  joins; source widths taper. Upstream-distance UVs animate subtle ripples downstream.
  Baked bank tint replaces the former individually stamped blue segment caps.
  Mouths, confluences, terrain incision and coarse drainage still need refinement.

The coastal lip is a narrow damp-sand line with faint, wide foam; the earlier wide
bright lip outlined every scallop of the coarse coastline. Open ground carries fine
grass tufts in the bake, and cultivated ribbons and field patches stay close to the
grass tone so they no longer read as yellow blotches.

Animation uses real time and remains cosmetic while the economy is paused. Ground
therefore targets 30 Hz while paused; paused World/unfocused idle use lower-frequency
updates. This is scheduling intent, not a measured minimum frame rate. Clouds are
presentation overlays and do not model weather or affect production.

## Settlements, roads and harbours

`towns.rs` and `ground.rs` share road plans between coarse and detailed settlements.
Road-facing houses vary in size; district/plot footprint checks constrain scenery
to its owner. Foundations and footprint checks keep houses on dry, reasonably
graded ground. Near districts instantiate bounded shared Kenney models; distant
ones use batched geometry. Street grids remain visibly schematic and LOD transitions
still need broader human review.

Town ground (`townground.rs`, 13 November 2026) is baked into the lit terrain
texture rather than drawn as separate meshes: asphalt streets with pavements in
sealed cores, earth streets in poorer outskirts and villages, packed earth or paving
between buildings, inset garden and courtyard plots, parks with paths and the
capital's paved plaza. Dead-end streets continue as dirt tracks that narrow and fade
over about two street blocks, stopping at water or a border. Each district's bent
grid is inverted per texel (`District::grid`), so the town ground matches the lots
exactly. The per-lot grey pads and floating street ribbons are gone; a small plinth
remains only under buildings on a slope. Detail depends on the streamed close tiles;
the region-wide fallback texture shows the same plan more softly.

One palette and scale: every Kenney building, vehicle and prop shares a matte
material grade (no metallic gloss, a faint warm tint) over its unchanged CC0
colormap. The former brown multiply on the older city-kit blocks and Kenney's
untextured "low-detail" white towers are no longer used in towns. Scatter trees are
roughly 1.2–1.6 times a two-storey house; parked cars are about a third of a house
front (scale 0.009); service buildings use the town-building scale. Park lots get
a few street trees and no loose fence pieces.

Each owner's largest existing settlement is its presentation capital, with a
paved plaza at its centre; midrise centres require population of at least 2,000.
Capital decorative counts are capped at 320. A nearby coast can receive a stone
quay, timber pier and shore building. These are decorative port cues, not paid
ports, shipping access or new capacity. The port compound's hand-placed pieces
(containers, cranes, ship) are still larger than the town scale.

Ground opens on the led nation's seat of government (else its largest town): the
starting selection is that province, and `ground::frame_town` centres the camera
on the province's main town at distance 2.4 once its board is ready (also on Home).
Province names, including "· Capital", sit just below their main town on screen.
Works, depots and ports seed from the main town's edge (`ground::works_centre`)
instead of the province's geometric anchor, so a first factory joins its town.

Inter-town road trees connect same-owner settlements only. Samples stop at sea or
foreign land; international travel is not represented by a cross-country road.
Timber bridges mark domestic road/river crossings. Drawn roads and bridges are
not authoritative freight links. Forest cover uses bounded clustered scenery and
batched distant cover, not simulated tree entities.

## Construction and UI

`construction.rs` and `construction_ui.rs` are compiled and scheduled. Freeform
facility confirmation calls the existing paid simulation validator. Point-by-point
road/rail/power drawings are saved route plans with no invented economic effect.
The checksum-bound spatial sidecar is presentation metadata. More interaction
coverage on slopes, shorelines and dense layouts is still needed.

`chrome.rs` supplies shared procedural grain and warm graphite/sun styling.
Narrow layouts hide unavailable top-bar placeholders and then the daily-net figure;
complete account data remains in management panels. Unimplemented research,
stability, military and company mechanics remain explicitly unavailable.

## Validation and limits

See [verification.md](archive/verification.md) for current checks and historical measurements.
Native captures demonstrate specific scenes only. They cannot prove smooth
animation, absence of all flicker, minimum FPS, energy efficiency, thermal stability
or long-session memory behaviour. Ground generation/uploads can hitch. Art is still
provisional; the close street grid, coast edging, drainage and terrain transitions
remain weaker than the Victoria 3 reference direction. No reference assets were copied.
