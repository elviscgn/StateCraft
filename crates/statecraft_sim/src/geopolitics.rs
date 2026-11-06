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
pub const DIVISION_MATERIALS: Inventory = [0, 0, 0, 3, 2];
/// Daily pay of one division, from the treasury to households.
pub const DIVISION_PAY: Money = 3;
/// Residents per division the population can supply.
pub const MANPOWER: u32 = 20;
const PPM: u32 = 1_000_000;
pub const WAR_TICK: u64 = 10;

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
    /// Equipment readiness in ppm; falls without monthly tools.
    pub readiness: u32,
}
impl Default for Army {
    fn default() -> Self {
        Self {
            divisions: 0,
            readiness: PPM,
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
    let c = &w.countries[c.0 as usize];
    u64::from(c.army.divisions) * u64::from(c.army.readiness) / 1_000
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
    w.population(c) / MANPOWER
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
        let s = strength(&self.world, a);
        if !self.land_neighbours(a, b).is_empty() || !self.land_neighbours(b, a).is_empty() {
            s
        } else {
            s.min(u64::from(lane_capacity(&self.world, a, b)) * 2 * 1_000)
        }
    }
    fn defence(&self, defender: CountryId, attacker: CountryId) -> u64 {
        let w = &self.world;
        let mut s = strength(w, defender) * 5 / 4;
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
                    return Err("Aid is 100 to 1,000,000 Crowns".into());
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
        let cost = DIVISION_COST * Money::from(count);
        if w.countries[ci].treasury < cost {
            return Err(format!("Requires {cost} Crowns in the treasury"));
        }
        let need = DIVISION_MATERIALS.map(|q| q * count);
        if !crate::enterprise::take_materials(w, actor, need) {
            return Err(format!(
                "Requires {} t steel and {} t tools in one warehouse",
                need[Good::Steel.index()],
                need[Good::Tools.index()]
            ));
        }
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
    /// Monthly: one tonne of tools per four divisions keeps equipment ready.
    pub(crate) fn army_maintenance(&mut self) {
        for ci in 0..self.world.countries.len() {
            let divisions = self.world.countries[ci].army.divisions;
            if divisions == 0 {
                continue;
            }
            let need = [0, 0, 0, 0, divisions.div_ceil(4)];
            let ok = crate::enterprise::take_materials(&mut self.world, CountryId(ci as u16), need);
            let army = &mut self.world.countries[ci].army;
            army.readiness = if ok {
                (army.readiness + 100_000).min(PPM)
            } else {
                army.readiness.saturating_sub(100_000).max(200_000)
            };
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
            let att = self.front_strength(a, d);
            let def = self.defence(d, a);
            let loss = |s: u64| (s / 30_000).max(u64::from(s > 0)) as u32;
            let (la, ld) = (loss(def), loss(att));
            {
                let w = &mut self.world;
                let ca = &mut w.countries[a.0 as usize].army;
                ca.divisions = ca.divisions.saturating_sub(la);
                let cd = &mut w.countries[d.0 as usize].army;
                cd.divisions = cd.divisions.saturating_sub(ld);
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
            self.world.wars[index].siege = None;
            for p in targets {
                if self.world.provinces[p.0 as usize].owner != loser {
                    continue;
                }
                if self.world.assign_owner(p, winner).is_err() {
                    self.world.wars[index].siege = Some(p);
                    break;
                }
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
                let _ = self.recruit(me, 1);
            } else if wars.is_empty() && c.army.divisions > 0 && pay > income * 3 / 5 {
                let _ = self.recruit(me, -1);
            }
            // Seek peace from losing or long wars against other AI countries; the
            // player must ask (and may be refused).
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
                if self.world.countries[enemy.0 as usize].ai && (ours * 3 < theirs * 2 || age > 540)
                {
                    let _ = self.diplomacy(me, enemy, Act::Peace);
                }
            }
            if !wars.is_empty() || self.world.day < 365 {
                continue;
            }
            // Rare opportunistic wars: a militarised power against a hostile, much
            // weaker neighbour across a land border.
            if posture >= 2 {
                let mine = strength(&self.world, me);
                let victim = (0..n).map(|j| CountryId(j as u16)).find(|other| {
                    *other != me
                        && relation(&self.world, me, *other) <= -50
                        && !self.land_neighbours(me, *other).is_empty()
                        && mine > self.defence(*other, me) * 2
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
