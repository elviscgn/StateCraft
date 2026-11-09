//! Bounded observations for readable recent flows. These records never feed
//! prices, orders, GDP or accounts; every value comes from a settled report.
use crate::*;
use serde::{Deserialize, Serialize};

pub const WINDOW: usize = 30;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flow {
    pub exports: Money,
    pub imports: Money,
    pub tax: Money,
    pub transfers: Money,
    pub exported: Inventory,
    pub imported: Inventory,
    pub produced: Inventory,
    pub consumed: Inventory,
}
impl From<&CountryReport> for Flow {
    fn from(r: &CountryReport) -> Self {
        Self {
            exports: r.exports,
            imports: r.imports,
            tax: r.tax,
            transfers: r.public_transfers,
            exported: r.exported,
            imported: r.imported,
            produced: r.produced,
            consumed: r.household_consumed,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Day {
    pub day: u64,
    pub countries: Vec<Flow>,
}

pub(crate) fn record(w: &mut World) {
    if w.recent_flows.last().is_some_and(|r| {
        r.day > w.day || r.day + 1 < w.day || r.countries.len() != w.countries.len()
    }) {
        // Authored fixtures can jump the calendar or replace a country roster.
        // Their prior observations no longer describe a contiguous period.
        w.recent_flows.clear();
    }
    if w.recent_flows.last().is_some_and(|r| r.day == w.day) {
        // A paid manual order while paused updates this day, rather than being
        // lost when prepare clears tomorrow's report or counted twice.
        for (flow, country) in w
            .recent_flows
            .last_mut()
            .unwrap()
            .countries
            .iter_mut()
            .zip(&w.countries)
        {
            *flow = Flow::from(&country.report);
        }
    } else {
        if w.recent_flows.len() == WINDOW {
            w.recent_flows.remove(0);
        }
        w.recent_flows.push(Day {
            day: w.day,
            countries: w.countries.iter().map(|c| Flow::from(&c.report)).collect(),
        });
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub days: u32,
    pub first: u64,
    pub last: u64,
    pub exports: Money,
    pub imports: Money,
    pub tax: Money,
    pub transfers: Money,
    pub exported: PerGood<u64>,
    pub imported: PerGood<u64>,
    pub produced: PerGood<u64>,
    pub consumed: PerGood<u64>,
}
impl Summary {
    fn add(&mut self, day: u64, f: &Flow) {
        if self.days == 0 {
            self.first = day;
        }
        self.last = day;
        self.days += 1;
        self.exports += f.exports;
        self.imports += f.imports;
        self.tax += f.tax;
        self.transfers += f.transfers;
        for good in Good::ALL {
            self.exported[good] += u64::from(f.exported[good]);
            self.imported[good] += u64::from(f.imported[good]);
            self.produced[good] += u64::from(f.produced[good]);
            self.consumed[good] += u64::from(f.consumed[good]);
        }
    }
}

pub fn recent(w: &World, owner: CountryId) -> Summary {
    let mut sum = Summary::default();
    let start = w.day.saturating_sub((WINDOW - 1) as u64);
    for r in w
        .recent_flows
        .iter()
        .filter(|r| r.day >= start && r.day < w.day)
    {
        if let Some(f) = r.countries.get(owner.0 as usize) {
            sum.add(r.day, f);
        }
    }
    // Older saves have no observations. Show only their actual current report,
    // clearly as one day, rather than inventing thirty historical days of zeros.
    if let Some(c) = w.countries.get(owner.0 as usize) {
        sum.add(w.day, &Flow::from(&c.report));
    }
    sum
}

pub(crate) fn validate(w: &World) -> Result<(), String> {
    if w.recent_flows.len() > WINDOW {
        return Err("recent flow window".into());
    }
    let mut previous = None;
    for day in &w.recent_flows {
        if day.day > w.day
            || previous.is_some_and(|p| day.day != p + 1)
            || day.countries.len() != w.countries.len()
        {
            return Err("recent flow dates or countries".into());
        }
        previous = Some(day.day);
        for f in &day.countries {
            if [f.exports, f.imports, f.tax, f.transfers]
                .into_iter()
                .any(|v| !(0..=1_000_000_000_000).contains(&v))
                || f.exported
                    .iter()
                    .chain(&f.imported)
                    .chain(&f.produced)
                    .chain(&f.consumed)
                    .any(|v| *v > 10_000_000)
            {
                return Err("recent flow quantities".into());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sale_remains_visible_through_quiet_days_then_leaves_the_window() {
        let mut w = small_world();
        w.day = 1;
        w.countries[0].report.exports = 90;
        w.countries[0].report.exported[Good::Steel] = 3;
        record(&mut w);
        let goods = w.total_goods();
        let money = w.total_money();
        for day in 2..=30 {
            w.day = day;
            w.countries[0].report = CountryReport::default();
            record(&mut w);
            let sum = recent(&w, PLAYER);
            assert_eq!(sum.exports, 90);
            assert_eq!(sum.exported[Good::Steel], 3);
            assert_eq!(sum.days, day as u32);
        }
        assert_eq!(w.total_goods(), goods);
        assert_eq!(w.total_money(), money);
        w.day = 31;
        record(&mut w);
        assert_eq!(w.recent_flows.len(), WINDOW);
        assert_eq!(recent(&w, PLAYER).exports, 0);
        assert_eq!(recent(&w, PLAYER).days, 30);
    }

    #[test]
    fn paused_orders_update_once_and_observations_survive_save_continuation() {
        let mut sim = Simulation::default();
        sim.step();
        let before = recent(&sim.world, PLAYER);
        sim.world.countries[0].report.imports += 12;
        record(&mut sim.world);
        record(&mut sim.world);
        assert_eq!(recent(&sim.world, PLAYER).imports, before.imports + 12);
        assert_eq!(sim.world.recent_flows.len(), 1);
        let mut restored = Simulation::new(
            persistence::decode(&persistence::encode(&sim.world).unwrap()).unwrap(),
        );
        for _ in 0..35 {
            sim.step();
            restored.step();
            assert_eq!(sim.world, restored.world);
            assert_eq!(recent(&sim.world, PLAYER), recent(&restored.world, PLAYER));
        }
    }

    #[test]
    fn actual_paid_orders_between_days_are_retained_without_a_ui_observer() {
        let mut w = earth_world();
        let actor = w.player();
        let p = crate::projects::zanzibar(&w).unwrap().province;
        w.provinces[p.0 as usize].ports = 1;
        let mut sim = Simulation::new(w);
        let money = sim.world.total_money();
        sim.command(Command::Purchase {
            actor,
            province: p,
            good: Good::Steel,
            amount: 1,
            stockpile: true,
        })
        .unwrap();
        let paid = sim.world.countries[actor.0 as usize].report.imports;
        assert!(paid > 0);
        assert_eq!(recent(&sim.world, actor).imports, paid);
        let saved = persistence::encode(&sim.world).unwrap();
        let mut restored = Simulation::new(persistence::decode(&saved).unwrap());
        sim.step();
        restored.step();
        assert_eq!(sim.world, restored.world);
        assert!(recent(&sim.world, actor).imports >= paid);
        assert_eq!(sim.world.total_money(), money);
    }

    #[test]
    fn older_saves_and_invalid_observations_are_handled_explicitly() {
        let mut w = small_world();
        w.day = 300;
        w.countries[0].report.exports = 42;
        let old = persistence::decode(&persistence::encode(&w).unwrap()).unwrap();
        let sum = recent(&old, PLAYER);
        assert_eq!((sum.days, sum.exports, sum.first), (1, 42, 300));
        record(&mut w);
        w.recent_flows[0].day = 301;
        assert!(persistence::validate(&w).is_err());
        w.recent_flows[0].day = 300;
        w.recent_flows[0].countries[0].exports = -1;
        assert!(persistence::validate(&w).is_err());
    }
}
