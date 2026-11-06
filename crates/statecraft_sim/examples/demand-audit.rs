//! Read-only catalogue and population-scale audit of a saved world.
//! cargo run -p statecraft_sim --example demand-audit -- CHECKPOINT YEARS
use statecraft_sim::*;
use std::{collections::BTreeMap, path::Path};
fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("checkpoint path");
    let years: u64 = args.next().unwrap_or_else(|| "20".into()).parse().unwrap();
    assert!(years > 0, "years must be positive");
    let w = persistence::load(Path::new(&path)).expect("validated checkpoint");
    let residents: u64 = w.settlements.iter().map(|s| u64::from(s.population)).sum();
    let people = residents * u64::from(w.people_per_resident);
    let stock_and_transit = w.total_goods();
    let mut rows = vec![];
    for g in Good::ALL {
        let price = w.market.prices[g];
        let household_sink = households::FOOD.iter().any(|(x, _)| *x == g)
            || households::DISCRETIONARY.iter().any(|(x, _)| *x == g)
            || [Good::Lpg, Good::Tools, Good::Clothing].contains(&g);
        let intermediate = Industry::ALL
            .iter()
            .any(|i| i.recipe_on(w.map).inputs.iter().any(|(x, _)| *x == g));
        let construction = Build::ALL.iter().any(|b| {
            [0, 3, 10]
                .iter()
                .any(|level| b.materials_on(w.map, *level)[g] > 0)
        });
        let upkeep = Industry::ALL.iter().any(|i| goods::maintenance(*i).0 == g);
        let military = geopolitics::EQUIPMENT.iter().any(|(x, _, _)| *x == g)
            || [Good::InfantryWeapons, Good::Ammunition, Good::Diesel].contains(&g);
        let wanted: u64 = w
            .countries
            .iter()
            .map(|c| u64::from(c.report.wanted[g]))
            .sum();
        let bought: u64 = w
            .countries
            .iter()
            .map(|c| u64::from(c.report.household_consumed[g]))
            .sum();
        let consumption = w.ledger.consumed[g];
        let budgets: i64 = w.countries.iter().map(|c| c.purchase_plans[g]).sum();
        let cash_units: u64 = w
            .countries
            .iter()
            .map(|c| (c.household_cash / price.max(1)).max(0) as u64)
            .sum();
        rows.push(serde_json::json!({"good":g.id(),"name":g.name(),"category":g.category().name(),"price_model_crowns_per_model_quantity":price,"reference_price":g.base_price(),"at_floor":price==(g.base_price()/4).max(1),"sinks":{"households":household_sink,"recipe_inputs":intermediate,"construction":construction,"upkeep":upkeep,"military":military},"no_modelled_sink":!household_sink&&!intermediate&&!construction&&!upkeep&&!military,"produced_cumulative":w.ledger.produced[g],"used_as_inputs_cumulative":w.ledger.recipe_inputs[g],"consumed_cumulative_including_military":consumption,"construction_and_upkeep_cumulative":w.ledger.construction[g],"traded_cumulative":w.ledger.traded[g],"stock_and_transit":stock_and_transit[g],"household_requested_final_day":wanted,"household_bought_final_day":bought,"household_unfilled_final_day":wanted.saturating_sub(bought),"household_fill_percent_final_day":if wanted==0 {None}else{Some(bought as f64*100./wanted as f64)},"purchase_intentions_hundredths_of_crown":budgets,"cash_affordable_units_before_necessities_and_buffers":cash_units,"consumed_model_quantity_per_1000_displayed_people_per_year":consumption as f64*1000./people as f64/years as f64,"consumed_model_quantity_per_1000_sim_residents_per_year":consumption as f64*1000./residents as f64/years as f64}));
    }
    let countries:Vec<_>=w.countries.iter().map(|c|{
        let residents=w.population(c.id);let persons=w.people(c.id);
        let basic=households::basic_needs(residents);
        let basket:i64=Good::ALL.iter().map(|g|i64::from(basic[*g])*w.market.prices[*g]).sum();
        serde_json::json!({"country":c.name,"sim_residents":residents,"displayed_people":persons,"household_cash":c.household_cash,"wage_permille":c.wage,"daily_wages_paid":c.report.wages,"workers_in_production":c.report.workers,"basic_basket_model_cost_per_day":basket,"thirty_day_buffer_including_wages":(basket+c.report.wages.max(0))*30,"unmet_food_final_day":c.report.unmet_food,"real_goods_gdp":history::yearly_real_gdp(&w,c.id),"real_goods_gdp_per_displayed_person":history::yearly_real_gdp(&w,c.id) as f64/persons.max(1) as f64})
    }).collect();
    let mut summary = BTreeMap::new();
    summary.insert("day", serde_json::json!(w.day));
    summary.insert("sim_residents", serde_json::json!(residents));
    summary.insert("displayed_people", serde_json::json!(people));
    summary.insert(
        "people_per_resident",
        serde_json::json!(w.people_per_resident),
    );
    summary.insert(
        "nominal_food_quantity_per_displayed_person_per_day",
        serde_json::json!(residents as f64 / 100. / people as f64),
    );
    summary.insert(
        "food_grams_if_labels_are_literal_tonnes_per_person_per_day",
        serde_json::json!(residents as f64 / 100. * 1_000_000. / people as f64),
    );
    println!("{}",serde_json::to_string_pretty(&serde_json::json!({"summary":summary,"countries":countries,"catalogue":rows,"units_warning":"Model residents are population cohorts. Goods/money have no corresponding physical scaling metadata; device masses and durable ownership/replacement are not modelled. Physical per-person comparisons are not calibrated."})).unwrap());
}
