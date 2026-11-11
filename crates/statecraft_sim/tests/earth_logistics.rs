use statecraft_sim::*;

fn country(w: &World, name: &str) -> CountryId {
    w.countries.iter().find(|c| c.name == name).unwrap().id
}
fn reconcile(w: &World, initial: PerGood<u64>, money: Money) {
    persistence::validate(w).unwrap();
    assert_eq!(w.total_money(), money);
    for (g, quantity) in initial.iter().enumerate() {
        assert_eq!(
            *quantity + w.ledger.produced[g],
            w.total_goods()[g]
                + w.ledger.recipe_inputs[g]
                + w.ledger.consumed[g]
                + w.ledger.construction[g]
                + w.ledger.spoiled[g],
            "good {g}"
        );
    }
}
#[test]
fn default_earth_has_paid_imports_domestic_freight_and_ai_investment() {
    let mut world = earth_world();
    // This trade fixture starts after a port is installed; the new campaign does not.
    world.provinces[0].ports = 1;
    let congo = country(&world, "Congo");
    let zanzibar = country(&world, "Zanzibar");
    assert!(world.provincial_campaign());
    assert_eq!(
        world.provinces.len(),
        world.local_freight.as_ref().unwrap().warehouses().len()
    );
    assert!(world.countries.iter().all(|c| c.stock == PerGood::splat(0)));
    let goods = world.total_goods();
    let money = world.total_money();
    let mut sim = Simulation::new(world);
    let mut domestic = false;
    let mut imports = false;
    let mut delivered = false;
    let mut investment = false;
    let mut due = vec![];
    for _ in 0..90 {
        sim.step();
        reconcile(&sim.world, goods, money);
        domestic |= sim
            .world
            .local_freight
            .as_ref()
            .unwrap()
            .cargo()
            .iter()
            .any(|c| c.owner == congo);
        for s in sim.world.shipments.iter().filter(|s| s.to == zanzibar) {
            assert_eq!(s.to_province, Some(ProvinceId(0)));
            assert!(s.from_province.is_some());
            imports = true;
            due.push(s.arrives);
        }
        delivered |= due.contains(&sim.world.day);
        investment |= sim
            .world
            .provinces
            .iter()
            .any(|p| sim.world.countries[p.owner.0 as usize].ai && p.construction.is_some());
    }
    assert!(domestic, "normal Congo must move physical goods");
    assert!(
        imports && delivered,
        "normal Zanzibar must buy and receive provincial imports"
    );
    assert!(investment, "normal AI must commission funded projects");
    assert!(sim.world.ledger.construction.iter().sum::<u64>() > 0);
    let mut restored =
        Simulation::new(persistence::decode(&persistence::encode(&sim.world).unwrap()).unwrap());
    for _ in 0..30 {
        sim.step();
        restored.step();
        assert_eq!(sim.world, restored.world);
        reconcile(&sim.world, goods, money);
    }
}
#[test]
fn legacy_earth_migration_preserves_paid_cargo_jobs_goods_and_accounts() {
    let mut legacy = earth_world();
    for i in 0..legacy.countries.len() {
        legacy.countries[i].stock = legacy.country_stock(CountryId(i as u16)).map(|n| n as u32);
    }
    legacy.local_freight = None;
    let mut sim = Simulation::new(legacy);
    sim.command(Command::Build {
        actor: CountryId(0),
        province: ProvinceId(0),
        build: Build::Industry(Industry::Farm),
    })
    .unwrap();
    sim.step();
    assert!(!sim.world.shipments.is_empty());
    assert!(sim.world.provinces[0].construction.is_some());
    let money = sim.world.total_money();
    let goods = sim.world.total_goods();
    let old = sim.world.clone();
    let raw = persistence::encode(&old).unwrap();
    assert!(raw.contains("foundation-2"));
    let migrated = persistence::decode(&raw).unwrap();
    assert!(migrated.provincial_campaign());
    assert_eq!(migrated.total_goods(), goods);
    assert_eq!(migrated.total_money(), money);
    assert_eq!(migrated.ledger, old.ledger);
    assert_eq!(migrated.provinces, old.provinces);
    for (a, b) in migrated.shipments.iter().zip(&old.shipments) {
        assert_eq!(
            (a.from, a.to, a.amount, a.departed, a.arrives),
            (b.from, b.to, b.amount, b.departed, b.arrives)
        );
        assert!(a.to_province.is_some());
    }
    let encoded = persistence::encode(&migrated).unwrap();
    assert!(encoded.contains("earth-provincial-12"));
    assert_eq!(persistence::decode(&encoded).unwrap(), migrated);
}
#[test]
fn normal_congo_commands_are_local_paid_and_capacity_limited() {
    let mut sim = Simulation::new(earth_world());
    let actor = country(&sim.world, "Congo");
    sim.world.lead(actor).unwrap();
    // These are logistics checks: a trained workforce lets Congo build tool works,
    // which otherwise need 30% national skills.
    sim.world.countries[actor.0 as usize].society.skills = 500_000;
    sim.command(Command::SetAutoFreight {
        actor,
        enabled: false,
    })
    .unwrap();
    let link = sim
        .world
        .local_freight
        .as_ref()
        .unwrap()
        .links()
        .iter()
        .position(|l| sim.world.provinces[l.a.0 as usize].owner == actor)
        .unwrap();
    let route = sim.world.local_freight.as_ref().unwrap().links()[link].clone();
    let goods = sim.world.total_goods();
    let money = sim.world.total_money();
    let destination = route.b;
    let build = Build::Industry(Industry::ToolWorks);
    assert!(
        sim.command(Command::Build {
            actor,
            province: destination,
            build
        })
        .is_err(),
        "national reserves cannot fund remote materials"
    );
    sim.dispatch_local(actor, route.a, route.b, Good::Steel, 6)
        .unwrap();
    sim.dispatch_local(actor, route.a, route.b, Good::Cement, 2)
        .unwrap();
    sim.dispatch_local(actor, route.a, route.b, Good::Tools, 2 + route.travel_days)
        .unwrap();
    assert_eq!(
        sim.world.province_stock(destination)[Good::Steel.index()],
        0
    );
    sim.command(Command::SetLocalLink {
        actor,
        link,
        open: false,
    })
    .unwrap();
    let unchanged = sim.world.clone();
    assert!(
        sim.dispatch_local(actor, route.a, route.b, Good::Steel, 1)
            .is_err()
    );
    assert_eq!(unchanged, sim.world);
    for _ in 0..route.travel_days {
        sim.step();
        reconcile(&sim.world, goods, money);
    }
    // Existing steel works can immediately use delivered steel only in their own recipe
    // chains; reserve imports may also arrive. The construction validator is authoritative.
    sim.command(Command::SetLocalLink {
        actor,
        link,
        open: true,
    })
    .unwrap();
    let before = sim.world.clone();
    sim.command(Command::Build {
        actor,
        province: destination,
        build,
    })
    .unwrap();
    assert_eq!(
        sim.world.ledger.construction[Good::Steel.index()],
        before.ledger.construction[Good::Steel.index()] + 6
    );
    reconcile(&sim.world, goods, money);
}

#[test]
fn normal_congo_builds_a_cross_province_chain_and_recovers_after_disconnection() {
    // Normal Earth topology/capital, with an explicit route-material fixture
    // reserve counted before the conservation baseline. This regression isolates
    // cross-province disconnection and paid local freight; public procurement is
    // checked separately, including in the normal Zanzibar project.
    let mut sim = Simulation::new(earth_world());
    let actor = country(&sim.world, "Congo");
    sim.world.lead(actor).unwrap();
    // These are logistics checks: a trained workforce lets Congo build tool works,
    // which otherwise need 30% national skills.
    sim.world.countries[actor.0 as usize].society.skills = 500_000;
    sim.command(Command::SetTrade { actor, open: false })
        .unwrap();
    sim.command(Command::SetAutoFreight {
        actor,
        enabled: false,
    })
    .unwrap();
    let residents_of = |w: &World, p: ProvinceId| -> u32 {
        w.settlements
            .iter()
            .filter(|s| s.province == p)
            .map(|s| s.population)
            .sum()
    };
    let link = sim
        .world
        .local_freight
        .as_ref()
        .unwrap()
        .links()
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            // The national hub supplies a spoke that already mines iron (Congo
            // starts with no smelting of its own).
            let spoke = &sim.world.provinces[l.b.0 as usize];
            sim.world.provinces[l.a.0 as usize].owner == actor
                && spoke.industries[Industry::Mine.index()] > 0
        })
        // The least-populated such spoke keeps the order within one day's capacity.
        .min_by_key(|(i, l)| (residents_of(&sim.world, l.b), *i))
        .map(|(i, _)| i)
        .unwrap();
    let route = sim.world.local_freight.as_ref().unwrap().links()[link].clone();
    // The tool works goes in the spoke, whose warehouse starts empty; the hub
    // holds the country's steel and supplies it over the corridor.
    let (tools, steel) = (route.b, route.a);
    // Plants run against open orders: Congo's households keep asking for more
    // tools than its warehouses hold, so the tool works runs whenever it has steel.
    let want = |sim: &mut Simulation| {
        sim.world.countries[actor.0 as usize].demand[Good::Tools.index()] = 20_000;
    };
    // Author only the road materials and protected factory tools before the
    // baseline; none are added by the economy, construction or a test observer.
    let mut reserve = sim.world.province_reserve(tools);
    reserve[Good::Concrete] += 2;
    reserve[Good::Tools] += 3;
    let mut authored = serde_json::to_value(&sim.world).unwrap();
    authored["local_freight"]["warehouses"][tools.0 as usize]["reserve"] =
        serde_json::to_value(reserve).unwrap();
    sim.world = serde_json::from_value(authored).unwrap();
    let money = sim.world.total_money();
    let initial = sim.world.total_goods();
    // Fund the corridor while its construction stock is available. The new
    // industrial build takes months; households and maintenance legitimately
    // consume the unreserved market tools during that wait.
    sim.command(Command::UpgradeLocalLink { actor, link })
        .unwrap();
    // Construction materials travel first: six steel, two cement, two tools, plus
    // what the spoke's households buy on the day the cargo lands (one tool per 500
    // residents).
    let residents: u32 = sim
        .world
        .settlements
        .iter()
        .filter(|s| s.province == tools)
        .map(|s| s.population)
        .sum();
    let eaten = residents.div_ceil(500);
    sim.dispatch_local(actor, steel, tools, Good::Steel, 6)
        .unwrap();
    sim.dispatch_local(actor, steel, tools, Good::Cement, 2)
        .unwrap();
    sim.dispatch_local(actor, steel, tools, Good::Tools, 2 + eaten)
        .unwrap();
    sim.advance(route.travel_days);
    let delivery = sim
        .world
        .shipments
        .iter()
        .filter(|s| s.to_province == Some(tools))
        .map(|s| s.arrives)
        .max()
        .unwrap_or(sim.world.day);
    while sim.world.day < delivery {
        sim.step();
    }
    sim.command(Command::Build {
        actor,
        province: tools,
        build: Build::Industry(Industry::ToolWorks),
    })
    .unwrap();
    for _ in 0..Build::Industry(Industry::ToolWorks).days_on(MapKind::Earth) + 3 {
        want(&mut sim);
        sim.step();
    }
    assert_eq!(
        sim.world.provinces[tools.0 as usize].last_batches[Industry::ToolWorks.index()],
        0
    );
    // The route materials were bought and reserved before the construction wait.
    let p = &sim.world.provinces[tools.0 as usize];
    let mut points = vec![];
    'land: for poly in &p.geometry {
        let ring = &poly.rings[0];
        let minx = ring.iter().map(|q| q[0]).min().unwrap();
        let maxx = ring.iter().map(|q| q[0]).max().unwrap();
        let miny = ring.iter().map(|q| q[1]).min().unwrap();
        let maxy = ring.iter().map(|q| q[1]).max().unwrap();
        for x in 1..40 {
            for y in 1..40 {
                let a = [minx + (maxx - minx) * x / 40, miny + (maxy - miny) * y / 40];
                let b = [a[0] + 400, a[1] + 400];
                if poly.contains(a) && poly.contains(b) {
                    points = vec![
                        plant_freight::Point {
                            x: a[0] / 4,
                            z: -a[1] / 4,
                        },
                        plant_freight::Point {
                            x: b[0] / 4,
                            z: -b[1] / 4,
                        },
                    ];
                    break 'land;
                }
            }
        }
    }
    assert!(!points.is_empty());
    let terminal = plant_freight::Terminal {
        province: tools,
        industry: Some(Industry::ToolWorks),
        unit: 0,
        workshop: false,
    };
    sim.build_plant_route(
        actor,
        plant_freight::PlantFreight::hub(tools),
        terminal,
        plant_freight::Mode::Road,
        points,
    )
    .unwrap();
    let local_days = u32::from(sim.world.plant_freight.routes.last().unwrap().days);
    // One model unit of steel is one batch; warehouse arrival still needs last-mile delivery.
    sim.dispatch_local(actor, steel, tools, Good::Steel, 1)
        .unwrap();
    sim.command(Command::SetLocalLink {
        actor,
        link,
        open: false,
    })
    .unwrap();
    let mut restored =
        Simulation::new(persistence::decode(&persistence::encode(&sim.world).unwrap()).unwrap());
    for day in 1..=route.travel_days + local_days {
        want(&mut sim);
        want(&mut restored);
        sim.step();
        restored.step();
        assert_eq!(sim.world, restored.world);
        assert_eq!(
            sim.world.provinces[tools.0 as usize].last_batches[Industry::ToolWorks.index()],
            u32::from(day == route.travel_days + local_days),
            "day {day}: {:?}",
            sim.world.provinces[tools.0 as usize].status[Industry::ToolWorks.index()]
        );
    }
    want(&mut sim);
    sim.step();
    assert_eq!(
        sim.world.provinces[tools.0 as usize].last_batches[Industry::ToolWorks.index()],
        0
    );
    sim.command(Command::SetLocalLink {
        actor,
        link,
        open: true,
    })
    .unwrap();
    sim.dispatch_local(actor, steel, tools, Good::Steel, 6)
        .unwrap();
    for _ in 0..route.travel_days + local_days {
        want(&mut sim);
        sim.step();
    }
    // One level runs as many batches as Congo's institutions sustain (fewer than the
    // prototype's four at tier 0).
    let capacity = sim.world.countries[actor.0 as usize]
        .society
        .capacity_permille();
    assert!(capacity < 1_000);
    assert_eq!(
        sim.world.provinces[tools.0 as usize].last_batches[Industry::ToolWorks.index()],
        statecraft_sim::society::batches_for(1, capacity)
    );
    assert_eq!(
        sim.world.local_freight.as_ref().unwrap().links()[link].capacity,
        route.capacity + 2
    );
    reconcile(&sim.world, initial, money);
}
