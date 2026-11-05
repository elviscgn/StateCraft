# Provincial freight experiment

**Current native extension:** see [Playable provincial industrial chain](provincial-playable-slice.md) for the opt-in native scenario, corridor controls, ruleset 4 and verification. The sections below record the prerequisites and earlier experiments.

In the restricted campaign integration, national production targets are shared
across a country's warehouses. They count local stock, in-transit cargo and staged
output, while each province still respects its own warehouse capacity. The target
remains a national approximation rather than a model of local demand.

`statecraft_sim::provincial_freight` began as an isolated opt-in model. It is also
used by the restricted, opt-in campaign integration described below. The default
game UI and campaign continue to use national stocks; this is not a full local
logistics or production-control implementation.

Each experimental warehouse is authoritative for its local inventory. A validated
same-owner dispatch removes stock immediately and reserves destination capacity per
good. A direct bidirectional link has one shared per-day capacity across all goods;
cargo arrives after an integer number of days in dispatch order. Orders are accepted
in the deterministic order submitted, with no automatic route finding or fairness
scheduler. Local consumption can only use stock already delivered and is an explicitly
external sink; callers must account for it. The `FreightWorld` model itself has no
production, price, money, freight fee, carrier or economic sale. The separate
production wrapper described below adds a limited production experiment.

The isolated JSON checkpoint has its own version, size limit and strict validation;
it is not a campaign save and does not migrate or import campaign inventories. In
this experiment ownership is fixed: there is no ownership-changing operation, and
checkpoint validation rejects cargo whose owner differs from either endpoint. A future
campaign integration must define conquest, in-flight obligations, international and
construction bridges, funded labour, and migration before enabling them. It must move
rather than copy existing campaign stock and account for both inventories and transit.

Tests cover delayed local access, disconnection, route capacity, reservations,
stock-plus-transit conservation, invalid states and exact checkpoint continuation.
They do not establish performance at full-world scale, geographic route realism, or
campaign integration.

## Local production vertical slice

`provincial_production::ProductionWorld` is another isolated checkpoint, wrapping
one experimental freight world; it does not change or import campaign inventories.
An opt-in site transforms warehouse inputs using the existing FoodWorks, SteelWorks
or ToolWorks recipe. Finite scenario-provided worker and energy budgets, batch
capacity, on-hand inputs, output storage and inbound reservations bound each site.
A site runs at most once per day, and at most one site exists in each province;
outputs therefore cannot feed another site locally in the same production phase.
Cross-province inputs must be dispatched and arrive physically before use. Recipe
transformations must be reconciled per good, not by summing unlike tonnes.

The worker and energy budgets are fixed external assumptions, not population or
generation. An optional funded mode limits batches by the owner's enterprise cash
and pays wages to its household account using the campaign's wage rate. Input-starved
or insolvent facilities pay no wages; internal dispatch does not charge freight.
Opening balances are isolated scenario inputs, not imported campaign accounts.
The original unfunded mode and checkpoints remain supported. Neither mode models
sales, taxes, household purchases, construction or GDP. Dispatch remains an ownership-preserving
internal transfer. Default campaign production still uses national pooling; no live save
migration or integration is claimed for that wrapper. Its separate versioned checkpoint validates
both the wrapped freight world and site owners, operating limits and daily markers.

## Campaign inventory allocation prerequisite

`inventory_migration::validate_allocation` checks a proposed partition of the
current campaign's national stock into owned provincial warehouses. It first
validates the campaign, rejects duplicate or foreign provinces, invalid capacities,
and allocations that do not exactly reconcile each country's stock per good.
It rejects all outstanding international cargo because contracts currently name
countries rather than provincial destinations. A future migration must define
arrival and reservation policy before lifting this restriction.

This is a read-only feasibility check, not an applied migration or a second stock
authority. It changes neither save data nor campaign behavior. Any later migration
must revalidate its plan against the world it actually changes and atomically move,
not copy, each stock unit while updating all production, household, construction
and trade consumers to use the same local authority. Ownership changes, route
construction, labour payments and live save migration remain unresolved.

## Interactive command-line demonstration

Run `cargo run --locked -p statecraft_sim --bin provincial-demo`. This is a
separate terminal demonstration; it never reads or writes campaign saves or
changes the playable campaign. Its scripted starting stock and accounts are
scenario inputs, and worker and power budgets remain fixed assumptions.

Enter `produce`, `dispatch 2`, `save`, `day`, `produce`, `day`, `produce`,
then `status`. The toolworks begins without steel, cargo takes two days,
and production on arrival pays wages from the enterprise account. `status`
shows warehouse stocks, cargo, link usage, and both accounts. `dispatch` is
bounded by actual stock, shared daily link capacity, and destination space.
`save` and `load` encode and restore a validated checkpoint **in memory only**;
it disappears on exit. `help` lists commands and `quit` exits. This is not a
campaign integration, a transport market, or a full construction game.

## Opt-in campaign production integration

`inventory_migration::activate_local_freight` can explicitly switch an eligible
**day-zero** campaign into a restricted local-logistics scenario. It requires a
complete, exactly reconciled allocation for every province, no international
cargo and no construction in progress. Activation validates the entire plan
before moving national stock into the provincial warehouses; national stocks
are then zero. `Simulation::dispatch_local` uses the same-owner, bounded freight
command and actual saved warehouse stocks. The ordinary campaign production
phase reads and consumes its province's inputs, reserves inbound and staged
output space, pays the existing campaign wages from enterprise to household
accounts, and publishes local output after the production phase. Freight arrives
before production on its scheduled day. `World::total_goods` includes local
warehouses and cargo, and the existing campaign checkpoint validates them.

This is an opt-in simulation integration, **not a default campaign feature**. The isolated native slice now exposes local dispatch and paid construction; arbitrary live campaign migration is still unavailable. To prevent national
stock consumers from bypassing transport, international trade and AI construction
are disabled in this mode; trade commands and ownership changes are rejected.
Paid player construction consumes materials physically present at the selected
province's warehouse and transfers treasury cash to domestic contractors in the
enterprise account. Cargo in transit does not satisfy a construction quote. The
same validated command, five-day timer and construction ledger apply; no automatic
delivery or AI building is provided. Existing income transfers and working
capital rules remain active. Warehouses and ownership are fixed after activation,
and links are direct, scenario-provided and restricted to the freight model's
limits. No freight charge, import destination policy, automatic
routing or migration from an in-progress campaign is implemented. Legacy worlds
omit the optional field, retain their old format and continue using national pools.
Restricted local saves now use the distinct `foundation-local-freight-4` ruleset so
older versions reject them rather than silently dropping local stocks. The local
scenario stops advancing at day 10,000,000, the freight model's limit.

Households in this mode buy only food and tools physically in their own province.
National daily demand for each good is apportioned in proportion to provincial
population using cumulative integer rounding. Province traversal starts at a
different index each day, rotating priority for rounding and the country's one
shared household cash balance. Unmet local demand is not moved to another province
just because stock is available there; no household shipping occurs implicitly.
Food is bought before tools as in the national model. Receipts, sales tax, income,
and consumption ledger entries use the same aggregate country accounts; these
are not separate household budgets or local prices. Freight in transit cannot be
purchased. Empty provinces receive no demand.

The decoder accepts older `foundation-local-freight-1` and `foundation-local-freight-2`
saves and upgrades them on the next save to `foundation-local-freight-3`. On loading,
the new local household and construction rules apply; continuation therefore differs
from running the old binary. Older local rulesets could not contain construction jobs
and such checkpoints remain invalid.
National `foundation-1` saves and national household behavior are unchanged.
