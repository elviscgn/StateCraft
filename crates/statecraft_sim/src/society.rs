//! Public services and the productivity they build.
//!
//! Total factor productivity here is not a GDP multiplier. Three national stocks,
//! each in parts per million, are built by public spending and decay without it:
//!
//! - **Skills** (education) and **health** (healthcare) cut the workers a batch
//!   needs, so the same people and inputs run more batches.
//! - **Institutions** (governance: courts, audit, administration) raise how many
//!   batches an installed level runs per day (maintenance, management, contract
//!   enforcement). Their absence is **corruption**: that share of every public
//!   service budget is diverted as rents instead of building anything.
//!
//! Services are paid from the existing daily public disbursement, so every Crown
//! still reaches households (as public-sector pay, or as rents). Goods are only ever
//! made from real inputs; productivity changes labour and capacity, never output per
//! input. All rules use integers.
use serde::{Deserialize, Serialize};

pub const PPM: u32 = 1_000_000;
/// Days for a stock to close about 63% of the gap to its funded level.
const SKILLS_DAYS: i64 = 1_825;
/// Skills are carried by the workforce, so they fade only as trained workers
/// retire and techniques age: about a twentieth of the gap a year, four times
/// slower than schooling builds them.
const SKILLS_FADE_DAYS: i64 = 7_300;
const HEALTH_DAYS: i64 = 730;
const INSTITUTIONS_DAYS: i64 = 2_920;
/// Publicly funded staff (teachers, nurses, officials) per 1,000 residents at
/// which a service's funded level is half of full; returns diminish above that
/// but never stop. Rich countries publicly fund about 25 health workers per
/// 1,000 people (health 0.88) and the poorest about 1.5 (0.30): both sit on this
/// curve with a half-point of 4.
const HALF_STAFF: i64 = 4;
/// Workers in steel and tool works who count as one trainer: apprenticeship and
/// on-the-job experience in advanced industry.
const APPRENTICES: i64 = 10;
/// School-age residents one installed school level seats. On the Earth map a
/// resident is 10,000 people, so a level is about 200,000 pupils' classrooms.
pub const SCHOOL_SEATS: u32 = 20;
/// Student-age residents one university level enrols (about 50,000 students
/// on the Earth map).
pub const UNIVERSITY_SEATS: u32 = 5;
/// National skills, in parts per million, below which a country cannot staff
/// a university: lecturers come from an already-educated workforce.
pub const UNIVERSITY_SKILLS: u32 = 400_000;
/// Residents of university age who could study: about a twentieth.
pub fn student_age(residents: u32) -> u32 {
    residents / 20
}
/// Residents of school age: about a fifth of the population.
pub fn school_age(residents: u32) -> u32 {
    residents / 5
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Society {
    /// Legacy and prototype worlds keep neutral, static productivity.
    pub active: bool,
    pub skills: u32,
    pub health: u32,
    pub institutions: u32,
    /// Shares of the daily public disbursement, in permille. The rest is paid as
    /// household transfers. The sum never exceeds 1,000.
    pub education: u16,
    pub healthcare: u16,
    pub governance: u16,
}
impl Default for Society {
    fn default() -> Self {
        Self {
            active: false,
            skills: PPM / 2,
            health: PPM / 2,
            institutions: PPM / 2,
            education: 0,
            healthcare: 0,
            governance: 0,
        }
    }
}
/// What a day of public services did, for reports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ServiceDay {
    pub spent: i64,
    pub diverted: i64,
}
impl Society {
    /// Starting stocks by development tier (0 poorest to 4): schooling, life
    /// expectancy and governance quality broadly follow income in the real world.
    /// Spending moves them afterwards; nothing holds them at these values.
    pub fn for_tier(tier: u8) -> Self {
        let t = usize::from(tier.min(4));
        Self {
            active: true,
            skills: [220_000, 380_000, 560_000, 720_000, 860_000][t],
            health: [300_000, 450_000, 600_000, 760_000, 880_000][t],
            institutions: [280_000, 400_000, 520_000, 680_000, 820_000][t],
            education: [60, 80, 100, 130, 200][t],
            healthcare: [100, 110, 120, 160, 240][t],
            governance: [90, 90, 90, 110, 150][t],
        }
    }
    /// Starting sales tax by tier, permille. With [`Self::for_tier`]'s service
    /// shares this funds about the tier's starting skills, health and institutions
    /// at 85% employment (see `HALF_STAFF`); the rest of the disbursement is
    /// transfers. Poorer, more corrupt states fund less and lose more to rents.
    pub fn tax_for_tier(tier: u8) -> u16 {
        [150, 180, 220, 280, 350][usize::from(tier.min(4))]
    }
    /// Labour productivity in permille: 1,000 is the neutral prototype worker.
    ///
    /// Earth societies follow a curve through the five development tiers' starting
    /// skills and health, calibrated to real output per worker: about $3,000 a year
    /// in the poorest economies to $130,000 in the richest, a 43-fold spread. A
    /// worker resident at the base wage (2 Crowns a day) stands for about 5,000
    /// workers, so at [`crate::calibration::USD_PER_CROWN`] the prototype worker
    /// produces about $7,300 a year and the tiers sit near 411, 1,507, 3,836, 8,767
    /// and 17,808‰.
    /// Between tiers it is linear; beyond the last it keeps rising at the last
    /// tier's slope. Inactive (prototype) societies keep the original 400-1,600 rule.
    pub fn labour_permille(&self) -> u32 {
        let index = self.skills.min(PPM) / 1_250 + self.health.min(PPM) / 2_500;
        if !self.active {
            return 400 + index;
        }
        const CURVE: [(u32, u32); 6] = [
            (0, 200),
            (296, 411),
            (484, 1_507),
            (688, 3_836),
            (880, 8_767),
            (1_040, 17_808),
        ];
        let (x1, y1) = CURVE[5];
        if index >= x1 {
            let (x0, y0) = CURVE[4];
            return y1 + (index - x1) * (y1 - y0) / (x1 - x0);
        }
        let k = CURVE.iter().rposition(|&(x, _)| x <= index).unwrap_or(0);
        let ((x0, y0), (x1, y1)) = (CURVE[k], CURVE[k + 1]);
        y0 + (index - x0) * (y1 - y0) / (x1 - x0)
    }
    /// Batches per installed level, in permille of the prototype's four.
    /// Ranges from 700 (no working institutions) to 1,300.
    pub fn capacity_permille(&self) -> u32 {
        700 + (u64::from(self.institutions.min(PPM)) * 3 / 5_000) as u32
    }
    /// Share of public service budgets diverted as rents, in parts per million.
    pub fn corruption_ppm(&self) -> u32 {
        PPM - self.institutions.min(PPM)
    }
    pub fn set_shares(
        &mut self,
        education: u16,
        healthcare: u16,
        governance: u16,
    ) -> Result<(), String> {
        if !self.active {
            return Err("Public services are not modelled in this world".into());
        }
        if u32::from(education) + u32::from(healthcare) + u32::from(governance) > 1_000 {
            return Err("Service shares cannot exceed the whole disbursement".into());
        }
        self.education = education;
        self.healthcare = healthcare;
        self.governance = governance;
        Ok(())
    }
    /// One day of services out of `disbursement` Crowns for `residents` residents
    /// at a national wage level (permille of base). Services are mostly people,
    /// teachers, nurses and officials paid the national wage, so what a Crown buys
    /// is measured in wage terms: when wages halve, the same budget employs twice
    /// the staff. Funding therefore follows the real share of the economy a country
    /// spends, not its nominal price level. The caller pays the whole disbursement
    /// to households; this only decides how much was services, how much was
    /// diverted, and updates the stocks.
    pub fn fund(&mut self, disbursement: i64, residents: u32, wage: u32) -> ServiceDay {
        self.fund_with(disbursement, residents, wage, 0, 0, 0)
    }
    /// [`Self::fund`] with `industrial` workers employed in steel and tool works,
    /// whose on-the-job training adds to schooling.
    ///
    /// - **Purchasing power:** Crowns become staff at the national daily wage.
    /// - **Government effectiveness:** the corrupt share (1 − institutions) is
    ///   diverted; governance spending raises institutions, so it is improvable.
    /// - **Training capacity:** skills grow toward their funded level faster the
    ///   more skilled the workforce already is, because skilled people teach: a
    ///   country at 20% skills closes the gap about half as fast as one at 80%.
    /// - **Retention:** skills fade four times slower than they are built.
    /// - **Classrooms:** `seated` school-age residents have a seat in a built
    ///   school. Classrooms speed the climb toward the funded level, by up to
    ///   the whole pace of the existing system when every pupil is seated and
    ///   the teacher budget is generous, but only as far as paid teachers fill
    ///   them: they never raise the funded level itself. Without teachers (or
    ///   when corruption diverts their pay) a school trains nobody.
    /// - **Universities:** `enrolled` students in built universities add the
    ///   same kind of pace, but only in proportion to the skills of the
    ///   workforce that staffs them, so a poorly educated country gains little
    ///   from lecture halls it cannot fill with lecturers. Their lecturers are
    ///   paid from the same education budget; universities add no budget, staff
    ///   or funded level of their own.
    pub fn fund_with(
        &mut self,
        disbursement: i64,
        residents: u32,
        wage: u32,
        industrial: u32,
        seated: u32,
        enrolled: u32,
    ) -> ServiceDay {
        self.fund_skilled(
            disbursement,
            residents,
            wage,
            industrial,
            seated,
            enrolled,
            1_000,
            1_000,
        )
    }
    /// [`Self::fund_with`] under national skills: `teaching` (permille, at least
    /// 1,000) multiplies what education staff achieve, and `clean` (permille, at
    /// most 1,000) is the share of the corrupt portion that is still diverted.
    #[allow(clippy::too_many_arguments)]
    pub fn fund_skilled(
        &mut self,
        disbursement: i64,
        residents: u32,
        wage: u32,
        industrial: u32,
        seated: u32,
        enrolled: u32,
        teaching: u32,
        clean: u32,
    ) -> ServiceDay {
        let mut day = ServiceDay::default();
        if !self.active {
            return day;
        }
        let corrupt = i64::from(PPM - self.institutions.min(PPM)) * i64::from(clean) / 1_000;
        let honest = i64::from(PPM) - corrupt;
        let residents = i64::from(residents.max(1));
        let wage = i64::from(wage.max(1));
        let ppm = i64::from(PPM);
        // A day of staff costs the national wage: two Crowns at base.
        let daily_pay = 2 * wage;
        let pupils = i64::from(school_age(residents as u32).max(1));
        let students = i64::from(student_age(residents as u32).max(1));
        let lecturers = i64::from(self.skills.min(PPM));
        // Seats per million pupils, universities weighted by who can teach.
        let classrooms = (i64::from(seated) * ppm / pupils).min(ppm)
            + (i64::from(enrolled) * ppm / students).min(ppm) * lecturers / ppm;
        // `quality` (permille) scales what the staff achieve: the Education skill
        // for schooling, neutral for the other services.
        #[allow(clippy::too_many_arguments)]
        let mut update = |stock: &mut u32,
                          share: u16,
                          quality: u32,
                          extra: i64,
                          seats: i64,
                          base: i64,
                          fade: i64| {
            let spend = disbursement.max(0) * i64::from(share) / 1_000;
            let effective = spend * honest / ppm;
            day.spent += spend;
            day.diverted += spend - effective;
            // Staff per thousand residents, in thousandths of a person.
            let staff = (effective * 1_000 * 1_000 * 1_000 / daily_pay / residents + extra)
                * i64::from(quality)
                / 1_000;
            let target = ppm * staff / (staff + HALF_STAFF * 1_000);
            let now = i64::from(*stock);
            // Seats help only as far as funded teachers fill them.
            let filled = seats * target / ppm;
            let grow = base * ppm / (ppm + filled);
            let days = if target < now { fade } else { grow.max(1) };
            *stock = (now + (target - now) / days).clamp(0, ppm) as u32;
        };
        let trainers = i64::from(industrial) * 1_000 * 1_000 / APPRENTICES / residents;
        // Training capacity: a quarter of the pace comes from any school system,
        // the rest grows with the skills of the people who teach.
        let capacity = SKILLS_DAYS * ppm / (ppm / 4 + i64::from(self.skills.min(PPM)) * 3 / 4);
        update(
            &mut self.skills,
            self.education,
            teaching,
            trainers,
            classrooms,
            capacity,
            SKILLS_FADE_DAYS,
        );
        update(
            &mut self.health,
            self.healthcare,
            1_000,
            0,
            0,
            HEALTH_DAYS,
            HEALTH_DAYS,
        );
        update(
            &mut self.institutions,
            self.governance,
            1_000,
            0,
            0,
            INSTITUTIONS_DAYS,
            INSTITUTIONS_DAYS,
        );
        day
    }
}
/// Workers one batch needs at a labour productivity, never fewer than one.
pub fn workers_per_batch(base: u32, labour_permille: u32) -> u32 {
    (base * 1_000).div_ceil(labour_permille.max(1)).max(1)
}
/// Daily batches `levels` installed levels run at a capacity, rounded.
pub fn batches_for(levels: u16, capacity_permille: u32) -> u32 {
    (u32::from(levels) * 4 * capacity_permille + 500) / 1_000
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neutral_society_matches_the_prototype() {
        let s = Society::default();
        assert_eq!(s.labour_permille(), 1_000);
        assert_eq!(s.capacity_permille(), 1_000);
        assert_eq!(workers_per_batch(15, 1_000), 15);
        assert_eq!(batches_for(3, 1_000), 12);
    }
    #[test]
    fn richer_tiers_need_fewer_workers_and_run_more_batches() {
        let poor = Society::for_tier(0);
        let rich = Society::for_tier(4);
        assert!(
            workers_per_batch(10, rich.labour_permille())
                < workers_per_batch(10, poor.labour_permille())
        );
        assert!(
            batches_for(10, rich.capacity_permille()) > batches_for(10, poor.capacity_permille())
        );
    }
    #[test]
    fn unfunded_services_decay_and_funded_ones_grow() {
        let mut s = Society::for_tier(2);
        s.set_shares(0, 0, 0).unwrap();
        let before = s;
        for _ in 0..365 {
            s.fund(1_000, 10_000, 1_000);
        }
        assert!(s.skills < before.skills && s.health < before.health);
        let mut g = Society::for_tier(0);
        let start = g.skills;
        for _ in 0..365 {
            let day = g.fund(1_000, 1_000, 1_000);
            assert!(day.diverted > 0 && day.diverted < day.spent);
        }
        assert!(g.skills > start);
        assert!(g.set_shares(600, 300, 200).is_err());
    }
}
