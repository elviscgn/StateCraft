//! The campaign layer: policy, companies, lanes, diplomacy, war and long play.
use statecraft_sim::*;

fn id(w: &World, name: &str) -> CountryId {
    w.countries.iter().find(|c| c.name == name).unwrap().id
}
fn zanzibar_game() -> (Simulation, CountryId) {
    let mut w = earth_world();
    let z = id(&w, "Zanzibar");
    w.choose_nation(z).unwrap();
    (Simulation::new(w), z)
}

#[test]
fn policy_levers_are_validated_and_conserve_money() {
    let (mut sim, z) = zanzibar_game();
    let set = |sim: &mut Simulation, tax, days, tariff| {
        sim.command(Command::SetPolicy {
            actor: z,
            tax,
            spending_days: days,
            tariff,
            foreign_investment: true,
            priority: Some(Industry::Farm),
        })
    };
    assert!(set(&mut sim, 900, 60, 0).is_err());
    assert!(set(&mut sim, 200, 5, 0).is_err());
    assert!(set(&mut sim, 200, 60, 900).is_err());
    set(&mut sim, 300, 120, 200).unwrap();
    let money = sim.world.total_money();
    sim.advance(60);
    assert_eq!(sim.world.total_money(), money);
    let c = &sim.world.countries[z.0 as usize];
    assert_eq!(c.policy.tax, 300);
    assert_eq!(c.policy.priority, Some(Industry::Farm));
    persistence::validate(&sim.world).unwrap();
}

#[test]
fn companies_invest_only_at_home_and_own_their_levels() {
    let (mut sim, z) = zanzibar_game();
    sim.advance(120);
    let w = &sim.world;
    assert!(
        !w.companies.iter().any(|c| c.foreign(w)),
        "nobody invests abroad"
    );
    assert!(
        w.companies.iter().any(|c| !c.foreign(w)),
        "no domestic company"
    );
    // Ownership never exceeds what is installed, and private works cannot be
    // demolished by the state.
    persistence::validate(w).unwrap();
    let owned = w
        .companies
        .iter()
        .find(|c| c.levels > 0 && w.provinces[c.province.0 as usize].owner == z);
    if let Some(co) = owned {
        let (province, industry) = (co.province, co.industry);
        let p = &w.provinces[province.0 as usize];
        if p.industries[industry.index()] == enterprise::private_levels(w, province, industry) {
            assert!(
                sim.command(Command::Demolish {
                    actor: z,
                    province,
                    build: Build::Industry(industry)
                })
                .is_err()
            );
        }
    }
}

#[test]
fn advanced_works_need_skills() {
    let (sim, z) = zanzibar_game();
    let w = &sim.world;
    let province = w.provinces.iter().find(|p| p.owner == z).unwrap().id;
    let err = w
        .build_check(z, province, Build::Industry(Industry::ToolWorks))
        .unwrap_err();
    assert!(err.contains("skills"), "{err}");
}

#[test]
fn lanes_are_paid_infrastructure() {
    let (mut sim, z) = zanzibar_game();
    let far = id(&sim.world, "Eastasia");
    assert!(
        !sim.world
            .routes
            .iter()
            .any(|r| (r.a == z && r.b == far) || (r.b == z && r.a == far))
    );
    sim.world.countries[z.0 as usize].treasury = 50_000;
    let money = sim.world.total_money();
    let before = sim.world.countries[z.0 as usize].treasury;
    // Steel for the port works must be in a Zanzibar warehouse.
    let result = sim.command(Command::OpenLane {
        actor: z,
        partner: far,
    });
    if let Err(e) = &result {
        assert!(e.contains("steel"), "{e}");
    } else {
        assert!(sim.world.countries[z.0 as usize].treasury < before);
        assert!(sim.world.routes.iter().any(|r| r.a == z && r.b == far));
        assert!(
            sim.command(Command::OpenLane {
                actor: z,
                partner: far
            })
            .is_err()
        );
    }
    assert_eq!(sim.world.total_money(), money);
}

#[test]
fn diplomacy_needs_relations_and_aid_moves_money() {
    let (mut sim, z) = zanzibar_game();
    let far = id(&sim.world, "Eastasia");
    let act = |sim: &mut Simulation, act| {
        sim.command(Command::Diplomacy {
            actor: z,
            target: far,
            act,
        })
    };
    assert!(act(&mut sim, Act::Alliance(true)).is_err());
    sim.world.countries[z.0 as usize].treasury = 20_000;
    let money = sim.world.total_money();
    for _ in 0..4 {
        act(&mut sim, Act::Aid(2_500)).unwrap();
    }
    assert_eq!(sim.world.total_money(), money);
    assert!(geopolitics::relation(&sim.world, z, far) >= 40);
    act(&mut sim, Act::Agreement(true)).unwrap();
    assert!(
        sim.world.countries[far.0 as usize]
            .policy
            .agreements
            .contains(&z)
    );
    act(&mut sim, Act::Embargo(true)).unwrap();
    assert!(!may_trade(&sim.world, z, far));
    assert!(
        !sim.world.countries[z.0 as usize]
            .policy
            .agreements
            .contains(&far)
    );
}

#[test]
fn a_strong_army_takes_provinces_over_a_lane_and_peace_keeps_them() {
    let mut w = earth_world();
    let s = id(&w, "Swahilia");
    let z = id(&w, "Zanzibar");
    w.choose_nation(s).unwrap();
    let mut sim = Simulation::new(w);
    assert!(sim.reachable(s, z));
    sim.world.countries[s.0 as usize].army.divisions = 200;
    sim.world.countries[s.0 as usize].treasury = 200_000;
    sim.world.countries[s.0 as usize].army.equipment[Good::Warships] = 40;
    let port = sim
        .world
        .provinces
        .iter()
        .find(|p| p.owner == s && p.coastal)
        .unwrap()
        .id;
    sim.world.provinces[port.0 as usize].ports = 1;
    let home = sim
        .world
        .provinces
        .iter()
        .find(|p| p.owner == z)
        .unwrap()
        .id;
    let before = sim.world.provinces.iter().filter(|p| p.owner == z).count();
    sim.command(Command::Diplomacy {
        actor: s,
        target: z,
        act: Act::DeclareWar,
    })
    .unwrap();
    let money = sim.world.total_money();
    let attack = Command::LaunchAttack {
        actor: s,
        province: home,
    };
    // The last province earns a Last Stand before the landing can begin.
    sim.command(attack).unwrap();
    sim.advance(geopolitics::LAST_STAND_DAYS as u32 + 1);
    sim.command(attack).unwrap();
    // The player's army fights only when told to.
    sim.world
        .local_freight
        .as_mut()
        .unwrap()
        .warehouse_mut(port)
        .unwrap()
        .reserve[Good::Ammunition] = 2_000;
    sim.command(Command::SetAutoFight {
        actor: s,
        days: 120,
        permille: 1_000,
    })
    .unwrap();
    for _ in 0..120 {
        sim.step();
        if sim.world.provinces[home.0 as usize].owner == s {
            break;
        }
    }
    assert_eq!(sim.world.total_money(), money);
    let after = sim.world.provinces.iter().filter(|p| p.owner == z).count();
    assert!(after < before, "{before} -> {after}");
    if geopolitics::at_war(&sim.world, s, z) {
        sim.command(Command::Diplomacy {
            actor: s,
            target: z,
            act: Act::Peace,
        })
        .unwrap();
    }
    assert!(!geopolitics::at_war(&sim.world, s, z));
    assert_eq!(
        sim.world.provinces.iter().filter(|p| p.owner == z).count(),
        after
    );
    persistence::validate(&sim.world).unwrap();
}

#[test]
fn campaign_state_saves_and_continues_deterministically() {
    let (mut sim, _) = zanzibar_game();
    sim.advance(95);
    let saved = persistence::encode(&sim.world).unwrap();
    let mut resumed = Simulation::new(persistence::decode(&saved).unwrap());
    sim.advance(40);
    resumed.advance(40);
    assert_eq!(sim.world.checksum(), resumed.world.checksum());
    assert!(!sim.world.history.is_empty());
}

/// Twenty years of daily ticks with the player passive. Slow in debug builds
/// (about 10 minutes); run with `cargo test --test campaign -- --ignored`.
#[test]
#[ignore]
fn twenty_year_campaign_stays_consistent() {
    let (mut sim, z) = zanzibar_game();
    let money = sim.world.total_money();
    let levels = |w: &World| -> u32 {
        w.provinces
            .iter()
            .map(|p| p.industries.iter().map(|l| u32::from(*l)).sum::<u32>())
            .sum()
    };
    let start = levels(&sim.world);
    for year in 1..=20 {
        sim.advance(365);
        let w = &sim.world;
        assert_eq!(w.total_money(), money, "year {year}");
        persistence::validate(w).unwrap_or_else(|e| panic!("year {year}: {e}"));
        if year == 10 {
            let mut resumed =
                Simulation::new(persistence::decode(&persistence::encode(w).unwrap()).unwrap());
            let mut copy = Simulation::new(w.clone());
            resumed.advance(30);
            copy.advance(30);
            assert_eq!(resumed.world.checksum(), copy.world.checksum());
        }
    }
    let w = &sim.world;
    assert!(levels(w) > start, "the world kept building");
    assert!(
        w.countries
            .iter()
            .filter(|c| history::yearly_output(w, c.id) > 0)
            .count()
            > 20
    );
    assert!(w.provinces.iter().any(|p| p.owner == z));
}

#[test]
fn foreign_companies_in_old_saves_pass_to_the_host_without_moving_money() {
    let (mut sim, z) = zanzibar_game();
    let province = sim
        .world
        .provinces
        .iter()
        .find(|p| p.owner != z)
        .unwrap()
        .id;
    let host = sim.world.provinces[province.0 as usize].owner;
    let outsider = sim
        .world
        .countries
        .iter()
        .find(|c| c.id != z && c.id != host)
        .unwrap()
        .id;
    let industry = Industry::Farm;
    sim.world.companies.clear();
    for home in [outsider, host] {
        sim.world.companies.push(Company {
            home,
            province,
            industry,
            levels: 0,
            invested: 5,
            profit_month: 0,
            profit_last: 0,
            repatriated: 0,
        });
    }
    let money = sim.world.total_money();
    sim.advance(31);
    assert_eq!(sim.world.total_money(), money);
    let held: Vec<_> = sim
        .world
        .companies
        .iter()
        .filter(|c| c.province == province && c.industry == industry)
        .collect();
    assert_eq!(held.len(), 1, "the two owners merge");
    assert_eq!(held[0].home, host);
    assert!(held[0].invested >= 10);
    assert_eq!(sim.world.countries[host.0 as usize].report.repatriated, 0);
}
