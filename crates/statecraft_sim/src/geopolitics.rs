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

/// Skills foreign companies bring with them, in ppm.
pub const KNOW_HOW: u32 = 100_000;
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
/// Strength heavy equipment adds, in the units of [`strength`].
pub fn equipment_strength(w: &World, c: CountryId, defending: bool) -> u64 {
    let army = &w.countries[c.0 as usize].army;
    let mut crews = u64::from(army.divisions) * 2;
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
/// Months of treasury the Earth equipment budget spreads over (see
/// [`Simulation::equipment_order`]).
pub const PROCUREMENT_MONTHS: Money = 60;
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
/// Equipment each side wears out per war tick, in ppm of each type in service.
pub const COMBAT_WEAR: u32 = 40_000;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Army {
    pub divisions: u32,
    /// Equipment readiness in ppm; falls without monthly supplies.
    pub readiness: u32,
    /// Heavy equipment in service, bought from the country's warehouses.
    #[serde(default)]
    pub equipment: PerGood<u32>,
}
impl Default for Army {
    fn default() -> Self {
        Self {
            divisions: 0,
            readiness: PPM,
            equipment: PerGood::default(),
        }
    }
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
    /// A province about to fall: no new cargo moves to or from it, so its
    /// outstanding deliveries clear and it can change hands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub siege: Option<ProvinceId>,
}
impl World {
    pub fn besieged(&self, province: ProvinceId) -> bool {
        self.wars.iter().any(|w| w.siege == Some(province))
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
        .map(|r| r.capacity)
        .sum()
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

impl Simulation {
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
        !self.land_neighbours(a, b).is_empty() || lane_capacity(&self.world, a, b) > 0
    }
    /// Strength `a` can bring against `b`: all of it over land, overseas only what
    /// its lanes supply (two divisions per tonne of daily capacity).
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
                });
                news(w, format!("{me} declares war on {name}"));
            }
            Act::Peace => {
                let index = war_between(w, actor, target).ok_or("Not at war")?;
                if ai {
                    let theirs = self.front_strength(target, actor);
                    let ours = self.front_strength(actor, target);
                    let w = &self.world;
                    let age = w.day - w.wars[index].started;
                    if theirs > ours * 13 / 10 && age < 180 {
                        return Err(format!("{name} refuses peace while it is winning"));
                    }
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
        if divisions < 0 {
            let army = &mut w.countries[ci].army;
            army.divisions = army
                .divisions
                .saturating_sub(divisions.unsigned_abs().into());
            return Ok(());
        }
        let count = u32::from(divisions.unsigned_abs());
        if w.countries[ci].army.divisions + count > manpower(w, actor) {
            return Err(format!(
                "Manpower allows {} divisions (one per {MANPOWER} residents)",
                manpower(w, actor)
            ));
        }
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
                        crate::calibration::tonnes(u64::from(need[*g])),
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

    /// Daily soldiers' pay; divisions the treasury cannot pay go home.
    pub(crate) fn army_upkeep(&mut self) {
        for c in &mut self.world.countries {
            let pay = Money::from(c.army.divisions) * DIVISION_PAY;
            if pay == 0 {
                continue;
            }
            if c.treasury < pay {
                c.army.divisions = (c.treasury / DIVISION_PAY) as u32;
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
            if divisions == 0 {
                continue;
            }
            let id = CountryId(ci as u16);
            let need = if earth {
                PerGood::with(&[
                    (Good::Ammunition, divisions.div_ceil(2)),
                    (Good::Diesel, divisions.div_ceil(4)),
                ])
            } else {
                PerGood::with(&[(Good::Tools, divisions.div_ceil(4))])
            };
            let ok = supply(&mut self.world, id, need) == need;
            let army = &mut self.world.countries[ci].army;
            army.readiness = if ok {
                (army.readiness + 100_000).min(PPM)
            } else {
                army.readiness.saturating_sub(100_000).max(200_000)
            };
            if earth {
                self.procure(id);
            }
        }
    }
    /// The heavy equipment `c`'s army still wants.
    pub fn equipment_wanted(w: &World, c: CountryId) -> PerGood<u32> {
        let army = &w.countries[c.0 as usize].army;
        let mut out = PerGood::default();
        for (g, per_ten, _) in EQUIPMENT {
            out[g] = (army.divisions * per_ten)
                .div_ceil(10)
                .saturating_sub(army.equipment[g]);
        }
        out
    }
    /// This month's equipment orders: what the army wants, in [`EQUIPMENT`]
    /// order, as far as the procurement budget reaches. On Earth the budget is a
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
        let mut budget = w.countries[c.0 as usize].treasury.max(0) / months;
        for (g, _, _) in EQUIPMENT {
            let price = w.market.prices[g].max(1);
            let units = Money::from(wanted[g]).min(budget / price);
            budget -= units * price;
            wanted[g] = units as u32;
        }
        wanted
    }
    fn procure(&mut self, c: CountryId) {
        let wanted = Self::equipment_order(&self.world, c);
        let w = &mut self.world;
        let ci = c.0 as usize;
        for g in Good::ALL {
            let mut want = wanted[g];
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
    }

    /// Every ten days each war is fought: losses on both sides, and a province
    /// changes hands when one side is clearly stronger.
    pub(crate) fn fight(&mut self) {
        let mut index = 0;
        while index < self.world.wars.len() {
            let (a, d) = (
                self.world.wars[index].attacker,
                self.world.wars[index].defender,
            );
            let day = self.world.day;
            // Fighting uses ammunition and fuel, bought from real stock; an army
            // short of them loses readiness. Heavy equipment wears out in combat.
            for side in [a, d] {
                let divisions = self.world.countries[side.0 as usize].army.divisions;
                if divisions == 0 {
                    continue;
                }
                let need = war_supplies(divisions);
                let issued = supply(&mut self.world, side, need);
                let army = &mut self.world.countries[side.0 as usize].army;
                if issued != need {
                    army.readiness = army.readiness.saturating_sub(50_000).max(200_000);
                }
                // Fractions of a unit are lost on a stable draw, so small fleets
                // wear out at the same expected rate as large ones.
                for (k, (g, _, _)) in EQUIPMENT.into_iter().enumerate() {
                    let worn = u64::from(army.equipment[g]) * u64::from(COMBAT_WEAR);
                    let draw = mix(day, u64::from(side.0), k as u64) % u64::from(PPM);
                    let lost = worn / u64::from(PPM) + u64::from(draw < worn % u64::from(PPM));
                    army.equipment[g] -= lost as u32;
                }
            }
            let att = self.front_strength(a, d);
            let def = self.defence(d, a);
            let loss = |s: u64| (s / 30_000).max(u64::from(s > 0)) as u32;
            // Intelligence (scouting, warning, deception) spares a side's divisions.
            let spared = |c: CountryId, n: u32| {
                (u64::from(n) * skill(&self.world, c, crate::progress::NationalSkill::Intelligence)
                    / 1_000) as u32
            };
            let (la, ld) = (spared(a, loss(def)), spared(d, loss(att)));
            {
                let w = &mut self.world;
                // Equipment is lost in proportion to the divisions that use it.
                let lose = |army: &mut Army, lost: u32| {
                    let before = army.divisions.max(1);
                    for (g, _, _) in EQUIPMENT {
                        let units = army.equipment[g];
                        army.equipment[g] = units
                            - (u64::from(units) * u64::from(lost.min(before)) / u64::from(before))
                                as u32;
                    }
                    army.divisions = army.divisions.saturating_sub(lost);
                };
                lose(&mut w.countries[a.0 as usize].army, la);
                lose(&mut w.countries[d.0 as usize].army, ld);
                w.wars[index].attacker_losses += la;
                w.wars[index].defender_losses += ld;
            }
            let (winner, loser) = if att > def * 6 / 5 {
                (a, d)
            } else if def > att * 3 / 2 && att < def {
                (d, a)
            } else {
                index += 1;
                continue;
            };
            // Over land the front advances into bordering provinces; overseas a
            // landing takes the least populous province.
            let mut targets = self.land_neighbours(winner, loser);
            if targets.is_empty() && lane_capacity(&self.world, winner, loser) > 0 {
                let w = &self.world;
                targets = w
                    .provinces
                    .iter()
                    .filter(|p| p.owner == loser)
                    .map(|p| p.id)
                    .collect();
                targets.sort_by_key(|p| {
                    (
                        w.settlements
                            .iter()
                            .filter(|s| s.province == *p)
                            .map(|s| s.population)
                            .sum::<u32>(),
                        p.0,
                    )
                });
            }
            // A defender only retakes what it lost in this war.
            if winner == d {
                let taken: Vec<_> = self.world.wars[index]
                    .taken
                    .iter()
                    .filter(|(_, from)| *from == d)
                    .map(|(p, _)| *p)
                    .collect();
                targets.retain(|p| taken.contains(p));
            }
            // Wars between AI governments are fought for border provinces, never
            // to extinction: a country's last province does not change hands.
            let both_ai = self.world.countries[winner.0 as usize].ai
                && self.world.countries[loser.0 as usize].ai;
            if both_ai
                && self
                    .world
                    .provinces
                    .iter()
                    .filter(|p| p.owner == loser)
                    .count()
                    <= 1
            {
                targets.clear();
            }
            self.world.wars[index].siege = None;
            for p in targets {
                if self.world.provinces[p.0 as usize].owner != loser {
                    continue;
                }
                if self.world.assign_owner(p, winner).is_err() {
                    self.world.wars[index].siege = Some(p);
                    break;
                }
                self.award_capture(winner, p);
                {
                    let w = &mut self.world;
                    w.wars[index].taken.push((p, loser));
                    let text = format!(
                        "{} takes {} from {}",
                        w.countries[winner.0 as usize].name,
                        w.provinces[p.0 as usize].name,
                        w.countries[loser.0 as usize].name
                    );
                    news(w, text);
                    break;
                }
            }
            if !self.world.provinces.iter().any(|p| p.owner == loser) {
                let w = &mut self.world;
                let text = format!(
                    "{} is conquered by {}",
                    w.countries[loser.0 as usize].name, w.countries[winner.0 as usize].name
                );
                news(w, text);
                w.wars.remove(index);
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
                adjust(&mut self.world, ia, ib, delta);
            }
        }
    }

    /// Weekly decisions of AI governments about armies, war and peace and diplomacy.
    pub(crate) fn geopolitics_ai(&mut self) {
        let n = self.world.countries.len();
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
            let mut target = population * (posture + 1) / 1_500;
            if !wars.is_empty() {
                target *= 2;
            }
            let c = &self.world.countries[ci];
            let pay = Money::from(c.army.divisions + 1) * DIVISION_PAY;
            let income = c.report.tax.max(1);
            if c.army.divisions < target.min(manpower(&self.world, me))
                && c.treasury > 2_500
                && (pay <= income * 2 / 5 || !wars.is_empty())
            {
                let _ = self.recruit(me, if wars.is_empty() { 1 } else { 2 });
            } else if wars.is_empty() && c.army.divisions > 0 && pay > income * 3 / 5 {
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
