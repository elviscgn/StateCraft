//! A snapshot continues exactly as the simulation it was taken from, so days
//! may be computed off the frame from either one.
use statecraft_sim::*;

#[test]
fn a_snapshot_continues_exactly_like_its_original() {
    let mut world = earth_world();
    let zanzibar = world
        .countries
        .iter()
        .find(|c| c.name == "Zanzibar")
        .unwrap()
        .id;
    world.choose_nation(zanzibar).unwrap();
    let mut original = Simulation::new(world);
    for _ in 0..10 {
        original.step();
    }
    let mut copy = original.snapshot();
    assert_eq!(copy.world, original.world);
    for _ in 0..20 {
        original.step();
        copy.step();
        assert_eq!(copy.world, original.world, "day {}", original.world.day);
    }
}
