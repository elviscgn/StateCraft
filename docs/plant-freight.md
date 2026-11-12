> Updated progression, new-factory connections, route timing and navigation: see
> [8 November changes](industrial-progression-2026-11-08.md). Historical details below
> describe the earlier implementation.

# Plant stores and local freight

Earth ruleset `earth-provincial-5` gives each installed player factory a stable
province/industry/unit terminal, its own stock, batch count and bottleneck. Two car
plants in the same province can now run or wait independently. The native layout
maps stable visual IDs to these installed-level ordinals; economic stock is never
owned by a removable sidecar or Bevy entity. Missing sidecars rebuild the buildings
and recover each connected terminal from the authoritative routes.

Old campaigns load without moving or granting stock. A version-4 complex keeps
all its stock, incoming cargo and existing terminal in factory zero; the next day
creates empty stores for the other installed factories. Version-3 and earlier
saves likewise create empty stores. Other countries retain provincial warehouse
production; this remains a bounded player-country rollout, not independent world
company balance sheets. The saved depot limit is 4,096; capacity beyond that bounded rollout retains
pooled warehouse production rather than disappearing.

Recipes, finite deposits, wages, working capital, workforce/power allocation and
paid trade stay in the existing economy. Each factory automatically seeks five days
of full-capacity recipe inputs (capped at the shared storage budget), using its own
store and deliveries already reserved. Inputs and output share a 2,000-unit
physical store, and every incoming good reserves that space. Legacy stores that
exceed the combined limit retain their goods but cannot receive more until drained.
Missing buffers increase the provincial
working orders; actual imports still need enterprise money, a seller and trade
capacity. An unprofitable factory does not seek fresh input stock. The optional
public input order remains treasury-funded and is labelled accordingly.

Inputs leave the warehouse at departure. Production can use only the factory's
arrived inputs; finished output first enters its output store. Inputs for another
connected factory are dispatched first, then remaining output is collected for the
provincial warehouse, where households and international buyers can purchase it.
Goods in all stores and transit count exactly once in `World::total_goods`.
Arrivals reserve receiving capacity jointly with ordinary domestic/international
cargo. Wages and sales keep their existing real financial counterparties.
A factory may
produce into available storage without a same-day spot-market order; collection,
arrived inputs, wages, electricity, workforce, profitability and deposits still
limit it. Producing stock is not a sale or a grant of enterprise cash.

Existing road access provides automatic three-day delivery/collection, with daily
capacity at least 64 model units or the factory's full daily recipe input plus
output volume. It avoids disconnecting old saves. New roads and rails are paid
connections: start/end near completed plants or a port (town warehouse without a
port). Intermediate clicks shape the path; endpoints snap near terminals. Both
terminals must be in the same owned province and the drawn path must remain on
land. Each factory's terminal position stays fixed once connected.

Roads share 128 model units/day, rails 512, across all goods and both directions.
Each connection takes one economic day. A stable breadth-first search can chain
connections; terminals provide interchanges. A full physical path waits for the
next day's capacity, without bypassing congestion through legacy delivery. Where
no physical path exists, existing warehouse service remains available. Crossings
alone do not create junctions. Rail currently improves throughput, not travel time.
This is route capacity, not vehicle fleets, truck purchase/fuel costs, traffic lanes
or distance-calibrated travel. Visible trucks/trains represent actual cargo only;
a bounded pool displays at most 64 contracts, freezing with the economy when paused.

Road commissioning consumes 2,000 t concrete and 1,000 t tools; rail consumes
4,000 t steel and 1,000 t tools. The treasury pays contractors (enterprise account)
100 Crowns plus 10/30 per commenced 1,000 fixed map units of drawn length. This is
a bounded gameplay cost, not a surveyed engineering estimate. State stockpile
materials are used first, then market stock, with ledger entries. Commissioning
is immediate; there is not a second construction queue for local routes yet.
Power drawings remain plans and carry no electricity.

The simulation saves buffers, cargo, terminal paths and route use. The sidecar
remains presentation metadata: missing sidecars cannot delete economic routes.
Connected terminals cannot be freely moved. Conquest changes the route owner on
the next daily phase; contracted goods still arrive in their original province.
Closing industry does not erase its store: remaining stock is collected normally.

The plant inspector now uses society-adjusted batch capacity and shows electricity
used/required, provincial grid usage, workforce, active delivery service, connection
usage, next plant arrival, input coverage/full-rate needs, warehouse availability,
and output held/in delivery. It reports only the selected factory, with input buffer fill bars and shared storage reservations.

The dedicated visual inspectors and chart presentation are documented in
[building inspectors](building-inspectors.md).

# Price discovery

Earth formerly forced at least one Crown of daily movement. That could move a
cheap good by 50–100% in one economic day; fast play compounded it. Earth now keeps
saved fractional adjustment and an eight-day filtered order-pressure signal. Quotes
move at up to 3%/day before whole-Crown rounding under sustained one-sided orders
(0.5% until 2026-11-12: a market with no sellers took months to make idle works
profitable again; every blast furnace in the world stood idle at a crude iron price of 3.
10% cleared it faster but made car and crude iron quotes swing two- to three-fold).
Changes accumulate until a whole Crown is earned; opposite pressure cancels them.
Balanced orders within 5%, or no orders, clear the remainder and do not move quotes.
Base-price bounds remain one-quarter/four-times. Prototype pricing is unchanged.

Prices are still indivisible Crowns: cheap quotes can eventually make a large
percentage step. The change removes forced daily jumps; it does not provide
sub-Crown transaction prices, regional markets, fixed margins or guaranteed profit.
No presentation smoothing conceals the prices used for actual settlement.

# Verification

7 November 2026: `cargo test --workspace --locked` completed with 228 passed,
zero failed and four ignored. This includes independent identical-factory input
use, finite shared storage/reservations, paid route capacity, delayed arrivals,
goods/money conservation, exact continuation, version-4 complex migration and
old-save checksum compatibility. The corrected legacy-timer fixture was also
rerun separately after updating its prior-ruleset label. Formatting, diff whitespace
and `cargo clippy --workspace --all-targets --locked -- -D warnings` are clean.

The debug app was built and signed with `scripts/bundle-macos.sh --debug`.
Hidden native captures of the isolated Zanzibar factory fixture were inspected at
1440×900, including the inspector, road height and vehicle scale. Native paid-freight
acceptance completed successfully in a separate temporary campaign: transit survives
closure, new contracts are rejected atomically, reopening recovers delivery, and
save/load restores the exact world. The obsolete Congo starting-steelworks assumption
was removed; this smoke now checks paid freight, while factory construction and
production remain covered by the campaign and native placement tests.

Native inspection artifacts: `/tmp/statecraft-individual-inspector-final.png`,
`/tmp/statecraft-individual-earth.closed.png` and
`/tmp/statecraft-individual-earth.recovered.png`. Test logs use the
`/tmp/statecraft-individual-` prefix. The captures still log existing empty-mesh
renderer warnings. No minimum frame-rate, long-session, thermal or power-efficiency
guarantee follows from these checks. The player's running app and campaign save
were not closed or overwritten.
