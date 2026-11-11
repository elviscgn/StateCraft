//! Save tool: the led country makes peace, hands every conquered province back
//! to its original owner, and sells its arsenal to AI governments at world
//! prices. Reads one checkpoint and writes another; the input is never changed.
//!
//! `cargo run -p statecraft_sim --example return-conquests -- IN.json OUT.json`
//!
//! The ground layout sidecar (`*.layout.json`) is bound to a world checksum, so
//! the game discards the old one for the new save and generates a sparse layout.
//! Re-stamp the old layout's own facilities and routes with the new save's
//! checksum before installing it (the tool prints a reminder).
//!
//! Nothing is created or destroyed: provinces change hands through the ordinary
//! ownership rules once their cargo has landed (a few game days pass), and each
//! weapon sold moves from the seller's arsenal to a buyer that pays for it.
use statecraft_sim::geopolitics::{self, Act};
use statecraft_sim::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(input), Some(output)) = (args.next(), args.next()) else {
        eprintln!("usage: return-conquests IN.json OUT.json");
        std::process::exit(2);
    };
    assert_ne!(input, output, "write to a new file");
    let raw = std::fs::read_to_string(&input).expect("read save");
    let world = persistence::decode(&raw).expect("decode save");
    let mut sim = Simulation::new(world);
    let me = sim.world.player();
    let name = sim.world.countries[me.0 as usize].name.clone();
    let start = sim.world.day;
    let goods = sim.world.total_goods();
    let money = sim.world.total_money();
    let ledger_before = sim.world.ledger.clone();
    println!("{name} on day {start}");

    // 1. Peace with every enemy.
    let enemies: Vec<CountryId> = sim
        .world
        .wars
        .iter()
        .filter_map(|w| {
            (w.attacker == me)
                .then_some(w.defender)
                .or((w.defender == me).then_some(w.attacker))
        })
        .collect();
    for enemy in enemies {
        let enemy_name = sim.world.countries[enemy.0 as usize].name.clone();
        sim.command(Command::Diplomacy {
            actor: me,
            target: enemy,
            act: Act::Peace,
        })
        .unwrap_or_else(|e| panic!("peace with {enemy_name}: {e}"));
        println!("  peace with {enemy_name}");
    }

    // 2. Hand conquered provinces back once no cargo is tied to them. Automatic
    //    domestic freight pauses and the provinces start no new trade meanwhile.
    let catalog = &geography::earth_catalog().provinces;
    assert_eq!(catalog.len(), sim.world.provinces.len(), "an Earth save");
    let _ = sim.command(Command::SetAutoFreight {
        actor: me,
        enabled: false,
    });
    let mut returned = 0;
    for _ in 0..60 {
        let held: Vec<(ProvinceId, CountryId)> = sim
            .world
            .provinces
            .iter()
            .zip(catalog)
            .filter(|(p, c)| p.owner == me && c.owner != me.0)
            .map(|(p, c)| (p.id, CountryId(c.owner)))
            .collect();
        if held.is_empty() {
            break;
        }
        let mut refused = std::collections::BTreeMap::<String, u32>::new();
        for (p, owner) in held {
            match sim.world.assign_owner(p, owner) {
                Ok(()) => returned += 1,
                Err(e) => *refused.entry(e).or_default() += 1,
            }
        }
        if std::env::var_os("RETURN_DEBUG").is_some() && !refused.is_empty() {
            eprintln!("day {}: {refused:?}", sim.world.day);
        }
        // Like a province being handed over after a cut-off, the rest start no
        // new trade, so the shipments already under way can land.
        let pending: Vec<ProvinceId> = sim
            .world
            .provinces
            .iter()
            .zip(catalog)
            .filter(|(p, c)| p.owner == me && c.owner != me.0)
            .map(|(p, _)| p.id)
            .collect();
        if !pending.is_empty() {
            for p in pending {
                if !sim.world.cut_off.contains(&p) {
                    sim.world.cut_off.push(p);
                }
            }
            sim.step();
        }
    }
    let _ = sim.command(Command::SetAutoFreight {
        actor: me,
        enabled: true,
    });
    let left = sim
        .world
        .provinces
        .iter()
        .zip(catalog)
        .filter(|(p, c)| p.owner == me && c.owner != me.0)
        .count();
    let held = sim.world.provinces.iter().filter(|p| p.owner == me).count();
    println!(
        "  returned {returned} provinces over {} days; {name} now holds {held}, {left} still pending",
        sim.world.day - start
    );
    assert_eq!(left, 0, "some provinces could not be returned");

    // 3. Sell the arsenal. Buyers are AI governments, richest first; each pays
    //    the world price from its treasury and spends at most a quarter of it on
    //    any one weapon. Heavy equipment joins its army; rifles go to its emptiest
    //    warehouse, for raising divisions.
    let mut income: Money = 0;
    let weapons: Vec<Good> = std::iter::once(Good::InfantryWeapons)
        .chain(geopolitics::EQUIPMENT.iter().map(|(g, _, _)| *g))
        .collect();
    let mut buyers: Vec<CountryId> = sim
        .world
        .countries
        .iter()
        .filter(|c| c.ai && sim.world.provinces.iter().any(|p| p.owner == c.id))
        .map(|c| c.id)
        .collect();
    buyers.sort_by_key(|c| {
        (
            std::cmp::Reverse(sim.world.countries[c.0 as usize].treasury),
            c.0,
        )
    });
    for g in weapons {
        let price = sim.world.market.prices[g].max(1);
        let mut stock = sim.world.countries[me.0 as usize].army.equipment[g];
        let mut sold = 0u32;
        for (i, &buyer) in buyers.iter().enumerate() {
            if stock == 0 {
                break;
            }
            let share = stock.div_ceil((buyers.len() - i) as u32);
            let budget = sim.world.countries[buyer.0 as usize].treasury.max(0) / 4;
            let mut q = share.min((budget / price).min(Money::from(u32::MAX)) as u32);
            if g == Good::InfantryWeapons {
                let Some(depot) = depot(&sim.world, buyer) else {
                    continue;
                };
                let f = sim.world.local_freight.as_mut().expect("campaign");
                let house = f.warehouse_mut(depot).expect("owned warehouse");
                let held: u32 = house.stock.iter().sum::<u32>() + house.reserve.iter().sum::<u32>();
                q = q.min(house.capacity.saturating_sub(held));
                if q == 0 {
                    continue;
                }
                house.stock[g] += q;
                // Rifles return from the arsenal to the goods economy.
                sim.world.ledger.consumed[g] -= u64::from(q);
            } else if q > 0 {
                sim.world.countries[buyer.0 as usize].army.equipment[g] += q;
            }
            if q == 0 {
                continue;
            }
            let paid = Money::from(q) * price;
            sim.world.countries[buyer.0 as usize].treasury -= paid;
            sim.world.countries[me.0 as usize].treasury += paid;
            sim.world.countries[me.0 as usize].army.equipment[g] -= q;
            stock -= q;
            sold += q;
            income += paid;
        }
        if sold > 0 || stock > 0 {
            println!("  sold {sold} {} at {price} each; {stock} unsold", g.name());
        }
    }
    println!("  arsenal sales raised {income}");
    let text = format!("{name} makes peace, returns its conquests and sells its arsenal");
    sim.world.news.push(geopolitics::News {
        day: sim.world.day,
        text,
    });

    // The ledger must still balance: goods only moved between owners.
    persistence::validate(&sim.world).expect("valid world");
    assert_eq!(sim.world.total_money(), money, "money is conserved");
    let out = |l: &Ledger, g: Good| {
        i128::from(l.recipe_inputs[g])
            + i128::from(l.consumed[g])
            + i128::from(l.construction[g])
            + i128::from(l.spoiled[g])
            - i128::from(l.produced[g])
    };
    for g in Good::ALL {
        let w = &sim.world;
        assert_eq!(
            i128::from(goods[g]) + out(&ledger_before, g),
            i128::from(w.total_goods()[g]) + out(&w.ledger, g),
            "{} is conserved",
            g.name()
        );
    }
    persistence::save_atomic(std::path::Path::new(&output), &sim.world).expect("write save");
    println!("wrote {output} (day {})", sim.world.day);
    println!(
        "layout: the old *.layout.json no longer matches; re-stamp it with checksum {} \
         keeping only {name}'s facilities, or the game will generate a new one",
        sim.world.checksum()
    );
}

/// The warehouse a country owns with the most free space.
fn depot(w: &World, c: CountryId) -> Option<ProvinceId> {
    let f = w.local_freight.as_ref()?;
    f.warehouses()
        .iter()
        .filter(|h| h.owner == c)
        .max_by_key(|h| {
            let held: u32 = h.stock.iter().sum::<u32>() + h.reserve.iter().sum::<u32>();
            (
                h.capacity.saturating_sub(held),
                std::cmp::Reverse(h.province.0),
            )
        })
        .map(|h| h.province)
}
