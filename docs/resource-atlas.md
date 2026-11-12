# Earth resource catalogue

`assets/world/resource-sites.json`, built offline by `scripts/import-resources.py`,
is the only resource catalogue on the Earth map (2,698 sites). It replaced the
72-site curated atlas and the 38 East African point records in November 2026.

## Where and how much

- **Quantities follow geological endowment, not today's output.** Each commodity
  has a world pool of 1,000,000,000 gameplay units, split between real countries by
  their 2024 reserves in *USGS Mineral Commodity Summaries 2025* (CC0,
  doi:10.5066/P13XCP3R). Where a country has no published reserve, or its 20 years
  of current output would be larger, that figure is used instead. Silica and
  tantalum have no world reserve total in MCS, so they stay on output. (USGS lists
  tantalum reserves only for China, Australia and Brazil, while Congo, Rwanda and
  Nigeria mine 77% of it.) Iron and vanadium reserves are converted from
  their larger MCS units. Unmined endowment now counts: Guinea's bauxite, Morocco's
  phosphate, South Africa's manganese and Brazil's rare earths.
- **Oil, gas, coal and uranium** are not in MCS, and MRDS barely covers fuels.
  `assets/world/energy-shares.json` holds **authored, approximate** shares of world
  proven reserves (oil, gas, coal) and of identified recoverable uranium resources
  (Red Book, under USD 130/kgU), with approximate basin locations. Offshore fields
  sit on the nearest coast.
- **Mineral locations** come from the USGS Mineral Resources Data System (MRDS,
  public domain). Each record is assigned to the Earth province that contains it,
  and records merge into one site per province and commodity. Within a country, the
  share goes to its sites by a development-weighted record count: producer 6, past
  producer 3, prospect 2, occurrence 1; large deposits ×4 and medium ×2; a minor
  commodity counts half.
- **Africa is hand-checked.** 88% of MRDS records are in the United States, so
  African shares used to pile onto one or two provinces. `assets/world/african-deposits.json`
  lists 143 major mines and districts, such as Kamoa-Kakula, Simandou, Boké, Khouribga,
  Obuasi, Jwaneng, Moma and Balama. Each has an approximate position and a weight
  (major 300, large 120, notable 40). These sites only decide *where* a country's
  endowment lies, never *how much*. Each position is checked against Natural Earth
  borders. Hand-checked sites and basins are never dropped as too small.
- **Named African rare-earth deposits** are sized by their published resources
  (see below).
- A listed country with no site gets one at a representative point inside it
  (16 cases). The "other countries" share goes to sites in unlisted countries.
  Sites below 1/2000 of the pool are dropped.

Eight minerals were added in November 2026 because Africa holds much of their
endowment: platinum metals, chromium, tantalum, tin, tungsten, zirconium,
fluorspar and potash. The game now has 32 resources.

The result is deliberately unequal, as real geology is:

| Commodity | Africa's share | Leaders |
|---|---|---|
| Tantalum | 82% | Congo 42% |
| Phosphate | 81% | Maghreb 75% |
| Platinum metals | 79% | Azania 78% (Bushveld) |
| Chromium | 59% | Zambezia 33% (Great Dyke), Azania 26% |
| Cobalt | 60% | Congo 57% |
| Manganese | 38% | Azania 31% |
| Gemstones | 38% | Siberia 44%, Kalaharia 18% |
| Bauxite | 27% | Sahelia 26% |
| Graphite | 25% | Eastasia 33% |
| Uranium | 21% | Australis 29% |
| Titanium | 19% | Australis 37% |
| Rare earths | 17% | Eastasia 41%, Amazonia 19% |
| Gold | 15% | Australis and Siberia, 15% each |
| Copper | 13% | Andesia 34% |
| Oil | 7% | Arabia 39%, Amazonia 19% |
| Iron | 3% | Australis 33% |
| Coal | 1% | Laurentia 24% |

Africa really is poor in iron, coal, lead, zinc, nickel and vanadium reserves, and
the data keeps that. Congo (DRC, the Republic of Congo, the Central African
Republic and Gabon) has sites in 23 of its 44 provinces: Katanga copper and cobalt, Kivu
and Maniema coltan and gold, Kasai and CAR diamonds, Lueshe and Mabounié niobium, and
Zanaga iron. The empty ones (Équateur, Likouala, Cuvette, northern CAR) have no
well-documented deposits. Nubia has 14 of 63. Zanzibar has no sites.

## African rare earths

The production basis left Africa with two rare-earth sites (Nigeria, Madagascar) and
none of the well-known deposits. Each deposit below is now its own site, sized by
the contained oxide in its latest published resource found in November 2026. Its
discovery state separates the categories: **Proven** means an ore reserve has been
declared, **Surveyed** means a resource is defined but no reserve, and **Reported**
means an occurrence only. Quality follows grade on a log scale. Extraction difficulty
follows deposit style, from reprocessed gypsum stacks (easiest) through ionic clays,
weathered and hard-rock carbonatites and xenotime dykes, to narrow underground veins.

| Deposit | Country | Resource, contained TREO | Reserve | State |
|---|---|---|---|---|
| Kangankunde | Malawi | 261 Mt at 2.14% → 5.59 Mt | 0.69 Mt | Proven |
| Ngualla | Tanzania | 214 Mt at 2.15% → 4.60 Mt | 0.89 Mt | Proven |
| Longonjo | Angola | 313 Mt at 1.43% → 4.47 Mt | 0.67 Mt | Proven |
| Zandkopsdrift | South Africa | 43 Mt at 2.2% → 0.95 Mt | 0.79 Mt | Proven |
| Songwe Hill | Malawi | 48.5 Mt at 1.37% → 0.66 Mt | 0.21 Mt | Proven |
| Ampasindava (Tantalus) | Madagascar | 868 ppm → 0.61 Mt | none | Surveyed |
| Makuutu | Uganda | 532 Mt at 640 ppm → 0.34 Mt | 0.15 Mt | Proven |
| Monte Muambe | Mozambique | 13.6 Mt at 2.42% → 0.33 Mt | none | Surveyed |
| Glenover | South Africa | 19.5 Mt at about 1.5% → 0.30 Mt | none | Surveyed |
| Nkombwa Hill | Zambia | 21.8 Mt at 1.17% → 0.26 Mt | none | Surveyed |
| Phalaborwa stacks | South Africa | 35 Mt at 0.44% → 0.15 Mt | none | Surveyed |
| Lofdal (heavy REE) | Namibia | M+I only → 0.094 Mt | none | Surveyed |
| Steenkampskraal | South Africa | 605 kt at 14.4% → 0.087 Mt | 0.069 Mt | Proven |
| Wigu Hill | Tanzania | 3.3 Mt at 2.6% → 0.086 Mt | none | Surveyed |
| Gakara | Burundi | 12.5 kt at 55% → 0.007 Mt | none | Surveyed |
| Mrima Hill | Kenya | no compliant estimate | none | Reported, smallest size |

Each entry cites its source URL. The importer checks every position against Natural
Earth country borders and against the province mesh. Positions are approximate, to
about 10–30 km. Several deposits share a province (Kangankunde and Songwe Hill, for
example), and each keeps its own site rather than being merged.

The result: Africa holds about 17% of the world rare-earth pool, and Eastasia still
holds about 40%. Amazonia (Brazil's reserves) has about 19%, Zambezia about 6%,
Swahilia about 5% and Angola about 4%.

**Bias to know about:** named African deposits use full geological resources,
including Inferred. Every other country uses MCS *reserves*, which are a subset of
its resources. China's and Brazil's true endowment is therefore understated relative
to Africa's. Giving the largest non-African deposits (Bayan Obo, Mountain Pass, Mount
Weld, Araxá, Tomtor, Kvanefjeld and Tanbreez) the same treatment would remove the
asymmetry. All figures come from company releases as reported by trade press, not
from the primary technical reports.

## Minerals worked as another ore (12 November)

Twenty atlas minerals have no item of their own. Rather than lie idle, each is
mined as the closest ore the economy uses (`ResourceType::mined_as`); the deposit
keeps its real name and the inspector shows "Gold, mined as copper".

| Mined as | Minerals |
| --- | --- |
| Iron ore | manganese, chromium, vanadium, titanium, tungsten, niobium |
| Copper ore | zinc, lead, silver, gold, tin, platinum |
| Coal | graphite |
| Bauxite | magnesium |
| Rare-earth ore | tantalum, zirconium |
| Uranium ore | thorium |
| Phosphate rock | potash, fluorspar |
| Quartz | gemstones |

Alloy metals add their tonnes to a province's iron count. New worlds place
mines on these deposits like any other. An older save is brought up to date once
on load (`World::borrowed_ores`): iron counts grow by the alloy deposits, and
each country with deposits of a newly worked mineral but no mine on any of them
is granted one level of that ore's mine where it holds the most. The level is
granted, not built or paid for. The day-16,811 save gained 166 mines.

Limits: this is a stand-in, not a model of these metals' uses. Several target
ores were already in surplus (iron ore at half its base price, bauxite, rare
earths and phosphate below base), so their new mines mostly add supply nobody
buys. Coal stayed at its price ceiling over 90 days, so graphite is the valuable
one; copper stayed near its base price. A country that scraps its only mine on
such deposits gets another on the next load of an older save only if that save
predates the flag; current saves are never re-seeded.

## Limits

- Quantities are gameplay units that compare only within one commodity. They follow
  reserves but are not tonnages or grades. Quality and difficulty are seeded per site ID.
- MRDS was last updated in 2022 and is heavily weighted to the United States (88% of
  records). Reserve shares correct the *amounts*, and Africa has hand-checked locations, but other
  sparse regions (central Asia, the Middle East outside oil) can still have too few *locations*, putting a country's whole share on one province.
- Fuel and uranium reserve shares, basin positions and the African deposit list are
  approximations written by hand.
  They should be replaced by a sourced dataset (for example EIA international data
  or the Global Energy Monitor trackers) when one is available.
- Thorium has no production data and no sites. Commodities without a game type
  (vermiculite, cobalt-free industrial diamonds, beryllium and others) are not
  imported. Platinum metals use the MCS palladium row, which carries the combined
  platinum-group reserves.
- Only iron ore is mined by the economy. Provinces with an iron site start with a
  mine and an `iron_deposit` equal to their iron sites, as before.
- The Resources map colours each province by its strongest commodity relative to the
  richest province for that commodity, grouped into six families (energy, iron and
  steel, base metals, battery, precious, industrial).

## Rebuilding

```sh
.venv-geography/bin/python scripts/import-resources.py --fetch
```

`MCS2025_World_Data.csv` must be placed in `.cache/geography/mcs/` by hand: its
ScienceBase page is behind a browser check. The script verifies both source hashes.
Regenerating the catalogue changes starting worlds; old checkpoints keep their own
saved deposits.
