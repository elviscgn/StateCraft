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
        currency: "credits".into(),
        id: CountryId(i as u16),
        name: name.into(),
        color,
        treasury: 8_000,
        industry_cash: 20_000,
        household_cash: 12_000,
        stock,
        trade_open: true,
        ai: i != 0,
        report: CountryReport::default(),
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
                    industries,
                    construction: None,
                    status: [Bottleneck::Idle; INDUSTRY_COUNT],
                    last_batches: [0; INDUSTRY_COUNT],
                    energy_used: 0,
                    workers_used: 0,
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
    })
    .collect();
    World {
        local_freight: None,
        map: MapKind::Prototype,
        deposits: Vec::new(),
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
            },
            TradeRoute {
                a: CountryId(0),
                b: CountryId(2),
                capacity: 22,
                travel_days: 3,
                enabled: true,
                last_volume: 0,
            },
            TradeRoute {
                a: CountryId(1),
                b: CountryId(2),
                capacity: 24,
                travel_days: 2,
                enabled: true,
                last_volume: 0,
            },
        ],
        shipments: Vec::with_capacity(128),
        market: Market {
            prices: Good::ALL.map(Good::base_price),
            supply: [0; GOOD_COUNT],
            demand: [0; GOOD_COUNT],
            traded: [0; GOOD_COUNT],
        },
        ledger: Ledger::default(),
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
