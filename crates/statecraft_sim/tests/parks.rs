use statecraft_sim::*;

#[test]
fn parks_can_no_longer_be_built() {
    let mut w = small_world();
    w.provinces[0].road_access = 1;
    assert!(
        w.build_quote(PLAYER, ProvinceId(0), Build::IndustrialPark)
            .unwrap_err()
            .contains("removed")
    );
}

#[test]
fn park_capacity_counts_private_plant_levels_and_requires_service() {
    let mut w = small_world();
    w.provinces[0].industrial_parks = 1;
    w.provinces[0].road_access = 1;
    assert_eq!(w.park_space(ProvinceId(0)), 8);
    w.provinces[0].industries[Industry::ToolWorks.index()] = 8;
    w.companies.push(Company {
        home: PLAYER,
        province: ProvinceId(0),
        industry: Industry::ToolWorks,
        levels: 8,
        invested: 1,
        profit_month: 0,
        profit_last: 0,
        repatriated: 0,
    });
    assert_eq!(w.park_space(ProvinceId(0)), 0);
    w.companies.clear();
    w.provinces[0].road_access = 0;
    assert_eq!(w.park_space(ProvinceId(0)), 0);
    // A public factory still uses the normal validator outside a park.
    assert!(
        w.build_site_quote(PLAYER, ProvinceId(0), Build::Industry(Industry::ToolWorks))
            .is_ok()
    );
}
