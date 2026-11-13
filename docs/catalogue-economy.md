# Goods catalogue: the implemented economy

`crates/statecraft_sim/src/goods.rs` is the single source of truth: every tradable
good, its industry (exactly one per good, sharing the good's index), recipe, tier,
category and strategic flag. The goods catalogue (`assets/catalogue/catalogue.json`, with
the supplied atlas in `assets/catalogue/reference/`) remains the historical atlas;
this document records how it was reconciled.

## Reconciliation (112 goods)

Starting point: 119 historical atlas entries.

| Decision | Items | Count after |
|---|---|---|
| Owner removals | clay, stone, rice, potatoes | 115 |
| Owner merge | hydraulic systems → mechanical components (pumps remain) | 114 |
| Bricks removed | their only input (clay) was removed; cement, concrete and lumber cover construction | 113 |
| Scrap held | ferrous, non-ferrous and electronic scrap need an end-of-life flow (scrapped levels, wrecked vehicles) that does not exist yet; listing them as recipes made from tanks and cars would destroy finished goods for nothing | 110 |
| Kept as decided | furniture, household appliances, cooking oil, clothing | 110 |
| Dairy kept | milk (from animal feed) and cheese (from milk) form a working chain | 110 |
| Tools retained | the prototype's good; the owner's Industrial tier lists tools | 111 |
| Warships added | the naval requirement had no catalogue item | 112 |

Concrete now takes cement and sand (sand stands in for the removed stone
aggregate). Agricultural machinery takes engines, steel and mechanical components.

**Still the owner's decision:** the ten further cuts or merges that would reach the
intended 104. Nothing beyond the table above was cut silently.

## Tiers

Tier is the sophistication needed to make a good, not its rarity or price.

| Tier | Colour | National skills for domestic builders | Margin over cost at base prices |
|---|---|---|---|
| Basic | white | 0% | 30% |
| Industrial | yellow | 30% | 45% |
| Advanced | aqua | 50% | 60% |
| Frontier | light purple | 75% | 90% |

Skills gate only *new* domestic capacity. Foreign companies bring 10 points of
know-how, and installed plants keep running whatever the national average.

**Strategic** is independent of tier: fuels, fertiliser, chips, lithium/cobalt/rare
earths, uranium, steel and all military goods.

## Prices

Base prices are derived, never authored: inputs at their base prices plus wages
(2 Crowns per worker per batch) plus the level's cost spread over 480 batches, then
the tier margin. Every recipe is therefore profitable at base prices (a unit test
checks it), and a Frontier good is dear because of everything that goes into it.
Market prices then move with supply and demand as before.

## Where goods come from

* **Deposits** (`Source::Deposit`): ores, coal, oil, gas, silica, phosphate,
  lithium, nickel, cobalt, rare earths and uranium, drawn from the province's
  geological sites. Deposit quantities are tens of millions of units, so exhaustion
  is not a near-term constraint.
* **Land** (fertile provinces): crops, livestock, milk, timber and fish. Fishing
  uses fertile land plus diesel; the simulation has no coastline flag yet.
* **Quarries** (anywhere): limestone and sand.
* **Works** (anywhere): everything else, fed by inputs.

## Where goods go

* **Recipes:** intermediate demand through the existing order book.
* **Construction:** every new level consumes materials by tier. Basic plants use
  lumber, cement and tools. Industrial plants use steel, cement and tools. Advanced
  plants add concrete and machine tools; Frontier plants add industrial robots.
  Mines add explosives, mechanised farms (level 3+) add agricultural machinery, and
  chemical plants add pipes, pumps and compressors. Grids use steel, cables and
  tools, adding generators and transformers from level 2.
* **Maintenance:** each level consumes per round:
  * fertiliser for farms;
  * explosives for mines;
  * tools for Basic and Industrial works;
  * spare parts for Advanced (one) and Frontier (two) works.
* **Households** (`households.rs`): a food ration spread over eight food forms,
  with shortfalls sought as bread. Clothing, LPG and tools are also needs.
  On Earth, basic household tool demand is one unit per 2,000 residents per day (rounded
  up); maintenance and construction demand remain separate. The small prototype
  retains its original basket.
  Discretionary spending goes to furniture, appliances, pharmaceuticals, petrol,
  phones, computers, cars and bicycles, so expensive durables arrive only as
  incomes rise.

## National experience and skills (`progress.rs`)

A country earns experience once per achievement, never per unit of size:

| Achievement | XP |
|---|---|
| First production of a good (by tier) | 10 / 25 / 60 / 150 |
| First export of a good (by tier) | 3 / 6 / 12 / 25 |
| Each 5 points of workforce skills | 30 |
| Each +20% real GDP per person over the country's own baseline | 40 |
| 5, 10, 20, 40, 80, 160 grid levels | 25 |
| Each province first taken in war | 30 |

Levels need 100, 300, 600, 1,000 … XP (50·L·(L−1)); each level grants 4 skill
points. Raising a skill to level k costs k points (55 for level 10).
Withdrawing opens a reset: more withdrawals are allowed that same day, then
none for 360 game days. At two game days per second, a 7-day cooldown would last
3.5 real seconds and mean nothing.

| Skill | Per level | Mechanic it changes |
|---|---|---|
| Education | +8% | staff effect of education spending and industrial training on skills |
| Production | +2.5% | output per worker (fewer workers per batch, lower unit labour cost) |
| Construction | −3% | the Crown price of every build |
| Logistics | +6% | capacity of the country's international lanes |
| Trade | −3% | the unit-labour-cost ranking that decides whose exporters sell first |
| Governance | −8% | of the corrupt share of public spending diverted (shown as "less money lost to corruption") |
| Attack / Defence | +5% | front strength attacking / defending |
| Mobilisation | +10% / −5% | manpower / division raising cost |
| Intelligence | −4% | own division losses in every battle |

## Military equipment

On Earth a new division is issued 3 infantry weapons and 3 ammunition. Each month
it consumes ammunition (one per two divisions) and diesel (one per four);
without them, readiness falls. The army wants heavy equipment for every ten
divisions:

* 3 military trucks
* 2 armoured cars
* 2 artillery
* 2 tanks
* 1 each of drones, fighter jets, missiles, air defence and warships

The treasury buys this equipment monthly from the country's own warehouses at
world prices, paying its firms. Anything still missing becomes an order at the
most populous province, so domestic industry or imports respond. Crews limit
equipment to two heavy units per division, the most capable first. Each unit
adds division-equivalents to strength:

| Unit | Division-equivalents |
|---|---|
| Truck | 0.1 |
| Armoured car | 0.3 |
| Artillery | 0.4 |
| Tank | 0.8 |
| Drone | 0.5 |
| Fighter jet | 2.0 |
| Missile | 0.8 |
| Air defence (defence only) | 1.0 |
| Warship | 1.5 |

Warships also raise the overseas supply limit by five divisions each. Equipment
is lost in proportion to divisions lost. Starting armies hold the equipment
their country's tier could have produced.
