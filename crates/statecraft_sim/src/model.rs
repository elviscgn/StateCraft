use serde::{Deserialize, Serialize};
use std::fmt;

pub const GOOD_COUNT: usize = 5;
pub const INDUSTRY_COUNT: usize = 5;
pub const STOCK_CAPACITY: u32 = 2_000; // tonnes per good per national stockpile
pub const MAX_LEVEL: u16 = 10;
pub const BUILD_DAYS: u8 = 5;
pub const PLAYER: CountryId = CountryId(0);
pub type Inventory = [u32; GOOD_COUNT];
pub type Money = i64; // indivisible Crowns, the one world currency; every payment has a counterparty

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountryId(pub u16);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvinceId(pub u16);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettlementId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(usize)]
pub enum Good {
    Grain,
    Food,
    IronOre,
    Steel,
    Tools,
}
impl Good {
    pub const ALL: [Self; GOOD_COUNT] = [
        Self::Grain,
        Self::Food,
        Self::IronOre,
        Self::Steel,
        Self::Tools,
    ];
    pub const fn index(self) -> usize {
        self as usize
    }
    pub const fn name(self) -> &'static str {
        match self {
            Self::Grain => "Grain",
            Self::Food => "Food",
            Self::IronOre => "Iron ore",
            Self::Steel => "Steel",
            Self::Tools => "Tools",
        }
    }
    pub const fn base_price(self) -> Money {
        match self {
            Self::Grain => 12,
            Self::Food => 32,
            Self::IronOre => 20,
            Self::Steel => 48,
            Self::Tools => 180,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(usize)]
pub enum Industry {
    Farm,
    Mine,
    FoodWorks,
    SteelWorks,
    ToolWorks,
}

#[derive(Clone, Copy, Debug)]
pub struct Recipe {
    pub name: &'static str,
    pub inputs: Inventory,
    pub output: Good,
    pub output_amount: u32,
    pub workers: u32,
    pub energy: u32, // MWh per daily batch
    pub cost: Money,
}
impl Industry {
    pub const ALL: [Self; INDUSTRY_COUNT] = [
        Self::Farm,
        Self::Mine,
        Self::FoodWorks,
        Self::SteelWorks,
        Self::ToolWorks,
    ];
    pub const fn index(self) -> usize {
        self as usize
    }
    pub const fn recipe(self) -> Recipe {
        match self {
            Self::Farm => Recipe {
                name: "Farm",
                inputs: [0; 5],
                output: Good::Grain,
                output_amount: 3,
                workers: 5,
                energy: 0,
                cost: 300,
            },
            Self::Mine => Recipe {
                name: "Iron mine",
                inputs: [0; 5],
                output: Good::IronOre,
                output_amount: 4,
                workers: 10,
                energy: 2,
                cost: 450,
            },
            Self::FoodWorks => Recipe {
                name: "Food works",
                inputs: [3, 0, 0, 0, 0],
                output: Good::Food,
                output_amount: 2,
                workers: 10,
                energy: 2,
                cost: 400,
            },
            Self::SteelWorks => Recipe {
                name: "Steel works",
                inputs: [0, 0, 3, 0, 0],
                output: Good::Steel,
                output_amount: 2,
                workers: 15,
                energy: 6,
                cost: 800,
            },
            Self::ToolWorks => Recipe {
                name: "Tool works",
                inputs: [0, 0, 0, 2, 0],
                output: Good::Tools,
                output_amount: 1,
                workers: 12,
                energy: 4,
                cost: 1_100,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Build {
    Industry(Industry),
    Grid,
}
impl Build {
    pub const ALL: [Self; 6] = [
        Self::Industry(Industry::Farm),
        Self::Industry(Industry::Mine),
        Self::Industry(Industry::FoodWorks),
        Self::Industry(Industry::SteelWorks),
        Self::Industry(Industry::ToolWorks),
        Self::Grid,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Industry(i) => i.recipe().name,
            Self::Grid => "Local grid (+24 MWh)",
        }
    }
    pub fn materials(self) -> Inventory {
        match self {
            Self::Industry(Industry::Farm) => [0, 0, 0, 0, 2],
            _ => [0, 0, 0, 6, 2],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bottleneck {
    #[default]
    Idle,
    Operating,
    Labour,
    Power,
    Input(Good),
    Storage,
    Cash,
    Deposit,
    Demand,
}
impl fmt::Display for Bottleneck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Idle => f.write_str("Idle"),
            Self::Operating => f.write_str("Operating"),
            Self::Labour => f.write_str("Workers"),
            Self::Power => f.write_str("Electricity"),
            Self::Input(g) => write!(f, "Needs {}", g.name()),
            Self::Storage => f.write_str("Storage full"),
            Self::Cash => f.write_str("Wage funds"),
            Self::Deposit => f.write_str("Deposit exhausted"),
            Self::Demand => f.write_str("Working buffer stocked"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountryReport {
    pub produced: Inventory,
    pub household_consumed: Inventory,
    pub unmet_food: u32,
    pub workers: u32,
    pub wages: Money,
    pub tax: Money,
    pub exports: Money,
    pub imports: Money,
    pub sales: Money,
    pub dividends: Money,
    pub public_transfers: Money,
    pub equity: Money,
    /// Public education, healthcare and governance spending (part of the disbursement).
    #[serde(default)]
    pub public_services: Money,
    /// Of `public_services`, the share diverted as rents by corruption.
    #[serde(default)]
    pub diverted: Money,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Country {
    #[serde(default)]
    pub flag: String,
    /// Display name of the shared world currency ([`CURRENCY`]); no exchange is modelled.
    #[serde(default = "default_currency")]
    pub currency: String,
    pub id: CountryId,
    pub name: String,
    pub color: [u8; 3],
    pub treasury: Money,
    pub industry_cash: Money,
    pub household_cash: Money,
    pub stock: Inventory,
    pub trade_open: bool,
    pub ai: bool,
    pub report: CountryReport,
    /// Skills, health and institutions built by public services. Legacy saves load
    /// neutral and inactive, so their rules are unchanged.
    #[serde(default)]
    pub society: crate::Society,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Construction {
    pub build: Build,
    pub days_left: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Province {
    #[serde(default)]
    pub geometry: Vec<crate::GeoPolygon>,
    pub id: ProvinceId,
    pub name: String,
    pub owner: CountryId,
    /// Fixed-point map coordinates, hundredths of a map unit. Never renderer floats.
    pub polygon: Vec<[i32; 2]>,
    pub center: [i32; 2],
    pub fertile: bool,
    pub iron_deposit: u32,
    pub energy: u32,
    pub grid_level: u16,
    pub industries: [u16; INDUSTRY_COUNT],
    pub construction: Option<Construction>,
    pub status: [Bottleneck; INDUSTRY_COUNT],
    pub last_batches: [u32; INDUSTRY_COUNT],
    pub energy_used: u32,
    pub workers_used: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settlement {
    pub id: SettlementId,
    pub province: ProvinceId,
    pub name: String,
    /// Simulated residents. Each stands for `World::people_per_resident` people.
    pub population: u32,
    pub position: [i32; 2],
    /// Dispersed villages and farms of the province rather than one built-up place.
    #[serde(default)]
    pub rural: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeRoute {
    pub a: CountryId,
    pub b: CountryId,
    pub capacity: u32, // tonnes departed per day, shared both directions and all goods
    pub travel_days: u8,
    pub enabled: bool,
    pub last_volume: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shipment {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_province: Option<ProvinceId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_province: Option<ProvinceId>,
    pub from: CountryId,
    pub to: CountryId,
    pub route: u16,
    pub good: Good,
    pub amount: u32,
    pub departed: u64,
    pub arrives: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Market {
    pub prices: [Money; GOOD_COUNT],
    pub supply: Inventory,
    pub demand: Inventory,
    pub traded: Inventory,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    pub produced: [u64; GOOD_COUNT],
    pub recipe_inputs: [u64; GOOD_COUNT],
    pub consumed: [u64; GOOD_COUNT],
    pub construction: [u64; GOOD_COUNT],
    pub traded: [u64; GOOD_COUNT],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapKind {
    #[default]
    Prototype,
    Earth,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct World {
    /// Opt-in bounded local inventory mode. Absent in legacy campaigns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_freight: Option<crate::provincial_freight::FreightWorld>,
    #[serde(default)]
    pub deposits: Vec<crate::natural::Deposit>,
    #[serde(default)]
    pub map: MapKind,
    /// How many real people one simulated resident represents. Presentation and
    /// calibration only: rules count residents. Saves from before scaling load as 1.
    #[serde(default = "one_person")]
    pub people_per_resident: u32,
    pub day: u64,
    pub countries: Vec<Country>,
    pub provinces: Vec<Province>,
    pub settlements: Vec<Settlement>,
    pub routes: Vec<TradeRoute>,
    pub shipments: Vec<Shipment>,
    pub market: Market,
    pub ledger: Ledger,
    /// Set once the player picks a nation; that choice holds for the whole game.
    #[serde(default)]
    pub nation_chosen: bool,
}
impl World {
    pub fn provincial_campaign(&self) -> bool {
        self.local_freight.as_ref().is_some_and(|f| f.campaign())
    }
    pub fn province_stock(&self, id: ProvinceId) -> Inventory {
        self.local_freight
            .as_ref()
            .and_then(|f| f.warehouses().iter().find(|w| w.province == id))
            .map_or(
                self.countries[self.provinces[id.0 as usize].owner.0 as usize].stock,
                |w| w.stock,
            )
    }
    pub fn province_incoming(&self, id: ProvinceId, good: Good) -> u64 {
        self.local_freight
            .as_ref()
            .map_or(0, |f| f.incoming(id, good))
            + self
                .shipments
                .iter()
                .filter(|s| s.to_province == Some(id) && s.good == good)
                .map(|s| u64::from(s.amount))
                .sum::<u64>()
    }
    pub fn country_stock(&self, owner: CountryId) -> [u64; GOOD_COUNT] {
        let mut stocks = self.countries[owner.0 as usize].stock.map(u64::from);
        if let Some(f) = &self.local_freight {
            for w in f.warehouses().iter().filter(|w| w.owner == owner) {
                for (total, stock) in stocks.iter_mut().zip(w.stock) {
                    *total += u64::from(stock);
                }
            }
        }
        stocks
    }
    /// Three days of recipe inputs, four of household purchases and a small
    /// construction reserve. These targets are not stock or guaranteed demand.
    pub fn province_target(&self, id: ProvinceId) -> Inventory {
        let p = &self.provinces[id.0 as usize];
        let population: u32 = self
            .settlements
            .iter()
            .filter(|s| s.province == id)
            .map(|s| s.population)
            .sum();
        let mut target = [
            0,
            population.div_ceil(100) * 4,
            0,
            6,
            6 + population.div_ceil(500) * 4,
        ];
        for i in Industry::ALL {
            for (g, quantity) in i.recipe().inputs.iter().enumerate() {
                target[g] += quantity * u32::from(p.industries[i.index()]) * 4 * 3;
            }
        }
        target.map(|n| n.min(STOCK_CAPACITY / 2))
    }

    /// Real people represented by a country's residents.
    pub fn people(&self, country: CountryId) -> u64 {
        u64::from(self.population(country)) * u64::from(self.people_per_resident)
    }
    pub fn population(&self, country: CountryId) -> u32 {
        self.settlements
            .iter()
            .filter(|s| self.provinces[s.province.0 as usize].owner == country)
            .map(|s| s.population)
            .sum()
    }
    pub fn workers(&self, province: ProvinceId) -> u32 {
        self.settlements
            .iter()
            .filter(|s| s.province == province)
            .map(|s| s.population / 2)
            .sum()
    }
    pub fn household_demand(&self, country: CountryId) -> Inventory {
        let population = self.population(country);
        [0, population.div_ceil(100), 0, 0, population.div_ceil(500)]
    }
    pub fn total_money(&self) -> Money {
        self.countries
            .iter()
            .map(|c| c.treasury + c.industry_cash + c.household_cash)
            .sum()
    }
    pub fn total_goods(&self) -> [u64; GOOD_COUNT] {
        let mut result = [0; GOOD_COUNT];
        for c in &self.countries {
            for (sum, stock) in result.iter_mut().zip(c.stock) {
                *sum += u64::from(stock);
            }
        }
        for s in &self.shipments {
            result[s.good.index()] += u64::from(s.amount);
        }
        if let Some(freight) = &self.local_freight {
            for (total, local) in result.iter_mut().zip(freight.total_goods()) {
                *total += local;
            }
        }
        result
    }
    /// Stable diagnostic checksum, not a cryptographic integrity guarantee.
    pub fn checksum(&self) -> u64 {
        serde_json::to_vec(self)
            .expect("integer-only state serializes")
            .iter()
            .fold(0xcbf29ce484222325, |hash, byte| {
                (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
            })
    }
    pub fn build_quote(
        &self,
        actor: CountryId,
        province: ProvinceId,
        build: Build,
    ) -> Result<Money, String> {
        let p = self
            .provinces
            .get(province.0 as usize)
            .ok_or("Unknown province")?;
        let c = self
            .countries
            .get(actor.0 as usize)
            .ok_or("Unknown country")?;
        if p.owner != actor {
            return Err("You can build only in your own territory".into());
        }
        if p.construction.is_some() {
            return Err("A project is already under construction".into());
        }
        let (cost, level) = match build {
            Build::Industry(i) => {
                if i == Industry::Farm && !p.fertile {
                    return Err("This province has no farmland".into());
                }
                if i == Industry::Mine && p.iron_deposit == 0 {
                    return Err("This province has no iron deposit".into());
                }
                (i.recipe().cost, p.industries[i.index()])
            }
            Build::Grid => {
                if p.energy > 9_976 {
                    return Err("Local energy budget limit reached".into());
                }
                (450, p.grid_level)
            }
        };
        if level >= MAX_LEVEL {
            return Err("Maximum installed capacity reached (10 units)".into());
        }
        let price = cost * (1 + i64::from(level));
        if c.treasury < price {
            return Err(format!("Requires {price} {} in the treasury", c.currency));
        }
        let stock = match &self.local_freight {
            Some(freight) => {
                &freight
                    .warehouses()
                    .iter()
                    .find(|w| w.province == province && w.owner == actor)
                    .ok_or("No owned warehouse in province")?
                    .stock
            }
            None => &c.stock,
        };
        for g in Good::ALL {
            if stock[g.index()] < build.materials()[g.index()] {
                return Err(format!(
                    "Requires {} t {}",
                    build.materials()[g.index()],
                    g.name()
                ));
            }
        }
        Ok(price)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    SetAutoFreight {
        actor: CountryId,
        enabled: bool,
    },
    SetLocalLink {
        actor: CountryId,
        link: usize,
        open: bool,
    },
    UpgradeLocalLink {
        actor: CountryId,
        link: usize,
    },

    Build {
        actor: CountryId,
        province: ProvinceId,
        build: Build,
    },
    Demolish {
        actor: CountryId,
        province: ProvinceId,
        build: Build,
    },
    SetTrade {
        actor: CountryId,
        open: bool,
    },
    /// Permille shares of the daily public disbursement for each service.
    SetPublicServices {
        actor: CountryId,
        education: u16,
        healthcare: u16,
        governance: u16,
    },
}

/// Legacy saves did not carry a denomination. Do not infer one from a country name.
fn one_person() -> u32 {
    1
}
/// The one currency every account is kept in. Countries have no money of their own yet.
pub const CURRENCY: &str = "Crowns";
pub fn default_currency() -> String {
    CURRENCY.into()
}
