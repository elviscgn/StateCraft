# Building inspectors and charts

The 7 November presentation pass uses one inspector vocabulary for every
construction building kind: illustrated header, status explanation, two-column
metric cards, labelled bars and recipe-good artwork. It is read-only and does not
change construction costs, production, power dispatch, storage or funding rules.

Factories show output, utilisation, power used against the full-speed requirement,
workers used against the full-speed requirement, provincial spare resources,
input stock/arrivals/days of coverage, output awaiting collection and freight use.
A low power-use fraction is not labelled a power shortage unless the actual saved
bottleneck is Power: a labour-starved factory can have plenty of grid headroom.
Requirements are also shown while placing a new building.

Other buildings have dedicated views rather than a generic capacity sentence:

- Coal/gas generation: rated building MW, provincial available/installed MW,
  grid load, shared warehouse fuel, incoming fuel and MW-day reserve coverage.
- Solar/wind and legacy grid generation: rated MW, provincial availability/load
  and the current fuel/transmission abstractions.
- Ports: added per-lane capacity, national sea-lane access/use and provincial
  warehouse cargo. Per-port traffic, berth queues and port electricity are not
  tracked, so national lane use is not presented as individual berth traffic.
- Schools/universities: building seats, provincial classroom coverage, national
  education allocation and skills. Budget allocation is derived from the recorded
  gross disbursement and education share, not all public-service spending. Seats
  are capacity, not attendance. Existing universities contribute in proportion to
  skills; the 40% threshold gates new construction.
- Industrial parks: serviced space, road/grid requirements and investor constraints.
- Road access: existing local delivery time, factory count and in-flight service
  loads. Inter-province corridor capacity remains separate.
- Selected roads/rails: active/planned status, daily capacity, dispatch use and
  congestion. Power drawings explicitly remain plans.

The inspector uses the existing retained UI publisher, preserving live entities,
scroll/focus and unchanged buttons when figures update. The header Close button
remains visible on opening a long inspector. Longer cargo lists still scroll.

Market charts now appear before purchase controls and have item artwork, clear
units, a lightly shaded observed interval and a quieter grid. Rankings charts use
item/category artwork and flag/globe legends. Financial chart values convert
Crowns to the same dollars as other panels; population remains real people and
item quantities remain tonnes. The default series is the player's country;
comparison chips still add the world, continents or other countries. Single
observations remain dots, and there is no fabricated factory history or smoothing
of the prices used by settlement.

# Verification

The workspace run completed with 228 passed, zero failed, four ignored. After
final chart unit/default and inspection-fixture refinements, native tests completed
with 68 passed and one ignored, including dollar/per-person chart conversion and
the existing retained-widget and paid-placement regressions. Formatting, diff
whitespace and clippy across all targets are clean. The debug macOS bundle was
built and signed.

Hidden native captures were inspected at 1440x900 for factories, coal generation,
ports, schools, universities, parks and access. Final grid/road/chart captures use
the `/tmp/statecraft-inspector-final-` prefix. Charts use an isolated copy of 65
recorded campaign months; only that copy's nation-selection flag was changed for
presentation. Factory/infrastructure captures use the authored isolated native
acceptance fixture. The real player save and live app were not modified or closed.
Renderer empty-mesh warnings remain; these short inspections establish no minimum
frame rate or long-session/thermal claim.
