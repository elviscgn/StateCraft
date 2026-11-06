//! Public services build skills, health and institutions; those set productivity.
use statecraft_sim::*;

fn id(w: &World, name: &str) -> CountryId {
    w.countries.iter().find(|c| c.name == name).unwrap().id
}

#[test]
fn developed_countries_start_more_productive_than_poor_ones() {
    let w = earth_world();
    let rich = &w.countries[id(&w, "Rhenmark").0 as usize].society;
    let poor = &w.countries[id(&w, "Congo").0 as usize].society;
    assert!(rich.active && poor.active);
    assert!(rich.labour_permille() > poor.labour_permille() + 300);
    assert!(rich.capacity_permille() > poor.capacity_permille() + 150);
    assert!(rich.corruption_ppm() < poor.corruption_ppm());
}

#[test]
fn services_conserve_money_and_report_diverted_rents() {
    let mut sim = Simulation::new(earth_world());
    let money = sim.world.total_money();
    sim.advance(30);
    assert_eq!(sim.world.total_money(), money);
    let congo = &sim.world.countries[id(&sim.world, "Congo").0 as usize];
    let r = &congo.report;
    assert!(r.public_services > 0);
    assert!(r.diverted > 0 && r.diverted < r.public_services);
    persistence::validate(&sim.world).unwrap();
}

#[test]
fn education_spending_raises_skills_and_cuts_workers_per_batch() {
    let world = earth_world();
    let zanzibar = id(&world, "Zanzibar");
    let mut schools = Simulation::new(world.clone());
    let mut none = Simulation::new(world);
    schools
        .command(Command::SetPublicServices {
            actor: zanzibar,
            education: 600,
            healthcare: 250,
            governance: 150,
        })
        .unwrap();
    none.command(Command::SetPublicServices {
        actor: zanzibar,
        education: 0,
        healthcare: 0,
        governance: 0,
    })
    .unwrap();
    schools.advance(120);
    none.advance(120);
    let a = schools.world.countries[zanzibar.0 as usize].society;
    let b = none.world.countries[zanzibar.0 as usize].society;
    // Four months: a low-skilled country builds schooling slowly at first
    // (training capacity), and unschooled skills fade slowly (retention).
    assert!(a.skills > b.skills + 15_000, "{} vs {}", a.skills, b.skills);
    assert!(a.labour_permille() > b.labour_permille());
    assert!(
        society::workers_per_batch(15, a.labour_permille())
            <= society::workers_per_batch(15, b.labour_permille())
    );
    // Same continuation after a save.
    let mut again = Simulation::new(
        persistence::decode(&persistence::encode(&schools.world).unwrap()).unwrap(),
    );
    schools.advance(30);
    again.advance(30);
    assert_eq!(schools.world, again.world);
}

#[test]
fn service_shares_are_validated_at_the_command_boundary() {
    let mut sim = Simulation::new(earth_world());
    let actor = sim.world.player();
    assert!(
        sim.command(Command::SetPublicServices {
            actor,
            education: 700,
            healthcare: 300,
            governance: 100,
        })
        .is_err()
    );
    let mut proto = Simulation::new(small_world());
    assert!(
        proto
            .command(Command::SetPublicServices {
                actor: PLAYER,
                education: 100,
                healthcare: 100,
                governance: 100,
            })
            .is_err()
    );
}
