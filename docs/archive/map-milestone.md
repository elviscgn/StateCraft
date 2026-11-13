> Historical island rendering record. The current Earth campaign and regional
> data foundation are described in [geographical-data.md](../geographical-data.md).

# Visual world foundation

The existing deterministic economy, countries, provinces, commands and checkpoints
remain authoritative. This milestone replaces the initial flat territory board with
a terrain presentation adapter in `crates/statecraft/src/landscape.rs`.

The representative Meridian region retains three nations and six selectable
provinces. The terrain refinement replaces repeating trigonometric waves with
fixed lattice noise, domain warping, several relief scales, a mountain spine,
western foothills and an incised river valley. Coast erosion uses broad bays and
smaller shore variation. Elevation/normal samples are cached on a grid before
assembling province meshes, keeping shared boundaries aligned.

The palette separates wetter green lowlands, drier eastern/southern grassland,
rock, summit snow and sand. Authored sRGB colours are explicitly converted to
linear vertex colours; this corrects the earlier washed-out terrain. Baked slope
lighting keeps relief readable without shadow maps. Tone mapping is disabled for
predictable palette values; 4x MSAA improves narrow border and coastline edges.
Natural geography dominates the closer default framing. Country tint strengthens
at distant zoom while retaining relief; P cycles automatic, political and geography
presentation. Larger country labels replace province names at far zoom. Dark border
understrokes support finer warm national lines; province boundaries are lighter in
weight. The unchanged province geometry still determines their paths.

Coastal water grades from shallows to deep blue, with static colour variation.
Offshore islands and a distant mainland shore provide geographical context. These
peripheral silhouettes are presentation scenery outside the six selectable
territories, **not populated countries or territories in the economic model**.
They must become authored domain geography before gameplay expands into them.
The ocean is static: there is no continuous wave animation or reflection pass.

Forests use clustered, varied crowns in one triangle mesh rather than tree entities.
Strategic settlements have irregular footprints, pitched roofs, muted wall colours,
industrial outskirts and surrounding agricultural plots. Baseline house count uses
settlement population; industry silhouettes use installed province capacity at map
creation. Fields are subdivided and draped over the relief. Vegetation stays clear
of town/farm districts. Regional roads are terrain ribbons, and schematic trade arcs
are thinner and muted to avoid competing with political boundaries. Forest/road/field
geometry is hidden at distant zoom. Static terrain colour buffers change only for
map style, zoom bucket, selection, ownership or checkpoint changes, rather than every
economic day. The renderer logs terrain/vegetation vertex counts and CPU preparation
time, separate from economic tick timing and GPU work.

The closer default camera framing and surrounding coast put the playable landmass
in a wider region. Navigation interpolates position/orientation; large transitions
between the map and the separate local stage snap between origins rather than
flying through empty space. Existing camera culling and paused/unfocused pacing remain.

Enter opens the selected province's separate local construction stage. Its buildings
are generated from that province's actual installed industries and construction
state; build buttons use the original paid command validator. Detailed visual
entities exist only for the selected local scene. Returning to the world restores
the strategic camera. This is an explicit scene boundary, not planet-to-street
streaming. A later transition can add a fade or loading presentation without
changing economic identity or commands.

The strategic interface now leaves most of the viewport available to the map.
The selected province uses a compact panel; detailed production, market and build
controls appear in local mode. The embedded, licensed font and navy/gold interface
remain original StateCraft presentation. No Victoria 3 assets or interface were
copied.

## Run and controls

```
cargo run --locked
```

Or build `./scripts/bundle-macos.sh --debug` and open `dist/StateCraft.app`.
WASD/arrows or right drag pan, Q/E or middle drag orbit, wheel zoom, Home resets,
left click selects, Tab cycles provinces, Enter opens/returns from construction,
and P cycles map presentation. Space controls economic pause; simulation and
rendering remain separate. Click the map to restore global keyboard focus.

## Provisional boundaries

This is one authored region, not a planet generator. Elevation and shore detail are
procedural presentation fields over the existing geographic polygons. Province IDs,
ownership, resources and economies remain in the simulation; terrain is not yet a
travel-cost or combat system. Resource deposits retain their existing economic
meaning, but there is no resource-overlay UI yet. The river and regional roads are
illustrative geography/infrastructure, not hydrology or a replacement for the
future province freight graph. Railway routing, bridges and navigation through
terrain are deferred.

Batched strategic city silhouettes represent baseline settlement scale and installed
industry when the map is created; continuous strategic footprint updates are still
provisional. Local industry expansion follows actual economic state. Fields, trees,
roofs, peripheral shores and river/road paths remain procedural stand-ins for an
authored art direction. Hydrologically connected rivers/estuaries, terrain-aware
roads, harbours, resource-specific scenery, adaptive terrain chunk LOD and more
distinct regional architecture are the next visual improvements.
Ownership changes rebuild the small geographic presentation so borders and tint
stay consistent; a larger world should dirty only affected chunks. The height grid
is fixed resolution for this bounded region, not a scalable full-world mesh.

Six geography/rendering tests check repeatability, finite varied elevation, water
outside land, province identity, upward-facing ribbons, noise-cell continuity and
correct colour-space conversion and indexed colour seams. All 19 economy tests are retained. Native verification
uses `--smoke --capture /absolute/path.png --save-dir /tmp/statecraft-map-check`;
bring its window forward. It checks focused-key activation, local/world transitions,
construction, saves, map-mode keyboard input, far-zoom framing and three nonblank
asynchronous GPU captures (regional, political and local). First-use shader work
and background-window occlusion must not be mistaken for a finished frame.

Short native checks do not establish long-session thermal or power behaviour.
Profile a developed region with Instruments before expanding the geographic scope.

For a fixed geographical review image without economic smoke actions, use
`cargo run --locked -- --save-dir /tmp/statecraft-still --capture /tmp/statecraft-geography.png`.
This finite capture workflow owns the camera framing, waits for a foreground frame,
saves the native pixels and exits. Normal play retains its interactive camera.
Initial shader preparation receives temporary redraws even while paused; the
normal idle pacing resumes after warmup.

FPS and throughput: the bottom-right counter samples render-schedule frames over
wall time, independently of economic ticks and event-driven main-loop updates.
Its milliseconds value is the mean render-frame interval, not a GPU execution timer.
Active navigation uses continuous updates with display VSync; stationary play keeps
adaptive redraw pacing. F10 toggles an uncapped, continuously rendering benchmark
mode (AutoNoVsync); press it again to restore adaptive/VSync operation. The FPS
number intentionally drops when the default paused map sleeps.

Static map meshes now share identical vertices using indexed geometry, preserving
colour seams and keeping political colour buffers aligned with unique vertices.
This reduces upload size and repeated vertex processing without simplifying relief.
Baked unlit lighting also avoids CPU flat-normal generation. UI panel layout and
map label projection are no longer dirtied repeatedly while their state is unchanged.
These changes reduce identifiable work; they do not establish a maximum FPS or
long-session power budget.
