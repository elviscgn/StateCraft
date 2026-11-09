//! Production experience gates new capital; imports, waiting and cash cannot train engineers.
use crate::*;
use serde::{Deserialize, Serialize};

pub const ADVANCED_DAYS: u16 = 180;
pub const FRONTIER_DAYS: u16 = 720;
pub const ELECTRONICS_DAYS: u16 = 360;
pub const ENGINEERING: [Good; 5] = [
    Good::Steel,
    Good::Tools,
    Good::MechanicalComponents,
    Good::ElectricMotors,
    Good::MachineTools,
];
pub const ELECTRONICS: [Good; 3] = [
    Good::SiliconWafers,
    Good::CircuitBoards,
    Good::PowerElectronics,
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Experience {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tracked: bool,
    pub engineering_days: u16,
    pub electronics_days: u16,
}
impl Experience {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Existing recorded output is evidence for old saves; never infer it from imported stock.
pub fn experience(w: &World, owner: CountryId) -> Experience {
    let mut e = w.countries[owner.0 as usize].progress.industry;
    if e.tracked {
        return e;
    }
    let months = |goods: &[Good]| {
        w.history
            .iter()
            .filter(|m| {
                m.produced
                    .get(owner.0 as usize)
                    .is_some_and(|p| goods.iter().any(|g| p[*g] > 0))
            })
            .count()
    };
    e.engineering_days = e
        .engineering_days
        .max(months(&ENGINEERING).min(usize::from(FRONTIER_DAYS)) as u16);
    e.electronics_days = e
        .electronics_days
        .max(months(&ELECTRONICS).min(usize::from(ELECTRONICS_DAYS)) as u16);
    e
}

pub(crate) fn learn(w: &mut World) {
    if w.map != MapKind::Earth || !w.provincial_campaign() {
        return;
    }
    let prior: Vec<_> = w.countries.iter().map(|c| experience(w, c.id)).collect();
    for (c, before) in w.countries.iter_mut().zip(prior) {
        c.progress.industry = before;
        c.progress.industry.tracked = true;
        let e = &mut c.progress.industry;
        if ENGINEERING.iter().any(|g| c.report.produced[*g] > 0) {
            e.engineering_days = e.engineering_days.saturating_add(1).min(FRONTIER_DAYS);
        }
        if ELECTRONICS.iter().any(|g| c.report.produced[*g] > 0) {
            e.electronics_days = e.electronics_days.saturating_add(1).min(ELECTRONICS_DAYS);
        }
    }
}

/// Authored opening expertise follows installed sophisticated capital, once at world creation.
/// This does not create goods, output, money or continuing bonuses.
pub(crate) fn establish(w: &mut World) {
    for c in &mut w.countries {
        c.progress.industry.tracked = true;
    }
    for p in &w.provinces {
        for i in Industry::ALL
            .into_iter()
            .filter(|i| p.industries[i.index()] > 0)
        {
            let e = &mut w.countries[p.owner.0 as usize].progress.industry;
            if i.tier() >= Tier::Advanced {
                e.engineering_days = e.engineering_days.max(ADVANCED_DAYS);
            }
            if i.tier() == Tier::Frontier {
                e.engineering_days = FRONTIER_DAYS;
                e.electronics_days = ELECTRONICS_DAYS;
            }
        }
    }
}

pub fn check(w: &World, p: &Province, i: Industry) -> Result<(), String> {
    if w.map != MapKind::Earth || !w.provincial_campaign() || i.tier() < Tier::Advanced {
        return Ok(());
    }
    let e = experience(w, p.owner);
    let days = if i.tier() == Tier::Frontier {
        FRONTIER_DAYS
    } else {
        ADVANCED_DAYS
    };
    if e.engineering_days < days {
        return Err(format!(
            "{} needs {days} days of engineering production ({} recorded). Operate steel, tools, components, motors or machine tools; imports do not train engineers.",
            i.recipe().name,
            e.engineering_days
        ));
    }
    if p.industrial_parks == 0 {
        return Err("Advanced works need an industrial park in this province".into());
    }
    if i.tier() == Tier::Frontier {
        if e.electronics_days < ELECTRONICS_DAYS {
            return Err(format!(
                "Frontier works need {ELECTRONICS_DAYS} days of electronics production ({} recorded). Operate wafer, circuit-board or power-electronics plants.",
                e.electronics_days
            ));
        }
        if p.universities == 0 {
            return Err("Frontier works need a university in this province".into());
        }
    }
    let mw = i.recipe().energy
        * crate::society::batches_for(
            1,
            w.countries[p.owner.0 as usize].society.capacity_permille(),
        );
    if p.energy < mw {
        return Err(format!(
            "{} needs at least {mw} MW of installed provincial generation",
            i.recipe().name
        ));
    }
    Ok(())
}
