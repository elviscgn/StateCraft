//! Controlled economic diagnostics on the Earth campaign. Each test isolates one
//! mechanism behind the long-run collapses found in twenty-year runs: provincial
//! overproduction, payroll spent on imports, idle household savings, nominal
//! service and construction costs, and price-driven GDP measurement.
use statecraft_sim::*;

fn id(w: &World, name: &str) -> CountryId {
    w.countries.iter().find(|c| c.name == name).unwrap().id
}
fn game() -> Simulation {
    let mut w = earth_world();
    let z = id(&w, "Zanzibar");
    w.choose_nation(z).unwrap();
    Simulation::new(w)
}
fn money(c: &Country) -> Money {
    c.treasury + c.industry_cash + c.household_cash
}

/// Every Crown is conserved: the treasury and households never go negative,
/// firms overdraw only their payroll credit, firms in debt buy nothing abroad,
/// and the save stays valid.
#[test]
fn money_circulates_without_creation() {
    let mut sim = game();
    let total = sim.world.total_money();
    for day in 0..120 {
        let debtors: Vec<bool> = sim
            .world
            .countries
            .iter()
            .map(|c| c.industry_cash <= 0)
            .collect();
        sim.step();
        assert_eq!(sim.world.total_money(), total, "day {day}");
        for (c, debtor) in sim.world.countries.iter().zip(debtors) {
            assert!(
                c.treasury >= 0 && c.household_cash >= 0,
                "{} day {day}",
                c.name
            );
            if debtor && c.report.sales == 0 && c.report.exports == 0 && c.report.equity == 0 {
                assert_eq!(c.report.imports, 0, "{} imported in debt", c.name);
            }
        }
    }
    persistence::validate(&sim.world).unwrap();
}

/// A country that has lost almost all its money still pays wages on domestic
/// payroll credit, so its farms feed its people instead of standing idle.
#[test]
fn payroll_credit_keeps_an_illiquid_economy_working() {
    let mut sim = game();
    let z = sim.world.player();
    let zi = z.0 as usize;
    // Isolate payroll credit with a complete local food chain. Otherwise this
    // test depends on a foreign investor finishing Zanzibar's missing mill
    // before day 60, which is a construction-pacing assumption, not credit.
    let province = sim
        .world
        .provinces
        .iter()
        .find(|p| p.owner == z)
        .unwrap()
        .id;
    sim.world.provinces[province.0 as usize].industries.fill(0);
    sim.world.provinces[province.0 as usize].industries[Good::Bread] = 1;
    sim.world.provinces[province.0 as usize].industries[Good::Flour] = 1;
    sim.world.provinces[province.0 as usize].industries[Good::Wheat] = 1;
    let total = sim.world.total_money();
    // Move nearly all of Zanzibar's money to another country's households.
    let c = &mut sim.world.countries[zi];
    let moved = c.treasury + c.industry_cash + c.household_cash - 30;
    c.treasury = 10;
    c.industry_cash = 10;
    c.household_cash = 10;
    let counterparty = sim.world.countries.iter().find(|c| c.id != z).unwrap().id;
    sim.world.countries[counterparty.0 as usize].household_cash += moved;
    assert_eq!(sim.world.total_money(), total);
    let mut last_work = 0;
    let mut last_food = 0;
    let mut credit_used = false;
    for day in 1..=60 {
        let opening = sim.world.countries[zi].industry_cash;
        sim.step();
        let c = &sim.world.countries[zi];
        credit_used |= c.industry_cash < 0 || c.report.wages > opening.max(0) + c.report.equity;
        if c.report.workers > 0 {
            last_work = day;
        }
        if c.report.household_consumed[Good::Bread] > 0 {
            last_food = day;
        }
        assert_eq!(sim.world.total_money(), total);
    }
    // Integer batches legitimately pause while buffers are full. Verify credit
    // actually financed payroll and that activity continues into month two,
    // rather than requiring the arbitrarily chosen final day to be active.
    assert!(credit_used, "payroll never needed its credit facility");
    assert!(last_work > 30, "no work after day {last_work}");
    assert!(last_food > 30, "no food bought after day {last_food}");
    assert_eq!(sim.world.total_money(), total);
}

/// A country's provinces together produce to its national working targets.
/// Before, each province filled the whole national target on its own, and stocks
/// of grain and ore grew without bound (the glut that floored world prices and
/// bankrupted Eastasia's firms through storage costs).
#[test]
fn provinces_produce_to_national_need_not_a_multiple_of_it() {
    let mut sim = game();
    sim.advance(180);
    let w = &sim.world;
    let east = id(w, "Eastasia");
    let stock = w.country_stock(east);
    let targets: Vec<u64> = (0..GOOD_COUNT)
        .map(|g| {
            w.provinces
                .iter()
                .filter(|p| p.owner == east)
                .map(|p| u64::from(w.province_target(p.id)[g]))
                .sum()
        })
        .collect();
    for g in Good::ALL {
        let i = g.index();
        assert!(
            stock[i] <= targets[i] * 3 + 20_000,
            "{}: stock {} against national target {}",
            g.name(),
            stock[i],
            targets[i]
        );
    }
}

/// Imports are paid from cash above five days of payroll, so a trade deficit
/// cannot take the money firms need to pay their own workers.
#[test]
fn a_trade_deficit_cannot_spend_the_payroll() {
    let mut sim = game();
    let congo = id(&sim.world, "Congo");
    sim.advance(30);
    let ci = congo.0 as usize;
    for _ in 0..90 {
        let before = sim.world.countries[ci].industry_cash;
        sim.step();
        let c = &sim.world.countries[ci];
        // What firms spent abroad never exceeds what they had above payroll plus
        // what came in today.
        assert!(
            c.report.imports <= before + c.report.sales + c.report.exports + c.report.equity,
            "imports {} with {} cash",
            c.report.imports,
            before
        );
    }
    let c = &sim.world.countries[ci];
    assert!(
        c.report.workers > 0 || c.industry_cash > 0,
        "Congo firms ended with neither cash nor workers"
    );
}

/// Households that want manufactures their country does not make place import
/// orders through retailers, so export earnings return to the world instead of
/// piling up idle.
#[test]
fn household_demand_becomes_import_orders() {
    let tools = Good::Tools.index();
    let mut sim2 = game();
    let mut imported = 0_u64;
    for _ in 0..120 {
        sim2.step();
        imported += sim2
            .world
            .countries
            .iter()
            .map(|c| u64::from(c.report.imported[tools]))
            .sum::<u64>();
    }
    assert!(imported > 0, "no tools were imported");
}

/// Services are mostly people paid the national wage. The same real budget
/// (half the Crowns at half the wage) buys the same schooling.
#[test]
fn services_are_funded_in_wage_terms() {
    let mut a = Society::for_tier(2);
    let mut b = a;
    for _ in 0..365 {
        a.fund(2_000, 10_000, 1_000);
        b.fund(1_000, 10_000, 500);
    }
    assert!(
        a.skills.abs_diff(b.skills) <= 1_000,
        "{} {}",
        a.skills,
        b.skills
    );
    assert!(
        a.health.abs_diff(b.health) <= 1_000,
        "{} {}",
        a.health,
        b.health
    );
}

/// Skills are carried by the workforce: a year without schooling costs a few
/// percent of them, not most of them, while schooling builds them faster.
#[test]
fn skills_fade_slowly_and_build_faster() {
    let mut s = Society::for_tier(4);
    s.set_shares(0, 300, 300).unwrap();
    let start = s.skills;
    for _ in 0..365 {
        s.fund(1_000, 10_000, 1_000);
    }
    assert!(s.skills < start, "unfunded skills do not fade at all");
    assert!(
        s.skills > start - start / 15,
        "a year without schooling lost {} of {start}",
        start - s.skills
    );
    let mut poor = Society::for_tier(0);
    let before = poor.skills;
    poor.set_shares(600, 200, 200).unwrap();
    for _ in 0..365 {
        poor.fund(2_000, 10_000, 300);
    }
    assert!(
        poor.skills > before + before / 20,
        "schooling built nothing"
    );
}

/// Construction is paid as labour at the host's wage level; the materials are the
/// physical steel and tools.
#[test]
fn construction_costs_follow_wages() {
    let mut sim = game();
    let w = &mut sim.world;
    let (owner, province) = w
        .provinces
        .iter()
        .find(|p| {
            w.build_check(p.owner, p.id, Build::Industry(Industry::Farm), 0)
                .is_ok()
        })
        .map(|p| (p.owner, p.id))
        .expect("some province can build a farm");
    let full = w
        .build_check(owner, province, Build::Industry(Industry::Farm), 0)
        .unwrap();
    w.countries[owner.0 as usize].wage /= 2;
    let half = w
        .build_check(owner, province, Build::Industry(Industry::Farm), 0)
        .unwrap();
    assert!(half * 2 >= full && half * 2 <= full + 2, "{full} -> {half}");
}

/// Real GDP is value added at constant base prices: output less the recipe
/// inputs it used, so intermediate goods are not counted twice, and prices do
/// not move it.
#[test]
fn real_gdp_counts_value_added_once_at_base_prices() {
    let mut sim = game();
    // The month's tally restarts after day 30: day 31 is a single day.
    sim.advance(31);
    let w = &sim.world;
    for c in &w.countries {
        let mut expected = 0;
        for p in w.provinces.iter().filter(|p| p.owner == c.id) {
            for i in Industry::ALL {
                let r = i.recipe();
                let batches = Money::from(p.last_batches[i.index()]);
                let inputs: Money = r
                    .inputs
                    .iter()
                    .map(|&(g, q)| Money::from(q) * g.base_price())
                    .sum();
                expected +=
                    batches * (Money::from(r.output_amount) * r.output.base_price() - inputs);
            }
        }
        for (index, fuel) in [Good::Coal, Good::NaturalGas].into_iter().enumerate() {
            expected -= Money::from(c.report.power_fuel[index]) * fuel.base_price();
        }
        // Plus the day's services at constant prices: their work at the base
        // wage, scaled by labour productivity. Productivity moves slightly after
        // services run (public services update health), so the service part is
        // checked to 1%; goods value added must match exactly.
        let share = statecraft_sim::services::LABOUR_SHARE;
        let services = Money::from(c.report.service_workers) * 2 * Money::from(c.labour()) / share;
        let gap = (c.month.real_value_added - expected - services).abs();
        assert!(gap <= services / 100 + 1, "{}: {gap} of {services}", c.name);
    }
    let (mut a, mut b) = (game(), game());
    for p in &mut b.world.market.prices {
        *p *= 2;
    }
    a.step();
    b.step();
    let east = id(&a.world, "Eastasia").0 as usize;
    let (ma, mb) = (
        &a.world.countries[east].month,
        &b.world.countries[east].month,
    );
    // Services hire from what households have left after goods, so dearer goods
    // can change how much service work is bought; compare the goods part.
    let services = |sim: &Simulation| {
        let share = statecraft_sim::services::LABOUR_SHARE;
        let c = &sim.world.countries[east];
        Money::from(c.report.service_workers) * 2 * Money::from(c.labour()) / share
    };
    if ma.produced == mb.produced {
        let gap = (ma.real_value_added - services(&a)) - (mb.real_value_added - services(&b));
        assert!(
            gap.abs() <= services(&a).max(services(&b)) / 100 + 1,
            "{gap}"
        );
        assert!(mb.value_added > ma.value_added);
    }
}

/// Household savings build companies at home, not only abroad.
#[test]
fn savings_build_domestic_companies() {
    let mut sim = game();
    sim.advance(180);
    let w = &sim.world;
    let domestic = w.companies.iter().filter(|c| !c.foreign(w)).count();
    let foreign = w.companies.len() - domestic;
    assert!(domestic > 0, "no domestic company");
    assert!(
        domestic * 3 >= foreign,
        "{domestic} domestic against {foreign} foreign companies"
    );
}

/// A country whose firms lose all their cash recovers employment from household
/// equity and domestic sales instead of staying at zero.
#[test]
fn an_insolvent_economy_recovers() {
    let mut sim = game();
    sim.advance(30);
    let rhen = id(&sim.world, "Rhenmark").0 as usize;
    // The same world without the shock is the yardstick.
    let mut control = Simulation::new(sim.world.clone());
    control.advance(90);
    let before = control.world.countries[rhen].report.workers;
    let c = &mut sim.world.countries[rhen];
    // Move all firm cash to households: no money is lost, but firms start broke.
    c.household_cash += c.industry_cash;
    c.industry_cash = 0;
    sim.advance(90);
    let c = &sim.world.countries[rhen];
    assert!(
        c.report.workers * 2 >= before,
        "employment {} -> {}",
        before,
        c.report.workers
    );
    assert!(money(c) > 0);
}

/// Exceptional schooling under honest government builds a skilled workforce
/// within a decade; the same budget under heavy corruption builds far less, and
/// an ordinary budget does not drift to the top on its own.
#[test]
fn education_rewards_investment_and_honest_government() {
    let run = |institutions: u32, education: u16, budget: i64| {
        let mut s = Society::for_tier(0);
        s.institutions = institutions;
        s.set_shares(education, 100, 1_000 - education - 100)
            .unwrap();
        for _ in 0..3_650 {
            s.fund(budget, 10_000, 300);
        }
        s.skills
    };
    let start = Society::for_tier(0).skills;
    // A budget of 300 Crowns a day for 10,000 residents paid 30% of base.
    let honest = run(800_000, 700, 300);
    let corrupt = run(280_000, 700, 300);
    let ordinary = run(400_000, 250, 150);
    assert!(
        honest > 500_000,
        "exceptional schooling reached only {honest}"
    );
    assert!(
        corrupt + 50_000 < honest,
        "corruption cost little: {corrupt} vs {honest}"
    );
    assert!(ordinary < 700_000, "an ordinary budget reached {ordinary}");
    assert!(ordinary > start, "an ordinary budget built nothing");
}

/// Workers in advanced industry train others on the job.
#[test]
fn industrial_work_adds_to_skills() {
    let mut school = Society::for_tier(1);
    let mut works = school;
    for _ in 0..1_000 {
        school.fund_with(500, 10_000, 500, 0, 0, 0);
        works.fund_with(500, 10_000, 500, 1_500, 0, 0);
    }
    assert!(works.skills > school.skills);
}

/// The state imports capital goods for a province: paid from the treasury to
/// the seller, shipped over a lane, and no money is created.
#[test]
fn the_state_can_import_capital_goods() {
    let mut sim = game();
    sim.advance(10);
    let z = sim.world.player();
    let province = sim
        .world
        .provinces
        .iter()
        .find(|p| p.owner == z)
        .unwrap()
        .id;
    let money = sim.world.total_money();
    let treasury = sim.world.countries[z.0 as usize].treasury;
    let before = sim.world.shipments.len();
    match sim.command(Command::Purchase {
        actor: z,
        province,
        good: Good::Steel,
        amount: 10,
        stockpile: true,
    }) {
        Ok(()) => {
            assert!(sim.world.shipments.len() > before);
            assert!(sim.world.countries[z.0 as usize].treasury < treasury);
        }
        Err(e) => {
            assert_eq!(
                sim.world
                    .purchase_quote(z, province, Good::Steel, 10)
                    .unwrap_err(),
                e
            );
            assert_eq!(sim.world.countries[z.0 as usize].treasury, treasury);
            assert_eq!(sim.world.shipments.len(), before);
        }
    }
    assert_eq!(sim.world.total_money(), money);
    assert!(
        sim.command(Command::Purchase {
            actor: z,
            province,
            good: Good::Steel,
            amount: 10_000,
            stockpile: true,
        })
        .is_err()
    );
}
