//! Relations, agreements, alliances, sanctions, armies and wars.
//!
//! Kept deliberately small and strategic. An army is a number of divisions with an
//! equipment readiness. Divisions cost Crowns, steel and tools to raise, pay to
//! keep, tools to maintain, and take men from the labour force. A war is resolved
//! every ten days from the two sides' strength: the stronger side takes a province
//! that borders its territory (or, overseas, one its shipping lanes can supply).
//! Peace keeps what was taken.
use crate::*;
use serde::{Deserialize, Serialize};

pub const DIVISION_COST: Money = 250;
/// What a new division is issued: steel and tools on the prototype maps; rifles and
/// ammunition on Earth.
pub fn division_materials_for(earth: bool) -> Inventory {
    if earth {
        PerGood::with(&[(Good::InfantryWeapons, 3), (Good::Ammunition, 3)])
    } else {
        PerGood::with(&[(Good::Steel, 3), (Good::Tools, 2)])
    }
}
pub fn division_materials() -> Inventory {
    division_materials_for(false)
}
/// Rifles that count as one AI division in battle strength.
pub const RIFLES_PER_UNIT: u32 = 3;
/// Whether a country fights from an arsenal of weapons it owns, with no troops to
/// raise, pay or feed: the player on Earth. AI armies remain abstract divisions.
pub fn uses_arsenal(w: &World, c: CountryId) -> bool {
    w.map == MapKind::Earth && c == w.player()
}
/// Everything an arsenal holds that can be issued, ammunition aside.
fn arsenal_goods() -> impl Iterator<Item = Good> {
    EQUIPMENT
        .into_iter()
        .map(|(g, _, _)| g)
        .chain(std::iter::once(Good::InfantryWeapons))
}
/// Heavy equipment an army wants per ten divisions, and the division-equivalents
/// each unit adds to its strength (thousandths). Crews limit an army to two
/// heavy units per division; air defence counts only in defence.
pub const EQUIPMENT: [(Good, u32, u64); 9] = [
    (Good::MilitaryTrucks, 3, 100),
    (Good::ArmouredCars, 2, 300),
    (Good::Artillery, 2, 400),
    (Good::Tanks, 2, 800),
    (Good::MilitaryDrones, 1, 500),
    (Good::FighterJets, 1, 2_000),
    (Good::Missiles, 1, 800),
    (Good::AirDefenceSystems, 1, 1_000),
    (Good::Warships, 1, 1_500),
];
/// What a side fights with and how much each weapon contributes: rifles, then
/// crewed heavy equipment, strongest first, as [`equipment_strength`] counts it.
pub fn forces(w: &World, c: CountryId, defending: bool) -> Vec<(Good, u64, u64)> {
    let army = &w.countries[c.0 as usize].army;
    let divisions = u64::from(army.divisions);
    let arsenal = uses_arsenal(w, c);
    let mut crews = if arsenal { u64::MAX } else { divisions * 2 };
    let mut kinds = EQUIPMENT;
    kinds.sort_by_key(|(_, _, power)| std::cmp::Reverse(*power));
    let mut out = if arsenal {
        let rifles = u64::from(army.equipment[Good::InfantryWeapons]);
        vec![(
            Good::InfantryWeapons,
            rifles,
            rifles * 1_000 / u64::from(RIFLES_PER_UNIT),
        )]
    } else {
        vec![(Good::InfantryWeapons, divisions, divisions * 1_000)]
    };
    for (g, _, power) in kinds {
        if g == Good::AirDefenceSystems && !defending {
            continue;
        }
        let units = u64::from(army.equipment[g]).min(crews);
        crews -= units;
        if units > 0 {
            out.push((g, units, units * power));
        }
    }
    out
}
/// Strength heavy equipment adds, in the units of [`strength`].
pub fn equipment_strength(w: &World, c: CountryId, defending: bool) -> u64 {
    let army = &w.countries[c.0 as usize].army;
    let mut crews = if uses_arsenal(w, c) {
        u64::MAX
    } else {
        u64::from(army.divisions) * 2
    };
    let mut s = 0;
    // Most capable equipment is crewed first.
    let mut kinds = EQUIPMENT;
    kinds.sort_by_key(|(_, _, power)| std::cmp::Reverse(*power));
    for (g, _, power) in kinds {
        if g == Good::AirDefenceSystems && !defending {
            continue;
        }
        let units = u64::from(army.equipment[g]).min(crews);
        crews -= units;
        s += units * power;
    }
    s * u64::from(army.readiness) / 1_000_000
}
/// Daily pay of one division, from the treasury to households.
pub const DIVISION_PAY: Money = 3;
/// Most divisions an AI government raises in one week of war.
pub(crate) const MAX_WAR_BATCH: u32 = 40;
/// Days of division pay a government keeps its standing army funded for from
/// the treasury: a rich state holds about one division per ten years of pay it
/// has saved *(starting point)*.
pub const WEALTH_RESERVE_DAYS: Money = 3_600;
/// Share of the strongest army that can reach it which an AI government matches
/// in peacetime, in percent. Its allies are expected to cover the rest.
pub const THREAT_SHARE: u64 = 50;
/// Provinces taken from other countries that make a country a conqueror its
/// neighbours band together against: twice an ordinary war's aims
/// ([`WAR_AIM`]), so only expansion beyond a border war counts.
pub const COALITION_CONQUESTS: u32 = 6;
/// Relations above which two threatened governments ally against a conqueror:
/// rivals too, short of being on the brink of war ([`WAR_RELATION`]).
pub const COALITION_RELATION: i32 = WAR_RELATION + 1;
/// Months of treasury the Earth equipment budget spreads over (see
/// [`Simulation::equipment_order`]).
pub const PROCUREMENT_MONTHS: Money = 60;
/// Months of treasury a state without a navy may put toward its first warship.
pub const FIRST_WARSHIP_MONTHS: Money = 6;
/// Residents per division the population can supply.
pub const MANPOWER: u32 = 20;
const PPM: u32 = 1_000_000;
pub const WAR_TICK: u64 = 10;
/// Days after a peace before the same two countries may fight again.
pub const TRUCE_DAYS: u64 = 720;
/// Relations lost each month between rivals from border incidents.
pub const FRICTION: i32 = 8;
/// Relations at or below which an AI government considers war on a rival.
pub const WAR_RELATION: i32 = -50;
/// Provinces an AI attacker takes before it is content to make peace.
pub const WAR_AIM: usize = 3;
/// Most AI-against-AI wars at once: one per six countries, at least two.
pub fn war_cap(countries: usize) -> usize {
    (countries / 6).max(2)
}
/// Days an AI attacker fights before it accepts peace on its war aims.
pub const WAR_MIN_DAYS: u64 = 150;
/// Relations rival neighbours start a new world with.
pub const RIVAL_START: i8 = -35;
/// Notice the player gets between an enemy massing and its invasion.
pub const INVASION_WARNING_DAYS: u64 = 120;
/// Relations at which a government will not invade, with or without a treaty.
pub const FRIEND_RELATION: i32 = 30;
/// Without a grudge, a government only picks on countries whose largest possible
/// army is at least a quarter of its own.
pub const INTEREST_ARMY_MULTIPLE: u32 = 4;
/// A treasury this large ($250M) with under half its possible army draws invaders.
pub const WEALTH_TARGET_TREASURY: Money = 5_000;
/// The most ground a side can earn in one daily round: a province takes at least
/// 80 days to fall, however lopsided the fight.
pub const MAX_GROUND_PER_ROUND: u64 = 4;
/// Ground points that win a provincial battle. Scores, not health or territory.
pub const GROUND_GOAL: u16 = 320;
/// Days before a repelled attacker can try the same province again.
pub const REPEL_COOLDOWN_DAYS: u64 = 60;
/// Days a country's last province cannot be attacked once its Last Stand begins.
pub const LAST_STAND_DAYS: u64 = 360;
/// Days until a country that lost its capital can establish a new one.
pub const CAPITAL_MOVE_DAYS: u64 = 90;
/// Days an AI government holds out after an enemy takes its capital before it
/// surrenders everything it still holds to that enemy.
pub const SURRENDER_DAYS: u64 = 30;
/// Days before an AI government may invade the player.
pub const INVASION_GRACE_DAYS: u64 = 1_080;
/// Permille damage for an attacker fighting away from any of its bases.
pub const OFF_BASE_SUPPLY: u64 = 700;
/// Permille damage after losing a capital.
pub const CAPITAL_LOST_DAMAGE: u64 = 500;
/// Equipment each side wears out per war tick, in ppm of each type in service.
pub const COMBAT_WEAR: u32 = 40_000;
/// The day an AI government surrenders: [`SURRENDER_DAYS`] after its capital
/// fell, unless it retakes it first. The player never surrenders.
pub fn surrender_day(w: &World, c: CountryId) -> Option<u64> {
    let country = w.countries.get(c.0 as usize)?;
    if !country.ai {
        return None;
    }
    country.army.capital_fell.map(|fell| fell + SURRENDER_DAYS)
}
/// Stable integer mix for deterministic AI decisions (splitmix64 finaliser).
pub(crate) fn mix(a: u64, b: u64, c: u64) -> u64 {
    let mut z = a
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(b.wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add(c.wrapping_mul(0x94D0_49BB_1331_11EB));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
/// Authored military posture (0 to 3); countries without a profile count as 1.
pub fn posture(w: &World, c: CountryId) -> u32 {
    u32::from(
        crate::development::profile(&w.countries[c.0 as usize].name)
            .map_or(1, |p| p.military.min(3)),
    )
}
/// Whether two governments are rivals: AI neighbours across a land border with no
/// treaty between them, where both keep sizeable forces or a stable per-pair draw
/// (about one border in three) says the border is disputed. Fixed by the pair,
/// never by the day, so rivalries are part of the world rather than random events.
pub fn rivals(w: &World, a: CountryId, b: CountryId) -> bool {
    w.countries[a.0 as usize].ai && w.countries[b.0 as usize].ai && disputed(w, a, b)
}
/// [`rivals`] without regard to who governs: the border itself is disputed.
pub fn disputed(w: &World, a: CountryId, b: CountryId) -> bool {
    if a == b {
        return false;
    }
    let (lo, hi) = if a.0 < b.0 { (a, b) } else { (b, a) };
    if !w.land_borders.contains(&(lo, hi)) {
        return false;
    }
    let p = &w.countries[a.0 as usize].policy;
    if p.allies.contains(&b) || p.agreements.contains(&b) {
        return false;
    }
    posture(w, a) + posture(w, b) >= 4 || mix(u64::from(lo.0), u64::from(hi.0), 7).is_multiple_of(3)
}
pub fn in_truce(w: &World, a: CountryId, b: CountryId) -> bool {
    w.truces
        .iter()
        .any(|(x, y, until)| ((*x == a && *y == b) || (*x == b && *y == a)) && *until > w.day)
}
/// Military goods the army of `c` holds or can buy: the state stockpile and the
/// market stock of its own warehouses (or its national stock on prototype maps).
pub fn army_available(w: &World, c: CountryId, g: Good) -> u32 {
    if let Some(f) = &w.local_freight {
        f.warehouses()
            .iter()
            .filter(|h| h.owner == c)
            .map(|h| h.reserve[g] + h.stock[g])
            .sum()
    } else {
        w.countries[c.0 as usize].stock[g]
    }
}
/// Issues military goods to the army of `c`, consuming them. The state stockpile,
/// already paid for, is used first; market stock is then bought from the country's
/// own firms at the world price, paid from the treasury, as far as it reaches.
/// Returns what was issued of each good. Nothing is issued that no one held.
pub(crate) fn supply(w: &mut World, c: CountryId, need: Inventory) -> Inventory {
    let ci = c.0 as usize;
    let mut issued = PerGood::splat(0);
    for g in Good::ALL {
        if need[g] == 0 {
            continue;
        }
        let price = w.market.prices[g].max(1);
        let mut left = need[g];
        let mut bought = 0_u32;
        if let Some(f) = &mut w.local_freight {
            let houses: Vec<ProvinceId> = f
                .warehouses()
                .iter()
                .filter(|h| h.owner == c && h.reserve[g] + h.stock[g] > 0)
                .map(|h| h.province)
                .collect();
            for p in &houses {
                let house = f.warehouse_mut(*p).expect("listed");
                let take = house.reserve[g].min(left);
                house.reserve[g] -= take;
                left -= take;
            }
            for p in houses {
                let afford = ((w.countries[ci].treasury.max(0) / price) as u64 - u64::from(bought))
                    .min(u64::from(u32::MAX)) as u32;
                let house = f.warehouse_mut(p).expect("listed");
                let take = house.stock[g].min(left).min(afford);
                house.stock[g] -= take;
                left -= take;
                bought += take;
            }
        } else {
            let afford = (w.countries[ci].treasury.max(0) / price).min(i64::from(u32::MAX)) as u32;
            let take = w.countries[ci].stock[g].min(left).min(afford);
            w.countries[ci].stock[g] -= take;
            left -= take;
            bought = take;
        }
        let paid = Money::from(bought) * price;
        let country = &mut w.countries[ci];
        country.treasury -= paid;
        country.industry_cash += paid;
        country.report.military += paid;
        issued[g] = need[g] - left;
        w.ledger.consumed[g] += u64::from(issued[g]);
    }
    issued
}
/// What an army at war uses each war tick: a tonne of ammunition per division, a
/// tonne of diesel per two, and rifles to re-arm one division in ten.
pub fn war_supplies(divisions: u32) -> Inventory {
    PerGood::with(&[
        (Good::Ammunition, divisions),
        (Good::Diesel, divisions.div_ceil(2)),
        (Good::InfantryWeapons, divisions.div_ceil(10)),
    ])
}

/// An enemy massing against the player, before it declares war.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvasionWarning {
    pub attacker: CountryId,
    /// The day it invades unless something has changed.
    pub strikes: u64,
}

/// Why a government would invade the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvasionMotive {
    SwornEnemy,
    DisputedBorder,
    Wealth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Act {
    Agreement(bool),
    Alliance(bool),
    Embargo(bool),
    /// Treasury-to-treasury aid, in Crowns.
    Aid(Money),
    DeclareWar,
    Peace,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Army {
    pub divisions: u32,
    /// Equipment readiness in ppm; falls without monthly supplies.
    pub readiness: u32,
    /// Heavy equipment in service, bought from the country's warehouses.
    #[serde(default)]
    pub equipment: PerGood<u32>,
    /// Divisions held at military bases; the rest are a national reserve.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stationed: Vec<(ProvinceId, u32)>,
    /// Seat of government, fixed when the country first goes to war.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capital: Option<ProvinceId>,
    /// Day the capital fell, until it is retaken or replaced.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capital_fell: Option<u64>,
    /// The player's standing order to fight unattended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_fight: Option<AutoFight>,
    /// Clicks each weapon has fired towards wearing out its next unit.
    #[serde(default)]
    pub click_wear: PerGood<u32>,
    /// Whether an old save's divisions have been handed back as rifles.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub arsenal: bool,
    /// Divisions an AI government is building towards, set each week from its
    /// wealth and the strongest army that can reach it. Saved, so that the daily
    /// rifle and ammunition orders continue identically after a load.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub target: u32,
}
fn is_zero(n: &u32) -> bool {
    *n == 0
}
impl Army {
    pub fn stationed_total(&self) -> u32 {
        self.stationed.iter().map(|(_, n)| *n).sum()
    }
    /// Keep garrisons within the divisions that still exist.
    fn trim_stationed(&mut self) {
        let mut excess = self.stationed_total().saturating_sub(self.divisions);
        for (_, troops) in self.stationed.iter_mut().rev() {
            let cut = excess.min(*troops);
            *troops -= cut;
            excess -= cut;
        }
        self.stationed.retain(|(_, n)| *n > 0);
    }
}
impl Default for Army {
    fn default() -> Self {
        Self {
            divisions: 0,
            readiness: PPM,
            equipment: PerGood::default(),
            stationed: Vec::new(),
            capital: None,
            capital_fell: None,
            auto_fight: None,
            click_wear: PerGood::default(),
            arsenal: false,
            target: 0,
        }
    }
}

/// How one attack landed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StrikeResult {
    Miss,
    Hit,
    Critical,
}

/// One attack in a battle the player is part of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Strike {
    /// Fired by the battle's attacker, rather than its defender.
    pub attacker: bool,
    pub weapon: Good,
    pub damage: u64,
    pub result: StrikeResult,
    /// Fired by the player's own click, rather than by the day's fighting.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub manual: bool,
}

/// A budget that lets the player's army fight unattended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoFight {
    /// Last day it fights; [`AUTO_FIGHT_FOREVER`] until the player stops it.
    pub until: u64,
    /// Share of full daily damage, in thousandths.
    pub permille: u16,
}
impl AutoFight {
    /// Whether the order still fights on `day` (its last day included). The
    /// battle rules, the war-tick wear and the war room all use this one test.
    pub fn active(&self, day: u64) -> bool {
        self.until >= day
    }
}

/// What sets one side's damage in one battle (see `Simulation::damage_factors`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DamageFactors {
    /// The whole army, in divisions (for the player, three rifles each).
    pub divisions: u32,
    /// Battles the general reserve is split across.
    pub battles: u32,
    /// This battle's share of the general reserve.
    pub reserve: u32,
    /// Troops from military bases in range of this battle.
    pub from_bases: u32,
    /// Defenders fight with a quarter more strength.
    pub defending: bool,
    /// Holds the province or has a base in range; otherwise damage is cut.
    pub supplied: bool,
    pub capital_fell: bool,
}

/// `SetAutoFight` days meaning "until stopped": the order never runs out, though
/// each day still needs real ammunition.
pub const AUTO_FIGHT_FOREVER: u16 = u16::MAX;

/// A weapon's punch per click, as a percentage of a twelfth of a day's damage,
/// and how many clicks use up one unit of it. Trucks cannot be fired.
pub fn click_weapon(weapon: Good) -> Option<(u64, u32)> {
    match weapon {
        Good::InfantryWeapons => Some((60, 30)),
        Good::ArmouredCars => Some((80, 25)),
        Good::Artillery => Some((110, 25)),
        Good::AirDefenceSystems => Some((110, 25)),
        Good::Tanks => Some((140, 20)),
        Good::MilitaryDrones => Some((140, 8)),
        Good::Missiles => Some((180, 1)),
        Good::Warships => Some((200, 40)),
        Good::FighterJets => Some((300, 10)),
        _ => None,
    }
}

/// Clicks that together deal a full day's damage.
pub const FULL_DAY_CLICKS: u64 = 12;
/// One ammunition is used per this many clicks.
pub const CLICKS_PER_AMMO: usize = 4;
/// Clicks one battle accepts in one round.
pub const MAX_CLICKS_PER_ROUND: usize = 24;

/// Attacks one weapon type makes in a day; larger forces fire in that many salvos.
pub const SALVOS_PER_WEAPON: u64 = 3;

/// One day's fighting in a provincial battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Round {
    pub day: u64,
    pub attacker_damage: u64,
    pub defender_damage: u64,
    pub ground: u16,
    /// `None` when the two sides dealt equal damage.
    pub attacker_won: Option<bool>,
}

/// A race to [`GROUND_GOAL`] ground points for one province.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Battle {
    pub province: ProvinceId,
    pub attacker: CountryId,
    pub defender: CountryId,
    pub started: u64,
    pub attacker_ground: u16,
    pub defender_ground: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<Round>,
    /// The last round's individual attacks. Only the player's battles have them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strikes: Vec<Strike>,
    /// The player's clicks so far today, added to the next round.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clicks: Vec<Strike>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct War {
    pub attacker: CountryId,
    pub defender: CountryId,
    pub started: u64,
    /// Provinces that changed hands, in order.
    pub taken: Vec<(ProvinceId, CountryId)>,
    pub attacker_losses: u32,
    pub defender_losses: u32,
    /// Retired: sieges are derived from open battles ([`World::besieged`]).
    /// Read from older saves and cleared on load; never set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub siege: Option<ProvinceId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub battles: Vec<Battle>,
    /// Provinces repelled attackers cannot assault again until the given day.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cooldowns: Vec<(ProvinceId, u64)>,
    /// Countries given a Last Stand in this war, safe until the given day.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub last_stands: Vec<(CountryId, u64)>,
}
/// Widest stretch of open water, in map units of 0.04 degrees between province
/// outlines, that a landing can cross or that still links a conquest to its
/// holder: about 1.5 degrees, some 165 km. Fixed-point, so ownership stays exact.
pub const SEA_REACH: i32 = 38;

/// Whether `c` is at war with a country it shares no land border with.
pub fn overseas_war(w: &World, c: CountryId) -> bool {
    w.wars.iter().any(|x| {
        let enemy = if x.attacker == c {
            x.defender
        } else if x.defender == c {
            x.attacker
        } else {
            return false;
        };
        let pair = if c.0 < enemy.0 {
            (c, enemy)
        } else {
            (enemy, c)
        };
        !w.land_borders.contains(&pair)
    })
}
/// Whether `to` lies across a short sea crossing from `from`: both on the coast and
/// their outlines no more than [`SEA_REACH`] apart.
pub fn within_sea_reach(from: &Province, to: &Province) -> bool {
    within_reach_of(from, to, SEA_REACH)
}
/// Warships that each add another [`SEA_REACH`] to a landing's crossing, and
/// the most that count: twenty carry an invasion about 1,000 km.
pub const WARSHIPS_PER_REACH: u32 = 4;
pub const LANDING_FLEET: u32 = 20;
/// How far a landing from a port can cross with `warships`: one short strait
/// with a single ship, an ocean passage with a fleet.
pub fn landing_reach(warships: u32) -> i32 {
    SEA_REACH * (1 + (warships.min(LANDING_FLEET) / WARSHIPS_PER_REACH) as i32)
}
/// [`within_sea_reach`] across up to `reach` map units of open water.
pub fn within_reach_of(from: &Province, to: &Province, reach: i32) -> bool {
    let bounds = |p: &Province| {
        p.polygon.iter().fold(
            ([i32::MAX, i32::MAX], [i32::MIN, i32::MIN]),
            |(lo, hi), q| {
                (
                    [lo[0].min(q[0]), lo[1].min(q[1])],
                    [hi[0].max(q[0]), hi[1].max(q[1])],
                )
            },
        )
    };
    let ((alo, ahi), (blo, bhi)) = (bounds(from), bounds(to));
    let gap = |axis: usize| (blo[axis] - ahi[axis]).max(alo[axis] - bhi[axis]).max(0);
    from.coastal && to.coastal && gap(0).max(gap(1)) <= reach
}

impl World {
    /// The enemy an AI government is surrendering to: the one at war with it that
    /// has held its capital since its [`surrender_day`].
    pub fn surrendering(&self, c: CountryId) -> Option<CountryId> {
        let day = surrender_day(self, c)?;
        let capital = self.countries[c.0 as usize].army.capital?;
        let holder = self.provinces.get(capital.0 as usize)?.owner;
        (self.day >= day && holder != c && at_war(self, c, holder)).then_some(holder)
    }
    /// A province is under siege once an attacker has won its battle, while it
    /// is cut off and returning to its original owner, or while its government
    /// is surrendering: it starts no new trade, so the cargo already under way
    /// can arrive and ownership can pass. Every won battle counts, and only while
    /// it is open: a battle called off lifts its siege.
    pub fn besieged(&self, province: ProvinceId) -> bool {
        self.cut_off.contains(&province)
            || self
                .provinces
                .get(province.0 as usize)
                .is_some_and(|p| self.surrendering(p.owner).is_some())
            || self.wars.iter().any(|w| {
                w.battles
                    .iter()
                    .any(|b| b.province == province && b.attacker_ground >= GROUND_GOAL)
            })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct News {
    pub day: u64,
    pub text: String,
}
pub(crate) fn news(w: &mut World, text: String) {
    w.news.push(News { day: w.day, text });
    if w.news.len() > 40 {
        w.news.remove(0);
    }
}

pub fn relation(w: &World, a: CountryId, b: CountryId) -> i32 {
    let n = w.countries.len();
    w.relations
        .get(a.0 as usize * n + b.0 as usize)
        .map_or(0, |r| i32::from(*r))
}
pub(crate) fn adjust(w: &mut World, a: CountryId, b: CountryId, delta: i32) {
    let n = w.countries.len();
    if w.relations.len() != n * n {
        w.relations = vec![0; n * n];
    }
    if a == b {
        return;
    }
    for (x, y) in [(a, b), (b, a)] {
        let r = &mut w.relations[x.0 as usize * n + y.0 as usize];
        *r = (i32::from(*r) + delta).clamp(-100, 100) as i8;
    }
}
pub fn at_war(w: &World, a: CountryId, b: CountryId) -> bool {
    w.wars.iter().any(|war| {
        (war.attacker == a && war.defender == b) || (war.attacker == b && war.defender == a)
    })
}
pub fn war_between(w: &World, a: CountryId, b: CountryId) -> Option<usize> {
    w.wars.iter().position(|war| {
        (war.attacker == a && war.defender == b) || (war.attacker == b && war.defender == a)
    })
}
/// Divisions times readiness times plant capacity (logistics and command), in
/// division-equivalents scaled by 1,000.
pub fn strength(w: &World, c: CountryId) -> u64 {
    strength_in(w, c, false)
}
/// [`strength`] with heavy equipment counted for attack or defence.
pub fn strength_in(w: &World, id: CountryId, defending: bool) -> u64 {
    let c = &w.countries[id.0 as usize];
    (u64::from(c.army.divisions) * u64::from(c.army.readiness) / 1_000
        + equipment_strength(w, id, defending))
        * u64::from(c.society.capacity_permille())
        / 1_000
}
/// Lane capacity between two countries, tonnes per day. Overseas forces need it.
pub fn lane_capacity(w: &World, a: CountryId, b: CountryId) -> u32 {
    w.routes
        .iter()
        .filter(|r| r.enabled && ((r.a == a && r.b == b) || (r.a == b && r.b == a)))
        .map(|r| r.carries())
        .sum()
}
/// The army a country could field: its manpower, or the rifles its treasury
/// could buy today, whichever is larger. At least one.
pub fn potential_army(w: &World, c: CountryId) -> u32 {
    let treasury = w.countries[c.0 as usize].treasury.max(0);
    let per_unit = w.market.prices[Good::InfantryWeapons].max(1) * Money::from(RIFLES_PER_UNIT);
    let bought = (treasury / per_unit).min(Money::from(u32::MAX)) as u32;
    manpower(w, c).max(bought).max(1)
}
pub fn manpower(w: &World, c: CountryId) -> u32 {
    let bonus = w.countries[c.0 as usize]
        .progress
        .bonus(crate::progress::NationalSkill::Mobilisation);
    (u64::from(w.population(c) / MANPOWER) * u64::from(bonus) / 1_000) as u32
}
fn skill(w: &World, c: CountryId, s: crate::progress::NationalSkill) -> u64 {
    let p = &w.countries[c.0 as usize].progress;
    u64::from(if s == crate::progress::NationalSkill::Intelligence {
        p.reduction(s)
    } else {
        p.bonus(s)
    })
}

/// Provinces each country holds that the Earth catalogue gives to another
/// country. Zero everywhere on worlds not built from the catalogue.
pub fn conquests(w: &World) -> Vec<u32> {
    let mut out = vec![0; w.countries.len()];
    let catalog = &crate::geography::earth_catalog().provinces;
    if w.map != MapKind::Earth || catalog.len() != w.provinces.len() {
        return out;
    }
    for (p, c) in w.provinces.iter().zip(catalog) {
        if c.owner != p.owner.0 {
            out[p.owner.0 as usize] += 1;
        }
    }
    out
}

impl Simulation {
    /// Which countries can reach which, row `a` and column `b` of an `n` by `n`
    /// table: a land border between their provinces, warships at a port within a
    /// short crossing of `b`'s coast, and with `lanes` any shipping lane, which
    /// can carry an overseas army as far as its capacity allows.
    pub(crate) fn reach_table(&self, lanes: bool) -> Vec<bool> {
        let w = &self.world;
        let n = w.countries.len();
        let mut reach = vec![false; n * n];
        let mut mark = |a: usize, b: usize| {
            if a != b {
                reach[a * n + b] = true;
            }
        };
        let adjacency = self.adjacency();
        for p in &w.provinces {
            for q in &adjacency[p.id.0 as usize] {
                let (a, b) = (
                    p.owner.0 as usize,
                    w.provinces[q.0 as usize].owner.0 as usize,
                );
                mark(a, b);
                mark(b, a);
            }
        }
        for r in w
            .routes
            .iter()
            .filter(|r| lanes && r.enabled && r.capacity > 0)
        {
            mark(r.a.0 as usize, r.b.0 as usize);
            mark(r.b.0 as usize, r.a.0 as usize);
        }
        for port in w.provinces.iter().filter(|p| p.ports > 0) {
            let a = port.owner.0 as usize;
            if w.countries[a].army.equipment[Good::Warships] == 0 {
                continue;
            }
            for p in &w.provinces {
                if p.owner != port.owner && within_sea_reach(port, p) {
                    mark(a, p.owner.0 as usize);
                }
            }
        }
        reach
    }
    /// Attack strength of the strongest army that can reach `me` and is not its
    /// ally, treaty partner or friend.
    fn threat_to(&self, me: CountryId, reach: &[bool]) -> u64 {
        let w = &self.world;
        let n = w.countries.len();
        let policy = &w.countries[me.0 as usize].policy;
        (0..n)
            .map(|j| CountryId(j as u16))
            .filter(|other| {
                *other != me
                    && reach[other.0 as usize * n + me.0 as usize]
                    && !policy.allies.contains(other)
                    && !policy.agreements.contains(other)
                    && relation(w, me, *other) < FRIEND_RELATION
            })
            .map(|other| strength(w, other))
            .max()
            .unwrap_or(0)
    }
    /// Weekly: AI governments a conqueror can reach ally with each other, so an
    /// attack on one brings in the rest (see [`Act::DeclareWar`]).
    fn form_coalitions(&mut self, reach: &[bool]) {
        let n = self.world.countries.len();
        let taken = conquests(&self.world);
        for x in 0..n {
            if taken[x] < COALITION_CONQUESTS {
                continue;
            }
            let conqueror = CountryId(x as u16);
            let members: Vec<CountryId> = (0..n)
                .map(|j| CountryId(j as u16))
                .filter(|m| {
                    let c = &self.world.countries[m.0 as usize];
                    *m != conqueror
                        && c.ai
                        && reach[x * n + m.0 as usize]
                        && !c.policy.allies.contains(&conqueror)
                        && self.world.provinces.iter().any(|p| p.owner == *m)
                })
                .collect();
            let mut joined = vec![];
            for (i, &a) in members.iter().enumerate() {
                for &b in &members[i + 1..] {
                    let w = &self.world;
                    if w.countries[a.0 as usize].policy.allies.contains(&b)
                        || at_war(w, a, b)
                        || relation(w, a, b) < COALITION_RELATION
                    {
                        continue;
                    }
                    let w = &mut self.world;
                    for (p, q) in [(a, b), (b, a)] {
                        let allies = &mut w.countries[p.0 as usize].policy.allies;
                        allies.push(q);
                        allies.sort_by_key(|c| c.0);
                    }
                    adjust(w, a, b, 10);
                    for m in [a, b] {
                        if !joined.contains(&m) {
                            joined.push(m);
                        }
                    }
                }
            }
            joined.sort_by_key(|c| c.0);
            for m in joined {
                let w = &mut self.world;
                let text = format!(
                    "{} joins the coalition against {}",
                    w.countries[m.0 as usize].name, w.countries[x].name
                );
                news(w, text);
            }
        }
    }
    fn land_neighbours(&self, a: CountryId, b: CountryId) -> Vec<ProvinceId> {
        let adjacency = self.adjacency();
        let w = &self.world;
        let mut out: Vec<ProvinceId> = w
            .provinces
            .iter()
            .filter(|p| p.owner == b)
            .filter(|p| {
                adjacency[p.id.0 as usize]
                    .iter()
                    .any(|q| w.provinces[q.0 as usize].owner == a)
            })
            .map(|p| p.id)
            .collect();
        out.sort_by_key(|p| p.0);
        out
    }
    /// Whether `a` can reach `b`'s territory: a land border or a shipping lane.
    pub fn reachable(&self, a: CountryId, b: CountryId) -> bool {
        !self.land_neighbours(a, b).is_empty()
            || lane_capacity(&self.world, a, b) > 0
            || self.sea_assault_ready(a, b)
    }
    /// Warships and a port across a short sea from a coast of `b`.
    fn sea_assault_ready(&self, a: CountryId, b: CountryId) -> bool {
        let w = &self.world;
        let ships = w.countries[a.0 as usize].army.equipment[Good::Warships];
        let reach = landing_reach(ships);
        ships > 0
            && w.provinces
                .iter()
                .filter(|p| p.owner == a && p.ports > 0)
                .any(|port| {
                    w.provinces
                        .iter()
                        .any(|p| p.owner == b && within_reach_of(port, p, reach))
                })
    }
    /// Conquered provinces with no link back to their holder's original land: no
    /// chain of the holder's provinces over land borders or short sea crossings
    /// from its ports. Earth only, where the catalogue records each original owner.
    pub fn cut_off_provinces(&self) -> Vec<ProvinceId> {
        let w = &self.world;
        let catalog = &crate::geography::earth_catalog().provinces;
        // Original owners come from the Earth catalogue, so only a world built
        // from it has them; a small fixture marked as Earth does not.
        if w.map != MapKind::Earth || catalog.len() != w.provinces.len() {
            return Vec::new();
        }
        let original = |i: usize| catalog.get(i).map(|c| c.owner);
        let held: Vec<usize> = (0..w.provinces.len())
            .filter(|i| original(*i).is_some_and(|o| o != w.provinces[*i].owner.0))
            .collect();
        if held.is_empty() {
            return Vec::new();
        }
        let adjacency = self.adjacency();
        let mut reached: Vec<bool> = (0..w.provinces.len())
            .map(|i| original(i) == Some(w.provinces[i].owner.0))
            .collect();
        let mut queue: std::collections::VecDeque<usize> =
            (0..w.provinces.len()).filter(|i| reached[*i]).collect();
        while let Some(i) = queue.pop_front() {
            let from = &w.provinces[i];
            let link = |j: usize,
                        reached: &mut Vec<bool>,
                        queue: &mut std::collections::VecDeque<usize>| {
                if !reached[j] && w.provinces[j].owner == from.owner {
                    reached[j] = true;
                    queue.push_back(j);
                }
            };
            for q in &adjacency[i] {
                link(q.0 as usize, &mut reached, &mut queue);
            }
            if from.ports > 0 {
                for &j in &held {
                    if within_sea_reach(from, &w.provinces[j]) {
                        link(j, &mut reached, &mut queue);
                    }
                }
            }
        }
        held.into_iter()
            .filter(|i| !reached[*i])
            .map(|i| ProvinceId(i as u16))
            .collect()
    }
    /// Cut-off conquests go back to their original owner once the cargo already
    /// under way has landed; until then they trade no more, like a siege.
    pub(crate) fn return_cut_off(&mut self) {
        let cut = self.cut_off_provinces();
        self.world.cut_off.clone_from(&cut);
        let catalog = &crate::geography::earth_catalog().provinces;
        for p in cut {
            let holder = self.world.provinces[p.0 as usize].owner;
            let original = CountryId(catalog[p.0 as usize].owner);
            if self.world.assign_owner(p, original).is_err() {
                continue;
            }
            let w = &mut self.world;
            w.cut_off.retain(|q| *q != p);
            w.countries[holder.0 as usize]
                .army
                .stationed
                .retain(|(q, _)| *q != p);
            let text = format!(
                "{} is cut off from {} and returns to {}",
                w.provinces[p.0 as usize].name,
                w.countries[holder.0 as usize].name,
                w.countries[original.0 as usize].name
            );
            news(w, text);
        }
    }
    /// Strength `a` can bring against `b`: all of it over land, overseas only what
    /// its lanes supply (two divisions per tonne of daily capacity).
    /// Whether an AI government turns down peace: the player gets none from an
    /// enemy that is clearly winning, and AI wars wear down after 180 days.
    pub fn peace_refused(&self, actor: CountryId, target: CountryId) -> bool {
        let w = &self.world;
        let Some(index) = war_between(w, actor, target) else {
            return false;
        };
        let winning =
            self.front_strength(target, actor) > self.front_strength(actor, target) * 13 / 10;
        winning && (actor == w.player() || w.day - w.wars[index].started < 180)
    }
    /// Why this government would invade the player, if it would. Friends never
    /// do; sworn enemies always may; anyone else needs a reason and a fair fight.
    pub fn invasion_motive(&self, me: CountryId, player: CountryId) -> Option<InvasionMotive> {
        let w = &self.world;
        let c = &w.countries[me.0 as usize];
        let rel = relation(w, me, player);
        if c.policy.allies.contains(&player)
            || c.policy.agreements.contains(&player)
            || rel >= FRIEND_RELATION
        {
            return None;
        }
        if rel <= WAR_RELATION {
            return Some(InvasionMotive::SwornEnemy);
        }
        if c.army.divisions > potential_army(w, player).saturating_mul(INTEREST_ARMY_MULTIPLE) {
            return None;
        }
        if disputed(w, me, player) {
            return Some(InvasionMotive::DisputedBorder);
        }
        let target = &w.countries[player.0 as usize];
        (target.treasury >= WEALTH_TARGET_TREASURY
            && target.army.divisions.saturating_mul(2) < manpower(w, player))
        .then_some(InvasionMotive::Wealth)
    }
    fn can_invade(&self, me: CountryId, player: CountryId) -> bool {
        !in_truce(&self.world, me, player)
            && !self
                .world
                .wars
                .iter()
                .any(|x| x.attacker == player || x.defender == player)
            && (!self.land_neighbours(me, player).is_empty() || self.sea_assault_ready(me, player))
            && self.front_strength(me, player) * 10 > self.defence(player, me) * 9
    }
    /// The day comes: invade if the reason and the odds still hold, else stand down.
    pub(crate) fn resolve_invasion_warning(&mut self) {
        let Some(warning) = self.world.invasion_warning else {
            return;
        };
        if self.world.day < warning.strikes {
            return;
        }
        self.world.invasion_warning = None;
        let player = self.world.player();
        if self.invasion_motive(warning.attacker, player).is_some()
            && self.can_invade(warning.attacker, player)
        {
            let _ = self.diplomacy(warning.attacker, player, Act::DeclareWar);
        } else {
            let text = format!(
                "{} calls off its invasion of {}",
                self.world.countries[warning.attacker.0 as usize].name,
                self.world.countries[player.0 as usize].name
            );
            news(&mut self.world, text);
        }
    }
    pub fn front_strength(&self, a: CountryId, b: CountryId) -> u64 {
        let s = strength_in(&self.world, a, false)
            * skill(&self.world, a, crate::progress::NationalSkill::Attack)
            / 1_000;
        if !self.land_neighbours(a, b).is_empty() || !self.land_neighbours(b, a).is_empty() {
            s
        } else {
            // Warships escort convoys: each lifts the supply limit by five divisions.
            let escorts =
                u64::from(self.world.countries[a.0 as usize].army.equipment[Good::Warships]);
            s.min((u64::from(lane_capacity(&self.world, a, b)) * 2 + escorts * 5) * 1_000)
        }
    }
    fn defence(&self, defender: CountryId, attacker: CountryId) -> u64 {
        let w = &self.world;
        let mut s = strength_in(w, defender, true) * 5 / 4
            * skill(w, defender, crate::progress::NationalSkill::Defence)
            / 1_000;
        for ally in &w.countries[defender.0 as usize].policy.allies {
            if *ally != attacker {
                s += strength(w, *ally) / 2;
            }
        }
        s
    }

    pub(crate) fn diplomacy(
        &mut self,
        actor: CountryId,
        target: CountryId,
        act: Act,
    ) -> Result<(), String> {
        let n = self.world.countries.len();
        if actor.0 as usize >= n || target.0 as usize >= n || actor == target {
            return Err("Choose another country".into());
        }
        let w = &mut self.world;
        let rel = relation(w, actor, target);
        let ai = w.countries[target.0 as usize].ai;
        let name = w.countries[target.0 as usize].name.clone();
        let me = w.countries[actor.0 as usize].name.clone();
        let both =
            |w: &mut World, f: &dyn Fn(&mut Policy, CountryId), a: CountryId, b: CountryId| {
                f(&mut w.countries[a.0 as usize].policy, b);
                f(&mut w.countries[b.0 as usize].policy, a);
            };
        let add = |p: &mut Vec<CountryId>, c: CountryId| {
            if !p.contains(&c) {
                p.push(c);
                p.sort_by_key(|c| c.0);
            }
        };
        match act {
            Act::Agreement(true) => {
                if at_war(w, actor, target)
                    || w.countries[actor.0 as usize]
                        .policy
                        .embargo
                        .contains(&target)
                {
                    return Err("Lift sanctions and make peace first".into());
                }
                if ai && rel < 10 {
                    return Err(format!(
                        "{name} wants relations of at least +10 (now {rel:+})"
                    ));
                }
                both(w, &|p, c| add(&mut p.agreements, c), actor, target);
                adjust(w, actor, target, 10);
                news(w, format!("{me} and {name} sign a trade agreement"));
            }
            Act::Agreement(false) => {
                both(w, &|p, c| p.agreements.retain(|x| *x != c), actor, target);
                adjust(w, actor, target, -10);
            }
            Act::Alliance(true) => {
                if at_war(w, actor, target) {
                    return Err("Make peace first".into());
                }
                if ai && rel < 50 {
                    return Err(format!(
                        "{name} wants relations of at least +50 (now {rel:+})"
                    ));
                }
                both(w, &|p, c| add(&mut p.allies, c), actor, target);
                adjust(w, actor, target, 10);
                news(w, format!("{me} and {name} form a defensive alliance"));
            }
            Act::Alliance(false) => {
                both(w, &|p, c| p.allies.retain(|x| *x != c), actor, target);
                adjust(w, actor, target, -20);
            }
            Act::Embargo(on) => {
                let p = &mut w.countries[actor.0 as usize].policy;
                if on {
                    add(&mut p.embargo, target);
                    both(w, &|p, c| p.agreements.retain(|x| *x != c), actor, target);
                    adjust(w, actor, target, -30);
                    news(w, format!("{me} places sanctions on {name}"));
                } else {
                    p.embargo.retain(|x| *x != target);
                    adjust(w, actor, target, 5);
                }
            }
            Act::Aid(amount) => {
                if !(100..=1_000_000).contains(&amount) {
                    return Err("Aid is $5.0M to $50.00B".into());
                }
                if w.countries[actor.0 as usize].treasury < amount {
                    return Err("Not enough in the treasury".into());
                }
                w.countries[actor.0 as usize].treasury -= amount;
                w.countries[target.0 as usize].treasury += amount;
                adjust(w, actor, target, (amount / 250).clamp(1, 25) as i32);
            }
            Act::DeclareWar => {
                if at_war(w, actor, target) {
                    return Err("Already at war".into());
                }
                if w.countries[actor.0 as usize]
                    .policy
                    .allies
                    .contains(&target)
                {
                    return Err("Leave the alliance first".into());
                }
                if !self.reachable(actor, target) {
                    return Err(format!(
                        "{name} is out of reach: no land border and no shipping lane"
                    ));
                }
                // Defensive allies that can reach the attacker join the war.
                let joiners: Vec<CountryId> = self.world.countries[target.0 as usize]
                    .policy
                    .allies
                    .iter()
                    .copied()
                    .filter(|ally| {
                        let w = &self.world;
                        *ally != actor
                            && w.countries[ally.0 as usize].ai
                            && w.provinces.iter().any(|p| p.owner == *ally)
                            && !at_war(w, *ally, actor)
                            && !in_truce(w, *ally, actor)
                            && self.reachable(*ally, actor)
                    })
                    .collect();
                let w = &mut self.world;
                both(w, &|p, c| p.agreements.retain(|x| *x != c), actor, target);
                adjust(w, actor, target, -80);
                for ally in w.countries[target.0 as usize].policy.allies.clone() {
                    adjust(w, actor, ally, -20);
                }
                let day = w.day;
                w.wars.push(War {
                    attacker: actor,
                    defender: target,
                    started: day,
                    taken: vec![],
                    attacker_losses: 0,
                    defender_losses: 0,
                    siege: None,
                    battles: Vec::new(),
                    cooldowns: Vec::new(),
                    last_stands: Vec::new(),
                });
                news(w, format!("{me} declares war on {name}"));
                for ally in joiners {
                    adjust(w, ally, actor, -80);
                    w.wars.push(War {
                        attacker: ally,
                        defender: actor,
                        started: day,
                        taken: vec![],
                        attacker_losses: 0,
                        defender_losses: 0,
                        siege: None,
                        battles: Vec::new(),
                        cooldowns: Vec::new(),
                        last_stands: Vec::new(),
                    });
                    let text = format!(
                        "{} joins the war against {me}, honouring its alliance with {name}",
                        w.countries[ally.0 as usize].name
                    );
                    news(w, text);
                }
            }
            Act::Peace => {
                let index = war_between(w, actor, target).ok_or("Not at war")?;
                if ai && self.peace_refused(actor, target) {
                    return Err(format!("{name} refuses peace while it is winning"));
                }
                let w = &mut self.world;
                w.wars.remove(index);
                adjust(w, actor, target, 20);
                let day = w.day;
                w.truces.retain(|(_, _, until)| *until > day);
                w.truces.push((actor, target, day + TRUCE_DAYS));
                news(w, format!("{me} and {name} make peace"));
            }
        }
        Ok(())
    }

    pub(crate) fn recruit(&mut self, actor: CountryId, divisions: i16) -> Result<(), String> {
        let w = &mut self.world;
        let ci = actor.0 as usize;
        if ci >= w.countries.len() || divisions == 0 {
            return Err("Unknown country".into());
        }
        if uses_arsenal(w, actor) {
            return Err("Buy weapons instead: they join your arsenal when they arrive".into());
        }
        if divisions < 0 {
            let army = &mut w.countries[ci].army;
            army.divisions = army
                .divisions
                .saturating_sub(divisions.unsigned_abs().into());
            army.trim_stationed();
            return Ok(());
        }
        // One rule for every country: armies are raised with money, rifles and
        // ammunition, not capped by head-count. The player's arsenal never was,
        // so a population cap on AI governments alone left them unable to
        // answer a rich player.
        let count = u32::from(divisions.unsigned_abs());
        let cost = DIVISION_COST
            * Money::from(count)
            * Money::from(
                1_000
                    - 50 * w.countries[ci]
                        .progress
                        .of(crate::progress::NationalSkill::Mobilisation),
            )
            / 1_000;
        if w.countries[ci].treasury < cost {
            return Err(format!(
                "Requires {} in the treasury",
                crate::calibration::usd(cost)
            ));
        }
        let need = division_materials_for(w.map == MapKind::Earth).map(|q| q * count);
        // Rifles and ammunition are bought at world prices (stockpile first).
        let materials: Money = Good::ALL
            .iter()
            .map(|g| Money::from(need[*g]) * w.market.prices[*g])
            .sum();
        if Good::ALL
            .iter()
            .any(|g| army_available(w, actor, *g) < need[*g])
        {
            let list: Vec<String> = Good::ALL
                .iter()
                .filter(|g| need[**g] > 0)
                .map(|g| {
                    format!(
                        "{} {}",
                        crate::calibration::item_count(u64::from(need[*g])),
                        g.name().to_lowercase()
                    )
                })
                .collect();
            return Err(format!("Requires {} in its warehouses", list.join(" and ")));
        }
        if w.countries[ci].treasury < cost + materials {
            return Err(format!(
                "Requires {} in the treasury",
                crate::calibration::usd((cost + materials) as i64)
            ));
        }
        let issued = supply(w, actor, need);
        debug_assert_eq!(issued, need);
        let c = &mut w.countries[ci];
        c.treasury -= cost;
        c.household_cash += cost;
        let old = u64::from(c.army.divisions);
        c.army.readiness = ((old * u64::from(c.army.readiness) + u64::from(count) * u64::from(PPM))
            / (old + u64::from(count))) as u32;
        c.army.divisions += count;
        Ok(())
    }

    /// Moves weapons the state has received into the player's arsenal, and sets the
    /// battle strength they add up to. Old saves get three rifles per division back.
    fn muster_arsenal(&mut self) {
        let me = self.world.player();
        if !uses_arsenal(&self.world, me) {
            return;
        }
        let w = &mut self.world;
        let ci = me.0 as usize;
        let army = &mut w.countries[ci].army;
        if !army.arsenal {
            army.arsenal = true;
            army.equipment[Good::InfantryWeapons] += army.divisions * RIFLES_PER_UNIT;
        }
        if let Some(f) = &mut w.local_freight {
            let houses: Vec<ProvinceId> = f
                .warehouses()
                .iter()
                .filter(|h| h.owner == me)
                .map(|h| h.province)
                .collect();
            for p in houses {
                let house = f.warehouse_mut(p).expect("listed");
                for g in arsenal_goods() {
                    let arrived = house.reserve[g];
                    if arrived > 0 {
                        house.reserve[g] = 0;
                        w.countries[ci].army.equipment[g] += arrived;
                        w.ledger.consumed[g] += u64::from(arrived);
                    }
                }
            }
        }
        let bonus = w.countries[ci]
            .progress
            .bonus(crate::progress::NationalSkill::Mobilisation);
        let army = &mut w.countries[ci].army;
        let armed = arsenal_goods().any(|g| army.equipment[g] > 0);
        let rifles = u64::from(army.equipment[Good::InfantryWeapons]);
        army.divisions = ((rifles * u64::from(bonus) / 1_000 / u64::from(RIFLES_PER_UNIT)) as u32)
            .max(u32::from(armed));
        army.readiness = PPM;
        army.stationed.clear();
    }
    /// Daily soldiers' pay; divisions the treasury cannot pay go home.
    pub(crate) fn army_upkeep(&mut self) {
        self.muster_arsenal();
        let arsenal = self.world.map == MapKind::Earth;
        let me = self.world.player();
        for c in &mut self.world.countries {
            if arsenal && c.id == me {
                continue;
            }
            let pay = Money::from(c.army.divisions) * DIVISION_PAY;
            if pay == 0 {
                continue;
            }
            if c.treasury < pay {
                c.army.divisions = (c.treasury / DIVISION_PAY) as u32;
                c.army.trim_stationed();
            }
            let pay = Money::from(c.army.divisions) * DIVISION_PAY;
            c.treasury -= pay;
            c.household_cash += pay;
            c.report.military = pay;
        }
    }
    /// Monthly. Prototype maps: a tool per four divisions keeps equipment ready.
    /// Earth: ammunition (one per two divisions) and diesel (one per four) keep
    /// divisions supplied, and the treasury buys the heavy equipment the army
    /// wants (see [`EQUIPMENT`]) from the country's own warehouses at world
    /// prices, paying its firms. What is missing becomes an order for industry.
    pub(crate) fn army_maintenance(&mut self) {
        let earth = self.world.map == MapKind::Earth;
        for ci in 0..self.world.countries.len() {
            let divisions = self.world.countries[ci].army.divisions;
            let id = CountryId(ci as u16);
            if divisions == 0 || uses_arsenal(&self.world, id) {
                continue;
            }
            let need = if earth {
                PerGood::with(&[
                    (Good::Ammunition, divisions.div_ceil(2)),
                    (Good::Diesel, divisions.div_ceil(4)),
                ])
            } else {
                PerGood::with(&[(Good::Tools, divisions.div_ceil(4))])
            };
            let issued = supply(&mut self.world, id, need);
            // Full supplies raise readiness a tenth a month and none lowers it a
            // tenth; a partial delivery moves it part way, half holding it steady.
            let total = |q: &Inventory| Good::ALL.iter().map(|g| u64::from(q[*g])).sum::<u64>();
            let share = total(&issued) * 200_000 / total(&need).max(1);
            let army = &mut self.world.countries[ci].army;
            army.readiness = (i64::from(army.readiness) + share as i64 - 100_000)
                .clamp(200_000, i64::from(PPM)) as u32;
            if earth {
                self.procure(id);
            }
            // An AI government keeps next month's upkeep, and at war three war
            // ticks of supplies, on hand: what its own firms do not hold it
            // imports into its stockpile, as it does heavy equipment.
            if earth && self.world.countries[ci].ai {
                let mut upkeep = need;
                if self
                    .world
                    .wars
                    .iter()
                    .any(|x| x.attacker == id || x.defender == id)
                {
                    let ticks = (30 / WAR_TICK.max(1)) as u32;
                    let war = war_supplies(divisions);
                    for g in Good::ALL {
                        upkeep[g] += war[g] * ticks;
                    }
                }
                self.stock_abroad(id, upkeep);
            }
        }
    }
    /// The heavy equipment `c`'s army still wants.
    pub fn equipment_wanted(w: &World, c: CountryId) -> PerGood<u32> {
        let army = &w.countries[c.0 as usize].army;
        let mut out = PerGood::default();
        if uses_arsenal(w, c) {
            return out;
        }
        for (g, per_ten, _) in EQUIPMENT {
            out[g] = (army.divisions * per_ten)
                .div_ceil(10)
                .saturating_sub(army.equipment[g]);
        }
        // At war with a country it shares no land border with, a coastal state
        // wants a fleet that can carry a landing across open water.
        if overseas_war(w, c) && w.provinces.iter().any(|p| p.owner == c && p.ports > 0) {
            out[Good::Warships] = out[Good::Warships]
                .max(LANDING_FLEET.saturating_sub(army.equipment[Good::Warships]));
        }
        out
    }
    /// This month's equipment orders: what the army wants, most strength per
    /// crown first, as far as the procurement budget reaches. On Earth the budget is a
    /// sixtieth of the treasury a month, about 1% of a rich state's income a year,
    /// like real equipment budgets: a large army re-arms over years instead of
    /// spending its treasury, and its country's money, on one month's imports.
    pub fn equipment_order(w: &World, c: CountryId) -> PerGood<u32> {
        let mut wanted = Self::equipment_wanted(w, c);
        if w.map != MapKind::Earth {
            return wanted;
        }
        // At war the state replaces losses about five times faster.
        let months = if w.wars.iter().any(|x| x.attacker == c || x.defender == c) {
            PROCUREMENT_MONTHS / 5
        } else {
            PROCUREMENT_MONTHS
        };
        let treasury = w.countries[c.0 as usize].treasury.max(0);
        let mut budget = treasury / months;
        // A coastal state with no navy saves for its first warship over a few
        // months, rather than never affording one from a thin monthly slice.
        // Without it, no landing can ever cross even a short strait.
        let navy = wanted[Good::Warships] > 0
            && w.countries[c.0 as usize].army.equipment[Good::Warships] == 0
            && w.provinces.iter().any(|p| p.owner == c && p.ports > 0);
        // At war overseas it puts up to half its treasury toward that ship: a
        // poor state otherwise never reached its enemy's island, and a Last
        // Stand's final battle never came.
        let first_warship = navy
            && (treasury / FIRST_WARSHIP_MONTHS >= w.market.prices[Good::Warships]
                || (overseas_war(w, c) && treasury / 2 >= w.market.prices[Good::Warships]));
        // The budget goes first to what adds most strength per crown, so one
        // overpriced type (trucks once cost seven tanks) cannot take it all.
        let mut order = EQUIPMENT;
        order.sort_by_key(|(g, _, weight)| {
            (
                std::cmp::Reverse(*weight * 1_000_000 / w.market.prices[*g].max(1) as u64),
                g.index(),
            )
        });
        for (g, _, _) in order {
            if g == Good::Warships && first_warship {
                wanted[g] = 1;
                continue;
            }
            let price = w.market.prices[g].max(1);
            let units = Money::from(wanted[g]).min(budget / price);
            budget -= units * price;
            wanted[g] = units as u32;
        }
        wanted
    }
    /// Puts `c`'s first warship to sea: one waiting in its stockpile joins the
    /// navy, otherwise one is bought abroad into a port as soon as the treasury
    /// pays for it. False when it has no port, so troops are all it can raise.
    fn launch_fleet(&mut self, c: CountryId) -> bool {
        let g = Good::Warships;
        let w = &mut self.world;
        let ports: Vec<ProvinceId> = w
            .provinces
            .iter()
            .filter(|p| p.owner == c && p.ports > 0 && !w.besieged(p.id))
            .map(|p| p.id)
            .collect();
        if ports.is_empty() || !w.provincial_campaign() {
            return false;
        }
        if let Some(f) = &mut w.local_freight {
            for p in &ports {
                if let Some(house) = f.warehouse_mut(*p)
                    && house.owner == c
                    && house.reserve[g] > 0
                {
                    house.reserve[g] -= 1;
                    w.countries[c.0 as usize].army.equipment[g] += 1;
                    w.ledger.consumed[g] += 1;
                    return true;
                }
            }
        }
        let sailing = ports.iter().any(|p| w.province_incoming(*p, g) > 0);
        if !sailing && w.countries[c.0 as usize].treasury >= w.market.prices[g] {
            let port = ports[0];
            let _ = self.command(Command::Purchase {
                actor: c,
                province: port,
                good: g,
                amount: 1,
                stockpile: true,
            });
        }
        true
    }
    /// Orders abroad the rifles and ammunition `divisions` more divisions need,
    /// beyond what its warehouses hold, as far as half its treasury pays.
    fn arm_abroad(&mut self, c: CountryId, divisions: u32) {
        if divisions == 0 {
            return;
        }
        let need = division_materials_for(self.world.map == MapKind::Earth).map(|q| q * divisions);
        self.stock_abroad(c, need);
    }
    /// Orders abroad, into its main port's state stockpile, what `need` asks
    /// beyond what its warehouses hold and what is already sailing, as far as
    /// half its treasury pays. Sellers are paid the world price like any export.
    fn stock_abroad(&mut self, c: CountryId, need: Inventory) {
        if !self.world.provincial_campaign() {
            return;
        }
        let Some(port) = self
            .world
            .provinces
            .iter()
            .filter(|p| p.owner == c && !self.world.besieged(p.id))
            .max_by_key(|p| (p.ports, std::cmp::Reverse(p.id.0)))
            .map(|p| p.id)
        else {
            return;
        };
        let mut budget = self.world.countries[c.0 as usize].treasury.max(0) / 2;
        for good in Good::ALL {
            if need[good] == 0 {
                continue;
            }
            let held = need[good].saturating_sub(army_available(&self.world, c, good));
            let incoming = self
                .world
                .province_incoming(port, good)
                .min(u64::from(u32::MAX)) as u32;
            self.order_for_army(c, port, good, held.saturating_sub(incoming), &mut budget);
        }
    }
    /// Buys what is spare abroad now and books the rest of `short` as a standing
    /// import order into `port`'s state stockpile, so what nobody holds yet
    /// counts as world demand and its price can rise until works make it. What
    /// is already on order counts, so monthly reviews never stack orders, and
    /// the whole order must fit in `budget`, which it uses up.
    fn order_for_army(
        &mut self,
        c: CountryId,
        port: ProvinceId,
        good: Good,
        short: u32,
        budget: &mut Money,
    ) {
        let open: u32 = self
            .world
            .import_orders
            .iter()
            .filter(|o| o.actor == c && o.province == port && o.good == good && o.stockpile)
            .map(|o| o.remaining)
            .sum();
        let price = self.world.market.prices[good].max(1);
        let amount = short
            .saturating_sub(open)
            .min((*budget / price).clamp(0, Money::from(crate::lanes::IMPORT_ORDER_MAX)) as u32);
        if amount > 0 && self.order_import(c, port, good, amount, true).is_ok() {
            *budget -= Money::from(amount) * price;
        }
    }
    fn procure(&mut self, c: CountryId) {
        let wanted = Self::equipment_order(&self.world, c);
        let mut abroad: Vec<(Good, u32)> = Vec::new();
        let w = &mut self.world;
        let ci = c.0 as usize;
        for g in Good::ALL {
            let mut want = wanted[g];
            if want == 0 {
                continue;
            }
            // Equipment the state already bought abroad waits in its own
            // stockpile, paid for: it joins the army first, at no further cost.
            if let Some(f) = &mut w.local_freight {
                let houses: Vec<ProvinceId> = f
                    .warehouses()
                    .iter()
                    .filter(|h| h.owner == c && h.reserve[g] > 0)
                    .map(|h| h.province)
                    .collect();
                for p in houses {
                    let house = f.warehouse_mut(p).expect("listed");
                    let take = house.reserve[g].min(want);
                    house.reserve[g] -= take;
                    w.countries[ci].army.equipment[g] += take;
                    w.ledger.consumed[g] += u64::from(take);
                    want -= take;
                    if want == 0 {
                        break;
                    }
                }
            }
            if want == 0 {
                continue;
            }
            let price = w.market.prices[g];
            let afford =
                (w.countries[ci].treasury / price.max(1)).clamp(0, i64::from(u32::MAX)) as u32;
            want = want.min(afford);
            let mut bought = 0;
            if let Some(f) = &mut w.local_freight {
                let houses: Vec<ProvinceId> = f
                    .warehouses()
                    .iter()
                    .filter(|h| h.owner == c && h.stock[g] > 0)
                    .map(|h| h.province)
                    .collect();
                for p in houses {
                    let house = f.warehouse_mut(p).expect("listed");
                    let take = house.stock[g].min(want - bought);
                    house.stock[g] -= take;
                    bought += take;
                    if bought == want {
                        break;
                    }
                }
            } else {
                let take = w.countries[ci].stock[g].min(want);
                w.countries[ci].stock[g] -= take;
                bought = take;
            }
            if want > bought {
                abroad.push((g, want - bought));
            }
            if bought == 0 {
                continue;
            }
            let paid = Money::from(bought) * price;
            let country = &mut w.countries[ci];
            country.treasury -= paid;
            country.industry_cash += paid;
            country.report.military += paid;
            country.army.equipment[g] += bought;
            w.ledger.consumed[g] += u64::from(bought);
        }
        // What its own firms do not hold, the state buys abroad at world prices,
        // into its stockpile at a port, for the next month's procurement to take.
        // A country without shipyards could otherwise never field a warship.
        if !self.world.provincial_campaign() || abroad.is_empty() {
            return;
        }
        let Some(port) = self
            .world
            .provinces
            .iter()
            .filter(|p| p.owner == c && !self.world.besieged(p.id))
            .max_by_key(|p| (p.ports, std::cmp::Reverse(p.id.0)))
            .map(|p| p.id)
        else {
            return;
        };
        // `abroad` was already cut to the procurement budget; this month's
        // review may order up to it, less what is already sailing or owed.
        let mut budget = Money::MAX;
        for (good, amount) in abroad {
            let incoming = self
                .world
                .province_incoming(port, good)
                .min(u64::from(u32::MAX)) as u32;
            self.order_for_army(c, port, good, amount.saturating_sub(incoming), &mut budget);
        }
    }

    /// Every ten days each war is fought: losses on both sides, and a province
    /// changes hands when one side is clearly stronger.
    /// Whether a base at `base` supports fighting in `province`.
    fn base_reaches(&self, base: ProvinceId, province: ProvinceId) -> bool {
        let w = &self.world;
        let (from, to) = (
            &w.provinces[base.0 as usize],
            &w.provinces[province.0 as usize],
        );
        base == province
            || self.adjacency()[base.0 as usize].contains(&province)
            || (from.ports > 0 && to.coastal)
    }
    /// Why `actor` cannot attack `province` today, if anything stops it.
    pub fn attack_route(&self, actor: CountryId, province: ProvinceId) -> Result<(), String> {
        let w = &self.world;
        let p = w
            .provinces
            .get(province.0 as usize)
            .ok_or("Unknown province")?;
        let enemy = p.owner;
        if enemy == actor {
            return Err("This province is already yours".into());
        }
        let index = war_between(w, actor, enemy).ok_or("Declare war first")?;
        let war = &w.wars[index];
        if war.battles.iter().any(|b| b.province == province) {
            return Err("A battle is already under way there".into());
        }
        if let Some((_, until)) = war
            .cooldowns
            .iter()
            .find(|(q, u)| *q == province && *u > w.day)
        {
            return Err(format!(
                "Regrouping: {} days until another assault",
                until - w.day
            ));
        }
        if w.countries[actor.0 as usize].army.divisions == 0 {
            return Err("Buy weapons first".into());
        }
        if let Some((_, until)) = war
            .last_stands
            .iter()
            .find(|(c, u)| *c == enemy && *u > w.day)
        {
            return Err(format!(
                "Last Stand: {} days until the final battle",
                until - w.day
            ));
        }
        if !self.within_reach(actor, province) {
            return Err(
                "Out of reach: no bordering province, and no port of yours across a short sea with warships for a landing"
                    .into(),
            );
        }
        Ok(())
    }
    /// Whether `actor` can reach `province` at all: a bordering province of its own,
    /// or one of its ports across a short sea with warships for a landing.
    pub fn within_reach(&self, actor: CountryId, province: ProvinceId) -> bool {
        let w = &self.world;
        let p = &w.provinces[province.0 as usize];
        let land = self.adjacency()[province.0 as usize]
            .iter()
            .any(|q| w.provinces[q.0 as usize].owner == actor);
        // A landing crosses from one of your ports: a short strait with one
        // warship, further with a fleet (see [`landing_reach`]).
        let ships = w.countries[actor.0 as usize].army.equipment[Good::Warships];
        let reach = landing_reach(ships);
        land || (ships > 0
            && w.provinces
                .iter()
                .any(|q| q.owner == actor && q.ports > 0 && within_reach_of(q, p, reach)))
    }
    /// Whether an attack on `province` would have to come ashore from the sea.
    pub fn is_landing(&self, actor: CountryId, province: ProvinceId) -> bool {
        !self.adjacency()[province.0 as usize]
            .iter()
            .any(|q| self.world.provinces[q.0 as usize].owner == actor)
    }
    /// Enemy provinces `actor` could attack today, in province order.
    pub fn attack_targets(&self, actor: CountryId) -> Vec<ProvinceId> {
        self.world
            .provinces
            .iter()
            .filter(|p| p.owner != actor && self.attack_route(actor, p.id).is_ok())
            .map(|p| p.id)
            .collect()
    }
    fn begin_last_stand(&mut self, index: usize, country: CountryId) {
        let w = &mut self.world;
        if w.wars[index].last_stands.iter().any(|(c, _)| *c == country) {
            return;
        }
        let until = w.day + LAST_STAND_DAYS;
        w.wars[index].last_stands.push((country, until));
        w.wars[index].battles.retain(|b| b.defender != country);
        let name = w.countries[country.0 as usize].name.clone();
        news(
            w,
            format!("{name} makes its Last Stand: {LAST_STAND_DAYS} days until the final battle"),
        );
    }
    pub(crate) fn launch_attack(
        &mut self,
        actor: CountryId,
        province: ProvinceId,
    ) -> Result<(), String> {
        // A country fights for one province at a time, across all its wars,
        // except that a leader may overrun a country whose capital has fallen.
        let w = &self.world;
        let broken = |c: CountryId| {
            !w.countries[actor.0 as usize].ai
                && w.countries[c.0 as usize].army.capital_fell.is_some()
        };
        let collapsing = w
            .provinces
            .get(province.0 as usize)
            .is_some_and(|p| broken(p.owner));
        if let Some(b) = w
            .wars
            .iter()
            .flat_map(|x| x.battles.iter())
            .find(|b| b.attacker == actor && !collapsing && !broken(b.defender))
        {
            return Err(format!(
                "You are already attacking {}. Finish that battle first.",
                self.world.provinces[b.province.0 as usize].name
            ));
        }
        self.attack_route(actor, province)?;
        let enemy = self.world.provinces[province.0 as usize].owner;
        let index = war_between(&self.world, actor, enemy).ok_or("Declare war first")?;
        let holdings = self
            .world
            .provinces
            .iter()
            .filter(|p| p.owner == enemy)
            .count();
        if holdings == 1
            && !self.world.wars[index]
                .last_stands
                .iter()
                .any(|(c, _)| *c == enemy)
        {
            self.begin_last_stand(index, enemy);
            return Ok(());
        }
        let w = &mut self.world;
        let day = w.day;
        w.wars[index].battles.push(Battle {
            province,
            attacker: actor,
            defender: enemy,
            started: day,
            attacker_ground: 0,
            defender_ground: 0,
            last: None,
            strikes: Vec::new(),
            clicks: Vec::new(),
        });
        let text = format!(
            "{} attacks {}",
            w.countries[actor.0 as usize].name, w.provinces[province.0 as usize].name
        );
        news(w, text);
        Ok(())
    }
    pub(crate) fn station(
        &mut self,
        actor: CountryId,
        province: ProvinceId,
        change: i32,
    ) -> Result<(), String> {
        let w = &mut self.world;
        let p = w
            .provinces
            .get(province.0 as usize)
            .ok_or("Unknown province")?;
        if p.owner != actor || p.military_bases == 0 {
            return Err("Build a military base here first".into());
        }
        let army = &mut w
            .countries
            .get_mut(actor.0 as usize)
            .ok_or("Unknown country")?
            .army;
        let reserve = army.divisions.saturating_sub(army.stationed_total());
        let here = army.stationed.iter().position(|(q, _)| *q == province);
        if change > 0 {
            let moved = change.unsigned_abs();
            if moved > reserve {
                return Err(format!("Only {reserve} divisions are in reserve"));
            }
            match here {
                Some(i) => army.stationed[i].1 += moved,
                None => army.stationed.push((province, moved)),
            }
        } else if let Some(i) = here {
            let moved = change.unsigned_abs().min(army.stationed[i].1);
            army.stationed[i].1 -= moved;
            army.stationed.retain(|(_, n)| *n > 0);
        }
        Ok(())
    }
    /// Divisions fighting for `side` in `province` today: the reserve spread over
    /// every battle, plus garrisons of the bases that reach it.
    fn engaged_divisions(&self, side: CountryId, province: ProvinceId) -> u32 {
        let (reserve, bases, _) = self.engaged_parts(side, province);
        reserve + bases
    }
    /// (share of the general reserve, troops from bases in range, battles the
    /// reserve is split across) for `side` in the battle at `province`.
    fn engaged_parts(&self, side: CountryId, province: ProvinceId) -> (u32, u32, u32) {
        let w = &self.world;
        let army = &w.countries[side.0 as usize].army;
        let battles: Vec<ProvinceId> = w
            .wars
            .iter()
            .flat_map(|x| x.battles.iter())
            .filter(|b| b.attacker == side || b.defender == side)
            .map(|b| b.province)
            .collect();
        let reserve = army.divisions.saturating_sub(army.stationed_total());
        let share = reserve / (battles.len().max(1) as u32);
        let mut from_bases = 0;
        for (base, troops) in &army.stationed {
            if self.base_reaches(*base, province) {
                let sharing = battles
                    .iter()
                    .filter(|b| self.base_reaches(*base, **b))
                    .count();
                from_bases += troops / (sharing.max(1) as u32);
            }
        }
        (share, from_bases, battles.len() as u32)
    }
    /// Whether `side` fights at `province` with supply: it holds the province or
    /// has a military base in range. Without, damage falls to [`OFF_BASE_SUPPLY`].
    fn supplied(&self, side: CountryId, province: ProvinceId) -> bool {
        let w = &self.world;
        w.provinces[province.0 as usize].owner == side
            || w.provinces.iter().any(|p| {
                p.owner == side && p.military_bases > 0 && self.base_reaches(p.id, province)
            })
    }
    /// What sets one side's damage in a battle, so the war room can explain it.
    /// Read-only: the battle itself uses the same rules in `battle_damage`.
    pub fn damage_factors(&self, side: CountryId, b: &Battle) -> DamageFactors {
        let army = &self.world.countries[side.0 as usize].army;
        let (reserve, from_bases, battles) = self.engaged_parts(side, b.province);
        DamageFactors {
            divisions: army.divisions,
            battles,
            reserve,
            from_bases,
            defending: side == b.defender,
            supplied: self.supplied(side, b.province),
            capital_fell: army.capital_fell.is_some(),
        }
    }
    /// Effective damage: force in this battle × equipment × supply × command.
    fn battle_damage(&self, side: CountryId, enemy: CountryId, b: &Battle) -> u64 {
        let w = &self.world;
        let army = &w.countries[side.0 as usize].army;
        if army.divisions == 0 {
            return 0;
        }
        let national = if side == b.attacker {
            self.front_strength(side, enemy)
        } else {
            self.defence(side, enemy)
        };
        let mut damage = national * u64::from(self.engaged_divisions(side, b.province))
            / u64::from(army.divisions);
        if !self.supplied(side, b.province) {
            damage = damage * OFF_BASE_SUPPLY / 1_000;
        }
        if army.capital_fell.is_some() {
            damage = damage * CAPITAL_LOST_DAMAGE / 1_000;
        }
        damage
    }
    /// One side's attacks for the day. Misses (15%), hits (70% to 130%) and
    /// criticals (10%, 250%) average out to `base`, from a repeatable draw.
    fn roll_strikes(&self, b: &Battle, attacking: bool, base: u64, day: u64) -> (u64, Vec<Strike>) {
        let side = if attacking { b.attacker } else { b.defender };
        let force = forces(&self.world, side, !attacking);
        let weight: u64 = force.iter().map(|(_, _, w)| *w).sum();
        if base == 0 || weight == 0 {
            return (0, Vec::new());
        }
        let mut total = 0;
        let mut strikes = Vec::new();
        for (kind, (weapon, units, share)) in force.into_iter().enumerate() {
            if units == 0 {
                continue;
            }
            let salvos = units.min(SALVOS_PER_WEAPON);
            let each = (u128::from(base) * u128::from(share) / u128::from(weight)) as u64 / salvos;
            for salvo in 0..salvos {
                let seed = u64::from(b.province.0) * 2 + u64::from(attacking);
                let roll = mix(day, seed, (kind as u64) << 8 | salvo) % 1_000;
                let (result, damage) = match roll {
                    0..150 => (StrikeResult::Miss, 0),
                    150..250 => (StrikeResult::Critical, each * 5 / 2),
                    _ => (
                        StrikeResult::Hit,
                        each * (70 + (roll - 250) * 60 / 750) / 100,
                    ),
                };
                total += damage;
                strikes.push(Strike {
                    attacker: attacking,
                    weapon,
                    damage,
                    result,
                    manual: false,
                });
            }
        }
        (total, strikes)
    }
    /// A side's attacks: the AI always fights; the player's army fights only by
    /// the day's clicks and any auto-fight budget.
    fn side_strikes(
        &mut self,
        b: &Battle,
        attacking: bool,
        base: u64,
        day: u64,
    ) -> (u64, Vec<Strike>) {
        let side = if attacking { b.attacker } else { b.defender };
        if side != self.world.player() {
            return self.roll_strikes(b, attacking, base, day);
        }
        let mut strikes = b.clicks.clone();
        let mut total: u64 = strikes.iter().map(|s| s.damage).sum();
        let auto = self.world.countries[side.0 as usize].army.auto_fight;
        if let Some(auto) = auto.filter(|a| a.active(day)) {
            let permille = u64::from(auto.permille);
            let need =
                ((FULL_DAY_CLICKS / CLICKS_PER_AMMO as u64) * permille / 1_000).max(1) as u32;
            let issued = supply(
                &mut self.world,
                side,
                PerGood::with(&[(Good::Ammunition, need)]),
            )[Good::Ammunition];
            let budget = base * permille / 1_000 * u64::from(issued) / u64::from(need);
            let (dealt, fired) = self.roll_strikes(b, attacking, budget, day);
            total += dealt;
            strikes.extend(fired);
        } else if auto.is_some() {
            self.world.countries[side.0 as usize].army.auto_fight = None;
        }
        (total, strikes)
    }
    /// One click: one attack with the weapon in the player's hand.
    pub(crate) fn click_strike(
        &mut self,
        actor: CountryId,
        province: ProvinceId,
        weapon: Good,
    ) -> Result<(), String> {
        let (punch, wears_after) =
            click_weapon(weapon).ok_or_else(|| format!("{} cannot be fired", weapon.name()))?;
        if self.world.countries[actor.0 as usize].army.equipment[weapon] == 0 {
            return Err(format!("You have no {} left", weapon.name().to_lowercase()));
        }
        let day = self.world.day;
        let found = self.world.wars.iter().enumerate().find_map(|(w, war)| {
            war.battles
                .iter()
                .position(|b| {
                    b.province == province && (b.attacker == actor || b.defender == actor)
                })
                .map(|b| (w, b))
        });
        let (war, index) = found.ok_or("No battle of yours is being fought there")?;
        let b = self.world.wars[war].battles[index].clone();
        if b.clicks.len() >= MAX_CLICKS_PER_ROUND {
            return Err("Your weapons are reloading until tomorrow's round".into());
        }
        let attacking = b.attacker == actor;
        let enemy = if attacking { b.defender } else { b.attacker };
        let base = self.battle_damage(actor, enemy, &b);
        if base == 0 {
            return Err("You have no weapons to fight with".into());
        }
        if weapon == Good::AirDefenceSystems && attacking {
            return Err("Air defence only fights when you are defending".into());
        }
        if b.clicks.len().is_multiple_of(CLICKS_PER_AMMO) {
            let issued = supply(
                &mut self.world,
                actor,
                PerGood::with(&[(Good::Ammunition, 1)]),
            )[Good::Ammunition];
            if issued == 0 {
                return Err("Out of ammunition. Buy more in Markets.".into());
            }
        }
        let shot = b.clicks.len() as u64;
        let seed = u64::from(province.0) * 2 + 1;
        let each = base * punch / 100 / FULL_DAY_CLICKS;
        let roll = mix(day, seed, shot + 2_000) % 1_000;
        let (result, damage) = match roll {
            0..150 => (StrikeResult::Miss, 0),
            150..250 => (StrikeResult::Critical, each * 5 / 2),
            _ => (
                StrikeResult::Hit,
                each * (70 + (roll - 250) * 60 / 750) / 100,
            ),
        };
        if wears_after > 0 {
            let army = &mut self.world.countries[actor.0 as usize].army;
            army.click_wear[weapon] += 1;
            if army.click_wear[weapon] >= wears_after {
                army.click_wear[weapon] = 0;
                army.equipment[weapon] -= 1;
            }
        }
        self.world.wars[war].battles[index].clicks.push(Strike {
            attacker: attacking,
            weapon,
            damage,
            result,
            manual: true,
        });
        Ok(())
    }
    /// Sets how many days, and how hard, the player's army fights unattended.
    pub(crate) fn set_auto_fight(
        &mut self,
        actor: CountryId,
        days: u16,
        permille: u16,
    ) -> Result<(), String> {
        if permille > 1_000 {
            return Err("Choose a power up to full".into());
        }
        let until = if days == AUTO_FIGHT_FOREVER {
            u64::MAX
        } else {
            self.world.day + u64::from(days)
        };
        let army = &mut self
            .world
            .countries
            .get_mut(actor.0 as usize)
            .ok_or("Unknown country")?
            .army;
        army.auto_fight = (days > 0 && permille > 0).then_some(AutoFight { until, permille });
        Ok(())
    }
    /// A clear gap decides how fast ground falls; large armies add intensity.
    fn ground_for(winner: u64, loser: u64) -> u16 {
        let gap = (winner.saturating_mul(2) / loser.max(1)).clamp(2, 12) / 2;
        let intensity = u64::from(winner >= 20_000) + u64::from(winner >= 100_000);
        (gap + intensity).min(MAX_GROUND_PER_ROUND) as u16
    }
    /// A capital is fixed at first war; losing it cripples a country until it is
    /// retaken or a new seat is established.
    fn update_capitals(&mut self, side: CountryId) {
        let day = self.world.day;
        let w = &mut self.world;
        let ci = side.0 as usize;
        let largest = |w: &World| {
            w.settlements
                .iter()
                .filter(|s| !s.rural && w.provinces[s.province.0 as usize].owner == side)
                .max_by_key(|s| (s.population, std::cmp::Reverse(s.province.0)))
                .map(|s| s.province)
                .or_else(|| w.provinces.iter().find(|p| p.owner == side).map(|p| p.id))
        };
        if w.countries[ci].army.capital.is_none() {
            w.countries[ci].army.capital = largest(w);
        }
        let Some(capital) = w.countries[ci].army.capital else {
            return;
        };
        if w.provinces[capital.0 as usize].owner == side {
            w.countries[ci].army.capital_fell = None;
        } else {
            match w.countries[ci].army.capital_fell {
                None => w.countries[ci].army.capital_fell = Some(day),
                Some(fell) if day >= fell + CAPITAL_MOVE_DAYS => {
                    w.countries[ci].army.capital = largest(w);
                    w.countries[ci].army.capital_fell = None;
                }
                Some(_) => {}
            }
        }
    }
    /// An AI government whose capital this war's enemy has held for
    /// [`SURRENDER_DAYS`] hands over every province it still holds. Its provinces
    /// are besieged meanwhile, so cargo still under way lands and they change
    /// hands over the following days. Once the loser is gone and its wars have
    /// ended, returns how many of them sat before `index` (see [`Self::end_wars`]).
    fn surrender(&mut self, index: usize, loser: CountryId) -> Option<usize> {
        let w = &self.world;
        let holder = w.surrendering(loser)?;
        let war = &w.wars[index];
        if !((war.attacker, war.defender) == (loser, holder)
            || (war.attacker, war.defender) == (holder, loser))
        {
            return None;
        }
        let provinces: Vec<ProvinceId> = w
            .provinces
            .iter()
            .filter(|p| p.owner == loser)
            .map(|p| p.id)
            .collect();
        let mut kept = 0;
        for province in &provinces {
            if self.world.assign_owner(*province, holder).is_err() {
                kept += 1;
                continue;
            }
            self.award_capture(holder, *province);
            let w = &mut self.world;
            w.countries[loser.0 as usize]
                .army
                .stationed
                .retain(|(p, _)| p != province);
            w.wars[index].taken.push((*province, loser));
        }
        if kept > 0 {
            return None;
        }
        let w = &mut self.world;
        let text = format!(
            "{} surrenders to {}",
            w.countries[loser.0 as usize].name, w.countries[holder.0 as usize].name
        );
        news(w, text);
        Some(self.end_wars(loser, index))
    }
    /// Ends every war `loser` is in and returns how many sat before `index`, so
    /// the daily loop moves back by that much and skips no other war.
    fn end_wars(&mut self, loser: CountryId, index: usize) -> usize {
        let before = self.world.wars[..index]
            .iter()
            .filter(|x| x.attacker == loser || x.defender == loser)
            .count();
        self.world
            .wars
            .retain(|x| x.attacker != loser && x.defender != loser);
        before
    }
    /// Outside war a seat of government is never "fallen": a country at war with
    /// nobody whose capital fell, or is no longer its own (lost or returned in
    /// peace), has no capital until its next war fixes one from its largest town.
    fn settle_capitals(&mut self) {
        for ci in 0..self.world.countries.len() {
            let c = CountryId(ci as u16);
            let army = &self.world.countries[ci].army;
            let stale = army.capital_fell.is_some()
                || army.capital.is_some_and(|p| {
                    self.world
                        .provinces
                        .get(p.0 as usize)
                        .is_none_or(|q| q.owner != c)
                });
            if stale
                && !self
                    .world
                    .wars
                    .iter()
                    .any(|x| x.attacker == c || x.defender == c)
            {
                let army = &mut self.world.countries[ci].army;
                army.capital = None;
                army.capital_fell = None;
            }
        }
    }
    /// AI generals open battles every few days, as their armies allow.
    fn ai_orders(&mut self, index: usize) {
        if !self.world.day.is_multiple_of(5) {
            return;
        }
        let (a, d) = (
            self.world.wars[index].attacker,
            self.world.wars[index].defender,
        );
        for (me, enemy) in [(a, d), (d, a)] {
            if !self.world.countries[me.0 as usize].ai {
                continue;
            }
            let war = &self.world.wars[index];
            let open = war.battles.iter().filter(|b| b.attacker == me).count() as u32;
            let divisions = self.world.countries[me.0 as usize].army.divisions;
            if divisions == 0 || open >= 1 {
                continue;
            }
            let retakes: Vec<ProvinceId> = war
                .taken
                .iter()
                .filter(|(_, from)| *from == me)
                .map(|(p, _)| *p)
                .collect();
            let mut targets: Vec<ProvinceId> = self
                .attack_targets(me)
                .into_iter()
                .filter(|p| self.world.provinces[p.0 as usize].owner == enemy)
                .collect();
            // A Last Stand ends in its final battle: once the enemy's has run
            // out, this side fights it whatever the odds. Swahilia otherwise
            // waited out a year-long Last Stand and then stayed home once the
            // player had armed.
            let final_battle = war
                .last_stands
                .iter()
                .any(|(c, until)| *c == enemy && *until <= self.world.day);
            if final_battle {
                // Every reachable province of the enemy is the front.
            } else if me == d {
                // A defender retakes its own land first. Once it holds it all,
                // one that clearly outguns the aggressor carries the war to it,
                // across the sea too, instead of waiting forever.
                let counter = self.front_strength(me, enemy) * 10 > self.defence(enemy, me) * 15;
                if !counter || targets.iter().any(|p| retakes.contains(p)) {
                    targets.retain(|p| retakes.contains(p));
                }
            } else if self.front_strength(me, enemy) * 10 <= self.defence(enemy, me) * 9 {
                continue;
            }
            if targets.is_empty() {
                continue;
            }
            let pick = mix(self.world.day, u64::from(me.0), index as u64) as usize % targets.len();
            let _ = self.launch_attack(me, targets[pick]);
        }
    }
    /// Every ten days armies draw supplies, wear out gear and take casualties.
    fn war_logistics(&mut self, index: usize) {
        let (a, d) = (
            self.world.wars[index].attacker,
            self.world.wars[index].defender,
        );
        let day = self.world.day;
        // Fighting uses ammunition and fuel, bought from real stock; an army
        // short of them loses readiness. Heavy equipment wears out in combat.
        for side in [a, d] {
            let divisions = self.world.countries[side.0 as usize].army.divisions;
            let arsenal = uses_arsenal(&self.world, side);
            // An arsenal is only used up by fighting: clicks, or a live auto-fight
            // order in a battle of this war. An expired order, or one with no
            // battle to fight, wears nothing.
            let fighting = self.world.wars[index]
                .battles
                .iter()
                .any(|b| b.attacker == side || b.defender == side);
            let idle = arsenal
                && !(fighting
                    && self.world.countries[side.0 as usize]
                        .army
                        .auto_fight
                        .is_some_and(|a| a.active(day)));
            if divisions == 0 || idle {
                continue;
            }
            let need = if arsenal {
                PerGood::default()
            } else {
                war_supplies(divisions)
            };
            let issued = supply(&mut self.world, side, need);
            let army = &mut self.world.countries[side.0 as usize].army;
            if issued != need {
                // Readiness falls by up to a twentieth, in proportion to the shortfall.
                let total = |q: &Inventory| Good::ALL.iter().map(|g| u64::from(q[*g])).sum::<u64>();
                let missing = total(&need).saturating_sub(total(&issued));
                let fall = 50_000 * missing / total(&need).max(1);
                army.readiness = army.readiness.saturating_sub(fall as u32).max(200_000);
            }
            // Fractions of a unit are lost on a stable draw, so small fleets
            // wear out at the same expected rate as large ones.
            for (k, g) in arsenal_goods().enumerate() {
                if g == Good::InfantryWeapons && !arsenal {
                    continue;
                }
                // Fighting at part power wears weapons in proportion.
                let effort = if arsenal {
                    army.auto_fight
                        .filter(|a| a.active(day))
                        .map_or(1_000, |a| u64::from(a.permille))
                } else {
                    1_000
                };
                let worn = u64::from(army.equipment[g]) * u64::from(COMBAT_WEAR) * effort / 1_000;
                let draw = mix(day, u64::from(side.0), k as u64) % u64::from(PPM);
                let lost = worn / u64::from(PPM) + u64::from(draw < worn % u64::from(PPM));
                army.equipment[g] -= lost as u32;
            }
        }
        if self.world.wars[index].battles.is_empty() {
            return;
        }
        let att = self.front_strength(a, d);
        let def = self.defence(d, a);
        let loss = |s: u64| (s / 30_000).max(u64::from(s > 0)) as u32;
        // Intelligence (scouting, warning, deception) spares a side's divisions.
        let spared = |c: CountryId, n: u32| {
            (u64::from(n) * skill(&self.world, c, crate::progress::NationalSkill::Intelligence)
                / 1_000) as u32
        };
        // Enemies never destroy an arsenal; it only wears out through use.
        let lost = |c: CountryId, n: u32| {
            if uses_arsenal(&self.world, c) {
                0
            } else {
                spared(c, n)
            }
        };
        let (la, ld) = (lost(a, loss(def)), lost(d, loss(att)));
        let w = &mut self.world;
        // Equipment is lost in proportion to the divisions that use it.
        let lose = |army: &mut Army, lost: u32| {
            let before = army.divisions.max(1);
            for (g, _, _) in EQUIPMENT {
                let units = army.equipment[g];
                army.equipment[g] = units
                    - (u64::from(units) * u64::from(lost.min(before)) / u64::from(before)) as u32;
            }
            army.divisions = army.divisions.saturating_sub(lost);
            army.trim_stationed();
        };
        lose(&mut w.countries[a.0 as usize].army, la);
        lose(&mut w.countries[d.0 as usize].army, ld);
        w.wars[index].attacker_losses += la;
        w.wars[index].defender_losses += ld;
    }
    /// Transfers a won province. Outstanding cargo holds it under siege; the
    /// battle stays at the goal and tries again tomorrow. Returns true once taken.
    fn capture(
        &mut self,
        index: usize,
        province: ProvinceId,
        winner: CountryId,
        loser: CountryId,
    ) -> bool {
        // A won battle that cannot transfer yet stays at its goal, which is
        // what besieges the province ([`World::besieged`]); nothing is stored.
        if self.world.assign_owner(province, winner).is_err() {
            return false;
        }
        self.award_capture(winner, province);
        let w = &mut self.world;
        w.countries[loser.0 as usize]
            .army
            .stationed
            .retain(|(p, _)| *p != province);
        w.wars[index].taken.push((province, loser));
        let text = format!(
            "{} takes {} from {}",
            w.countries[winner.0 as usize].name,
            w.provinces[province.0 as usize].name,
            w.countries[loser.0 as usize].name
        );
        news(w, text);
        true
    }
    /// One combat round for every provincial battle, each game day.
    pub(crate) fn fight(&mut self) {
        self.settle_capitals();
        let mut index = 0;
        while index < self.world.wars.len() {
            let (a, d) = (
                self.world.wars[index].attacker,
                self.world.wars[index].defender,
            );
            self.update_capitals(a);
            self.update_capitals(d);
            if let Some(before) = self
                .surrender(index, a)
                .or_else(|| self.surrender(index, d))
            {
                index -= before;
                continue;
            }
            let day = self.world.day;
            self.world.wars[index]
                .cooldowns
                .retain(|(_, until)| *until > day);
            if day.is_multiple_of(WAR_TICK) {
                self.war_logistics(index);
            }
            self.ai_orders(index);
            // A war with only one province left on a side gives it a Last Stand.
            let mut eliminated = None;
            let mut b = 0;
            while b < self.world.wars[index].battles.len() {
                let battle = self.world.wars[index].battles[b].clone();
                if self.world.provinces[battle.province.0 as usize].owner != battle.defender {
                    self.world.wars[index].battles.remove(b);
                    continue;
                }
                // An assault the attacker can no longer reach is called off, including
                // ones begun before reach was enforced.
                if !self.within_reach(battle.attacker, battle.province) {
                    let w = &mut self.world;
                    w.wars[index].battles.remove(b);
                    let text = format!(
                        "{} calls off the assault on {}: out of reach",
                        w.countries[battle.attacker.0 as usize].name,
                        w.provinces[battle.province.0 as usize].name
                    );
                    news(w, text);
                    continue;
                }
                let at_goal = battle.attacker_ground >= GROUND_GOAL;
                let mut attacker_damage =
                    self.battle_damage(battle.attacker, battle.defender, &battle);
                let mut defender_damage =
                    self.battle_damage(battle.defender, battle.attacker, &battle);
                // The player's battles are fought attack by attack.
                let mut strikes = Vec::new();
                let player = self.world.player();
                if battle.attacker == player || battle.defender == player {
                    let (a, mut fired) = self.side_strikes(&battle, true, attacker_damage, day);
                    let (d, answered) = self.side_strikes(&battle, false, defender_damage, day);
                    fired.extend(answered);
                    (attacker_damage, defender_damage, strikes) = (a, d, fired);
                }
                let attacker_won = attacker_damage
                    .cmp(&defender_damage)
                    .is_ne()
                    .then_some(attacker_damage > defender_damage);
                let ground = match attacker_won {
                    Some(true) => Self::ground_for(attacker_damage, defender_damage),
                    Some(false) => Self::ground_for(defender_damage, attacker_damage),
                    None => 0,
                };
                {
                    let state = &mut self.world.wars[index].battles[b];
                    if !at_goal {
                        match attacker_won {
                            Some(true) => {
                                state.attacker_ground =
                                    (state.attacker_ground + ground).min(GROUND_GOAL);
                            }
                            Some(false) => {
                                state.defender_ground =
                                    (state.defender_ground + ground).min(GROUND_GOAL);
                            }
                            None => {}
                        }
                    }
                    state.last = Some(Round {
                        day,
                        attacker_damage,
                        defender_damage,
                        ground: if at_goal { 0 } else { ground },
                        attacker_won,
                    });
                    state.strikes = strikes;
                    state.clicks.clear();
                }
                let state = self.world.wars[index].battles[b].clone();
                if state.attacker_ground >= GROUND_GOAL {
                    if !self.capture(index, state.province, state.attacker, state.defender) {
                        b += 1;
                        continue;
                    }
                    self.world.wars[index].battles.remove(b);
                    let left = self
                        .world
                        .provinces
                        .iter()
                        .filter(|p| p.owner == state.defender)
                        .count();
                    if left == 0 {
                        eliminated = Some((state.defender, state.attacker));
                        break;
                    }
                    if left == 1 {
                        self.begin_last_stand(index, state.defender);
                    }
                    continue;
                }
                if state.defender_ground >= GROUND_GOAL {
                    let w = &mut self.world;
                    w.wars[index].battles.remove(b);
                    w.wars[index]
                        .cooldowns
                        .push((state.province, day + REPEL_COOLDOWN_DAYS));
                    let text = format!(
                        "{} repels {} at {}",
                        w.countries[state.defender.0 as usize].name,
                        w.countries[state.attacker.0 as usize].name,
                        w.provinces[state.province.0 as usize].name
                    );
                    news(w, text);
                    continue;
                }
                b += 1;
            }
            if let Some((loser, winner)) = eliminated {
                let w = &mut self.world;
                let text = format!(
                    "{} is conquered by {}",
                    w.countries[loser.0 as usize].name, w.countries[winner.0 as usize].name
                );
                news(w, text);
                index -= self.end_wars(loser, index);
                continue;
            }
            index += 1;
        }
    }

    /// Monthly drift of relations from agreements, trade, tariffs, sanctions and war.
    pub(crate) fn relations_month(&mut self) {
        let n = self.world.countries.len();
        if self.world.relations.len() != n * n {
            self.world.relations = vec![0; n * n];
        }
        let taken = conquests(&self.world);
        let reach = self.reach_table(false);
        for a in 0..n {
            for b in a + 1..n {
                let (ia, ib) = (CountryId(a as u16), CountryId(b as u16));
                let w = &self.world;
                let (pa, pb) = (&w.countries[a].policy, &w.countries[b].policy);
                let r = relation(w, ia, ib);
                let mut delta = -r.signum();
                if pa.agreements.contains(&ib) {
                    delta += 2;
                }
                if pa.allies.contains(&ib) {
                    delta += 2;
                }
                let lane = lane_capacity(w, ia, ib) > 0;
                if lane && may_trade(w, ia, ib) {
                    delta += 1;
                    for (p, other) in [(pa, ib), (pb, ia)] {
                        if !p.agreements.contains(&other) {
                            delta -= i32::from(p.tariff) / 150;
                        }
                    }
                }
                if pa.embargo.contains(&ib) || pb.embargo.contains(&ia) {
                    delta -= 3;
                }
                if at_war(w, ia, ib) {
                    delta -= 5;
                } else if rivals(w, ia, ib) && !in_truce(w, ia, ib) {
                    delta -= FRICTION;
                }
                // Governments a conqueror can reach grow wary of it: a point a
                // month for every three provinces it has taken, up to five.
                for (x, y) in [(a, b), (b, a)] {
                    if w.countries[x].ai && taken[y] >= COALITION_CONQUESTS && reach[y * n + x] {
                        delta -= (taken[y] / COALITION_CONQUESTS).min(5) as i32;
                    }
                }
                adjust(&mut self.world, ia, ib, delta);
            }
        }
    }

    /// Weekly decisions of AI governments about armies, war and peace and diplomacy.
    pub(crate) fn geopolitics_ai(&mut self) {
        let n = self.world.countries.len();
        let reach = self.reach_table(true);
        // Coalitions form among the conqueror's actual neighbours: over land or
        // a short sea crossing, not every trading partner.
        self.form_coalitions(&self.reach_table(false));
        for ci in 0..n {
            let me = CountryId(ci as u16);
            let c = &self.world.countries[ci];
            if !c.ai || !self.world.provinces.iter().any(|p| p.owner == me) {
                continue;
            }
            let posture =
                u32::from(crate::development::profile(&c.name).map_or(1, |p| p.military.min(3)));
            let wars: Vec<usize> = (0..self.world.wars.len())
                .filter(|i| {
                    self.world.wars[*i].attacker == me || self.world.wars[*i].defender == me
                })
                .collect();
            let population = self.world.population(me);
            // A standing army from its people and posture, plus what its savings
            // can keep paid, or half the strongest army that can reach it,
            // whichever is larger. Its allies are expected to cover the rest.
            let base = population * (posture + 1) / 1_500;
            let treasury = self.world.countries[ci].treasury.max(0);
            let wealth =
                (treasury / (DIVISION_PAY * WEALTH_RESERVE_DAYS)).min(Money::from(u32::MAX)) as u32;
            let threat = self.threat_to(me, &reach);
            let threatened = (threat * THREAT_SHARE / 100 / 1_000).min(u64::from(u32::MAX)) as u32;
            let mut target = base.saturating_add(wealth).max(threatened);
            if !wars.is_empty() {
                target *= 2;
                // At war it aims to outnumber its strongest enemy by a fifth.
                let strongest = wars
                    .iter()
                    .map(|i| {
                        let x = &self.world.wars[*i];
                        let enemy = if x.attacker == me {
                            x.defender
                        } else {
                            x.attacker
                        };
                        self.world.countries[enemy.0 as usize].army.divisions
                    })
                    .max()
                    .unwrap_or(0);
                target = target.max(strongest * 6 / 5);
            }
            let wanted = target;
            self.world.countries[ci].army.target = wanted;
            let c = &self.world.countries[ci];
            let pay = Money::from(c.army.divisions + 1) * DIVISION_PAY;
            // Daily pay it can carry: two fifths of today's taxes, plus its
            // savings spread over [`WEALTH_RESERVE_DAYS`].
            let afford = c.report.tax.max(1) * 2 / 5 + treasury / WEALTH_RESERVE_DAYS;
            let menaced = threatened > c.army.divisions;
            // At war with only enemies across the sea and no warship to land
            // with, more troops reach no one: the treasury goes to a ship first.
            // Swahilia otherwise spent every Crown on divisions and never sailed
            // for Zanzibar when its Last Stand ran out.
            let stranded = !wars.is_empty()
                && c.army.equipment[Good::Warships] == 0
                && wars.iter().all(|i| {
                    let x = &self.world.wars[*i];
                    let enemy = if x.attacker == me {
                        x.defender
                    } else {
                        x.attacker
                    };
                    let pair = if me.0 < enemy.0 {
                        (me, enemy)
                    } else {
                        (enemy, me)
                    };
                    !self.world.land_borders.contains(&pair)
                });
            let waiting = stranded && self.launch_fleet(me);
            let c = &self.world.countries[ci];
            if waiting {
                // Its first warship comes before more troops.
            } else if c.army.divisions < wanted
                && c.treasury > 2_500
                && (pay <= afford || !wars.is_empty())
            {
                // At war an army is rebuilt in proportion to what it lacks, fastest
                // when its own provinces are under attack. Each batch still needs
                // real money, people, rifles and ammunition; a batch it cannot pay
                // for is halved until one fits.
                let gap = wanted - c.army.divisions;
                let invaded = wars
                    .iter()
                    .any(|i| self.world.wars[*i].battles.iter().any(|b| b.defender == me));
                // In peace it builds up over about three months, twice as fast
                // when a stronger army can reach it.
                let mut batch = if wars.is_empty() && menaced {
                    (gap / 6).clamp(2, MAX_WAR_BATCH)
                } else if wars.is_empty() {
                    (gap / 12).clamp(1, MAX_WAR_BATCH / 2)
                } else if invaded {
                    (gap / 4).clamp(2, MAX_WAR_BATCH)
                } else {
                    (gap / 8).clamp(2, MAX_WAR_BATCH)
                };
                // At war, rifles and ammunition its own firms do not hold for
                // the next batches are bought abroad into its stockpile.
                if !wars.is_empty() {
                    self.arm_abroad(me, gap.min(MAX_WAR_BATCH * 4));
                }
                while batch > 0 && self.recruit(me, batch as i16).is_err() {
                    batch /= 2;
                }
            } else if wars.is_empty()
                && c.army.divisions > 0
                && (c.army.divisions > wanted || pay > afford * 3 / 2)
            {
                let _ = self.recruit(me, -1);
            }
            // Seek peace from losing or long wars against other AI countries, and
            // as an attacker once its war aims are met; the player must ask (and
            // may be refused). Each war's length before weariness is a stable draw
            // between eight and twenty months.
            for i in wars.iter().rev() {
                let war = &self.world.wars[*i];
                let enemy = if war.attacker == me {
                    war.defender
                } else {
                    war.attacker
                };
                let ours = self.front_strength(me, enemy);
                let theirs = self.front_strength(enemy, me);
                let age = self.world.day - war.started;
                let weary = 240
                    + mix(
                        war.started,
                        u64::from(war.attacker.0),
                        u64::from(war.defender.0),
                    ) % 360;
                let gained = war.taken.iter().filter(|(_, from)| *from == enemy).count();
                let content = war.attacker == me && gained >= WAR_AIM && age >= WAR_MIN_DAYS;
                if self.world.countries[enemy.0 as usize].ai
                    && (ours * 3 < theirs * 2 || age > weary || content)
                {
                    let _ = self.diplomacy(me, enemy, Act::Peace);
                }
            }
            if !wars.is_empty() || self.world.day < 90 {
                continue;
            }
            // Wars between AI governments: a rival whose relations have fallen to
            // [`WAR_RELATION`], across a land border, that this government judges
            // it can match. Declarations are staggered by a stable weekly draw and
            // capped worldwide, so conflicts start and end around the globe rather
            // than all at once.
            let active = self
                .world
                .wars
                .iter()
                .filter(|x| {
                    self.world.countries[x.attacker.0 as usize].ai
                        && self.world.countries[x.defender.0 as usize].ai
                })
                .count();
            if posture >= 1 && active < war_cap(n) {
                let day = self.world.day;
                let mine = strength(&self.world, me);
                let victim = (0..n).map(|j| CountryId(j as u16)).find(|other| {
                    *other != me
                        && mix(day, u64::from(me.0), u64::from(other.0)).is_multiple_of(4)
                        && relation(&self.world, me, *other) <= WAR_RELATION
                        && rivals(&self.world, me, *other)
                        && !in_truce(&self.world, me, *other)
                        && !self.land_neighbours(me, *other).is_empty()
                        && mine * 10 > self.defence(*other, me) * 9
                });
                if let Some(victim) = victim {
                    let _ = self.diplomacy(me, victim, Act::DeclareWar);
                    continue;
                }
            }
            // Enemies and governments with an interest in the player mass first:
            // one attacker at a time, after a grace period, with public notice.
            let player = self.world.player();
            if me != player
                && posture >= 1
                && self.world.day >= INVASION_GRACE_DAYS
                && self.world.invasion_warning.is_none()
                && mix(self.world.day, u64::from(me.0), 11).is_multiple_of(52)
                && self.invasion_motive(me, player).is_some()
                && self.can_invade(me, player)
            {
                let strikes = self.world.day + INVASION_WARNING_DAYS;
                self.world.invasion_warning = Some(InvasionWarning {
                    attacker: me,
                    strikes,
                });
                let text = format!(
                    "{} is massing against {}",
                    self.world.countries[ci].name, self.world.countries[player.0 as usize].name
                );
                news(&mut self.world, text);
                continue;
            }
            // Friendly AI pairs formalise trade and, when close, defence.
            for j in 0..n {
                let other = CountryId(j as u16);
                if other == me || !self.world.countries[j].ai {
                    continue;
                }
                let r = relation(&self.world, me, other);
                let policy = &self.world.countries[ci].policy;
                if r >= 30 && !policy.agreements.contains(&other) {
                    let _ = self.diplomacy(me, other, Act::Agreement(true));
                } else if r >= 70 && !policy.allies.contains(&other) {
                    let _ = self.diplomacy(me, other, Act::Alliance(true));
                }
            }
        }
    }
}

#[cfg(test)]
mod ground_tests {
    use super::*;
    #[test]
    fn a_round_never_earns_more_than_four_ground() {
        for (winner, loser) in [
            (1, 1),
            (9, 1),
            (500_000, 1),
            (500_000, 490_000),
            (20_000, 0),
        ] {
            let ground = Simulation::ground_for(winner, loser);
            assert!((1..=4).contains(&ground), "{winner} v {loser}: {ground}");
        }
    }
}
