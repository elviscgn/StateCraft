use statecraft_sim::{GOOD_COUNT, Simulation, peak_earth_world, persistence};

#[test]
fn developed_earth_keeps_money_goods_and_checkpoint_continuation_exact() {
    let world = peak_earth_world();
    persistence::validate(&world).unwrap();
    assert!(
        world
            .settlements
            .iter()
            .all(|s| s.population == statecraft_sim::geography::PEAK_RESIDENTS)
    );
    let money = world.total_money();
    let goods = world.total_goods();
    let mut sim = Simulation::new(world);
    for _ in 0..60 {
        sim.step();
        persistence::validate(&sim.world).unwrap();
        assert_eq!(sim.world.total_money(), money);
        let current = sim.world.total_goods();
        for i in 0..GOOD_COUNT {
            assert_eq!(
                goods[i] + sim.world.ledger.produced[i],
                current[i]
                    + sim.world.ledger.recipe_inputs[i]
                    + sim.world.ledger.consumed[i]
                    + sim.world.ledger.construction[i]
                    + sim.world.ledger.spoiled[i]
            );
        }
    }
    let mut restored =
        Simulation::new(persistence::decode(&persistence::encode(&sim.world).unwrap()).unwrap());
    for _ in 0..30 {
        sim.step();
        restored.step();
    }
    assert_eq!(sim.world, restored.world);
}
