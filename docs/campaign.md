# Campaign layer

What turns the economy into a campaign you can play. All of it lives in
`statecraft_sim` (Bevy-free, integer, deterministic), runs at the same daily
command boundary for the player and AI, and moves money only between real
accounts. `cargo run -p statecraft_sim --example campaign -- 20` prints a headless
yearly report (about 30 s per year in a debug build).

## Markets that clear

Three rules stop the economies collapsing over long campaigns:

| Rule | Where | Why |
| --- | --- | --- |
| **National wage level** (`Country::wage`, 5%–500% of base) | `economy::labour_market`, monthly | A tenth off when firms lack cash for crews they could hire, people are idle and enterprise cash is below its reserve. A tenth off when most people are idle because plants are **unprofitable** at world prices. A twentieth on when firms hold twice their reserve and labour is short or mostly employed. Idleness from full warehouses (`Demand`, `Storage`) never cuts wages, because lower pay would only cut household demand further. Wages never fall below a **reservation wage**: 5% of base (subsistence) plus up to 40 points with national skills, since trained workers have other options. Poor countries therefore offer cheap labour, while skilled economies keep higher pay and move toward high-value goods. Before this, a country with a trade deficit lost its money, could not pay a fixed 2-Crown wage and stopped for good. |
| **Unprofitable batches stop** (`Bottleneck::Unprofitable`) | `produce` | A batch is skipped when its output at world prices is worth less than its wages and inputs. High-wage countries leave basic goods to low-wage ones instead of flooding the market. |
| **Inventory carrying costs** | `inventory_costs`, Earth only | Stock above twice a warehouse's working buffer costs its owner's firms one Crown a day per 20 t, paid to households as warehouse labour. Food spoils at 0.5% of the excess a day and stored grain loses 0.1% (`Ledger::spoiled`, included in the goods identities). Ore, steel and tools never decay: their gluts clear through the cost of holding them, the price falling to its floor and unprofitable production stopping. |
| **Capital maintenance** | `maintenance`, every 120 days, Earth only | Every installed level needs 1 t of tools. Operating plants that miss it run on deferred maintenance. A level left idle and unmaintained for three rounds (a year) is scrapped, state-owned first. This creates replacement demand for tools, and it is how overcapacity leaves the economy. Province tool buffers include the next round. |

Firms pay out realised profit daily. Cash beyond three times their working reserve
that they neither need nor can invest profitably goes back to owners at a thirtieth
a day, instead of sitting idle while households cannot buy (`dividends`, Earth).

Households buy food as a fixed need and **tools as manufactures**: a basic need plus
discretionary spending. They keep a cash buffer of about thirty days of their basket
and wage income, and spend a thirtieth of anything above it each day
(`household_needs`). Richer households buy more manufactures and savings return to
firms, with no fixed multiple of need. World prices keep the original bounds of a
quarter to four times base.

## Policy (`policy.rs`)

Sales tax 5–40% (default 20%, the old rule), spending pace 20–240 days (default
60), import tariff 0–50% (paid by importers into their own treasury; trade pacts
exempt), welcome or close foreign companies, and one priority industry whose
private projects the treasury co-funds at 30%.

## Companies (`enterprise.rs`)

A country's firms still share one enterprise account. A `Company` records who paid
for installed levels; unowned levels are state-owned.

- **Domestic investment**, weekly: enterprise cash above twice the working reserve
  buys the most profitable project at home (margin × demand ÷ cost, with idle labour
  and power). Construction pay goes to households.
- **Payback test**: a private project must repay its cost within 365 days of
  today's margin on the batches that demand would actually take. Otherwise it is not
  built.
- **Foreign investment**, weekly: countries with at least 50% national skills and
  household savings above 10 Crowns per resident invest 2% of the excess abroad
  where it is welcome, labour is idle and the margin is good. They pay local
  construction wages and buy the host's materials at market price.
- **Profit**: each day a country's realised operating profit (sales and exports less
  imports, wages, tax and tariffs) is shared among the owners of its output by
  value and booked to each company for the month, losses included. At month end a
  foreign company sends home its net monthly profit. It is paid only from the host's
  enterprise cash above its working reserve, so repatriation cannot starve the
  host's firms. The rest stays for the national dividend. State
  demolition of privately owned works is refused.

## Technology

Steel works need 30% national skills and tool works 45%. Foreign companies need 10
points less, because they bring managers. Existing plants keep running. Skills come
from education spending (see `world-development.md`).

## Shipping lanes (`lanes.rs`)

Lanes are trade routes you pay for. Opening one costs 600 + 60 × sailing days in
Crowns plus 4 t steel. Expanding adds 22 t/day up to 440, for 300 + 20 × days plus
2 t steel. Sailing days come from the distance between country centres (within ±1
day of the authored lanes). AI countries with goods unsold or buyers unserved
expand their busiest full lane or open one to the best-matched partner.

## Diplomacy and war (`geopolitics.rs`)

- **Relations** run from −100 to +100. Lane partners start at +10. Each month they
  drift toward 0, then move by: +2 trade pact, +2 alliance, +1 open lane, −1 per 15%
  tariff against the partner, −3 sanctions, −5 war.
- **Acts**:
  - A trade pact needs +10 from an AI partner, and an alliance needs +50.
  - Sanctions stop trade and investment.
  - Aid moves treasury Crowns and adds up to +25.
- **Armies** are divisions, capped at one per 20 residents:
  - Raising one costs 250 Crowns, 3 t steel and 2 t tools.
  - Each division is paid 3 Crowns a day, and divisions the treasury cannot pay go
    home.
  - Every four divisions need 1 t of tools a month, or readiness falls.
  - Soldiers leave the labour force.
- **Strength** is divisions × readiness × plant capacity. Overseas it is capped at
  two divisions per tonne of lane capacity. Defenders get +25% and half of each
  ally's strength.
- **Fighting** happens every ten days:
  - Both sides take losses.
  - A side 20% stronger takes a bordering province (overseas, the least populous
    one).
  - A defender 50% stronger only retakes what it lost.
- **Sieges**: a province with cargo still moving is besieged. No new cargo moves to
  or from it, and it falls at a later battle.
- **Peace** keeps what was taken. An AI refuses peace while it is 30% stronger and
  the war is under 180 days old.
- **AI behaviour**: AI countries raise forces by posture and income, sign pacts at
  +30 and alliances at +70, and seek peace from losing or long wars. After the
  first year, militarised AI powers may attack a hostile (−50), much weaker
  neighbour across a land border. They never invade overseas.

## GDP

`history::yearly_gdp` is value added from goods production: output at month prices
less the recipe inputs it used, over the last twelve months. Services, construction
and public administration are not counted, so it understates rich economies.

## History (`history.rs`)

Every 30 days the world records each country's tonnes produced and exported and its
output value, plus month-end prices (at most 600 months). The Markets intelligence
panel and the Rankings › Output tab read only these snapshots. Output value is gross
output, not GDP.

## Known limits

- Population is static.
- There is one world currency. Wages are the only adjustment, so exchange rates and
  inflation are not modelled.
- Prices are global, with no transport cost beyond lane capacity.
- Company profit is a share of national profit, not an individual balance sheet.
- War is abstract: there are no fronts, units on the map or naval combat.
- AI does not yet change its tax, tariffs or service budgets.

## Measured results (2026-11-06, debug build)

`campaign 20 passive` (player Zanzibar idle). Money is conserved and the save
validator passes at every year end. GDP is value added from goods, yearly rate.

| Country | GDP, year 1 | Year 6 | Year 10 | Year 20 | Notes |
| --- | ---: | ---: | ---: | ---: | --- |
| World | 74.7M | 42.3M | 45.4M | 38.1M | Most of the fall is year 2, when prices drop from their starting levels to the glut floor. |
| Arabia | 1.47M | 1.48M | 1.51M | 1.51M | Stable; 51–59% employed; levels 86 → 117. |
| Rhenmark | 4.41M | 1.29M | 2.43M | 1.85M | Stable firms and households; levels 96 → 259, 171 of them private. |
| Eastasia | 24.3M | 8.9M | 9.3M | 0.59M | **Collapses between years 10 and 15**: firm cash goes to 0 and skills fall from 71% to 12%. Not yet diagnosed. |
| Congo | 165k | 120k | 8.6k | 46k | **Poverty trap**: firms have no cash, wages are at the reservation floor and skills decay to 0%. |
| Zanzibar (passive) | 36k | 35k | 19k | 17k | Stagnant: 8 levels, skills 32% → 3%. |

A scripted "active" Zanzibar did no better over six years. Its treasury spending
left as import payments, and by day 730 its firms could not pay wages.

Open problems, in order:

1. Under one shared currency, a trade deficit drains a country's money with no
   adjustment.
2. Service funding scales with money per resident, so skills decay in poor
   countries.
3. The Eastasia collapse after year 10.
4. Company records fragment into thousands of small entries.
5. No AI war broke out in twenty years.
