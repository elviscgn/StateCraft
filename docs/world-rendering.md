# World, LOD, camera and ground rendering

Presentation only: nothing here changes `statecraft_sim` state. Where a number is
a measurement it is a short scripted run on one machine, not a sustained claim.

## World map and LOD
* **Base map**: the 1800×900 Natural Earth raster on a 24×12 grid of flat tiles,
  equirectangular, 90×45 map units (4° per unit). It is the only global layer.
* **Regional detail (36–41°E, 9–3°S)**: no meshes any more. `region::bake` builds one
  1280×1536 RGBA texture (256 samples/degree, full mip chain, about 177 ms at start)
  from the *same base raster*, modulated by Copernicus relief shading and ESA land
  cover, with alpha feathered to zero over 0.9° at its border. It is drawn with the
  base map's tint, so there is no rectangle and no tone step, and its opacity eases in
  between camera distance 30 and 9. Province fills stay visible over it.
* **Why the old patch showed**: regional meshes used absolute vertex colours with
  no tint while the base was darkened by a texture tint, province fills were hidden
  inside the window, and detail geometry popped in by distance.
* **Limit**: outside the window the world is the 5 px/degree basemap. No higher
  resolution offline source is packaged; zooming into other regions stays soft.

## Camera
* Wrap: the world is drawn three times (west, centre, east) as a presentation repeat
  sharing mesh handles. The camera target wraps into [-45, 45); picks and labels
  use the nearest copy. Simulation ids appear once.
* Fit: maximum zoom-out is `max(90 / aspect, 45)`, i.e. the full world width in the
  usable canvas. North-south is clamped so the view never leaves the poles.
* Input: two-finger scroll pans (content follows fingers), pinch zooms
  (`gestures` feature), Cmd/Ctrl+scroll and a line-unit mouse wheel zoom. Zoom is
  cursor-anchored and eased. Panels keep independent scrolling because input over
  the panel area is not map input.
* **Unverified**: trackpad scroll sign and pinch scale are derived from AppKit
  conventions and unit-tested only through the anchor maths. They have not been
  driven by a real trackpad in this work.

## Province graph
`statecraft_sim::province_adjacency` derives land adjacency from fixed-point
geometry (shared outlines of at least three 0.04° cells, wrapping the antimeridian).
It is symmetric, deterministic and ownership independent. Sea links are not in it.
Tests: Congo's provinces form one component and border foreign provinces; Zanzibar
has no land neighbours. It is not yet consumed by any movement rule (none exist).

## Ground
* One continuous surface: the region is the player's country plus a 35 % margin of
  neighbouring provinces. Cliffs and the coast lip exist only on edges with open
  water; provincial and national borders are thin overlays at one height.
* Colour: per-vertex biome from land cover (regional window) or a continuous
  latitude/elevation model elsewhere, with hillshade from real elevation.
* Vegetation: deterministic, clustered by noise, species by biome, stored as data
  and streamed per 2.5-unit chunk with three distance LODs. This replaced about
  211k always-live mesh entities with about 16k.
* Settlements: street-aligned clusters with mixed house types, scale and facing.
* **Not done**: ground is still a flat plane (relief is shading only), so there is
  no slope or true water surface, and no ports, piers or bridge geometry.
  Settlement *locations* come from the existing simulation.

## Measurements (`statecraft --measure`, uncapped, this machine, quiet vs loaded)
Mean frame time 5.1–5.8 ms (p95 6.5–8.4 ms) when quiet; 15–20 ms (p95 22–33 ms)
when another process was using the CPU. Hitches up to 30–200 ms occur at scene
rebuilds and first ground entry. Entities: 16,202 meshes, 13,337 visible in ground.
