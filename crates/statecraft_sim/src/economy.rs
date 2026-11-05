use crate::*;
use std::time::{Duration, Instant};

const BATCHES_PER_LEVEL: u32 = 4;
pub(crate) const WAGE: Money = 2;
pub(crate) fn wage_per_batch(workers: u32) -> Money {
    Money::from(workers) * WAGE
}
const TAX_DIVISOR: Money = 5; // 20% sales tax, paid out of the seller's receipts

#[derive(Default)]
struct Scratch {
    incoming: Vec<Inventory>,
    output: Vec<Inventory>,
    local_output: Vec<Inventory>,
    local_committed: Vec<[u64; GOOD_COUNT]>,
    targets: Vec<Inventory>,
    offers: Vec<Inventory>,
    bids: Vec<Inventory>,
    workers: Vec<u32>,
    population: Vec<u32>,
    local_population: Vec<u32>,
    provincial_incoming: Vec<Inventory>,
    provincial_targets: Vec<Inventory>,
    routes: Vec<Option<usize>>,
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
    scratch: Scratch,
    pub timings: StepTimings,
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
        }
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
        self.dividends();
        self.fiscal_budget();
        if (self.world.local_freight.is_none() || self.world.provincial_campaign())
            && self.world.day.is_multiple_of(7)
        {
            self.invest_ai();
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
                Build::Industry(i) => p.industries[i.index()] += 1,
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
                    (c.industry_cash / wage_per_batch(crew(i))).min(i64::from(u32::MAX)) as u32,
                    Bottleneck::Cash,
                );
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
                    (c.industry_cash / wage_per_batch(crew(i))).min(i64::from(u32::MAX)) as u32,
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
                let wages = Money::from(batches) * wage_per_batch(crew(i));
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
        for (index, c) in self.world.countries.iter_mut().enumerate() {
            let population = self.scratch.population[index];
            for (good, need) in [
                (Good::Food, population.div_ceil(100)),
                (Good::Tools, population.div_ceil(500)),
            ] {
                let g = good.index();
                let price = self.world.market.prices[g];
                let amount = need
                    .min(c.stock[g])
                    .min((c.household_cash / price).min(i64::from(u32::MAX)) as u32);
                let paid = Money::from(amount) * price;
                let tax = paid / TAX_DIVISOR;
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
        for (index, country) in self.world.countries.iter_mut().enumerate() {
            let population = self.scratch.population[index];
            for (good, need) in [
                (Good::Food, population.div_ceil(100)),
                (Good::Tools, population.div_ceil(500)),
            ] {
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
                let tax = paid / TAX_DIVISOR;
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
                    if from == to || self.world.provinces[from.0 as usize].owner != owner {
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
            .filter(|w| w.owner.0 as usize == seller)
            .max_by_key(|w| {
                w.stock[good]
                    .saturating_sub(self.scratch.provincial_targets[w.province.0 as usize][good])
            })?;
        let to = f
            .warehouses()
            .iter()
            .filter(|w| w.owner.0 as usize == buyer)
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
                    if buyer == seller || self.scratch.offers[seller][gi] == 0 {
                        continue;
                    }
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
                            (self.world.countries[buyer].industry_cash / price)
                                .min(i64::from(u32::MAX)) as u32,
                        )
                        .min(available)
                        .min(needed)
                        .min(space);
                    if amount == 0 {
                        continue;
                    }
                    let paid = Money::from(amount) * price;
                    let tax = paid / TAX_DIVISOR;
                    let seller_country = &mut self.world.countries[seller];
                    if !campaign {
                        seller_country.stock[gi] -= amount;
                    }
                    seller_country.industry_cash += paid - tax;
                    seller_country.treasury += tax;
                    seller_country.report.tax += tax;
                    seller_country.report.exports += paid;
                    let buyer_country = &mut self.world.countries[buyer];
                    buyer_country.industry_cash -= paid;
                    buyer_country.report.imports += paid;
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

    fn dividends(&mut self) {
        for c in &mut self.world.countries {
            let profit = c.report.sales + c.report.exports
                - c.report.imports
                - c.report.wages
                - c.report.tax;
            // Owners receive realised operating profits. Retaining profits forever
            // without an investment model would drain all household purchasing power.
            let dividend = profit.max(0).min(c.industry_cash);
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
                                * Money::from(i.recipe().workers)
                                * WAGE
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
            let disbursement = c.treasury / 60;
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
