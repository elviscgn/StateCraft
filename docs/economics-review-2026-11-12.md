# Economics review (12 November 2026)

A read-only review of three player complaints: prices swing between floor and
ceiling, the money supply looks fixed, and world GDP flatlines. Rules were read on
`claude/train-snapback` at `ffcef21` ("Let AI arms demand reach the market"). No
source or save was changed.

**How it was measured.** A copy of the day-16,778 save
(`earth-checkpoint.backup.json`, ruleset `earth-provincial-12`) was loaded by a
small probe crate built outside the repository against `statecraft_sim`. The probe
reads the save's 559 monthly history snapshots, then runs the save forward 1,800
days (5 years) with no player commands, recording money, quotes at their bounds,
plant bottlenecks and value added each month. Two runs from the same save gave
identical results (money 264,049,199 Crowns at day 18,578 both times). This is
**one save and one deterministic run**: treat the numbers as an illustration of
mechanisms, not calibrated statistics.

## Summary

| Complaint | Main cause | Measured |
| --- | --- | --- |
| Prices pin at the floor or the ceiling | Quotes respond only to the *quantity* gap between bids and offers. Neither bids nor offers depend on price, and nothing pulls a quote toward cost, so a quote keeps moving until a bound stops it. Supply responds through plants that take 15–900 days to build, against about 100 days for a quote to cross from floor to ceiling. | 49 of 112 goods sat at the floor on every one of 1,800 days. Fuels and warships, jets and missiles sat at the ceiling for 600–1,700 days. 64–72 goods were at the floor at every month end. |
| Money looks fixed | Until recently it was. `issue_money` now adds a flat 2% a year of what each country holds, paid to its treasury. Payroll credit exists but nets to zero, and it was not in use. | Money +10.5% over 5 years, all of it issuance. Overdrafts were 0 at every month end. Issuance on this save is 18.0M Crowns, about 4 years' worth: for most of its 46 years the money stock was fixed. |
| GDP low and flat | Output is held back by orders and by blocked supply chains, not by capital. Population, recipes and household tastes never change, so nothing makes demand grow. | 49% of installed levels wait for orders, 24% wait for inputs and 12% lose money. Levels +7.9% in 5 years, real value added flat at 152–184M a month. Population is 6.57B in every snapshot. |

## 1. Why prices swing between the floor and the ceiling

### Mechanism

**Price discovery is a pure integrator with hard stops** (`crates/statecraft_sim/src/pricing.rs`):

- `pricing.rs:20-24` pressure = (demand − supply) / (demand + supply). This is a
  ratio of quantities and carries no information about cost or value.
- `pricing.rs:25` an eight-day filter smooths the pressure.
- `pricing.rs:49-51` the quote moves by up to 1/33 (≈3%) of
  `max(price, base)` a day, in proportion to the filtered pressure. It moves
  only while demand and supply differ, so the price *integrates* the imbalance.
- `pricing.rs:57` the quote is clamped to `base/4 … base × CEILING`, where
  `CEILING = 10` (`pricing.rs:5`).
- `pricing.rs:33-37` with no orders, or within a ±5% deadband, the quote does
  not move at all. A good with no buyers and no sellers keeps whatever quote it
  had when trading stopped.

At full pressure a quote climbs from the floor to normal in about 25 days, where
the pace is linear at 3% of base. From normal to ten times normal takes about 77
days of compounding at 3%. The filter adds about two weeks. A full traverse
therefore takes **roughly 100–120 days**, in either direction.

**The orders that drive pressure do not depend on price** (`economy.rs`, `trade`):

- `economy.rs:2439` a warehouse **bids** its shortfall against its working
  target: `target − (stock + incoming)`. The target comes from installed recipes
  and population, not from price. In the Earth campaign the bid is not even
  limited by cash. The prototype branch at `economy.rs:2523` is limited by cash.
- `economy.rs:2454` a warehouse **offers** all stock above target at any price.
- `economy.rs:2512` standing import orders, which now include AI army orders
  (`geopolitics.rs:1592`, `order_for_army`), add to demand. Each adds up to
  `IMPORT_DAILY` a day.

Because neither side changes with price, D(p) − S(p) has no zero crossing that
the quote could settle on. The quote can do only two things: drift until the
quantities happen to balance within 5%, or reach a bound. Price works on
quantities only indirectly, through:

- production (`economy.rs:1141-1170`): batches stop when output is worth less than
  materials, and are cut back in proportion when it is worth less than materials
  plus wages;
- household discretionary purchases (`households.rs:118-136`);
- investment, which is the slow channel.

Bids and offers are also *stock gaps*, not flows, so they are lumpy. A daily trace
of steel showed bids moving from 1,921 to 68,941 and offers from 28,452 to 502
within six days. Filtered pressure ran from −54% to +56% within one month.

**Supply responds far more slowly than quotes move.**

| Lever | Where | Effect |
| --- | --- | --- |
| Build time | `model.rs:60-70` | Basic 15 days, Industrial 120, Advanced 540, Frontier 900. Advanced plants take about 5 price traverses to build, frontier plants about 8. |
| One project per province | `economy.rs:3397`, `enterprise.rs:257` | A province with any construction under way is skipped. |
| Investment at spot prices | `enterprise.rs:60-70`, `enterprise.rs:105-160`, `economy.rs:3481-3510` | Investors score margin at today's quote with no expectation. They build at the ceiling and deliver into a glut: a cobweb. |
| Inputs must already exist | `enterprise.rs:120`, `economy.rs:3493-3502` | Private projects need 4 batches of every input in the same province's stock. AI projects need 4 batches available as surplus in reach. A plant whose inputs nobody makes in surplus is never built, so the input is never demanded and never built either. |
| AI sees only local shortages | `economy.rs:3484-3490` | The AI's shortage is the province's own working-target gap. World unfilled orders and other countries' import orders do not enter it. Private investors see world demand only at one eighth weight (`enterprise.rs:133`). |
| Industrial progression | `industrialisation.rs:101-141` | Advanced works need 180 days of engineering output. Frontier works need 720 engineering days, 360 electronics days and a university. On this save **only one country (Eastasia) may build any frontier industry**: aerospace alloys, semiconductors, avionics, jet engines, drones, fighter jets, missiles, air defence. |

**Quotes never reflect cost.** A downstream good can be quoted below the cost of
its inputs for years, because its quote sees only its own order gap. Margins per
batch on the loaded save (`enterprise::batch_margin`):

| Good | Quote (% of normal) | Its inputs | Margin per batch | Plants |
| --- | --- | --- | --- | --- |
| Sensors | 822 (115%) | Semiconductors at 2,768 (680%) | **−1,881** | 37 levels, all Unprofitable |
| Warships | 1,525 (24%) | 2 sensors, artillery, radios… | −1,131 | 2 levels, Unprofitable |
| Avionics | 4,667 (54%) | 2 sensors, computing modules (156%)… | −716 | Input-starved |
| Missiles | 4,654 (26%) | avionics… | −328 | Input-starved (avionics) |
| Steel | 12 (75%) | crude iron 16 (177%), coal 20 (1,000%) | −38 | 1,006 levels Input(Coal), 995 Input(Crude iron) |
| Crude iron | 16 (177%) | coal 20 (1,000%) | −5 | 1,131 levels Input(Coal) |

Sensors are an input to tanks, warships, fighter jets, drones, avionics and air
defence. With every sensor works losing money, the whole arms chain stops,
whatever the arms quotes do. That is the player's example: war goods sat at the
floor with idle plants, then reached the ceiling once orders appeared, because
almost nobody could make them.

### Measured on the save (5 years from day 16,778)

- 49 goods were at the floor on **all 1,800 days**: wheat, bread, tools, flour,
  clothing, cement, machine tools, most advanced capital goods and more. Each
  month end showed 63–72 goods at the floor and 3–8 at the ceiling.
- Ceiling: crude oil 1,682 days, natural gas 1,424, LPG 831, diesel 614. Coal
  stayed at 650–1,000% throughout. Coal mines added 33% more levels (706 → 937),
  but 139 levels stand on exhausted provincial deposits, and only 42 provinces
  hold coal.
- Warships, fighter jets and missiles each went from floor to ceiling once,
  within about 100 days of orders appearing, and then stayed there for
  1,517–1,688 days. Tanks reached 290% but never the ceiling. Their 27 levels
  stood Input(Steel), because steel works lacked coal.
- Air defence systems: quoted at the ceiling on every day, with zero bids, zero
  offers and zero plants. The no-order branch (`pricing.rs:33-37`) froze a quote
  that has no market.
- Steel hovered at 11–14, around the 12 threshold of the AI's cheap-steel buying
  rule (`economy.rs:1990-1993`). A behavioural rule, not a market, is pinning
  that quote.

## 2. Money supply and credit

### What the code does

- `economy.rs:660-678` `issue_money`: on every 30th day (`economy.rs:781`, Earth
  provincial campaign only), each country holding a positive total of
  treasury + firms + households receives
  `held × MONEY_GROWTH_PERMILLE / 1000 / 12` into its **treasury**.
  `MONEY_GROWTH_PERMILLE = 20` (`economy.rs:133`), so money grows a flat 2% a
  year whatever output, prices or employment do. Countries with more money
  receive more. Countries with no net money receive nothing.
- `model.rs:570-575` `Ledger::issued` is the running total. `model.rs:944-948`
  `total_money()` returns circulation minus `issued`. That keeps the conservation
  invariant tests meaningful: no rule other than issuance changes the total.
  Issuance has no balance-sheet counterparty beyond this ledger line.
- `economy.rs:3151-3160` **payroll credit**: firms may overdraw up to five days of
  installed payroll. A negative firm balance matches the wages it paid out, so
  circulation nets to zero. Credit therefore never shows in the money total, and
  it pays for wages only, never investment.
- `households.rs:91-99` households spend income plus 1/90 of savings above a
  30-day cushion. `enterprise.rs:314` onward, `invest_savings`, puts 2% a week of
  savings above 10 Crowns per resident into projects. No intermediary lends
  household savings to firms or governments.
- The docs are out of date. `docs/campaign.md` ("Money and markets", "Known
  limits") and `docs/architecture.md` ("Total world money is conserved") still
  say the world's money never changes. The issuance commit (`4d48c2f`) did not
  update them.

### Measured

| | Day 16,778 | Day 18,578 (5 years) |
| --- | ---: | ---: |
| Money in circulation | 238.9M | 264.0M (+10.51% = 1.02⁵) |
| `ledger.issued` | 18.0M (7.5% of money) | 43.1M (16.3%) |
| `total_money()` | 220.95M | 220.95M (unchanged) |
| Treasuries | 73.1M | 50.7M |
| Firms | 14.2M | 15.6M |
| Households | 151.6M | 197.7M |
| Overdrafts (sum of negative firm cash) | 0 | 0 at every month end |
| Nominal goods value added, month | 71M (month 5) | 89M |

Total money grows, at exactly the fixed rate. On this save that has happened for
only about 4 of its 46 years: 18M issued at 2% a year. The player's impression of
a fixed money supply is accurate for nearly the whole game. Issued money enters
treasuries, which pay it out to households at 1/60 a day, and **it collects in
household cash**: +46M (+30%) against nominal goods output of about 80M a month.

Money is not what holds most prices at the floor. Quotes respond to quantity
gaps, and plants produce only to orders, so more Crowns do not raise orders for
bread or tools. Money matters for demand that does depend on income: discretionary
purchases and investment.

## 3. Why world GDP is low and flat

### History on the save (goods value added only, `history.rs:57-95`)

| Day | Real VA / month | Nominal VA / month | Goods at floor |
| ---: | ---: | ---: | ---: |
| 360 | 75.7M | 102.7M | 48 |
| 2,880 | 135.5M | 85.8M | 67 |
| 8,280 | 179.2M | 100.4M | 51 |
| 13,680 | 140.9M | 89.3M | 59 |
| 15,780 | 193.4M | 99.1M | 58 |
| 16,770 | 159.7M | 75.7M | 68 |

Real output more than doubled in the first 20 years as opening capital came
into use, then went sideways. Nominal value added has stayed between 75M and
105M for 46 years. The 193M at day 15,780 was a spike above a 140–150M plateau
(days 11,500–15,100), so part of the fall to 160M is that spike unwinding.

Between the means for days 15,720–15,810 and 16,710–16,800, world real VA fell
from 186.3M to 160.0M (−26.3M). Countries at war on the save account for
**−13.9M (53%)**: Mekong 4.9 → 0.7M, Meso-Cariba 4.0 → 0.8M, Nusantara −1.9M,
Laurentia −1.9M, Eastasia −1.8M. Large falls outside war were Anatolia −3.5M,
Rhenmark −2.5M and Cascadia −1.6M. War lowers output through soldiers leaving the
labour force (`economy.rs:845-856`), besieged provinces whose cargo cannot move,
treasuries spent on procurement at ceiling prices, and provinces changing owner
mid-run.

### Mechanism

- **Population is fixed.** 6,570.6M in all 559 snapshots. No daily rule changes
  `Settlement::population`; only world creation sets it. The
  labour force and basic needs are therefore fixed too.
- **Recipes are fixed.** Every batch uses the same inputs and workers. Skills
  change crews and batches per level (`society.rs`), but nothing saves inputs or
  lets output per batch grow over time.
- **Demand barely rises with income** (`households.rs:14-64`, `households.rs:103-140`).
  Food is a fixed amount per head. Clothing, LPG and tools have fixed basic
  quantities. Only 12 goods get discretionary spending, at fixed shares, and only
  from cash above a 30-day buffer. Richer households buy more of the same 12
  goods, and no new goods or services enter the basket.
- **Capital is not the constraint.** Of 47,830 installed levels, 59% ran any
  batch. By status, 49% were Demand-limited, 24% Input-starved and 12%
  Unprofitable. Over the run, levels rose 7.9% to 51,598, while Demand-idle levels
  rose from 23,318 to 26,534 and real VA stayed flat. Extra investment mostly adds
  idle capacity.
- **Supply-chain blocks remove real output.** These are the input-starved levels
  above: coal, then crude iron and steel; semiconductors, then sensors, then
  arms.
- **GDP leaves out most of the economy.** It counts goods value added only.
  Services, construction and public administration are absent
  (`docs/campaign.md`, "GDP"), so a growing service sector could not show.

## Proposed fixes, ranked by impact for effort

Every proposal keeps integer quantities, deterministic iteration, a real
counterparty for each transfer, and no created GDP, stock or income.

| # | Fix | Impact | Effort | Main risks |
| --- | --- | --- | --- | --- |
| 1 | Pull quotes toward cost | High | Low–medium | Cost loops; propping up inefficient producers |
| 2 | Invest on expected prices and persistent shortages | High | Low | Slower response to genuine shortages |
| 3 | Unblock supply chains (world demand, chain investment, fuels) | High | Medium | Overbuilt chains; weekly AI CPU |
| 4 | Make orders depend on price | High | Medium | Stock withheld until it piles up; deadlocks |
| 5 | Wider access to frontier industry | Medium–high | Medium | Balance between countries; one exporter dominating |
| 6 | Lend household savings (intermediated credit) | Medium | Medium | Defaults; bankruptcy rules |
| 7 | Rule-based issuance with a balance-sheet counterparty | Low–medium | Low | Inflation if poorly tuned; save fields |
| 8 | Productivity from experience; income-elastic demand; services in GDP | High long-run | Medium | Calibration; shifts every ranking |
| 9 | Population growth | High long-run | Medium–high | Famine spirals; rendering and performance; save size |
| 10 | Narrower bounds and anti-windup | Low alone | Low | Only moves where quotes pin |

### 1. Pull quotes toward cost (`pricing.rs`)

Give `discover` a second, proportional term: a reference price per good, worked
out from yesterday's quotes as the recipe's input cost plus wages at the median
wage, per unit of output, plus a small markup. Raw goods keep `base_price` as
their reference.

- When orders are balanced (inside the deadband) or absent, move the quote a
  small integer step toward the reference instead of freezing it. Decay
  `quote_pressure` too.
- The floor becomes `max(base/4, reference × k)` with k below 1, so a produced
  good cannot sit for years under its own input cost (sensors at −1,881 a batch).
- The air-defence quote would stop being frozen at ten times normal with no
  market.

**Risk:** recipes form loops (coal → steel → tools → mines → coal). Using
yesterday's quotes iterates once a day and converges when every recipe adds
value at base prices. Add a test that the references stay bounded. Cost-plus
quotes can also keep inefficient producers alive. Keep the markup small and let
order pressure dominate when the market is one-sided.

### 2. Invest on expected prices and persistent shortages

`batch_margin`, `private_score` and the AI's `Build::Industry` scoring use today's
quote. Instead:

- Score margin at `min(spot, trailing mean)`. The monthly `history` snapshots
  give 12 months of quotes.
- For Advanced and Frontier builds, require the shortage to have lasted (for
  example 60+ days of positive filtered pressure).
- Scale the number of simultaneous projects in one good by the expected gap over
  the build lead time, not by today's shortfall.

This breaks the build-at-the-ceiling, deliver-into-a-glut cycle. **Risk:** a
genuine shortage is answered later, so it pairs well with fix 1, which keeps
ceiling episodes rarer.

### 3. Unblock supply chains

- **AI shortage test** (`economy.rs:3484-3490`): add world unfilled orders, and
  standing import orders from any country it trades with, to the provincial gap,
  as private investors already do at 1/8 weight (`enterprise.rs:133`). Arms
  orders from countries at war then reach the countries able to build arms
  works.
- **Chain investment:** when a candidate scores positively apart from missing
  inputs, score each missing input industry with the downstream demand it would
  serve. That breaks the chicken-and-egg in `enterprise.rs:120` and
  `economy.rs:3493-3502`. Also let private projects count inputs reachable over
  open lanes, as `invest_ai` already does with `accessible`, not only same-province
  stock.
- **Fuels:** coal stayed at 650–1,000% for 5 years, which makes crude iron and
  steel lose money and starves 2,000 steel levels and 1,100 crude-iron levels.
  Score mines against world fuel demand. Let maintenance retire mine levels on
  exhausted deposits (139 coal levels), so the investor scores a new site instead
  of counting a dead mine as capacity.

**Risks:** chains can be overbuilt if fix 2 is missing. More candidates add CPU
to the weekly pass. Keep them inside `project_candidates`, which is computed once
a week.

### 4. Make orders depend on price

- **Sellers:** in the offer loop (`economy.rs:2454`), offer stock above target
  only when the quote covers the warehouse owner's unit cost. Below cost, offer
  only stock beyond twice the target. Carrying costs (`inventory_costs`) and
  spoilage already push that excess out. Real markets clear this way: producers
  withhold below their reservation price.
- **Buyers:** scale a warehouse's input bids by the profitability of the plants
  they feed. A plant that is Unprofitable at today's quotes should not keep a full
  input bid open. Production already stops such batches, but the bid remains.

D(p) − S(p) then crosses zero inside the bounds, and quotes settle there instead
of at a stop. **Risks:** withheld stock fills warehouses (2,000-unit limit) and
pays storage. Withholding across a whole chain can deadlock it, so keep the
twice-target release valve. Tests that assume the current offer rule will need
updating.

### 5. Wider access to frontier industry

On this save only Eastasia passes `industrialisation::check` for frontier works.
Options that keep "imports do not train engineers":

- A qualified country's company may build a frontier works abroad, with the host
  still providing a university and power. This is technology transfer, extending
  the existing rule that foreign companies need 10 fewer skill points. Operating
  that works then trains the host's engineers.
- Shorter or partial credit for frontier experience from advanced output.

**Risk:** one exporter dominating, and changes to the strategic balance, since
arms now depend on it. Measure who builds what over 5 years.

### 6. Lend household savings (intermediated credit)

Households held 198M Crowns, about 2.5 months of nominal goods output, and lent
none of it. A national bank account could take household cash above the cushion
as deposits and lend it to:

- firms for projects that pass the payback test;
- treasuries for budgeted projects.

Interest, a small integer rate, would flow back to households. Every Crown keeps
a counterparty (deposit ↔ loan), and total money is unchanged. Hoarded savings
become investment and demand. **Risks:** default and bankruptcy rules are new
state, with save fields and migration. Lenders need a payback test, or credit
feeds the cobweb. A bank that creates deposits against loans would be a larger,
later step with the same counterparty discipline.

### 7. Rule-based issuance with a balance-sheet counterparty

Replace the flat 2% of holdings with issuance that follows real growth and the
consumer price index:

- for example, issue = money × (real VA growth + (target CPI − CPI) / k);
- distribute it in proportion to GDP, not to money held;
- record each country's central-bank claim on its treasury, so issued money has
  an explicit counterparty rather than only `Ledger::issued`.

Update `docs/campaign.md` and `docs/architecture.md` to describe issuance in any
case. **Impact is limited** while fixes 1–4 are missing: on this save more money
went into household cash, not into prices or output.

### 8. Productivity, income-elastic demand and fuller GDP

- **Learning by doing:** cumulative output per industry and country could slowly
  lower workers per batch, or raise batches per level, with a cap. Output grows
  only from real production, so no GDP is created.
- **Income-elastic demand:** as real income per head rises, shift discretionary
  shares toward advanced goods and extend the list beyond 12 goods (Engel curves).
  Food stays flat per head.
- **Fuller GDP:** count services, construction and public pay in GDP, as already
  noted in `docs/campaign.md`.

**Risk:** every ranking and calibration table changes. Re-measure at the 1-year
and 5-year cadence.

### 9. Population growth

Births and deaths from food security and health (`society.rs` already tracks
health) as integer residents per settlement, deterministic and saved. It is the
only lever that grows labour and basic needs together. **Risks:**

- famine spirals in countries that cannot import;
- settlement rendering and performance;
- save size and checksum migration;
- every per-head statistic shifts.

Do it after fixes 1–4. Otherwise more people mostly means more Demand-idle
plants and more floor-priced food.

### 10. Narrower bounds and anti-windup

Lowering the ceiling, for example to 4×, which `docs/architecture.md` still
states, and raising the floor only changes where quotes pin. It is worthwhile
only together with fix 1. Anti-windup, which drops the saved remainder whenever
the quote crosses its cost reference, keeps a long shortage from overshooting.

## Documentation inconsistencies found

- `docs/architecture.md` ("Market and logistics abstractions") says the bounds
  "remain one-quarter/four-times base prices". The code ceiling is 10×
  (`pricing.rs:5`).
- `docs/architecture.md` ("Physical and financial conservation") and
  `docs/campaign.md` ("Money and markets", "Known limits") say world money is
  fixed. `issue_money` has added 2% a year since `4d48c2f`.
- `docs/campaign.md` ("Known limits") says a province holds at most 10 levels of
  each industry. `MAX_LEVEL` is 250 (`model.rs:12`).

## Limits of this review

- One save, one deterministic 5-year run, no player input. The wars on the save
  (7 at load, 0–11 during the run) shape the result.
- Value added is goods only. "Real" uses base prices, so goods pinned at their
  bounds distort the nominal series much more than the real one.
- Bottleneck shares come from each province's last daily status, weighted by
  installed levels. A level that ran some batches can still report Demand.
- None of the fixes was prototyped. Effort and impact estimates are judgement,
  to be checked by measuring each change on the 30-day, 1-year and 5-year cadence.

## Prototype of fix 1: cost-anchored quotes (12 November)

Only the settling half of this prototype landed; see "What landed" at the end.

**What changed**

- `pricing.rs` `unit_costs` works out each good's cost per unit from the day's
  opening quotes: recipe inputs, plus the crew's pay at the world's median unit
  labour cost (`Simulation::median_unit_labour_cost`, wage level over labour
  productivity). It runs once a day in `trade` before any quote moves, so the
  order in which goods are visited cannot change a reference.
- `discover` takes an optional `UnitCost`. Prototype maps pass `None` and keep
  the old rule. On Earth:
  - **Cost floor.** A quote is not pushed below full unit cost. Below it, the
    quote climbs at no more than the normal daily pace.
  - **Settling.** When orders have been balanced over the eight-day filter, or
    there are none, the quote closes 1/30 of its gap to full cost plus 10% each
    day, instead of freezing.
- A first version put the floor at the cost of materials alone. At that price a
  batch earns nothing over its materials, and `produce` runs no batch that earns
  nothing over materials (`economy.rs:1163`). Steel (1,817 levels) and every
  sensor works stood idle at the new floor, so the floor moved to full cost.
- Three new unit tests cover the cost floor, the drift to cost and the unit-cost
  arithmetic. The four existing pricing tests pass unchanged, because without a
  cost the old rule is untouched.

**Measured.** Same save, 1,800 days, no player commands, against the same probe
on `ffcef21`. Both runs were repeated with identical results.

| | Baseline | Cost-anchored |
| --- | ---: | ---: |
| Goods at the floor, mean of month ends | 68.5 | 31.9 |
| Goods at the floor on all 1,800 days | 49 | 21 (mostly farm goods, food, lumber, textiles, clothing) |
| Goods at the ceiling, mean | 6.4 | 5.2 |
| Air-defence quote | frozen at 10× | falls toward cost (3.8× after 30 days) |
| Levels Unprofitable at the end | 6,695 | 113 |
| Levels Input-starved | 11,346 | 5,580 |
| Levels Demand-limited | 26,534 | 42,182 |
| Levels running any batch | 60% | 72% |
| Real goods value added, mean month | 162.4M | 145.8M |
| Nominal goods value added, mean month | 82.8M | 84.4M |
| Gross real output, last 12 months | 1,004.8M | 957.9M |
| `total_money()` | 220,954,738 | 220,954,738 |

**What it fixed.** Downstream goods stopped being quoted below their inputs. In
the first 30 days sensors rose from 822 to 1,990, and steel to 137% of normal.
Almost no works lose money any more, half the input-starved works are supplied,
and quotes with no market thaw.

**What it did not fix.**

- **Output did not rise.** Most of the economy is now waiting for orders (79% of
  levels Demand-limited), so cheaper supply chains have nobody to sell to.
- **Spending shifted between goods.** Households spend fixed nominal shares.
  Goods that had sat at the floor became dearer, so households bought fewer of
  them: furniture −25M, bicycles −25M and tools −12M of real output. The
  electronics chain gained: smartphones +22M, computing modules +16M, circuit
  boards +13M, semiconductors +11M, computers +12M.
- **The real GDP index exaggerates the fall.** It values units at base prices,
  which are far above the floor quotes those units used to sell at.
- **Fuels stay pinned.** Coal and crude oil now sit at the ceiling on every day,
  because steel and crude-iron works run again and want fuel that few deposits
  supply.
- **Arms stay pinned.** Warships, fighter jets and missiles still reach the
  ceiling. Their chains are limited by inputs and by frontier progression (fixes
  3 and 5), not by price.

**Conclusion.** Anchoring quotes to cost is necessary for price signals that
mean something, but it is not enough on its own. Its value depends on fixes 2–4,
which let supply follow those signals, and on demand that can grow (fixes 6–9).
Before landing it:
- tune the 10% margin and the 1/30 settling rate;
- decide whether a glut should be able to push a quote below full cost for a
  while: it cannot now, so stock above target accumulated (steel offers of 86,606
  against bids of 1,287 at the end);

**Checks.** `cargo fmt` and `cargo clippy -p statecraft_sim --all-targets` are
clean. In `cargo test -p statecraft_sim`, one test fails:
`provincial_battles::ai_invades_a_rich_undefended_player_only_after_the_grace_period`
("nobody invaded in about seven years"). It passes on `ffcef21`.

The test's world was traced in both versions:
- **Warship prices.** In the baseline, warships often sold below the cost of
  their inputs (4,374 against 6,850 on day 181). With cost anchoring they cost
  9,000–13,000.
- **AI fleets.** They hold about 450–540 warships across 23–25 navies, against
  800–900 across 28–31 in the baseline.
- **Invasion.** No AI issued an invasion warning within 2,500 days. In the
  baseline the invasion came on day 2,395, near the end of the window.

**The failing check is the sea assault**, not the motive or strength. Every
invasion check was traced daily for each AI government after the grace period:
- In the baseline, only Swahilia ever had a warship and a port within reach of
  Zanzibar. It had them on all 1,315 days, and it was the invader.
- With cost anchoring, no country has them on any day. The motive, truce and
  strength checks pass about as often as before.

Swahilia buys its first warship on day 30 and loses it around day 600 in both
versions:
- **Baseline:** it replaces the ship by day 661. Its first-warship rule needs
  `treasury / FIRST_WARSHIP_MONTHS` (6) to cover the quote, and 61,423 / 6
  covered 5,136.
- **Cost-anchored:** warships cost 11,000–13,000, while paying about 1,690
  divisions holds Swahilia's treasury at 14,000–31,000. It would need about
  75,000, so it never buys again.

**Fixed in the AI's recruitment step.** It was not fixed in the test.
- **The rule.** In peace, an AI government with no warship and a reason to
  invade a player it shares no land border with now launches a fleet before
  raising more divisions. This is the same `launch_fleet` path it already uses
  when stranded at war. `launch_fleet` buys as soon as the treasury covers one
  warship; Swahilia's 14,000–31,000 does.
- **The war tests.** All 26 tests in `provincial_battles` pass.
- **The invasion.** In the test's world it now comes on day 1,779, against
  2,395 before cost anchoring. That is still after the 1,080-day grace period,
  with the warning first.
- **The economy.** The 5-year probe on the save is unchanged: real goods value
  added averages 145.7M a month against 145.8M, and `total_money()` is
  unchanged.

The rule only reorders an AI's own spending, so no money or goods are
created.

**One test changed: `ai_armament::equipment_nobody_holds_becomes_a_standing_order`.**
- **Why it failed.** It started failing after the navy rule, although Eastasia,
  the country it checks, has no invasion motive and 29 warships, so the rule
  never applies to it. Monthly procurement places its standing orders on day 30,
  after that day's market. The test checked world demand on that same day, when
  armoured-car demand happened to be 0 although an order for 1 was already open.
- **The change.** The test now steps one more day. On day 31 the market counts
  every owed good: armoured cars 14, artillery 395.
- **Not traced.** Why the day-30 figure differed before the navy rule was not
  investigated.

**Checks.** `cargo fmt` and `cargo clippy -p statecraft_sim --all-targets` are
clean. All 242 `statecraft_sim` tests pass. The workspace-wide tests and the
native app were not run.

## Combined with fixes 2–4 (12 November, evening)

The other agent committed three changes to `claude/train-snapback`:
- `cc9b087`: investment on expected prices and world demand, and building
  missing inputs (fixes 2 and 3);
- `bcaad8c`: Earth import bids capped by what buyers' firms can pay (the buyer
  half of fix 4);
- `438a3e6`: the invasion test's player kept rich enough at current rifle
  prices.

Fix 1 and the navy rule apply cleanly on top. With all of them together, clippy
is clean and all 244 `statecraft_sim` tests pass.

The same save was run for 5 years for each variant. Money is shown in US dollars
at `USD_PER_CROWN` ($50,000), as real goods value added per year.

| Variant | Real output / year | Goods at floor (mean) | Coal days at ceiling | Unprofitable levels at end |
| --- | ---: | ---: | ---: | ---: |
| Old rules (`ffcef21`) | $97.4T | 68.5 | 257 | 6,695 |
| Fixes 2–4 | **$104.0T** | 67.1 | 816 | 6,347 |
| Fixes 2–4 + fix 1 (cost floor and settling) + navy rule | $89.9T | 33.9 | 1,241 | 146 |
| Fixes 2–4 + settling only (old quarter-of-normal floor) | $102.2T | 67.1 | 146 | 8,826 |

`total_money()` was identical in every run.

**The cost floor is what costs output.** It halves the number of pinned goods
and makes almost every works profitable, but it removes 13.6% of real output:
- households, with fixed nominal budgets, buy fewer of the goods that used to
  sell at the floor;
- glutted goods can no longer clear below cost.

**Settling on its own is nearly neutral.** It costs 1.7% against fixes 2–4,
within the year-to-year spread of a single run. It unfreezes stuck quotes: coal
spends 146 days at the ceiling instead of 816, and the air-defence quote moves.
It does not reduce floor pinning, and more works lose money again (8,826 levels),
because downstream quotes can again sit below their input costs.

**Recommendation.** Do not land the cost floor. Settling alone is a small,
reasonable candidate, after its own full test run. The navy rule was needed
because the cost floor raised warship prices. Without the floor it is optional;
it is still a sensible AI behaviour. The larger gains in this review remain on
the demand side: credit, productivity, demand that rises with income, and
population.

## What landed

Only settling, committed on top of fixes 2–4 on `claude/train-snapback`.
Settled or order-less Earth quotes drift toward unit cost plus 10% (see
`docs/architecture.md`, "Quiet quotes settle toward cost").

Not landed:
- **The cost floor.** It cut real output by 13.6% over five years.
- **The peacetime navy rule.** It was needed only because the cost floor raised
  warship prices.
- **The one-day change to `ai_armament`.** It was needed only with the navy rule.

**The landed code, measured.** Over five years on the save it averaged $103.6T
a year, against $104.0T for fixes 2–4 alone. Coal spent 306 days at its ceiling,
against 816. Goods at the floor averaged 66.6. Total money was unchanged. All
245 `statecraft_sim` tests pass, and fmt and clippy are clean.

The Earth ruleset id was not changed. The recent rule changes on this branch,
including fixes 2–4, did not change it either.

## Where household money goes (12 November, later)

A first step toward demand that rises with income was to measure what limits
household goods purchases. Over 90 days from the save, per year:

| Flow | USD |
| --- | ---: |
| Household income | $50.0T |
| Spent on services | $35.4T |
| Spent on goods | $8.1T |

Services are already counted in value added (`services.rs`). The "GDP" note in
`docs/campaign.md` is out of date.

**Households want far more goods than they get.** Their purchase plans hold
unspent intentions for clothing, furniture, petrol, bicycles and packaged meals,
mostly in Zanzibar (households holding about $2.4T) and Eastasia (about $4.8T).
The same goods are glutted elsewhere: Swahilia held 8,158 units of packaged
meals, and world offers were 8,204 against bids of 4. So tastes are not the
limit, and a basket that shifts with income would not raise output by itself.
The limit is goods reaching the households who want them.

**One cause was a bug.** Retailers skipped all food goods, so packaged meals
bought from spare cash were never stocked. Fixing it raised real output from
$103.6T to $120.0T a year over five years (see `docs/architecture.md`,
"Discretionary meals reach the shelves").

**Clothing, measured (12 November, night).** The Zanzibar case was not a
delivery failure. Zanzibar is one province of 220 people holding $2.4T.
Purchase plans are set by money, not by headcount, so that cash turns into a
"want" of 2.3M clothing a day. This also inflated the unmet-wants figure above.

Eastasia (69 provinces) is the real case. Over 60 days its households wanted
440,000 units of clothing and bought 190,000. Firms' cash was not the limit:
they held about $575B. World supply was not the limit either: 25,000–63,000
units a day were offered at the floor price. Imports came in lumps of about
5,000 roughly every ten days. Shop targets were four days of one day's demand,
which swings from 2,700 to 15,000 as purchase plans fill and empty. Sea trips
take 6–13 days. On sampled days 14–30 provinces held no clothing.

A prototype set shop targets from a 30-day average of demand, plus the mean
import trip time. It filled the shelves: no Eastasian province ran out, and
plans emptied. But households bought about the same amount (187,000 against
190,000 units). Most of the "wanted" figure was plan backlog counted again
every day, while actual spending stays bound by budget. Over five years, real
output fell from $120.0T to $113.7T a year, ending at 174M against 201M Crowns a
month. Money was conserved, and goods at the floor fell from 56.4 to 54.9. The
larger stocks tie up firms' working capital. The prototype was not landed.

So, after the meals bug, delivery is not what holds back goods spending.
Household budgets are. The next gains are on the income side: lending idle
savings, productivity, and population (fixes 6–9).

**Lending savings, tested (12 November, night).** Household savings already buy
projects at home (`enterprise.rs`, `invest_savings`), as shares rather than
loans. Each country started at most one savings-funded and one firm-funded
project a week, so a prototype let both spend their whole weekly budget, best
project first. Over five years it built 456 more plant levels (51,842 against
51,386). Real output was $117.8T a year against $120.0T, and households still
ended holding more cash (190.4M against 186.2M Crowns). Funding is not the
limit. Few projects pass the payback and demand tests, because about half of
all levels already stand idle for want of buyers. The prototype was not landed.

**Where demand leaks.** Over 60 days households planned to spend $63.1T a year
(`households::spending`) but spent $44.8T: $35.1T on services and $9.7T on
goods. Income was $49.2T, so about $18T a year of intended spending never
happens. That missing demand is what leaves plants idle, and so what blocks
investment. The next step is tracing where the goods budget goes unspent
(`planned_needs`, `settle_plan`) and the 146 of 2,040 country-days on which
services hit the workforce cap.

**The leak, traced.** Over 60 days the goods budget was $24.0T a year. Households
spent $8.8T of it beyond basic needs. $16.7T was refused outright, because
purchase plans may never exceed the cash households hold, and in two countries
they already did. Eastasia's households had set $4.8T, nearly all their cash,
aside for packaged meals, at 55 Crowns ($2.75M) against a base of 32.
Zanzibar's plans filled its $2.5T in the same way. A plan kept drawing a good's
share every day it went unbought, with no limit, so one scarce good locked up
the whole budget. Elsewhere goods budgets were spent in full, and services sold
$35.2T of a $38.0T budget.

A cap of 30 days of each good's share, or one unit's price if that is larger
(`households::PLAN_DAYS`), cut the refused budget to $0.3T. Goods bought beyond
basics rose to $19.1T a year over the same 60 days. Over five years real output
was $122.1T a year against $120.0T (year five: $123.9T against $121.2T). Money
was conserved, and goods at the floor fell from 56.4 to 55.2. The gain is much
smaller than the jump in spending, because much of the extra spending cleared
existing gluts at floor prices rather than calling for new output.

## Government bonds (12 November, night)

Domestic government bonds landed as a mechanic (`debt.rs`; see
`docs/architecture.md`, "Government bonds"). On their own they do not raise
output. Over five years the world averaged $121.6T a year against $122.1T, and
an AI that borrowed against idle industry did worse ($118.8T). Borrowed money is
paid out as transfers, which only returns households' savings to them.
Borrowing would raise output only if the state bought goods with it: public
works or procurement that calls on idle plants. That needs a rule for what a
government buys and is the natural next step, before business loans and
international lending.

## Every proposed fix, tried (13 November)

All on the day-16,778 save over five years; real output in USD a year.

| Fix | Result | Output |
| --- | --- | ---: |
| 9. Population growth | Landed (`demography.rs`), with state food sales to the hungry. Population is about flat: hunger in Eastasia offsets births. | $121.6T → $122.3T |
| 10. Narrower bounds | Landed: ceiling 4× normal (saves keep 10×). | $122.3T → $129.3T |
| 3. Fuels | Landed: spent mines get no share of world orders. Neutral; fuels stay at the ceiling because coal piles up at inland mines (freight). Retiring dead levels was not done. | $129.3T → $129.7T |
| 7. Issuance | Landed: money grows by real growth plus a quarter of the price gap, 0–6%, paid by real output. | $129.7T → $131.0T |
| 5. Frontier access | Landed: qualified AI countries build a university. 1 → 23 universities; no new frontier works yet. | $131.0T → $134.2T |
| 4. Sellers withhold below cost | Rejected. | −1.2% |
| 6/8. Debt-funded public works | Rejected: borrowed money built more of the industry already in glut. | −2.5% |
| 8. Fuller GDP | Already done: services are counted (`services.rs`); the history comment was stale and is fixed. | — |
| 8. Productivity | Already exists: skills and health from public services cut workers per batch. Universities now add seats. | — |
| 2. Persistent-shortage test | Not added: investors already use the lower of spot and the 12-month mean (`expected_prices`), which covers spikes. | — |
| 1. Cost floor | Rejected earlier (−13.6%); settling landed. | — |

Overall, real output rose from $97.4T (old rules) to $134.2T a year. Most of
it is a level shift in the first year or two. Year-to-year growth is still
small: population is flat and spending is bound by household budgets.

The next real limits, measured but not fixed:

- **Freight inside countries.** Bread and clothing do not reach many of
  Eastasia's provinces, and coal piles up at inland mines while it sits at its
  price ceiling.
- **Demand-limited industry.** About half of all levels idle for want of
  buyers.

### Freight, mines and private credit (13 November)

| Change | Result | Output |
| --- | --- | ---: |
| Food from state stockpiles to provinces | Landed. Eastasia's unbought food 10% → 6%. | $134.2T → $131.7T |
| Links widen by a fifth; AI widens busy links monthly | Landed (`corridors.rs`). Coal held at mines 13,000 → 5,000 after a year. | $131.7T → $133.1T |
| Spent mines scrapped | Landed. 1,169 of 4,820 extraction levels stood on worked-out deposits. | within noise |
| Business loans, household credit | Landed (`credit.rs`). Barely used: funding is not the limit. | — |
| Bonds sold abroad; AI repays dear war debt at peace | Landed. Player's households do not lend abroad. | — |
| All together | | $131.7T → $133.9T |

Still limiting: fuels at the ceiling because a third of coal mines lack power,
which coal fuels; and about half of all levels idle for want of buyers.
