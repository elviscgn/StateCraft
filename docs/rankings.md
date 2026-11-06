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

Each row also shows the province count and the number of resources for which the
nation holds the largest deposits. Ties keep country order. A province that changes
hands takes its deposits and people with it.

Limits:
- **Population** starts from the calibration profiles (`docs/world-development.md`).
  One simulated resident stands for 10,000 people.
- **Resources** treats every resource equally. A small share of oil counts the same
  as a small share of fluorspar. Quantities follow `docs/resource-atlas.md`.
- **Exports** is one day's figure, and it is zero where international trade is off.

## Not yet tracked

The last tab lists statistics that are shown without a number, and what each needs.

- **GDP** needs national accounts. That means each producer's value added after the
  intermediate goods it uses, so that nothing is double-counted. Construction,
  depreciation and the services the economy does not model yet (freight, retail,
  public services) are needed too. This is roadmap step 3. Gross output, sales or
  treasury are not GDP, and none of them stands in for it.
- **GDP per capita** needs GDP. Starting populations are already calibrated. The
  proposed GDP targets size the starting economy (`docs/world-development.md`), but
  they are never written into the world as GDP.
- **Damage dealt** (in total and this week) needs combat. There are no forces or
  battles yet, and there is no weekly record of national events.

## Currency

All money is one shared currency, the Crown. See `docs/architecture.md`.
