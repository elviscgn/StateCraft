//! Provincial wars are a daily race to 320 ground points over connected provinces.
use statecraft_sim::geopolitics::{self, Act, GROUND_GOAL};
use statecraft_sim::*;

fn zanzibar_game() -> (Simulation, CountryId) {
    let mut world = earth_world();
    let zanzibar = world
        .countries
        .iter()
        .find(|c| c.name == "Zanzibar")
        .unwrap()
        .id;
    world.choose_nation(zanzibar).unwrap();
    (Simulation::new(world), zanzibar)
}

fn holdings(sim: &Simulation, c: CountryId) -> usize {
    sim.world.provinces.iter().filter(|p| p.owner == c).count()
}

/// Two AI neighbours at war, with large and small armies, and a battle under way.
fn battle(
    sim: &mut Simulation,
    attackers: u32,
    defenders: u32,
) -> (CountryId, CountryId, ProvinceId) {
    let (a, b) = sim
        .world
        .land_borders
        .iter()
        .copied()
        .find(|(a, b)| {
            sim.world.countries[a.0 as usize].ai
                && sim.world.countries[b.0 as usize].ai
                && holdings(sim, *a) >= 3
                && holdings(sim, *b) >= 3
        })
        .expect("neighbours");
    sim.world.countries[a.0 as usize].army.divisions = attackers;
    sim.world.countries[b.0 as usize].army.divisions = defenders;
    sim.command(Command::Diplomacy {
        actor: a,
        target: b,
        act: Act::DeclareWar,
    })
    .unwrap();
    let target = sim
        .attack_targets(a)
        .into_iter()
        .find(|p| sim.world.provinces[p.0 as usize].owner == b)
        .expect("a connected province");
    sim.command(Command::LaunchAttack {
        actor: a,
        province: target,
    })
    .unwrap();
    (a, b, target)
}

fn tracked(sim: &Simulation, province: ProvinceId) -> Option<geopolitics::Battle> {
    sim.world
        .wars
        .iter()
        .flat_map(|w| w.battles.iter())
        .find(|b| b.province == province)
        .cloned()
}

#[test]
fn only_the_winner_of_each_day_earns_ground_and_320_takes_the_province() {
    let (mut sim, _) = zanzibar_game();
    let money = sim.world.total_money();
    let (a, b, province) = battle(&mut sim, 200, 10);
    let mut before = (0, 0);
    for _ in 0..320 {
        sim.step();
        assert_eq!(sim.world.total_money(), money);
        let Some(state) = tracked(&sim, province) else {
            break;
        };
        let (attacker, defender) = (state.attacker_ground, state.defender_ground);
        let earned = (attacker - before.0, defender - before.1);
        assert!(
            earned.0 == 0 || earned.1 == 0,
            "both sides gained: {earned:?}"
        );
        assert!(attacker <= GROUND_GOAL && defender <= GROUND_GOAL);
        let round = state.last.expect("a round was fought");
        assert_eq!(round.attacker_won, Some(true));
        assert!(round.attacker_damage > round.defender_damage);
        before = (attacker, defender);
    }
    assert_eq!(sim.world.provinces[province.0 as usize].owner, a);
    let war = geopolitics::war_between(&sim.world, a, b).expect("the war goes on");
    assert!(sim.world.wars[war].taken.contains(&(province, b)));
}

#[test]
fn a_stomp_is_much_faster_than_an_even_fight() {
    let days = |attackers, defenders| {
        let (mut sim, _) = zanzibar_game();
        let (a, b, province) = battle(&mut sim, attackers, defenders);
        for day in 1..=400 {
            // Combat speed alone: both armies stay at their starting size, as
            // AI governments would otherwise recruit or lose troops mid-battle.
            sim.world.countries[a.0 as usize].army.divisions = attackers;
            sim.world.countries[b.0 as usize].army.divisions = defenders;
            sim.step();
            let done = tracked(&sim, province).is_none_or(|b| {
                b.attacker_ground >= GROUND_GOAL || b.defender_ground >= GROUND_GOAL
            });
            if done {
                return day;
            }
        }
        400
    };
    let stomp = days(300, 2);
    let even = days(60, 40);
    assert_eq!(
        stomp, 80,
        "at four ground a day, a stomp takes exactly 80 days"
    );
    assert!(even > stomp * 3 / 2, "even {even}, stomp {stomp}");
}

#[test]
fn a_repelled_attacker_waits_before_trying_again() {
    let (mut sim, _) = zanzibar_game();
    let (a, b, province) = battle(&mut sim, 2, 300);
    for _ in 0..120 {
        // Hold both armies steady: the fixture cannot supply 300 divisions for 80 days.
        for (side, divisions) in [(a, 2), (b, 300)] {
            let army = &mut sim.world.countries[side.0 as usize].army;
            army.divisions = divisions;
            army.readiness = 1_000_000;
        }
        sim.step();
        if tracked(&sim, province).is_none() {
            break;
        }
    }
    assert_eq!(sim.world.provinces[province.0 as usize].owner, b);
    let error = sim.attack_route(a, province).unwrap_err();
    assert!(error.contains("Regrouping"), "{error}");
}

#[test]
fn landings_need_warships_and_a_port() {
    let (mut sim, zanzibar) = zanzibar_game();
    let port = sim
        .world
        .provinces
        .iter()
        .find(|p| p.owner == zanzibar && p.ports > 0)
        .unwrap()
        .clone();
    // A coast across a short sea from a Zanzibar port.
    let target = sim
        .world
        .provinces
        .iter()
        .find(|p| p.owner != zanzibar && geopolitics::within_sea_reach(&port, p))
        .unwrap()
        .clone();
    sim.world.countries[zanzibar.0 as usize].army.divisions = 20;
    sim.world.countries[zanzibar.0 as usize].army.equipment[Good::InfantryWeapons] = 20 * 3;
    let warships = Good::Warships;
    sim.world.countries[zanzibar.0 as usize].army.equipment[warships] = 2;
    sim.command(Command::Diplomacy {
        actor: zanzibar,
        target: target.owner,
        act: Act::DeclareWar,
    })
    .unwrap();
    assert!(sim.attack_route(zanzibar, target.id).is_ok());
    // A coast of the same enemy far across the ocean is out of reach.
    if let Some(far) =
        sim.world.provinces.iter().find(|p| {
            p.owner == target.owner
                && p.coastal
                && !sim.world.provinces.iter().any(|q| {
                    q.owner == zanzibar && q.ports > 0 && geopolitics::within_sea_reach(q, p)
                })
                && !sim.is_landing(zanzibar, p.id).eq(&false)
        })
    {
        let error = sim.attack_route(zanzibar, far.id).unwrap_err();
        assert!(error.contains("Out of reach"), "{error}");
    }
    sim.world.countries[zanzibar.0 as usize].army.equipment[warships] = 0;
    let error = sim.attack_route(zanzibar, target.id).unwrap_err();
    assert!(error.contains("warships"), "{error}");
}

#[test]
fn conquests_cut_off_from_their_holder_return_to_the_original_owner() {
    let (mut sim, zanzibar) = zanzibar_game();
    // Hand Zanzibar a province far inland on another continent.
    let far = sim
        .world
        .provinces
        .iter()
        .find(|p| !p.coastal && p.owner != zanzibar && sim.world.countries[p.owner.0 as usize].ai)
        .unwrap()
        .id;
    let original = sim.world.provinces[far.0 as usize].owner;
    sim.world.assign_owner(far, zanzibar).unwrap();
    assert_eq!(sim.cut_off_provinces(), vec![far]);
    let money = sim.world.total_money();
    for _ in 0..60 {
        sim.step();
        assert_eq!(sim.world.total_money(), money);
        if sim.world.provinces[far.0 as usize].owner == original {
            break;
        }
    }
    assert_eq!(sim.world.provinces[far.0 as usize].owner, original);
    assert!(sim.world.cut_off.is_empty());
    assert!(sim.world.news.iter().any(|n| n.text.contains("is cut off")));
}

#[test]
fn troops_are_stationed_only_at_bases_and_never_exceed_the_army() {
    let (mut sim, zanzibar) = zanzibar_game();
    let home = sim
        .world
        .provinces
        .iter()
        .find(|p| p.owner == zanzibar)
        .unwrap()
        .id;
    sim.world.countries[zanzibar.0 as usize].army.divisions = 10;
    sim.world.countries[zanzibar.0 as usize].army.equipment[Good::InfantryWeapons] = 10 * 3;
    let order = |change| Command::Station {
        actor: zanzibar,
        province: home,
        change,
    };
    assert!(sim.command(order(3)).is_err(), "no base yet");
    sim.world.provinces[home.0 as usize].military_bases = 1;
    sim.command(order(6)).unwrap();
    assert!(sim.command(order(5)).is_err(), "only four in reserve");
    assert_eq!(
        sim.world.countries[zanzibar.0 as usize]
            .army
            .stationed_total(),
        6
    );
    sim.command(order(-2)).unwrap();
    assert_eq!(
        sim.world.countries[zanzibar.0 as usize]
            .army
            .stationed_total(),
        4
    );
    let restored = persistence::decode(&persistence::encode(&sim.world).unwrap()).unwrap();
    assert_eq!(restored, sim.world);
}

#[test]
fn losing_the_capital_makes_damage_collapse() {
    let (mut sim, _) = zanzibar_game();
    let (_, b, province) = battle(&mut sim, 200, 100);
    sim.step();
    let before = tracked(&sim, province)
        .unwrap()
        .last
        .unwrap()
        .defender_damage;
    // Point the seat of government at land the defender no longer holds.
    let lost = sim
        .world
        .provinces
        .iter()
        .find(|p| p.owner != b)
        .unwrap()
        .id;
    sim.world.countries[b.0 as usize].army.capital = Some(lost);
    sim.step();
    let after = tracked(&sim, province)
        .unwrap()
        .last
        .unwrap()
        .defender_damage;
    assert!(after * 3 < before * 2, "before {before}, after {after}");
}

#[test]
fn an_ai_government_surrenders_everything_once_its_capital_is_held() {
    let (mut sim, zanzibar) = zanzibar_game();
    let (a, b, front) = battle(&mut sim, 200, 100);
    let (theirs, ours) = (holdings(&sim, b), holdings(&sim, a));
    // The province under attack is the seat of government, and the attacker has
    // just won it; it changes hands once the cargo under way has landed.
    sim.world.countries[b.0 as usize].army.capital = Some(front);
    for battle in sim.world.wars.iter_mut().flat_map(|w| w.battles.iter_mut()) {
        battle.attacker_ground = GROUND_GOAL;
    }
    for _ in 0..60 {
        sim.step();
        if sim.world.provinces[front.0 as usize].owner == a {
            break;
        }
    }
    assert_eq!(sim.world.provinces[front.0 as usize].owner, a);
    sim.step();
    let fell = sim.world.countries[b.0 as usize].army.capital_fell.unwrap();
    assert_eq!(
        geopolitics::surrender_day(&sim.world, b),
        Some(fell + geopolitics::SURRENDER_DAYS)
    );
    while sim.world.day + 1 < fell + geopolitics::SURRENDER_DAYS {
        sim.step();
    }
    assert!(holdings(&sim, b) > 0, "holds out until the surrender day");
    for _ in 0..60 {
        if holdings(&sim, b) == 0 {
            break;
        }
        sim.step();
    }
    assert_eq!(holdings(&sim, b), 0);
    assert_eq!(holdings(&sim, a), ours + theirs);
    assert!(
        !sim.world
            .wars
            .iter()
            .any(|w| w.attacker == b || w.defender == b)
    );
    let surrendered = format!(
        "{} surrenders to {}",
        sim.world.countries[b.0 as usize].name, sim.world.countries[a.0 as usize].name
    );
    assert!(sim.world.news.iter().any(|e| e.text == surrendered));
    // The player never surrenders: a fallen capital only weakens its army.
    sim.world.countries[zanzibar.0 as usize].army.capital_fell = Some(0);
    assert_eq!(geopolitics::surrender_day(&sim.world, zanzibar), None);
}

#[test]
fn last_province_gets_a_last_stand_then_losing_it_ends_the_country() {
    let (mut sim, zanzibar) = zanzibar_game();
    let home = sim
        .world
        .provinces
        .iter()
        .find(|p| p.owner == zanzibar)
        .unwrap()
        .id;
    let invader = sim
        .world
        .provinces
        .iter()
        .find(|p| p.ports > 0 && p.owner != zanzibar)
        .map(|p| p.owner)
        .or_else(|| {
            sim.world
                .countries
                .iter()
                .find(|c| c.id != zanzibar)
                .map(|c| c.id)
        })
        .unwrap();
    let port = sim
        .world
        .provinces
        .iter()
        .find(|p| p.owner == invader && p.coastal)
        .unwrap()
        .id;
    sim.world.provinces[port.0 as usize].ports = 1;
    let army = &mut sim.world.countries[invader.0 as usize].army;
    army.divisions = 200;
    army.equipment[Good::Warships] = 40;
    sim.command(Command::Diplomacy {
        actor: invader,
        target: zanzibar,
        act: Act::DeclareWar,
    })
    .unwrap();
    sim.command(Command::LaunchAttack {
        actor: invader,
        province: home,
    })
    .unwrap();
    assert!(tracked(&sim, home).is_none(), "the countdown comes first");
    let error = sim.attack_route(invader, home).unwrap_err();
    assert!(error.contains("Last Stand"), "{error}");
    sim.advance((geopolitics::LAST_STAND_DAYS - 2) as u32);
    assert_eq!(sim.world.provinces[home.0 as usize].owner, zanzibar);
    sim.advance(3);
    let _ = sim.command(Command::LaunchAttack {
        actor: invader,
        province: home,
    });
    for _ in 0..300 {
        sim.step();
        if holdings(&sim, zanzibar) == 0 {
            break;
        }
    }
    assert_eq!(holdings(&sim, zanzibar), 0, "the final battle was lost");
    assert!(
        sim.world
            .news
            .iter()
            .any(|n| n.text.contains("is conquered"))
    );
    assert!(
        !sim.world
            .wars
            .iter()
            .any(|w| w.attacker == zanzibar || w.defender == zanzibar)
    );
}

#[test]
fn ai_invades_a_rich_undefended_player_only_after_the_grace_period() {
    let (mut sim, zanzibar) = zanzibar_game();
    let mut day_of_invasion = None;
    let mut warned = None;
    for _ in 0..2_500 {
        // Rich enough to arm about 2,000 divisions at today's rifle price, so its
        // possible army stays above a quarter of AI armies that now grow with
        // their economies (Swahilia passed 1,800 divisions within three years),
        // and governments still take an interest in it.
        let rifles = sim.world.market.prices[Good::InfantryWeapons];
        let rich = &mut sim.world.countries[zanzibar.0 as usize].treasury;
        *rich = (*rich)
            .max(geopolitics::WEALTH_TARGET_TREASURY * 20)
            .max(rifles * 3 * 2_000);
        sim.step();
        if warned.is_none() && sim.world.invasion_warning.is_some() {
            warned = Some(sim.world.day);
        }
        if sim.world.wars.iter().any(|w| w.defender == zanzibar) {
            day_of_invasion = Some(sim.world.day);
            break;
        }
    }
    let day = day_of_invasion.expect("nobody invaded in about seven years");
    assert!(
        day >= geopolitics::INVASION_GRACE_DAYS,
        "invaded on day {day}"
    );
    let warned = warned.expect("an invasion always comes with a warning");
    assert!(day >= warned + geopolitics::INVASION_WARNING_DAYS);
}

/// An AI government with a port and a border-free route to the player.
/// An AI country that can reach `home` today, given warships for a landing.
fn invader(sim: &mut Simulation, zanzibar: CountryId, home: ProvinceId) -> CountryId {
    let ids: Vec<CountryId> = sim
        .world
        .countries
        .iter()
        .filter(|c| c.ai && c.id != zanzibar)
        .map(|c| c.id)
        .collect();
    for id in ids {
        let before = sim.world.countries[id.0 as usize].army.equipment[Good::Warships];
        sim.world.countries[id.0 as usize].army.equipment[Good::Warships] = before.max(5);
        if sim.within_reach(id, home) {
            return id;
        }
        sim.world.countries[id.0 as usize].army.equipment[Good::Warships] = before;
    }
    panic!("no country can reach Zanzibar");
}

fn rival(sim: &Simulation, zanzibar: CountryId) -> CountryId {
    sim.world
        .countries
        .iter()
        .find(|c| c.ai && c.id != zanzibar)
        .unwrap()
        .id
}

#[test]
fn friends_stand_down_and_giants_need_a_grudge() {
    let (mut sim, zanzibar) = zanzibar_game();
    let other = rival(&sim, zanzibar);
    sim.world.countries[zanzibar.0 as usize].treasury = 10_000_000;
    sim.world.countries[other.0 as usize].treasury = 1;
    // Over four times the army Zanzibar could field or buy.
    sim.world.countries[other.0 as usize].army.divisions =
        geopolitics::potential_army(&sim.world, zanzibar) * geopolitics::INTEREST_ARMY_MULTIPLE + 1;
    assert_eq!(
        sim.invasion_motive(other, zanzibar),
        None,
        "a giant with no grudge"
    );
    let n = sim.world.countries.len();
    sim.world.relations.resize(n * n, 0);
    let pair = other.0 as usize * n + zanzibar.0 as usize;
    sim.world.relations[pair] = -60;
    assert_eq!(
        sim.invasion_motive(other, zanzibar),
        Some(geopolitics::InvasionMotive::SwornEnemy)
    );
    sim.world.relations[pair] = 30;
    assert_eq!(
        sim.invasion_motive(other, zanzibar),
        None,
        "friends do not invade"
    );
    sim.world.relations[pair] = 0;
    sim.world.countries[other.0 as usize].army.divisions = 10;
    assert_eq!(
        sim.invasion_motive(other, zanzibar),
        Some(geopolitics::InvasionMotive::Wealth)
    );
    // Becoming friends during the warning calls the invasion off.
    sim.world.relations[pair] = 30;
    sim.world.invasion_warning = Some(geopolitics::InvasionWarning {
        attacker: other,
        strikes: sim.world.day,
    });
    for _ in 0..40 {
        sim.step();
        if sim.world.invasion_warning.is_none() {
            break;
        }
    }
    assert_eq!(sim.world.invasion_warning, None);
    assert!(!sim.world.wars.iter().any(|w| w.defender == zanzibar));
    assert!(sim.world.news.iter().any(|n| n.text.contains("calls off")));
}

#[test]
fn a_winning_enemy_refuses_the_player_peace_however_long_the_war() {
    let (mut sim, zanzibar) = zanzibar_game();
    let other = rival(&sim, zanzibar);
    sim.world.countries[other.0 as usize].army.divisions = 200;
    sim.world.countries[zanzibar.0 as usize].army.divisions = 0;
    sim.world.countries[zanzibar.0 as usize].army.equipment[Good::InfantryWeapons] = 0;
    sim.world.wars.push(geopolitics::War {
        attacker: other,
        defender: zanzibar,
        started: 0,
        taken: vec![],
        attacker_losses: 0,
        defender_losses: 0,
        siege: None,
        battles: vec![],
        cooldowns: vec![],
        last_stands: vec![],
    });
    sim.world.day = 1_000;
    assert!(sim.peace_refused(zanzibar, other));
}

#[test]
fn the_players_battles_are_fought_attack_by_attack() {
    use geopolitics::StrikeResult::{Critical, Miss};
    let (mut sim, zanzibar) = zanzibar_game();
    let home = sim
        .world
        .provinces
        .iter()
        .find(|p| p.owner == zanzibar)
        .unwrap()
        .id;
    let enemy = invader(&mut sim, zanzibar, home);
    sim.world.countries[zanzibar.0 as usize].army.divisions = 11;
    sim.world.countries[zanzibar.0 as usize].army.equipment[Good::InfantryWeapons] = 11 * 3;
    sim.world.countries[enemy.0 as usize].army.divisions = 40;
    sim.world.countries[enemy.0 as usize].army.equipment[Good::Tanks] = 30;
    sim.world.wars.push(geopolitics::War {
        attacker: enemy,
        defender: zanzibar,
        started: sim.world.day,
        taken: vec![],
        attacker_losses: 0,
        defender_losses: 0,
        siege: None,
        battles: vec![geopolitics::Battle {
            province: home,
            attacker: enemy,
            defender: zanzibar,
            started: sim.world.day,
            attacker_ground: 0,
            defender_ground: 0,
            last: None,
            strikes: vec![],
            clicks: vec![],
        }],
        cooldowns: vec![],
        last_stands: vec![],
    });
    let mut twin = Simulation::new(sim.world.clone());
    let (mut misses, mut criticals) = (0, 0);
    for _ in 0..30 {
        sim.step();
        twin.step();
        let Some(state) = tracked(&sim, home) else {
            break;
        };
        assert_eq!(
            Some(&state),
            tracked(&twin, home).as_ref(),
            "attacks must replay"
        );
        assert!(
            !state.strikes.is_empty(),
            "a player's battle lists its attacks"
        );
        let round = state.last.unwrap();
        for attacker in [true, false] {
            let sum: u64 = state
                .strikes
                .iter()
                .filter(|s| s.attacker == attacker)
                .map(|s| s.damage)
                .sum();
            let total = if attacker {
                round.attacker_damage
            } else {
                round.defender_damage
            };
            assert_eq!(sum, total, "the attacks are the day's damage");
        }
        misses += state.strikes.iter().filter(|s| s.result == Miss).count();
        criticals += state
            .strikes
            .iter()
            .filter(|s| s.result == Critical)
            .count();
    }
    assert!(misses > 0 && criticals > 0);
    persistence::validate(&sim.world).unwrap();
}

/// Zanzibar defending its home island, with ammunition if asked for.
fn invaded(ammo: u32) -> (Simulation, CountryId, ProvinceId) {
    let (mut sim, zanzibar) = zanzibar_game();
    let home = sim
        .world
        .provinces
        .iter()
        .find(|p| p.owner == zanzibar)
        .unwrap()
        .id;
    let enemy = invader(&mut sim, zanzibar, home);
    sim.world.countries[zanzibar.0 as usize].army.divisions = 11;
    sim.world.countries[zanzibar.0 as usize].army.equipment[Good::InfantryWeapons] = 11 * 3;
    sim.world.countries[zanzibar.0 as usize].treasury = 1_000_000;
    sim.world.countries[enemy.0 as usize].army.divisions = 12;
    sim.world
        .local_freight
        .as_mut()
        .unwrap()
        .warehouse_mut(home)
        .unwrap()
        .reserve[Good::Ammunition] = ammo;
    let day = sim.world.day;
    sim.world.wars.push(geopolitics::War {
        attacker: enemy,
        defender: zanzibar,
        started: day,
        taken: vec![],
        attacker_losses: 0,
        defender_losses: 0,
        siege: None,
        battles: vec![geopolitics::Battle {
            province: home,
            attacker: enemy,
            defender: zanzibar,
            started: day,
            attacker_ground: 0,
            defender_ground: 0,
            last: None,
            strikes: vec![],
            clicks: vec![],
        }],
        cooldowns: vec![],
        last_stands: vec![],
    });
    (sim, zanzibar, home)
}

#[test]
fn an_idle_player_deals_no_damage() {
    let (mut sim, _, home) = invaded(100);
    sim.step();
    assert_eq!(
        tracked(&sim, home).unwrap().last.unwrap().defender_damage,
        0
    );
}

#[test]
fn clicks_add_damage_and_use_ammunition() {
    let (mut sim, zanzibar, home) = invaded(3);
    let click = Command::ClickStrike {
        actor: zanzibar,
        province: home,
        weapon: Good::InfantryWeapons,
    };
    for _ in 0..12 {
        sim.command(click).unwrap();
    }
    assert_eq!(tracked(&sim, home).unwrap().clicks.len(), 12);
    assert_eq!(sim.world.province_reserve(home)[Good::Ammunition], 0);
    sim.step();
    let state = tracked(&sim, home).unwrap();
    assert!(
        state.last.unwrap().defender_damage > 0,
        "clicks dealt damage"
    );
    assert!(state.clicks.is_empty(), "the round used them");
    // Twelve clicks use three ammunition, so the next click cannot fire.
    let error = sim.command(click).unwrap_err();
    assert!(error.contains("ammunition"), "{error}");
}

#[test]
fn an_auto_fight_budget_fights_until_it_runs_out() {
    let (mut sim, zanzibar, home) = invaded(100);
    sim.command(Command::SetAutoFight {
        actor: zanzibar,
        days: 3,
        permille: 500,
    })
    .unwrap();
    for _ in 0..3 {
        sim.step();
        let dealt = tracked(&sim, home).unwrap().last.unwrap().defender_damage;
        assert!(dealt > 0, "the budget fought");
    }
    sim.step();
    assert_eq!(
        tracked(&sim, home).unwrap().last.unwrap().defender_damage,
        0
    );
}

#[test]
fn an_expired_or_idle_auto_fight_wears_out_nothing() {
    let (mut sim, zanzibar, _) = invaded(100);
    let rifles = |sim: &Simulation| {
        sim.world.countries[zanzibar.0 as usize].army.equipment[Good::InfantryWeapons]
    };
    // An order that ended yesterday, and no battle: ten days pass, a war tick
    // among them, and the arsenal is untouched. An empty treasury buys no
    // rifles meanwhile, so only wear could change the count.
    sim.world.countries[zanzibar.0 as usize].treasury = 0;
    sim.world.wars[0].battles.clear();
    // The first day turns the old divisions into arsenal rifles.
    sim.step();
    sim.world.countries[zanzibar.0 as usize].army.auto_fight = Some(geopolitics::AutoFight {
        until: sim.world.day.saturating_sub(1),
        permille: 1_000,
    });
    let before = rifles(&sim);
    for _ in 0..geopolitics::WAR_TICK {
        sim.step();
    }
    assert_eq!(rifles(&sim), before, "an expired order fights nothing");
    // A live order with no battle to fight wears nothing either.
    sim.world.countries[zanzibar.0 as usize].army.auto_fight = Some(geopolitics::AutoFight {
        until: u64::MAX,
        permille: 1_000,
    });
    for _ in 0..geopolitics::WAR_TICK {
        sim.step();
    }
    assert_eq!(rifles(&sim), before, "no battle, no wear");
    let order = sim.world.countries[zanzibar.0 as usize]
        .army
        .auto_fight
        .unwrap();
    assert!(
        order.active(sim.world.day)
            && !geopolitics::AutoFight {
                until: 3,
                permille: 1
            }
            .active(4)
    );
}

#[test]
fn a_stored_siege_without_its_battle_blocks_nothing_and_is_cleared_on_load() {
    let (mut sim, _, home) = invaded(100);
    sim.world.wars[0].battles.clear();
    sim.world.wars[0].siege = Some(home);
    assert!(
        !sim.world.besieged(home),
        "only an open won battle besieges"
    );
    let loaded = persistence::decode(&persistence::encode(&sim.world).unwrap()).unwrap();
    assert_eq!(loaded.wars[0].siege, None);
}

#[test]
fn peace_leaves_no_fallen_capital_behind() {
    let (mut sim, _) = zanzibar_game();
    let (a, b, _) = battle(&mut sim, 200, 100);
    sim.step();
    // b's seat is in a's hands, then the two make peace.
    let lost = sim
        .world
        .provinces
        .iter()
        .find(|p| p.owner == a)
        .unwrap()
        .id;
    sim.world.countries[b.0 as usize].army.capital = Some(lost);
    sim.step();
    assert!(
        sim.world.countries[b.0 as usize]
            .army
            .capital_fell
            .is_some()
    );
    sim.world
        .wars
        .retain(|w| w.attacker != b && w.defender != b);
    sim.step();
    let army = &sim.world.countries[b.0 as usize].army;
    assert_eq!((army.capital, army.capital_fell), (None, None));
    assert_eq!(geopolitics::surrender_day(&sim.world, b), None);
}

#[test]
fn the_chosen_weapon_fires_and_wears_out() {
    let (mut sim, zanzibar, home) = invaded(100);
    sim.world.countries[zanzibar.0 as usize].army.equipment[Good::Missiles] = 2;
    let fire = |sim: &mut Simulation, weapon| {
        sim.command(Command::ClickStrike {
            actor: zanzibar,
            province: home,
            weapon,
        })
    };
    fire(&mut sim, Good::Missiles).unwrap();
    let shot = tracked(&sim, home).unwrap().clicks[0];
    assert_eq!(shot.weapon, Good::Missiles);
    assert_eq!(
        sim.world.countries[zanzibar.0 as usize].army.equipment[Good::Missiles],
        1,
        "a missile is used up by firing it"
    );
    fire(&mut sim, Good::Missiles).unwrap();
    let error = fire(&mut sim, Good::Missiles).unwrap_err();
    assert!(error.contains("no missiles"), "{error}");
    assert!(fire(&mut sim, Good::Tanks).is_err(), "none were ever held");
    assert!(fire(&mut sim, Good::Steel).is_err(), "not a weapon");
}

#[test]
fn bought_weapons_join_the_arsenal_with_no_troops_to_raise() {
    let (mut sim, zanzibar) = zanzibar_game();
    let home = sim
        .world
        .provinces
        .iter()
        .find(|p| p.owner == zanzibar)
        .expect("a province")
        .id;
    let army = &mut sim.world.countries[zanzibar.0 as usize].army;
    army.divisions = 4;
    army.arsenal = false;
    army.equipment[Good::InfantryWeapons] = 0;
    sim.world
        .local_freight
        .as_mut()
        .expect("provincial freight")
        .warehouse_mut(home)
        .expect("a warehouse")
        .reserve[Good::InfantryWeapons] = 9;
    sim.step();
    let army = &sim.world.countries[zanzibar.0 as usize].army;
    assert_eq!(
        army.equipment[Good::InfantryWeapons],
        21,
        "12 returned, 9 arrived"
    );
    assert_eq!(army.divisions, 7);
    let error = sim
        .command(Command::Recruit {
            actor: zanzibar,
            divisions: 1,
        })
        .unwrap_err();
    assert!(error.contains("Buy weapons"), "{error}");
}

#[test]
fn a_leader_may_attack_many_regions_once_the_enemy_capital_has_fallen() {
    let (mut sim, z) = zanzibar_game();
    let (a, b, first) = battle(&mut sim, 50, 50);
    for c in &mut sim.world.countries {
        c.ai = c.id != a;
    }
    let _ = z;
    let second = sim
        .world
        .provinces
        .iter()
        .find(|p| p.owner == b && p.id != first)
        .expect("another region")
        .id;
    let attack = Command::LaunchAttack {
        actor: a,
        province: second,
    };
    let error = sim.command(attack).unwrap_err();
    assert!(error.contains("already attacking"), "{error}");
    sim.world.countries[b.0 as usize].army.capital_fell = Some(sim.world.day);
    if let Err(error) = sim.command(attack) {
        assert!(!error.contains("already attacking"), "{error}");
    }
}

#[test]
fn every_won_province_falls_even_while_its_trade_is_under_way() {
    let (mut sim, _) = zanzibar_game();
    for _ in 0..20 {
        sim.step();
    }
    let (a, b, _) = battle(&mut sim, 200, 10);
    let traded = |sim: &Simulation, p: ProvinceId| {
        sim.world
            .shipments
            .iter()
            .filter(|s| s.from_province == Some(p) || s.to_province == Some(p))
            .count()
    };
    // Every province of the defender that borders the attacker, won at once, so
    // each stays linked to the attacker's own land once taken.
    let graph = geography::province_adjacency(&sim.world.provinces);
    let mut held: Vec<ProvinceId> = sim
        .world
        .provinces
        .iter()
        .filter(|p| {
            p.owner == b
                && graph[p.id.0 as usize]
                    .iter()
                    .any(|q| sim.world.provinces[q.0 as usize].owner == a)
        })
        .map(|p| p.id)
        .collect();
    held.sort_by_key(|p| (std::cmp::Reverse(traded(&sim, *p)), p.0));
    let targets: Vec<ProvinceId> = held.into_iter().take(holdings(&sim, b) - 1).collect();
    assert!(targets.len() >= 2, "several bordering provinces");
    assert!(
        targets.iter().any(|p| traded(&sim, *p) > 0),
        "a won province still has cargo under way"
    );
    let war = geopolitics::war_between(&sim.world, a, b).unwrap();
    let day = sim.world.day;
    sim.world.wars[war].battles = targets
        .iter()
        .map(|p| geopolitics::Battle {
            province: *p,
            attacker: a,
            defender: b,
            started: day,
            attacker_ground: GROUND_GOAL,
            defender_ground: 0,
            last: None,
            strikes: vec![],
            clicks: vec![],
        })
        .collect();
    // A siege starts no new trade, so each province falls once the cargo already
    // under way has landed, rather than waiting on trade that never stops.
    let landed = sim
        .world
        .shipments
        .iter()
        .filter(|s| {
            targets
                .iter()
                .any(|p| s.from_province == Some(*p) || s.to_province == Some(*p))
        })
        .map(|s| s.arrives)
        .max()
        .unwrap_or(day);
    let money = sim.world.total_money();
    while sim.world.day <= landed + 2 {
        sim.step();
        assert_eq!(sim.world.total_money(), money);
        if targets
            .iter()
            .all(|p| sim.world.provinces[p.0 as usize].owner == a)
        {
            break;
        }
    }
    for p in &targets {
        assert_eq!(
            sim.world.provinces[p.0 as usize].owner,
            a,
            "{} still has {} shipments",
            sim.world.provinces[p.0 as usize].name,
            traded(&sim, *p)
        );
    }
}

#[test]
fn an_open_ended_auto_fight_keeps_fighting_until_stopped() {
    let (mut sim, zanzibar, home) = invaded(100_000);
    sim.command(Command::SetAutoFight {
        actor: zanzibar,
        days: geopolitics::AUTO_FIGHT_FOREVER,
        permille: 100,
    })
    .unwrap();
    for _ in 0..40 {
        sim.step();
        let Some(battle) = tracked(&sim, home) else {
            break;
        };
        assert!(battle.last.unwrap().defender_damage > 0, "still fighting");
    }
    assert!(
        sim.world.countries[zanzibar.0 as usize]
            .army
            .auto_fight
            .is_some()
    );
    sim.command(Command::SetAutoFight {
        actor: zanzibar,
        days: 0,
        permille: 0,
    })
    .unwrap();
    assert!(
        sim.world.countries[zanzibar.0 as usize]
            .army
            .auto_fight
            .is_none()
    );
}

#[test]
fn an_assault_out_of_reach_is_called_off() {
    let (mut sim, zanzibar) = zanzibar_game();
    let enemy = rival(&sim, zanzibar);
    sim.world.countries[zanzibar.0 as usize].army.divisions = 20;
    sim.world.countries[zanzibar.0 as usize].army.equipment[Good::InfantryWeapons] = 60;
    // An inland province of the enemy that no Zanzibar province borders.
    let far = sim
        .world
        .provinces
        .iter()
        .find(|p| p.owner == enemy && !sim.within_reach(zanzibar, p.id))
        .expect("an unreachable province")
        .id;
    sim.world.wars.push(geopolitics::War {
        attacker: zanzibar,
        defender: enemy,
        started: sim.world.day,
        taken: vec![],
        attacker_losses: 0,
        defender_losses: 0,
        siege: None,
        battles: vec![geopolitics::Battle {
            province: far,
            attacker: zanzibar,
            defender: enemy,
            started: sim.world.day,
            attacker_ground: 0,
            defender_ground: 0,
            last: None,
            strikes: vec![],
            clicks: vec![],
        }],
        cooldowns: vec![],
        last_stands: vec![],
    });
    assert!(sim.attack_route(zanzibar, far).is_err());
    sim.step();
    assert!(tracked(&sim, far).is_none());
    assert!(
        sim.world
            .news
            .iter()
            .any(|n| n.text.contains("out of reach"))
    );
}

#[test]
fn a_won_battle_is_not_held_open_by_freight_crossing_the_province() {
    let (base, _) = zanzibar_game();
    // Front provinces start as dead ends. Hand the attacker one province beside
    // an inner junction of the defender's corridors, so that junction becomes
    // the front, as happens once a conquest reaches a country's core.
    let mut found = None;
    'search: for &(a, b) in &base.world.land_borders {
        if !base.world.countries[a.0 as usize].ai
            || !base.world.countries[b.0 as usize].ai
            || holdings(&base, a) < 3
            || holdings(&base, b) < 4
        {
            continue;
        }
        let probe = Simulation::new(base.world.clone());
        for hub in base.world.provinces.iter().filter(|p| p.owner == b) {
            let around = neighbours(&probe, b, hub.id);
            if around.len() < 3 {
                continue;
            }
            let mut world = base.world.clone();
            if world.assign_owner(around[0].0, a).is_err() {
                continue;
            }
            let mut sim = Simulation::new(world);
            sim.world.countries[a.0 as usize].army.divisions = 300;
            sim.world.countries[b.0 as usize].army.divisions = 10;
            if sim
                .command(Command::Diplomacy {
                    actor: a,
                    target: b,
                    act: Act::DeclareWar,
                })
                .is_err()
            {
                continue;
            }
            if sim.attack_targets(a).contains(&hub.id) && neighbours(&sim, b, hub.id).len() >= 2 {
                found = Some((sim, a, b, hub.id));
                break 'search;
            }
        }
    }
    let (mut sim, a, b, province) = found.expect("a province with two defending neighbours");
    sim.command(Command::LaunchAttack { actor: a, province })
        .unwrap();
    let mut won = None;
    for _ in 0..400 {
        // The test is about freight, not recruitment: AI armies are held at the
        // sizes above, or a defender rebuilding during the siege can hold it off.
        sim.world.countries[a.0 as usize].army.divisions = 300;
        sim.world.countries[b.0 as usize].army.divisions = 10;
        sim.step();
        if won.is_none() && sim.world.besieged(province) {
            won = Some(sim.world.day);
            transit_is_refused(&mut sim, b, province);
        }
        if sim.world.provinces[province.0 as usize].owner == a {
            break;
        }
    }
    let won = won.expect("the attacker reached 320 ground");
    assert_eq!(sim.world.provinces[province.0 as usize].owner, a);
    // Cargo already under way arrives within days; the capture must follow.
    assert!(sim.world.day <= won + 30, "capture stalled after the win");
}

/// The owner's provinces with a corridor to `p`, and those corridors.
fn neighbours(sim: &Simulation, owner: CountryId, p: ProvinceId) -> Vec<(ProvinceId, usize)> {
    let f = sim.world.local_freight.as_ref().unwrap();
    f.links()
        .iter()
        .enumerate()
        .filter_map(|(i, l)| {
            let other = if l.a == p {
                l.b
            } else if l.b == p {
                l.a
            } else {
                return None;
            };
            (sim.world.provinces[other.0 as usize].owner == owner).then_some((other, i))
        })
        .collect()
}

/// With every other corridor out of one neighbour closed, the only route to a
/// second neighbour crosses the besieged province, so the order is refused.
fn transit_is_refused(sim: &mut Simulation, owner: CountryId, besieged: ProvinceId) {
    let around = neighbours(sim, owner, besieged);
    let (from, kept) = around
        .iter()
        .copied()
        .find(|(x, _)| {
            Good::ALL
                .into_iter()
                .any(|g| sim.world.province_stock(*x)[g] > 0)
        })
        .expect("a stocked neighbour");
    let (to, _) = around
        .iter()
        .copied()
        .find(|(y, _)| *y != from)
        .expect("a second neighbour");
    let good = Good::ALL
        .into_iter()
        .find(|g| sim.world.province_stock(from)[*g] > 0)
        .unwrap();
    let others: Vec<usize> = {
        let f = sim.world.local_freight.as_ref().unwrap();
        f.links()
            .iter()
            .enumerate()
            .filter(|(i, l)| *i != kept && (l.a == from || l.b == from))
            .map(|(i, _)| i)
            .collect()
    };
    for &link in &others {
        sim.command(Command::SetLocalLink {
            actor: owner,
            link,
            open: false,
        })
        .unwrap();
    }
    let cargo = sim.world.local_freight.as_ref().unwrap().cargo().len();
    assert!(sim.dispatch_local(owner, from, to, good, 1).is_err());
    assert_eq!(
        sim.world.local_freight.as_ref().unwrap().cargo().len(),
        cargo
    );
    for &link in &others {
        sim.command(Command::SetLocalLink {
            actor: owner,
            link,
            open: true,
        })
        .unwrap();
    }
}
