//! Schools are classrooms: they speed the climb toward the skills that paid
//! teachers support, never past it, and never without teachers.
use statecraft_sim::*;

fn id(w: &World, name: &str) -> CountryId {
    w.countries.iter().find(|c| c.name == name).unwrap().id
}

fn with_schools(mut world: World, actor: CountryId, levels: u16) -> World {
    for p in world.provinces.iter_mut().filter(|p| p.owner == actor) {
        p.schools = levels;
    }
    world
}

fn services(sim: &mut Simulation, actor: CountryId, education: u16) {
    sim.command(Command::SetPublicServices {
        actor,
        education,
        healthcare: 200,
        governance: 150,
    })
    .unwrap();
}

#[test]
fn classrooms_speed_funded_schooling() {
    let world = earth_world();
    let zanzibar = id(&world, "Zanzibar");
    let mut built = Simulation::new(with_schools(world.clone(), zanzibar, 10));
    let mut bare = Simulation::new(world);
    services(&mut built, zanzibar, 600);
    services(&mut bare, zanzibar, 600);
    let money = built.world.total_money();
    built.advance(365);
    bare.advance(365);
    assert_eq!(built.world.total_money(), money);
    let a = built.world.countries[zanzibar.0 as usize].society.skills;
    let b = bare.world.countries[zanzibar.0 as usize].society.skills;
    assert!(a > b + 5_000, "{a} vs {b}");
    persistence::validate(&built.world).unwrap();
}

#[test]
fn schools_without_teachers_train_nobody() {
    let world = earth_world();
    let zanzibar = id(&world, "Zanzibar");
    let mut built = Simulation::new(with_schools(world.clone(), zanzibar, 10));
    let mut bare = Simulation::new(world);
    services(&mut built, zanzibar, 0);
    services(&mut bare, zanzibar, 0);
    built.advance(180);
    bare.advance(180);
    let a = built.world.countries[zanzibar.0 as usize].society.skills;
    let b = bare.world.countries[zanzibar.0 as usize].society.skills;
    assert_eq!(a, b);
}

#[test]
fn classrooms_never_raise_the_funded_level() {
    // Same staff, with and without seats: both converge to the same target.
    let mut seated = Society::for_tier(0);
    let mut bare = seated;
    for _ in 0..40_000 {
        seated.fund_with(1_000, 1_000, 1_000, 0, 200, 0);
        bare.fund_with(1_000, 1_000, 1_000, 0, 0, 0);
    }
    assert!(seated.skills.abs_diff(bare.skills) < 2_000);
    // Corruption diverts teacher pay, so a weak state gains less from the
    // same classrooms than an honest one.
    let mut honest = Society::for_tier(0);
    honest.institutions = 900_000;
    let mut weak = Society::for_tier(0);
    weak.institutions = 200_000;
    for _ in 0..365 {
        honest.fund_with(1_000, 1_000, 1_000, 0, 200, 0);
        weak.fund_with(1_000, 1_000, 1_000, 0, 200, 0);
    }
    assert!(honest.skills > weak.skills);
}

#[test]
fn building_a_school_costs_treasury_and_materials() {
    let world = earth_world();
    let zanzibar = id(&world, "Zanzibar");
    let mut sim = Simulation::new(world);
    let province = sim
        .world
        .provinces
        .iter()
        .find(|p| p.owner == zanzibar)
        .unwrap()
        .id;
    let materials = Build::School.materials_on(sim.world.map, 0);
    // Author starting materials through serde rather than exposing mutable
    // warehouse access to simulation clients.
    let mut freight = serde_json::to_value(sim.world.local_freight.as_ref().unwrap()).unwrap();
    let warehouse = freight["warehouses"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|w| w["province"].as_u64() == Some(u64::from(province.0)))
        .unwrap();
    let mut stock: Inventory = serde_json::from_value(warehouse["stock"].clone()).unwrap();
    for good in Good::ALL {
        stock[good] += materials[good];
    }
    warehouse["stock"] = serde_json::to_value(stock).unwrap();
    sim.world.local_freight = Some(serde_json::from_value(freight).unwrap());
    let money = sim.world.total_money();
    let goods = sim.world.total_goods();
    let treasury = sim.world.countries[zanzibar.0 as usize].treasury;
    let price = sim
        .world
        .build_quote(zanzibar, province, Build::School)
        .unwrap();
    sim.command(Command::Build {
        actor: zanzibar,
        province,
        build: Build::School,
    })
    .unwrap();
    assert_eq!(
        sim.world.countries[zanzibar.0 as usize].treasury,
        treasury - price
    );
    assert_eq!(sim.world.total_money(), money);
    // All catalogue materials are consumed, with no change to world money.
    let mut expected = goods;
    for good in Good::ALL {
        expected[good] -= u64::from(materials[good]);
    }
    assert_eq!(sim.world.total_goods(), expected);
    let before = sim.world.provinces[province.0 as usize].schools;
    let mut resumed =
        Simulation::new(persistence::decode(&persistence::encode(&sim.world).unwrap()).unwrap());
    for _ in 0..Build::School.days_on(sim.world.map) + 1 {
        sim.step();
        resumed.step();
        assert_eq!(sim.world, resumed.world);
        assert_eq!(sim.world.total_money(), money);
    }
    assert_eq!(sim.world.provinces[province.0 as usize].schools, before + 1);
    // Older saves have no `schools` field and load with none.
    let raw = persistence::encode(&sim.world)
        .unwrap()
        .replace(&format!(",\"schools\":{}", before + 1), "")
        .replace(",\"schools\":0", "");
    assert!(!raw.contains("\"schools\""));
    let back = persistence::decode(&raw).unwrap();
    assert!(back.provinces.iter().all(|p| p.schools == 0));
}

#[test]
fn universities_need_skilled_lecturers() {
    // The same lecture halls help a skilled country more than an unskilled one,
    // and add nothing without an education budget.
    let mut skilled = Society::for_tier(3);
    let mut base = skilled;
    for _ in 0..365 {
        skilled.fund_with(2_000, 1_000, 1_000, 0, 0, 50);
        base.fund_with(2_000, 1_000, 1_000, 0, 0, 0);
    }
    assert!(
        skilled.skills > base.skills,
        "{} vs {}",
        skilled.skills,
        base.skills
    );
    let mut unfunded = Society::for_tier(3);
    unfunded.set_shares(0, 200, 150).unwrap();
    let mut halls = unfunded;
    for _ in 0..365 {
        unfunded.fund_with(2_000, 1_000, 1_000, 0, 0, 0);
        halls.fund_with(2_000, 1_000, 1_000, 0, 0, 50);
    }
    assert_eq!(unfunded.skills, halls.skills);
}

#[test]
fn a_poorly_schooled_country_cannot_staff_a_university() {
    let world = earth_world();
    let congo = id(&world, "Congo");
    let province = world
        .provinces
        .iter()
        .find(|p| p.owner == congo)
        .unwrap()
        .id;
    let err = world
        .build_check(congo, province, Build::University, 0)
        .unwrap_err();
    assert!(err.contains("skills"), "{err}");
}
