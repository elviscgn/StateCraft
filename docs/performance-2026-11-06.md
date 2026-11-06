# UI retention and twenty-year Earth verification — 6 November 2026

Work performed on `main`, starting from a clean working tree. Industrialise was
not modified or executed. No economic rule, price, inventory, payment or AI
privilege was changed.

## Profile before changes

The new ignored `ui::label_stability::profile_daily_workspace` test measures thirty
successive Earth days per destination. Simulation stepping is outside the timer;
the timer includes panel publication and deferred ECS commands, but excludes UI
layout, text shaping, GPU rendering and presentation. Roots for the workspace,
tabs, summary, activity and catalogue are present, matching the old daily workload.
The test records surviving entity IDs as well as elapsed time.

The old workspace used `Game.revision` to destroy/recreate almost every panel and
also populated hidden summary/activity/catalogue roots. Provinces alone had a
limited retained-text path. A three-second macOS `sample` of the running campaign
also found freight BFS allocating a world-sized predecessor array and growing a
queue for each search. Dispatch reservation scans and weekly investment planning
remain other simulation costs.

Apple M1 / Metal, native development configuration. These short measurements ran
on an actively used machine with other work in progress; tail times vary.

| Destination | Before median / p95 ms | First retained run median / p95 ms | Live entities removed, before → retained |
|---|---:|---:|---:|
| Country | 1.274 / 1.831 | 1.136 / 1.503 | 23,467 → 0 |
| Economy / Today | 1.383 / 4.438 | 1.164 / 1.278 | 24,753 → 53 |
| Trade | 1.642 / 8.683 | 0.257 / 0.454 | 7,890 → 0 |
| Companies | 1.066 / 6.346 | 0.248 / 0.294 | 6,505 → 8 |
| Provinces | 0.448 / 1.065 | 0.123 / 0.168 | 4,890 → 0 |
| Rankings | 1.134 / 3.803 | 0.910 / 0.993 | 20,700 → 0 |

A repeat on the final build retained exactly the same entity-removal counts, but
Economy measured 1.247 / 3.268 ms and Provinces had a 30.033 ms outlier. This is
evidence of reduced publication work and entity churn, not a guaranteed frame-time
or FPS improvement. The 53 Economy and eight Companies removals are changing
content/commands, not wholesale daily replacement.

## Implementation and bounds

`retained_ui.rs` runs the existing panel builders in a reusable staging ECS World,
compares authored properties with the previous publication, and patches the live
tree. Unchanged text, fonts, images and layout receive no component writes. A
widget slot keeps its live entity until its kind or command changes. New/removed
list entries can still create/remove entities. Retained command targets preserve
focus across ordinary value changes; changing a command replaces its widget so
keyboard focus cannot silently transfer to a different command. A shared Activate
observer reads the live command and availability.

This is deliberately a migration adapter, not allocation-free binding: visible
panels still format strings and build staging entities. Its explicit component
vocabulary must grow if a panel starts authoring another component. Computed live
layout, focus, scrolling, hover and theme overrides are not copied from staging.
Hidden views are not regenerated; reopening them publishes the latest state.
Running economic publications are limited to four per second; navigation and
paused single-step commands publish immediately.

The visibility helper now accepts Bevy's `Mut<Node>` without eagerly dereferencing
it mutably. Previously even an unchanged visibility check marked layout changed.
Unchanged panel widths, navigation spacing, flag handles and button colours also
avoid repeated writes.

Freight BFS reuses transient buffers in `Simulation::scratch`, clearing only visited
warehouses. It preserves neighbour order, shortest-path tie breaking and the same
dispatch validation. Nothing is added to the saved World. A reference BFS test
compares reused searches across all source/destination pairs with sparse province
IDs, early exits, closed/full links, disconnected graphs and changed ownership.
The development profile now compiles `statecraft_sim` at optimization level 3 while
keeping the native application at level 1. Debug checks remain enabled.

## Completed twenty-year world run

Normal Earth, passive Zanzibar leadership, all other countries using their normal
AI, 7,300 daily ticks. There are 34 countries, 1,418 provinces and 657,060 aggregate
residents representing 6.5706 billion people. This is the normal starting campaign,
not the three-country fixture or an active-player strategy.

The original run, retained-UI/freight run and optimized-development-profile run
produced **byte-identical final checkpoints**:

- World checksum: `1d652925dde16ac8`.
- Checkpoint SHA-256: `ab03618a65be23b69d39a199cee2c5d2be0b4064f6821897ea6d2ad64bec578e`.
- Total money: **9,621,488 Crowns**, unchanged.
- Every year in the latter two runs: validate the save, reconcile each good's
  initial stock + production against stock/transit + recipe inputs + consumption
  + construction + spoilage, and check money conservation.
- At year ten: encode/decode and advance thirty days against an unsaved control;
  compare the full Worlds for equality.

The final run's headless daily wall times were median **32.854 ms**, p95
**107.535 ms**, maximum **350.329 ms**; the earlier level-1 run with reused freight
buffers measured 38.609 / 159.879 / 659.075 ms. Both ran with host contention, so
these are observations, not an isolated attribution to either change. Simulation
still runs serially on the native update thread: expensive individual days can
still cause hitches. This work does not establish sustained frame rate, minimum
FPS, energy efficiency, thermal stability or long-session native performance.

### Economic observations

Annual figures below are recorded goods-sector value added. They omit services
and construction and are not a complete national-accounts GDP. Real values use
constant base prices; nominal values use daily market prices. A year in the report
uses 365 ticks while rolling annual statistics use twelve 30-day snapshots.

| Year | World nominal goods GDP, Crowns/year | World real goods GDP, base Crowns/year |
|---|---:|---:|
| 1 | 141,204,100 | 52,977,871 |
| 6, real-output peak | 87,442,230 | 65,905,367 |
| 10 | 91,134,830 | 60,804,931 |
| 20 | 93,229,264 | 57,977,457 |

Real goods GDP ends 9.4% above year one but 12.0% below its year-six peak. Nominal
GDP falls much further than real output; changing prices matter to the comparison.
This is stagnation after early growth, not steady industrialisation.

| Country | Year-20 real goods GDP/year | Year-20 employed share of available workers | Installed industry levels | Year-20 skills |
|---|---:|---:|---:|---:|
| Zanzibar | 118,517 | 26% | 6 | 94% |
| Congo | 778,436 | 6% | 84 | 74% |
| Arabia | 1,469,916 | 14% | 125 | 87% |
| Eastasia | 8,084,303 | 7% | 1,776 | 69% |
| Rhenmark | 1,048,774 | 7% | 199 | 80% |

Employment shares are the final day's recorded employment, not yearly averages.
Zanzibar's skills improve while its passive installed industry remains at six
levels; skills alone do not buy materials or create profitable demand. Its flour
mill still reports a wheat shortage while other capacity is buffer-limited.
Eastasia has many plants reporting stocked working buffers, some missing inputs
and some unprofitable industries. Its real goods GDP falls from 16,809,840 in year
one to 8,084,303 in year twenty. Low utilization persists despite installed capital.

On day 7,300, **32 countries report unmet food demand**, totalling **2,575 t/day**.
Zanzibar reports none; Congo reports 68 t, Eastasia 475 t and Rhenmark 60 t.
Congo accumulates 19,394 tonne-days of unmet food in the final year. These are
modelled unmet purchases, not a separately modelled mortality statistic.

The final world has 548 international lanes, 1,687 companies (1,375 foreign-owned),
9,642 installed industry levels, 243 monthly snapshots and no active wars. Hindustan
holds the largest household balance, 2,255,134 Crowns (23.4% of world money). Financial
and goods conservation therefore coexist with concentrated savings, shortages and
low employment. No balances were adjusted to hide those outcomes.

### Why prices fall and many goods have no bids

The catalogue is broader than the model's actual buyers. Households have eight
food forms, basic clothing/LPG/tools and eleven discretionary spending shares.
After reserving thirty days of basket costs plus wages, they spend 1/30 of the
remaining cash per day. Each share is divided by the good's price with integer
rounding: a budget below one unit becomes **zero demand**, not a saved purchase
plan. Household money is aggregated nationally, not distributed into rich and
poor household cohorts. Computers exist in the household basket, but the run
records zero household computer consumption across twenty years.

Factory inputs and maintenance do create demand. Construction also consumes
machinery: advanced plants need machine tools; frontier plants need robots;
chemical plants need pipes, pumps and compressors. Later grid levels require
generators and transformers, and universities require computers. However,
`project_candidates` first requires `build_check` to succeed with materials already
in the destination warehouse. A potentially worthwhile project with missing
equipment never becomes a funded future equipment order. Routine warehouse
targets stock steel/tools, recipe inputs and upkeep, rather than the material
basket for an intended expansion. This can strand the equipment supply chain even
when there is investment money. The active example's scripted purchases bypass
that planning gap through ordinary paid Purchase commands; passive AI has no
equivalent general project procurement planner.

Freight capacity is abstract and is not backed by purchased locomotives, wagons
or ships. Electricity capacity likewise is not an installed generator/solar/wind
fleet with a corresponding fuel and replacement schedule. There are no separate
service businesses purchasing medical supplies or telecom fleets. Thus several
goods lack the operating buyers their names imply. Some other goods have valid
consumers in the rules but attract no actual purchases in this run.

The day-7,300 quote board has **zero submitted demand for 74 of 112 goods**. Across
the entire run, fifteen produced goods have zero recorded recipe-input use,
consumption or construction use: jet fuel, lubricants, industrial robots,
agricultural machinery, telecom equipment, computers, medical supplies,
transformers, generators, solar panels, wind turbines, railway tracks, locomotives,
freight wagons and cargo ships. Zero use in this run does not mean every one lacks
a possible sink in the code; robots and generators are examples with conditional
construction sinks that were never exercised.

The quote rule makes this visible quickly. Every day it compares submitted
warehouse-target bids with stock offered above targets and moves the quote by
roughly 5% times the relative imbalance, **at least one whole Crown**, within a
floor of `max(1, base / 4)` and ceiling of `base * 4`. This is global target-based
imbalance pricing, not a model of buyers' limit prices. In provincial campaigns,
reported bids are target gaps before the settlement cash check: they are not all
funded demand. Offers can also exist where no affordable, reachable buyer can take
them. Domestic demand can be subtracted on the assumption that idle domestic
production will meet it. Quotes do not distinguish these cases. One-Crown steps
are especially coarse at low prices.

At the final tick, steel has 20,109 t offered against 95 t bid, and tools have
8,136 t offered against 139 t bid; their quotes are 24 and 80 Crowns. Solar panels
have 32 t offered and zero bid; computers 148 t offered and zero bid. Bread instead
has 6,217 t bid against 5,702 t offered and costs 70 Crowns. This is neither a
universal price collapse nor evidence that realistic demand has been modelled.
The missing end buyers and procurement plans need real budgets, stock transfers
and physical use; raising prices or adding unbudgeted demand would hide the gap.

## Reproduction and local evidence

```sh
cargo test -p statecraft --locked profile_daily_workspace -- --ignored --nocapture
cargo run -p statecraft_sim --locked --example campaign -- 20 passive Zanzibar /tmp/statecraft-economy-review
cargo run -p statecraft_sim --locked --bin statecraft-headless -- --earth --days 365 --runs 2
cargo fmt --all --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
./scripts/bundle-macos.sh --debug
```

The headless runner's `--earth` mode selects the same normal passive Zanzibar
campaign and reports mean production, market/freight and remaining phase times.
The example now prints tick percentiles and the final checksum as well as yearly
country flows, and performs the conservation/continuation checks above.

Required workspace checks passed: **162 tests passed, zero failures, three ignored**
(including the explicitly run UI profiler; the campaign example above supplies the
twenty-year verification). Formatting and clippy with warnings denied passed.
Native rendering/inspection details are recorded in `verification.md`.

Local, git-ignored evidence is retained under
`artifacts/local/performance-2026-11-06/`: before/after/final UI logs, the CPU sample,
all three campaign logs and the final checkpoint in `economy/checkpoint.json`.
Launch that checkpoint with `--save-dir` pointing to its directory; native startup
remains paused. Do not confuse native play after loading with the recorded final
world used in this report.
