# Earth and the East African slice

StateCraft's current world has 34 fictional starting countries, 11 in Africa,
and 1,418 provinces. There is no 34-country engine limit. The supplied
GeoJSON is retained unchanged; the importer renames Capeland to Azania, preserving
South Africa, Lesotho and Eswatini within its shape. Madagascar and Zanzibar are
independent. Zanzibar's two source island polygons form one selectable province.

Province IDs and fixed-point polygon rings are geographical identity. `owner` is
mutable simulation data. Country selection/leadership changes neither money nor
natural endowments.

Provinces are Natural Earth 1:10m admin-1 states/provinces (v5.1.2, public
domain) clipped to the fictional national outlines, which stay exactly as supplied.
Units under 15,000 km² and border slivers merge into the neighbour sharing the
longest border (the larger unit keeps its name), so dense regions such as Britain
or capital districts are coarser than reality and huge units such as Western
Australia or Nunavut remain single provinces. Gaps where the coarse national
outline extends past admin-1 coverage are absorbed by the nearest province.
Interior borders are coverage-simplified at 0.04°; neighbouring provinces share
identical integer segments, so coasts and land borders still classify correctly.
A real unit cut by a fictional border is named by direction (`Alberta (north)`);
distinct units sharing a name gain their real country (`Eastern, Kenya`). The first province
of each nation is its freight hub: the most central province by total centre distance.
These are real administrative borders, not claims about modern sovereignty.
Starting population and legacy industry are still one 500-person settlement and
placeholder recipes per province, so national size now follows admin-1 counts;
that is a provisional economic baseline, not calibrated demography.
Regenerating/reordering the catalog is a content migration; don't silently reuse
old campaign IDs after such changes. Source coastlines remain coarse at local zoom.

## Offline preparation

The existing Earth importer now has a regional extension, rather than a runtime
GIS stack. Preparation requires Python and the pinned build tools; playing requires
neither Python nor a network connection.

```sh
python3 -m venv .venv-geography
.venv-geography/bin/pip install -r scripts/geography-requirements.txt
.venv-geography/bin/python scripts/import-earth.py --regional --fetch
# Rebuild entirely from the populated cache:
.venv-geography/bin/python scripts/import-earth.py --regional --offline
```

After changing only province geography, the national catalogue and the East African
province lookup can be rebuilt without the large raster cache (numpy and shapely only):

```sh
.venv-geography/bin/python scripts/import-earth.py --fetch   # admin-1 source, checked by SHA-256
.venv-geography/bin/python scripts/rasterize-provinces.py
```

Regenerating provinces is a content migration. Earth checkpoints whose province
geometry differs from the bundled catalogue are rejected on load. Province geometry
is stored in checkpoints; a fresh Earth save is about 5.2 MB of the 8 MiB limit.

The default cache is `.cache/geography` (ignored). `--cache DIRECTORY` overrides it.
Only the preparer downloads data, explicitly with `--fetch`. GDAL reads/resamples
bounded source tiles with a 32 MiB cache and two workers. This bounds each raster
read; it is not a claim that the whole Python process uses 32 MiB. The pipeline
holds the regional arrays and province rasterization grids, never a high-resolution
global elevation/cover array. Cached source windows, source URLs and output hashes
are recorded. Rebuilding the current cached inputs twice produced an identical
manifest. Source cache files aren't runtime assets.

| Input | Packaged representation | Purpose |
| --- | --- | --- |
| Natural Earth I 1:50m v3.2.0 | 1800×900 JPEG | Global land/ocean colour and shaded relief |
| NOAA ETOPO1 | 721×361 signed 16-bit metres, half-degree spacing | Lightweight global height sampling |
| Copernicus DEM GLO-90 | East Africa signed 16-bit height grid | Regional surface relief |
| ESA WorldCover 2021 v200 | Categorical 8-bit grid, mode resampling | Regional cover, forest/cropland/coast inputs |
| USGS MRDS | Global occurrence CSV (2022); East Africa subset | Mineral site locations |
| USGS MCS 2025 | World reserves and production by country (CC0) | Country endowment sizing resource sites |

The regional window is 36–41°E, 9–3°S, covering Zanzibar and surrounding mainland,
including Kilimanjaro. At 256 samples/degree (~430 m), its 1280×1536 height,
land-cover and province-ID grids total 9,830,400 bytes before metadata. Height is
north-to-south row-major, little-endian i16 metres; province lookup is u16 with
65535 for unassigned. Copernicus is a **surface** model, including vegetation and
buildings, not bare-earth surveying. WorldCover open-ocean nodata is normalized to
water only after checking that all such cells have zero DEM elevation in this
window. Other missing tile/network failures abort preparation; only confirmed
absent ocean DEM tiles become zero-height windows.

[Attribution and licence terms](../assets/world/ATTRIBUTION.md), including the
Copernicus licence PDF, ship with the assets. The game's credits show required
notices. The original HTML raster has been replaced by the directly sourced,
public-domain Natural Earth raster. GEBCO was evaluated but isn't packaged; the
existing ETOPO1 foundation is retained. Surveyed harbour bathymetry remains future
work. Dataset resolution and source polygons do not establish local survey accuracy.

## Resources and economic connection

`statecraft_sim::natural` defines deposits independently of Bevy and political
ownership: stable source ID, microdegree position, commodity, remaining integer
tonnes, quality, extraction difficulty, discovery state and geographical province.
The Earth map loads the global catalogue described in
[resource-atlas.md](resource-atlas.md): MRDS and hand-checked African locations, sized
by country reserves (geological endowment) rather than output. The East Africa `deposits.json` (38 records) remains regional source data and
is no longer loaded into the Earth world.

**Quantities, quality and difficulty are gameplay estimates**, not USGS
reserves or assay values. All records currently start Reported; survey gameplay
isn't implemented. Zanzibar receives no invented mineral bonus. The existing iron
recipe drains matching geographic iron deposits in stable order and keeps province
reserve totals synchronized. Other commodities are data foundations, not new
production chains. Ownership transfers never relocate, refill or regenerate deposits.
Validation and save continuation cover the new state. Existing saves without a
deposit field load unchanged; start an isolated fresh campaign to review the new
endowments rather than silently adding reserves to a running economy.

`statecraft_sim::terrain::inputs` exposes height, slope, tree/cropland/water cover
and bounded suitability indices for agriculture, forestry, solar, wind exposure,
hydro relief and coastal port sites. These are **terrain/cover proxies**: there is
no measured rainfall, irradiance, wind speed, river flow or harbour depth model.
They do not yet replace provisional farms, power capacity, populations or generic
economic endowments in the existing global campaign. A future site validator can
consume these inputs without coupling economic rules to render meshes.

## Rendering and limits

The following regional-data/rendering notes include historical milestones. The
current Ground renderer has its own national terrain frame, custom ocean shader,
continuous animated river ribbons, settlement LOD, domestic roads and decorative
capital harbours. See [world-rendering.md](world-rendering.md) for the consolidated
current description. Those presentation changes do not improve source survey
resolution or create authoritative hydrology/port access.


The global map uses 288 culled terrain chunks, indexed province overlays, cached
country materials and country-level labels. The East African window has 30 coarse
one-degree tiles. Coarse tile colour follows the global raster, avoiding a dark
rectangular inset at global zoom. Near the camera, only relevant tiles receive
65×65 or 129×129 meshes with land-cover colour and baked relief shading. The
perimeter feathers into global geography. At the closest level, forest crowns
are batched into at most one additional mesh per tile, capped at 300 clumps; there
are no per-tree simulation entities. High-resolution runtime source grids remain
bounded to this window, not the planet.

Regional mesh groups store province identity and bind current-owner materials.
Border meshes rebuild on ownership/selection/zoom-category changes. The simulation
continues using its own province vectors, accounts and deterministic daily steps.
Existing international corridors are still finite paid economic abstractions;
they are not physical port-to-port routes or depth-aware shipping lanes. Local
construction opens the existing separate stage keyed to the selected province.
Its generic procedural buildings don't represent surveyed cities or a complete
construction environment.

Current LOD changes are discrete, with a geographic perimeter blend. Coastline and
political-source resolution differ from WorldCover's coastline, and province borders
remain visibly provisional. Label anchors need more work after large territorial
changes. The next milestone should reconcile detailed coastal territory masks,
author real provincial divisions and settlement anchors, then connect validated
port/resource sites to paid construction and a physical transport graph.

### Coastal presentation revision (3 November 2026)

The native renderer now uses a cached 640×768 presentation mask (1/128 degree)
for regional picking, ownership tint and outline edges. Water cells are excluded;
land cells without a source province search a stable square neighbourhood up to
12 cells (~0.094 degree) for a source identity. This is a bounded reconciliation
of mismatched coast datasets, not new authoritative geography. Saved polygons,
province IDs, simulation terrain inputs and offline preparation outputs are unchanged.
Outlines are raster cell edges, so close views still show steps; small islands and
inlets below this sampling resolution may disappear. Far global raster imagery
remains too coarse to resolve these coastlines accurately.

Regional water now uses the same sampled Natural Earth palette as the global map,
without land relief darkening. The land perimeter blends over one degree. All 30
regional tiles use the same distance category, avoiding rectangular transitions
between nearby detailed and coarse tiles. This increases close-view mesh work;
no long-session performance or memory-budget claim has been established.

Validation: formatting, locked workspace tests (including edge/pick agreement on
every regional mask edge), warnings-denied Clippy and debug macOS bundling passed.
Native before/after screenshots were inspected against both supplied references;
the close Zanzibar view showed detailed outlines on both islands and continuous
water colour, and a mainland click selected Swahilia. Further interactive selection
checks encountered Computer Use `noWindowsAvailable` errors after app restarts;
full multi-zoom click coverage remains incomplete.
The isolated native `--smoke --save-dir /tmp/statecraft-coast-smoke` check also
completed: `STATECRAFT_SMOKE_OK day=5 checksum=9fd2ff19406c35b4`. This checks
native command/save behaviour, not the missing multi-zoom coastal click coverage.
