use crate::*;
use std::time::{Duration, Instant};

const BATCHES_PER_LEVEL: u32 = 4;
pub(crate) const WAGE: Money = 2;
pub(crate) fn wage_per_batch(workers: u32) -> Money {
    Money::from(workers) * WAGE
}
/// A batch's wage bill at a national wage level (permille), never below one Crown.
pub fn wage_bill(workers: u32, level: u32) -> Money {
    ((Money::from(workers) * WAGE * Money::from(level) + 999) / 1_000).max(1)
}
pub const WAGE_RANGE: (u32, u32) = (50, 5_000);
/// The lowest wage people accept, permille of base: subsistence (5%) for unskilled
/// labour, rising with national skills because trained workers have other
/// options. A fully skilled workforce will not work below 45% of base.
pub fn reservation_wage(society: &crate::Society) -> u32 {
    if !society.active {
        return WAGE_RANGE.0;
    }
    WAGE_RANGE.0 + society.skills.min(crate::society::PPM) / 2_500
}
/// Missed maintenance rounds after which an idle level is scrapped (one year).
pub const NEGLECT_ROUNDS: u8 = 3;
/// Days between maintenance rounds: a tonne of tools per installed level.
pub const MAINTENANCE_DAYS: u64 = 120;
#[derive(Default)]
pub(crate) struct Scratch {
    /// Enterprise cash each country's firms keep for wages and food imports.
    pub(crate) capital_target: Vec<Money>,
    pub(crate) incoming: Vec<Inventory>,
    pub(crate) output: Vec<Inventory>,
    pub(crate) local_output: Vec<Inventory>,
    pub(crate) local_committed: Vec<[u64; GOOD_COUNT]>,
    pub(crate) targets: Vec<Inventory>,
    pub(crate) offers: Vec<Inventory>,
    pub(crate) bids: Vec<Inventory>,
    pub(crate) workers: Vec<u32>,
    pub(crate) population: Vec<u32>,
    pub(crate) local_population: Vec<u32>,
    pub(crate) provincial_incoming: Vec<Inventory>,
    pub(crate) provincial_targets: Vec<Inventory>,
    pub(crate) routes: Vec<Option<usize>>,
}

/// Wall-clock diagnostics live outside the saved, deterministic World.
#[derive(Clone, Copy, Debug, Default)]
pub struct StepTimings {
    pub production: Duration,
    pub market: Duration,
    pub total: Duration,
}

pub struct Simulation {
    pub world: World,
    pub(crate) scratch: Scratch,
    pub timings: StepTimings,
    /// Land borders between provinces: geography, computed once when first needed.
    adjacency: std::sync::OnceLock<Vec<Vec<ProvinceId>>>,
}

impl Default for Simulation {
    fn default() -> Self {
        Self::new(small_world())
    }
}

impl Simulation {
    pub fn new(world: World) -> Self {
        Self {
            world,
            scratch: Scratch::default(),
            timings: StepTimings::default(),
            adjacency: std::sync::OnceLock::new(),
        }
    }
    pub(crate) fn adjacency(&self) -> &[Vec<ProvinceId>] {
        self.adjacency
            .get_or_init(|| crate::province_adjacency(&self.world.provinces))
    }

    /// Commands apply between days. Player and AI call this same validated boundary.
    pub fn command(&mut self, command: Command) -> Result<(), String> {
        match command {
            Command::SetAutoFreight { actor, enabled } => {
                self.world
                    .local_freight
                    .as_mut()
                    .ok_or("No provincial inventory")?
                    .set_automatic(actor, enabled)?;
            }

            Command::SetLocalLink { actor, link, open } => {
                self.world
                    .local_freight
                    .as_mut()
                    .ok_or("Local logistics is not enabled")?
                    .set_link_open(actor, link, open)?;
            }
            Command::UpgradeLocalLink { actor, link } => {
                // A small direct-corridor expansion: paid immediately at endpoint A.
                // No geometry, vehicles or automatic routing is implied.
                let freight = self
                    .world
                    .local_freight
                    .as_ref()
                    .ok_or("Local logistics is not enabled")?;
                let route = freight.owned_link(actor, link)?;
                if route.capacity > 998 {
                    return Err("Freight expansion limit reached".into());
                }
                let at = route.a;
                let stock = freight
                    .warehouses()
                    .iter()
                    .find(|w| w.province == at)
                    .expect("endpoint")
                    .stock;
                let country = self
                    .world
                    .countries
                    .get_mut(actor.0 as usize)
                    .ok_or("Unknown country")?;
                if country.treasury < 300
                    || stock[Good::Steel.index()] < 2
                    || stock[Good::Tools.index()] < 1
                {
                    return Err(
                        "Expansion needs 300 Crowns, 2 steel and 1 tool at endpoint A".into(),
                    );
                }
                country.treasury -= 300;
                country.industry_cash += 300;
                let freight = self.world.local_freight.as_mut().expect("local");
                for (good, amount) in [(Good::Steel, 2), (Good::Tools, 1)] {
                    freight.warehouse_mut(at).expect("endpoint").stock[good.index()] -= amount;
                    self.world.ledger.construction[good.index()] += u64::from(amount);
                }
                freight.expand_link(link);
            }

            Command::SetPublicServices {
                actor,
                education,
                healthcare,
                governance,
            } => {
                self.world
                    .countries
                    .get_mut(actor.0 as usize)
                    .ok_or("Unknown country")?
                    .society
                    .set_shares(education, healthcare, governance)?;
            }
            Command::SetPolicy {
                actor,
                tax,
                spending_days,
                tariff,
                foreign_investment,
                priority,
            } => {
                let n = self.world.countries.len();
                let c = self
                    .world
                    .countries
                    .get_mut(actor.0 as usize)
                    .ok_or("Unknown country")?;
                let mut policy = c.policy.clone();
                policy.tax = tax;
                policy.spending_days = spending_days;
                policy.tariff = tariff;
                policy.foreign_investment = foreign_investment;
                policy.priority = priority;
                policy.validate(n)?;
                c.policy = policy;
            }
            Command::OpenLane { actor, partner } => self.open_lane(actor, partner)?,
            Command::ExpandLane { actor, route } => self.expand_lane(actor, route)?,
            Command::Diplomacy { actor, target, act } => self.diplomacy(actor, target, act)?,
            Command::Recruit { actor, divisions } => self.recruit(actor, divisions)?,
            Command::SetTrade { actor, open } => {
                if self.world.local_freight.is_some() && !self.world.provincial_campaign() {
                    return Err(
                        "International trade is unavailable in the local logistics scenario".into(),
                    );
                }
                self.world
                    .countries
                    .get_mut(actor.0 as usize)
                    .ok_or("Unknown country")?
                    .trade_open = open;
            }
            Command::Demolish {
                actor,
                province,
                build,
            } => {
                let p = self
                    .world
                    .provinces
                    .get_mut(province.0 as usize)
                    .ok_or("Unknown province")?;
                if p.owner != actor {
                    return Err("You can demolish only in your own territory".into());
                }
                if p.construction.is_some() {
                    return Err(
                        "Finish the current project before demolishing works in this province"
                            .into(),
                    );
                }
                match build {
                    Build::Industry(i) => {
                        if p.industries[i.index()] == 0 {
                            return Err("No installed facility of this type".into());
                        }
                        if p.industries[i.index()]
                            <= crate::enterprise::private_levels(&self.world, province, i)
                        {
                            return Err("These works are privately owned".into());
                        }
                        let p = &mut self.world.provinces[province.0 as usize];
                        p.industries[i.index()] -= 1;
                    }
                    Build::Grid => {
                        if p.grid_level == 0 || p.energy < 24 {
                            return Err("No installed grid capacity to remove".into());
                        }
                        p.grid_level -= 1;
                        p.energy -= 24;
                    }
                }
            }
            Command::Build {
                actor,
                province,
                build,
            } => {
                let price = self.world.build_quote(actor, province, build)?;
                let c = &mut self.world.countries[actor.0 as usize];
                c.treasury -= price;
                // Aggregate domestic contractors are included in the enterprise account.
                c.industry_cash += price;
                for (g, material) in build.materials().into_iter().enumerate() {
                    if let Some(freight) = &mut self.world.local_freight {
                        freight
                            .warehouse_mut(province)
                            .expect("validated warehouse")
                            .stock[g] -= material;
                    } else {
                        c.stock[g] -= material;
                    }
                    self.world.ledger.construction[g] += u64::from(material);
                }
                self.world.provinces[province.0 as usize].construction = Some(Construction {
                    build,
                    days_left: BUILD_DAYS,
                    investor: None,
                });
            }
        }
        Ok(())
    }

    /// Validated internal shipment between warehouses of the same country.
    pub fn dispatch_local(
        &mut self,
        actor: CountryId,
        from: ProvinceId,
        to: ProvinceId,
        good: Good,
        amount: u32,
    ) -> Result<(), String> {
        if self.world.besieged(from) || self.world.besieged(to) {
            return Err("The province is under siege".into());
        }
        if let Some(f) = &self.world.local_freight {
            let warehouse = f
                .warehouses()
                .iter()
                .find(|w| w.province == to)
                .ok_or("Unknown destination")?;
            if u64::from(warehouse.stock[good.index()])
                + self.world.province_incoming(to, good)
                + u64::from(amount)
                > u64::from(warehouse.capacity)
            {
                return Err(
                    "Destination storage reserved by domestic or international cargo".into(),
                );
            }
        }
        self.world
            .local_freight
            .as_mut()
            .ok_or("Local logistics is not enabled")?
            .dispatch(actor, from, to, good, amount)
    }

    pub fn advance(&mut self, days: u32) {
        for _ in 0..days {
            self.step();
        }
    }

    /// One economic day. No wall clock, rendering state or random iteration order enters rules.
    pub fn step(&mut self) {
        if self
            .world
            .local_freight
            .as_ref()
            .is_some_and(|f| f.day() >= crate::provincial_freight::MAX_DAY)
        {
            return;
        }
        let start = Instant::now();
        self.prepare();
        self.arrive();
        if let Some(freight) = &mut self.world.local_freight {
            freight.step().expect("local logistics day limit");
        }
        self.refresh_provincial_incoming();
        self.construct();
        self.plan_targets();
        self.working_capital();
        let production = Instant::now();
        self.produce();
        self.timings.production = production.elapsed();
        // Households buy existing domestic stocks before any goods depart for export.
        if self.world.local_freight.is_some() {
            self.consume_local();
        } else {
            self.consume();
        }
        let market = Instant::now();
        if self.world.local_freight.is_none() || self.world.provincial_campaign() {
            if self.world.provincial_campaign() {
                self.replenish_provinces();
            }
            self.trade();
        }
        self.timings.market = market.elapsed();
        if self.world.map == MapKind::Earth {
            self.inventory_costs();
        }
        self.company_profits();
        self.dividends();
        self.army_upkeep();
        self.fiscal_budget();
        crate::history::tally(&mut self.world);
        let open = self.world.local_freight.is_none() || self.world.provincial_campaign();
        // Campaign rules run on Earth; prototype worlds keep their original economy.
        let earth = self.world.map == MapKind::Earth;
        if open && self.world.day.is_multiple_of(7) {
            self.invest_ai();
            if earth {
                self.invest_lanes();
                self.invest_private();
                self.invest_foreign();
                self.geopolitics_ai();
            }
        }
        if open && self.world.day.is_multiple_of(crate::geopolitics::WAR_TICK) {
            self.fight();
        }
        if self.world.map == MapKind::Earth && self.world.day.is_multiple_of(MAINTENANCE_DAYS) {
            self.maintenance();
        }
        if self.world.day.is_multiple_of(crate::history::MONTH) {
            self.repatriate();
            if earth {
                self.labour_market();
            }
            self.army_maintenance();
            self.relations_month();
            crate::history::snapshot(&mut self.world);
        }
        self.timings.total = start.elapsed();
    }

    fn prepare(&mut self) {
        self.world.day += 1;
        let count = self.world.countries.len();
        for table in [
            &mut self.scratch.incoming,
            &mut self.scratch.output,
            &mut self.scratch.targets,
            &mut self.scratch.offers,
            &mut self.scratch.bids,
        ] {
            table.resize(count, [0; GOOD_COUNT]);
            table.fill([0; GOOD_COUNT]);
        }
        self.scratch.workers.resize(self.world.provinces.len(), 0);
        self.scratch.workers.fill(0);
        self.scratch
            .local_population
            .resize(self.world.provinces.len(), 0);
        self.scratch.local_population.fill(0);
        self.scratch
            .local_output
            .resize(self.world.provinces.len(), [0; GOOD_COUNT]);
        self.scratch.local_output.fill([0; GOOD_COUNT]);
        self.scratch.population.resize(count, 0);
        self.scratch.population.fill(0);
        self.scratch.routes.resize(count * count, None);
        self.scratch.routes.fill(None);
        for (index, route) in self.world.routes.iter().enumerate() {
            let a = route.a.0 as usize;
            let b = route.b.0 as usize;
            self.scratch.routes[a * count + b] = Some(index);
            self.scratch.routes[b * count + a] = Some(index);
        }
        for s in &self.world.settlements {
            self.scratch.workers[s.province.0 as usize] += s.population / 2;
            self.scratch.local_population[s.province.0 as usize] += s.population;
            self.scratch.population
                [self.world.provinces[s.province.0 as usize].owner.0 as usize] += s.population;
        }
        // Soldiers leave the labour force, evenly across the country's provinces.
        for (p, workers) in self.world.provinces.iter().zip(&mut self.scratch.workers) {
            let ci = p.owner.0 as usize;
            let soldiers = self.world.countries[ci].army.divisions;
            let residents = self.scratch.population[ci];
            if soldiers > 0 && residents > 0 {
                *workers = (u64::from(*workers) * u64::from(residents.saturating_sub(soldiers))
                    / u64::from(residents)) as u32;
            }
        }
        for c in &mut self.world.countries {
            c.report = CountryReport::default();
        }
        for r in &mut self.world.routes {
            r.last_volume = 0;
        }
    }

    fn arrive(&mut self) {
        let world = &mut self.world;
        // retain preserves order; existing contracts still arrive after borders close.
        world.shipments.retain(|s| {
            if s.arrives <= world.day {
                if let Some(to) = s.to_province {
                    world
                        .local_freight
                        .as_mut()
                        .expect("provincial trade")
                        .warehouse_mut(to)
                        .expect("validated destination")
                        .stock[s.good.index()] += s.amount;
                } else {
                    world.countries[s.to.0 as usize].stock[s.good.index()] += s.amount;
                }
                false
            } else {
                self.scratch.incoming[s.to.0 as usize][s.good.index()] += s.amount;
                true
            }
        });
    }

    fn construct(&mut self) {
        for p in &mut self.world.provinces {
            let Some(job) = &mut p.construction else {
                continue;
            };
            job.days_left -= 1;
            if job.days_left != 0 {
                continue;
            }
            match job.build {
                Build::Industry(i) => {
                    p.industries[i.index()] += 1;
                    if let Some(home) = job.investor
                        && let Some(c) = self
                            .world
                            .companies
                            .iter_mut()
                            .find(|c| c.home == home && c.province == p.id && c.industry == i)
                    {
                        c.levels += 1;
                    }
                }
                Build::Grid => {
                    p.energy += 24;
                    p.grid_level += 1;
                }
            }
            p.construction = None;
        }
    }

    fn produce(&mut self) {
        // In local mode, national working targets are shared by every province.
        let campaign = self.world.provincial_campaign();
        // Cargo is owned by the sender's country and is counted only once.
        self.scratch
            .local_committed
            .resize(self.world.countries.len(), [0; GOOD_COUNT]);
        self.scratch.local_committed.fill([0; GOOD_COUNT]);
        if let Some(freight) = &self.world.local_freight {
            for warehouse in freight.warehouses() {
                for (total, stock) in self.scratch.local_committed[usize::from(warehouse.owner.0)]
                    .iter_mut()
                    .zip(warehouse.stock)
                {
                    *total += u64::from(stock);
                }
            }
            for cargo in freight.cargo() {
                self.scratch.local_committed[usize::from(cargo.owner.0)][cargo.good.index()] +=
                    u64::from(cargo.quantity);
            }
        }
        // Rotate scarce input/cash priority without privileging an owner or insertion tail.
        let province_count = self.world.provinces.len();
        for offset in 0..province_count {
            let index = (offset + self.world.day as usize % province_count) % province_count;
            let p = &mut self.world.provinces[index];
            p.status.fill(Bottleneck::Idle);
            p.last_batches.fill(0);
            p.energy_used = 0;
            p.workers_used = 0;
            let owner = p.owner.0 as usize;
            let c = &mut self.world.countries[owner];
            let freight = &mut self.world.local_freight;
            let mut plans = [0; INDUSTRY_COUNT];
            let mut causes = [Bottleneck::Idle; INDUSTRY_COUNT];
            // Skills and health set workers per batch; institutions set batches per level.
            let labour = c.society.labour_permille();
            let capacity = c.society.capacity_permille();
            let crew = |i: Industry| crate::society::workers_per_batch(i.recipe().workers, labour);
            let level = c.wage;
            // Prototype worlds keep their original rules.
            let active_society = c.society.active;
            for i in Industry::ALL {
                let r = i.recipe();
                let installed = crate::society::batches_for(p.industries[i.index()], capacity);
                if installed == 0 {
                    continue;
                }
                let mut batches = installed;
                let mut cause = Bottleneck::Operating;
                let mut limit = |amount: u32, reason| {
                    if amount < batches {
                        batches = amount;
                        cause = reason;
                    }
                };
                for g in Good::ALL {
                    let input = r.inputs[g.index()];
                    let stock = freight.as_ref().map_or(c.stock[g.index()], |f| {
                        f.warehouses()
                            .iter()
                            .find(|w| w.province == p.id)
                            .expect("validated warehouse")
                            .stock[g.index()]
                    });
                    if let Some(available) = stock.checked_div(input) {
                        limit(available, Bottleneck::Input(g));
                    }
                }
                if i == Industry::Mine {
                    limit(p.iron_deposit / r.output_amount, Bottleneck::Deposit);
                }
                let output = r.output.index();
                let (committed, capacity) = if let Some(f) = freight.as_ref() {
                    let warehouse = f
                        .warehouses()
                        .iter()
                        .find(|w| w.province == p.id)
                        .expect("validated warehouse");
                    (
                        warehouse.stock[output]
                            + if campaign {
                                self.scratch.provincial_incoming[index][output]
                            } else {
                                f.incoming(p.id, r.output) as u32
                            }
                            + self.scratch.local_output[index][output],
                        warehouse.capacity,
                    )
                } else {
                    (
                        c.stock[output]
                            + self.scratch.incoming[owner][output]
                            + self.scratch.output[owner][output],
                        STOCK_CAPACITY,
                    )
                };
                limit(
                    capacity.saturating_sub(committed) / r.output_amount,
                    Bottleneck::Storage,
                );
                // Firms replenish working buffers and observable export orders, rather than
                // spending their last wages filling a mine's store with unsaleable ore.
                let operating_target = (if campaign {
                    self.scratch.provincial_targets[index][output]
                        + self.scratch.targets[owner][output]
                } else {
                    self.scratch.targets[owner][output]
                } + self.world.market.demand[output]
                    + r.output_amount * 4)
                    .min(STOCK_CAPACITY);
                let demand_committed = if campaign {
                    u64::from(committed)
                } else if freight.is_some() {
                    self.scratch.local_committed[owner][output]
                } else {
                    u64::from(committed)
                };
                limit(
                    (u64::from(operating_target).saturating_sub(demand_committed)
                        / u64::from(r.output_amount)) as u32,
                    Bottleneck::Demand,
                );
                limit(
                    (c.industry_cash / wage_bill(crew(i), level)).min(i64::from(u32::MAX)) as u32,
                    Bottleneck::Cash,
                );
                // Firms stop batches that lose money at world prices: output value
                // below wages plus inputs valued at what they would sell for.
                let prices = &self.world.market.prices;
                let margin = Money::from(r.output_amount) * prices[output]
                    - wage_bill(crew(i), level)
                    - r.inputs
                        .iter()
                        .enumerate()
                        .map(|(g, q)| Money::from(*q) * prices[g])
                        .sum::<Money>();
                if margin < 0 && active_society {
                    limit(0, Bottleneck::Unprofitable);
                }
                plans[i.index()] = batches;
                causes[i.index()] = cause;
            }
            // Inactive, input-starved or fully stocked industries do not reserve
            // fictitious vacancies and power at the expense of viable employers.
            let labour_demand: u32 = Industry::ALL
                .iter()
                .map(|i| plans[i.index()] * crew(*i))
                .sum();
            let energy_demand: u32 = Industry::ALL
                .iter()
                .map(|i| plans[i.index()] * i.recipe().energy)
                .sum();
            for i in Industry::ALL {
                let r = i.recipe();
                let planned = plans[i.index()];
                let mut batches = planned;
                let mut cause = causes[i.index()];
                let mut limit = |amount: u32, reason| {
                    if amount < batches {
                        batches = amount;
                        cause = reason;
                    }
                };
                limit(
                    (u64::from(planned) * u64::from(self.scratch.workers[index])
                        / u64::from(labour_demand.max(1)))
                    .min(u64::from(planned)) as u32,
                    Bottleneck::Labour,
                );
                if r.energy > 0 {
                    limit(planned * p.energy / energy_demand.max(1), Bottleneck::Power);
                }
                limit(
                    (c.industry_cash / wage_bill(crew(i), level)).min(i64::from(u32::MAX)) as u32,
                    Bottleneck::Cash,
                );
                // Every input is removed now; all outputs become available together after planning.
                for (g, input) in r.inputs.into_iter().enumerate() {
                    let used = input * batches;
                    if let Some(f) = freight.as_mut() {
                        f.warehouse_mut(p.id).expect("validated warehouse").stock[g] -= used;
                        self.scratch.local_committed[owner][g] -= u64::from(used);
                    } else {
                        c.stock[g] -= used;
                    }
                    self.world.ledger.recipe_inputs[g] += u64::from(used);
                }
                let made = batches * r.output_amount;
                let output = r.output.index();
                if freight.is_some() {
                    self.scratch.local_output[index][output] += made;
                    self.scratch.local_committed[owner][output] += u64::from(made);
                } else {
                    self.scratch.output[owner][output] += made;
                }
                c.report.produced[output] += made;
                self.world.ledger.produced[output] += u64::from(made);
                if i == Industry::Mine {
                    p.iron_deposit -= made;
                    crate::natural::consume_iron(&mut self.world.deposits, p.id, made);
                }
                let workers = batches * crew(i);
                let wages = Money::from(batches) * wage_bill(crew(i), level);
                c.industry_cash -= wages;
                c.household_cash += wages;
                c.report.workers += workers;
                c.report.wages += wages;
                p.workers_used += workers;
                p.energy_used += batches * r.energy;
                p.last_batches[i.index()] = batches;
                p.status[i.index()] = cause;
            }
        }
        for (c, output) in self.world.countries.iter_mut().zip(&self.scratch.output) {
            for (stock, made) in c.stock.iter_mut().zip(output) {
                *stock += made;
            }
        }
        if let Some(freight) = &mut self.world.local_freight {
            for (province, output) in self.world.provinces.iter().zip(&self.scratch.local_output) {
                let warehouse = freight
                    .warehouse_mut(province.id)
                    .expect("validated warehouse");
                for (stock, made) in warehouse.stock.iter_mut().zip(output) {
                    *stock += made;
                }
            }
        }
    }

    fn consume(&mut self) {
        let prices = self.world.market.prices;
        let earth = self.world.map == MapKind::Earth;
        for (index, c) in self.world.countries.iter_mut().enumerate() {
            let population = self.scratch.population[index];
            for (good, need) in
                household_needs(population, c.household_cash, c.report.wages, &prices, earth)
            {
                let g = good.index();
                let price = self.world.market.prices[g];
                let amount = need
                    .min(c.stock[g])
                    .min((c.household_cash / price).min(i64::from(u32::MAX)) as u32);
                let paid = Money::from(amount) * price;
                let tax = c.policy.tax_on(paid);
                c.stock[g] -= amount;
                c.household_cash -= paid;
                c.industry_cash += paid - tax;
                c.treasury += tax;
                c.report.sales += paid;
                c.report.tax += tax;
                c.report.household_consumed[g] = amount;
                self.world.ledger.consumed[g] += u64::from(amount);
                if good == Good::Food {
                    c.report.unmet_food = need - amount;
                }
            }
        }
    }

    fn consume_local(&mut self) {
        let provinces = &self.world.provinces;
        let freight = self.world.local_freight.as_mut().expect("local mode");
        let n = provinces.len();
        let prices = self.world.market.prices;
        let earth = self.world.map == MapKind::Earth;
        for (index, country) in self.world.countries.iter_mut().enumerate() {
            let population = self.scratch.population[index];
            for (good, need) in household_needs(
                population,
                country.household_cash,
                country.report.wages,
                &prices,
                earth,
            ) {
                let g = good.index();
                let price = self.world.market.prices[g];
                let mut cumulative = 0_u64;
                let mut allocated = 0_u64;
                let mut bought = 0_u32;
                // Rotating the start gives provinces a turn at indivisible demand
                // and the shared, limited household balance. Demand is never moved
                // to a province merely because it has stock.
                let start = (self.world.day % n as u64) as usize;
                for offset in 0..n {
                    let i = (start + offset) % n;
                    let province = &provinces[i];
                    if usize::from(province.owner.0) != index || population == 0 {
                        continue;
                    }
                    cumulative += u64::from(self.scratch.local_population[i]);
                    let next = cumulative * u64::from(need) / u64::from(population);
                    let local_need = (next - allocated) as u32;
                    allocated = next;
                    let warehouse = freight
                        .warehouse_mut(province.id)
                        .expect("validated warehouse");
                    let amount = local_need
                        .min(warehouse.stock[g])
                        .min((country.household_cash / price).min(i64::from(u32::MAX)) as u32);
                    warehouse.stock[g] -= amount;
                    country.household_cash -= Money::from(amount) * price;
                    bought += amount;
                }
                let paid = Money::from(bought) * price;
                let tax = country.policy.tax_on(paid);
                country.industry_cash += paid - tax;
                country.treasury += tax;
                country.report.sales += paid;
                country.report.tax += tax;
                country.report.household_consumed[g] = bought;
                self.world.ledger.consumed[g] += u64::from(bought);
                if good == Good::Food {
                    country.report.unmet_food = need - bought;
                }
            }
        }
    }

    fn plan_targets(&mut self) {
        // Targets are working buffers, not promises of free imports or generated world demand.
        self.scratch.provincial_targets = self
            .world
            .provinces
            .iter()
            .map(|p| self.world.province_target(p.id))
            .collect();
        for c in &self.world.countries {
            let ci = c.id.0 as usize;
            let pop = self.scratch.population[ci];
            self.scratch.targets[ci] = [0, pop.div_ceil(100) * 4, 0, 8, 6 + pop.div_ceil(500) * 4];
        }
        for p in &self.world.provinces {
            let target = &mut self.scratch.targets[p.owner.0 as usize];
            for i in Industry::ALL {
                for (g, input) in i.recipe().inputs.into_iter().enumerate() {
                    target[g] += input * u32::from(p.industries[i.index()]) * BATCHES_PER_LEVEL * 3;
                }
            }
        }
    }

    fn refresh_provincial_incoming(&mut self) {
        let n = self.world.provinces.len();
        self.scratch.provincial_incoming.resize(n, [0; GOOD_COUNT]);
        self.scratch.provincial_incoming.fill([0; GOOD_COUNT]);
        if let Some(f) = &self.world.local_freight {
            for c in f.cargo() {
                self.scratch.provincial_incoming[c.to.0 as usize][c.good.index()] += c.quantity;
            }
        }
        for s in &self.world.shipments {
            if let Some(to) = s.to_province {
                self.scratch.provincial_incoming[to.0 as usize][s.good.index()] += s.amount;
            }
        }
    }
    /// Deterministic standing warehouse orders. Buyers cannot consume inbound cargo;
    /// every movement uses the ordinary path/capacity/reservation validator.
    fn replenish_provinces(&mut self) {
        let n = self.world.provinces.len();
        for go in 0..GOOD_COUNT {
            let good = Good::ALL[(go + self.world.day as usize) % GOOD_COUNT];
            let g = good.index();
            for offset in 0..n {
                let to = ProvinceId(((offset + self.world.day as usize) % n) as u16);
                let owner = self.world.provinces[to.0 as usize].owner;
                if !self
                    .world
                    .local_freight
                    .as_ref()
                    .expect("campaign")
                    .automatic(owner)
                {
                    continue;
                }
                let stock = self.world.province_stock(to)[g];
                let mut need = self.scratch.provincial_targets[to.0 as usize][g]
                    .saturating_sub(stock + self.scratch.provincial_incoming[to.0 as usize][g]);
                if need == 0 {
                    continue;
                }
                for so in 0..n {
                    let from = ProvinceId(((so + self.world.day as usize) % n) as u16);
                    if from == to
                        || self.world.provinces[from.0 as usize].owner != owner
                        || self.world.besieged(from)
                        || self.world.besieged(to)
                    {
                        continue;
                    }
                    let available = self.world.province_stock(from)[g]
                        .saturating_sub(self.scratch.provincial_targets[from.0 as usize][g]);
                    if available == 0 {
                        continue;
                    }
                    let f = self.world.local_freight.as_ref().expect("campaign");
                    let Some(path) = f.path(owner, from, to) else {
                        continue;
                    };
                    let capacity = path
                        .iter()
                        .map(|i| f.links()[*i].capacity - f.links()[*i].used)
                        .min()
                        .unwrap_or(0);
                    let amount = need.min(available).min(capacity);
                    if amount > 0 && self.dispatch_local(owner, from, to, good, amount).is_ok() {
                        self.scratch.provincial_incoming[to.0 as usize][g] += amount;
                        need -= amount;
                    }
                    if need == 0 {
                        break;
                    }
                }
            }
        }
    }
    fn trade_provinces(
        &self,
        seller: usize,
        buyer: usize,
        good: usize,
    ) -> Option<(ProvinceId, ProvinceId, u32, u32, u32)> {
        let f = self.world.local_freight.as_ref()?;
        let from = f
            .warehouses()
            .iter()
            .filter(|w| w.owner.0 as usize == seller && !self.world.besieged(w.province))
            .max_by_key(|w| {
                w.stock[good]
                    .saturating_sub(self.scratch.provincial_targets[w.province.0 as usize][good])
            })?;
        let to = f
            .warehouses()
            .iter()
            .filter(|w| w.owner.0 as usize == buyer && !self.world.besieged(w.province))
            .max_by_key(|w| {
                self.scratch.provincial_targets[w.province.0 as usize][good].saturating_sub(
                    w.stock[good] + self.scratch.provincial_incoming[w.province.0 as usize][good],
                )
            })?;
        let available = from.stock[good]
            .saturating_sub(self.scratch.provincial_targets[from.province.0 as usize][good]);
        let committed =
            to.stock[good] + self.scratch.provincial_incoming[to.province.0 as usize][good];
        Some((
            from.province,
            to.province,
            available,
            self.scratch.provincial_targets[to.province.0 as usize][good].saturating_sub(committed),
            to.capacity.saturating_sub(committed),
        ))
    }
    fn trade(&mut self) {
        let campaign = self.world.provincial_campaign();
        let count = self.world.countries.len();
        let market = &mut self.world.market;
        market.supply.fill(0);
        market.demand.fill(0);
        market.traded.fill(0);
        if campaign {
            self.scratch.bids.fill([0; GOOD_COUNT]);
            self.scratch.offers.fill([0; GOOD_COUNT]);
            for w in self
                .world
                .local_freight
                .as_ref()
                .expect("campaign")
                .warehouses()
            {
                let ci = w.owner.0 as usize;
                if !self.world.countries[ci].trade_open {
                    continue;
                }
                for good in Good::ALL {
                    let g = good.index();
                    let target = self.scratch.provincial_targets[w.province.0 as usize][g];
                    let bid = target.saturating_sub(
                        w.stock[g] + self.scratch.provincial_incoming[w.province.0 as usize][g],
                    );
                    let offer = w.stock[g].saturating_sub(target);
                    self.scratch.bids[ci][g] += bid;
                    self.scratch.offers[ci][g] += offer;
                    market.demand[g] += bid;
                    market.supply[g] += offer;
                }
            }
        } else {
            for (ci, c) in self.world.countries.iter().enumerate() {
                if !c.trade_open {
                    continue;
                }
                for g in Good::ALL {
                    let gi = g.index();
                    let target = self.scratch.targets[ci][gi].min(STOCK_CAPACITY / 2);
                    let available = c.stock[gi] + self.scratch.incoming[ci][gi];
                    let bid = target
                        .saturating_sub(available)
                        .min((c.industry_cash / market.prices[gi]).min(i64::from(u32::MAX)) as u32);
                    let offer = c.stock[gi].saturating_sub(target);
                    self.scratch.bids[ci][gi] = bid;
                    self.scratch.offers[ci][gi] = offer;
                    market.demand[gi] += bid;
                    market.supply[gi] += offer;
                }
            }
        }
        // Rotate goods and countries. Capacity is shared across all contracts on each route.
        for go in 0..GOOD_COUNT {
            let gi = (go + self.world.day as usize % GOOD_COUNT) % GOOD_COUNT;
            let price = self.world.market.prices[gi];
            for bo in 0..count {
                let buyer = (bo + self.world.day as usize % count) % count;
                if self.scratch.bids[buyer][gi] == 0 {
                    continue;
                }
                for so in 0..count {
                    let seller = (so + self.world.day as usize % count) % count;
                    if buyer == seller
                        || self.scratch.offers[seller][gi] == 0
                        || !crate::policy::may_trade(
                            &self.world,
                            CountryId(buyer as u16),
                            CountryId(seller as u16),
                        )
                    {
                        continue;
                    }
                    let tariff_rate = {
                        let policy = &self.world.countries[buyer].policy;
                        if policy.agreements.contains(&CountryId(seller as u16)) {
                            0
                        } else {
                            Money::from(policy.tariff)
                        }
                    };
                    let landed = price + price * tariff_rate / 1_000;
                    let Some(route_index) = self.scratch.routes[buyer * count + seller] else {
                        continue;
                    };
                    let route = &self.world.routes[route_index];
                    if !route.enabled {
                        continue;
                    }
                    if self.world.shipments.len() >= 32768
                        || self.world.day + u64::from(route.travel_days)
                            > u64::from(crate::provincial_freight::MAX_DAY)
                    {
                        continue;
                    }
                    let provincial = if campaign {
                        self.trade_provinces(seller, buyer, gi)
                    } else {
                        None
                    };
                    let (available, needed, space) = if campaign {
                        let Some((_, _, available, needed, space)) = provincial else {
                            continue;
                        };
                        (available, needed, space)
                    } else {
                        (
                            u32::MAX,
                            u32::MAX,
                            STOCK_CAPACITY.saturating_sub(
                                self.world.countries[buyer].stock[gi]
                                    + self.scratch.incoming[buyer][gi],
                            ),
                        )
                    };
                    let amount = self.scratch.bids[buyer][gi]
                        .min(self.scratch.offers[seller][gi])
                        .min(route.capacity - route.last_volume)
                        .min(
                            (self.world.countries[buyer].industry_cash / landed)
                                .min(i64::from(u32::MAX)) as u32,
                        )
                        .min(available)
                        .min(needed)
                        .min(space);
                    if amount == 0 {
                        continue;
                    }
                    let paid = Money::from(amount) * price;
                    let tariff = paid * tariff_rate / 1_000;
                    let seller_country = &mut self.world.countries[seller];
                    let tax = seller_country.policy.tax_on(paid);
                    if !campaign {
                        seller_country.stock[gi] -= amount;
                    }
                    seller_country.industry_cash += paid - tax;
                    seller_country.treasury += tax;
                    seller_country.report.tax += tax;
                    seller_country.report.exports += paid;
                    seller_country.report.exported[gi] += amount;
                    let buyer_country = &mut self.world.countries[buyer];
                    buyer_country.industry_cash -= paid + tariff;
                    buyer_country.treasury += tariff;
                    buyer_country.report.tariffs += tariff;
                    buyer_country.report.imports += paid;
                    buyer_country.report.imported[gi] += amount;
                    self.world.shipments.push(Shipment {
                        from_province: provincial.map(|p| p.0),
                        to_province: provincial.map(|p| p.1),
                        from: CountryId(seller as u16),
                        to: CountryId(buyer as u16),
                        route: route_index as u16,
                        good: Good::ALL[gi],
                        amount,
                        departed: self.world.day,
                        arrives: self.world.day + u64::from(route.travel_days),
                    });
                    if let Some((from, to, _, _, _)) = provincial {
                        self.world
                            .local_freight
                            .as_mut()
                            .expect("campaign")
                            .warehouse_mut(from)
                            .expect("seller")
                            .stock[gi] -= amount;
                        self.scratch.provincial_incoming[to.0 as usize][gi] += amount;
                    }
                    self.world.routes[route_index].last_volume += amount;
                    self.scratch.incoming[buyer][gi] += amount;
                    self.scratch.bids[buyer][gi] -= amount;
                    self.scratch.offers[seller][gi] -= amount;
                    self.world.market.traded[gi] += amount;
                    self.world.ledger.traded[gi] += u64::from(amount);
                }
            }
            // Bounded, integer price discovery from submitted orders. No external price cycle.
            let demand = i64::from(self.world.market.demand[gi]);
            let supply = i64::from(self.world.market.supply[gi]);
            let imbalance = demand - supply;
            if imbalance != 0 {
                let delta = (price * imbalance / (demand + supply).max(1) / 20)
                    .abs()
                    .max(1)
                    * imbalance.signum();
                let base = Good::ALL[gi].base_price();
                self.world.market.prices[gi] = (price + delta).clamp((base / 4).max(1), base * 4);
            }
        }
    }

    /// Monthly wage adjustment, a twentieth or tenth at a time. Wages fall only
    /// where lower pay restores work: firms short of cash for crews they could
    /// hire, or plants idle because costs exceed world prices. They rise when firms
    /// hold spare cash and labour is short or mostly employed. Money is never
    /// created: wages only change what firms pay.
    fn labour_market(&mut self) {
        let n = self.world.countries.len();
        let mut cash = vec![0_u32; n];
        let mut short = vec![0_u32; n];
        let mut unprofitable = vec![0_u32; n];
        let mut glutted = vec![0_u32; n];
        let mut workforce = vec![0_u64; n];
        for (p, workers) in self.world.provinces.iter().zip(&self.scratch.workers) {
            let ci = p.owner.0 as usize;
            workforce[ci] += u64::from(*workers);
            for status in p.status {
                match status {
                    Bottleneck::Cash => cash[ci] += 1,
                    Bottleneck::Labour => short[ci] += 1,
                    Bottleneck::Unprofitable => unprofitable[ci] += 1,
                    Bottleneck::Demand | Bottleneck::Storage => glutted[ci] += 1,
                    _ => {}
                }
            }
        }
        for (ci, c) in self.world.countries.iter_mut().enumerate() {
            let employed = u64::from(c.report.workers) * 10 / workforce[ci].max(1);
            let reserve = self.scratch.capital_target.get(ci).copied().unwrap_or(0);
            if cash[ci] > 0 && employed < 9 && c.industry_cash < reserve {
                // Firms genuinely short of money for the crews they could employ.
                c.wage -= c.wage / 10;
            } else if employed < 6 && unprofitable[ci] > glutted[ci] && c.society.active {
                // Idle because costs exceed world prices: cheaper labour restores work.
                // Idleness from full warehouses is not cured by lower pay, which
                // would only cut household demand further, so it does not count.
                c.wage -= c.wage / 10;
            } else if c.industry_cash > reserve * 2 && (short[ci] > 0 || employed >= 7) {
                // Recovery: firms with cash to spare and work for people bid pay up.
                c.wage += c.wage / 20;
            }
            c.wage = c.wage.clamp(reservation_wage(&c.society), WAGE_RANGE.1);
        }
    }

    /// Holding stock above twice the working buffer has a cost. Food spoils at
    /// 0.5% of the excess a day and stored grain loses 0.1%; ore, steel and tools
    /// do not decay. Every excess tonne also costs its owner's firms warehouse pay
    /// (one Crown a day per 20 t, to households), so gluts are expensive to keep
    /// and production stops once it no longer pays.
    #[allow(clippy::needless_range_loop)] // stock, target and LOSS share the good index
    fn inventory_costs(&mut self) {
        // Losses per 10,000 t of excess a day, by good.
        const LOSS: [u32; GOOD_COUNT] = [10, 50, 0, 0, 0];
        let w = &mut self.world;
        let n = w.countries.len();
        let mut excess = vec![0_u64; n];
        let lose = |stock: &mut u32, target: u32, g: usize, ledger: &mut Ledger| {
            let above = stock.saturating_sub(target * 2);
            let loss = (u64::from(above) * u64::from(LOSS[g]) / 10_000) as u32;
            *stock -= loss;
            ledger.spoiled[g] += u64::from(loss);
            u64::from(above - loss)
        };
        if let Some(f) = &mut w.local_freight {
            for (p, target) in w.provinces.iter().zip(&self.scratch.provincial_targets) {
                let Some(house) = f.warehouse_mut(p.id) else {
                    continue;
                };
                for g in 0..GOOD_COUNT {
                    excess[house.owner.0 as usize] +=
                        lose(&mut house.stock[g], target[g], g, &mut w.ledger);
                }
            }
        }
        for (ci, (c, target)) in w
            .countries
            .iter_mut()
            .zip(&self.scratch.targets)
            .enumerate()
        {
            for g in 0..GOOD_COUNT {
                excess[ci] += lose(&mut c.stock[g], target[g], g, &mut w.ledger);
            }
            let cost = (excess[ci] / 20).min(c.industry_cash.max(0) as u64) as Money;
            c.industry_cash -= cost;
            c.household_cash += cost;
            c.report.storage_costs = cost;
        }
    }

    /// Capital wears out. Every installed level needs a tonne of tools every
    /// [`MAINTENANCE_DAYS`]. Operating plants that miss it keep running on deferred
    /// maintenance; a level idle and unmaintained for a year is scrapped,
    /// state-owned first. This is the replacement demand for tools, and the way overcapacity
    /// built for markets that no longer exist leaves the economy.
    fn maintenance(&mut self) {
        let w = &mut self.world;
        for pi in 0..w.provinces.len() {
            let id = w.provinces[pi].id;
            let owner = w.provinces[pi].owner;
            for i in Industry::ALL {
                let levels = w.provinces[pi].industries[i.index()];
                if levels == 0 {
                    continue;
                }
                let need = u32::from(levels);
                let tools = Good::Tools.index();
                let stock = match &mut w.local_freight {
                    Some(f) => &mut f.warehouse_mut(id).expect("warehouse").stock,
                    None => &mut w.countries[owner.0 as usize].stock,
                };
                if stock[tools] >= need {
                    stock[tools] -= need;
                    w.ledger.construction[tools] += u64::from(need);
                    w.provinces[pi].neglected[i.index()] = 0;
                    continue;
                }
                let p = &mut w.provinces[pi];
                if p.last_batches[i.index()] > 0 || p.construction.is_some() {
                    continue;
                }
                p.neglected[i.index()] += 1;
                if p.neglected[i.index()] < NEGLECT_ROUNDS {
                    continue;
                }
                p.neglected[i.index()] = 0;
                let private = crate::enterprise::private_levels(w, id, i);
                if levels <= private
                    && let Some(co) = w
                        .companies
                        .iter_mut()
                        .filter(|c| c.province == id && c.industry == i && c.levels > 0)
                        .max_by_key(|c| (c.levels, std::cmp::Reverse(c.home.0)))
                {
                    co.levels -= 1;
                }
                w.provinces[pi].industries[i.index()] -= 1;
                if owner == w.player() {
                    let text = format!(
                        "An idle {} in {} was scrapped: no tools to maintain it",
                        i.recipe().name.to_lowercase(),
                        w.provinces[pi].name
                    );
                    crate::geopolitics::news(w, text);
                }
            }
        }
    }

    fn dividends(&mut self) {
        let earth = self.world.map == MapKind::Earth;
        for (ci, c) in self.world.countries.iter_mut().enumerate() {
            let profit = c.report.sales + c.report.exports
                - c.report.imports
                - c.report.wages
                - c.report.tax
                - c.report.tariffs
                - c.report.storage_costs;
            // Owners receive realised operating profits. Retaining profits forever
            // without an investment model would drain all household purchasing power.
            let mut dividend = profit.max(0).min(c.industry_cash);
            // Cash beyond three times the working reserve that firms neither need
            // nor can invest profitably goes back to their owners, a thirtieth a
            // day, instead of sitting idle while households cannot buy.
            if earth {
                let reserve = self.scratch.capital_target.get(ci).copied().unwrap_or(0);
                dividend += ((c.industry_cash - dividend) - reserve * 3).max(0) / 30;
            }
            c.industry_cash -= dividend;
            c.household_cash += dividend;
            c.report.dividends = dividend;
        }
    }

    fn working_capital(&mut self) {
        for ci in 0..self.world.countries.len() {
            let wages: Money = self
                .world
                .provinces
                .iter()
                .filter(|p| p.owner.0 as usize == ci)
                .map(|p| {
                    Industry::ALL
                        .iter()
                        .map(|i| {
                            Money::from(p.industries[i.index()])
                                * 4
                                * wage_bill(i.recipe().workers, self.world.countries[ci].wage)
                        })
                        .sum::<Money>()
                })
                .sum();
            // Owners can invest up to a quarter of their savings to maintain a
            // five-day wage and two-day food-import buffer. No outside lender exists.
            let target = wages * 5
                + Money::from(self.scratch.population[ci].div_ceil(100))
                    * self.world.market.prices[Good::Food.index()]
                    * 2;
            self.scratch
                .capital_target
                .resize(self.world.countries.len(), 0);
            self.scratch.capital_target[ci] = target;
            let c = &mut self.world.countries[ci];
            let contribution = (target - c.industry_cash).max(0).min(c.household_cash / 4);
            c.household_cash -= contribution;
            c.industry_cash += contribution;
            c.report.equity = contribution;
        }
    }

    fn fiscal_budget(&mut self) {
        for (c, residents) in self
            .world
            .countries
            .iter_mut()
            .zip(&self.scratch.population)
        {
            // A transparent sixty-day disbursement budget recirculates tax receipts.
            // Part pays for education, healthcare and governance (public-sector pay);
            // the rest is household transfers. All of it reaches households: services
            // build skills, health and institutions, not manufactured GDP or money.
            let disbursement = c.treasury / Money::from(c.policy.spending_days.max(1));
            let services = c.society.fund(disbursement, *residents);
            c.treasury -= disbursement;
            c.household_cash += disbursement;
            c.report.public_services = services.spent;
            c.report.diverted = services.diverted;
            c.report.public_transfers = disbursement - services.spent;
        }
    }

    fn invest_ai(&mut self) {
        for ci in 0..self.world.countries.len() {
            let c = &self.world.countries[ci];
            if !c.ai || c.treasury < 1_500 {
                continue;
            }
            let actor = c.id;
            let mut best: Option<(Money, ProvinceId, Build)> = None;
            for p in &self.world.provinces {
                if p.owner != actor || p.construction.is_some() {
                    continue;
                }
                for build in Build::ALL {
                    let Ok(cost) = self.world.build_quote(actor, p.id, build) else {
                        continue;
                    };
                    if c.treasury - cost < 500 {
                        continue;
                    }
                    let score = match build {
                        Build::Grid if p.status.contains(&Bottleneck::Power) => 10_000 / cost,
                        Build::Grid => 0,
                        Build::Industry(i) => {
                            let r = i.recipe();
                            let g = r.output.index();
                            // Invest only into genuine national shortages with input/power access.
                            let stock = self.world.province_stock(p.id);
                            let shortage = if self.world.provincial_campaign() {
                                self.scratch.provincial_targets[p.id.0 as usize][g].saturating_sub(
                                    stock[g] + self.scratch.provincial_incoming[p.id.0 as usize][g],
                                )
                            } else {
                                self.scratch.targets[ci][g]
                                    .saturating_sub(c.stock[g] + self.scratch.incoming[ci][g])
                            };
                            let viable = r
                                .inputs
                                .iter()
                                .enumerate()
                                .all(|(g, input)| *input == 0 || stock[g] >= *input * 4);
                            if viable && p.energy_used + r.energy * 4 <= p.energy {
                                Money::from(shortage.min(r.output_amount * 4))
                                    * self.world.market.prices[g]
                                    * 10
                                    / cost
                            } else {
                                0
                            }
                        }
                    };
                    if score > 0 && best.as_ref().is_none_or(|b| score > b.0) {
                        best = Some((score, p.id, build));
                    }
                }
            }
            if let Some((_, province, build)) = best {
                // The planner cannot bypass ownership, cash, materials or build time.
                let _ = self.command(Command::Build {
                    actor,
                    province,
                    build,
                });
            }
        }
    }
}

/// Daily household purchases. Food is a fixed need. Manufactures (tools) are
/// bought at a basic need plus discretionary spending: households keep a buffer of
/// about a month of their basket and wage income, and spend a thirtieth of any
/// cash above it each day. Richer households therefore buy more manufactures, and
/// savings return to firms instead of piling up, without a fixed multiple of need.
fn household_needs(
    residents: u32,
    cash: Money,
    wages: Money,
    prices: &[Money; GOOD_COUNT],
    discretionary: bool,
) -> [(Good, u32); 2] {
    let food = residents.div_ceil(100);
    let tools = residents.div_ceil(500);
    if !discretionary {
        return [(Good::Food, food), (Good::Tools, tools)];
    }
    let basket = Money::from(food) * prices[Good::Food.index()]
        + Money::from(tools) * prices[Good::Tools.index()];
    let buffer = (basket + wages.max(0)) * 30;
    let spare = (cash - buffer).max(0) / 30;
    let extra = (spare / prices[Good::Tools.index()].max(1)).min(Money::from(u32::MAX / 2)) as u32;
    [(Good::Food, food), (Good::Tools, tools + extra)]
}
