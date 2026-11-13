use serde::{Deserialize, Serialize};
use std::fmt;

pub use crate::goods::{
    Category, GOOD_COUNT, Good, INDUSTRY_COUNT, Industry, Inventory, Money, PerGood, Recipe,
    Source, Tier,
};
pub const STOCK_CAPACITY: u32 = 2_000; // units per good per national stockpile
/// A sanity bound on levels per industry per province, not a design cap: growth is
/// limited by workers, power, materials and construction prices that rise with
/// every level already installed.
pub const MAX_LEVEL: u16 = 250;
/// Levels the peak planning fixture installs.
pub const PEAK_LEVEL: u16 = 10;
/// Legacy prototype timing. Earth uses [`Build::days_on`].
pub const BUILD_DAYS: u16 = 5;
pub const PLAYER: CountryId = CountryId(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountryId(pub u16);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvinceId(pub u16);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettlementId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Build {
    Industry(Industry),
    /// Labour-intensive bootstrap producer of machine tools, equipped with ordinary tools.
    MachineToolWorkshop,
    Grid,
    PowerPlant(crate::PowerKind),
    /// Classrooms: seats that let funded teachers train more pupils at once.
    /// A school without paid teachers trains nobody (see [`crate::Society`]).
    School,
    /// Lecture halls and laboratories for advanced and technical training.
    /// They teach only as far as the workforce already supplies skilled staff.
    University,
    /// Quays, cranes and warehouses: sea lanes carry trade only between ports.
    Port,
    IndustrialPark,
    RoadAccess,
    /// Barracks and depots: troops are stationed here and supply nearby attacks.
    MilitaryBase,
}
/// Share of a level's steel that comes back when it is taken down.
pub const SALVAGE_PERCENT: u32 = 80;
/// Sea trade one port level handles a day, in kilotonnes (25,000 t).
pub const PORT_STEP: u32 = 25;
/// Lanes and ports carry ten times their stored size (2026-11-12). At one
/// times, lanes of ~150 a day shared by every good ran full for 85% of
/// buyer-seller pairs, so coal, ore, crude iron and steel barely crossed
/// borders and steel chains broke everywhere. Scaled where read, so saves and
/// their checksums are unchanged.
pub const LANE_SCALE: u32 = 10;
impl Build {
    /// Authored gameplay durations, in economic days (360 days/year). New Earth
    /// projects use these; an existing job's saved remainder is never rescaled.
    /// Small food chains give early feedback; advanced factories are commitments.
    pub const fn days_on(self, map: MapKind) -> u16 {
        if matches!(map, MapKind::Prototype) {
            return BUILD_DAYS;
        }
        match self {
            Self::Industry(i) => match i.output().tier() {
                Tier::Basic => 15,
                Tier::Industrial => 120,
                Tier::Advanced => 540,
                Tier::Frontier => 900,
            },
            Self::MachineToolWorkshop => 120,
            Self::Port => 45,
            Self::Grid | Self::PowerPlant(crate::PowerKind::Coal | crate::PowerKind::Gas) => 90,
            Self::PowerPlant(_) | Self::School => 60,
            Self::University => 180,
            Self::IndustrialPark => 120,
            Self::RoadAccess => 20,
            Self::MilitaryBase => 45,
        }
    }
    /// Every industry in catalogue order, then the local grid, schools and
    /// universities.
    pub const ALL: [Self; INDUSTRY_COUNT + 12] = {
        let mut out = [Self::Grid; INDUSTRY_COUNT + 12];
        let mut i = 0;
        while i < INDUSTRY_COUNT {
            out[i] = Self::Industry(Industry::ALL[i]);
            i += 1;
        }
        out[INDUSTRY_COUNT + 1] = Self::School;
        out[INDUSTRY_COUNT + 2] = Self::University;
        out[INDUSTRY_COUNT + 3] = Self::Port;
        out[INDUSTRY_COUNT + 4] = Self::PowerPlant(crate::PowerKind::Coal);
        out[INDUSTRY_COUNT + 5] = Self::PowerPlant(crate::PowerKind::Gas);
        out[INDUSTRY_COUNT + 6] = Self::PowerPlant(crate::PowerKind::Solar);
        out[INDUSTRY_COUNT + 7] = Self::PowerPlant(crate::PowerKind::Wind);
        out[INDUSTRY_COUNT + 8] = Self::IndustrialPark;
        out[INDUSTRY_COUNT + 9] = Self::RoadAccess;
        out[INDUSTRY_COUNT + 10] = Self::MachineToolWorkshop;
        out[INDUSTRY_COUNT + 11] = Self::MilitaryBase;
        out
    };
    pub fn name(self) -> &'static str {
        match self {
            Self::Industry(i) => i.recipe().name,
            Self::MachineToolWorkshop => "Basic machine-tool workshop",
            Self::PowerPlant(kind) => kind.name(),
            Self::Grid => "Local grid (+24 MW)",
            Self::School => "Schools",
            Self::University => "University",
            Self::Port => "Port",
            Self::IndustrialPark => "Industrial park (8 private plant levels)",
            Self::RoadAccess => "Road access",
            Self::MilitaryBase => "Military base",
        }
    }
    pub const fn industry(self) -> Option<Industry> {
        match self {
            Self::Industry(i) => Some(i),
            Self::MachineToolWorkshop => Some(Industry(Good::MachineTools)),
            _ => None,
        }
    }
    pub fn recipe_on(self, map: MapKind) -> Option<Recipe> {
        match self {
            Self::MachineToolWorkshop => Some(crate::goods::MACHINE_TOOL_WORKSHOP),
            Self::Industry(i) => Some(i.recipe_on(map)),
            _ => None,
        }
    }
    /// [`Self::materials`] on a map: the prototype fixtures keep their original
    /// six steel and two tools (two tools for a farm).
    pub fn materials_on(self, map: MapKind, level: u16) -> Inventory {
        match (map, self) {
            (MapKind::Prototype, Self::Industry(Industry::Farm)) => {
                PerGood::with(&[(Good::Tools, 2)])
            }
            (MapKind::Prototype, _) => PerGood::with(&[(Good::Steel, 6), (Good::Tools, 2)]),
            _ => self.materials(level),
        }
    }
    /// Steel recovered by removing the newest of `installed` levels: 80% of what
    /// that level's steel cost, and no cash.
    pub fn salvage_on(self, map: MapKind, installed: u16) -> u32 {
        if installed == 0 {
            return 0;
        }
        self.materials_on(map, installed - 1)[Good::Steel] * SALVAGE_PERCENT / 100
    }
    /// What the materials in `levels` levels of this building cost at these prices.
    pub fn worth_on(self, map: MapKind, levels: u16, prices: &PerGood<Money>) -> Money {
        (0..levels)
            .flat_map(|level| self.materials_on(map, level).into_iter().enumerate())
            .map(|(good, quantity)| Money::from(quantity) * prices[good])
            .sum()
    }
    /// Materials consumed by adding a level to one that has `level` already.
    pub fn materials(self, level: u16) -> Inventory {
        match self {
            Self::Industry(i) => crate::goods::materials(i, level),
            Self::MachineToolWorkshop => {
                PerGood::with(&[(Good::Steel, 6), (Good::Cement, 2), (Good::Tools, 4)])
            }
            Self::IndustrialPark => PerGood::with(&[
                (Good::Concrete, 6),
                (Good::Steel, 4),
                (Good::Tools, 2),
                (Good::ElectricalCables, 2),
            ]),
            Self::RoadAccess => {
                PerGood::with(&[(Good::Concrete, 4), (Good::Lumber, 2), (Good::Tools, 2)])
            }
            // Adding to a working plant is a flat price in steel, however many
            // the province already runs.
            Self::PowerPlant(_) if level >= 1 => PerGood::with(&[(Good::Steel, 60)]),
            Self::PowerPlant(kind) => PerGood::with(&[
                (Good::Steel, 4),
                (Good::ElectricalCables, 2),
                (Good::Transformers, 1),
                (
                    match kind {
                        crate::PowerKind::Solar => Good::SolarPanels,
                        crate::PowerKind::Wind => Good::WindTurbines,
                        _ => Good::Generators,
                    },
                    if kind == crate::PowerKind::Solar {
                        4
                    } else {
                        1
                    },
                ),
            ]),
            // Classrooms and lecture halls: building materials, plus computers
            // and furniture for a university.
            Self::MilitaryBase => PerGood::with(&[(Good::Steel, 12), (Good::Tools, 2)]),
            Self::School => PerGood::with(&[
                (Good::Cement, 4),
                (Good::Lumber, 4),
                (Good::Steel, 2),
                (Good::Furniture, 2),
            ]),
            // Quays, cranes and sheds.
            Self::Port => PerGood::with(&[
                (Good::Concrete, 8),
                (Good::Steel, 6),
                (Good::Cement, 4),
                (Good::Tools, 2),
            ]),
            Self::University => PerGood::with(&[
                (Good::Concrete, 6),
                (Good::Steel, 6),
                (Good::Furniture, 4),
                (Good::Computers, 2),
            ]),
            // Lines and substations first; generating sets once the grid grows.
            Self::Grid if level < 2 => PerGood::with(&[
                (Good::Steel, 4),
                (Good::ElectricalCables, 2),
                (Good::Tools, 1),
            ]),
            // Generation then rotates through thermal sets, solar arrays and
            // wind farms, each tied in through a transformer.
            Self::Grid => match level % 3 {
                2 => PerGood::with(&[
                    (Good::Steel, 4),
                    (Good::ElectricalCables, 2),
                    (Good::Generators, 1),
                    (Good::Transformers, 1),
                ]),
                0 => PerGood::with(&[
                    (Good::Steel, 2),
                    (Good::ElectricalCables, 2),
                    (Good::SolarPanels, 4),
                    (Good::Transformers, 1),
                ]),
                _ => PerGood::with(&[
                    (Good::Steel, 4),
                    (Good::ElectricalCables, 2),
                    (Good::WindTurbines, 1),
                    (Good::Transformers, 1),
                ]),
            },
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
    Freight,
    Cash,
    Deposit,
    Demand,
    /// Output would sell for less than its wages and inputs at world prices.
    Unprofitable,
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
            Self::Freight => f.write_str("Connect road or rail to the port / warehouse"),
            Self::Cash => f.write_str("Wage funds"),
            Self::Deposit => f.write_str("Deposit exhausted"),
            Self::Demand => f.write_str("Working buffer stocked"),
            Self::Unprofitable => f.write_str("Unprofitable at world prices"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountryReport {
    /// Whole fuel units burned for grid generation today: coal, natural gas.
    #[serde(default)]
    pub power_fuel: [u32; 2],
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
    /// Tonnes sold abroad and bought from abroad today.
    #[serde(default)]
    pub exported: Inventory,
    #[serde(default)]
    pub imported: Inventory,
    /// Import tariffs paid by this country's buyers into its own treasury.
    #[serde(default)]
    pub tariffs: Money,
    /// Profits of foreign-owned companies sent home, and profits received from
    /// this country's companies abroad.
    #[serde(default)]
    pub repatriated: Money,
    #[serde(default)]
    pub foreign_income: Money,
    /// Private (domestic and foreign) construction paid today, and soldiers' pay.
    #[serde(default)]
    pub private_investment: Money,
    #[serde(default)]
    pub military: Money,
    /// Warehouse pay for stock held above twice the working buffer.
    #[serde(default)]
    pub storage_costs: Money,
    /// Households' service purchases today, the wages they paid and the service
    /// workers employed (see [`crate::services`]).
    #[serde(default)]
    pub service_sales: Money,
    #[serde(default)]
    pub service_wages: Money,
    #[serde(default)]
    pub service_workers: u32,
    /// What households wanted to buy today (need plus discretionary spending),
    /// whether or not the goods were in their warehouses.
    #[serde(default)]
    pub wanted: Inventory,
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
    /// Tax, spending, trade and investment policy. Legacy saves load the old rules.
    #[serde(default)]
    pub policy: crate::Policy,
    #[serde(default)]
    pub army: crate::Army,
    /// National wage level, permille of the 2-Crown prototype wage. It falls when
    /// firms cannot pay their workers and rises when labour is short.
    #[serde(default = "full_wage")]
    pub wage: u32,
    /// Production and exports accumulated since the last monthly snapshot.
    #[serde(default)]
    pub month: crate::history::Tally,
    /// Households' usual daily income (a thirty-day average), which sets their
    /// spending on Earth. A record, not a money account.
    #[serde(default)]
    pub income: Money,
    /// Household purchases wanted on the last day (need plus discretionary
    /// spending). Retailers stock what customers asked for, so this sets the
    /// consumer part of warehouse targets and import orders.
    #[serde(default)]
    pub demand: Inventory,
    /// Intended discretionary purchases, in hundredths of a Crown. These are
    /// not cash accounts; actual savings bound and pay every purchase.
    #[serde(default)]
    pub purchase_plans: PerGood<Money>,
    /// A legal, budgeted public project waiting for its material deliveries.
    #[serde(default)]
    pub public_project: Option<(ProvinceId, Build)>,
    /// National experience and skill allocation.
    #[serde(default)]
    pub progress: crate::progress::Progress,
    /// The day this government last defaulted on its bonds ([`crate::debt`]).
    /// Left out of saves while it never has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defaulted: Option<u64>,
    /// Bread need households could not buy this year, in food units
    /// ([`crate::demography`]). Left out of saves while zero.
    #[serde(default, skip_serializing_if = "crate::model::is_zero_u64")]
    pub unfed: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Construction {
    pub build: Build,
    pub days_left: u16,
    /// A private investor's home country; `None` is a state project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub investor: Option<CountryId>,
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
    /// MW by coal, gas, solar, wind. The remainder of energy is inherited generation.
    #[serde(default)]
    pub generation: [u32; 4],
    /// Unspent MW-days from already consumed whole fuel units (coal, gas).
    #[serde(default)]
    pub fuel_credit: [u16; 2],
    #[serde(default)]
    pub power_output: u32,
    pub industries: PerGood<u16>,
    #[serde(default, skip_serializing_if = "zero_levels")]
    pub machine_tool_workshops: u16,
    #[serde(default, skip_serializing_if = "zero_workshop_batches")]
    pub workshop_last_batches: u32,
    pub construction: Option<Construction>,
    /// Installed school levels; each seats [`crate::society::SCHOOL_SEATS`]
    /// residents of school age. Older saves load with none.
    #[serde(default)]
    pub schools: u16,
    #[serde(default, skip_serializing_if = "zero_levels")]
    pub military_bases: u16,
    /// Installed university levels; each enrols
    /// [`crate::society::UNIVERSITY_SEATS`] residents of student age.
    #[serde(default)]
    pub universities: u16,
    /// Installed port levels; each handles [`PORT_STEP`] of sea trade a day.
    /// Older saves load with none, and with every lane treated as overland.
    #[serde(default)]
    pub ports: u16,
    #[serde(default)]
    pub industrial_parks: u16,
    /// Site access, separate from inter-province corridor capacity.
    #[serde(default)]
    pub road_access: u16,
    /// On the sea: only coastal provinces can build ports.
    #[serde(default)]
    pub coastal: bool,
    pub status: PerGood<Bottleneck>,
    pub last_batches: PerGood<u32>,
    pub energy_used: u32,
    pub workers_used: u32,
    /// Consecutive maintenance rounds each industry's idle levels have missed.
    #[serde(default)]
    pub neglected: PerGood<u8>,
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
    /// Between countries with no land border: it carries trade only as far as
    /// both countries' ports allow (see [`World::lane_capacity`]). Older saves
    /// load every lane as overland.
    #[serde(default)]
    pub sea: bool,
}
impl TradeRoute {
    /// What the lane carries a day before ports are considered: its stored
    /// size times [`LANE_SCALE`].
    pub fn carries(&self) -> u32 {
        self.capacity.saturating_mul(LANE_SCALE)
    }
}

/// An import the treasury keeps buying, a day at a time, until it is filled or
/// cancelled. What is still owed counts as world demand, so foreign works make it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportOrder {
    pub actor: CountryId,
    pub province: ProvinceId,
    pub good: Good,
    pub remaining: u32,
    /// Deliver into the state stockpile rather than market stock.
    pub stockpile: bool,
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
    /// Bought by the receiving treasury: delivered into its state stockpile.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub state: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Market {
    pub prices: PerGood<Money>,
    /// Saved sub-Crown adjustment and filtered order pressure. Neither is money.
    #[serde(default, skip_serializing_if = "crate::pricing::is_zero")]
    pub quote_remainder: PerGood<i64>,
    #[serde(default, skip_serializing_if = "crate::pricing::is_zero")]
    pub quote_pressure: PerGood<i64>,
    pub supply: Inventory,
    pub demand: Inventory,
    /// Intended discretionary purchases, in hundredths of a Crown. These are
    /// not cash accounts; actual savings bound and pay every purchase.
    #[serde(default)]
    pub purchase_plans: PerGood<Money>,
    /// A legal, budgeted public project waiting for its material deliveries.
    #[serde(default)]
    pub public_project: Option<(ProvinceId, Build)>,
    pub traded: Inventory,
    /// Opening world prices of the last [`RECENT_DAYS`] days, oldest first, for
    /// week-on-week price changes. Display only; saves without it start empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent: Vec<PerGood<Money>>,
}
/// Days of opening prices kept in [`Market::recent`].
pub const RECENT_DAYS: usize = 8;
impl Market {
    /// Percent change of `good`'s price against the oldest kept day (up to a
    /// week ago); `None` until a day has been recorded.
    pub fn weekly_change(&self, good: Good) -> Option<i64> {
        let then = self.recent.first()?[good];
        Some((self.prices[good] - then) * 100 / then.max(1))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    pub produced: PerGood<u64>,
    pub recipe_inputs: PerGood<u64>,
    pub consumed: PerGood<u64>,
    pub construction: PerGood<u64>,
    pub traded: PerGood<u64>,
    /// Food and grain spoiled in storage above twice the working buffer (Earth only).
    #[serde(default)]
    pub spoiled: PerGood<u64>,
    /// Crowns central banks have created, in total (see
    /// [`crate::economy::MONEY_GROWTH_PERMILLE`]). Left out of saves while zero, so
    /// older checkpoints keep their checksum.
    #[serde(default, skip_serializing_if = "crate::model::no_money")]
    pub issued: Money,
}

pub(crate) fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

pub(crate) fn no_money(m: &Money) -> bool {
    *m == 0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapKind {
    #[default]
    Prototype,
    Earth,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct World {
    /// Whether deposits without an item of their own are worked as their
    /// [`crate::natural::ResourceType::mined_as`] ore. Set when an Earth world
    /// is built, and once when an older save loads, which also gives each
    /// country its first mine on them (see [`crate::natural::adopt_borrowed_ores`]).
    /// Left out of saves while false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub borrowed_ores: bool,
    #[serde(
        default,
        skip_serializing_if = "crate::plant_freight::PlantFreight::is_empty"
    )]
    pub plant_freight: crate::plant_freight::PlantFreight,
    /// Pairs of countries that share a land border (lower id first), recorded
    /// when the Earth world is built; lanes between any other pair go by sea.
    /// Empty in older saves, where every lane stays overland.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub land_borders: Vec<(CountryId, CountryId)>,
    /// Opt-in bounded local inventory mode. Absent in legacy campaigns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_freight: Option<crate::provincial_freight::FreightWorld>,
    #[serde(default)]
    pub deposits: Vec<crate::natural::Deposit>,
    #[serde(skip)]
    pub deposit_index: crate::natural::DepositIndex,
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
    /// Privately owned installed levels. Levels not covered here are state-owned.
    #[serde(default)]
    pub companies: Vec<crate::Company>,
    /// Government bonds outstanding ([`crate::debt`]). Claims, not money. Left
    /// out of saves while empty, so older checkpoints keep their checksum.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bonds: Vec<crate::debt::Bond>,
    /// Business loans and household credit ([`crate::credit`]). Claims, not money.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub loans: Vec<crate::credit::Loan>,
    /// The latest default of each country's firms and households.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub credit_defaults: Vec<crate::credit::CreditDefault>,
    /// Symmetric relations, -100 to 100, `relations[a * n + b]`. Empty in legacy saves.
    #[serde(default)]
    pub relations: Vec<i8>,
    #[serde(default)]
    pub wars: Vec<crate::War>,
    /// Pairs that made peace and may not fight again before the day given.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub truces: Vec<(CountryId, CountryId, u64)>,
    /// State stockpiles on sale abroad: seller, province, good. Each ends when the
    /// stockpile is empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub state_exports: Vec<(CountryId, ProvinceId, Good)>,
    /// Standing import orders, filled at world prices as stock appears abroad.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub import_orders: Vec<ImportOrder>,
    /// Conquests cut off from their holder, returning to their original owner.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cut_off: Vec<ProvinceId>,
    /// An enemy massing against the player before invading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invasion_warning: Option<crate::geopolitics::InvasionWarning>,
    /// Monthly market snapshots, oldest first.
    #[serde(default)]
    pub history: Vec<crate::history::Snapshot>,
    /// Last thirty observed daily flows, for readable totals and rates only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_flows: Vec<crate::reporting::Day>,
    /// Recent events for the player, newest last.
    #[serde(default)]
    pub news: Vec<crate::geopolitics::News>,
}
fn zero_workshop_batches(n: &u32) -> bool {
    *n == 0
}

fn zero_levels(n: &u16) -> bool {
    *n == 0
}

impl Province {
    /// Batches from the standard industry recipe; bootstrap workshops report separately.
    pub fn industry_batches(&self, industry: Industry) -> u32 {
        self.last_batches[industry.index()].saturating_sub(
            if industry.output() == Good::MachineTools {
                self.workshop_last_batches
            } else {
                0
            },
        )
    }

    /// Levels of a build already installed here.
    pub fn level_of(&self, build: Build) -> u16 {
        match build {
            Build::Industry(i) => self.industries[i.index()],
            Build::MachineToolWorkshop => self.machine_tool_workshops,
            Build::Grid => self.grid_level,
            Build::PowerPlant(k) => self.generation[k.index()].div_ceil(24) as u16,
            Build::School => self.schools,
            Build::University => self.universities,
            Build::Port => self.ports,
            Build::IndustrialPark => self.industrial_parks,
            Build::RoadAccess => self.road_access,
            Build::MilitaryBase => self.military_bases,
        }
    }
}
impl Industry {
    /// The recipe in force on a map. The prototype fixtures keep the original
    /// two-step chains (food works from grain, steel works from iron ore) their
    /// experiments and tests were built on; Earth uses the full catalogue.
    pub const fn recipe_on(self, map: MapKind) -> Recipe {
        let r = self.recipe();
        match (map, self.0) {
            (MapKind::Prototype, Good::Bread) => Recipe {
                name: "Food works",
                inputs: &[(Good::Wheat, 3)],
                output_amount: 2,
                workers: 10,
                ..r
            },
            // The prototype fixtures keep their original batch sizes and crews; the
            // Earth catalogue is calibrated separately (see `crate::calibration`).
            (MapKind::Prototype, Good::Steel) => Recipe {
                inputs: &[(Good::IronOre, 3)],
                output_amount: 2,
                workers: 15,
                ..r
            },
            (MapKind::Prototype, Good::IronOre) => Recipe {
                output_amount: 4,
                workers: 10,
                ..r
            },
            (MapKind::Prototype, Good::Tools) => Recipe {
                inputs: &[(Good::Steel, 2)],
                workers: 12,
                ..r
            },
            _ => r,
        }
    }
}
impl Country {
    /// Output per worker, permille: the workforce's skills and health
    /// ([`crate::Society::labour_permille`]) and the Production national skill.
    pub fn labour(&self) -> u32 {
        (u64::from(self.society.labour_permille())
            * u64::from(
                self.progress
                    .bonus(crate::progress::NationalSkill::Production),
            )
            / 1_000) as u32
    }
}
impl World {
    /// Units of a resource left in a province (iron uses the province's own count).
    pub fn reserve(&self, province: ProvinceId, kind: crate::natural::ResourceType) -> u64 {
        if kind == crate::natural::ResourceType::IronOre {
            return u64::from(self.provinces[province.0 as usize].iron_deposit);
        }
        crate::natural::reserve(&self.deposits, &self.deposit_index, province, kind)
    }
    pub fn provincial_campaign(&self) -> bool {
        self.local_freight.as_ref().is_some_and(|f| f.campaign())
    }
    pub fn province_stock(&self, id: ProvinceId) -> Inventory {
        *self.province_stock_ref(id)
    }
    /// Borrow a warehouse when a hot loop only needs one good, rather than
    /// copying the full catalogue for each supplier and destination.
    pub(crate) fn province_stock_ref(&self, id: ProvinceId) -> &Inventory {
        self.local_freight
            .as_ref()
            .and_then(|f| f.warehouse_at(id))
            .map_or(
                &self.countries[self.provinces[id.0 as usize].owner.0 as usize].stock,
                |w| &w.stock,
            )
    }
    /// The owning state's stockpile in a province (empty without provincial
    /// warehouses). Market consumers never see it.
    pub fn province_reserve(&self, id: ProvinceId) -> Inventory {
        self.local_freight
            .as_ref()
            .and_then(|f| f.warehouse_at(id))
            .map_or(PerGood::splat(0), |w| w.reserve)
    }
    /// The state stockpile summed over a country's warehouses.
    pub fn country_reserve(&self, owner: CountryId) -> PerGood<u64> {
        let mut total = PerGood::splat(0);
        if let Some(f) = &self.local_freight {
            for w in f.warehouses().iter().filter(|w| w.owner == owner) {
                for (t, r) in total.iter_mut().zip(w.reserve) {
                    *t += u64::from(r);
                }
            }
        }
        total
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
            + self
                .plant_freight
                .cargo
                .iter()
                .filter(|c| c.to.province == id && c.to.industry.is_none() && c.good == good)
                .map(|c| u64::from(c.amount))
                .sum::<u64>()
    }
    pub fn country_stock(&self, owner: CountryId) -> PerGood<u64> {
        let mut stocks = self.countries[owner.0 as usize].stock.map(u64::from);
        if let Some(f) = &self.local_freight {
            for w in f.warehouses().iter().filter(|w| w.owner == owner) {
                for (total, stock) in stocks.iter_mut().zip(w.stock) {
                    *total += u64::from(stock);
                }
            }
        }
        for d in &self.plant_freight.depots {
            if self.provinces[d.terminal.province.0 as usize].owner == owner {
                for (total, stock) in stocks.iter_mut().zip(d.stock) {
                    *total += u64::from(stock);
                }
            }
        }
        stocks
    }
    /// Three days of recipe inputs, four of household purchases and a small
    /// construction reserve. These targets are not stock or guaranteed demand.
    pub fn province_target(&self, id: ProvinceId) -> Inventory {
        let population: u32 = self
            .settlements
            .iter()
            .filter(|s| s.province == id)
            .map(|s| s.population)
            .sum();
        self.province_target_for(id, population)
    }
    /// [`Self::province_target`] for a province whose residents are already counted.
    pub fn province_target_for(&self, id: ProvinceId, population: u32) -> Inventory {
        let p = &self.provinces[id.0 as usize];
        let mut target = crate::households::basic_needs_on(population, self.map).map(|n| n * 4);
        for (index, fuel) in [Good::Coal, Good::NaturalGas].into_iter().enumerate() {
            target[fuel] += (p.generation[index] * 4).div_ceil(crate::power::FUEL_MW_DAYS);
        }
        target[Good::Steel] += 6;
        target[Good::Tools] += 6;
        for i in Industry::ALL {
            // Firms do not stock inputs for plants that lose money at today's
            // prices and wages (campaign rule) and so made nothing today. A plant
            // cut back by a thin margin still runs and still needs its inputs.
            if self.map == MapKind::Earth
                && p.status[i.index()] == Bottleneck::Unprofitable
                && p.last_batches[i.index()] == 0
            {
                continue;
            }
            let level = u32::from(p.industries[i.index()]);
            if level == 0 {
                continue;
            }
            for &(g, quantity) in i.recipe_on(self.map).inputs {
                target[g] += quantity * level * 4 * 3;
            }
            if self.map == MapKind::Earth {
                // What the next maintenance round of the province's plants needs.
                let (g, q) = crate::goods::maintenance(i);
                target[g] += q * level;
                if let Some((g, q)) = crate::goods::lubrication(i) {
                    target[g] += q * level;
                }
            }
        }
        for &(g, quantity) in crate::goods::MACHINE_TOOL_WORKSHOP.inputs {
            target[g] += quantity * u32::from(p.machine_tool_workshops) * 3;
        }
        target.map(|n| n.min(STOCK_CAPACITY / 2))
    }

    /// Whether a lane between two countries goes by sea: they share no land
    /// border and both have a coast. A landlocked country trades overland
    /// through its neighbours, so its lanes need no port.
    pub fn sea_between(&self, a: CountryId, b: CountryId) -> bool {
        if self.land_borders.is_empty() {
            return false;
        }
        let pair = if a.0 <= b.0 { (a, b) } else { (b, a) };
        let coast = |c: CountryId| self.provinces.iter().any(|p| p.owner == c && p.coastal);
        !self.land_borders.contains(&pair) && coast(a) && coast(b)
    }
    /// Sea trade a country's ports handle a day, in kilotonnes.
    pub fn port_capacity(&self, country: CountryId) -> u32 {
        self.provinces
            .iter()
            .filter(|p| p.owner == country)
            .map(|p| u32::from(p.ports) * PORT_STEP * LANE_SCALE)
            .sum()
    }
    /// What a lane carries a day: its own capacity, and for a sea lane no more
    /// than the smaller of the two countries' ports handle. Without a port at
    /// either end a sea lane carries nothing. Each lane is checked on its own:
    /// a port serving several lanes is not divided between them.
    pub fn lane_capacity(&self, route: &TradeRoute) -> u32 {
        if !route.sea {
            return route.carries();
        }
        route
            .carries()
            .min(self.port_capacity(route.a))
            .min(self.port_capacity(route.b))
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
    /// Goods-sector labour force of a province: half its residents, times the
    /// owner's goods-producing share on Earth (the rest work in services).
    pub fn workers(&self, province: ProvinceId) -> u32 {
        let share = if self.map == MapKind::Earth {
            let owner = self.provinces[province.0 as usize].owner.0 as usize;
            crate::development::goods_share(&self.countries[owner].name)
        } else {
            1_000
        };
        self.settlements
            .iter()
            .filter(|s| s.province == province)
            .map(|s| s.population / 2 * share / 1_000)
            .sum()
    }
    pub fn household_demand(&self, country: CountryId) -> Inventory {
        crate::households::basic_needs_on(self.population(country), self.map)
    }
    /// Money held by every government, firm sector and household, less what
    /// central banks have issued: no rule other than issuance changes it.
    pub fn total_money(&self) -> Money {
        self.money_in_circulation() - self.ledger.issued
    }
    /// Every Crown held, central-bank issuance included.
    pub fn money_in_circulation(&self) -> Money {
        self.countries
            .iter()
            .map(|c| c.treasury + c.industry_cash + c.household_cash)
            .sum()
    }
    pub fn total_goods(&self) -> PerGood<u64> {
        let mut result = PerGood::splat(0);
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
        for (total, local) in result.iter_mut().zip(self.plant_freight.total_goods()) {
            *total += local;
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
        let price = self.materials_check(actor, province, build, true)?;
        let c = &self.countries[actor.0 as usize];
        if c.treasury < price {
            return Err(format!(
                "Requires {} in the treasury",
                crate::calibration::usd(price)
            ));
        }
        Ok(price)
    }
    /// Legal site, capacity, skill checks and labour price, without requiring
    /// delivered materials. Planning only: build_check still gates execution.
    pub fn build_site_quote(
        &self,
        actor: CountryId,
        province: ProvinceId,
        build: Build,
    ) -> Result<Money, String> {
        let p = self
            .provinces
            .get(province.0 as usize)
            .ok_or("Unknown province")?;
        if actor.0 as usize >= self.countries.len() {
            return Err("Unknown country".into());
        }
        if p.owner != actor {
            return Err("You can build only in your own territory".into());
        }
        if p.construction.is_some() {
            return Err("A project is already under construction".into());
        }
        if self.map == MapKind::Earth
            && self.provincial_campaign()
            && (p.owner == self.player() || build == Build::MachineToolWorkshop)
            && build.industry().is_some()
            && self.plant_freight.depots.len()
                + self
                    .provinces
                    .iter()
                    .filter(|site| {
                        site.construction.as_ref().is_some_and(|job| {
                            job.build.industry().is_some()
                                && (site.owner == self.player()
                                    || job.build == Build::MachineToolWorkshop)
                        })
                    })
                    .count()
                >= 4096
        {
            return Err(
                "Factory terminal limit reached; new construction needs a freight terminal".into(),
            );
        }
        let (cost, level) = match build {
            Build::Industry(i) => {
                match i.source() {
                    Source::Land if !p.fertile => {
                        return Err("This province has no farmland".into());
                    }
                    Source::Deposit(kind) if self.reserve(province, kind) == 0 => {
                        return Err(format!(
                            "This province has no {} deposit",
                            i.output().name().to_lowercase()
                        ));
                    }
                    _ => {}
                }
                let skills = &self.countries[p.owner.0 as usize].society;
                if skills.active && skills.skills < i.skill_required() {
                    return Err(format!(
                        "{} needs {}% national skills (education)",
                        i.recipe().name,
                        i.skill_required() / 10_000
                    ));
                }
                crate::industrialisation::check(self, p, i)?;
                (i.recipe().cost, p.industries[i.index()])
            }
            Build::MachineToolWorkshop => {
                if self.map != MapKind::Earth || !self.provincial_campaign() {
                    return Err("Workshops require the Earth provincial campaign".into());
                }
                let skills = &self.countries[p.owner.0 as usize].society;
                if skills.active && skills.skills < Tier::Industrial.skill() {
                    return Err("Basic machine-tool workshops need 30% national skills".into());
                }
                (
                    crate::goods::MACHINE_TOOL_WORKSHOP.cost,
                    p.machine_tool_workshops,
                )
            }
            Build::PowerPlant(k) => {
                if p.energy > 9_976 || p.grid_level >= MAX_LEVEL {
                    return Err("Local energy budget limit reached".into());
                }
                (k.cost(), p.grid_level)
            }
            Build::Grid => {
                if self.map == MapKind::Earth {
                    return Err("Choose coal, gas, solar or wind generation".into());
                }
                if p.energy > 9_976 {
                    return Err("Local energy budget limit reached".into());
                }
                (450, p.grid_level)
            }
            Build::School => (600, p.schools),
            Build::MilitaryBase => (400, p.military_bases),
            Build::RoadAccess => {
                if p.road_access > 0 {
                    return Err("Road access is already installed".into());
                }
                (300, p.road_access)
            }
            // Kept only so older saves still load; no new ones can be built.
            Build::IndustrialPark => return Err("Industrial parks have been removed".into()),
            Build::Port => {
                if !p.coastal {
                    return Err("Ports can be built only on the coast".into());
                }
                (1_200, p.ports)
            }
            Build::University => {
                let s = &self.countries[p.owner.0 as usize].society;
                if s.active && s.skills < crate::society::UNIVERSITY_SKILLS {
                    return Err(format!(
                        "Universities need {}% national skills to staff",
                        crate::society::UNIVERSITY_SKILLS / 10_000
                    ));
                }
                (1_800, p.universities)
            }
        };
        if level >= MAX_LEVEL {
            return Err(format!(
                "Maximum installed capacity reached ({MAX_LEVEL} levels)"
            ));
        }
        // The Crown price is construction labour (materials are the physical
        // steel and tools below), so it follows the host's national wage level:
        // building is cheaper where labour is cheaper, and stays the same real
        // cost when wages and prices fall together.
        let wage = Money::from(self.countries[p.owner.0 as usize].wage);
        let builder = Money::from(
            self.countries[actor.0 as usize]
                .progress
                .reduction(crate::progress::NationalSkill::Construction),
        );
        // Upgrades are paid in steel; the cash fee covers first works only.
        if self.map == MapKind::Earth
            && matches!(build, Build::Industry(_) | Build::PowerPlant(_))
            && level >= 1
        {
            return Ok(1);
        }
        let price = ((cost * (1 + i64::from(level)) * wage * builder / 1_000 + 999) / 1_000).max(1);
        Ok(price)
    }
    /// Construction still requires all materials; planning quotes never authorize building.
    pub fn build_check(
        &self,
        actor: CountryId,
        province: ProvinceId,
        build: Build,
    ) -> Result<Money, String> {
        self.materials_check(actor, province, build, false)
    }
    /// As [`Self::build_check`]; `state` also counts the owner's state stockpile,
    /// which only the state's own construction may draw on.
    fn materials_check(
        &self,
        actor: CountryId,
        province: ProvinceId,
        build: Build,
        state: bool,
    ) -> Result<Money, String> {
        let price = self.build_site_quote(actor, province, build)?;
        let p = &self.provinces[province.0 as usize];
        let stock = match &self.local_freight {
            Some(freight) => {
                let w = freight
                    .warehouse_at(province)
                    .filter(|w| w.owner == p.owner)
                    .ok_or("No owned warehouse in province")?;
                PerGood(std::array::from_fn(|g| {
                    w.stock[g] + if state { w.reserve[g] } else { 0 }
                }))
            }
            None => self.countries[p.owner.0 as usize].stock,
        };
        let level = p.level_of(build);
        let materials = build.materials_on(self.map, level);
        for g in Good::ALL {
            if stock[g.index()] < materials[g.index()] {
                return Err(format!(
                    "Requires {} {}",
                    crate::calibration::item_count(u64::from(materials[g.index()])),
                    g.name()
                ));
            }
        }
        Ok(price)
    }
}

impl World {
    /// Puts steel recovered from a dismantled level into the owner's state
    /// stockpile. It re-enters the goods ledger as production.
    pub(crate) fn store_salvage(
        &mut self,
        province: ProvinceId,
        amount: u32,
    ) -> Result<(), String> {
        if amount == 0 {
            return Ok(());
        }
        let g = Good::Steel.index();
        if let Some(freight) = &mut self.local_freight {
            let house = freight
                .warehouse_mut(province)
                .ok_or("No warehouse here to receive the steel")?;
            if house.stock[g] + house.reserve[g] + amount > house.room() {
                return Err("The warehouse has no room for the recovered steel".into());
            }
            house.reserve[g] += amount;
        } else {
            let owner = self.provinces[province.0 as usize].owner;
            self.countries[owner.0 as usize].stock[g] += amount;
        }
        self.ledger.produced[g] += u64::from(amount);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// The treasury buys goods abroad at the world price, shipped to one of the
    /// buyer's provinces: how a state imports capital goods.
    Purchase {
        actor: CountryId,
        province: ProvinceId,
        good: Good,
        amount: u32,
        /// Deliver into the state stockpile (construction) rather than market
        /// stock, where plants can use the goods as inputs.
        stockpile: bool,
    },
    /// Sells goods from the state stockpile in a province to its own market
    /// stock. Domestic enterprises pay the world price into the treasury.
    ReleaseReserve {
        actor: CountryId,
        province: ProvinceId,
        good: Good,
        amount: u32,
    },
    /// One click in a battle: one attack, adding to the next round.
    ClickStrike {
        actor: CountryId,
        province: ProvinceId,
        weapon: Good,
    },
    /// Lets the army fight unattended for some days at a share of full power.
    SetAutoFight {
        actor: CountryId,
        days: u16,
        permille: u16,
    },
    /// Starts or stops selling a state stockpile to foreign buyers. They pay the
    /// treasury the world price, and a state sale goes ahead of private exporters.
    ExportReserve {
        actor: CountryId,
        province: ProvinceId,
        good: Good,
        on: bool,
    },
    SetAutoFreight {
        actor: CountryId,
        enabled: bool,
    },
    /// Buys what the world has spare now, like [`Command::Purchase`], and keeps
    /// the rest on order. Each day the order buys what has been made since.
    OrderImport {
        actor: CountryId,
        province: ProvinceId,
        good: Good,
        amount: u32,
        stockpile: bool,
    },
    /// Forbids (or allows again) the actor's firms selling a good abroad.
    KeepHome {
        actor: CountryId,
        good: Good,
        on: bool,
    },
    /// Cancels the standing import orders for a good into a province.
    CancelImport {
        actor: CountryId,
        province: ProvinceId,
        good: Good,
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
    /// Add a production line inside an existing factory: paid like building one,
    /// with no new site or connection.
    UpgradePlant {
        actor: CountryId,
        province: ProvinceId,
        build: Build,
        /// The building's own line.
        anchor: u16,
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
    /// Sales tax, spending pace, import tariff, openness to foreign companies and an
    /// optional priority industry whose private projects the treasury co-funds.
    SetPolicy {
        actor: CountryId,
        tax: u16,
        spending_days: u16,
        tariff: u16,
        foreign_investment: bool,
        priority: Option<Industry>,
    },
    /// Sell government bonds to the country's own households ([`crate::debt`]).
    IssueBonds {
        actor: CountryId,
        amount: Money,
    },
    /// Buy back the country's bonds from the treasury, soonest due first.
    RepayBonds {
        actor: CountryId,
        amount: Money,
    },
    /// Open a paid shipping lane to a country without one, or expand an existing lane.
    OpenLane {
        actor: CountryId,
        partner: CountryId,
    },
    ExpandLane {
        actor: CountryId,
        route: u16,
    },
    Diplomacy {
        actor: CountryId,
        target: CountryId,
        act: crate::geopolitics::Act,
    },
    /// Raise (positive) or stand down (negative) army divisions.
    Recruit {
        actor: CountryId,
        divisions: i16,
    },
    /// Open a provincial battle at a connected enemy province.
    LaunchAttack {
        actor: CountryId,
        province: ProvinceId,
    },
    /// Move divisions from the reserve to a base (positive) or back (negative).
    Station {
        actor: CountryId,
        province: ProvinceId,
        change: i32,
    },
    /// Raise (`up`) or withdraw one level of a national skill.
    AllocateSkill {
        actor: CountryId,
        skill: crate::progress::NationalSkill,
        up: bool,
    },
    /// Permille shares of the daily public disbursement for each service.
    SetPublicServices {
        actor: CountryId,
        education: u16,
        healthcare: u16,
        governance: u16,
    },
}

pub fn full_wage() -> u32 {
    1_000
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
