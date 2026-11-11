use statecraft_sim::{
    projects::{self, Task},
    *,
};

fn reconcile(w: &World, initial: PerGood<u64>, money: Money) {
    persistence::validate(w).unwrap();
    assert_eq!(w.total_money(), money);
    for g in Good::ALL {
        assert_eq!(
            initial[g] + w.ledger.produced[g],
            w.total_goods()[g]
                + w.ledger.recipe_inputs[g]
                + w.ledger.consumed[g]
                + w.ledger.construction[g]
                + w.ledger.spoiled[g],
            "{}",
            g.name()
        );
    }
}

#[test]
fn reading_the_project_never_changes_rules_or_saved_state() {
    let mut observed = Simulation::new(earth_world());
    let mut control = Simulation::new(observed.world.clone());
    let initial = persistence::encode(&observed.world).unwrap();
    let project = projects::zanzibar(&observed.world).unwrap();
    assert_eq!(
        project.task,
        Task::Build(Build::Industry(Industry(Good::Limestone)))
    );
    assert_eq!(project.completed, [true, false, false, false, false]);
    assert_eq!(persistence::encode(&observed.world).unwrap(), initial);
    for _ in 0..35 {
        let _ = projects::zanzibar(&observed.world);
        observed.step();
        control.step();
        assert_eq!(observed.world, control.world);
    }
    let mut restored = Simulation::new(
        persistence::decode(&persistence::encode(&observed.world).unwrap()).unwrap(),
    );
    assert_eq!(
        projects::zanzibar(&observed.world),
        projects::zanzibar(&restored.world)
    );
    for _ in 0..10 {
        observed.step();
        restored.step();
        assert_eq!(observed.world, restored.world);
    }
}

// Route points are test geometry only; the public command still checks land,
// paid materials and ownership. Native placement additionally snaps real buildings.
fn route_points(w: &World, province: ProvinceId) -> Vec<plant_freight::Point> {
    let p = &w.provinces[province.0 as usize];
    let ring = &p.geometry[0].rings[0];
    let (minx, maxx) = (
        ring.iter().map(|p| p[0]).min().unwrap(),
        ring.iter().map(|p| p[0]).max().unwrap(),
    );
    let (miny, maxy) = (
        ring.iter().map(|p| p[1]).min().unwrap(),
        ring.iter().map(|p| p[1]).max().unwrap(),
    );
    for x in 1..40 {
        for y in 1..40 {
            let q = [minx + (maxx - minx) * x / 40, miny + (maxy - miny) * y / 40];
            let b = [q[0] + 400, q[1] + 400];
            if p.geometry.iter().any(|p| p.contains(q) && p.contains(b)) {
                return vec![
                    plant_freight::Point {
                        x: q[0] / 4,
                        z: -q[1] / 4,
                    },
                    plant_freight::Point {
                        x: b[0] / 4,
                        z: -b[1] / 4,
                    },
                ];
            }
        }
    }
    panic!("no inland test segment");
}
fn order(sim: &mut Simulation, province: ProvinceId, materials: Inventory) {
    let actor = sim.world.player();
    for good in Good::ALL {
        let have = u64::from(sim.world.province_stock(province)[good])
            + u64::from(sim.world.province_reserve(province)[good])
            + sim.world.province_incoming(province, good);
        let amount = u64::from(materials[good]).saturating_sub(have).min(500) as u32;
        if amount > 0 {
            let _ = sim.command(Command::Purchase {
                actor,
                province,
                good,
                amount,
                stockpile: true,
            });
        }
    }
}
#[test]
fn normal_zanzibar_can_fund_the_harbour_and_supply_its_construction_industry() {
    let mut sim = Simulation::new(earth_world());
    let goods = sim.world.total_goods();
    let money = sim.world.total_money();
    let actor = sim.world.player();
    let province = projects::zanzibar(&sim.world).unwrap().province;
    let mut imports = false;
    for _ in 0..220 {
        let project = projects::zanzibar(&sim.world).unwrap();
        match project.task {
            Task::Build(build) => {
                assert!(!matches!(
                    build,
                    Build::Industry(Industry(Good::Wheat | Good::Flour | Good::Bread))
                ));
                if sim.world.build_quote(actor, province, build).is_ok() {
                    sim.command(Command::Build {
                        actor,
                        province,
                        build,
                    })
                    .unwrap();
                } else if sim
                    .world
                    .build_site_quote(actor, province, build, 0)
                    .is_ok()
                {
                    let materials = build.materials_on(
                        sim.world.map,
                        sim.world.provinces[province.0 as usize].level_of(build),
                    );
                    order(&mut sim, province, materials);
                }
            }
            Task::Connect => {
                let mode = plant_freight::Mode::Road;
                order(&mut sim, province, mode.materials());
                let t = sim
                    .world
                    .plant_freight
                    .depots
                    .iter()
                    .find(|d| {
                        d.terminal.province == province
                            && d.requires_connection
                            && !sim.world.plant_freight.connected(
                                d.terminal,
                                plant_freight::PlantFreight::hub(province),
                                actor,
                            )
                    })
                    .unwrap()
                    .terminal;
                let mut points = route_points(&sim.world, province);
                if let Some(r) = sim.world.plant_freight.routes.first() {
                    points[0] = r.points[0];
                }
                let _ = sim.build_plant_route(
                    actor,
                    plant_freight::PlantFreight::hub(province),
                    t,
                    mode,
                    points,
                );
            }
            _ => {}
        }
        sim.step();
        imports |= sim.world.countries[actor.0 as usize].report.imports > 0;
        reconcile(&sim.world, goods, money);
        let completed = projects::zanzibar(&sim.world).unwrap().completed;
        if completed[0] && completed[1] && imports {
            break;
        }
    }
    let project = projects::zanzibar(&sim.world).unwrap();
    assert!(
        project.completed[0] && project.completed[1],
        "day {}: {project:?}",
        sim.world.day
    );
    assert!(imports);
    let restored = persistence::decode(&persistence::encode(&sim.world).unwrap()).unwrap();
    assert_eq!(projects::zanzibar(&restored), Some(project));
}

#[test]
fn imported_stock_is_not_a_production_achievement_and_foreign_inspection_is_safe() {
    let mut world = earth_world();
    assert!(world.country_stock(world.player())[Good::Bread] > 0);
    assert!(!projects::zanzibar(&world).unwrap().completed[4]);
    let other = world
        .countries
        .iter()
        .find(|c| c.name == "Congo")
        .unwrap()
        .id;
    world.lead(other).unwrap();
    assert!(projects::zanzibar(&world).is_none());
    assert!(projects::zanzibar(&small_world()).is_none());
}
