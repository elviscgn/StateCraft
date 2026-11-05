> Historical East African scenery milestone. Its five authored strategic silhouettes
> are distinct from today's simulation-derived Ground capitals and settlement LOD.
> Old capture failures and proposed next steps below describe that checkpoint.
> See [world-rendering.md](world-rendering.md), [verification.md](verification.md)
> and [the current handoff](../NEXT_AGENT_HANDOFF.md) for current behaviour.

# East African settlement scenery foundation

The Earth strategic renderer now adds five static, original procedural settlement
silhouettes: Zanzibar/Malindi, Mkoani, Tanga, Bagamoyo and Dar es Salaam.
`settlements.rs` is a presentation adapter only. There are no new simulation
settlements, populations, industries, inventories, construction commands, transport
links, capacities, ships or income. Existing saves and rules are unchanged.

## Placement and scale

Anchors are manually rounded geographic approximations (longitude, latitude):
Zanzibar (39.19, -6.16), Mkoani (39.65, -5.46), Tanga (39.10, -5.07),
Bagamoyo (38.91, -6.44), Dar es Salaam (39.29, -6.82). Names describe geographic
places within the fictional political world; they do not imply real sovereignty.
Port identities were checked against the Zanzibar Ports Corporation
[Malindi page](https://www.zpc.go.tz/malindi_port) and Tanzania Ports Authority
[overview](https://ports.go.tz/index.php/en/about-us/overviews) and
[Tanga page](https://www.ports.go.tz/index.php/en/ports/tanga-ports).
These establish port context, not surveyed block or berth coordinates.

Town footprints have approximate radii of 4, 1.8, 3.6, 2.2 and 6.2 km respectively;
these are authored visual hierarchy, not measured urban extents or population.
Individual blocks and roof heights are exaggerated for strategic readability.
The same geographic conversion, relief sampler and coastal ownership mask as the
existing map place and clip building centres. The mask is about 870 m per cell;
block corners may overhang the shore and coarse terrain may intersect roofs.

Each schematic harbour searches within about 6.7 km of its anchor for the nearest
mask water/land pair, with stable radial sampling, and draws a short quay and
warehouse. This is explicitly a provisional shore approximation, not the real
harbour layout, bathymetry, safe anchorage or validated construction site.
Mkoani placement is particularly limited by Pemba's narrow coastal mask.

## Visibility and cost

Five static meshes share one unlit material. Each contains at most 121 candidate
blocks (most excluded by the circular footprint, street gaps and coastal mask),
two cuboids per retained block, 13 quay pieces and one warehouse. No per-building
entities, textures, shadows, animations or runtime network access are added.
Ordinary frustum culling applies. Geometry is built with the Earth scene and
hidden above camera distance 2.5 and in the separate local stage. Labels appear
below distance 1.6, project from geographic anchors and avoid the upper/left
inspector region. Thresholds are discrete; labels have no full collision solver.
No GPU, thermal, energy or long-session performance claim follows from this bound.

Picking still uses the existing terrain ray and coastal mask; these scenery
meshes have no separate selection path. Paid actions and local scene entry retain
the selected province. Footprints deliberately do not grow with economic output.

## Verification and next step

Formatting, locked workspace tests, warnings-denied Clippy and debug arm64 macOS
bundling passed. The baseline native map was inspected before editing. The new
native build launched with Apple M1 / Metal and prepared the Earth map without a
reported startup panic. Post-edit Computer Use access repeatedly failed with
`cgWindowNotFound`, including a separate QA bundle and a reset connection. Native
capture and smoke workflows were attempted, but require a focused visible window;
no completed new capture or smoke success was available at this point. Therefore
post-edit visual quality and multi-zoom island/mainland click coverage remain
unverified, not passed. Existing automated coastal edge/pick agreement tests pass.

The next milestone should first complete that native visual/interaction review,
then replace nearest-mask quays with individually authored shoreline-aligned port
footprints and refine town silhouettes/label overlap at close zoom. Validate real
site identities and coastal placement before introducing a paid port construction
model or a physical freight graph. That gameplay is outside this visual milestone.
