//! National experience, levels and skill points (in the spirit of WarEra).
//!
//! A country earns experience for achievements, each counted once: operating an
//! industry for the first time, entering an export market, raising workforce
//! skills past each five-point mark, growing real GDP per person against its own
//! starting level, building out its grid, and taking territory in war. Nothing
//! scales with population or the size of the economy, and nothing repeats, so
//! building and demolishing the same plant or trading a good back and forth earns
//! nothing.
//!
//! Every level grants [`POINTS_PER_LEVEL`] skill points. Raising a skill to level
//! `k` costs `k` points (so level 10 costs 55 in all). Points can be withdrawn only
//! when a respec is available, and withdrawing starts a [`RESPEC_DAYS`] cooldown;
//! further withdrawals are allowed the same day, so a reset is one action.
//!
//! The skills act on existing mechanics, never on income directly:
//! see [`NationalSkill::effect`].
use crate::*;
use serde::{Deserialize, Serialize};

pub const SKILL_COUNT: usize = 10;
pub const MAX_SKILL: u8 = 10;
pub const POINTS_PER_LEVEL: u32 = 4;
/// One game year: long enough that reallocating is a strategic choice.
pub const RESPEC_DAYS: u64 = 360;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum NationalSkill {
    Education,
    Production,
    Construction,
    Logistics,
    Trade,
    Governance,
    Attack,
    Defence,
    Mobilisation,
    Intelligence,
}
impl NationalSkill {
    pub const ALL: [Self; SKILL_COUNT] = [
        Self::Education,
        Self::Production,
        Self::Construction,
        Self::Logistics,
        Self::Trade,
        Self::Governance,
        Self::Attack,
        Self::Defence,
        Self::Mobilisation,
        Self::Intelligence,
    ];
    pub const fn index(self) -> usize {
        self as usize
    }
    pub const fn name(self) -> &'static str {
        match self {
            Self::Education => "Education",
            Self::Production => "Production",
            Self::Construction => "Construction",
            Self::Logistics => "Logistics",
            Self::Trade => "Trade",
            Self::Governance => "Governance",
            Self::Attack => "Attack",
            Self::Defence => "Defence",
            Self::Mobilisation => "Mobilisation",
            Self::Intelligence => "Intelligence",
        }
    }
    pub const fn military(self) -> bool {
        matches!(
            self,
            Self::Attack | Self::Defence | Self::Mobilisation | Self::Intelligence
        )
    }
    /// Permille change per level, and what it changes.
    pub const fn per_level(self) -> u32 {
        match self {
            Self::Education => 80,
            Self::Production => 25,
            Self::Construction => 30,
            Self::Logistics => 60,
            Self::Trade => 30,
            Self::Governance => 80,
            Self::Attack => 50,
            Self::Defence => 50,
            Self::Mobilisation => 100,
            Self::Intelligence => 40,
        }
    }
    /// What one level does, in words, for the panel.
    pub const fn effect(self) -> &'static str {
        match self {
            Self::Education => "Each level: schools and teachers raise skills 8% faster",
            Self::Production => "Each level: every plant needs 2.5% fewer workers",
            Self::Construction => "Each level: every build costs 3% less",
            Self::Logistics => "Each level: your trade lanes carry 6% more",
            Self::Trade => "Each level: buyers pick your exporters first more often (3% cost edge)",
            Self::Governance => "Each level: 8% less public money is lost to corruption",
            Self::Attack => "Each level: armies hit 5% harder when attacking",
            Self::Defence => "Each level: armies hold 5% better when defending",
            Self::Mobilisation => "Each level: rifles count for 10% more in battle",
            Self::Intelligence => "Each level: 4% fewer losses in every battle",
        }
    }
    /// The total benefit so far, as a noun phrase after a percentage.
    pub const fn benefit(self) -> &'static str {
        match self {
            Self::Education => "faster skill growth",
            Self::Production => "fewer workers needed",
            Self::Construction => "cheaper building",
            Self::Logistics => "more lane capacity",
            Self::Trade => "export cost edge",
            Self::Governance => "less money lost to corruption",
            Self::Attack => "stronger attacks",
            Self::Defence => "stronger defence",
            Self::Mobilisation => "stronger rifles",
            Self::Intelligence => "fewer battle losses",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    pub xp: u64,
    #[serde(
        default,
        skip_serializing_if = "crate::industrialisation::Experience::is_empty"
    )]
    pub industry: crate::industrialisation::Experience,
    pub skills: [u8; SKILL_COUNT],
    /// Day a respec window last opened; withdrawals are allowed on that day and
    /// again from `respec + RESPEC_DAYS`.
    #[serde(default)]
    pub respec: Option<u64>,
    /// Achievement keys already rewarded.
    #[serde(default)]
    pub achieved: std::collections::BTreeSet<u32>,
    /// Real GDP per million people when first measured (the development baseline).
    #[serde(default)]
    pub baseline: Money,
}

/// Experience needed to reach `level` (level 1 needs none): 100, 300, 600, 1,000…
pub const fn xp_for(level: u32) -> u64 {
    50 * level as u64 * (level as u64).saturating_sub(1)
}
impl Progress {
    pub fn level(&self) -> u32 {
        let mut l = 1;
        while xp_for(l + 1) <= self.xp {
            l += 1;
        }
        l
    }
    pub fn earned(&self) -> u32 {
        (self.level() - 1) * POINTS_PER_LEVEL
    }
    pub fn spent(&self) -> u32 {
        self.skills
            .iter()
            .map(|&k| u32::from(k) * (u32::from(k) + 1) / 2)
            .sum()
    }
    pub fn available(&self) -> u32 {
        self.earned().saturating_sub(self.spent())
    }
    pub fn of(&self, s: NationalSkill) -> u32 {
        u32::from(self.skills[s.index()])
    }
    /// Permille multiplier above 1,000 (bonuses) for a skill.
    pub fn bonus(&self, s: NationalSkill) -> u32 {
        1_000 + self.of(s) * s.per_level()
    }
    /// Permille multiplier below 1,000 (reductions) for a skill.
    pub fn reduction(&self, s: NationalSkill) -> u32 {
        1_000 - (self.of(s) * s.per_level()).min(900)
    }
    pub fn respec_ready(&self, day: u64) -> bool {
        self.respec
            .is_none_or(|opened| day == opened || day >= opened + RESPEC_DAYS)
    }
    /// How an AI government spends its points: on the army, the least developed
    /// of attack, defence, mobilisation and intelligence first. It never
    /// withdraws them. The player chooses for themselves.
    pub(crate) fn spend_on_the_army(&mut self) {
        use NationalSkill::*;
        while let Some(skill) = [Attack, Defence, Mobilisation, Intelligence]
            .into_iter()
            .filter(|s| self.of(*s) < u32::from(MAX_SKILL))
            .min_by_key(|s| self.of(*s))
            && self.available() > self.of(skill)
        {
            self.skills[skill.index()] += 1;
        }
    }
    fn award(&mut self, key: u32, xp: u64) -> bool {
        if self.achieved.insert(key) {
            self.xp += xp;
            true
        } else {
            false
        }
    }
}

impl Simulation {
    /// Raise (`up`) or withdraw one level of a national skill.
    pub(crate) fn allocate(
        &mut self,
        actor: CountryId,
        skill: NationalSkill,
        up: bool,
    ) -> Result<(), String> {
        let day = self.world.day;
        let p = &mut self
            .world
            .countries
            .get_mut(actor.0 as usize)
            .ok_or("Unknown country")?
            .progress;
        let level = p.skills[skill.index()];
        if up {
            if level >= MAX_SKILL {
                return Err(format!("{} is at its highest level", skill.name()));
            }
            let cost = u32::from(level) + 1;
            if p.available() < cost {
                return Err(format!(
                    "Level {} of {} costs {cost} skill points ({} available)",
                    level + 1,
                    skill.name(),
                    p.available()
                ));
            }
            p.skills[skill.index()] += 1;
        } else {
            if level == 0 {
                return Err(format!("{} has no levels to withdraw", skill.name()));
            }
            if !p.respec_ready(day) {
                let opened = p.respec.unwrap_or(0);
                return Err(format!(
                    "Skills can be reset again on day {}",
                    opened + RESPEC_DAYS
                ));
            }
            if p.respec.is_none_or(|opened| opened != day) {
                p.respec = Some(day);
            }
            p.skills[skill.index()] -= 1;
        }
        Ok(())
    }

    /// Monthly: rewards achievements reached since the last check.
    pub(crate) fn award_progress(&mut self) {
        let w = &mut self.world;
        let n = w.countries.len();
        // Industries operating anywhere in the country, and goods it exported.
        let mut operating = vec![PerGood::<bool>::default(); n];
        for p in &w.provinces {
            for i in Industry::ALL {
                if p.last_batches[i.index()] > 0 {
                    operating[p.owner.0 as usize][i.index()] = true;
                }
            }
        }
        let mut grid = vec![0_u32; n];
        for p in &w.provinces {
            grid[p.owner.0 as usize] += u32::from(p.grid_level);
        }
        let exports: Vec<PerGood<u64>> = (0..n)
            .map(|ci| {
                w.history
                    .last()
                    .and_then(|m| m.exported.get(ci).copied())
                    .unwrap_or_default()
            })
            .collect();
        for ci in 0..n {
            let id = CountryId(ci as u16);
            let real = crate::history::yearly_real_gdp(w, id);
            let people = w.people(id).max(1);
            let per = (i128::from(real.max(0)) * 1_000_000 / i128::from(people)) as Money;
            let exported = exports[ci];
            let c = &mut w.countries[ci];
            let p = &mut c.progress;
            let mut gained = Vec::new();
            for g in Good::ALL {
                let tier = g.tier() as u64;
                if operating[ci][g.index()]
                    && p.award(1_000 + g.index() as u32, [10, 25, 60, 150][tier as usize])
                {
                    gained.push(format!("first {} produced", g.name().to_lowercase()));
                }
                if exported[g] > 0
                    && p.award(2_000 + g.index() as u32, [3, 6, 12, 25][tier as usize])
                {
                    gained.push(format!("first {} exports", g.name().to_lowercase()));
                }
            }
            let skills = c.society.skills / 50_000;
            for mark in 1..=skills.min(20) {
                if p.award(3_000 + mark, 30) {
                    gained.push(format!("workforce skills {}%", mark * 5));
                }
            }
            if p.baseline == 0 && per > 0 {
                p.baseline = per;
            }
            if p.baseline > 0 {
                // Each fifth on top of the starting real GDP per person.
                let steps = ((per - p.baseline).max(0) * 5 / p.baseline).min(200) as u32;
                for step in 1..=steps {
                    if p.award(4_000 + step, 40) {
                        gained.push(format!("real GDP per person +{}%", step * 20));
                    }
                }
            }
            for (k, mark) in [5_u32, 10, 20, 40, 80, 160].into_iter().enumerate() {
                if grid[ci] >= mark && p.award(5_000 + k as u32, 25) {
                    gained.push(format!("{mark} grid levels"));
                }
            }
            if c.ai {
                p.spend_on_the_army();
            }
            if !gained.is_empty() && id == w.player() {
                let more = gained.len().saturating_sub(3);
                let mut text = format!(
                    "National experience: {}",
                    gained[..gained.len().min(3)].join(", ")
                );
                if more > 0 {
                    text.push_str(&format!(" and {more} more"));
                }
                crate::geopolitics::news(w, text);
            }
        }
    }

    /// A province taken in war: experience the first time each province is won.
    pub(crate) fn award_capture(&mut self, winner: CountryId, province: ProvinceId) {
        let p = &mut self.world.countries[winner.0 as usize].progress;
        p.award(6_000 + u32::from(province.0), 30);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn levels_points_and_costs() {
        let mut p = Progress::default();
        assert_eq!(p.level(), 1);
        p.xp = 100;
        assert_eq!(p.level(), 2);
        assert_eq!(p.available(), 4);
        p.xp = 999;
        assert_eq!(p.level(), 4);
        p.skills[0] = 3;
        assert_eq!(p.spent(), 6);
        assert_eq!(p.available(), 6);
        assert_eq!(p.bonus(NationalSkill::Education), 1_240);
        assert!(!p.award(7, 5) || !p.award(7, 5), "an achievement pays once");
    }
}
