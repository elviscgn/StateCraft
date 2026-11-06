# Starting world development

The Earth campaign begins unequal. Where people live, how much productive capital
and power each country has, and what the Ground shows all come from one set of
calibration references, then from the simulation itself.

## Calibration references

`assets/world/development-profiles.json` holds a proposed GDP, a population, a list
of economic strengths and a military posture tier (0 to 3) for each of the 34
countries. These are **targets and identities, not statistics**:

- Population is distributed from them (below). The game shows the result as people.
- Productive capital, grid power, freight capacity, opening stocks and cash are
  sized from population, GDP per head (the development tier) and the strengths.
- GDP is **never** set or displayed from a profile. The Rankings screen still lists
  GDP as not yet tracked (`docs/rankings.md`).
- The military tier only places scenery (below). There are no military rules.

Development tier comes from proposed GDP per head: 0 under $2,000, 1 under $8,000,
2 under $18,000, 3 under $40,000, otherwise 4. Zanzibar ($1,500) is tier 0;
Eastasia ($19,300) and Arabia ($36,500) are tier 3; Laurentia, Rhenmark and Albiora
are tier 4.

## Population

`scripts/import-settlements.py` builds `assets/world/settlements.json` offline from
Natural Earth 10m Populated Places (public domain, SHA-256 in the script):

- Each place is assigned to the province that contains it. Places within 30 km of a
  larger kept place in the same province count as one metropolitan area.
- A province keeps up to six listed cities with their metro populations, scaled down
  if a country's cities would exceed 85% of its target.
- The rest is rural. Provinces share it by fertile-weighted land area (infertile land
  counts 15%) and by how many places Natural Earth records there.
- Every province gets one rural settlement for its villages and farms. The country
  total matches its target exactly before rounding.

The result has 6,143 settlements (4,725 urban). Tokyo (35.7M) is the largest.

**Scale.** The simulation counts residents, and one resident stands for 10,000
people (`World::people_per_resident`). The profiles' 6.6 billion people become about
657,000 residents, close to the 709,000 the economy was balanced for (500 in each of
1,418 settlements). Food and tool demand per resident is unchanged. Saves from before
the scale load with one person per resident.

Limits:
- Natural Earth lists only larger places, so smaller towns count as rural. Hindustan
  comes out 15% urban and Eastasia 28%, below the real figures.
- The targets and the fictional borders do not always agree. Most of Borealia's real
  cities lie in Laurentia's provinces, so Borealia is 99% rural.

## Productive capital (`statecraft_sim::development`)

The rules run once while the Earth world is built, and they use integers only:

1. **Mines** stay on every iron deposit, as before.
2. **Food.** Food works and farms are installed to meet a share of household food
   demand (one food per 100 residents a day). The share is 75% at tier 0 and 95% at
   tiers 2 and 3. Rich importers sit at 90%.
3. **Industry.** A share of each country's workers gets industrial jobs: 4% at
   tier 0, 6% at tier 1, 14%, 26%, and 40% at tier 4. Jobs go to industries by weights
   from the strengths. Manufacturing weight grows with the square of the tier,
   because in this economy productivity comes from what is made, not from better
   workers: tools add about 32 Crowns per worker, steel 22, food 3 and farming 2.
4. **Placement.** Levels are sized for the whole country, then placed one at a time
   in the owned province with the most spare workers that can host them. A
   province's industry never employs more than its workers, except mines on deposits.
5. **Smelting.** Mining economies get one steel works (which stands for all primary
   metal processing) in each province running two or more mine levels.
6. **Grid** covers 55% (tier 0) to 110% (tier 4) of industrial power demand, within
   the existing ten-level limit.
7. **Domestic freight corridors** start at 12 t a day at tier 0, then 18, 28 and
   40, up to 52 t at tier 4.
8. **Opening stocks** hold three days of food, five of tools and three of industrial
   inputs, capped at the 2,000 t warehouse limit.
9. **Cash** covers 12 days of the starting wage bill for enterprises, 6 for
   households and 4 for the treasury, never below the previous fixed amounts.
10. **Sea lanes.** A country that makes no tools gets one extra trade corridor to
    the nearest country with at least ten tool-works levels, as East Africa buys
    manufactures from the Gulf and Asia.

**Zanzibar**, the default player, starts as a near-blank slate: 2.2 million people,
one farm and one food works level for subsistence, no mines, factories or grid, and
the original 8,000 Crown treasury. It imports tools by sea at high prices.
While the player leads an undeveloped (tier 0) nation, its Ground is drawn as a
small capital market town and villages, with no decorative harbour, rail, mines or
bases (`ground::frontier`). Only what the player commissions appears. A nation is
chosen once per game (`World::choose_nation`, saved as `nation_chosen`); later
attempts to lead another nation are refused.

### Calibration result

### Productivity (`statecraft_sim::society`)

Countries differ in productivity through three stocks, not GDP multipliers.
Each stock is in parts per million and starts from the country's development tier:

| Tier | Skills | Health | Institutions | Labour | Capacity |
|---|---|---|---|---|---|
| 0 | 22% | 30% | 28% | 69% | 86% |
| 2 | 56% | 60% | 52% | 108% | 101% |
| 4 | 86% | 88% | 82% | 144% | 119% |

- **Labour productivity** (from skills and health) sets workers per batch:
  `ceil(base × 1000 / labour)`. At 144%, a steel works batch needs 11 workers
  instead of 15. The same people then run more batches, and each unit costs less in
  wages. Inputs per unit of output never change.
- **Plant capacity** (from institutions) sets batches per installed level,
  rounded: `levels × 4 × capacity / 1000`.
- **Funding.** Each day the treasury disburses 1/60 of its balance. Education,
  healthcare and governance take policy shares of that (AI and the player both start
  at 25% / 20% / 15%), and the rest is household transfers. All of it is paid to
  households.
- **Corruption** is the share of each service budget equal to 1 − institutions.
  That share is paid as rents and builds nothing.
- **Stock update.** Each stock relaxes toward a funded level of
  `staff ÷ (staff + 8)`, where staff is the service's effective budget, net of
  corruption, divided by the national daily wage, per 1,000 residents. Services
  are mostly people paid the national wage, so a deflated economy's budget buys the
  same staff. Rich countries employ about 15–20 teachers per 1,000 people. There is
  no ceiling, only diminishing returns.
- **Training capacity.** Skills grow toward their funded level faster when the
  workforce is already skilled, because skilled people teach. A country at 20%
  closes the gap about half as fast as one at 80%. Health takes two years either
  way, and institutions eight.
- **Schools (buildable).** `Build::School` is a provincial project like any works:
  600 Crowns per level (scaled by level and national wage, paid to domestic
  contractors) plus 4 t cement, 4 t lumber, 2 t steel and 2 t furniture
  from the province's warehouse, five
  days, up to 10 levels. Each level seats 20 school-age residents (about 200,000
  pupils on the Earth map, where a resident is 10,000 people), capped by the
  province's own school age population (a fifth of its residents). The national
  share of pupils seated speeds the climb toward the funded level, by up to double
  the pace when every pupil is seated and teachers are well funded:
  `grow_days = capacity × 1e6 ÷ (1e6 + seated_share × funded_level)`. Classrooms
  never raise the funded level itself, so schools without an education budget
  train nobody, and corruption still diverts teacher pay: Congo with schools stays
  slower than an honest state with the same schools. Abstractions and limits:
  schools have no upkeep beyond teachers, AI planners do not build them yet, and a
  very populous province cannot seat all its pupils within 10 levels.
- **Universities (buildable).** `Build::University` costs 1,800 Crowns per level
  (same level and wage scaling) plus 6 t concrete, 6 t steel, 4 t furniture
  and 2 t computers, and can be built only
  at 40% national skills or more, because lecturers come from an educated
  workforce. Each level enrols 5 student-age residents (about 50,000 students on
  Earth), capped by the province's student-age population (a twentieth of its
  residents). The share enrolled adds to the same pace term as school seats, but
  weighted by national skills, so lecture halls help a skilled country more. The
  bonus from schools and universities together can at most triple the pace.
  Universities pay their lecturers from the education budget: they add no budget,
  staff or funded level of their own, and without an education share they train
  nobody.
- **Experience.** Every ten workers in steel and tool works count as one trainer.
  Industrialising builds skills on the job as well as in school.
- **Retention.** Skills fade four times slower than they are built (twenty years),
  because they are carried by the workforce and fade as trained workers retire.
- **Government effectiveness.** Corruption (1 − institutions) diverts its share of
  every service budget, governance spending included, and investors treat it as
  risk (see `campaign.md`). Governance spending raises institutions, so Congo's
  weak start is improvable rather than permanent.
- **Why the old rule failed.** Funding was nominal Crowns with half-funding at 4
  Crowns per 1,000 residents, about two teachers. Deflation made skills collapse
  (Eastasia from 71% to 12%). Once measured in wages, every well-funded country
  saturated: Congo rose from 18% to 95% in twenty years with no capacity limit.
- The player sets shares in Country › Budget (`Command::SetPublicServices`).
- **Compatibility.** Legacy saves and the prototype world are neutral (100%) and
  static.

Because the money economy compresses per-resident spending, poor AI countries'
funded levels sit above their starting stocks, so they slowly converge upward. Real
divergence needs richer income dynamics.

GDP is not computed in the game. As a **diagnostic** only,
`tests/development.rs` measures goods value added (output minus inputs at current
prices) per country over days 17 to 24 and ranks it against the GDP targets. The
Spearman rank correlation was 0.87 before productivity and is 0.911 with it; the test requires more than 0.8.

Shares of world value added compared with GDP targets, days 21 to 30 (rank
correlation 0.87 over all 34 countries):

| Country | Value added | Target |
|---|---|---|
| Eastasia | 25.2% | 23.3% |
| Laurentia | 13.6% | 16.1% |
| Hindustan | 8.1% | 4.8% |
| Rhenmark | 5.5% | 5.8% |
| Cascadia | 5.0% | 8.8% |
| Arabia | 1.4% | 2.9% |
| Congo | 1.0% | 0.1% |
| Zanzibar | under 0.05% | under 0.05% |

Most rich economies come out too small, and populous poor ones too large. Arabia's
oil and gas earn nothing because fuels are not goods in the economy. The economy has
no private services and only five goods, so a large population still counts for a lot. Better calibration needs those, not stronger multipliers.

## What the Ground shows

Everything below is presentation and adds no capacity.

- **Towns** are sized by real people: lots grow with the square root of population
  (10,000 people make 8 lots, a million 70, ten million 220, capped at 320). The
  building mix follows population, distance from the centre and the owner's tier.
  Megacities get tower cores; poorer cities build denser, lower blocks; rich
  countries have detached suburbs; villages are small plain houses
  (`towns::pick`).
- **Town shape**: each town is a rotated rectangle of street blocks with a few
  corner blocks missing, filled outward in its own proportions. Up close every lot
  has its building; beyond close range each street block becomes one muted slab, so
  a city reads as a built-up patch with streets between blocks rather than a cloud of
  dots. Capitals and towns of six or more blocks stay visible further out; minor
  streets and lot paving fade out completely at national zoom. Metro areas merge
  nearby towns of one owner. Roofs use recoloured Kenney palettes by latitude and
  tier; towns in a coarse dry-belt table (now including Mesopotamia and Iran) use flat
  roofs.
- **Rural settlements** are drawn as at most three small villages over the
  province's own land, visible only at close range.
- **Installed industry** of a viewed foreign nation: one cluster per installed level,
  up to six per industry per province (steel plants with tanks and coal wagons, tool
  factories with containers and vans, food works with silos and trucks, mines with
  spoil heaps and loaders, fields with tractors, and power stations). They come from
  the simulation's industries and grid, so they change when capital does. The led
  nation's facilities are drawn by the existing interactive facility models, now
  placed beyond the edge of the largest town.
- **Geological scenery** at the largest deposits other than iron: oilfields with
  storage tanks, flares, gas plants and pipelines; open pits for coal and metals.
  The economy does not mine these resources. These sites stand for real-world
  activity, scaled by deposit size, and produce nothing.
- **Ports** at coastal cities of 400,000 people or more, sited on the nearest stretch
  of real sea (the elevation model is at or below sea level, not a river bank or the
  region's cut edge) with open ground behind, so the yard never covers town blocks.
  Each has a concrete quay with a fender edge, one to four berths with Kenney cargo
  ships and two gantry cranes each, a paved yard of stacked containers in blocks with
  lanes and trucks, warehouses behind, a tug and channel buoys.
- **Freight rail and distribution depots**: up to 2–10 of the largest cities (by
  tier) get a road-to-rail depot on open ground at the town edge (warehouses, truck
  court, access road, siding). A spanning tree of lines joins depots and harbour rail
  heads over the country's own dry land, with one diesel and container wagons per
  line. This is scenery (`props::Kind::Rail`): goods move along the simulation's
  provincial freight links, not along these tracks.
- **Military scenery** from the posture tier: 1, 3 or 6 fenced bases (near the
  capital and along national borders), up to two airfields, a naval yard for tier
  2 and above, and frontier bunker lines. `props::Installation` names the kinds a
  future rules layer could own. Nothing garrisons, supplies or fights from them.

### Assets and rendering

`assets/kenney-kit/` adds 81 unchanged CC0 Kenney models (commercial, suburban,
industrial, car and train kits), copied from the read-only Industrialise reference
packs, plus ten from the Kenney Watercraft Kit 2.1 (cargo ships, tugs, a fishing
boat, cargo piles, a buoy), downloaded once on 2026-11-05 and recorded in
`assets/kenney/source-archives.json`. Each pack keeps its licence and colour map; `models.json` records source paths
and SHA-256s. `kit.rs` embeds them and reads each glTF node table, so multi-part
vehicles keep their wheels.

Props are generated once per viewed nation (a few milliseconds) and stored in 1.2-unit
cells. Only cells near the camera are spawned, at most six per frame. Small props
appear at district zoom, and plants, tanks, runways and bases a little further out.
Identical meshes and materials are batched by Bevy. Procedural pads, runways, piers
and bunkers in a cell share one mesh. The detailed town limit (six nearest
districts) is unchanged, but at most two new districts spawn per frame. Some kit
glTFs carry node scales (shipping containers are 0.27), which `kit.rs` applies, so
prop scales are chosen from measured, node-scaled bounds. No frame-rate or long-session performance claim is made
from these checks.

### Placement rules

Works and farms of the led nation are sited with `Land::nearest_open`, which avoids
town blocks and streets; saved layouts that had works on a town are moved to open
ground when the layout reconciles (facility points are presentation only). Manual
building is refused where the footprint covers a town. Farm crops are drawn at crop
height and never inside built-up areas. River bridges are drawn only with land at
both ends.

## Kenney model coverage

Every model registered in `crates/statecraft/src/kit.rs` is placed somewhere:
Kenney `railroad-straight` pieces lay the freight lines (stretched slightly to
close gaps on curves, drawn only up close over a ballast strip that shows from
afar); `train-locomotive-a` shunts at each depot siding and hauls every third
line; sedans, vans and bin lorries park along town streets; suburban gardens get
Kenney trees and driveways and parks a ring of street trees; all low-detail
commercial towers join the skyline mix; middle-income grids add solar farms; and
harbours gain cargo piles, a fishing fleet and, in the capital, a museum sailing
ship. Later on 2026-11-05 another 54 models were added. Most of the Train Kit
came from the user's verified download: every diesel, steam and passenger engine,
bullet, double-deck, commuter and subway electric sets, trams and twelve wagon types.
Emergency vehicles, taxis and sporty cars came from the car kit, shop awnings and
parasols from commercial, fences, planters, paths and long driveways from suburban,
and a basic chimney and portrait solar groups from industrial. Freight trains mix
wagons; each line also runs a passenger set chosen by income tier; megacity depots
park two subway sets; trams run on embedded rails in big cities' streets. The Train
Kit has no stations, signals or crossings. Its curve pieces are not used because
lines are sampled as stretched straights. Debug captures of Albiora on 2026-11-05 showed
mixed freight wagons, a double-deck passenger set, the depot shunter, crates and cones,
side-lot fences, planters and parked cars. Trams, subway yards, solar farms, fishing
boats and the museum ship were not in any capture.
