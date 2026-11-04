# World, LOD, camera and ground rendering

Current presentation architecture, 4 November 2026. These layers do not create
population, production, transport capacity, money or simulation entities.

## World map and LOD

The 1800 × 900 Natural Earth raster remains the global source image, on a flat
90 × 45 unit equirectangular map. `worldtiles.rs` bakes painted relief, canopy,
farmland, roads and town roofs on background workers. Three levels cover 15°,
7.5° and 3.75° per 480 × 480 texture, fading in with zoom. Each texture is shared
by three horizontal map copies. There are at most 12 in-flight bakes; ready-tile
budgets are 150, 100 and 80 per level, with stale tiles evicted over those budgets.
These are tile-count budgets, not a measured process-memory ceiling.

The East Africa window (36–41°E, 9–3°S) additionally has packaged elevation and
land-cover data. `region.rs` bakes a feathered 1280 × 1536 overlay from the same
base raster and uses its tint. Other regions' apparent fine detail is procedural
over coarse elevation and imagery. More texels do not provide higher-resolution
geographical evidence. During streaming, unfinished coverage can still expose
differences between the base image and painted tiles.

Political mode blends country colour over terrain. Terrain and Satellite retain
their respective presentations; Trade uses flat country fills. Borders overlay
the physical map. Coast rims use a continuous vertex-alpha fade, rather than three
stacked bands. Outline widths track the displayed camera distance in four buckets
per doubling (about ±9% screen-width variation), replacing the large 3/12-unit
jumps. The border/selection cache includes this bucket so easing and zoom changes
actually rebuild the appropriate geometry. Decorative dashed lanes and gold coastal markers are derived
from trade partners; they do not simulate ports or navigable shipping paths.
Clipping dashes over land is not ocean-pathfinding.

## Camera and labels

The scene camera excludes only the permanent 176 px rail and 56 px top bar. A
separate full-window UI camera draws panels. Panels, peek and back navigation do
not reframe the scene. Earth is rendered in three shared copies; camera targets,
picks and labels wrap horizontally without copying economic entities. North/south
movement is bounded to the cropped playable band, 84°N to 58°S. Maximum distance
is the smaller of full-world width divided by aspect and playable-band height.

Plain two-finger scroll pans; pinch and Cmd/Ctrl+scroll zoom about the cursor.
Click-and-drag also pans; a short click selects. Panel scrolling is separate.
Physical trackpad feel remains a human hardware check.

Country names use embedded OFL Cinzel and shape-fitted curves, with a straight
fallback at small apparent sizes. Places and panel headings use Playfair Display;
data uses Work Sans. Country-name paths can still cross water and other labels.

Regional banners show each country's most populous simulation settlement, with
its name and country's flag. The diamond identifies that settlement, not a capital
or an unlock. Population ties choose the smallest settlement ID. Banners refresh
when world data changes, including checkpoint loads and ownership changes. The
layout uses measured text bounds, stable country priority, the nearest world copy,
and full-rectangle exclusion against panels, the summary and viewport edges. Hidden
banners remain measurable. They disappear in Ground and at distant world zoom.

## Ground

The player's country and a margin of neighbours form a continuous terrain surface.
Province and country boundaries are overlays; cliffs occur at actual coastline.
`surface.rs` produces relief, biome colour, hillshade, forest canopy, farmland and
drainage. Elevation outside the detailed window includes procedural variation.
The sea uses depth bands and a coastal rim. A translucent cloud sheet drifts over
the ground; the world map has no equivalent cloud/lighting treatment yet.

`towns.rs` draws street plans, connecting roads and procedural timber bridges.
Town centres are nudged onto dry banks for presentation, without moving simulation
settlements. Embedded CC0 Kenney houses, shops and industry supply bounded scenery.
Vegetation keeps clear of settlements and roads and streams in chunks with distance
LOD. Model appearances and visual roads are not freight infrastructure.

Freeform construction is compiled and scheduled in `construction.rs` and
`construction_ui.rs`; the old uncompiled-draft handoff is historical. Facility
confirmation uses the existing paid command validator. Saved point-by-point route
plans are labelled as plans and do not add capacity. Spatial layouts remain a
checksum-bound presentation sidecar, distinct from economic authority. Building
on the newer relief and roads still needs a complete interaction acceptance pass.

## Native panel presentation

`chrome.rs` generates one shared 512 × 512 RGBA grain image (1 MiB before GPU
overheads), with theme-aware tints. It supplies warm graphite paper and an oxblood
title strip under the existing gold keyline/corners, plus per-workspace emblems.
Decorative image nodes stretch explicitly and do not intercept picking. There is
no downloaded panel art, runtime network access or simulation dependency.

Narrow windows hide the unavailable research/stability top-bar placeholders first,
then the daily-net figure; the full account data remains in Country and Economy.
The redundant header build shortcut hides in narrow docks, where the workspace and
rail build controls remain available. The rail restores its normal spacing when
the window grows again. Economy metrics expand vertically when labels wrap.

## Measurement limits

Earlier `--measure` runs recorded frame times under different machine loads and
older rendering revisions. They do not establish performance of this revision.
Ground generation and initial tile uploads can hitch. Native still captures and
the command smoke workflow validate bounded scenarios, not minimum FPS, display
latency, sustained memory, battery use, thermals or long sessions. See
[verification.md](verification.md) for the checks actually performed.

## Unified settlement and input pass

Map and interface fonts use Work Sans. Vertical wheel/two-finger scrolling and
pinch both zoom; left dragging pans. Zoom interpolation preserves the cursor's
world position at each step. Measured overlay rectangles block map gestures and
workspace scrolling is limited to the workspace under the cursor.

Settlement scenery follows a connected road grid with road-facing plots, smaller
houses, parks and population/development-dependent centres. Ground zoom reaches
0.45 units. At most six nearby districts instantiate detailed models; other
districts use batched coarse geometry. Decorative density is bounded at 256 lots
per settlement and does not represent one rendered house per household.

`--peak-test --save-dir /tmp/statecraft-peak` starts an isolated planning fixture:
one million residents per settlement, maximum installed industry, and explicit
initial funds/stocks. It is a pressure test, not a calibrated mature economy.
Normal campaign checkpoints are not migrated. The fixture uses ordinary simulation
rules after initialization; ledger and checkpoint continuation tests cover it.

World terrain bakes filter road/settlement features once per tile. Two background
bakes and one completed texture upload per frame bound contention. This is a work
budget, not an FPS guarantee; the reported 45 FPS during zoom remains a performance
issue until a comparable native measurement confirms improvement.

Interactive coastline/selection mesh rebuilds run as one background task, retaining
previous geometry until completion. Ownership or scene changes cancel stale work.
Still captures build synchronously. This prevents topology construction from
blocking each zoom threshold, with briefly lagging outline widths as the tradeoff.

Country lettering uses a fixed 24 px glyph atlas and scales UI quads during zoom,
rather than reshaping at every fractional size. Straight/curved label selection
uses separate enter/exit thresholds, and every glyph in a word uses the same
wrapped map copy. Hidden glyphs retain their layout. The rendered-frame counter
registers in plugin finalization, after Bevy installs its root render schedule.

Close ground uses muted soil/undergrowth rather than painted oversized tree crowns.
Selected ground outlines scale down with zoom. World outlines omit internal province
edges; selecting a country highlights the boundary of its province union. The lead
command displays a blocking loading panel and waits for two rendered frames before
switching nation; terrain regeneration remains synchronous after this feedback.

The far-zoom label follow-up removes the separate curved-letter renderer entirely.
Country names and flags stay in one UI root at fixed font sizes throughout zoom;
only their map anchor moves. This supersedes the earlier curved glyph/hysteresis
implementation and removes the system that independently toggled names and flags.
