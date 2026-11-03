# Provincial freight experiment

`statecraft_sim::provincial_freight` is an **isolated opt-in model**, not part of
`World`, the game UI, campaign production or international trade. It exercises the
accounting boundary needed before changing the live economy. Campaign stocks remain
national and campaign save format and behavior are unchanged. It is not a claim that
local logistics, paid construction or production control have been implemented.

Each experimental warehouse is authoritative for its local inventory. A validated
same-owner dispatch removes stock immediately and reserves destination capacity per
good. A direct bidirectional link has one shared per-day capacity across all goods;
cargo arrives after an integer number of days in dispatch order. Orders are accepted
in the deterministic order submitted, with no automatic route finding or fairness
scheduler. Local consumption can only use stock already delivered and is an explicitly
external sink; callers must account for it. There is no production, price, money,
freight fee, carrier or economic sale in this experiment.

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
