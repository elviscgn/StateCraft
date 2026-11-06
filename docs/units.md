# Units and money

- **Goods:** one model unit is one **kilotonne** (1,000 t) of any good. Recipes
  are mass bills of materials, so this is the unit their inputs and outputs read
  physically. The UI shows quantities as `kt`.
- **Money:** the simulation keeps integer Crowns. The UI shows money in US dollars
  at `statecraft_sim::calibration::USD_PER_CROWN` = **$50,000 per Crown**. That rate
  was chosen because staple grains (wheat, maize, animal feed) already matched
  world prices under it. Prices display as dollars per tonne
  (`Crowns per kt x 50,000 / 1,000`).
- **People:** one simulated resident stands for 10,000 people
  (`development::PEOPLE_PER_RESIDENT`). Per-person figures divide by real people.

## Calibration status (6 November 2026)

`calibration::usd_per_tonne` holds rounded 2020s world prices for every good, and
the ignored `calibration_report` test prints each base price against them.

- Calibrated: the steel chain (iron ore, coal, limestone, pig iron, steel, tools,
  mechanical components, rails, pipes); grains by construction. Freight wagons
  are at about half the world price.
- Not yet calibrated: food processing, chemicals, electronics, vehicles,
  military goods and household consumption rates.
- **Wages and household money are not on the dollar scale yet.** Prices in
  dollars are meaningful; wages, savings and GDP per person shown in dollars are
  not yet comparable with real figures.
- In the 20-year passive Earth run after the steel change, steel ends at its
  floor price (4 Crowns/kt): supply was recalibrated before the matching demand.
- The prototype fixture maps keep their original recipes and are not calibrated.
