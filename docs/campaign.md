# Campaign layer

What turns the economy into a campaign you can play. All of it lives in
`statecraft_sim` (Bevy-free, integer, deterministic), runs at the same daily
command boundary for the player and AI, and moves money only between real
accounts. `cargo run -p statecraft_sim --example campaign -- 20` prints a headless
yearly report (about 30 s per year in a debug build).

## Money and markets

One currency, the Crown, is shared by every country, and the world total never
changes. A country gains or loses money only through payments abroad: trade,
foreign investment, profits sent home and aid. The rules below are what lets an
economy live with that: they come from an audit of twenty-year runs in which
Eastasia, Congo and Zanzibar collapsed (see "Economic audit" below).

| Rule | Where | What it does |
| --- | --- | --- |
| **Order book** | `plan_orders`, `produce` | Each day a country's open orders are the sum of every province's shortfall against its working target (stock and cargo on the way count), plus the world's unfilled import orders beyond the stock already offered. Producers fill them in turn, and each tonne made reduces what is left. A province also stops once it holds four days of its own output beyond twice its target, because output nobody collects stays at the plant. |
| **Domestic suppliers first** | `trade` | A country's import bids are reduced by what its own plants, idle only for want of orders, could make. |
| **Cheapest seller first** | `trade` | With one world price, buyers take sellers in order of unit labour cost (wage ÷ labour productivity), so cutting costs wins export orders. Equal costs rotate. |
| **Imports need earned cash** | `trade` | Firms pay for imports only from cash above five days of the payroll they run. A trade deficit therefore ends when that cash is gone, instead of emptying the country's money. |
| **Payroll credit** | `working_capital`, `produce` | Firms may overdraw up to five days of their installed payroll to pay wages, repaid first from sales. The overdraft is a negative firm balance matched by the deposits it paid out, so total money is unchanged. Firms in debt cannot import. A country that has lost its money abroad can still pay its farm workers and sell them food. |
| **Reserves follow running payroll** | `working_capital` | Firms keep five days of the payroll they actually run plus one day of idle capacity, topped up from household savings. |
| **National wage level** (5%–500% of base) | `labour_market`, monthly | Adjusts symmetrically, as a region of a currency union must. Falls a tenth when firms cannot pay crews they could hire. Falls a twentieth (a tenth below 30% employment) when fewer than 60% work and either an installed plant loses money at world prices, or plants wait for orders while money leaves the country and its unit labour cost is above the median. Rises a twentieth when a country with below-median costs earns an external surplus over the month, or when firms hold twice their reserve and labour is short or mostly employed. The floor is a real reservation wage: 5% of base plus up to 40 points with skills, scaled by consumer prices against base. Cutting wages for any unsold stock instead set off a race to the bottom: the median wage fell from 35% to 10% of base. |
| **State purchases** | `Command::Purchase`, `lanes.rs` | The treasury buys up to 500 t of a good abroad for one of its provinces, from the cheapest sellers holding stock above target over open lanes. The seller is paid the world price like any export, and no tariff applies. This is how a state imports capital goods; firms cannot afford them once their savings are gone. |
| **Unprofitable batches stop** | `produce` | A batch is skipped when its output at world prices is worth less than its wages and inputs. Firms keep no input buffers for such plants. |
| **Carrying costs** | `inventory_costs` | Stock above twice a warehouse's target costs one Crown a day per 20 t, paid to households as warehouse labour. Food spoils at 0.5% of the excess a day and grain 0.1%. Ore, steel and tools never decay. |
| **Capital maintenance** | `maintenance`, every 120 days | A tonne of tools per installed level. A level that is idle and unmaintained for a year is scrapped, state-owned first. |
| **Construction is labour** | `build_check` | A project's Crown price scales with the host's wage level; steel and tools are the physical materials. |

Households buy food as a necessity and tools as manufactures. Above base price
they spend the base cost of their basic manufactures and buy fewer. They keep a
cash buffer of thirty days of their basket and wage income and spend a thirtieth
of anything above it on manufactures each day. Retailers stock four days of what
households ask for beyond the basic need, which turns that demand into import
orders. Firms pay out realised profit daily, and cash beyond three times their
reserve at a thirtieth a day.

## Corruption as investment risk

Private projects must repay their cost within a year from the honest share of
their margin (institutions × margin), and they score the same way. Weak
institutions therefore deter domestic and foreign investment until governance
spending improves them. With this, Congo's real GDP after six years fell from
6.7M to 2.8M.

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
  today's margin on the batches that demand would actually take. Because the cost
  now follows local wages, the test no longer rules out projects in low-wage
  countries; Congo's private sector grew from 0 to about 250 levels.
- **Household savings**, weekly: savings above 10 Crowns per resident put 2% of
  the excess into the best project at home or abroad. Home projects need half the
  return. Going abroad needs 50% national skills, and the host must welcome
  foreign companies. Investors pay local construction wages and buy the host's
  materials at market price. Before, savings could only go abroad, so nearly every
  company was foreign.
- Project scores are computed once per weekly pass for every province
  (`project_candidates`), not once per investor.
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
from education spending (see `archive/world-development.md`).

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
- **Armies** are divisions, limited by money, rifles and ammunition rather than
  head-count:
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

`history::yearly_gdp` is nominal value added from goods production: output at
month prices less the recipe inputs it used, over the last twelve months.
`history::yearly_real_gdp` is the same at constant base prices, so it moves only
with quantities. Rankings › GDP sorts by real GDP. A test recomputes real GDP from
the batches each plant ran, to show intermediate goods are counted once. Services,
construction and public administration are not counted, so both understate rich
economies.

## History (`history.rs`)

Every 30 days the world records each country's tonnes produced and exported and its
output value, plus month-end prices (at most 600 months). The Markets intelligence
panel and the Rankings › Output tab read only these snapshots. Output value is gross
output, not GDP.

## Known limits

- Population is static.
- There is one world currency and the world's money is fixed. As real output
  grows, prices must fall; they settle at their floor of a quarter of base price,
  and wages carry the rest of the deflation (median wage 43% → 14% of base over
  twenty years).
- Prices are global, with no transport cost beyond lane capacity.
- With five goods, world demand for manufactures saturates. A fully industrialised
  Zanzibar's plants end up waiting for orders, and employment in rich countries is
  20–40% because most real jobs are in services the model lacks.
- A province holds at most 10 levels of each industry. A one-province country such
  as Zanzibar reaches that cap within about a decade, so further growth needs
  territory.
- Company profit is a share of national profit, not an individual balance sheet.
  Records still number about 5,000 after twenty years.
- War is abstract: there are no fronts, units on the map or naval combat. No AI war
  broke out in twenty years.
- AI does not yet change its tax, tariffs or service budgets.

## Economic audit (2026-11-06)

The diagnostic report is `campaign <years> [active|passive]`. It prints each
country's yearly money flows and why its plants stand idle.
`tests/economic_diagnostics.rs` holds controlled tests, one per mechanism.

| Symptom | Cause found | Fix |
| --- | --- | --- |
| World GDP halves in year 2 | Each province produced to the whole national target: a glut that floored every price | Order book |
| Eastasia's firms bankrupt by storage costs | The same glut | Order book; producers stop when output goes uncollected |
| Eastasian households cannot buy food | Firms sized cash reserves to idle capacity, and households topped them up daily | Reserves follow running payroll |
| Food imported while food works idle | Imports ordered after shopping pre-empted the next day's domestic orders | Domestic suppliers first |
| Deficits never adjust | Exports were shared out in rotation, so cutting costs won nothing, and the reservation wage was nominal | Cheapest seller first; real reservation wage; symmetric wages |
| Congo at 0% employment with hundreds of plants | Firms spent their payroll on imports and had no credit | Imports only from cash above payroll; payroll credit |
| Skills 71% → 12% (Eastasia) and 18% → 0% (Congo) | Funding counted in nominal Crowns during deflation | Staff at the national wage, training capacity, slow fade |
| Congo then rising 18% → 95% | Saturating curve at about 2 teachers per 1,000; corruption ignored by investors | Half-funding at 8 staff per 1,000; corruption as investment risk |
| Nearly every company foreign | Savings could only invest abroad | Savings invest at home first |
| Tool price spikes empty households | Basic manufactures bought at any price | Fewer bought above base price |
| Construction dearer as prices fell | Fixed Crown costs | Construction priced in local wages |
| A one-year payback looked restrictive | Costs were nominal, so cheap labour did not lower them | Construction now follows wages; the payback test applies to honest returns |

## Measured results (2026-11-06, debug build)

`campaign 20 passive` and `campaign 20 active` (scripted Zanzibar, below). Money
is conserved and the save validator passes at every year end. GDP is real value
added from goods at base prices.

| Country | Real GDP, year 1 | Year 6 | Year 10 | Year 20 | Skills, year 1 → 20 |
| --- | ---: | ---: | ---: | ---: | --- |
| World | 80.5M | 183M | 188M | 184M | |
| Eastasia | 17.0M | 33.0M | 34.8M | 35.8M | 71% → 67% |
| Rhenmark | 2.9M | 6.4M | 5.3M | 4.8M | 85% → 82% |
| Arabia | 1.6M | 4.2M | 5.0M | 4.8M | 71% → 82% |
| Congo | 0.58M | 2.7M | 2.3M | 6.3M | 21% → 66%, slowed by corruption |
| Zanzibar, passive | 48k | 27k | 25k | 26k | 25% → 10%; 4 levels |
| Zanzibar, active | 55k | 73k (year 5) | 96k | 88k | 25% → 90%; 38 levels |

Before this audit, Eastasia fell to 0.59M nominal by year 20, Congo's skills to
0%, and the scripted Zanzibar's firms could not pay wages by day 730.

**The active Zanzibar script** (`examples/campaign.rs`) uses only player commands:
- puts 60% of public spending into education and 25% into governance;
- sets a 30% sales tax, a 30-day spending pace and a 50% protective tariff;
- has the treasury import steel and tools for each project and inputs for waiting
  plants;
- builds the best-returning project and expands full lanes.

It runs steel works by year 3 and tool works by year 5, exporting steel and tools.
By year 10 it reaches the 10-level cap in its one province. After that, saturated
world demand for manufactures leaves its plants waiting for orders.
