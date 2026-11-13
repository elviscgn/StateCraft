# World rankings

The **Rankings** screen (rail group "World") compares every nation on figures the
simulation already keeps. `statecraft_sim::rankings` reads them from the world and
stores nothing, so opening it cannot change a campaign.

## What is ranked

| Tab | Figure | Source |
|---|---|---|
| Treasury | Government cash on hand, in Crowns | `Country.treasury` |
| Resources | Mean share of each resource's world deposits inside owned provinces | `World.deposits` by current province owner |
| Exports | Export receipts over the last completed day, in Crowns | `CountryReport.exports` |
| Population | People in owned cities, towns and countryside | `Settlement.population` × `World::people_per_resident` |
| Power | Installed generating capacity in owned provinces | `Province.energy` |
| Military | Army attack strength as battles count it, shown in divisions | `geopolitics::strength` |
| Industry | Installed factory levels in owned provinces, workshops included | `Province.industries` + `machine_tool_workshops` |

The Power, Military and Industry tabs share their own columns (Power, Military,
Factory levels and Treasury); the first four tabs keep theirs. GDP, Graphs and
Education are separate tabs built on monthly history.

Graphs › Treasury draws each government's treasury at every month's close
(`Snapshot.treasury`). Months recorded before that field existed have no value, so
the line starts from the first month closed on a build that records it.

Each row also shows the province count and the number of resources for which the
nation holds the largest deposits. Ties keep country order. A province that changes
hands takes its deposits and people with it.

Limits:
- **Population** starts from the calibration profiles (`docs/archive/world-development.md`).
  One simulated resident stands for 10,000 people.
- **Resources** treats every resource equally. A small share of oil counts the same
  as a small share of fluorspar. Quantities follow `docs/resource-atlas.md`.
- **Exports** is one day's figure, and it is zero where international trade is off.
- **Power** is installed capacity, not what is generated or used today.
- **Military** includes equipment only as far as an army has crews, and scales with
  readiness and workforce capacity. The player's arsenal counts rifles, not troops.
- **Industry** counts levels equally: a bakery level counts the same as a chip fab.

## Not yet tracked

The last tab lists statistics that are shown without a number, and what each needs.

- **GDP** needs national accounts. That means each producer's value added after the
  intermediate goods it uses, so that nothing is double-counted. Construction,
  depreciation and the services the economy does not model yet (freight, retail,
  public services) are needed too. This is roadmap step 3. Gross output, sales or
  treasury are not GDP, and none of them stands in for it.
- **GDP per capita** needs GDP. Starting populations are already calibrated. The
  proposed GDP targets size the starting economy (`docs/archive/world-development.md`), but
  they are never written into the world as GDP.
- **Damage dealt** (in total and this week) needs a running record per nation.
  Battles exist and each war records its losses, but damage dealt is not totalled.

## Storage costs

Firms pay one Crown a day per 20 units of stock held beyond twice their working
buffer (`Simulation::inventory_costs`). Yesterday's total is shown in Logistics and
Country → Stockpiles. It comes from firms' cash, not the treasury.

## Currency

All money is one shared currency, the Crown. See `docs/architecture.md`.
