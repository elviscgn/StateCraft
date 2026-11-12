//! Idle works without their upkeep good: the player's wait, an AI's are scrapped.
use statecraft_sim::*;

#[test]
fn the_players_idle_unmaintained_works_are_never_scrapped() {
    let mut w = small_world();
    w.map = MapKind::Earth;
    for c in &mut w.countries {
        c.ai = false;
        c.stock.fill(0);
    }
    for p in &mut w.provinces {
        p.industries.fill(0);
    }
    campaign_logistics::migrate_earth(&mut w).unwrap();
    let me = w.player();
    let mine = w.provinces.iter().find(|p| p.owner == me).unwrap().id;
    let other = w.provinces.iter().find(|p| p.owner != me).unwrap().id;
    let works = Industry(Good::Engines);
    for p in [mine, other] {
        w.provinces[p.0 as usize].industries[works.index()] = 2;
    }
    let mut sim = Simulation::new(w);
    // Four years: well past the rounds after which idle works are scrapped.
    sim.advance((economy::MAINTENANCE_DAYS * 12) as u32);
    assert_eq!(
        sim.world.provinces[mine.0 as usize].industries[works.index()],
        2
    );
    assert!(sim.world.provinces[other.0 as usize].industries[works.index()] < 2);
    assert!(
        sim.world
            .news
            .iter()
            .any(|n| n.text.contains("needs") && n.text.contains("maintenance"))
    );
    persistence::validate(&sim.world).unwrap();
}
