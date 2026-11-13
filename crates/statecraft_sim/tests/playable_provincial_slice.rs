use statecraft_sim::PerGood;
use statecraft_sim::{
    Build, Command, CountryId, Good, Industry, ProvinceId, Simulation, persistence,
    provincial_slice_world,
};
const OWNER: CountryId = CountryId(0);
const SOURCE: ProvinceId = ProvinceId(1);
const DEST: ProvinceId = ProvinceId(0);

fn build_chain(sim: &mut Simulation) {
    for (province, industry) in [(SOURCE, Industry::SteelWorks), (DEST, Industry::ToolWorks)] {
        sim.command(Command::Build {
            actor: OWNER,
            province,
            build: Build::Industry(industry),
        })
        .unwrap();
    }
    sim.advance(5);
}
fn batches(sim: &Simulation) -> u32 {
    sim.world.provinces[0].last_batches[Industry::ToolWorks.index()]
}
fn reconcile(sim: &Simulation, initial: PerGood<u64>, money: i64) {
    persistence::validate(&sim.world).unwrap();
    assert_eq!(sim.world.total_money(), money);
    for good in Good::ALL {
        let g = good.index();
        assert_eq!(
            initial[g] + sim.world.ledger.produced[g],
            sim.world.total_goods()[g]
                + sim.world.ledger.recipe_inputs[g]
                + sim.world.ledger.consumed[g]
                + sim.world.ledger.construction[g]
        );
    }
}
#[test]
fn constructed_chain_delays_disconnects_expands_and_replays() {
    let mut sim = Simulation::new(provincial_slice_world());
    let initial = sim.world.total_goods();
    let money = sim.world.total_money();
    build_chain(&mut sim);
    assert_eq!(batches(&sim), 0);
    assert_eq!(sim.world.ledger.construction[Good::Steel.index()], 12);
    assert_eq!(sim.world.ledger.construction[Good::Tools.index()], 4);
    assert!(sim.world.provinces[1].last_batches[Industry::SteelWorks.index()] > 0);
    sim.dispatch_local(OWNER, SOURCE, DEST, Good::Steel, 2)
        .unwrap();
    let unchanged = sim.world.clone();
    // All goods and both directions share the same daily capacity.
    assert!(
        sim.dispatch_local(OWNER, DEST, SOURCE, Good::Wheat, 1)
            .is_err()
    );
    assert_eq!(sim.world, unchanged);
    sim.command(Command::SetLocalLink {
        actor: OWNER,
        link: 0,
        open: false,
    })
    .unwrap();
    let mut resumed =
        Simulation::new(persistence::decode(&persistence::encode(&sim.world).unwrap()).unwrap());
    for expected in [0, 1, 0] {
        sim.step();
        resumed.step();
        assert_eq!(sim.world, resumed.world);
        assert_eq!(batches(&sim), expected);
        reconcile(&sim, initial, money);
    }
    let unchanged = sim.world.clone();
    assert!(
        sim.dispatch_local(OWNER, SOURCE, DEST, Good::Steel, 2)
            .is_err()
    );
    assert_eq!(sim.world, unchanged);
    sim.command(Command::UpgradeLocalLink {
        actor: OWNER,
        link: 0,
    })
    .unwrap();
    assert_eq!(
        sim.world.local_freight.as_ref().unwrap().links()[0].capacity,
        4
    );
    sim.command(Command::SetLocalLink {
        actor: OWNER,
        link: 0,
        open: true,
    })
    .unwrap();
    sim.dispatch_local(OWNER, SOURCE, DEST, Good::Steel, 4)
        .unwrap();
    sim.step();
    assert_eq!(batches(&sim), 0);
    sim.step();
    assert_eq!(batches(&sim), 2);
    reconcile(&sim, initial, money);
    // Long enough to encounter working-buffer/storage and household constraints.
    for _ in 0..90 {
        sim.step();
        reconcile(&sim, initial, money);
    }
}
#[test]
fn corridor_commands_validate_ownership_funds_and_local_materials_atomically() {
    let mut sim = Simulation::new(provincial_slice_world());
    for command in [
        Command::SetLocalLink {
            actor: CountryId(1),
            link: 0,
            open: false,
        },
        Command::UpgradeLocalLink {
            actor: CountryId(1),
            link: 0,
        },
        Command::UpgradeLocalLink {
            actor: OWNER,
            link: usize::MAX,
        },
    ] {
        let before = sim.world.clone();
        assert!(sim.command(command).is_err());
        assert_eq!(before, sim.world);
    }
    sim.world.countries[0].treasury = 0;
    let before = sim.world.clone();
    assert!(
        sim.command(Command::UpgradeLocalLink {
            actor: OWNER,
            link: 0
        })
        .is_err()
    );
    assert_eq!(before, sim.world);
    sim.world.countries[0].treasury = 8000;
    // Building works at both ends uses the steel and tools either end could
    // have supplied to the corridor.
    for (province, industry) in [(SOURCE, Industry::SteelWorks), (DEST, Industry::ToolWorks)] {
        sim.command(Command::Build {
            actor: OWNER,
            province,
            build: Build::Industry(industry),
        })
        .unwrap();
    }
    let before = sim.world.clone();
    assert!(
        sim.command(Command::UpgradeLocalLink {
            actor: OWNER,
            link: 0
        })
        .is_err()
    );
    assert_eq!(before, sim.world);
}

#[test]
fn local_steel_production_reports_real_power_and_cash_shortages() {
    use statecraft_sim::Bottleneck;
    let mut built = Simulation::new(provincial_slice_world());
    build_chain(&mut built);
    // Residents are not a cap: plants hire the crews they run.
    for shortage in [Bottleneck::Power, Bottleneck::Cash] {
        let mut world = built.world.clone();
        match shortage {
            Bottleneck::Power => world.provinces[1].energy = 0,
            Bottleneck::Cash => {
                world.countries[0].industry_cash = 0;
                world.countries[0].household_cash = 0;
            }
            _ => unreachable!(),
        }
        let initial = world.total_goods();
        let ledger = world.ledger.clone();
        let money = world.total_money();
        let mut sim = Simulation::new(world);
        sim.step();
        assert_eq!(
            sim.world.provinces[1].last_batches[Industry::SteelWorks.index()],
            0
        );
        assert_eq!(
            sim.world.provinces[1].status[Industry::SteelWorks.index()],
            shortage
        );
        assert_eq!(sim.world.total_money(), money);
        for good in Good::ALL {
            let g = good.index();
            assert_eq!(
                initial[g] + sim.world.ledger.produced[g] - ledger.produced[g],
                sim.world.total_goods()[g] + sim.world.ledger.recipe_inputs[g]
                    - ledger.recipe_inputs[g]
                    + sim.world.ledger.consumed[g]
                    - ledger.consumed[g]
            );
        }
        persistence::validate(&sim.world).unwrap();
    }
}

#[test]
fn previous_local_ruleset_preserves_valid_construction_and_rejects_invalid_closures() {
    let mut sim = Simulation::new(provincial_slice_world());
    sim.command(Command::Build {
        actor: OWNER,
        province: SOURCE,
        build: Build::Industry(Industry::SteelWorks),
    })
    .unwrap();
    let mut save: serde_json::Value =
        serde_json::from_str(&persistence::encode(&sim.world).unwrap()).unwrap();
    save["ruleset"] = "foundation-local-freight-3".into();
    let mut expected = sim.world.clone();
    for p in &mut expected.provinces {
        p.industries.swap(1, 2);
        p.status.swap(1, 2);
        p.last_batches.swap(1, 2);
        p.neglected.swap(1, 2);
    }
    assert_eq!(persistence::decode(&save.to_string()).unwrap(), expected);
    save["ruleset"] = "foundation-local-freight-5".into();
    save["world"]["local_freight"]["closed_links"] = serde_json::json!([100]);
    assert!(persistence::decode(&save.to_string()).is_err());
    save["world"]["local_freight"]["closed_links"] = serde_json::json!([0, 0]);
    assert!(persistence::decode(&save.to_string()).is_err());
}
