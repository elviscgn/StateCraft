# Codebase audit: speed, memory and maintainability (12 November)

Measured on the player's day-17,620 Earth save (copy), headless
`statecraft-headless --load … --days 30` built with the dev profile (the rules
crate is compiled at opt-level 3), and a 12-second `sample` CPU profile of the
same run. One machine, short runs: these are not sustained, thermal or energy
measurements, and nothing here measures rendering or GPU time.

## Headline numbers

| Measure | Value |
| --- | --- |
| Simulated day, p50 / p95 / max | 106 ms / 148 ms / 314 ms (after the fix below) |
| Mean phases | production 29 ms, market and freight 58 ms, other 33 ms |
| Peak memory, one simulation | about 229 MB resident (headless) |
| Shipments in flight | 31,787 |
| Save size | about 37 MB of JSON |
| Code | simulation 19.5k lines, app 38.7k, tests 7.7k, 19 probe examples, 31 docs |
| Full workspace tests | about 10 minutes; `provincial_battles` alone 205 s |

A day runs on one core. The app moves days to a worker thread, so the frame does
not wait for them, but inside a day every rule runs in sequence.

## Where a day goes

Inclusive share of `Simulation::step` samples:

| Share | Function | Why it costs |
| --- | --- | --- |
| 31% | `trade_provinces` | For each pair it scans every warehouse twice (`max_by_key` over a filter) to find the seller's and buyer's hub, calling `besieged` on each. 24% of the day is those two scans. |
| 19% | `World::besieged` | Recomputed per call from the cut-off list, every war's siege and every battle, and since today the owner's surrender state. Called from trade, freight, lanes and stockpile code for the same provinces again and again. |
| 14% | `plant_freight::dispatch` (`find_path` 8%) | Path search per dispatch. |
| 12% | `World::province_incoming` | Scans all shipments, plant cargo and local cargo for one province and good. |
| 7% | `invest_ai` | Project candidates rebuilt per country (`project_candidates` allocates per province). |
| 5% → ~0 | `stock_abroad` | Today's AI upkeep orders asked `province_incoming` for every good, including the ~150 they did not need. Fixed in this audit: identical 30-day checksum, p95 174 → 148 ms. |

## Recommended fixes, by gain for effort

1. **Optimise the app code in the playable build.** `profile.dev` builds the
   `statecraft` crate (map, props, UI, camera) at opt-level 1; only dependencies
   and the rules crate get 3. Raising `[profile.dev.package.statecraft]` to 2 or
   3, or playing release bundles, costs build time only. Expected to matter for
   frame time; not measured here.
2. **A per-day besieged table.** Compute a `Vec<bool>` per province once after
   wars resolve (and when a capture changes it), and read it. Removes most of 19%.
   Must be invalidated wherever ownership, battles or surrender change mid-day.
3. **Hub warehouse per country, once per day** in `trade_provinces`, instead of
   two full scans per pair. Most of 24%.
4. **An incoming index** keyed by (province, good), maintained where shipments
   and cargo are created and land. Most of 12%. Every path that adds or removes
   cargo must update it, and a debug assertion should compare it with the scan.
5. **Stop deep-comparing the world on the frame.** `drive_simulation` clones the
   world twice per batch (`base` and `snapshot`) and compares it field by field
   with `==` when the batch returns (documented at 10–15 ms). A revision counter
   bumped by every command replaces the clone and the comparison.
6. **Rotate saves by renaming.** `save_atomic` loads (decodes) the previous
   37 MB save and re-encodes it to write `.previous.json`, every two minutes on
   the backup thread. Renaming the old file keeps the same guarantee if the old
   file is validated first, at a fraction of the cost.
7. **Parallel phases**, after 2–4: per-province production and per-country
   household, labour and AI decisions read shared state and write their own; run
   them across cores and merge in fixed order so results stay byte-identical.
   Trade, purchases and battles stay sequential. Worth measuring once the
   quadratic scans are gone, since they currently dominate.
8. **Path cache for plant freight** keyed by (from, to) and invalidated when
   links close (sieges, ownership).

Each speed change must keep the 30-day checksum on a fixed save identical; that
check (`statecraft-headless --load <copy> --days 30`) is quick and should run
before and after.

## Memory

One simulation is about 229 MB resident. While days run, the app holds the live
simulation on the worker, the copy shown on screen, and the comparison `base`:
roughly three worlds, so 0.5–0.7 GB from the simulation alone. Fix 5 removes one
copy. Rendering memory (meshes, textures from 293 MB of assets) was not measured
and may well be larger; measure it with the app before deciding.

## Maintainability

- **Very large files:** `ui.rs` 6,042 lines, `play.rs` 4,284, `economy.rs` 3,875,
  `runtime.rs` 2,989, `ground.rs` 2,893, `geopolitics.rs` 2,858.
- **Very long functions:** `runtime::apply_intents` 1,077 lines, `ui::setup` 793,
  `props::generate` 669, `ui::workspace` 542, `economy::produce` 477,
  `persistence::validate` 377, `economy::command` 375. (`goods::recipe_spec` is
  734 lines of data, which is fine.) Splitting `apply_intents` by intent family
  and `command` by command family would make both reviewable.
- **Repeated warehouse walking:** `supply`, `procure`, `launch_fleet`,
  `arm_abroad`/`stock_abroad` each walk the country's warehouses for reserve and
  stock with slightly different rules. One state-stock helper (take reserve, then
  buy from stock at world price) would remove five copies of money-and-goods code.
- **Six `too_many_arguments` systems** in `runtime.rs`; Bevy `SystemParam`
  bundles would name what they share.
- **Probes:** 19 examples, several one-off. Keep the reusable ones
  (`rivals-probe`, `army-supply-probe`, `layout-check`, `ores-probe`) and
  delete the rest once their findings are in docs.
- **Docs:** 31 files, many dated reports. An index in `docs/` naming the current
  ones would help.
- **Tests:** the slow binaries step full Earth days; the speed fixes above shorten
  them directly. `provincial_battles` could share one prepared war world.
- **Implicit state machines** (wars, battles, capitals, construction, the day
  worker) are covered by a separate read-only audit brief.

## Done the same day: four hot paths

Same save, same 30 days, identical checksum (`f1f41bc89e8db191`) after each step:

| Change | Day p50 | Day p95 |
| --- | --- | --- |
| Before (audit start) | 108.6 ms | 174.2 ms |
| Upkeep orders skip unneeded goods | 106.2 ms | 147.8 ms |
| Trade reads each country's unbesieged warehouses, listed once per trade pass | 71.1 ms | 112.1 ms |
| Domestic restocking checks each province's siege once, not per good and supplier | 62.3 ms | 111.5 ms |
| Plant dispatch keeps warehouse-bound cargo in its transit table instead of scanning every shipment | 53.3 ms | 92.1 ms |
| Plant route search: no search for terminals on no route; parent links instead of copied paths | 49.8 ms | 88.5 ms |

About 2.2 times faster at the median. Remaining at the top of the profile:
`invest_ai` (14%), plant freight `dispatch` and `warehouse_terminal` (route
checks repeated per good), `within_reach_of` and `reach_table` (geopolitics),
`depot_index` (a linear search over 767 depots). One machine, short runs.
