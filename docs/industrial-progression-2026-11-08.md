# Industrial progression and country navigation — 8 November 2026

This replaces the opening food-chain recommendation in
[zanzibar-project-and-pacing.md](zanzibar-project-and-pacing.md). It is a first
industrial progression pass, not full Industrialise parity or a settled balance.
The reference was inspected read-only, including its government controls, technical
skills and compact toolbar. No reference files, saves or caches were changed.

## One country entry

The sidebar's **Your country** and the player's name in the top bar return to the
led nation's dashboard without moving the camera or changing economic authority.
Foreign inspection remains available through normal province selection.
Country contains Overview, Budget & education, Development, Production, Stockpiles
and Upgrades. The separate Technology and Skills sidebar destinations are removed;
Markets opens the price/purchase view directly. Company information remains in the
market workspace. The dashboard shows treasury, recent tax minus transfers,
production employment, power, borders, household conditions and measured goods GDP.

Workforce skills are the education stock, funded in Budget & education. Optional
national upgrades spend earned **upgrade points** on existing efficiency effects.
They do not substitute for education or production experience. The economic
meaning and saved allocation of existing upgrades have not changed.

The ground guide is off by default on every launch. It can be opened deliberately
from Economy → Today. Its proposed path is harbour → quarry/cement → tools → basic
machine-tool workshop, with schools/funding when 30% workforce skills are needed.
Each new works must be connected. The project reads actual production and does not
award stocks, cash, output or XP. Imported equipment is not local production.

## New construction requirements

All Earth provincial builds, including private and foreign investment, use the
same authoritative checks. Existing completed plants continue operating, and
already-funded construction keeps its remaining timer.

- Industrial facilities retain their 30% education requirement. The basic
  machine-tool workshop remains the route from ordinary steel/tools to machinery.
- Advanced facilities additionally need **180 active engineering production days**,
  an industrial park at the site, and installed provincial generation covering one
  new level's full recipe power requirement.
- Frontier facilities need **720 active engineering days**, **360 active electronics
  production days**, a local university, industrial park and generation. National
  workforce thresholds still apply; a foreign manager's skill allowance cannot
  bypass experience, park, university or power requirements.

Steel, tools, mechanical components, electric motors and machine tools qualify as
engineering. Wafers, circuit boards and power electronics qualify as electronics.
Each category earns at most one day per economic day with actual output, regardless
of levels, imported stocks or money. Counters are bounded and saved, with no income
or output multiplier. This is national practical experience, not a research tree,
individual qualifications or a semiconductor-specific technology model.

New-world inherited expertise follows existing advanced/frontier capital at world
creation. It is authored starting knowledge, not fabricated campaign production.
Older saves keep their checksum before stepping; historical months with output
provide only a conservative one-active-day lower bound per month, since monthly
records cannot prove thirty active days. The first new daily update starts exact
tracking. Existing factories are not demolished or charged again.

Construction retains the existing economic-day durations. Fast-forward can still
compress elapsed wall time; these checks deliberately do not impose a real-time
wait. Sustained human play is still needed to judge pacing and profitability.

## Physical local freight

New completed factories in the led nation, including basic workshops, receive saved
`requires_connection` depots. Provincial road access alone cannot dispatch their
inputs or output. Production reports a freight constraint until the factory is
connected to its province's port/warehouse through paid road/rail edges. The
inspector provides mouse buttons for either route tool and explains endpoints.

Existing completed depots and old saves retain their delivery service. This avoids
silently stranding old inventories and existing contracts. Other countries' normal
factory production still uses provincial pools; their workshops keep the existing
warehouse service because foreign nations do not author native ground routes; this is a bounded local rollout,
not a world of independently laid out factories. New factory construction is
rejected at the depot limit instead of escaping into automatic pooled production.

Road construction uses 2,000 t concrete and 1,000 t tools. Rail uses 4,000 t railway
tracks and 1,000 t tools; tracks now have a real construction buyer. Normal paid
contractor costs remain. New edges take 4–30 economic days based on drawn length
and mode; old routes retain one-day timing. Cargo arrival is the sum of saved edge
durations. Visible trucks/trains follow those same legs and freeze when paused.
The route editor rejects corridors through unrelated facilities or town buildings,
and buildings cannot be placed on commissioned tracks/roads. Endpoint snapping is
more precise and uses the same exact land check as paid commissioning. Explicit
Undo last point, Cancel drawing and Build connection buttons avoid shortcut-only
editing. Connected workshops cannot be relocated away from their saved terminals.

Ports have stable, separate terminal ordinals: a second port can be connected at
its own position, including on another island of the same province. Production and
dispatch accept a path to any active port/warehouse; closed ports stop new contracts
while already contracted cargo still arrives. Port terminals still draw on the
province's single shared warehouse inventory. Independent per-port stocks and
visible inter-island/international ships are not implemented by this change.

The bounded pool shows up to 64 actual cargo journeys, grouping goods on the same
saved departure/path into one marker; markers are not purchased
vehicle fleets. Signalling, fuel, locomotives/wagons as fleet capital, arbitrary
crossing junctions, cross-province drawn routes and power-line connectivity remain
unimplemented. Inter-province and international freight retain their existing paid
capacity abstractions. There is no assertion of full transport parity.

## Material availability

State purchases and the UI now share one read-only, executable quote calculation.
It visits all eligible supplier warehouses, sharing each lane's remaining capacity
and the buyer's money. Regular surplus is bought at spot first. Manual orders can
then bid twice spot for a working buffer, retaining the supplier's next-day needs
(one fifth of its five-day target, rounded up). This fixed premium is an explicit
initial rule, not a negotiated auction or a local price model. The amount and price
are displayed, charged to the treasury and paid to the real seller with normal tax.
Automatic firm trade retains its existing matching rules.

The supplier section distinguishes worldwide market stock from reachable stock,
names actual foreign holders, shows policy/lane restrictions, and offers the normal
paid Open lane action where no route exists. Cash, storage, shipping room, war and
actual stock still constrain orders. A higher price cannot deliver a nonexistent
item, buy protected state reserves or create a carrier route. There is no unlimited
external market or fabricated seller.

New campaigns first allocate a minimum specialist base before household chains
consume all remaining industrial labour; positive specialist weights no longer
round below one plant. Placement still requires real available crews, suitable
resources and the profile's sophistication. The audited world has installed
producers for 117 of 119 goods (nuclear fuel and air-defence systems remain absent),
including maintenance supplies, generators, robots, locomotives and wagons. This
does not guarantee that a supplier remains profitable or reachable in play.

New campaigns' developed producers begin with a finite two-day finished-goods
buffer, alongside their existing input buffers. This is authored opening inventory
from installed capacity, counted in the initial conservation baseline, not recurring
AI grants or recorded production. Existing saves receive no extra stock. This does
not guarantee every catalogue item is globally produced or continuously available.

## Verification

Focused checks exercise blocked high-skill/cash-only fab builds, each capability
requirement, actual daily learning and deterministic continuation, paid premium
purchases and protected next-day stocks, a newly completed disconnected workshop,
paid connection and subsequent production, and a normal Zanzibar industrial
harbour funded and supplied without a food-chain directive. They reconcile total
money and goods including cargo. Native checks cover the home action, default-off
guide, existing selection/camera behavior and purchase-scroll retention.

Final build, visual inspection and workspace-check results are recorded below when
complete. No short capture or test establishes long-session balance, minimum FPS,
power use or thermal stability.

### Native visual cleanup

Committed rails use the embedded CC0 Kenney Train Kit rail mesh, with its original
node offset compensated and each tile pitched to the terrain. At most 2,048 rail
tiles are drawn before the bounded procedural fallback. A spatial clearance mask
removes natural vegetation and affected park/garden trees along built roads/rails,
loading aprons, completed facilities and construction sites, including loaded
layouts. This changes scenery only; clearing never grants timber or money.
Generated construction sites use spatial clearance too. The port loading shed
stays at the saved terminal and connects to the shore yard by an apron.

Cargo presentation follows one real journey per active connection, retaining it
until arrival so continuous traffic moves rather than appearing stationary.
Static site geometry rebuilds on layout changes and completion, not every day.
Construction markers are low footings rather than tall yellow frames. These are
visual corrections, not fleet purchase, signalling or a measured performance claim.

The complete workspace run passed 246 tests with four ignored. The subsequent
native visual checks passed 74 tests with one ignored. Formatting and strict
clippy passed for the visual cleanup; the final rail-origin correction also passed
all 74 native tests. Native captures and fixture saves remain isolated from play.

### Railway endpoint clarity (8 November, evening)

The road/rail drawing tool displays ground-anchored blue dots and thin halos at eligible completed player
factories, ports, and the town warehouse where no port exists. Marker enumeration
and endpoint snapping share the same terminal list; unfinished buildings are
excluded. The pointer preview snaps to those same terminals. Click the first dot,
add intermediate points over clear ground, finish at another dot, and click Build
connection. Dots are drawing aids, not new inventory holders or free connections.
Rail mesh width and height are halved, with matching narrower ballast, sleepers
and fallback rails. Draft ballast keeps its natural colour instead of a solid
yellow ribbon. Route costs, travel times and existing saved geometry are unchanged.

Verification: the evening workspace run passed 252 tests with 4 ignored and zero failures. Formatting and strict all-target clippy passed. The signed debug bundle was rendered with an isolated rail fixture; ground-anchored markers and the narrower rails were visually inspected. The live campaign was not modified.

### Coastline validation and bend clicks

The East Africa offline coastal mask is now owned by `statecraft_sim::coastline`
and read by both native coastal drawing and paid freight-route validation. This
fixes dry Zanzibar cells being rejected against the older, coarser province
polygon. Outside the existing coastal window, polygon validation is retained.
The regression exercises detailed dry cells outside the old polygon and water
cells inside it; water remains rejected. No saved stocks, money or routes change.
Route drawing now treats quick successive clicks as bend points too; commissioning
uses the explicit Build connection button rather than double-clicking the map.
The bundle script accepts STATECRAFT_BUNDLE_DIR for isolated debug packaging while
another task prepares the normal release bundle.

Validation: the completed workspace run passed 254 tests, with 5 ignored and zero failures. Formatting and strict all-target clippy passed. The isolated signed debug bundle at `dist/railway-check/StateCraft.app` was visually inspected through a hidden capture; normal release packaging and live saves were left untouched.

### Capital-island start

New Zanzibar worlds start with one authored port in the capital province. Native
initial placement confines starter facilities, including the harbour, to the
capital town's island and searches that island for a valid quay. Other islands
receive no initial facility placements; player construction remains unrestricted
by this starter placement rule. Existing campaigns receive no added port and their
saved facilities are retained. The opening construction kit is retained for early
expansion, counted in the normal initial inventory baseline. The optional project
recognizes the existing harbour and starts with construction materials instead.

### Cash route contracts and World island fills (9 November)

At the player's request, new local road/rail connections now require only the
quoted cash payment. They do not check or consume warehouse/state construction
goods. Treasury pays the same real domestic contractor account; no goods or money
are created. Geometry, ownership, endpoint, capacity, travel-time and affordability
checks remain. Factory construction requirements are unchanged. The Build
connection button shows the contract price. Railway tracks currently have no
modelled end buyer after this change; the explicit catalogue coverage test records
that limit rather than pretending route contracts consume physical stock.
Earth ruleset 9 accepts ruleset 8 and earlier saves without refunding old material
spending, changing saved routes or altering the loaded world's initial checksum.

World province fills and selection outlines for provinces covered by the detailed
East Africa coastal mask now use its cells/edges instead of overlaying the coarse
source polygons. This removes the triangular island tint and duplicate coarse
outline shown over Zanzibar/Pemba. A mesh regression checks that every triangle's
centre belongs to the correct dry coastal cell. World/save geography is unchanged.

Verification: 260 workspace tests passed, zero failed, five ignored. Formatting
and strict all-target clippy passed. The final border correction also passed all
10 focused Earth renderer tests. The signed normal debug app bundle was built;
a hidden isolated World capture verified the island tint and outlines follow the
coast without the coarse triangular overlay. The live campaign was untouched.

### Closed factory presentation (9 November)

A factory whose installed capacity has been scrapped/closed no longer keeps its
active building model in the native scene. It appears as a muted former-site ring;
its inspector says Closed works and drawing from it explains why no terminal is
available. The renderer watches closed-site identity as well as layout/completion,
so a closure refreshes the model without a reload. Active completed works retain
their blue dots; unfinished or closed works do not receive invented terminals.
This changes presentation only, without restoring capacity, granting cash/goods,
changing maintenance or removing saved routes and site identities.

Closed-site verification: 262 workspace tests passed, 0 failed, 5 ignored. Formatting and strict clippy passed. The signed normal debug bundle and a hidden capture of an isolated day-3603 save copy verified the former quarry appears as a grey site ring instead of an active model.
