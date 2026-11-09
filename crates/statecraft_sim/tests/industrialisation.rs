use statecraft_sim::{industrialisation::*, *};

fn fixture() -> World {
    let mut w = small_world();
    w.map = MapKind::Earth;
    for c in &mut w.countries {
        c.ai = false;
        c.trade_open = false;
        c.stock.fill(0);
    }
    for p in &mut w.provinces {
        p.industries.fill(0);
        p.construction = None;
    }
    w.countries[0].society.skills = 1_000_000;
    w.countries[0].society.active = true;
    w.countries[0].treasury = 1_000_000;
    w.countries[0].industry_cash = 1_000_000;
    w.countries[0].stock = PerGood::with(&[(Good::Steel, 1800), (Good::Bread, 1800)]);
    w.provinces[0].road_access = 1;
    w.provinces[0].industrial_parks = 1;
    w.provinces[0].universities = 1;
    w.provinces[0].energy = 1000;
    w.countries[0].progress.industry.tracked = true;
    campaign_logistics::migrate_earth(&mut w).unwrap();
    w
}
#[test]
fn money_imported_equipment_high_skills_and_waiting_do_not_unlock_a_fab() {
    let mut sim = Simulation::new(fixture());
    let before = sim.world.clone();
    let result = sim.command(Command::Build {
        actor: CountryId(0),
        province: ProvinceId(0),
        build: Build::Industry(Industry(Good::Semiconductors)),
    });
    assert!(result.unwrap_err().contains("720 days"));
    assert_eq!(sim.world, before);
    for _ in 0..190 {
        sim.step();
    }
    assert_eq!(
        experience(&sim.world, CountryId(0)),
        Experience {
            tracked: true,
            ..Default::default()
        }
    );
    assert!(
        sim.world
            .build_site_quote(
                CountryId(0),
                ProvinceId(0),
                Build::Industry(Industry(Good::Cars)),
                geopolitics::KNOW_HOW
            )
            .unwrap_err()
            .contains("180 days")
    );
}
#[test]
fn every_stage_is_checked_by_public_and_foreign_build_validation() {
    let mut w = fixture();
    let actor = CountryId(0);
    let site = ProvinceId(0);
    let car = Build::Industry(Industry(Good::Cars));
    w.countries[0].progress.industry.engineering_days = ADVANCED_DAYS;
    assert!(w.build_site_quote(actor, site, car, 0).is_ok());
    w.provinces[0].industrial_parks = 0;
    assert!(
        w.build_site_quote(actor, site, car, geopolitics::KNOW_HOW)
            .unwrap_err()
            .contains("industrial park")
    );
    w.provinces[0].industrial_parks = 1;
    let fab = Build::Industry(Industry(Good::Semiconductors));
    w.countries[0].progress.industry.engineering_days = FRONTIER_DAYS;
    assert!(
        w.build_site_quote(actor, site, fab, 0)
            .unwrap_err()
            .contains("electronics")
    );
    w.countries[0].progress.industry.electronics_days = ELECTRONICS_DAYS;
    w.provinces[0].universities = 0;
    assert!(
        w.build_site_quote(actor, site, fab, 0)
            .unwrap_err()
            .contains("university")
    );
    w.provinces[0].universities = 1;
    w.provinces[0].energy = 10;
    assert!(
        w.build_site_quote(actor, site, fab, 0)
            .unwrap_err()
            .contains("MW")
    );
    w.provinces[0].energy = 1000;
    assert!(w.build_site_quote(actor, site, fab, 0).is_ok());
}
#[test]
fn actual_engineering_output_accumulates_once_per_day_and_continues_exactly() {
    let mut w = fixture();
    w.provinces[0].industries[Good::Tools] = 1;
    w.market.prices[Good::Tools] *= 4;
    let goods = w.total_goods();
    let money = w.total_money();
    let mut sim = Simulation::new(w);
    let mut counted = 0;
    for _ in 0..45 {
        sim.step();
        if sim.world.countries[0].report.produced[Good::Tools] > 0 {
            counted += 1;
        }
        assert_eq!(
            sim.world.countries[0].progress.industry.engineering_days,
            counted
        );
        assert_eq!(sim.world.countries[0].progress.industry.electronics_days, 0);
    }
    assert!(counted > 20);
    let mut restored =
        Simulation::new(serde_json::from_str(&serde_json::to_string(&sim.world).unwrap()).unwrap());
    for _ in 0..12 {
        sim.step();
        restored.step();
        assert_eq!(sim.world, restored.world);
    }
    assert_eq!(sim.world.total_money(), money);
    for g in Good::ALL {
        assert_eq!(
            goods[g] + sim.world.ledger.produced[g],
            sim.world.total_goods()[g]
                + sim.world.ledger.recipe_inputs[g]
                + sim.world.ledger.consumed[g]
                + sim.world.ledger.construction[g]
                + sim.world.ledger.spoiled[g]
        );
    }
    let mut invalid = sim.world;
    invalid.countries[0].progress.industry.engineering_days = FRONTIER_DAYS + 1;
    assert!(persistence::validate(&invalid).is_err());
}
#[test]
fn zanzibar_starts_without_inherited_frontier_expertise() {
    let w = earth_world();
    assert_eq!(
        experience(&w, w.player()),
        Experience {
            tracked: true,
            ..Default::default()
        }
    );
    assert!(
        w.countries
            .iter()
            .any(|c| experience(&w, c.id).engineering_days == FRONTIER_DAYS)
    );
}
