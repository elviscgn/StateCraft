//! Companies: private owners of installed levels.
//!
//! Each country's firms still share one enterprise account for wages, inputs and
//! sales. What a [`Company`] adds is ownership: who paid for a level, and so who
//! receives its operating profit. A level no company owns belongs to the state.
//!
//! - **Domestic investors** spend enterprise cash above a working reserve on the most
//!   profitable project at home. Construction pay goes to local households.
//! - **Household savings** above a cushion buy projects at home too.
//!
//! Nobody invests abroad: every company belongs to the country holding its province.
//!
//! Profit is a level's share of its province's batches at today's prices, less its
//! wages and inputs. No profit, price or demand is invented.
use crate::*;
use serde::{Deserialize, Serialize};

/// A province's private projects by industry: (cost, score) when viable.
pub type Candidates = [Option<(Money, Money)>; INDUSTRY_COUNT];

/// Days of today's operating margin a private project must repay its cost within.
pub const PAYBACK_DAYS: Money = 365;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Company {
    /// The investor's country.
    pub home: CountryId,
    pub province: ProvinceId,
    pub industry: Industry,
    /// Completed levels; projects under construction are paid but not yet counted.
    pub levels: u16,
    pub invested: Money,
    pub profit_month: Money,
    /// Operating profit in the last completed month.
    pub profit_last: Money,
    /// Lifetime profit sent home from abroad.
    pub repatriated: Money,
}
impl Company {
    pub fn name(&self, w: &World) -> String {
        format!(
            "{} {}",
            w.countries[self.home.0 as usize].name,
            self.industry.recipe().name.to_lowercase()
        )
    }
    pub fn foreign(&self, w: &World) -> bool {
        w.provinces[self.province.0 as usize].owner != self.home
    }
}
/// Levels of `industry` in `province` that companies own.
pub fn private_levels(w: &World, province: ProvinceId, industry: Industry) -> u16 {
    w.companies
        .iter()
        .filter(|c| c.province == province && c.industry == industry)
        .map(|c| c.levels)
        .sum()
}
/// Operating margin of one batch for an owner's labour productivity at market prices.
pub fn batch_margin(w: &World, industry: Industry, owner: CountryId) -> Money {
    let r = industry.recipe_on(w.map);
    let labour = w.countries[owner.0 as usize].labour();
    let prices = &w.market.prices;
    Money::from(r.output_amount) * prices[r.output.index()]
        - crate::economy::batch_pay(r.workers, labour, w.countries[owner.0 as usize].wage)
        - r.inputs
            .iter()
            .map(|&(g, q)| Money::from(q) * prices[g])
            .sum::<Money>()
}
/// Months of closing quotes an investor averages over.
pub const EXPECTATION_MONTHS: usize = 12;
/// The price an investor counts on for each good: today's quote or its average
/// over the last [`EXPECTATION_MONTHS`] monthly closes (today included),
/// whichever is lower. A works takes months to years to build, so one built for
/// a spike would open into the glut that followed it.
pub fn expected_prices(w: &World) -> PerGood<Money> {
    let mut out = w.market.prices;
    let months: Vec<&PerGood<Money>> = w
        .history
        .iter()
        .rev()
        .take(EXPECTATION_MONTHS)
        .map(|m| &m.prices)
        .collect();
    for g in Good::ALL {
        let sum: Money = months.iter().map(|p| p[g]).sum::<Money>() + w.market.prices[g];
        let mean = sum / (months.len() as Money + 1);
        out[g] = out[g].min(mean);
    }
    out
}
/// [`batch_margin`] with the output at its expected price ([`expected_prices`])
/// and inputs at today's quotes: what investment decisions use.
pub fn expected_margin(
    w: &World,
    industry: Industry,
    owner: CountryId,
    expected: &PerGood<Money>,
) -> Money {
    let r = industry.recipe_on(w.map);
    let out = r.output.index();
    batch_margin(w, industry, owner)
        - Money::from(r.output_amount) * (w.market.prices[out] - expected[out])
}
/// Removes materials from the first warehouse of `owner` that holds them all, or
/// from the national stock without provincial inventory.
pub(crate) fn take_materials(w: &mut World, owner: CountryId, need: Inventory) -> bool {
    let enough = |stock: &Inventory| stock.iter().zip(need).all(|(s, n)| *s >= n);
    let taken = if let Some(f) = &mut w.local_freight {
        let Some(province) = f
            .warehouses()
            .iter()
            .find(|h| h.owner == owner && enough(&h.stock))
            .map(|h| h.province)
        else {
            return false;
        };
        let stock = &mut f.warehouse_mut(province).expect("found").stock;
        for (s, n) in stock.iter_mut().zip(need) {
            *s -= n;
        }
        true
    } else {
        let stock = &mut w.countries[owner.0 as usize].stock;
        if !enough(stock) {
            return false;
        }
        for (s, n) in stock.iter_mut().zip(need) {
            *s -= n;
        }
        true
    };
    for (total, n) in w.ledger.construction.iter_mut().zip(need) {
        *total += u64::from(n);
    }
    taken
}

impl Simulation {
    /// Scores a private project by margin, demand and idle labour; 0 if not viable.
    pub(crate) fn private_score(
        &self,
        p: &Province,
        industry: Industry,
        cost: Money,
        expected: &PerGood<Money>,
    ) -> Money {
        let w = &self.world;
        let r = industry.recipe_on(w.map);
        let g = r.output.index();
        let margin = expected_margin(w, industry, p.owner, expected);
        if margin <= 0 {
            return 0;
        }
        // Workers are not a limit: a plant hires the crews it runs (see `produce`).
        if p.energy_used + r.energy * 4 > if w.day == 0 { p.energy } else { p.power_output } {
            return 0;
        }
        let stock = w.province_stock(p.id);
        if !r.inputs.iter().all(|&(g, input)| stock[g] >= input * 4) {
            return 0;
        }
        // Unsold output in the province means the market is already served.
        if p.status[industry.index()] == Bottleneck::Storage
            || p.status[industry.index()] == Bottleneck::Demand
        {
            return 0;
        }
        let ci = p.owner.0 as usize;
        let home = self.scratch.targets[ci][g].saturating_sub(w.country_stock(p.owner)[g] as u32);
        // Standing import orders abroad are demand investors can see.
        let backlog = self.import_backlog(p.owner)[g].min(u64::from(u32::MAX)) as u32;
        let world = (w.market.demand[g].saturating_sub(w.market.traded[g]) + backlog) / 8;
        let demand = (home + world + 1).min(r.output_amount * 4);
        // Investors want their money back within [`PAYBACK_DAYS`] at today's
        // margin, counting only the batches demand would take. Corruption is
        // investment risk: they expect to lose its share of the returns to
        // bribes and expropriation, so weak institutions deter investment until
        // governance improves.
        let batches = Money::from(demand.div_ceil(r.output_amount));
        let honest = Money::from(
            w.countries[ci]
                .society
                .institutions
                .min(crate::society::PPM),
        );
        let honest = if w.countries[ci].society.active {
            honest
        } else {
            Money::from(crate::society::PPM)
        };
        let returns = margin * batches * honest / Money::from(crate::society::PPM);
        if returns * PAYBACK_DAYS < cost {
            return 0;
        }
        let score =
            Money::from(demand) * margin * honest / Money::from(crate::society::PPM) * 100 / cost;
        if industry.source() == Source::Works && w.park_space(p.id) > 0 {
            score * 2
        } else {
            score
        }
    }

    /// Buys a private project: construction pay to the host's households, materials
    /// at market price from the host's firms, a priority subsidy from the treasury.
    /// `savings` projects are paid by the investor's households (savers buying
    /// shares); the others by its firms' retained cash.
    fn start_private(
        &mut self,
        investor: CountryId,
        province: ProvinceId,
        industry: Industry,
        savings: bool,
    ) {
        let w = &mut self.world;
        let build = Build::Industry(industry);
        let Ok(cost) = w.build_check(investor, province, build) else {
            return;
        };
        let host = w.provinces[province.0 as usize].owner;
        let needed = build.materials_on(
            w.map,
            w.provinces[province.0 as usize].industries[industry.index()],
        );
        let materials: Money = needed
            .iter()
            .enumerate()
            .map(|(g, q)| Money::from(*q) * w.market.prices[g])
            .sum();
        let (hi, ii) = (host.0 as usize, investor.0 as usize);
        let subsidy = if w.countries[hi].policy.priority == Some(industry) {
            (cost * crate::policy::SUBSIDY / 1_000).min(w.countries[hi].treasury / 2)
        } else {
            0
        };
        let share = cost - subsidy;
        if !savings {
            if w.countries[ii].industry_cash < share {
                return;
            }
            w.countries[ii].industry_cash -= share;
        } else {
            if w.countries[ii].household_cash < share + materials {
                return;
            }
            w.countries[ii].household_cash -= share + materials;
            w.countries[hi].industry_cash += materials;
        }
        w.countries[hi].treasury -= subsidy;
        w.countries[hi].household_cash += cost;
        w.countries[hi].report.private_investment += cost;
        for (g, q) in needed.into_iter().enumerate() {
            if let Some(f) = &mut w.local_freight {
                f.warehouse_mut(province).expect("checked").stock[g] -= q;
            } else {
                w.countries[hi].stock[g] -= q;
            }
            w.ledger.construction[g] += u64::from(q);
        }
        w.provinces[province.0 as usize].construction = Some(Construction {
            build,
            days_left: build.days_on(w.map),
            investor: Some(investor),
        });
        if let Some(c) = w
            .companies
            .iter_mut()
            .find(|c| c.home == investor && c.province == province && c.industry == industry)
        {
            c.invested += cost;
        } else {
            w.companies.push(Company {
                home: investor,
                province,
                industry,
                levels: 0,
                invested: cost,
                profit_month: 0,
                profit_last: 0,
                repatriated: 0,
            });
        }
    }

    /// Every province's private projects this week, as (cost, score) by industry:
    /// what [`Self::private_score`] rates them. Computed once per
    /// weekly pass instead of once per investor, which made the scan quadratic.
    pub(crate) fn project_candidates(&self) -> Vec<Candidates> {
        let expected = expected_prices(&self.world);
        self.world
            .provinces
            .iter()
            .map(|p| {
                Industry::ALL.map(|i| {
                    // These projects cannot score positively; do not format a
                    // construction/materials rejection for each ineligible site.
                    if p.construction.is_some()
                        || expected_margin(&self.world, i, p.owner, &expected) <= 0
                    {
                        return None;
                    }
                    let cost = self
                        .world
                        .build_check(p.owner, p.id, Build::Industry(i))
                        .ok()?;
                    let score = self.private_score(p, i, cost, &expected);
                    (score > 0).then_some((cost, score))
                })
            })
            .collect()
    }

    /// Weekly: each country's firms reinvest enterprise cash above a reserve at home.
    pub(crate) fn invest_private(&mut self, home: &mut [Candidates]) {
        let led = self.led_country();
        for ci in 0..self.world.countries.len() {
            if led == Some(CountryId(ci as u16)) {
                continue;
            }
            let c = &self.world.countries[ci];
            let reserve = self.scratch.capital_target.get(ci).copied().unwrap_or(0) * 2;
            let budget = c.industry_cash - reserve;
            // A project that passes the test but costs more than firms hold
            // may be part-funded by a business loan from households' savings.
            // Firms in overdraft or below their reserve do not borrow: the loan
            // would cover the shortfall, not the project.
            let credit = if budget >= 0
                && self.world.map == MapKind::Earth
                && self.world.provincial_campaign()
            {
                crate::credit::room(&self.world, CountryId(ci as u16), LoanKind::Business)
            } else {
                0
            };
            let c = &self.world.countries[ci];
            if budget.max(0) + credit < 600 {
                continue;
            }
            let mut best: Option<(Money, ProvinceId, Industry, Money)> = None;
            for p in self
                .world
                .provinces
                .iter()
                .filter(|p| p.owner.0 as usize == ci)
            {
                for i in Industry::ALL {
                    let Some((cost, mut score)) = home[p.id.0 as usize][i.index()] else {
                        continue;
                    };
                    if cost > budget.max(0) + credit {
                        continue;
                    }
                    if c.policy.priority == Some(i) {
                        score = score * 3 / 2;
                    }
                    if best.is_none_or(|b| score > b.0) {
                        best = Some((score, p.id, i, cost));
                    }
                }
            }
            if let Some((_, province, industry, cost)) = best {
                let short = cost - budget.max(0);
                if short > 0
                    && crate::credit::borrow(
                        &mut self.world,
                        CountryId(ci as u16),
                        LoanKind::Business,
                        short.max(crate::credit::MIN_LOAN),
                    )
                    .is_err()
                {
                    continue;
                }
                self.start_private(CountryId(ci as u16), province, industry, false);
                home[province.0 as usize] = [None; INDUSTRY_COUNT];
            }
        }
    }

    /// Weekly: household savings above a cushion buy the best project at home.
    pub(crate) fn invest_savings(&mut self, home: &mut [Candidates]) {
        let n = self.world.countries.len();
        let led = self.led_country();
        for ii in 0..n {
            let investor = CountryId(ii as u16);
            if led == Some(investor) {
                continue;
            }
            let c = &self.world.countries[ii];
            let purchase_intentions = c.purchase_plans.iter().sum::<Money>() / 100;
            let spare = c.household_cash
                - purchase_intentions
                - Money::from(self.scratch.population[ii]) * 10;
            // Two percent of spare savings a week: about two-thirds a year at most.
            let budget = spare / 50;
            if budget < 500 {
                continue;
            }
            let mut best: Option<(Money, ProvinceId, Industry)> = None;
            for p in self.world.provinces.iter().filter(|p| p.owner == investor) {
                for i in Industry::ALL {
                    let Some((cost, mut score)) = home[p.id.0 as usize][i.index()] else {
                        continue;
                    };
                    if cost > budget {
                        continue;
                    }
                    if c.policy.priority == Some(i) {
                        score = score * 3 / 2;
                    }
                    if best.is_none_or(|b| score > b.0) {
                        best = Some((score, p.id, i));
                    }
                }
            }
            if let Some((_, province, industry)) = best {
                self.start_private(investor, province, industry, true);
                home[province.0 as usize] = [None; INDUSTRY_COUNT];
            }
        }
    }

    /// Daily: shares each country's realised operating profit (sales and exports
    /// less imports, wages, tax and tariffs) among the owners of today's output, by
    /// output value. It stays for the national dividend. Losses are booked but not charged to anyone.
    pub(crate) fn company_profits(&mut self) {
        let w = &mut self.world;
        let n = w.countries.len();
        let mut output = vec![0 as Money; n];
        for p in &w.provinces {
            for i in Industry::ALL {
                let r = i.recipe_on(w.map);
                output[p.owner.0 as usize] += Money::from(p.last_batches[i.index()])
                    * Money::from(r.output_amount)
                    * w.market.prices[r.output.index()];
            }
        }
        let profit: Vec<Money> = w
            .countries
            .iter()
            .map(|c| {
                let r = &c.report;
                r.sales + r.exports - r.imports - r.wages - r.tax - r.tariffs - r.storage_costs
            })
            .collect();
        for index in 0..w.companies.len() {
            let co = &w.companies[index];
            let p = &w.provinces[co.province.0 as usize];
            let total = Money::from(p.industries[co.industry.index()]);
            let host = p.owner.0 as usize;
            if total == 0 || co.levels == 0 || output[host] == 0 {
                continue;
            }
            let r = co.industry.recipe_on(w.map);
            let batches = p.industry_batches(co.industry);
            let value = Money::from(batches)
                * Money::from(r.output_amount)
                * w.market.prices[r.output.index()]
                * Money::from(co.levels)
                / total;
            let earned = profit[host] * value / output[host];
            w.companies[index].profit_month += earned;
        }
    }

    /// The country a person is leading, whose factories are theirs alone.
    fn led_country(&self) -> Option<CountryId> {
        // Older saves lead a country without having recorded the choice.
        let w = &self.world;
        (w.map == MapKind::Earth)
            .then(|| w.countries.iter().find(|c| !c.ai).map(|c| c.id))
            .flatten()
    }

    /// Nobody builds in the led country but its leader. A project a company has
    /// already paid for opens at once instead of holding the site, and company
    /// levels pass to the state. Only ownership changes.
    pub(crate) fn take_over_private_works(&mut self) {
        let Some(led) = self.led_country() else {
            return;
        };
        for index in 0..self.world.provinces.len() {
            let p = &self.world.provinces[index];
            if p.owner == led
                && p.construction
                    .as_ref()
                    .is_some_and(|j| j.investor.is_some())
            {
                self.finish_project(index);
            }
        }
        let w = &mut self.world;
        let provinces = &w.provinces;
        w.companies
            .retain(|c| provinces[c.province.0 as usize].owner != led);
    }

    /// Month end: a company belongs to the country holding its province. Companies
    /// left foreign-owned by an older save or a conquest pass to that country. Only
    /// ownership changes: no money or goods move.
    pub(crate) fn localise_companies(&mut self) {
        let w = &mut self.world;
        if !w.companies.iter().any(|c| c.foreign(w)) {
            return;
        }
        let owners: Vec<CountryId> = w.provinces.iter().map(|p| p.owner).collect();
        let mut merged: Vec<Company> = Vec::with_capacity(w.companies.len());
        let mut found = std::collections::BTreeMap::new();
        for mut company in std::mem::take(&mut w.companies) {
            company.home = owners[company.province.0 as usize];
            let key = (company.home.0, company.province.0, company.industry.index());
            match found.get(&key) {
                Some(&at) => {
                    let into: &mut Company = &mut merged[at];
                    into.levels += company.levels;
                    into.invested += company.invested;
                    into.profit_month += company.profit_month;
                    into.profit_last += company.profit_last;
                    into.repatriated += company.repatriated;
                }
                None => {
                    found.insert(key, merged.len());
                    merged.push(company);
                }
            }
        }
        w.companies = merged;
        for p in &mut w.provinces {
            if let Some(job) = &mut p.construction
                && job.investor.is_some()
            {
                job.investor = Some(p.owner);
            }
        }
    }
}

impl World {
    /// Unoccupied serviced private-plant levels. Parks change site preference,
    /// never produce a factory, income or a bypass around paid construction.
    pub fn park_space(&self, province: ProvinceId) -> u32 {
        let p = &self.provinces[province.0 as usize];
        if p.road_access == 0 || p.energy == 0 || (self.day > 0 && p.power_output == 0) {
            return 0;
        }
        let used: u32 = self
            .companies
            .iter()
            .filter(|c| c.province == province && c.industry.source() == Source::Works)
            .map(|c| u32::from(c.levels))
            .sum();
        (u32::from(p.industrial_parks) * 8).saturating_sub(used)
    }
}

#[cfg(test)]
mod expectation_tests {
    use super::*;
    #[test]
    fn investors_count_on_the_lower_of_a_spike_and_its_year() {
        let mut w = crate::small_world();
        let g = Good::Steel;
        // A year at 10, then a spike to 100: investors expect about the year.
        for day in 0..12 {
            let mut prices = w.market.prices;
            prices[g] = 10;
            w.history.push(crate::history::Snapshot {
                day,
                prices,
                produced: vec![],
                exported: vec![],
                output: vec![],
                value_added: vec![],
                real_value_added: vec![],
                population: vec![],
                treasury: vec![],
            });
        }
        w.market.prices[g] = 100;
        assert_eq!(expected_prices(&w)[g], (10 * 12 + 100) / 13);
        // A slump is taken at today's quote, not the better past.
        w.market.prices[g] = 5;
        assert_eq!(expected_prices(&w)[g], 5);
        // The margin moves by exactly the output priced lower.
        let i = Industry(g);
        let owner = w.countries[0].id;
        w.market.prices[g] = 100;
        let expected = expected_prices(&w);
        let out = Money::from(i.recipe_on(w.map).output_amount);
        assert_eq!(
            expected_margin(&w, i, owner, &expected),
            batch_margin(&w, i, owner) - out * (100 - expected[g])
        );
    }
}

#[cfg(test)]
mod park_tests {
    use super::*;
    #[test]
    fn parks_raise_private_site_preference_without_granting_plants() {
        let mut w = small_world();
        for c in &mut w.countries {
            c.ai = false;
            c.trade_open = false;
        }
        for p in &mut w.provinces {
            p.industries.fill(0);
            p.road_access = 1;
        }
        let mut s = Simulation::new(w);
        s.step();
        let before = s.world.total_money();
        let mut candidate = None;
        for p in &s.world.provinces {
            for i in Industry::ALL
                .into_iter()
                .filter(|i| i.source() == Source::Works)
            {
                let score = s.private_score(p, i, 1, &expected_prices(&s.world));
                if score > 0 {
                    candidate = Some((p.id, i, score));
                    break;
                }
            }
            if candidate.is_some() {
                break;
            }
        }
        let (id, industry, bare) =
            candidate.expect("fixture offers a viable private works project");
        let installed = s.world.provinces[id.0 as usize].industries;
        s.world.provinces[id.0 as usize].industrial_parks = 1;
        assert_eq!(
            s.private_score(
                &s.world.provinces[id.0 as usize],
                industry,
                1,
                &expected_prices(&s.world)
            ),
            bare * 2
        );
        assert_eq!(s.world.provinces[id.0 as usize].industries, installed);
        assert_eq!(s.world.total_money(), before);
    }
}
