# Foundation architecture

The current native campaign is Earth with fictional nations. The three-country
fixture remains available to headless tests and `--smoke`. The original economic
rules below still apply; [geographical data](geographical-data.md) describes the
current terrain, deposits, ownership and rendering additions. Work Sans and the
selected StateCraft logos supersede the original font-only presentation.

## Boundaries

The Cargo workspace contains two crates. `statecraft_sim` is a normal Rust library
with serde/serde_json; it has no Bevy, GPU, filesystem dependency in the update
rules, external service, wall-clock-driven rule or renderer type. Its headless
binary runs without a display. `statecraft` is the Bevy application: native window,
input, camera, procedural geometry, UI, scheduling and checkpoint commands.

`model.rs` defines domain state, IDs, recipes and command types. `scenario.rs`
authors the small world and generates the larger measurement fixture. `economy.rs`
owns phase execution and reusable scratch buffers. `persistence.rs` is an I/O
adapter around a versioned, validated world. In the game, `runtime.rs` translates
intent into commands, `camera.rs` handles presentation coordinates, `scene.rs`
maintains visual entities and `ui.rs` publishes inspectors and controls.

**Authoritative simulation data is not a Bevy entity graph.** Countries, provinces,
settlements, inventories and shipments live in contiguous vectors and small arrays.
An ECS entity represents a visual town, terrain piece or bounded cargo marker, not
every worker, batch or tonne. Inspection reads the same world that headless tests
execute. Presentation cannot set production efficiency, grant an AI resource, or
advance the calendar by changing an animation.

## Determinism and units

One step is one economic day. Frame time only schedules whole steps. Goods quantities are integer model units: one unit is one kilotonne (1,000 tonnes).
Presentation uses `statecraft_sim::calibration::tonnes()`; prices and balances are
indivisible credits, energy
is MW of capacity (each running batch draws its recipe's MW), and employment is workers used in daily batches. Province map coordinates
are fixed-point hundredths; only rendering converts them to floats. This deliberately
sacrifices fractional recipe precision for a small, inspectable initial model. A
future finer quantity unit can retain integer accounting; increasing tick frequency
is not the same as increasing economic fidelity.

IDs are typed, stable vector indices. IDs equal their slot, are never compacted or
reused, and are validated on load. This milestone has no destruction of countries
or provinces. Before entity deletion is introduced, add tombstones or generation
checks rather than allowing stale save/command references to name another object.
Ownership is a province field, separate from spatial identity; border changes can
later update ownership without replacing the geographic object.

The world uses ordered vectors, explicit iteration and rotating priorities, with
no hash-map iteration, floating-point economic reductions or shared mutable RNG.
The scenario is authored; no stochastic generator or fake weather is needed yet.
The saved `World` derives equality, and its canonical JSON has a stable diagnostic
FNV checksum. Timings and scratch buffers live outside it. Exact continuation is
tested after serialization and after repeating a command sequence. This is a
foundation for replay, not a shipped replay file format or a cryptographic checksum.

## Daily phases

1. Advance the integer day; reset daily reports, route usage and reusable buffers.
2. Deliver due cargo and count all remaining destination reservations.
3. Finish funded construction jobs when their five-day timer expires.
4. Plan national working buffers from installed recipes and actual population;
   owners can fund limited enterprise working capital from household savings.
5. Produce: allocate proportional local workforce and energy shares, limit batches
   by available inputs, ore, storage and wage cash; consume inputs/pay wages now,
   then publish every producer's outputs together.
6. Households buy food and tools from existing stocks, bounded by their money.
7. Form national offers and bids, match paid trades on available routes, reserve
   cargo/storage, then move quotes gradually in response to order imbalance.
8. Distribute realised enterprise profits, disburse the government's household
   transfer budget, and run weekly AI investment through the command validator.

All new output is staged, preventing a downstream industry from consuming the
same day's upstream output because of its position in an iteration. Countries
share no inventory, labour or electricity. Scarce resources/cash are visited in
rotating province order. Within a province, proportional labour/energy allocations
consider viable, input-backed work, not vacancies in idle/fully stocked industries.
They use integer batches, so some indivisible remainder can idle. Full market matching
rotates good/country order and never guarantees perfect pro-rata welfare.

## Physical and financial conservation

Each recipe has one output and an explicit input array. Mining removes finite ore
reserves. Agriculture consumes permitted farmland capacity rather than an ore-like
deposit. A national or provincial warehouse has a 2,000-unit storage limit per good
(2,000,000 tonnes at the current calibration). Working buffers also
limit unsold production, avoiding endlessly paying miners to fill a warehouse with
goods nobody orders. These buffers include observed export demand; shortages and
excess stocks remain possible. Bottleneck enums expose the limiting cause.

For each good, tests reconcile initial stock plus cumulative production against
current stock **including transit**, recipe inputs, household consumption and
construction material consumption. Recipes transform goods; a single total mass
number across differently defined goods is not an appropriate invariant.

The model has three aggregate accounts per country: treasury, enterprises, and
households/owners. Wages transfer enterprise cash to households. Household purchases
transfer cash back, with a 20% sales tax paid from the receipts. Foreign buyers pay
foreign sellers at departure, with the seller's tax going to its own treasury.
Construction transfers treasury funds to domestic contractors (aggregated into the
enterprise account) and consumes tools/steel. Capital payments are not operating
profit. Realised operating profits go to owners as dividends. Owners can invest
up to a quarter of savings per day when enterprise cash falls below a buffer based
on five days of installed wages and two days of food imports. Government transfers
disburse 1/60 of held treasury cash per day to households, rather than minting income
or letting every tax receipt disappear into an indefinitely growing idle balance.
Policy shares of that disbursement pay for education, healthcare and governance
(still household income), building skills, health and institutions that set workers
per batch and batches per level (`society.rs`, see `world-development.md`).

These are explicit initial budget rules, not a model of wages, banks, social
services or private company balance sheets. **Total world money is conserved**
through all operations, including AI investment. No external buyer, automatic
deficit loan, free imported input or synthetic GDP is present. Insolvent actors
cannot purchase cargo or pay workers. GDP is deliberately omitted until a
consistent national-accounts definition is implemented.

## Market and logistics abstractions

Domestic goods currently pool instantly within each country. There are no local
roads, warehouses, individual vehicles or transport prices yet. This is the largest
intentional simplification. International routes share a daily tonne capacity
across all goods and both directions, with two/three-day transit times. A paid
shipment removes seller stock immediately, reserves buyer storage, and arrives
only on its scheduled day. Closing trade prevents new orders; it does not erase
contracts or duplicate cargo. A route lookup table is built into reusable scratch
storage, avoiding a full route scan for every buyer/seller/good pair.

The price board is one global spot quote per good. Submitted orders are individually
bounded by available cash; actual matching rechecks the shared account and capacity,
so multiple goods cannot overdraw it. Quotes respond by at most roughly 5% per day
(minimum one indivisible credit), with explicit one-quarter/four-times base bounds.
Orders target working buffers, not supply/demand curves or negotiated limit orders.
There are no freight fees, local prices, arbitrage, currency conversions, tariffs
or borrowing. The larger fixture contains connected three-country regions sharing
this quote board, not a claim to reproduce all complexities of a 96-country world.

Specialisation starts from resource endowments and installed capital: Aster has
manufacturing, Marov ore/steel, Veyra agriculture/food. They use exactly the same
production, consumption, account and market rules. AI plans weekly from observable
shortages and input/power access, and calls the same paid, timed build command as
the player. It has no resource grants, future knowledge or reserved trade share.
It is a modest investor, not strategic diplomacy or a complete economic optimizer.

## Scheduling, rendering and measurement

The game schedules at most eight daily steps per update with a three-millisecond
work budget. Backlog is bounded, focus loss clears it, and pause/sleep do not force
later catch-up. Speed changes do not alter a recipe or the length of an economic
day. Single-day stepping works paused. Simulation remains serial because the
current work is small and global trade settlement is shared state. Bevy can
parallelize independent rendering tasks. Only split country planning/production
after measurements justify it, using immutable inputs and per-country output
buffers followed by a stable serial commit. Never allow thread scheduling to
choose a market winner or reduction order.

Shared primitive mesh/material handles, bounded cosmetic town growth, no shadow
maps, 4x MSAA for map edges, a bounded pool of 48 indicative cargo markers, and camera culling keep
the small scene inexpensive. Province meshes are created on load; town geometry
rebuilds only when installed capacity or construction visibility changes. Strategic
arcs are presentation, not a simulated geometry route. Settlement view now enters a separate local stage keyed to the selected province;
it is not a second economic simulation. The visual map milestone in
`map-milestone.md` supersedes the original flat-board renderer description. UI economic
text publishes up to 4 Hz and changes only when values differ. Camera movement
updates at most 60 Hz (VSync on top, so a 120 Hz display is not driven at 120), watching uses 30 Hz. Ground keeps a 30 Hz target while paused for cosmetic ocean
motion; paused World and unfocused idle retain low-frequency updates. F10 explicitly enables uncapped continuous benchmarking.

Development builds are the normal way to run StateCraft (`cargo build -j 2`; the dev
profile compiles the native shell at opt-level 1, simulation at 3 and dependencies at 3). Measured hot spots
fixed for them: the World map linked settlement roads with an O(n³) search (2 min
45 s at startup for 6,143 settlements; now O(n²), well under a second); camera
framing on entering Ground built a complete second `Land` (relief, rivers, town plans)
only to read island outlines, now `Land::islands_for`; and entering Ground spawned up
to six full districts in one frame, now at most two new districts per frame. Ocean swells and river ripples animate in presentation shaders using real time.
They do not advance the economy or simulate fluid flow, citizens or per-tonne cargo.

The headless runner records p50/p95/max wall time per tick plus repeatability
checksums. The native footer shows update cadence, last/peak simulation time and
backlog deferrals. Timing includes no render work in headless mode. Neither update
FPS nor a short run measures GPU present latency, thermal behavior, power draw or
long-session comfort; use Instruments/Metal System Trace on a developed world for
those questions. The [verification record](verification.md) reports actual checks.

Management panels now retain their live UI trees. Existing builders describe a
staging tree; a presentation-only adapter patches changed authored properties and
adds/removes changing rows, leaving live focus, scrolling and computed layout in
place. Hidden views skip publication and refresh when reopened. This adapter still
allocates staging entities and formatted strings; it is not allocation-free data
binding. Unchanged visibility/colours avoid invalidating live layout every frame.
Freight pathfinding reuses transient BFS buffers without changing stable search
order or saved state. The [6 November measurements](performance-2026-11-06.md)
record entity churn, wall-time variability, remaining simulation hitches and an
exactly matching twenty-year continuation.

## Saves, assets and dependency choices

Checkpoints have format, schema version and ruleset ID (`foundation-1`). The decoder
rejects unknown versions/rules, oversize payloads, invalid IDs, negative/unsafe
accounts, unsupported capacities, invalid route/date references and overbooked
incoming inventory. It validates a temporary world before the app replaces live
state. Same-directory temporary writes are flushed and atomically renamed; a
previous valid file is saved first. Derived buffers rebuild after loading. Startup
and manual load recover the previous checkpoint and stay paused. There is no
automatic save-on-exit. Industrialise saves are intentionally incompatible.

Fonts, offline geography and selected CC0 Kenney models/textures are embedded at
compile time with their licences/provenance. Other graphics are procedural; there
are no runtime asset downloads or network requests. The
macOS bundle contains the executable, metadata, the multi-resolution StateCraft
logo icon, redistribution notices and the packaged geography source/provenance. Rust 1.97.1 meets Bevy 0.20.1's
MSRV; the engine is pinned exactly and Cargo.lock pins the dependency graph. We
enable only the needed rendering/UI/window/glTF/scene features rather than audio,
physics, a plugin stack or an asset processor. References:
[Bevy release/package](https://docs.rs/crate/bevy/0.20.1),
[feature definitions](https://github.com/bevyengine/bevy/blob/v0.20.1/Cargo.toml).

Remaining deliberate limits are listed in the [roadmap](roadmap.md). Avoid scaling
these initial five-good constants to 104 goods before local transport, actor
budgets, richer recipes and a versioned content registry have been validated.

## Native UI handoff integration (shell milestone)

`navigation.rs` owns management screen, back stack, peek and catalogue state.
These actions cannot access the camera. `Game.detail` remains the scene selector
for compatibility (`true` = Ground), separate from panel state. Ground is the
normal opening scene; `--world` explicitly starts the strategic scene. `G` changes
scene, `H` peeks, Alt+1–9 opens management destinations, and Esc closes the catalogue
before the panel. Pager/Tab and All/A are explicit framing commands. Selection by
itself no longer resets the ground camera. UI hit regions block ground pointer input.

Work Sans and warm graphite/sun tokens replace the older blue chrome. The top bar
reads player identity, population, accounts and daily treasury flows from the world.
Research/stability and unimplemented panels are explicitly unavailable. No mock
attention counts, income, progression or market numbers are introduced.
All money is one shared currency, the **Crown** (`statecraft_sim::CURRENCY`).
`Country.currency` is only its display name. Saves made before the Crown carried
national labels (ZSh, "credits", "units") for the same single money, and they are
relabelled on load. National currencies and exchange rates are not modelled; they
need borrowing, central banks and money supply first, so that rates come from real
flows rather than a multiplier. The World rankings panel (`docs/rankings.md`) shows
only figures the simulation already keeps.

Ground uses province contours in a shared uniformly scaled national frame, with
continuous neighbouring terrain, relief, scenery, streets and drainage. It is a
presentation abstraction, not a traversable geographic or transport simulation.
Existing capacities use bounded Kenney samples with embedded glTF and textures and
bundled CC0 notices. Freeform placement and persistent spatial layout now run in
the native app; confirmation calls the existing paid command validator. Local
road/rail/power drawings are saved route plans, with no invented costs or capacity.
The checksum-bound layout sidecar is presentation metadata, not economic authority.
See [world-rendering.md](world-rendering.md) for current layers and limits; earlier
map and shell milestone notes describe their historical checkpoints. The React
prototype is a reference and has not been ported into the native executable.

`--capture-panel` captures Economy over the current scene; `--capture` continues to
write an isolated native PNG and exit. No short native check establishes sustained
frame rate, energy use or thermal behavior.

## Developed starting world (5 November 2026)

Earth starts unequal: populations from Natural Earth places scaled to calibration
profiles, and industry, grid, freight, stocks and cash sized from development
(`statecraft_sim::development`, `docs/world-development.md`). The rules run once at
world construction. Nothing recurring is added, GDP is not set, and world money is
conserved from day one. One resident stands for 10,000 people. The Ground draws
installed industry, geological scenery and military scenery as separate prop kinds,
streamed in cells.

## Ground presentation revision (5 November 2026)

`ocean.rs` registers embedded ocean and river materials. Ocean geometry has fixed
topology with vertex-displaced swells; the fragment shader combines resolved fine
wave scales, analytic normals, a procedural sky reflection and coastal absorption
colour. River geometry follows the existing presentation drainage graph: shared
endpoint tangents, four Hermite subdivisions per edge and tapered source widths
replace overlapping blue texture stamps. Upstream-distance UVs drive downstream
ripple animation. This is visual flow, not hydrological discharge or water physics.
Baked river banks remain on the ground texture. Neither shader writes world state.

Ground height queries follow the rendered relief triangles. Settlement roads sample
terrain, and building footprints use dry-ground/grade checks and level foundations.
Coarse and near districts share street plans; only bounded nearby districts instantiate
models. Capitals derive from the largest existing settlement per owner, with stable
ID tie-breaking. Their decorative count is capped at 320; tall central buildings
require population of at least 2,000. The former obelisk is replaced by a small civic
building/plaza. Nearby coastal capitals receive a cosmetic quay, pier and shore
building. These do not grant port access or production.

The decorative inter-town road tree connects only same-owner towns and stops at sea
or foreign territory. International connections remain abstract simulation routes;
they are not the roads drawn on Ground. Country names/flags use fixed national-frame
anchors. Ground camera bounds and maximum distance apply to interactive input and
still captures. Label priority is stable, with retained/new collision margins to
reduce visibility oscillation. The dismissible World summary card is navigation
state, independent of camera and economy.


## Opt-in playable provincial chain

The [native provincial slice](provincial-playable-slice.md) extends the existing
local-freight campaign authority with native inventory/recipe/cargo inspection,
manual dispatch, reversible corridor closure and material-backed paid expansion.
It launches explicitly with `--provincial-slice --save-dir DIRECTORY` on the
prototype geography. The default Earth campaign still uses the national daily
phases above. Local checkpoints use `foundation-local-freight-4`; closed link
indices persist without deleting routes or changing existing arrival obligations.
All economic mutation remains in `statecraft_sim`. The native panel reads the
saved authority and queues validated commands without touching scene/camera state.
International matching and AI investment remain disabled in the restricted world;
see the slice document for migration gaps and deliberately limited abstractions.


## Inspection and leadership

Selecting a province sets `Game::inspected_country()` to its owner. Country,
province, production, markets, trade, enterprise and local-logistics inspectors
read that country's state without calling `World::lead`. The panel subtitle names
the inspected nation. The account bar and command actor remain the nation led.
Foreign summaries expose inspection links directly; leading is a separate action.
Province cycling follows the inspected country.
Foreign inspectors hide trade policy, construction, dispatch and corridor controls.
The simulation still validates all commands against the acting country. Inspection
and opening panels preserve scene and camera; explicit framing/scene controls are
separate. Native regressions exercise foreign rows, hidden operating controls and
unchanged leadership, world state and camera.

## Ports

Earth provinces detect a coast by sampling the bundled height grid around polygon
vertices. This is an approximate shoreline test, not navigable harbour geography.
Country land borders come from the stable province-adjacency graph. Routes between
nonadjacent coastal countries require ports at both ends. Landlocked routes retain
the existing abstract overland access; intervening transit treaties are not modelled.
Each sea lane is capped by both national port capacities, separately per lane;
ports do not yet share a single congestion budget across all lanes. Profiled nations
start with enough port levels in their most populous coastal province for their
initial sea lanes. Zanzibar starts with none. Ports use paid five-day construction.
Legacy routes default to overland and keep their existing obligations.
Zanzibar's initial stock includes one finite port construction kit; without it,
requiring a port to import its own construction materials would deadlock the island
start. This is an initial endowment counted in starting goods, not a recurring grant.
Regional height assets clamp sea to zero; those samples fall back to the bundled
global bathymetry for the negative-elevation shoreline check.

## Generation on the provincial grid

New grid levels offer coal, gas, solar or wind, each adding 24 MW. Solar and wind
have higher construction prices; they use no fuel. Thermal generation reserves
fuel before industrial production and loses unavailable output. One integer
kilotonne of coal or gas supplies 240 MW-days: an authored conversion, not a measured
heat rate. Unspent MW-days persist, so small plants do not round up fuel consumption
every day. Burned fuel enters the existing recipe-input conservation ledger.
Grid fuel is also deducted from nominal and real goods value added at the same
closing/base prices as other intermediate inputs. The report does not assign an
invented sale price or GDP contribution to electricity itself.

Power output is staged before industrial recipes, so today's extraction cannot
fuel today's generation. Grid topology and the existing energy allocation remain.

Starting mixes use the offline 2023 Ember subset in `generation-mixes.json`, with
explicit real-country proxies and CC BY 4.0 attribution. Hydro, nuclear and other
sources remain inherited generation; no new hydro or nuclear construction is
implemented. Solar and wind provide a constant daily budget; weather, storage,
capacity factors, transmission losses and generation wages are not modelled.
Starting fuel buffers and deposit-backed extraction capacity are sized once from
thermal demand. Initial fuel is redistributed to generator provinces without
creating goods. Thereafter fuel must be extracted or purchased and physically
shipped using the same rules as other inputs. Legacy saves without typed MW retain
their existing generation; no fuel or money is granted on load.

## Industrial parks and site access

An industrial park requires provincial road access and available grid power, costs
money and construction goods, and takes the same five days as other public works.
Each level offers eight private plant levels. Viable private works projects receive
a doubled site-preference score while serviced space remains; farms and extractors
do not. Projects still need demand, labour, inputs, skills, investment cash and paid
construction. Parks never grant a plant or create income. Existing private works
count toward serviced capacity, including those built before a park. Full parks
lose the preference bonus; private investment may still choose ordinary sites.
The player can build public factories outside parks using the existing validator.

Road access is a coarse provincial site-service level, separate from freight
corridors and drawn roads. Settled Earth provinces start with access; unserviced
provinces can buy it through Road access in Logistics. It neither invents a new
international lane nor increases inter-province freight capacity. Removing access
or losing all grid output removes the park preference, without deleting factories.
Legacy saves default to no parks or site access and keep their existing factories.

## Inventory and item markets

Country → Inventory presents every catalogue good in stable category/slot order,
with existing artwork, held tonnes and dim zero quantities. Missing illustrations
use letter badges. Selecting an item opens its market; the market inspector now
contains a compact price chart and treasury-funded ordering controls for the
selected owned province. Charts use recorded monthly closing prices plus the
current observed quote, never invented earlier prices. Day zero therefore shows
one observation and explains when monthly history starts.

Purchase availability is a read-only presentation estimate of partner surplus,
free route/port capacity, money and warehouse space. Execution still calls the
existing validated paid Purchase command; final settlement can fill less than
the estimate, and the notice reports actual filled tonnes and actual payment.
No inventory, budget, price or simulation rule is changed by opening either view.
The market chart reuses one 640×280 image; retained inventory slots wrap with the
panel width. This remains staged UI publication, not allocation-free binding.

## State stockpile

Each provincial warehouse holds two stocks: market stock and the owner's state
stockpile (`Warehouse::reserve`). `Command::Purchase` shipments are marked `state`
and arrive in the stockpile, so plants, households, freight, spoilage and private
investors cannot draw on goods the treasury bought. State construction
(`Command::Build`, including AI public projects) takes materials from the stockpile
first and market stock second. `Command::ReleaseReserve` sells stockpile goods
into the same warehouse's market stock; domestic enterprises pay the world price
to the treasury, capped by their cash. Stockpile and market stock share the
warehouse capacity and both count in goods totals. Other paid works that use
`take_materials` (lanes, military) still draw on market stock only. Legacy saves
load with empty stockpiles; goods already delivered stay in market stock.

## Wars between AI governments

AI governments now fight wars without the player. Rivalries are fixed by the
pair, not by the day: AI neighbours across a recorded land border with no
treaty, where both keep sizeable forces (posture sum 4+) or a stable per-pair
draw marks about one border in three as disputed. New worlds start rival
relations at -35; border incidents cost rivals 8 relations a month on top of the
usual drift. From day 90 an AI government at peace may declare war on a rival at
-50 or worse, across a land border, when its strength exceeds nine tenths of the
target's defence. A stable weekly draw staggers declarations, and AI-against-AI
wars are capped at one per six countries.

Wars end through peace, never extinction between AI governments: the loser's
last province does not change hands. AI governments seek peace when clearly
losing, after a stable 8–20 months of weariness, or, as attackers, after taking
three provinces and fighting at least 150 days. Peace records a two-year truce
for the pair (`World::truces`), during which they are not rivals for incidents
or war.

Every war tick (10 days) each side's army uses a tonne of ammunition per
division, a tonne of diesel per two and rifles for one division in ten, and
wears 4% of its heavy equipment (fractions on a stable draw). Supplies come
from the state stockpile first, then are bought from the country's own
warehouse market stock at world price, treasury to firms; nothing is issued that
no one held, and a short army loses readiness. At war the equipment budget is a
twelfth of the treasury a month instead of a sixtieth, and the army's depot
target holds three war ticks of supplies, so shortages become ordinary import
bids. Recruitment and peacetime maintenance also buy their rifles, ammunition,
diesel or tools rather than taking them unpaid. Supplies are drawn from any of
the country's warehouses at once without freight: an abstraction of military
logistics.
