//! Interactive, in-memory demonstration of the isolated local production model.
use statecraft_sim::PerGood;
use statecraft_sim::{
    CountryId, Good, Industry, ProvinceId,
    provincial_freight::{FreightWorld, Link, Warehouse},
    provincial_production::{Facility, LocalAccounts, ProductionWorld},
};
use std::io::{self, BufRead, Write};

fn scenario() -> Result<ProductionWorld, String> {
    let warehouses = vec![
        Warehouse {
            province: ProvinceId(0),
            owner: CountryId(0),
            capacity: 20,
            stock: [0, 0, 12, 0, 0].into(),
            reserve: PerGood::splat(0),
        },
        Warehouse {
            province: ProvinceId(1),
            owner: CountryId(0),
            capacity: 20,
            stock: PerGood::splat(0),
            reserve: PerGood::splat(0),
        },
    ];
    let links = vec![Link {
        a: ProvinceId(0),
        b: ProvinceId(1),
        capacity: 2,
        travel_days: 2,
        used: 0,
    }];
    ProductionWorld::new(
        FreightWorld::new(warehouses, links)?,
        vec![
            Facility::new(ProvinceId(0), CountryId(0), Industry::SteelWorks, 15, 6, 1),
            Facility::new(ProvinceId(1), CountryId(0), Industry::ToolWorks, 12, 4, 1),
        ],
    )?
    .with_accounts(vec![LocalAccounts {
        owner: CountryId(0),
        industry_cash: 150,
        household_cash: 0,
    }])
}

fn status(world: &ProductionWorld) {
    let f = world.freight();
    println!(
        "Day {} | link used {}/{} tonnes today; travel {} days",
        f.day(),
        f.links()[0].used,
        f.links()[0].capacity,
        f.links()[0].travel_days
    );
    for (name, w) in ["Steelworks", "Toolworks"].into_iter().zip(f.warehouses()) {
        println!(
            "{name}: iron {} t, steel {} t, tools {} t",
            w.stock[Good::IronOre.index()],
            w.stock[Good::Steel.index()],
            w.stock[Good::Tools.index()]
        );
    }
    if f.cargo().is_empty() {
        println!("In transit: none");
    }
    for c in f.cargo() {
        println!(
            "In transit: {} t {} from {} to {}, arrives day {}",
            c.quantity,
            c.good.name(),
            c.from.0,
            c.to.0,
            c.arrival
        );
    }
    let a = &world.accounts().expect("funded demo")[0];
    println!(
        "Accounts: enterprise {} Crowns, households {} Crowns",
        a.industry_cash, a.household_cash
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut world = scenario()?;
    let mut checkpoint: Option<Vec<u8>> = None;
    println!(
        "Isolated provincial freight demo; no campaign goods or saves are used.\nCommands: status, produce, dispatch <tonnes>, day, save, load, help, quit\nTry: produce, dispatch 2, save, day, produce, day, produce.\nEach facility can produce once per day; shipments arrive after two days."
    );
    status(&world);
    let stdin = io::stdin();
    for line in stdin.lock().lines() {
        let line = line?;
        let mut parts = line.split_whitespace();
        match (parts.next(), parts.next(), parts.next()) {
            (Some("status"), None, None) => status(&world),
            (Some("produce"), None, None) => match world.produce_day() {
                Ok(b) => println!(
                    "Production batches: steelworks {}, toolworks {}",
                    b[0], b[1]
                ),
                Err(e) => println!("Production rejected: {e}"),
            },
            (Some("dispatch"), Some(n), None) => match n.parse::<u32>() {
                Ok(n) => match world.freight_mut().dispatch(
                    CountryId(0),
                    ProvinceId(0),
                    ProvinceId(1),
                    Good::Steel,
                    n,
                ) {
                    Ok(()) => println!("Dispatched {n} t steel"),
                    Err(e) => println!("Dispatch rejected: {e}"),
                },
                Err(_) => println!("Enter a whole number of tonnes"),
            },
            (Some("day"), None, None) => match world.freight_mut().step() {
                Ok(()) => {
                    println!("Advanced one day");
                    status(&world);
                }
                Err(e) => println!("Advance rejected: {e}"),
            },
            (Some("save"), None, None) => {
                checkpoint = Some(world.encode()?);
                println!("Saved in-memory checkpoint");
            }
            (Some("load"), None, None) => {
                if let Some(data) = &checkpoint {
                    world = ProductionWorld::decode(data)?;
                    println!("Restored in-memory checkpoint");
                    status(&world);
                } else {
                    println!("No checkpoint saved yet");
                }
            }
            (Some("help"), None, None) => {
                println!("status | produce | dispatch <tonnes> | day | save | load | quit")
            }
            (Some("quit"), None, None) => break,
            (None, _, _) => {}
            _ => println!("Unknown command; type help"),
        }
        io::stdout().flush()?;
    }
    Ok(())
}
