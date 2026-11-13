//! The goods catalogue: every tradable good, the one facility that makes it, its
//! recipe and its industrial tier.
//!
//! Goods come from the reconciled 119-item production atlas (`assets/catalogue/catalogue.json`,
//! `docs/catalogue-economy.md`). Each good has exactly one industry, so an
//! [`Industry`] is identified by the good it makes and shares its index.
//!
//! Base prices are not authored. They are derived from the recipes: inputs at
//! their own base prices, plus wages and a capital charge per batch, plus a gross
//! margin that rises with the tier. Every recipe is therefore profitable at base
//! prices, and a deep chain (semiconductors, fighter jets) is expensive because
//! of what goes into it, not because its tier multiplies the price.
use crate::natural::ResourceType;
use serde::de::{self, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::ops::{Deref, DerefMut, Index, IndexMut};
use std::sync::OnceLock;

pub type Money = i64;

/// The industrial sophistication needed to make a good (not its rarity or price).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Tier {
    Basic,
    Industrial,
    Advanced,
    Frontier,
}
impl Tier {
    pub const ALL: [Self; 4] = [
        Self::Basic,
        Self::Industrial,
        Self::Advanced,
        Self::Frontier,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Basic => "Basic",
            Self::Industrial => "Industrial",
            Self::Advanced => "Advanced",
            Self::Frontier => "Frontier",
        }
    }
    /// Display colour (sRGB): white, yellow, aqua, light purple.
    pub const fn colour(self) -> [u8; 3] {
        match self {
            Self::Basic => [236, 233, 226],
            Self::Industrial => [232, 196, 82],
            Self::Advanced => [104, 214, 222],
            Self::Frontier => [214, 128, 232],
        }
    }
    /// National skills (ppm) a domestic builder needs before adding capacity.
    /// Existing plants keep running whatever the skills.
    pub const fn skill(self) -> u32 {
        match self {
            Self::Basic => 0,
            Self::Industrial => 300_000,
            Self::Advanced => 500_000,
            Self::Frontier => 750_000,
        }
    }
    /// Gross margin over inputs, wages and capital at base prices, permille.
    const fn margin(self) -> Money {
        match self {
            Self::Basic => 1_300,
            Self::Industrial => 1_450,
            Self::Advanced => 1_600,
            Self::Frontier => 1_900,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Category {
    Resources,
    Agriculture,
    Food,
    Metals,
    Construction,
    Chemicals,
    Machinery,
    Electronics,
    Consumer,
    Energy,
    Vehicles,
    Military,
}
impl Category {
    pub const ALL: [Self; 12] = [
        Self::Resources,
        Self::Agriculture,
        Self::Food,
        Self::Metals,
        Self::Construction,
        Self::Chemicals,
        Self::Machinery,
        Self::Electronics,
        Self::Consumer,
        Self::Energy,
        Self::Vehicles,
        Self::Military,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Resources => "Natural resources",
            Self::Agriculture => "Agriculture & fishing",
            Self::Food => "Processed food",
            Self::Metals => "Metals",
            Self::Construction => "Construction materials",
            Self::Chemicals => "Fuels & chemicals",
            Self::Machinery => "Machinery & components",
            Self::Electronics => "Electronics & computing",
            Self::Consumer => "Consumer & healthcare",
            Self::Energy => "Energy & infrastructure",
            Self::Vehicles => "Vehicles",
            Self::Military => "Military equipment",
        }
    }
}

/// Where an industry may be built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Fertile provinces (farms, orchards, ranches, forestry, fishing).
    Land,
    /// Anywhere on dry land (limestone, sand).
    Quarry,
    /// Provinces holding a remaining deposit of this resource.
    Deposit(ResourceType),
    /// A works: anywhere, fed by its inputs.
    Works,
}

#[derive(Clone, Copy, Debug)]
pub struct Spec {
    /// Catalogue identifier, as in `assets/catalogue/catalogue.json`.
    pub id: &'static str,
    pub name: &'static str,
    pub tier: Tier,
    pub category: Category,
    /// Matters for security regardless of tier (fuels, fertiliser, chips, arms).
    pub strategic: bool,
}

macro_rules! catalogue {
    ($( $(#[$meta:meta])* $variant:ident = $id:literal, $name:literal, $tier:ident, $category:ident, $strategic:literal; )*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[repr(u8)]
        pub enum Good {
            $( $(#[$meta])* $variant, )*
        }
        pub const GOOD_COUNT: usize = [$( Good::$variant ),*].len();
        impl Good {
            pub const ALL: [Self; GOOD_COUNT] = [$( Self::$variant ),*];
            const SPECS: [Spec; GOOD_COUNT] = [$(
                Spec {
                    id: $id,
                    name: $name,
                    tier: Tier::$tier,
                    category: Category::$category,
                    strategic: $strategic,
                }
            ),*];
            /// The good named by its Rust variant, as saves write it.
            pub fn from_variant(name: &str) -> Option<Self> {
                match name {
                    $( stringify!($variant) => Some(Self::$variant), )*
                    _ => None,
                }
            }
            pub fn variant(self) -> &'static str {
                match self {
                    $( Self::$variant => stringify!($variant), )*
                }
            }
        }
    };
}

catalogue! {
    // The prototype's five goods come first, in their saved order (grain, food,
    // iron ore, steel, tools), so lists in older saves load into the same slots.
    #[serde(alias = "Grain")]
    Wheat = "wheat", "Wheat", Basic, Agriculture, false;
    #[serde(alias = "Food")]
    Bread = "bread", "Bread", Basic, Food, false;
    IronOre = "iron-ore", "Iron ore", Basic, Resources, false;
    Steel = "steel", "Steel", Industrial, Metals, true;
    Tools = "tools", "Tools", Industrial, Machinery, false;
    // Natural resources (extracted)
    CopperOre = "copper-ore", "Copper ore", Basic, Resources, false;
    Bauxite = "bauxite", "Bauxite", Basic, Resources, false;
    Coal = "coal", "Coal", Basic, Resources, false;
    CrudeOil = "crude-oil", "Crude oil", Basic, Resources, true;
    NaturalGas = "natural-gas", "Natural gas", Basic, Resources, true;
    Limestone = "limestone", "Limestone", Basic, Resources, false;
    Sand = "sand", "Sand", Basic, Resources, false;
    SilicaQuartz = "silica-quartz", "Silica (quartz)", Basic, Resources, false;
    TimberLogs = "timber-logs", "Timber logs", Basic, Resources, false;
    PhosphateRock = "phosphate-rock", "Phosphate rock", Basic, Resources, false;
    LithiumOre = "lithium-ore", "Lithium ore", Basic, Resources, true;
    NickelOre = "nickel-ore", "Nickel ore", Basic, Resources, false;
    CobaltOre = "cobalt-ore", "Cobalt ore", Basic, Resources, true;
    RareEarthOre = "rare-earth-ore", "Rare-earth ore", Basic, Resources, true;
    UraniumOre = "uranium-ore", "Uranium ore", Basic, Resources, true;
    // Agriculture and fishing
    Maize = "maize", "Maize", Basic, Agriculture, false;
    Vegetables = "vegetables", "Vegetables", Basic, Agriculture, false;
    Fruit = "fruit", "Fruit", Basic, Agriculture, false;
    Soybeans = "soybeans", "Soybeans", Basic, Agriculture, false;
    Cotton = "cotton", "Cotton", Basic, Agriculture, false;
    Livestock = "livestock", "Livestock", Basic, Agriculture, false;
    Fish = "fish", "Fish", Basic, Agriculture, false;
    Milk = "milk", "Milk", Basic, Agriculture, false;
    // Processed food
    Flour = "flour", "Flour", Basic, Food, false;
    CookedFish = "cooked-fish", "Cooked fish", Basic, Food, false;
    ProcessedMeat = "processed-meat", "Processed meat", Basic, Food, false;
    Cheese = "cheese", "Cheese", Basic, Food, false;
    CookingOil = "cooking-oil", "Cooking oil", Basic, Food, false;
    AnimalFeed = "animal-feed", "Animal feed", Basic, Food, false;
    PackagedMeals = "packaged-meals", "Packaged meals", Basic, Food, false;
    // Metals
    CrudeIron = "crude-iron", "Crude iron", Industrial, Metals, false;
    RefinedCopper = "refined-copper", "Refined copper", Industrial, Metals, false;
    Aluminium = "aluminium", "Aluminium", Industrial, Metals, false;
    RefinedNickel = "refined-nickel", "Refined nickel", Industrial, Metals, false;
    LithiumSalts = "lithium-salts", "Lithium salts", Advanced, Metals, true;
    RareEarthOxides = "rare-earth-oxides", "Rare-earth oxides", Advanced, Metals, true;
    AerospaceAlloys = "aerospace-alloys", "Aerospace alloys", Frontier, Metals, true;
    // Construction materials
    Cement = "cement", "Cement", Basic, Construction, false;
    Concrete = "concrete", "Concrete", Basic, Construction, false;
    Glass = "glass", "Glass", Industrial, Construction, false;
    Lumber = "lumber", "Lumber", Basic, Construction, false;
    // Fuels and chemicals
    Petrol = "petrol", "Petrol", Industrial, Chemicals, true;
    Diesel = "diesel", "Diesel", Industrial, Chemicals, true;
    JetFuel = "jet-fuel", "Jet fuel", Industrial, Chemicals, true;
    Lpg = "lpg", "LPG", Industrial, Chemicals, false;
    NuclearFuel = "nuclear-fuel", "Nuclear fuel", Frontier, Chemicals, true;
    Lubricants = "lubricants", "Lubricants", Industrial, Chemicals, false;
    Fertiliser = "fertiliser", "Fertiliser", Industrial, Chemicals, true;
    IndustrialAcids = "industrial-acids", "Industrial acids", Industrial, Chemicals, false;
    IndustrialChemicals = "industrial-chemicals", "Industrial chemicals", Industrial, Chemicals, false;
    Plastics = "plastics", "Plastics", Industrial, Chemicals, false;
    MiningExplosives = "mining-explosives", "Mining explosives", Industrial, Chemicals, false;
    // Machinery and components
    MechanicalComponents = "mechanical-components", "Mechanical components", Industrial, Machinery, false;
    MachineTools = "machine-tools", "Machine tools", Advanced, Machinery, true;
    Engines = "engines", "Engines", Advanced, Machinery, false;
    Transmissions = "transmissions", "Transmissions", Advanced, Machinery, false;
    Pumps = "pumps", "Pumps", Advanced, Machinery, false;
    ElectricMotors = "electric-motors", "Electric motors", Advanced, Machinery, false;
    IndustrialRobots = "industrial-robots", "Industrial robots", Frontier, Machinery, true;
    AgriculturalMachinery = "agricultural-machinery", "Agricultural machinery", Advanced, Machinery, false;
    Compressors = "compressors", "Compressors", Advanced, Machinery, false;
    IndustrialSpareParts = "industrial-spare-parts", "Industrial spare parts", Industrial, Machinery, false;
    // Electronics and computing
    SiliconWafers = "silicon-wafers", "Silicon wafers", Advanced, Electronics, true;
    Semiconductors = "semiconductors", "Semiconductors", Frontier, Electronics, true;
    CircuitBoards = "circuit-boards", "Circuit boards", Advanced, Electronics, false;
    Batteries = "batteries", "Batteries", Advanced, Electronics, false;
    Sensors = "sensors", "Sensors", Advanced, Electronics, false;
    RadioEquipment = "radio-equipment", "Radio equipment", Advanced, Electronics, false;
    ComputingModules = "computing-modules", "Computing modules", Advanced, Electronics, false;
    PowerElectronics = "power-electronics", "Power electronics", Advanced, Electronics, false;
    TelecomEquipment = "telecom-equipment", "Telecom equipment", Advanced, Electronics, false;
    Avionics = "avionics", "Avionics", Frontier, Electronics, true;
    // Consumer and healthcare
    Textiles = "textiles", "Textiles", Basic, Consumer, false;
    Clothing = "clothing", "Clothing", Basic, Consumer, false;
    Furniture = "furniture", "Furniture", Basic, Consumer, false;
    HouseholdAppliances = "household-appliances", "Household appliances", Advanced, Consumer, false;
    Computers = "computers", "Computers", Advanced, Consumer, false;
    Smartphones = "smartphones", "Smartphones", Advanced, Consumer, false;
    Pharmaceuticals = "pharmaceuticals", "Pharmaceuticals", Advanced, Consumer, true;
    MedicalSupplies = "medical-supplies", "Medical supplies", Industrial, Consumer, false;
    // Energy and infrastructure
    ElectricalCables = "electrical-cables", "Electrical cables", Industrial, Energy, false;
    Transformers = "transformers", "Transformers", Advanced, Energy, false;
    Generators = "generators", "Generators", Advanced, Energy, false;
    SolarPanels = "solar-panels", "Solar panels", Advanced, Energy, false;
    WindTurbines = "wind-turbines", "Wind turbines", Advanced, Energy, false;
    RailwayTracks = "railway-tracks", "Railway tracks", Industrial, Energy, false;
    IndustrialPipes = "industrial-pipes", "Industrial pipes", Industrial, Energy, false;
    // Vehicles
    Bicycles = "bicycles", "Bicycles", Industrial, Vehicles, false;
    Cars = "cars", "Cars", Advanced, Vehicles, false;
    Buses = "buses", "Buses", Advanced, Vehicles, false;
    FreightTrucks = "freight-trucks", "Freight trucks", Advanced, Vehicles, false;
    Locomotives = "locomotives", "Locomotives", Advanced, Vehicles, false;
    FreightWagons = "freight-wagons", "Freight wagons", Industrial, Vehicles, false;
    CargoShips = "cargo-ships", "Cargo ships", Advanced, Vehicles, false;
    JetEngines = "jet-engines", "Jet engines", Frontier, Machinery, true;
    CargoAircraft = "cargo-aircraft", "Cargo aircraft", Frontier, Vehicles, false;
    // Military equipment
    InfantryWeapons = "infantry-weapons", "Infantry weapons", Industrial, Military, true;
    Ammunition = "ammunition", "Ammunition", Industrial, Military, true;
    MilitaryTrucks = "military-trucks", "Military trucks", Advanced, Military, true;
    ArmouredCars = "armoured-cars", "Armoured cars", Advanced, Military, true;
    Artillery = "artillery", "Artillery", Advanced, Military, true;
    Tanks = "tanks", "Tanks", Advanced, Military, true;
    Warships = "warships", "Warships", Advanced, Military, true;
    MilitaryDrones = "military-drones", "Military drones", Frontier, Military, true;
    FighterJets = "fighter-jets", "Fighter jets", Frontier, Military, true;
    Missiles = "missiles", "Missiles", Frontier, Military, true;
    AirDefenceSystems = "air-defence-systems", "Air defence systems", Frontier, Military, true;
}

impl Good {
    pub const fn index(self) -> usize {
        self as usize
    }
    /// Lane space one unit takes, in thousandths of a unit (a unit is 1,000 t).
    /// Military goods are pieces of equipment and ship at their real weight;
    /// everything else is bulk at a full 1,000 t. Shipping only: prices, stock
    /// and combat still count whole units.
    pub const fn lane_permille(self) -> u32 {
        match self {
            Good::InfantryWeapons => 20,
            Good::Ammunition => 100,
            Good::MilitaryTrucks => 10,
            Good::ArmouredCars => 15,
            Good::Artillery => 10,
            Good::Tanks => 60,
            Good::MilitaryDrones => 1,
            Good::FighterJets => 20,
            Good::Missiles => 2,
            Good::AirDefenceSystems => 30,
            // Warships sail themselves; a token share keeps the arithmetic whole.
            Good::Warships => 1,
            _ => 1_000,
        }
    }
    /// Units that fit in `room` units of lane capacity.
    pub const fn fits_in_lane(self, room: u32) -> u32 {
        let n = room as u64 * 1_000 / self.lane_permille() as u64;
        if n > u32::MAX as u64 {
            u32::MAX
        } else {
            n as u32
        }
    }
    /// Lane capacity `amount` units use, rounded up; never more than
    /// [`Good::fits_in_lane`] allowed for the same room.
    pub const fn lane_load(self, amount: u32) -> u32 {
        (amount as u64 * self.lane_permille() as u64).div_ceil(1_000) as u32
    }
    pub const fn spec(self) -> &'static Spec {
        &Self::SPECS[self as usize]
    }
    pub const fn name(self) -> &'static str {
        self.spec().name
    }
    pub const fn id(self) -> &'static str {
        self.spec().id
    }
    pub const fn tier(self) -> Tier {
        self.spec().tier
    }
    pub const fn category(self) -> Category {
        self.spec().category
    }
    pub const fn strategic(self) -> bool {
        self.spec().strategic
    }
    /// Crowns per unit at base prices, derived from the recipes (see module docs).
    pub fn base_price(self) -> Money {
        base_prices()[self.index()]
    }
    /// Units one batch of this good's industry makes.
    pub const fn recipe_output(self) -> u32 {
        recipe(self).output_amount
    }
    pub fn by_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.id() == id)
    }
}

/// One value per good, indexed by [`Good::index`]. Saves write it as a list that
/// omits trailing defaults; shorter lists from older saves load padded, so goods
/// added to the end of the catalogue start at zero.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct PerGood<T>(pub [T; GOOD_COUNT]);
pub type Inventory = PerGood<u32>;

impl<T: Copy> PerGood<T> {
    pub const fn splat(value: T) -> Self {
        Self([value; GOOD_COUNT])
    }
    pub fn map<U>(self, f: impl FnMut(T) -> U) -> PerGood<U> {
        PerGood(self.0.map(f))
    }
}
impl<T: Copy + Default> PerGood<T> {
    /// Values for the listed goods, the rest default.
    pub fn with(entries: &[(Good, T)]) -> Self {
        let mut out = Self::default();
        for (g, v) in entries {
            out.0[g.index()] = *v;
        }
        out
    }
}
/// The prototype's five goods in their original order (grain, food, iron ore,
/// steel, tools), which are also the catalogue's first five.
impl<T: Copy + Default> From<[T; 5]> for PerGood<T> {
    fn from(legacy: [T; 5]) -> Self {
        let mut out = Self::default();
        out.0[..5].copy_from_slice(&legacy);
        out
    }
}
impl<T: Copy + Default> PerGood<T> {
    /// The prototype's five industries in their original order (farm, mine, food
    /// works, steel works, tool works).
    pub fn from_industries(legacy: [T; 5]) -> Self {
        Self::from([legacy[0], legacy[2], legacy[1], legacy[3], legacy[4]])
    }
}
impl<T: Copy + Default> Default for PerGood<T> {
    fn default() -> Self {
        Self([T::default(); GOOD_COUNT])
    }
}
impl<T: fmt::Debug + Default + PartialEq> fmt::Debug for PerGood<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let zero = T::default();
        f.debug_map()
            .entries(
                self.0
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| **v != zero)
                    .map(|(i, v)| (Good::ALL[i].variant(), v)),
            )
            .finish()
    }
}
impl<T> Deref for PerGood<T> {
    type Target = [T; GOOD_COUNT];
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl<T> DerefMut for PerGood<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}
impl<T> Index<Good> for PerGood<T> {
    type Output = T;
    fn index(&self, g: Good) -> &T {
        &self.0[g.index()]
    }
}
impl<T> IndexMut<Good> for PerGood<T> {
    fn index_mut(&mut self, g: Good) -> &mut T {
        &mut self.0[g.index()]
    }
}
impl<T> Index<usize> for PerGood<T> {
    type Output = T;
    fn index(&self, i: usize) -> &T {
        &self.0[i]
    }
}
impl<T> IndexMut<usize> for PerGood<T> {
    fn index_mut(&mut self, i: usize) -> &mut T {
        &mut self.0[i]
    }
}
impl<T> IntoIterator for PerGood<T> {
    type Item = T;
    type IntoIter = std::array::IntoIter<T, GOOD_COUNT>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}
impl<'a, T> IntoIterator for &'a PerGood<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}
impl<'a, T> IntoIterator for &'a mut PerGood<T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter_mut()
    }
}
impl<T: Serialize + Default + PartialEq> Serialize for PerGood<T> {
    /// A list while it is short; otherwise only the goods holding a value, by
    /// name, which keeps a hundred mostly-empty lists per province small.
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let zero = T::default();
        let len = self.0.iter().rposition(|v| *v != zero).map_or(0, |i| i + 1);
        if len <= 8 {
            return s.collect_seq(&self.0[..len]);
        }
        s.collect_map(
            self.0
                .iter()
                .enumerate()
                .filter(|(_, v)| **v != zero)
                .map(|(i, v)| (Good::ALL[i].variant(), v)),
        )
    }
}
impl<'de, T: Deserialize<'de> + Copy + Default> Deserialize<'de> for PerGood<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Seq<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de> + Copy + Default> Visitor<'de> for Seq<T> {
            type Value = PerGood<T>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                write!(f, "at most {GOOD_COUNT} values, one per good")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut out = PerGood::<T>::default();
                let mut i = 0;
                while let Some(v) = seq.next_element()? {
                    if i == GOOD_COUNT {
                        return Err(de::Error::invalid_length(i + 1, &self));
                    }
                    out.0[i] = v;
                    i += 1;
                }
                Ok(out)
            }
            fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut out = PerGood::<T>::default();
                while let Some((key, v)) = map.next_entry::<String, T>()? {
                    let g = Good::from_variant(&key)
                        .ok_or_else(|| de::Error::custom(format!("unknown good {key}")))?;
                    out.0[g.index()] = v;
                }
                Ok(out)
            }
        }
        d.deserialize_any(Seq(std::marker::PhantomData))
    }
}

/// The facility that makes one good. Its index is its good's index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Industry(pub Good);
pub const INDUSTRY_COUNT: usize = GOOD_COUNT;
#[allow(non_upper_case_globals)]
impl Industry {
    /// The five prototype industries, by their original names.
    pub const Farm: Self = Self(Good::Wheat);
    pub const Mine: Self = Self(Good::IronOre);
    pub const FoodWorks: Self = Self(Good::Bread);
    pub const SteelWorks: Self = Self(Good::Steel);
    pub const ToolWorks: Self = Self(Good::Tools);
    pub const ALL: [Self; INDUSTRY_COUNT] = {
        let mut out = [Self(Good::IronOre); INDUSTRY_COUNT];
        let mut i = 0;
        while i < INDUSTRY_COUNT {
            out[i] = Self(Good::ALL[i]);
            i += 1;
        }
        out
    };
    pub const fn index(self) -> usize {
        self.0.index()
    }
    pub const fn output(self) -> Good {
        self.0
    }
    pub const fn tier(self) -> Tier {
        self.0.tier()
    }
    /// National skills (ppm) a domestic builder needs (see [`Tier::skill`]).
    pub const fn skill_required(self) -> u32 {
        self.0.tier().skill()
    }
    pub const fn recipe(self) -> Recipe {
        recipe(self.0)
    }
    pub const fn source(self) -> Source {
        recipe(self.0).source
    }
}
impl Serialize for Industry {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.0.variant())
    }
}
impl<'de> Deserialize<'de> for Industry {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = String::deserialize(d)?;
        let good = match name.as_str() {
            "Farm" | "Grain" => Some(Good::Wheat),
            "Mine" => Some(Good::IronOre),
            "FoodWorks" | "Food" => Some(Good::Bread),
            "SteelWorks" => Some(Good::Steel),
            "ToolWorks" => Some(Good::Tools),
            other => Good::from_variant(other),
        };
        good.map(Self)
            .ok_or_else(|| de::Error::custom(format!("unknown industry {name}")))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Recipe {
    /// The facility's name.
    pub name: &'static str,
    pub source: Source,
    /// Units of each input per batch.
    pub inputs: &'static [(Good, u32)],
    pub output: Good,
    pub output_amount: u32,
    pub workers: u32,
    /// MW of capacity drawn by each running batch.
    pub energy: u32,
    /// Crowns per level, at a host wage of 100% (see `World::build_check`).
    pub cost: Money,
}

/// One hand-built batch per day; no advanced component or machine-tool dependency.
/// Ordinary tools consumed here represent the workshop's tooling and wear.
pub const MACHINE_TOOL_WORKSHOP: Recipe = Recipe {
    name: "Basic machine-tool workshop",
    source: Source::Works,
    inputs: &[(Good::Steel, 4), (Good::Tools, 1)],
    output: Good::MachineTools,
    output_amount: 1,
    workers: 40,
    energy: 4,
    cost: 1_200,
};

const fn works(
    name: &'static str,
    output: Good,
    inputs: &'static [(Good, u32)],
    output_amount: u32,
    workers: u32,
    energy: u32,
    cost: Money,
) -> Recipe {
    Recipe {
        name,
        source: Source::Works,
        inputs,
        output,
        output_amount,
        workers,
        energy,
        cost,
    }
}
#[allow(clippy::too_many_arguments)]
const fn site(
    name: &'static str,
    output: Good,
    source: Source,
    inputs: &'static [(Good, u32)],
    output_amount: u32,
    workers: u32,
    energy: u32,
    cost: Money,
) -> Recipe {
    Recipe {
        name,
        source,
        inputs,
        output,
        output_amount,
        workers,
        energy,
        cost,
    }
}

/// Every good's recipe. Quantities are game units per batch; a level runs up to
/// four batches a day, fewer where institutions are weak.
pub const fn recipe(g: Good) -> Recipe {
    RECIPES[g.index()]
}

// Build the match once at compile time; daily loops index this immutable table.
static RECIPES: [Recipe; GOOD_COUNT] = {
    let mut recipes = [recipe_spec(Good::ALL[0]); GOOD_COUNT];
    let mut index = 0;
    while index < GOOD_COUNT {
        recipes[index] = recipe_spec(Good::ALL[index]);
        index += 1;
    }
    recipes
};

const fn recipe_spec(g: Good) -> Recipe {
    use Good::*;
    use ResourceType as R;
    use Source::{Deposit as D, Land, Quarry};
    match g {
        IronOre => site("Iron mine", g, D(R::IronOre), &[], 5, 3, 2, 450),
        CopperOre => site("Copper mine", g, D(R::Copper), &[], 3, 10, 3, 500),
        Bauxite => site("Bauxite mine", g, D(R::Bauxite), &[], 4, 8, 2, 450),
        Coal => site("Coal mine", g, D(R::Coal), &[], 5, 3, 2, 450),
        CrudeOil => site("Oil field", g, D(R::CrudeOil), &[], 4, 8, 3, 700),
        NaturalGas => site("Gas field", g, D(R::NaturalGas), &[], 4, 6, 3, 700),
        Limestone => site("Limestone quarry", g, Quarry, &[], 5, 1, 1, 300),
        Sand => site("Sand pit", g, Quarry, &[], 6, 4, 1, 200),
        SilicaQuartz => site("Quartz quarry", g, D(R::Silica), &[], 3, 6, 1, 350),
        TimberLogs => site("Forestry camp", g, Land, &[], 4, 6, 0, 250),
        PhosphateRock => site("Phosphate mine", g, D(R::Phosphate), &[], 4, 8, 2, 450),
        LithiumOre => site("Lithium mine", g, D(R::Lithium), &[], 2, 10, 3, 700),
        NickelOre => site("Nickel mine", g, D(R::Nickel), &[], 3, 10, 3, 600),
        CobaltOre => site("Cobalt mine", g, D(R::Cobalt), &[], 2, 10, 3, 650),
        RareEarthOre => site("Rare-earth mine", g, D(R::RareEarths), &[], 2, 12, 3, 800),
        UraniumOre => site("Uranium mine", g, D(R::Uranium), &[], 2, 12, 3, 900),
        Wheat => site("Farm", g, Land, &[], 3, 5, 0, 300),
        Maize => site("Maize farm", g, Land, &[], 4, 5, 0, 300),
        Vegetables => site("Market garden", g, Land, &[], 3, 6, 0, 300),
        Fruit => site("Orchard", g, Land, &[], 2, 6, 0, 350),
        Soybeans => site("Soy farm", g, Land, &[], 3, 5, 0, 300),
        Cotton => site("Cotton farm", g, Land, &[], 2, 6, 0, 320),
        Livestock => site("Ranch", g, Land, &[(AnimalFeed, 2)], 2, 5, 0, 400),
        Fish => site("Fishing fleet", g, Land, &[(Diesel, 1)], 4, 8, 0, 500),
        Milk => site("Dairy farm", g, Land, &[(AnimalFeed, 1)], 3, 4, 1, 350),
        Flour => works("Flour mill", g, &[(Wheat, 3)], 2, 4, 2, 350),
        Bread => works("Bakery", g, &[(Flour, 2)], 3, 8, 2, 400),
        CookedFish => works(
            "Fish cannery",
            g,
            &[(Fish, 2), (CookingOil, 1)],
            3,
            8,
            2,
            450,
        ),
        ProcessedMeat => works("Meatworks", g, &[(Livestock, 2)], 3, 8, 3, 500),
        Cheese => works("Creamery", g, &[(Milk, 4)], 2, 6, 2, 450),
        CookingOil => works("Oil press", g, &[(Soybeans, 3)], 2, 4, 2, 400),
        AnimalFeed => works("Feed mill", g, &[(Maize, 2), (Soybeans, 1)], 4, 3, 1, 300),
        PackagedMeals => works(
            "Food factory",
            g,
            &[(Bread, 1), (ProcessedMeat, 1), (Vegetables, 1)],
            3,
            10,
            3,
            600,
        ),
        CrudeIron => works(
            "Blast furnace",
            g,
            // Per tonne of pig iron: 1.5 t ore, 0.75 t coal as coke, 0.25 t flux.
            &[(IronOre, 6), (Coal, 3), (Limestone, 1)],
            4,
            1,
            4,
            700,
        ),
        Steel => works(
            "Steel works",
            g,
            // About a tonne of hot metal per tonne of basic-oxygen steel.
            &[(CrudeIron, 4), (Coal, 1)],
            4,
            1,
            6,
            800,
        ),
        RefinedCopper => works(
            "Copper smelter",
            g,
            &[(CopperOre, 3), (Coal, 1)],
            1,
            12,
            6,
            900,
        ),
        Aluminium => works("Aluminium smelter", g, &[(Bauxite, 4)], 1, 10, 14, 1_000),
        RefinedNickel => works(
            "Nickel refinery",
            g,
            &[(NickelOre, 3), (IndustrialAcids, 1)],
            1,
            12,
            6,
            1_000,
        ),
        LithiumSalts => works(
            "Lithium refinery",
            g,
            &[(LithiumOre, 3), (IndustrialAcids, 1)],
            1,
            10,
            6,
            1_200,
        ),
        RareEarthOxides => works(
            "Rare-earth separation plant",
            g,
            &[(RareEarthOre, 3), (IndustrialAcids, 2)],
            1,
            14,
            8,
            1_600,
        ),
        AerospaceAlloys => works(
            "Aerospace alloy mill",
            g,
            &[(Aluminium, 2), (RefinedNickel, 1), (Steel, 1)],
            1,
            18,
            12,
            3_000,
        ),
        Cement => works(
            "Cement works",
            g,
            &[(Limestone, 3), (Coal, 1)],
            3,
            6,
            4,
            500,
        ),
        Concrete => works("Concrete plant", g, &[(Cement, 1), (Sand, 2)], 3, 4, 1, 300),
        Glass => works(
            "Glassworks",
            g,
            &[(SilicaQuartz, 1), (Sand, 2)],
            2,
            6,
            4,
            500,
        ),
        Lumber => works("Sawmill", g, &[(TimberLogs, 2)], 2, 4, 1, 300),
        Petrol => works("Petrol refinery", g, &[(CrudeOil, 2)], 2, 6, 4, 900),
        Diesel => works("Diesel refinery", g, &[(CrudeOil, 2)], 2, 6, 4, 900),
        JetFuel => works("Jet fuel refinery", g, &[(CrudeOil, 2)], 1, 8, 5, 1_000),
        Lpg => works("Gas processing plant", g, &[(NaturalGas, 2)], 2, 4, 2, 600),
        NuclearFuel => works(
            "Fuel enrichment plant",
            g,
            &[(UraniumOre, 3), (IndustrialChemicals, 1)],
            1,
            20,
            30,
            4_000,
        ),
        Lubricants => works(
            "Lubricant plant",
            g,
            &[(CrudeOil, 1), (IndustrialChemicals, 1)],
            2,
            4,
            2,
            600,
        ),
        Fertiliser => works(
            "Fertiliser plant",
            g,
            &[(NaturalGas, 1), (PhosphateRock, 2)],
            3,
            6,
            4,
            700,
        ),
        IndustrialAcids => works("Acid plant", g, &[(IndustrialChemicals, 1)], 2, 4, 3, 500),
        IndustrialChemicals => works(
            "Chemical plant",
            g,
            &[(CrudeOil, 1), (NaturalGas, 1)],
            2,
            8,
            5,
            900,
        ),
        Plastics => works(
            "Plastics plant",
            g,
            &[(IndustrialChemicals, 2)],
            2,
            6,
            4,
            800,
        ),
        MiningExplosives => works(
            "Explosives plant",
            g,
            &[(IndustrialChemicals, 2)],
            2,
            6,
            2,
            700,
        ),
        Tools => works("Tool works", g, &[(Steel, 1)], 1, 15, 4, 1_100),
        MechanicalComponents => works(
            "Components works",
            g,
            // Forgings and castings: 0.8 t steel and 0.4 t cast iron per tonne.
            &[(Steel, 4), (CrudeIron, 2)],
            5,
            15,
            4,
            1_000,
        ),
        MachineTools => works(
            "Machine-tool works",
            g,
            &[(Steel, 3), (MechanicalComponents, 2), (ElectricMotors, 1)],
            1,
            20,
            8,
            2_400,
        ),
        Engines => works(
            "Engine plant",
            g,
            &[(Steel, 2), (MechanicalComponents, 2), (Aluminium, 1)],
            1,
            18,
            8,
            2_200,
        ),
        Transmissions => works(
            "Transmission plant",
            g,
            &[(MechanicalComponents, 2), (Steel, 1)],
            1,
            14,
            6,
            1_800,
        ),
        Pumps => works(
            "Pump works",
            g,
            &[(Steel, 1), (ElectricMotors, 1)],
            1,
            10,
            4,
            1_400,
        ),
        ElectricMotors => works(
            "Motor works",
            g,
            &[(RefinedCopper, 1), (Steel, 1)],
            1,
            10,
            5,
            1_400,
        ),
        IndustrialRobots => works(
            "Robotics plant",
            g,
            &[
                (ElectricMotors, 2),
                (Sensors, 2),
                (CircuitBoards, 1),
                (MechanicalComponents, 2),
            ],
            1,
            24,
            12,
            4_000,
        ),
        AgriculturalMachinery => works(
            "Tractor works",
            g,
            &[(Engines, 1), (Steel, 3), (MechanicalComponents, 2)],
            1,
            20,
            8,
            2_400,
        ),
        Compressors => works(
            "Compressor works",
            g,
            &[(MechanicalComponents, 1), (ElectricMotors, 1)],
            1,
            10,
            5,
            1_400,
        ),
        IndustrialSpareParts => works(
            "Spare-parts works",
            g,
            &[(MechanicalComponents, 1), (Plastics, 1)],
            2,
            8,
            3,
            900,
        ),
        SiliconWafers => works(
            "Wafer plant",
            g,
            &[(SilicaQuartz, 2), (IndustrialChemicals, 1)],
            2,
            14,
            16,
            2_500,
        ),
        Semiconductors => works(
            "Semiconductor fab",
            g,
            &[
                (SiliconWafers, 2),
                (IndustrialChemicals, 2),
                (RareEarthOxides, 1),
            ],
            2,
            30,
            40,
            8_000,
        ),
        CircuitBoards => works(
            "Circuit-board plant",
            g,
            &[(RefinedCopper, 1), (Semiconductors, 1), (Plastics, 1)],
            2,
            14,
            6,
            2_000,
        ),
        Batteries => works(
            "Battery plant",
            g,
            &[
                (LithiumSalts, 1),
                (RefinedNickel, 1),
                (CobaltOre, 1),
                (RefinedCopper, 1),
            ],
            2,
            14,
            10,
            2_400,
        ),
        Sensors => works(
            "Sensor plant",
            g,
            &[(Semiconductors, 1), (CircuitBoards, 1)],
            2,
            14,
            6,
            2_200,
        ),
        RadioEquipment => works(
            "Radio works",
            g,
            &[(CircuitBoards, 1), (RefinedCopper, 1)],
            1,
            12,
            4,
            1_800,
        ),
        ComputingModules => works(
            "Computing-module plant",
            g,
            &[(Semiconductors, 2), (CircuitBoards, 1)],
            1,
            16,
            8,
            2_600,
        ),
        PowerElectronics => works(
            "Power-electronics plant",
            g,
            &[(Semiconductors, 1), (RefinedCopper, 1)],
            1,
            12,
            6,
            2_000,
        ),
        TelecomEquipment => works(
            "Telecom equipment plant",
            g,
            &[
                (CircuitBoards, 1),
                (RadioEquipment, 1),
                (ComputingModules, 1),
            ],
            1,
            16,
            6,
            2_600,
        ),
        Avionics => works(
            "Avionics plant",
            g,
            &[(Sensors, 2), (ComputingModules, 1), (RadioEquipment, 1)],
            1,
            24,
            10,
            4_500,
        ),
        Textiles => works("Textile mill", g, &[(Cotton, 2)], 2, 10, 3, 600),
        Clothing => works("Garment factory", g, &[(Textiles, 1)], 3, 14, 2, 500),
        Furniture => works(
            "Furniture workshop",
            g,
            &[(Lumber, 2), (Plastics, 1)],
            2,
            10,
            2,
            500,
        ),
        HouseholdAppliances => works(
            "Appliance factory",
            g,
            &[(Steel, 1), (ElectricMotors, 1), (CircuitBoards, 1)],
            2,
            14,
            6,
            1_800,
        ),
        Computers => works(
            "Computer assembly plant",
            g,
            &[(ComputingModules, 1), (CircuitBoards, 1), (Plastics, 1)],
            1,
            14,
            5,
            2_200,
        ),
        Smartphones => works(
            "Smartphone assembly plant",
            g,
            &[
                (ComputingModules, 1),
                (Batteries, 1),
                (RadioEquipment, 1),
                (Glass, 1),
            ],
            2,
            18,
            6,
            2_600,
        ),
        Pharmaceuticals => works(
            "Pharmaceutical plant",
            g,
            &[(IndustrialChemicals, 2), (Glass, 1)],
            2,
            16,
            6,
            2_400,
        ),
        MedicalSupplies => works(
            "Medical supplies plant",
            g,
            &[(Plastics, 1), (Textiles, 1), (IndustrialChemicals, 1)],
            3,
            10,
            3,
            900,
        ),
        ElectricalCables => works(
            "Cable works",
            g,
            &[(RefinedCopper, 1), (Plastics, 1)],
            2,
            8,
            3,
            800,
        ),
        Transformers => works(
            "Transformer works",
            g,
            &[(RefinedCopper, 2), (Steel, 2), (PowerElectronics, 1)],
            1,
            14,
            6,
            2_000,
        ),
        Generators => works(
            "Generator works",
            g,
            &[
                (MechanicalComponents, 2),
                (ElectricMotors, 1),
                (RefinedCopper, 2),
            ],
            1,
            14,
            6,
            2_000,
        ),
        SolarPanels => works(
            "Solar panel plant",
            g,
            &[
                (SiliconWafers, 1),
                (Glass, 1),
                (Aluminium, 1),
                (ElectricalCables, 1),
            ],
            2,
            12,
            8,
            2_200,
        ),
        WindTurbines => works(
            "Wind turbine plant",
            g,
            &[(Steel, 4), (ElectricMotors, 2), (PowerElectronics, 1)],
            1,
            20,
            8,
            2_600,
        ),
        RailwayTracks => works("Rail mill", g, &[(Steel, 5)], 5, 1, 4, 800),
        IndustrialPipes => works("Pipe works", g, &[(Steel, 4)], 4, 3, 3, 800),
        Bicycles => works(
            "Bicycle factory",
            g,
            &[(Steel, 1), (MechanicalComponents, 1)],
            2,
            8,
            2,
            700,
        ),
        Cars => works(
            "Car plant",
            g,
            &[(Engines, 1), (Steel, 2), (CircuitBoards, 1), (Glass, 1)],
            1,
            20,
            8,
            3_000,
        ),
        Buses => works(
            "Bus works",
            g,
            &[(Engines, 1), (Steel, 4), (Glass, 2)],
            1,
            22,
            8,
            3_000,
        ),
        FreightTrucks => works(
            "Truck plant",
            g,
            &[(Engines, 1), (Steel, 3), (Transmissions, 1)],
            1,
            20,
            8,
            3_000,
        ),
        Locomotives => works(
            "Locomotive works",
            g,
            &[(Engines, 2), (Steel, 6), (PowerElectronics, 2)],
            1,
            30,
            12,
            4_000,
        ),
        FreightWagons => works(
            "Wagon works",
            g,
            // A wagon is mostly structural steel with bogies and couplers.
            &[(Steel, 4), (MechanicalComponents, 1)],
            5,
            20,
            4,
            1_500,
        ),
        CargoShips => works(
            "Shipyard",
            g,
            &[(Steel, 12), (Engines, 2), (ElectricalCables, 2)],
            1,
            60,
            12,
            5_000,
        ),
        JetEngines => works(
            "Jet engine plant",
            g,
            &[
                (AerospaceAlloys, 2),
                (MechanicalComponents, 2),
                (Sensors, 1),
                (RefinedNickel, 1),
            ],
            1,
            30,
            16,
            7_000,
        ),
        CargoAircraft => works(
            "Aircraft plant",
            g,
            &[(AerospaceAlloys, 4), (JetEngines, 2), (Avionics, 1)],
            1,
            60,
            20,
            9_000,
        ),
        InfantryWeapons => works(
            "Arms factory",
            g,
            &[(Steel, 1), (MechanicalComponents, 1)],
            3,
            10,
            3,
            900,
        ),
        Ammunition => works(
            "Ammunition plant",
            g,
            &[(RefinedCopper, 1), (Steel, 1), (IndustrialChemicals, 1)],
            4,
            8,
            3,
            800,
        ),
        MilitaryTrucks => works(
            "Military vehicle plant",
            g,
            &[(FreightTrucks, 1), (Steel, 1), (RadioEquipment, 1)],
            1,
            12,
            4,
            2_000,
        ),
        ArmouredCars => works(
            "Armoured car plant",
            g,
            &[(Steel, 4), (Engines, 1), (RadioEquipment, 1)],
            1,
            20,
            6,
            2_600,
        ),
        Artillery => works(
            "Artillery works",
            g,
            &[(Steel, 5), (MechanicalComponents, 3)],
            1,
            20,
            6,
            2_400,
        ),
        Tanks => works(
            "Tank plant",
            g,
            &[
                (Steel, 8),
                (Engines, 1),
                (Sensors, 1),
                (MechanicalComponents, 3),
            ],
            1,
            36,
            10,
            4_000,
        ),
        Warships => works(
            "Naval shipyard",
            g,
            &[
                (Steel, 16),
                (Engines, 2),
                (Artillery, 1),
                (Sensors, 2),
                (RadioEquipment, 1),
            ],
            1,
            90,
            16,
            8_000,
        ),
        MilitaryDrones => works(
            "Drone plant",
            g,
            &[
                (CircuitBoards, 1),
                (Sensors, 1),
                (Batteries, 1),
                (ElectricMotors, 1),
                (RadioEquipment, 1),
            ],
            1,
            20,
            8,
            4_000,
        ),
        FighterJets => works(
            "Combat aircraft plant",
            g,
            &[
                (AerospaceAlloys, 4),
                (JetEngines, 1),
                (Avionics, 2),
                (Sensors, 2),
            ],
            1,
            80,
            24,
            12_000,
        ),
        Missiles => works(
            "Missile plant",
            g,
            &[
                (IndustrialChemicals, 2),
                (Avionics, 1),
                (AerospaceAlloys, 1),
            ],
            1,
            30,
            12,
            6_000,
        ),
        AirDefenceSystems => works(
            "Air defence plant",
            g,
            &[
                (Sensors, 2),
                (TelecomEquipment, 1),
                (Missiles, 2),
                (Steel, 2),
            ],
            1,
            40,
            14,
            8_000,
        ),
    }
}

/// Batches a level runs at full capacity; matches the economy's constant.
const BATCHES_PER_LEVEL: Money = 4;
/// Days of full output over which a level's cost is charged into the base price.
const CAPITAL_DAYS: Money = 120;
const WAGE: Money = 2;

/// Base prices from recipes, in dependency order (inputs before outputs).
pub fn base_prices() -> &'static PerGood<Money> {
    static PRICES: OnceLock<PerGood<Money>> = OnceLock::new();
    PRICES.get_or_init(|| {
        let mut prices = PerGood::<Money>::default();
        let mut done = [false; GOOD_COUNT];
        fn price(g: Good, prices: &mut PerGood<Money>, done: &mut [bool; GOOD_COUNT], depth: u32) {
            assert!(depth < 64, "recipe cycle through {}", g.name());
            if done[g.index()] {
                return;
            }
            let r = recipe(g);
            let mut cost = Money::from(r.workers) * WAGE * 1_000;
            for &(input, q) in r.inputs {
                price(input, prices, done, depth + 1);
                cost += Money::from(q) * prices[input] * 1_000;
            }
            cost += r.cost * 1_000 / (BATCHES_PER_LEVEL * CAPITAL_DAYS);
            let unit = cost / Money::from(r.output_amount);
            prices[g] = (unit * g.tier().margin() / 1_000 + 999) / 1_000;
            done[g.index()] = true;
        }
        for g in Good::ALL {
            price(g, &mut prices, &mut done, 0);
        }
        prices
    })
}

/// Goods a new level of this industry consumes in construction. Every plant needs
/// building materials; sophisticated works also need the machinery that equips
/// them, which is where machine tools and robots find their buyers.
pub fn materials(i: Industry, level: u16) -> Inventory {
    use Good::*;
    // Building the first works takes real kit. Every level after that is steel,
    // and each costs half a step more than the last: stored wealth, not a bargain.
    if level >= 1 {
        let base = match i.tier() {
            Tier::Basic => 30,
            Tier::Industrial => 40,
            Tier::Advanced => 60,
            Tier::Frontier => 80,
        };
        let mut upgrade = vec![(Steel, base + base * (u32::from(level) - 1) / 2)];
        // Kept until the item cull: this is agricultural machinery's only buyer.
        if matches!(i.source(), Source::Land) && level >= 3 {
            upgrade.push((AgriculturalMachinery, 1));
        }
        return PerGood::with(&upgrade);
    }
    let mut m: Vec<(Good, u32)> = match i.tier() {
        Tier::Basic => vec![(Lumber, 2), (Cement, 1), (Tools, 1)],
        Tier::Industrial => vec![(Steel, 6), (Cement, 2), (Tools, 2)],
        Tier::Advanced => vec![(Steel, 6), (Concrete, 4), (MachineTools, 1), (Tools, 2)],
        Tier::Frontier => vec![
            (Steel, 8),
            (Concrete, 6),
            (MachineTools, 2),
            (IndustrialRobots, 1),
        ],
    };
    if let Source::Deposit(_) = i.source() {
        m.push((MiningExplosives, 2));
    }
    if i.0.category() == Category::Chemicals {
        m.extend([(IndustrialPipes, 2), (Pumps, 1), (Compressors, 1)]);
    }
    PerGood::with(&m)
}

/// Lubricant each installed level of powered machinery uses per maintenance round.
/// Unlike [`maintenance`], a missing supply only goes unconsumed: it never idles
/// or scraps a plant, because the model has no wear rate tied to lubrication.
pub fn lubrication(i: Industry) -> Option<(Good, u32)> {
    match (i.source(), i.tier()) {
        (Source::Land, _) | (_, Tier::Basic) => None,
        _ => Some((Good::Lubricants, 1)),
    }
}

/// What each installed level needs every maintenance round to keep running.
pub fn maintenance(i: Industry) -> (Good, u32) {
    match (i.source(), i.tier()) {
        (Source::Land, _) => (Good::Fertiliser, 1),
        (Source::Deposit(_), _) => (Good::MiningExplosives, 1),
        (_, Tier::Basic | Tier::Industrial) => (Good::Tools, 1),
        (_, Tier::Advanced) => (Good::IndustrialSpareParts, 1),
        (_, Tier::Frontier) => (Good::IndustrialSpareParts, 2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_recipe_is_acyclic_profitable_and_named() {
        for g in Good::ALL {
            let r = recipe(g);
            assert_eq!(r.output, g, "{} recipe makes the wrong good", g.name());
            assert!(r.output_amount > 0 && r.workers > 0 && r.cost > 0);
            let inputs: Money = r
                .inputs
                .iter()
                .map(|&(i, q)| Money::from(q) * i.base_price())
                .sum();
            let revenue = Money::from(r.output_amount) * g.base_price();
            assert!(
                revenue > inputs + Money::from(r.workers) * WAGE,
                "{} loses money at base prices",
                g.name()
            );
            assert!(Good::by_id(g.id()) == Some(g));
        }
    }
    #[test]
    fn known_unmodelled_end_uses_are_explicit() {
        let mut used = [false; GOOD_COUNT];
        for g in Good::ALL {
            for &(i, _) in recipe(g).inputs {
                used[i.index()] = true;
            }
            for (i, q) in materials(Industry(g), 4).into_iter().enumerate() {
                used[i] |= q > 0;
            }
            used[maintenance(Industry(g)).0.index()] = true;
            if let Some((l, _)) = lubrication(Industry(g)) {
                used[l.index()] = true;
            }
        }
        for build in crate::Build::ALL {
            for level in [0, 2, 3, 4, 10] {
                for (i, q) in build
                    .materials_on(crate::MapKind::Earth, level)
                    .iter()
                    .enumerate()
                {
                    used[i] |= *q > 0;
                }
            }
        }
        for mode in [
            crate::plant_freight::Mode::Road,
            crate::plant_freight::Mode::Rail,
        ] {
            for g in Good::ALL {
                used[g.index()] |= mode.materials()[g] > 0;
            }
        }
        for (g, _) in crate::households::FOOD {
            used[g.index()] = true;
        }
        for (g, _) in crate::households::DISCRETIONARY {
            used[g.index()] = true;
        }
        for (g, _, _) in crate::geopolitics::EQUIPMENT {
            used[g.index()] = true;
        }
        for g in [
            Good::Lpg,
            Good::Tools,
            Good::Clothing,
            Good::InfantryWeapons,
            Good::Ammunition,
            Good::Diesel,
        ] {
            used[g.index()] = true;
        }
        let unused: Vec<_> = Good::ALL.into_iter().filter(|g| !used[g.index()]).collect();
        // These catalogue entries still lack operating end buyers. Do not
        // silently call a printed list proof that every good has a consumer.
        assert_eq!(
            unused,
            vec![
                Good::JetFuel,
                Good::NuclearFuel,
                Good::RailwayTracks,
                Good::Buses,
                Good::Locomotives,
                Good::FreightWagons,
                Good::CargoShips,
                Good::CargoAircraft
            ]
        );
    }
    #[test]
    fn saves_pad_short_lists_and_old_industry_names_load() {
        let v: Inventory = serde_json::from_str("[1,2,3,4,5]").unwrap();
        assert_eq!(v[0], 1);
        assert_eq!(v[GOOD_COUNT - 1], 0);
        assert_eq!(serde_json::to_string(&v).unwrap(), "[1,2,3,4,5]");
        let i: Industry = serde_json::from_str("\"ToolWorks\"").unwrap();
        assert_eq!(i, Industry::ToolWorks);
        let g: Good = serde_json::from_str("\"Grain\"").unwrap();
        assert_eq!(g, Good::Wheat);
    }
}
#[cfg(test)]
mod price_table {
    use super::*;
    #[test]
    #[ignore]
    fn print_base_prices() {
        for g in Good::ALL {
            println!(
                "{:28} {:10} {:>8}",
                g.name(),
                g.tier().name(),
                g.base_price()
            );
        }
    }
}
