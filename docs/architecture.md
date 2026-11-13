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
3. Finish funded construction jobs when their saved timer expires. New Earth
   projects use `Build::days_on`; prototypes retain their five-day timer (see
   [construction pacing](archive/zanzibar-project-and-pacing.md)).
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
per batch and batches per level (`society.rs`, see `archive/world-development.md`).

These are explicit initial budget rules, not a model of wages, banks, social
services or private company balance sheets. **Total world money is conserved**
through all operations, including AI investment. No external buyer, automatic
deficit loan, free imported input or synthetic GDP is present. Insolvent actors
cannot purchase cargo or pay workers. GDP is deliberately omitted until a
consistent national-accounts definition is implemented.

## Market and logistics abstractions

Earth keeps one market warehouse and state stockpile per province, with paid,
capacity-limited domestic and international freight. The led country's individual
factories now have their own input/output stores and automatic last-mile delivery.
Drawn paid roads/rails connect terminals within a province; other countries retain
production from provincial warehouse pools. See [plant freight](archive/plant-freight.md)
for reservations, rollout, commissioning costs and the remaining abstractions.

The price board is one global spot quote per good. Submitted orders are bounded by
cash; matching rechecks shared money, stock and route capacity. Earth filters order
pressure over eight days and accumulates fractional quote changes, at up to 3%
per day (in proportion to the filtered pressure) before whole-Crown rounding, rather than forcing a minimum daily Crown.
The prototype retains its earlier pricing. Bounds remain one-quarter/four-times
base prices. Cheap goods still have coarse whole-Crown quotes; there are no local
prices, negotiated limit orders or guaranteed margins. All fees, tariffs and credit
remain subject to their existing paid campaign accounting.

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

Shared primitive mesh/material handles, bounded cosmetic town growth, a single
4,096-pixel shadow cascade, 4x MSAA for map edges, a bounded pool of 48 indicative cargo markers, and camera culling keep
the small scene inexpensive. Province meshes are created on load; town geometry
rebuilds only when installed capacity or construction visibility changes. Strategic
arcs are presentation, not a simulated geometry route. Settlement view now enters a separate local stage keyed to the selected province;
it is not a second economic simulation. The visual map milestone in
`archive/map-milestone.md` supersedes the original flat-board renderer description. UI economic
text publishes up to 4 Hz and changes only when values differ. Camera movement
uses a 60 Hz update timer with VSync; watching a running world also uses 60 Hz. After
camera motion settles, paused Ground, paused World and menus use a one-second
idle timer. Window events still wake input immediately; these timers are targets,
not hard frame-rate caps. Unrelated raw device events do not request updates.
Background idle also uses a one-second timer. F10 explicitly enables continuous
uncapped benchmarking while the game is focused and its menu is closed.

Development builds are the normal way to run StateCraft (`cargo build -j 2`; the dev
profile compiles the native shell at opt-level 1, simulation at 3 and dependencies at 3). Measured hot spots
fixed for them: the World map linked settlement roads with an O(n³) search (2 min
45 s at startup for 6,143 settlements; now O(n²), well under a second); camera
framing on entering Ground built a complete second `Land` (relief, rivers, town plans)
only to read island outlines, now `Land::islands_for`; and entering Ground spawned up
to six full districts in one frame, now at most two new districts per frame. Ocean swells, river ripples and clouds use a separate presentation clock that stops
while paused, in menus or unfocused; returning does not animate the time spent away.
They do not advance the economy or simulate fluid flow, citizens or per-tonne cargo.

The headless runner records p50/p95/max wall time per tick plus repeatability
checksums. The native footer shows update cadence, last/peak simulation time and
backlog deferrals. Timing includes no render work in headless mode. Neither update
FPS nor a short run measures GPU present latency, thermal behavior, power draw or
long-session comfort; use Instruments/Metal System Trace on a developed world for
those questions. The [verification record](archive/verification.md) reports actual checks.

Management panels now retain their live UI trees. Existing builders describe a
staging tree; a presentation-only adapter patches changed authored properties and
adds/removes changing rows, leaving live focus, scrolling and computed layout in
place. Hidden views skip publication and refresh when reopened. This adapter still
allocates staging entities and formatted strings; it is not allocation-free data
binding. Unchanged visibility/colours avoid invalidating live layout every frame.
Freight pathfinding reuses transient BFS buffers without changing stable search
order or saved state. The [6 November measurements](archive/performance-2026-11-06.md)
record entity churn, wall-time variability, remaining simulation hitches and an
exactly matching twenty-year continuation.

Daily domestic replenishment reuses the phase's incoming-cargo table, including
international and plant arrivals, and adds each successful departure immediately.
State stockpiles still occupy destination storage. The ordinary ownership, stock,
path, congestion, arrival-date and storage checks remain in force; no reservation
cache is saved. Supplier scans borrow inventories instead of copying the full
catalogue for each good. Ground freight reuses the loaded region's projection
frame and leaves unchanged transforms and visibility alone. See the
[8 November performance record](archive/performance-2026-11-08.md) for measurements and limits.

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

Remaining deliberate limits are listed in the [roadmap](archive/roadmap.md). Avoid scaling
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
road/rail drawings can now commission paid local freight connections. Power
line drawings remain plans. The checksum-bound layout sidecar stays presentation
metadata; economic connections and cargo live in the simulation checkpoint.
See [world-rendering.md](world-rendering.md) for current layers and limits; earlier
map and shell milestone notes describe their historical checkpoints. The React
prototype is a reference and has not been ported into the native executable.

`--capture-panel` captures Economy over the current scene; `--capture` continues to
write an isolated native PNG and exit. No short native check establishes sustained
frame rate, energy use or thermal behavior.

## Developed starting world (5 November 2026)

Earth starts unequal: populations from Natural Earth places scaled to calibration
profiles, and industry, grid, freight, stocks and cash sized from development
(`statecraft_sim::development`, `docs/archive/world-development.md`). The rules run once at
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

The [native provincial slice](archive/provincial-playable-slice.md) extends the existing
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
ports do not yet share a single congestion budget across all lanes. Lanes and ports
carry `LANE_SCALE` (10) times their stored size, applied where capacity is read so
saves are unchanged. At one times lanes of about 150 a day, shared by every good,
ran full for most buyer-seller pairs and heavy goods barely crossed borders. Each
day a seller ships a good to a buyer through up to 16 warehouse pairs (its
fullest warehouse to the buyer's emptiest, repeatedly), not one.

Idle works stop counting as tomorrow's domestic supply (and so stop holding back
imports) once their province holds output above its target that it cannot ship.
Counting them had deadlocked steel chains: furnaces starved while stranded ore was
exported. Central banks add `MONEY_GROWTH_PERMILLE` (2%) a year to each country's
money, paid to its treasury monthly and recorded in `Ledger::issued`;
`World::total_money` is net of it, so every other rule still conserves money.

Plants stop only batches whose output is worth less than their materials. Between
that and full profit they run the share of batches their margin over materials
pays the crews for, so supply shrinks gradually as a price falls rather than every
plant shutting on one day and restarting together. Output its own country is short
of is valued at the import (priority, 2x spot) price, so a plant that costs less
than importing keeps running. Investment still counts wages. Profiled nations
start with enough port levels in their most populous coastal province for their
initial sea lanes. Zanzibar starts with none. New Earth ports use paid 45-day
construction; existing jobs keep their remaining timers.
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

Industrial parks have been removed from play: new ones are refused and advanced works
no longer need one. The enum variant and province field remain so older saves load, and
parks already in a save keep the site preference below.

Foreign investment is gone too. Companies invest only at home, nothing is repatriated and
foreign know-how no longer lowers skill requirements. Foreign-owned companies in older
saves or on conquered land pass to the country holding the province at month end; only
ownership changes. The policy field and report columns remain, unused, so older saves load.
In the led country no company builds at all: a project already paid for opens at once and
company levels pass to the state. AI countries keep their domestic companies.

An industrial park requires provincial road access and available grid power, costs
money and construction goods, and uses the shared construction duration for its type.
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

## Price limits and gluts

Prices run from a quarter of normal up to four times normal (ten times before 12
November; older saves load and come under the new ceiling on the first day). Household orders do not
expire, so a backlog holds a scarce good's price up while makers fill it. The world's
unfilled orders are shared among producers by installed capacity; showing each producer
all of them made every one fill it alone. While steel is below three quarters of normal,
AI provinces with working factories order enough for an upgrade, and each AI country adds
one level a week to its most profitable working factory making something not oversold.
In one test game, years 3 to 5 averaged steel 10 against a normal 16, bread 18 against
22 and flour 21 against 16. Sharing orders alone left steel at 4 and flour at 129. These
are single seeded runs.

AI countries with a coast and no port now build one ahead of any factory, because a sea
lane carries nothing without a port at each end. They add more, up to four, when their
lanes are three quarters full. Landlocked countries still buy only over land.

Surplus has real buyers: on its weekly review each AI government with money to spare
buys up to three oversupplied goods into its state stockpile, from sellers' spare stock,
paid from its treasury. Plant output limits count only goods waiting in the warehouse.

A state stockpile now feeds local plants and generators: each day up to ten days of their
inputs move from it into market stock in the same warehouse, so nothing is created.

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


## Machine-tool bootstrap workshops

The Earth provincial campaign offers **Basic machine-tool workshop** in the
Industry catalogue. It requires 30% national skills (including normal know-how
rules), a paid construction contract, 6,000 t steel, 2,000 t cement and 4,000 t
ordinary tools. Construction takes 120 economic days. No machine tools, electric
motors or mechanical components are needed to commission it.

Each workshop can run one batch per day: 4,000 t steel and 1,000 t ordinary tools
become 1,000 t machine tools, drawing 4 MW and a base crew of 40. Society adjusts
the crew and wage bill as usual. Ordinary tools consumed in each batch represent
ongoing tooling wear; workshops do not use the advanced works' separate periodic
machine-tool maintenance. This is an authored bootstrap abstraction, not a model
of individual lathes. Profits are not guaranteed: normal price, input, workforce,
power, storage and payroll constraints still apply.

Advanced machine-tool works retain their existing recipe (steel, mechanical
components and electric motors), base crew of 20 and higher batch capacity.
Workshop output is the same conserved Machine tools good and can therefore equip
advanced construction after freight collection. Workshop terminals carry a
separate saved method and per-method ordinal; their input stores, throughput and
payroll cannot be confused with the advanced works. Workshops are public plants;
private advanced works receive no ownership share of workshop production. AI
public investment can choose a workshop for an observed, profitable shortage,
using the same paid command validator. No initial stock or money is granted.

Legacy saves default to zero workshops; zero method/report fields are omitted to
retain existing checksum compatibility. Workshops use ordinary plant delivery,
shared local roads and finite reservations. Where the bounded depot registry is
full, unrepresented levels retain the existing provincial production fallback.

Verification on 8 November 2026: the required workspace run passed 234 tests,
with 0 failures and 4 ignored. Formatting and strict all-target clippy passed.
After the final production-summary update, native tests were rerun: 69 passed,
zero failed, one ignored. Workshop regressions cover zero-machine-tool startup,
paid construction and atomic rejection, real wages/inputs, distinct advanced
stores and ownership, goods/money conservation, legacy defaults and exact save
continuation. Hidden native catalogue captures and the final bundled production
screen were inspected using only an isolated /tmp fixture. The signed debug
bundle passed codesign verification. These checks do not establish long-session
performance, frame-rate, thermal or energy guarantees. The bundle script now
updates Finder's bundle modification date to match its packaged executable.


## Explicit trade controls

Border policy is changed using the Open borders / Close borders button at the
start of Trade in the sidebar. The sidebar continuously labels the player's
trade Open or Closed; the policy card explains that closing stops firms'
automatic imports and exports, while state purchases and existing cargo still
arrive. The plain O key no longer changes border policy, so an accidental keypress
cannot silently interrupt fuel, factory inputs or exports. Other controls remain
available through their existing visible buttons.


Market receipts and order quantities are content updates, so they preserve the
current item's scroll position. Actual page/item changes, catalogue pages and
search filters still reset to the start. Purchase receipts appear below Buy;
delivery and availability captions keep their slots as orders arrive or supply
runs out, keeping the order controls in place.

Verification on 8 November 2026: the workspace suite passed 235 tests with
zero failures and 4 ignored. After the purchase-scroll fix, all 71 native
tests passed with one ignored. The regression performs a paid order and checks
that its receipt preserves the selected item, scroll position and Buy entity;
quantity changes also preserve position, while choosing another item resets it.
Formatting and strict all-target clippy passed. The signed debug bundle's open
and closed trade states and Markets panel were inspected through hidden native
captures of isolated /tmp save copies.

## Industrial progression and country entry (8 November)

The current rules and limits are documented in
[industrial progression](archive/industrial-progression-2026-11-08.md). Earth provincial
ruleset `earth-provincial-8` accepts earlier saves without altering their initial
checksum or adding inventories. New advanced/frontier construction adds saved
production-experience and local infrastructure requirements. New player factories
need drawn freight connections; old completed factories retain their service.
New route durations are saved, and cargo rendering follows their actual timings.
State procurement shares its quote calculation with Markets and can pay a disclosed
premium for real working stock. New-campaign opening buffers are finite and drawn
from installed capacity. Country navigation consolidates education, development,
production, stockpiles and optional upgrades; the floating guide is opt-in.

On 9 November, Earth ruleset `earth-provincial-9` changes new local road/rail
commissioning to a cash-only contract paid to domestic enterprises. Warehouse
materials are neither required nor consumed; existing route geometry and past
ledger spending are retained. Detailed coastal World-map fills and outlines share
the offline land mask with local route validation. These are presentation and
command-validation changes, not save geometry migrations.

Ruleset `earth-provincial-10` applies the province stockpile limit to player
factories with their own stores. Finished goods already in the province warehouse,
in transit or at the plant now count, so a factory stops with a Demand bottleneck
once the province holds about two weeks of its output beyond twice its working
target, instead of piling up unsold goods. The two weeks let a factory start above
an opening stock of its own product. Other countries' pooled production already
had a four-day limit. Existing stockpiles are not removed and their storage cost
is unchanged.

Ruleset `earth-provincial-11` makes player factory orders cover delivery time.
Each factory now seeks five days of full-rate inputs plus its warehouse delivery
days, and its province warehouse also orders full-rate inputs for the observed
mean trip of cargo already inbound. Previously the five days included goods in
transit, so a mill 17 days from its wheat could not average more than about half
speed. On-site stock up to five days and output collection keep priority over the
transit top-up on a shared route. The allowance is a measured mean of cargo now
moving, not a forecast of seller or lane availability; it holds more goods in
transit, and it cannot help when the world or the buyer's cash is short.

## Provincial battles (9 November)

Ruleset `earth-provincial-12` replaces ten-day province transfers with daily battles in
`geopolitics.rs`. Each is a race to 320 ground points: only the side dealing more damage
that day earns ground, in proportion to the gap and the size of the armies. Supplies,
equipment wear and casualties remain ten-day steps drawn from real stock, so goods and
money stay conserved. Divisions are a national reserve unless stationed at a base; see
[war and economy design](war-economy-design.md) for what this test omits.

### Fair armies and overseas wars (12 November)

Armies are no longer capped by head-count, for AI governments or the player: an
army is raised with money, rifles and ammunition, and divisions the treasury
cannot pay still go home. `potential_army` (manpower or the rifles a treasury
could buy, whichever is larger) now applies to every country. AI governments at
war also order the rifles and ammunition their next batches need abroad, up to
half their treasury, into their state stockpile at a port (`arm_abroad`); the
monthly procurement takes paid-for equipment from that stockpile first. Measured
on a day-16,773 save over a year, peaceful AI armies settled near the threatened
share of the strongest army in reach (about 700 divisions each, every one paid
from taxes) and world divisions rose from 20,400 to 28,800 and levelled off. A war
drained Swahilia's and Zambezia's treasuries to near zero, recovering after peace.
Two AIs at war each aim for 1.2 times the other, so only money and desertion bound
that race; one year is not a long-session measurement.

A landing's crossing grows with warships (`landing_reach`: one strait per four
ships, up to 20). An AI at war with a country it shares no land border with wants
a 20-ship fleet and may put half its treasury toward its first warship. A defender
that holds all its land and is 1.5 times stronger counter-invades, and once an
enemy's Last Stand expires its foes fight the final battle whatever the odds.

### Investment on expected prices and world demand (12 November)

Fixes 2 and 3 of `docs/economics-review-2026-11-12.md` (not in this branch's
docs; written by a separate review):
- Investors (private projects, AI public projects, AI upgrades) value output at
  `enterprise::expected_prices`: the lower of today's quote and its mean over the
  last twelve monthly closes. A works is no longer started for a spike.
- AI public projects count world demand as private investors do: unfilled orders
  and other countries' standing orders, at an eighth weight. Before, they saw only
  their own provinces' shortfalls.
- A works that would pay and has buyers but cannot reach an input passes four
  batches of that input on as demand for the works that would make it.

On the day-17,620 save over five years, world real value added averaged 180.1M a
month against 169.6M without the change (+6%), with 6–25% of levels unprofitable
against 9–16%, but it stayed flat: no growth, 62–69 goods at the floor and coal
at its ceiling throughout. A flow probe (since removed) showed why coal stayed dear: mines
offered about 17,900 t a day against 22,900 wanted, but only about 5,800 traded.
524 mine levels stood with full buffers while the works waiting for coal were in
broke countries (Meso-Cariba, Mekong, Swahilia) whose Earth bids are not limited
by cash. Unpayable bids hold coal at the ceiling and make steel unprofitable
elsewhere. One run on one save.

### Bids limited to what buyers can pay (12 November)

On Earth a country's import bids are now capped, good by good, by what its firms
can pay at today's quote beyond five days' wages, as the prototype maps always
did. Unpayable bids from broke countries had counted as world demand, holding coal
at its ceiling while 524 mine levels stood with full buffers. On the day-17,620
save over a year, world real value added reached 189–194M a month (against 182–188M
with only the investment changes, and 174–178M before either), and semiconductor
and sensor quotes fell by a third or more. Coal still sits at its ceiling: demand
and supply now nearly balance (5,811 against 5,673 t), inside the ±5% deadband in
which `pricing::discover` leaves a quote where it is. Moving quotes toward cost
inside that band is fix 1 of the economics review. One run on one save.

### Quiet quotes settle toward cost (12 November)

On Earth, a quote whose orders have balanced within the ±5% deadband over the
eight-day filter, or that has no orders at all, now closes a thirtieth of its gap
to the good's unit cost plus 10% each day. Before, it froze where trading
stopped: coal sat at its ceiling once its orders balanced, and air-defence
systems kept ten times their normal price with no buyers or sellers.

The unit cost is worked out once a day from the opening quotes, before any quote
moves. It is the recipe's inputs plus the crew's pay at the world's median unit
labour cost, per unit of output, and leaves out power and capital. One-sided
orders move quotes exactly as before, within the same quarter-to-ten-times
bounds. Prototype maps are unchanged. No money moves.

A floor at unit cost was also tried and rejected. It halved the goods pinned at
the floor and made almost every works profitable, but it cut real output by
13.6% over five years, because households with fixed budgets bought fewer of the
goods it made dearer and gluts could not clear below cost.

On the day-16,778 save over five years, against the investment and bid changes
alone:
- real goods value added averaged $103.6T a year at `USD_PER_CROWN`, against
  $104.0T, within the year-to-year spread of a single run;
- coal spent 306 days at its ceiling instead of 816;
- goods at the floor were unchanged (67 on average);
- total money was unchanged.

See `docs/economics-review-2026-11-12.md`. One run on one save.

### Discretionary meals reach the shelves (12 November)

Retailers stock four days of what households want beyond basic needs, but the
rule skipped every food good. Packaged meals are both a food form and one of the
twelve discretionary goods (4% of that budget), so households' extra meal
purchases never became a retail order:
- meal works stood idle waiting for orders, 105 levels of them in Eastasia;
- households kept the money, as purchase plans for millions of meals.

Discretionary food is now stocked like other discretionary goods.

On the day-16,778 save over five years, real value added averaged $120.0T a year
at `USD_PER_CROWN`, against $103.6T. Goods at the floor averaged 56.4 against
66.6, and total money was unchanged. Most of the gain is a step up in the first
year, from savings that had been sitting idle now being spent; output is about
level after that. Firms held less spare cash ($0.3–0.6T against $0.7–0.9T). One
run on one save.

### Purchase plans cannot lock up the budget (12 November)

A purchase plan saves up a good's share of the discretionary budget until a
unit can be bought. Plans may not exceed the cash households hold. A good that
went unbought kept drawing its share every day with no limit, so one scarce good
could fill the whole cash allowance and leave no room for any new spending.
Eastasia's households had set $4.8T, nearly all their cash, aside for packaged
meals. Over 60 days this refused $16.7T a year of a $24.0T goods budget.

Each plan now holds at most `PLAN_DAYS` (30) days of its share, or one unit's
price if that is larger, so expensive goods can still be saved for. Anything
beyond the cap stays as cash, so no money moves. Over 60 days goods bought
beyond basic needs rose from $8.8T to $19.1T a year. Over five years on the
day-16,778 save, real value added averaged $122.1T a year against $120.0T, with
money unchanged. Much of the extra spending cleared existing gluts at floor
prices rather than calling for new output. One run on one save.

### Food reaches the provinces (13 November)

Eastasia's state stockpile held 56,549 bread while its shops held 1,261 against
a target of 4,608. A tenth of its households' food went unbought, and 47 of its
69 provinces had no bread in the shops. Four rules kept it there:

- AI governments buy whatever the world has too much of into their stockpile,
  and bread sat at its floor price. They now buy no food while their own people
  go short of it.
- Plants counted the stockpile as output waiting for a buyer, so bakeries stood
  idle beside empty shops. They now count it only as space used.
- Freight moves only market stock, so stockpiled food fed only its own province.
  AI governments now sell stockpiled food to their firms each day, at the market
  price paid to the treasury, until a warehouse holds twice its working target.
  From there freight ships it like any other stock.
- Links carry every good within one daily capacity, and bread often found it
  already taken by steel and coal. Food now ships first each day.

Over 60 days Eastasia's unbought food fell from 10% to 6%, provinces without
bread from 47 to 23, and its bread stockpile from 58,000 to 18,000. Domestic
link capacity, shared by all goods, still limited the busiest provinces and kept
coal at inland mines; see the next section.

On the day-16,778 save over five years, world population rose to 659,021
residents from 657,060, against 655,024 before. Real value added averaged
$131.7T a year against $134.2T ($135.6T against $136.2T in year five). Less food
is now made only to be stockpiled. One run on one save.

### Wider links, retired mines and private credit (13 November)

**Links.** A domestic link carries every good, both ways, within one daily
capacity. On the day-16,778 save 377 of 1,384 links were at least nine tenths
full every day for 60 days, the median link carried 29 a day, and expansions
added 2 a day up to 998, which no AI ever bought. Coal stayed at inland mines
at its price ceiling. An expansion now adds a fifth of the link's capacity (at
least 2, at most 100,000 a day in all) for one steel per unit and a tool per two,
from either end: the state stockpile first, then market stock bought from firms
at the market price, plus 120 Crowns ($6M) a unit for the work
(`corridors.rs`). The freight world records how many days each link was nine
tenths full; each month an AI government widens links busy on 20 or more days,
busiest first, spending at most a quarter of its treasury above its bond service.
After a year coal held at mining provinces fell from 13,000 to 5,000 units, and
the median link carried 40 a day. Busy links still fill as fast as they grow,
because freight ships any surplus above target.

**Spent mines.** 1,169 of 4,820 mine and well levels (24%) stood on worked-out
deposits and still took upkeep every round. Maintenance now scraps AI and
company levels that cannot produce one more batch (state levels return their
steel); the player's stand idle without upkeep.

**Private credit** (`credit.rs`). Firms borrow households' spare savings (the
pool bonds draw on) for a project that passes the private investment test but
costs more than they hold, over five years. Households below their savings
cushion borrow firms' spare cash (half of it beyond 60 days of wages) for a
year. Each kind is capped at a quarter of national income, priced at the bond
base rate plus 2 points (firms) or 4 (households) plus a point per 10% of that
debt to income, and refused above 12%. Loans are repaid in monthly instalments
with interest; a borrower that cannot pay or refinance defaults, as governments
do. Loans are claims, so `total_money` never changes.

**Lending abroad** (`debt.rs`). Bonds households at home will not buy can be
sold to households in countries that trade with the borrower and are not at war
with it: each puts up to a quarter of its lendable savings into a foreign
government's bonds, at one point above the home rate. The player's households
do not lend abroad: in a first run they bought $2.9T of foreign bonds, which
drained the player's economy without the player's say. At peace an AI
government now also repays while its debt is above 60% of income or its rate
above 8%; before, war debt stayed at up to 70% of income after the wars ended,
its coupons flowing abroad.

On the day-16,778 save over five years, real value added averaged $133.9T a
year against $131.7T before these changes ($139.1T against $135.6T in year
five); wider links alone gave $133.1T. Money was conserved to the Crown. No
borrower defaulted. Government debt ended at $3.4T, two thirds held abroad,
mostly Amazonia and Pampasia at war and Andesia paying down its war debt.
Business loans stayed near zero: most firms hold less than their working
reserve, so the private investment test, not funding, is what stops projects.
Household credit peaked at $21B in the first half-year and was repaid.
Fuels stay at their ceiling: 240 of 634 coal-mine levels stood idle for want of
power, which coal itself fuels. One run on one save.

### AI universities (12 November)

Frontier works need a university in their province, and no AI country ever
built one: the AI's project ranking skipped them. On the day-16,778 save more
than twenty AI countries had all the engineering and electronics experience
frontier works need, and only Zanzibar (the player) had a university. Now an AI
country with that experience, and skills enough to staff one, builds a
university in its most populous province, ranked just after ports.

Over five years universities went from 1 to 23. No new frontier works followed:
they are now limited by demand and margin, not by universities. Real value added
averaged $134.2T a year against $131.0T ($136.2T against $134.0T in year five),
from the construction and the seats' effect on skills. Missiles spent 1,003 days
at their ceiling against 1,266. One run on one save.

### Money that follows growth and prices (12 November)

New money used to be a flat 2% a year of what each country held. Now the
yearly rate is world real growth over the last year plus a quarter of the gap
between consumer prices and normal, between 0% and 6%
(`economy::money_growth_permille`). It is paid to treasuries by their share of
world real output, not of money held. Issuance is still recorded in
`Ledger::issued`, so `total_money` reconciles.

The world's shortfall of a good is also no longer shared with mines on
worked-out deposits, which cannot fill an order (476 of 843 crude-oil levels).
This was neutral over five years ($129.7T against $129.3T). Fuels still sit at
the ceiling, because coal piles up at inland mines and is not shipped out.

On the day-16,778 save over five years, real value added averaged $131.0T a
year against $129.7T ($134.0T against $130.9T in year five). Goods at the floor
averaged 52.9 against 56.5. Consumer prices start far below normal, so money
grew at the 6% cap throughout: 35% over five years against 10.5%. One run on
one save.

### A lower price ceiling (12 November)

Quotes now stop at four times normal instead of ten (`pricing::CEILING`).
Coal, crude oil and gas had sat at ten times normal for years, so steel and
crude-iron works lost money on their fuel. Four times still pays any works in a
shortage. Saves keep the old bound (`SAVED_CEILING`), so older checkpoints still
load.

On the day-16,778 save over five years, real value added averaged $129.3T a
year against $122.3T ($131.6T against $126.8T in year five). Money was
conserved. More goods now touch the ceiling, 11.7 on average against 7.0,
because it is lower. One run on one save.

### Births, deaths and state food sales (12 November)

Population changes once a year (`demography.rs`). Each settlement grows by its
country's births minus deaths, rounded to whole residents:

- Births fall from about 33 to 10 per thousand as health rises from 0.30 to
  0.88.
- Deaths fall from about 19 to 7 per thousand over the same range.
- Hunger adds deaths. Households can go without up to 10% of the year's food
  need by eating less; each further point of shortfall adds about 0.11 deaths
  per thousand.

Nobody migrates, and no money or goods move. More residents need more
necessities and staff more services.

Measuring hunger found a deadlock in rich countries. Cascadia's state
stockpile held 4,578 bread while its people bought none:

- Households shop only from market stock, so they could not reach it.
- Its bakeries counted the stockpile as bread on hand and stood idle.
- Idle bakeries are counted as tomorrow's supply, so bread imports were cut.

AI governments now sell food from their stockpile to households once the shops
are empty, at the market price, with the money going to the treasury. Over 30
days unbought food fell from 74% to 10% in Iberonne. Eastasia still misses
about 10% because bread does not reach many of its provinces.

On the day-16,778 save over five years, world population rose 0.4% in the
first year, then slipped to 655,024 residents from 657,060, as hunger in
Eastasia and a few others offset births. Real value added averaged $122.3T a
year against $121.6T ($126.8T against $124.3T in year five). Money was
conserved. Without the grace band, population fell 3% in five years and output
to $119.3T. One run on one save.

### Government bonds (12 November)

Treasuries can borrow their own households' spare savings (`debt.rs`). A bond
is a claim, not money. Selling one moves Crowns from households to the treasury,
and coupons and repayment move them back, so `total_money` never changes. Saves
carry `World::bonds` and `Country::defaulted` only when they are used, so older
checkpoints keep their checksum.

- **Lenders.** Households lend at most half their savings above the cushion
  they already keep (30 days of income) and their purchase plans. Since
  13 November, households abroad lend what those at home will not (see "Wider
  links, retired mines and private credit").
- **Rate.** 3% a year, plus 1 point for every 10% of debt to national income
  (households' usual income × 360), plus 5 points for five years after a
  default, up to 25%. Each bond keeps the rate it was sold at, over a five-year
  term.
- **Service.** Each month the treasury pays coupons and repays matured bonds.
  The daily budget pays out only cash above next month's service, so debt
  service comes first. What the treasury cannot pay it borrows again. A
  government households will not lend to defaults. Every claim on it is
  halved and pushed back a term, and households will not lend to it for two
  years. No money moves in a default.
- **Player.** `Command::IssueBonds` and `Command::RepayBonds` work in steps of
  a month of national income, from Country › Budget.
- **AI.** Governments borrow only at war, up to 100% of national income and
  at most 8% a year. At peace they repay once idle industry has gone, or while
  debt is above 60% of income or dearer than 8% (13 November). An AI
  that also borrowed whenever 30% of its levels were idle for want of buyers
  cut five-year real output by 2.7%. It spent the borrowed money as transfers,
  which only handed households back their own savings. Early versions that
  defaulted when a coupon could not be paid from cash saw ten defaults at debts
  of 3–10% of income.

On the day-16,778 save over five years, real value added averaged $121.6T a
year against $122.1T without bonds, which is within run-to-run variation. The
world's debt was $1.2T, mostly Eastasia borrowing in its war, with one default
(Angola, at 3% of income). Money was conserved. Spending borrowed money on goods is not modelled
yet; lending abroad and private loans came later (13 November). One run on one save.

### Arms reach the market (12 November)

Arms were made by almost nobody because nobody visibly wanted them. Governments
bought equipment only as one-off purchases of stock that already existed; when
none existed the want vanished, so war goods sat at their price floor (a
quarter of normal), every arms works but ammunition lost money on each batch
(a tank sold for 543 and used a 689 sensor) and AI investment, which builds only
profitable plants, never built any. Two changes, no new rule for production:

- AI armies' equipment, rifles, ammunition and diesel that cannot be bought off
  the shelf become standing import orders into the state stockpile
  (`order_for_army`). What is owed counts as world demand, so prices rise until
  works pay and the existing investment rules build them. Orders are capped at
  the procurement budget and never stack: what is already owed or sailing counts.
- The procurement budget buys the most strength per crown first. It was spent
  down the equipment list in a fixed order, and military trucks, priced at about
  4,100 (seven tanks), took all of it, so no tank was ever wanted.

Measured on the day-17,620 save over a year: ammunition rose from 26 to about
200–290 and its output from about 630 to over 1,500 a day; Eastasia went from
12 tanks, 27 guns and 20% readiness to about 930 tanks, 930 guns, 930 armoured
cars, 460 drones and 80% readiness, and its attack strength from 1.36M to 7.2M;
the next armies stood at 1.8–2.9M. Goods almost nobody can make (warships,
jets, missiles) climbed to their ceiling of ten times normal, which is the
intended signal but not yet new supply: jet and missile works remain locked by
industrial progression for most countries. Total money is unchanged. One run
on one save.

### War and save state fixes (12 November)

From two read-only audits of implicit state machines:
- A war is no longer skipped for a day when an earlier war ends by surrender or
  conquest (`end_wars` moves the daily loop back by the wars removed before it).
- Outside war no country keeps a fallen or foreign capital: `settle_capitals`
  clears both, and the next war fixes a seat from the largest town. A stale mark
  had let the player open several battles at once after a peace.
- `AutoFight::active` is the one expiry test for battles, war-tick wear and the
  war room. An arsenal wears only while a live order has a battle in that war;
  before, an expired order, or a war with no battle, wore it every war tick. On
  the day-17,620 save the player's army after 90 days is 490 divisions, not 183.
- Sieges are derived only from open won battles. `War::siege` is retired, never
  set, and cleared on load; a stored siege had outlived a called-off battle and
  blocked a province's trade until the war ended.
- The layout sidecar is written before its world, both through unique
  temporaries, so an interrupted save leaves a `previous` sidecar that pairs
  with the world on disk.
- A factory cannot be upgraded while a new building of the same kind is under
  construction in that province: the line would take the level number promised
  to the new building, and their stores and freight would swap when it opened.

Still open from those audits: a downgrade closes the newest building rather
than the inspected one, demolished levels keep their annex mapping, a Last
Stand protects within one war only, and the build tool's state is five loose
fields.

### Surrender and supplied AI armies (12 November)

An AI government whose capital an enemy at war with it has held for
`SURRENDER_DAYS` (30) surrenders: every province it still holds passes to that
enemy and its wars end. Its provinces count as besieged meanwhile, so cargo under
way lands and provinces with freight change hands over the next days rather than
being forced. Retaking the capital within the 30 days cancels it. The player never
surrenders; a fallen capital still halves their damage and they keep the Last
Stand. Before this, a 33-province country needed one battle of at least 80 days
per province, and after 90 days a new capital ended the penalty.

AI armies had sat at the 20% readiness floor: nothing bought the ammunition and
diesel for their monthly upkeep, so `supply` came up short and readiness fell.
An AI government now orders next month's upkeep, plus three war ticks of supplies
while at war, into its stockpile abroad (`stock_abroad`, several purchases up to
the daily import limit, paying only for what sellers supply). A partial delivery
moves readiness part of the way (half holds it steady), and a war tick's shortfall
lowers readiness in proportion instead of a fixed twentieth. AI governments also
spend their earned skill points on attack, defence, mobilisation and intelligence,
the least developed first, and never withdraw them; civil skills are left to the
player, so AI economies are unchanged. On the day-17,620 save over 90 days, peaceful
AIs such as Arabia and Anatolia doubled their readiness (they climb a tenth a month)
and every AI gained three or four levels in each military skill; Eastasia's attack
strength rose from 1.36M to 1.63M. Large armies at war stay short: Eastasia and
Hindustan at war ask about 850 t of ammunition a day against world output near
740 t, so their readiness stays low until ammunition industry grows. Heavy
equipment is limited the same way (36 tanks were made worldwide in 30 days).
