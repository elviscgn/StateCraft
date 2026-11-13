use crate::*;

/// A small authored world: agriculture, mining/steel and manufacturing need one another.
pub fn small_world() -> World {
    let countries = [
        ("Aster", [63, 158, 149], [60, 40, 0, 48, 16]),
        ("Marov", [186, 130, 85], [12, 36, 90, 40, 12]),
        ("Veyra", [112, 143, 180], [120, 72, 0, 0, 8]),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (name, color, stock))| Country {
        flag: String::new(),
        currency: CURRENCY.into(),
        id: CountryId(i as u16),
        name: name.into(),
        color,
        treasury: 8_000,
        industry_cash: 20_000,
        household_cash: 12_000,
        stock: stock.into(),
        trade_open: true,
        ai: i != 0,
        report: CountryReport::default(),
        society: Society::default(),
        policy: Policy::default(),
        army: Army::default(),
        wage: 1_000,
        month: Default::default(),
        income: 0,
        demand: PerGood::splat(0),
        purchase_plans: PerGood::splat(0),
        public_project: None,
        progress: Default::default(),
        defaulted: None,
        unfed: 0,
    })
    .collect();
    // Adjacent polygons share exact border coordinates. Coastline leaves wide ocean margins.
    let shapes = [
        (
            "Westhaven",
            0,
            [-750, -250],
            vec![
                [-1300, -650],
                [-700, -800],
                [-250, -550],
                [-250, 0],
                [-750, 200],
                [-1350, -100],
            ],
            true,
            0,
            40,
            [0, 0, 1, 0, 1],
        ),
        (
            "Greenfold",
            0,
            [-800, 650],
            vec![
                [-1350, -100],
                [-750, 200],
                [-250, 0],
                [0, 600],
                [-500, 1100],
                [-1150, 1000],
            ],
            true,
            0,
            16,
            [1, 0, 0, 0, 0],
        ),
        (
            "Ironreach",
            1,
            [250, -550],
            vec![
                [-700, -800],
                [-100, -1150],
                [650, -1000],
                [800, -400],
                [250, 0],
                [-250, 0],
                [-250, -550],
            ],
            false,
            1_000_000,
            72,
            [0, 2, 0, 1, 0],
        ),
        (
            "Redridge",
            1,
            [800, 100],
            vec![
                [800, -400],
                [1350, -300],
                [1400, 300],
                [900, 550],
                [350, 450],
                [250, 0],
            ],
            false,
            800_000,
            32,
            [0, 1, 0, 0, 0],
        ),
        (
            "Sunmere",
            2,
            [300, 650],
            vec![
                [-250, 0],
                [250, 0],
                [350, 450],
                [900, 550],
                [750, 1000],
                [150, 1200],
                [-500, 1100],
                [0, 600],
            ],
            true,
            0,
            24,
            [2, 0, 1, 0, 0],
        ),
        (
            "Bluewater",
            2,
            [1050, 850],
            vec![
                [900, 550],
                [1400, 300],
                [1600, 800],
                [1250, 1200],
                [750, 1000],
            ],
            true,
            0,
            24,
            [1, 0, 1, 0, 0],
        ),
    ];
    let provinces = shapes
        .into_iter()
        .enumerate()
        .map(
            |(i, (name, owner, center, polygon, fertile, iron_deposit, energy, industries))| {
                Province {
                    machine_tool_workshops: 0,
                    workshop_last_batches: 0,
                    id: ProvinceId(i as u16),
                    geometry: Vec::new(),
                    name: name.into(),
                    owner: CountryId(owner),
                    polygon,
                    center,
                    fertile,
                    iron_deposit,
                    energy,
                    grid_level: 0,
                    generation: [0; 4],
                    fuel_credit: [0; 2],
                    power_output: 0,
                    schools: 0,
                    military_bases: 0,
                    universities: 0,
                    ports: 0,
                    industrial_parks: 0,
                    road_access: 0,
                    coastal: false,
                    industries: PerGood::from_industries(industries),
                    construction: None,
                    status: PerGood::splat(Bottleneck::Idle),
                    last_batches: PerGood::splat(0),
                    energy_used: 0,
                    workers_used: 0,
                    neglected: PerGood::splat(0),
                }
            },
        )
        .collect();
    let settlements = [
        "Westhaven",
        "Foldtown",
        "Ironreach",
        "Ridgeport",
        "Sunmere",
        "Bluewater",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, name)| Settlement {
        id: SettlementId(i as u16),
        province: ProvinceId(i as u16),
        name: name.into(),
        population: if i < 4 { 500 } else { 600 },
        position: [
            [-750, -250],
            [-800, 650],
            [250, -550],
            [800, 100],
            [300, 650],
            [1050, 850],
        ][i],
        rural: false,
    })
    .collect();
    World {
        borrowed_ores: false,
        land_borders: vec![],
        local_freight: None,
        people_per_resident: 1,
        map: MapKind::Prototype,
        deposits: Vec::new(),
        deposit_index: Default::default(),
        day: 0,
        countries,
        provinces,
        settlements,
        routes: vec![
            TradeRoute {
                a: CountryId(0),
                b: CountryId(1),
                capacity: 22,
                travel_days: 2,
                enabled: true,
                last_volume: 0,
                sea: false,
            },
            TradeRoute {
                a: CountryId(0),
                b: CountryId(2),
                capacity: 22,
                travel_days: 3,
                enabled: true,
                last_volume: 0,
                sea: false,
            },
            TradeRoute {
                a: CountryId(1),
                b: CountryId(2),
                capacity: 24,
                travel_days: 2,
                enabled: true,
                last_volume: 0,
                sea: false,
            },
        ],
        shipments: Vec::with_capacity(128),
        market: Market {
            quote_remainder: PerGood::splat(0),
            quote_pressure: PerGood::splat(0),
            prices: PerGood(Good::ALL.map(Good::base_price)),
            supply: PerGood::splat(0),
            demand: PerGood::splat(0),
            purchase_plans: PerGood::splat(0),
            public_project: None,
            traded: PerGood::splat(0),
            recent: Vec::new(),
        },
        ledger: Ledger::default(),
        nation_chosen: false,
        companies: vec![],
        bonds: vec![],
        loans: vec![],
        credit_defaults: vec![],
        relations: vec![],
        wars: vec![],
        truces: vec![],
        state_exports: vec![],
        import_orders: vec![],
        cut_off: vec![],
        invasion_warning: None,
        history: vec![],
        recent_flows: vec![],
        plant_freight: crate::plant_freight::PlantFreight::default(),
        news: vec![],
    }
}

/// Benchmark fixture: independent three-country regions sharing the same price board.
/// Copies add real countries, provinces, workers and routes, never cosmetic entities.
pub fn stress_world(copies: u16) -> Result<World, String> {
    if !(1..=32).contains(&copies) {
        return Err("Use 1–32 scenario copies".into());
    }
    let mut result = small_world();
    for copy in 1..copies {
        let mut region = small_world();
        let country_offset = copy * 3;
        let province_offset = copy * 6;
        let dx = i32::from(copy % 6) * 3_500;
        let dz = i32::from(copy / 6) * 3_500;
        for c in &mut region.countries {
            c.id.0 += country_offset;
            c.name = format!("{} {}", c.name, copy + 1);
        }
        for p in &mut region.provinces {
            p.id.0 += province_offset;
            p.owner.0 += country_offset;
            p.center[0] += dx;
            p.center[1] += dz;
            for point in &mut p.polygon {
                point[0] += dx;
                point[1] += dz;
            }
        }
        for s in &mut region.settlements {
            s.id.0 += province_offset;
            s.province.0 += province_offset;
            s.position[0] += dx;
            s.position[1] += dz;
        }
        for r in &mut region.routes {
            r.a.0 += country_offset;
            r.b.0 += country_offset;
        }
        result.countries.extend(region.countries);
        result.provinces.extend(region.provinces);
        result.settlements.extend(region.settlements);
        result.routes.extend(region.routes);
    }
    Ok(result)
}

/// Isolated native logistics tutorial on the existing prototype geography.
/// Starting endowments are authored; every subsequent unit is accounted for.
pub fn provincial_slice_world() -> World {
    use crate::inventory_migration::{StockAllocation, activate_local_freight};
    use crate::provincial_freight::Link;
    let mut world = small_world();
    world.provinces[0].industries = PerGood::splat(0);
    world.provinces[1].industries = PerGood::from_industries([0, 1, 0, 0, 0]);
    world.provinces[1].iron_deposit = 1_000_000;
    world.provinces[1].energy = 48;
    world.countries[0].stock = [60, 80, 0, 12, 24].into();
    let mut allocations: Vec<_> = world
        .provinces
        .iter()
        .map(|p| StockAllocation {
            province: p.id,
            owner: p.owner,
            capacity: STOCK_CAPACITY,
            stock: PerGood::splat(0),
        })
        .collect();
    for country in &world.countries {
        allocations
            .iter_mut()
            .find(|a| a.owner == country.id)
            .expect("territory")
            .stock = country.stock;
    }
    allocations[0].stock = [30, 40, 0, 6, 12].into();
    allocations[1].stock = [30, 40, 0, 6, 12].into();
    activate_local_freight(
        &mut world,
        &allocations,
        vec![Link {
            a: ProvinceId(1),
            b: ProvinceId(0),
            capacity: 2,
            travel_days: 2,
            used: 0,
        }],
    )
    .expect("authored local scenario");
    world
}
