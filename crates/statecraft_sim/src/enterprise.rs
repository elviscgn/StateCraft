//! Companies: private owners of installed levels.
//!
//! Each country's firms still share one enterprise account for wages, inputs and
//! sales. What a [`Company`] adds is ownership: who paid for a level, and so who
//! receives its operating profit. A level no company owns belongs to the state.
//!
//! - **Domestic investors** spend enterprise cash above a working reserve on the most
//!   profitable project at home. Construction pay goes to local households.
//! - **Foreign investors** are countries with large household savings. They build
//!   where the host welcomes foreign companies, labour is idle and the margin is
//!   good, paying local construction pay and buying the host's materials. Their
//!   levels' profits are sent home each day; the jobs, output and tax stay.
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
    pub(crate) fn private_score(&self, p: &Province, industry: Industry, cost: Money) -> Money {
        let w = &self.world;
        let r = industry.recipe_on(w.map);
        let g = r.output.index();
        let margin = batch_margin(w, industry, p.owner);
        if margin <= 0 {
            return 0;
        }
        let labour = w.countries[p.owner.0 as usize].labour();
        let crew = crate::society::workers_per_batch(r.workers, labour);
        let free = self.scratch.workers[p.id.0 as usize].saturating_sub(p.workers_used);
        if free < crew * 4
            || p.energy_used + r.energy * 4 > if w.day == 0 { p.energy } else { p.power_output }
        {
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
        let world = w.market.demand[g].saturating_sub(w.market.traded[g]) / 8;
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
        let know_how = if w.provinces[province.0 as usize].owner == investor {
            0
        } else {
            crate::geopolitics::KNOW_HOW
        };
        let Ok(cost) = w.build_check(investor, province, build, know_how) else {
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
        if host == w.player() && investor != host {
            let text = format!(
                "{} company is building {} in {}",
                w.countries[ii].name,
                industry.recipe().name.to_lowercase(),
                w.provinces[province.0 as usize].name
            );
            crate::geopolitics::news(w, text);
        }
    }

    /// Every province's private projects this week, as (cost, score) by industry:
    /// what [`Self::private_score`] rates them, which does not depend on who
    /// invests. `know_how` is what a foreign company brings. Computed once per
    /// weekly pass instead of once per investor, which made the scan quadratic.
    pub(crate) fn project_candidates(&self, know_how: u32) -> Vec<Candidates> {
        self.world
            .provinces
            .iter()
            .map(|p| {
                Industry::ALL.map(|i| {
                    // These projects cannot score positively; do not format a
                    // construction/materials rejection for each ineligible site.
                    if p.construction.is_some() || batch_margin(&self.world, i, p.owner) <= 0 {
                        return None;
                    }
                    let cost = self
                        .world
                        .build_check(p.owner, p.id, Build::Industry(i), know_how)
                        .ok()?;
                    let score = self.private_score(p, i, cost);
                    (score > 0).then_some((cost, score))
                })
            })
            .collect()
    }

    /// Weekly: each country's firms reinvest enterprise cash above a reserve at home.
    pub(crate) fn invest_private(&mut self, home: &mut [Candidates]) {
        for ci in 0..self.world.countries.len() {
            let c = &self.world.countries[ci];
            let reserve = self.scratch.capital_target.get(ci).copied().unwrap_or(0) * 2;
            let budget = c.industry_cash - reserve;
            if budget < 600 {
                continue;
            }
            let mut best: Option<(Money, ProvinceId, Industry)> = None;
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
                self.start_private(CountryId(ci as u16), province, industry, false);
                home[province.0 as usize] = [None; INDUSTRY_COUNT];
            }
        }
    }

    /// Weekly: household savings above a cushion buy the best project at home or
    /// abroad. Home projects are preferred (savers know their own market, and
    /// foreign ventures need managers: half of full national skills), so savings
    /// build domestic companies first and go abroad when returns there are
    /// clearly better.
    pub(crate) fn invest_foreign(&mut self, home: &mut [Candidates], foreign: &mut [Candidates]) {
        let n = self.world.countries.len();
        for ii in 0..n {
            let investor = CountryId(ii as u16);
            let c = &self.world.countries[ii];
            let abroad = !c.society.active || c.society.skills >= 500_000;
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
            for p in &self.world.provinces {
                let host = p.owner;
                let hc = &self.world.countries[host.0 as usize];
                let domestic = host == investor;
                if !domestic
                    && (!abroad
                        || !hc.policy.foreign_investment
                        || !crate::policy::may_trade(&self.world, investor, host)
                        || crate::geopolitics::relation(&self.world, investor, host) < -20)
                {
                    continue;
                }
                let table = if domestic { &home } else { &foreign };
                for i in Industry::ALL {
                    let Some((cost, mut score)) = table[p.id.0 as usize][i.index()] else {
                        continue;
                    };
                    if cost > budget {
                        continue;
                    }
                    // Home preference: a domestic project needs half the return.
                    if domestic {
                        score *= 2;
                    }
                    if hc.policy.priority == Some(i) {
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
                foreign[province.0 as usize] = [None; INDUSTRY_COUNT];
            }
        }
    }

    /// Daily: shares each country's realised operating profit (sales and exports
    /// less imports, wages, tax and tariffs) among the owners of today's output, by
    /// output value. Foreign owners' shares are sent home; the rest stays for the
    /// national dividend. Losses are booked but not charged to anyone.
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

    /// Month end: foreign companies send home their month's net profit (losses
    /// netted against gains), paid only from host enterprise cash above its
    /// working reserve, so repatriation can never starve the host's firms.
    pub(crate) fn repatriate(&mut self) {
        let w = &mut self.world;
        for index in 0..w.companies.len() {
            let co = &w.companies[index];
            let host = w.provinces[co.province.0 as usize].owner;
            let home = co.home;
            if home == host || co.profit_month <= 0 {
                continue;
            }
            let reserve = self
                .scratch
                .capital_target
                .get(host.0 as usize)
                .copied()
                .unwrap_or(0);
            let hc = &mut w.countries[host.0 as usize];
            let sent = co.profit_month.min((hc.industry_cash - reserve).max(0));
            if sent == 0 {
                continue;
            }
            hc.industry_cash -= sent;
            hc.report.repatriated += sent;
            let ic = &mut w.countries[home.0 as usize];
            ic.household_cash += sent;
            ic.report.foreign_income += sent;
            w.companies[index].repatriated += sent;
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
                let score = s.private_score(p, i, 1);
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
            s.private_score(&s.world.provinces[id.0 as usize], industry, 1),
            bare * 2
        );
        assert_eq!(s.world.provinces[id.0 as usize].industries, installed);
        assert_eq!(s.world.total_money(), before);
    }
}
