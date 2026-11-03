# Industrialise → StateCraft: source audit

Audited 3 November 2026, Industrialise commit `374f2f1`. The original repository
was read only. Tests ran from an APFS copy in `/tmp/statecraft-industrialise-audit`,
including copied dependencies and JSON fixtures, using Node 24.21.0 and a separate
Vitest configuration (serial files, 60-second default timeout). Result: **268 tests,
265 passed, 2 failed, 1 skipped**. Both failures are in `fuelRecovery.test.ts`: all
nine plants recovering, and an isolated terminal stocking coal. These reproduce the
handoff's known baseline. This is unit validation, not a fresh browser playtest.

## What the source actually does

The current game has **10 goods**, not 104. StateCraft's larger catalogue is new
design work. `src/sim/content.ts` defines goods, recipes, facility costs, jobs,
electricity, storage, unlock thresholds, six regions and terrain formulas.
`types.ts::Game` owns one nation's population, treasury, policy and arrays of
facilities, networks and shipments. Facilities carry input/output inventory and
separate imported provenance. This is already independent of React/Babylon, but
the economic model and its data are overwhelmingly national singletons.

### Clock, simulation and concurrency

`engine.ts::tick` rejects anything except a 0.2-second step. It mutates caller-owned
state, avoiding a full clone per tick. Construction runs first, power updates at
roughly 1 Hz or on topology changes, then cargo arrivals, production, alerts,
sales/trade, world markets, finance and population. Dispatch, aggregation and
development run at 1 Hz; history/window resets at 30 seconds. The seed advances
deterministically. `simulate` clones once before running a batch.

`simulationClock.ts` separates wall-clock accrual from simulation work, caps normal
backlog and permits a bounded away-time backlog. `store.ts::startSimulation` pumps
a Web Worker at 100/250 ms publication cadence with bounded batches. Request IDs,
epochs, state revisions and time checks reject stale results after commands,
pause or load. `workerProtocol.ts` preserves facility identity and shares shipment
paths across snapshots. A second worker serializes routine saves. These are useful
lessons in ownership and publication, but object-identity patching and whole-game
structured clones are browser-specific costs to leave behind.

### Production and construction

`engine.ts::produce` computes rated output, then constrains it by workforce,
electricity, skill, crises, input ratios and shared storage. Inputs are physically
removed; inventory growth is not revenue. Value added subtracts intermediate input
value. Net recipe mass and full output stores matter. Bottleneck selection and
`supply.ts`/`advisor.ts` explain actual decisions, instead of merely showing low
efficiency. Construction charges a deposit and progress payments; queues retain
paid work and can pause. Capacity and visual growth are distinct. Production uses
floating-point tonnes and many string-indexed dictionaries; recipe, financial and
diagnostic work converge in a 2,435-line engine.

Carry forward bounded recipes, shared storage, paid construction and explicit
causes. Redesign execution into named phases with authoritative rules shared by
UI and AI. Stage outputs until the end of production so reordering facilities
cannot make a downstream factory consume today's newly created upstream output.
Keep capital purchases distinct from operating income and measured output.

### Logistics

`networks.ts::makeGraph` splits drawn road/rail/power polylines at intersections and
projects terminals onto nearby segments. Spatial geometry therefore determines
connectivity. `graphPath` uses stable heap-based Dijkstra; `planning.ts` uses bounded
A* and spatial bins for construction routes. `freightAccess.ts` caches physical
graphs and routes by topology revision; capacity changes have a separate revision.

`logistics.ts` builds a dispatch context once: occupied sections, in-flight amounts,
per-good incoming reservations, targets and capacities. Dispatch removes stock at
departure; `shipments` delivers only on arrival. Receiving storage is reserved
before departure. Road/rail slots limit concurrent journeys, and detours can avoid
full corridors. Warehouse forwarding represents a road-to-rail interchange, but
warehouse-to-warehouse circulation is deliberately prohibited. Imported provenance
prevents raw imports being sent straight back to export terminals.

Campaign regressions explain why these details exist: a national 16-departure cap
starved late buyers; tiny top-up trains exhausted slots; always choosing the nearest
supplier stranded distant full factories; national demand duplicated per depot
created unlimited demand. The present scheduler rotates order priority after a
successful departure and consolidates healthy buffers into useful loads.

Retain conservation, reservations, finite capacity, travel time, fair scheduling
and topology caching as requirements. Do not transplant geometry-derived string
graphs, copied paths on each vehicle, supplier heuristics, or the warehouse-loop
ban as universal world-scale rules. StateCraft needs a province/port graph first,
with local construction geometry translated into graph changes later. International
shipments must have a real seller, payer, route and destination reservation.

### Electricity

`powerPlan` still caches nearest-plant routes and connected generation groups.
**Current** `refreshPower` shares generation by connected component and treats
transmission as lossless and uncapped. Commercial lots receive `power = 1` and
independent supply. `powerCapacity.ts` retains line-capacity diagnostics, while
`consumerPowerProblem` explicitly says transmission is uncapped. Earlier handoff
sections describing line bottlenecks are historical, not current behavior.
Generator availability checks fuel, level, geography and crisis derating; fuel is
then consumed during production. The failing fuel tests warrant particular care
around a dead grid's ability to unload and deliver restart fuel.

Keep separate generation, demand, fuel and connectivity. Start StateCraft with an
explicit per-province daily energy budget; later add connected grid regions and
measured transmission constraints. Do not inherit independent free service power,
nearest-plant routing anomalies, or balance patches that refund past investments.
Power shortage should reduce physical production, not apply a national GDP penalty.

### People, employment, technology and services

`workforce.ts` shares a finite working population across facilities and commercial
jobs. Expanded capital raises staffing demand sublinearly; output has a 0.4 labour
elasticity and becomes zero with no workers. `engine.ts` also models income-linked
natural growth, education/skills and housing development. `society.ts` adds slowly
funded public-service quality, approval, elections, strikes and crises. Most of this
is one national labour/skills pool, rather than local populations and job markets.

`commerce.ts` has real access, labour and capacity checks, but also an explicit
five-service-jobs-per-manufacturing-job target, calibrated sector shares and a
0.45 service-income circulation term. Comments claiming services never create
their own demand predate that circulation term. National business demand helps
remote regions. Private site search, local streets and lot growth add considerable
simulation and renderer work.

Carry forward finite employment, gradual education, local access and inspectable
constraints. Redesign population as settlement/province cohorts, incomes, budgets
and consumption baskets. Migration must transfer people between countries, not
create unbounded workers from an external source. Reject prescribed sector/GDP/job
shares and income-derived disaster immunity; outcomes should follow funded demand,
capital, labour, actual infrastructure and resource access. Research and education
need separate models; a single skills threshold is not a technology tree.

### Trade, finance and the world

`trade.ts` defines six external markets with appetites, capacity, skills gates and
price multipliers. Allocation spreads finite cargo by remaining appetite, saturation
recovers over time, and quay capacity is shared across goods. Four rival exporters
hold formula-driven shares, with deterministic price campaigns and purchasable
deal levels. Demand grows exogenously with time and the world cycle. Rivals have no
workers, mines, budgets, stockpiles or freight. They cannot become StateCraft AI nations.

`finance` taxes services and realised industrial margins, charges public upkeep,
education, subsidies and interest, and automatically borrows to cover negative
cash. Production into inventory contributes to output; sales and tax are distinct.
Imported state inputs are paid on consumption; private firms and households are
described as paying their own bills without complete counterpart balance sheets.
`credit.ts` improves on crude debt/GDP gates using interest coverage, debt trajectory,
scars and rating hysteresis. `currency.ts` separates real output from exchange-rate
translation, uses sustained medians and models pegs/reserve pressure, but still
adjusts dollar export earnings with a currency multiplier. `wealth.ts` generates
seeded asset prices and a prescribed business-cycle sequence; `worldEvents.ts`
directly applies price shocks for events in economies that do not exist.

Retain real/nominal and stock/flow distinctions, finite demand, gradual price
response and credit hysteresis as design ideas. Build actual national ledgers,
household/enterprise/government accounts, budgets, offers and transport-constrained
trades. Avoid phantom counterparties, automatically unlimited deficit credit,
skill-gated global buyers, prescribed world cycles, rival-share targets and events
that directly dictate price outcomes. A drought should reduce a harvest; markets
should then discover the shortage. Defer currencies, bonds and speculative funds
until production and accounts reconcile.

### Rendering and performance

`World.tsx` builds a Babylon scene, subscribes to store revisions and maintains
separate visual cargo interpolation. `assets.ts` merges static model parts into
shared templates. `forest.ts`, `cityBatches.ts` and `freightBatches.ts` use spatial
thin-instance batches; `batching.ts` merges static geometry by cell, material and
picking metadata. `visualLevel.ts` caps cosmetic growth independently of capacity.
`FramePacing` separates viewing/input cadence, stops unchanged paused/hidden frames,
and retains timing phase. Shadow refresh and adaptive resolution have explicit
budgets. These are strong ideas to retain with Bevy's shared meshes, culling and
batching rather than translating Babylon calls.

The handoff records improvements from batching/caching but explicitly does **not**
claim a consistent minimum 60 FPS. Later worker measurements vary significantly
under host contention. `scripts/simulation-profile.mjs` instruments functions but
depends on a developer-specific Downloads path. Large save replay and renderer
measurements must be repeatable and reported separately. Rust alone will not solve
route-search complexity, excessive meshes, snapshot copying or native Retina fill
cost. No full world should instantiate local buildings/trees as simulation entities.

### Persistence, assets and tests

`persistence.ts` wraps version-2 state, accepts diagnostic checkpoints, validates
finite/ranged data, IDs, inventory, routes and collection sizes, and repairs optional
legacy fields. `saveSlots.ts` backs up overwritten slots in the same IndexedDB
transaction. `reloadRecovery.ts` and `store.ts` guard startup, HMR and unsaved reloads.
`history.ts` bounds recent/archive storage while preserving early samples and
extrema; `historyRecovery.ts` verifies campaign anchors before merging history.

Keep versioned envelopes, validation before replacing a live game, atomic writes,
previous-save recovery, deterministic continuation, bounded histories and actual
checkpoints. Do not import Industrialise saves or preserve its growing optional
field compatibility layer. Use StateCraft schema/content versions and validate
references, resource bounds and arithmetic limits. Rebuild derived caches after load.

`assets/source-archives.json` records Kenney industrial, commercial, train, nature,
suburban and car packs plus Poly Haven grass texture URLs, licences and SHA-256s.
Runtime GLBs are a small, reusable CC0 library; imported meshes should be inspected
for scale, axes, material counts and LOD before adoption. Fonts have SIL OFL licences
and separate manifests. Copy only selected assets with licences/provenance, not
archives, screenshots, generated browser bundles or the entire catalogue. The first
milestone uses original procedural geometry and embeds just the recorded DM Sans
font with its OFL licence and verified hash; no runtime asset downloads are needed.

The most valuable tests are behavioral: recipe/input bounds, inventory+transit
conservation, inbound storage reservation, shared demand/quay/workforce, starvation
fairness, disconnection, cold grid restart, paid construction, save continuation,
stale worker rejection and cached-versus-rebuilt equivalence. Real-campaign fixtures
are valuable diagnostics, not specifications for exact tonne amounts after a redesign.
Keep scenario tests and add metamorphic tests (same commands → same state; closing
a route cannot create stock/money). Abandon fixed map coordinates, DOM selectors,
browser persistence/HMR plumbing and assertions fixing arbitrary job/GDP shares.

## Migration decision

No TypeScript is mechanically translated. The useful inheritance is **rules,
regressions, diagnostic discipline and licensed assets**, not the singleton object,
browser store, monolithic engine or formula-driven outside world. Start with a small
multi-country vertical slice, explicitly name every abstraction, measure it, and
expand only when its physical and financial invariants hold. See
[`architecture.md`](architecture.md) for the resulting StateCraft design.
