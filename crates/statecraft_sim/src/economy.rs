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
pub const WAGE_RANGE: (u32, u32) = (10, 40_000);
/// Pay for one batch of a recipe with `base` workers, by the work it takes: the
/// base crew's labour at `labour` permille productivity, paid at national wage
/// `level`. Unlike [`wage_bill`] of the rounded headcount, a productive economy
/// whose crew rounds up to one worker still pays only for the work done. Equals
/// `wage_bill(base, level)` for the neutral 1,000 worker. Never below one Crown.
pub fn batch_pay(base: u32, labour: u32, level: u32) -> Money {
    let cost = Money::from(base) * WAGE * Money::from(level);
    let labour = Money::from(labour.max(1));
    ((cost + labour - 1) / labour).max(1)
}
/// The lowest wage people accept, permille of base: subsistence (5%) for unskilled
/// labour. On Earth it is a third of what a worker produces
/// ([`crate::Society::labour_permille`]), rising to about half with full skills,
/// because trained workers have other options. It is a real wage: it scales with
/// the cost of the household basket against base prices, so when world prices
/// fall, so does what people need to be paid. Prototype societies keep 5% of base.
pub fn reservation_wage(society: &crate::Society, prices: &PerGood<Money>) -> u32 {
    if !society.active {
        return 50;
    }
    // A share of what a worker produces: a third, rising to about half with skills.
    let share = Money::from(330 + society.skills.min(crate::society::PPM) / 6_000);
    let real = Money::from(society.labour_permille()) * share / 1_000;
    (real * consumer_prices(prices) / 1_000).max(Money::from(WAGE_RANGE.0)) as u32
}
/// The basic household basket (see [`crate::households::BASKET`]) at today's
/// prices, permille of its cost at base prices.
pub fn consumer_prices(prices: &PerGood<Money>) -> Money {
    let at = |p: &dyn Fn(Good) -> Money| {
        crate::households::BASKET
            .iter()
            .map(|&(g, q)| Money::from(q) * p(g))
            .sum::<Money>()
    };
    at(&|g| prices[g.index()]) * 1_000 / at(&|g| g.base_price()).max(1)
}
/// Missed maintenance rounds after which an idle level is scrapped (one year).
pub const NEGLECT_ROUNDS: u8 = 3;
/// Steel an AI province with working factories orders while steel is cheap.
const STEEL_SINK: u32 = 120;
/// Treasury an AI government keeps before buying up the world's surplus.
const GLUT_BUYER_FLOOR: Money = 20_000;
/// How many oversupplied goods a government buys at each weekly review.
const GLUT_GOODS: usize = 3;
/// Days of inputs a state stockpile tops up for local plants and generators.
const PLANT_STOCK_DAYS: u32 = 10;
/// The most ports an AI country builds for itself.
const AI_PORTS: u32 = 4;
/// Project score that puts a needed port ahead of any factory.
const PORT_PRIORITY: Money = 1_000_000_000_000_000;
/// Days between maintenance rounds; each installed level then uses its upkeep
/// good ([`crate::goods::maintenance`]).
pub const MAINTENANCE_DAYS: u64 = 120;
/// Permille of operating profit firms retain for investment on Earth, about the
/// share real firms keep.
const RETAINED: Money = 500;
/// Days of household goods spending retailers hold cash for.
const RETAIL_DAYS: Money = 5;

#[derive(Default)]
pub(crate) struct Scratch {
    lane_capacities: Vec<u32>,
    /// Enterprise cash each country's firms keep for wages and food imports.
    pub(crate) capital_target: Vec<Money>,
    /// Today's household budget for services, set when goods are bought.
    pub(crate) service_budget: Vec<Money>,
    /// Of that, five days of wages. Firms never spend it abroad.
    pub(crate) payroll: Vec<Money>,
    /// Domestic payroll credit (Earth): how far firms may overdraw to pay wages.
    pub(crate) credit: Vec<Money>,
    /// Each country's open orders by good (provincial campaign): what its
    /// provinces lack against their working targets, plus the world's unfilled
    /// import orders. Producers fill them in turn during the day.
    pub(crate) orders: Vec<PerGood<u64>>,
    pub(crate) incoming: Vec<Inventory>,
    pub(crate) output: Vec<Inventory>,
    pub(crate) local_output: Vec<Inventory>,
    pub(crate) local_committed: Vec<PerGood<u64>>,
    pub(crate) targets: Vec<Inventory>,
    pub(crate) offers: Vec<Inventory>,
    pub(crate) bids: Vec<Inventory>,
    pub(crate) workers: Vec<u32>,
    pub(crate) population: Vec<u32>,
    pub(crate) local_population: Vec<u32>,
    pub(crate) provincial_incoming: Vec<Inventory>,
    pub(crate) provincial_targets: Vec<Inventory>,
    pub(crate) routes: Vec<Option<usize>>,
    /// Stable depot indices grouped by province, rebuilt before production.
    plant_depots: Vec<Vec<usize>>,
    /// Each country's unbesieged warehouses (indices, in warehouse order),
    /// rebuilt when trade starts. Sieges and owners do not change during trade.
    trade_houses: Vec<Vec<usize>>,
    freight_path: crate::provincial_freight::PathSearch,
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

/// Yearly growth of each country's money, in thousandths: central banks aim for
/// about 2% inflation.
pub const MONEY_GROWTH_PERMILLE: Money = 20;
/// Most and least the money stock can grow in a year, permille.
pub const MONEY_GROWTH_RANGE: (Money, Money) = (0, 60);

/// This year's money growth, permille: world real growth over the last year
/// plus a quarter of the gap between normal consumer prices and today's, within
/// [`MONEY_GROWTH_RANGE`]. Without a year of history it is
/// [`MONEY_GROWTH_PERMILLE`]. A flat 2% of holdings let prices sit at their
/// floor for years while real output stood still.
pub fn money_growth_permille(w: &World) -> Money {
    let n = w.history.len();
    if n < 24 {
        return MONEY_GROWTH_PERMILLE;
    }
    let year = |from: usize| -> Money {
        w.history[from..from + 12]
            .iter()
            .map(|s| s.real_value_added.iter().sum::<Money>())
            .sum()
    };
    let (last, before) = (year(n - 12), year(n - 24));
    let growth = if before > 0 {
        (last - before) * 1_000 / before
    } else {
        0
    };
    let gap = 1_000 - consumer_prices(&w.market.prices);
    (growth + gap / 4).clamp(MONEY_GROWTH_RANGE.0, MONEY_GROWTH_RANGE.1)
}
/// Most warehouse pairs one seller ships one good to one buyer through in a day.
const TRADE_PAIRS: usize = 16;

impl Simulation {
    pub fn new(world: World) -> Self {
        Self {
            world,
            scratch: Scratch::default(),
            timings: StepTimings::default(),
            adjacency: std::sync::OnceLock::new(),
        }
    }
    /// A separate simulation of the same world, as if loaded from a save, that
    /// keeps the province adjacency already computed: it is fixed geography and
    /// never changes with ownership. Its continuation equals this one's.
    pub fn snapshot(&self) -> Self {
        let copy = Self::new(self.world.clone());
        if let Some(adjacency) = self.adjacency.get() {
            let _ = copy.adjacency.set(adjacency.clone());
        }
        copy
    }
    pub(crate) fn adjacency(&self) -> &[Vec<ProvinceId>] {
        self.adjacency
            .get_or_init(|| crate::province_adjacency(&self.world.provinces))
    }

    /// Commands apply between days. Player and AI call this same validated boundary.
    pub fn command(&mut self, command: Command) -> Result<(), String> {
        match command {
            Command::OrderImport {
                actor,
                province,
                good,
                amount,
                stockpile,
            } => self.order_import(actor, province, good, amount, stockpile)?,
            Command::KeepHome { actor, good, on } => {
                let policy = &mut self
                    .world
                    .countries
                    .get_mut(actor.0 as usize)
                    .ok_or("Unknown country")?
                    .policy;
                policy.keep_home.retain(|g| *g != good);
                if on {
                    policy.keep_home.push(good);
                }
            }
            Command::CancelImport {
                actor,
                province,
                good,
            } => self.cancel_import(actor, province, good)?,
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
                    return Err("Expansion needs $15.00M, 2 steel and 1 tool at endpoint A".into());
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
            Command::IssueBonds { actor, amount } => {
                if !self.bonds_open() {
                    return Err("Government bonds are traded only in the Earth campaign".into());
                }
                crate::debt::issue(&mut self.world, actor, amount)?;
            }
            Command::RepayBonds { actor, amount } => {
                if !self.bonds_open() {
                    return Err("Government bonds are traded only in the Earth campaign".into());
                }
                crate::debt::repay(&mut self.world, actor, amount)?;
            }
            Command::OpenLane { actor, partner } => self.open_lane(actor, partner)?,
            Command::Purchase {
                actor,
                province,
                good,
                amount,
                stockpile,
            } => self.purchase(actor, province, good, amount, stockpile)?,
            Command::ReleaseReserve {
                actor,
                province,
                good,
                amount,
            } => self.release_reserve(actor, province, good, amount)?,
            Command::ExportReserve {
                actor,
                province,
                good,
                on,
            } => self.export_reserve(actor, province, good, on)?,
            Command::ExpandLane { actor, route } => self.expand_lane(actor, route)?,
            Command::Diplomacy { actor, target, act } => self.diplomacy(actor, target, act)?,
            Command::LaunchAttack { actor, province } => self.launch_attack(actor, province)?,
            Command::ClickStrike {
                actor,
                province,
                weapon,
            } => self.click_strike(actor, province, weapon)?,
            Command::SetAutoFight {
                actor,
                days,
                permille,
            } => self.set_auto_fight(actor, days, permille)?,
            Command::Station {
                actor,
                province,
                change,
            } => self.station(actor, province, change)?,
            Command::Recruit { actor, divisions } => self.recruit(actor, divisions)?,
            Command::AllocateSkill { actor, skill, up } => self.allocate(actor, skill, up)?,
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
                    Build::MachineToolWorkshop => {
                        if p.machine_tool_workshops == 0 {
                            return Err("No basic machine-tool workshop to close".into());
                        }
                        p.machine_tool_workshops -= 1;
                        let previous_batches = p.workshop_last_batches;
                        p.workshop_last_batches = p
                            .workshop_last_batches
                            .min(u32::from(p.machine_tool_workshops));
                        p.last_batches[Good::MachineTools] -=
                            previous_batches - p.workshop_last_batches;
                    }
                    Build::Industry(i) => {
                        if p.industries[i.index()] == 0 {
                            return Err("No installed facility of this type".into());
                        }
                        if p.industries[i.index()]
                            <= crate::enterprise::private_levels(&self.world, province, i)
                        {
                            return Err("These works are privately owned".into());
                        }
                        let installed =
                            self.world.provinces[province.0 as usize].industries[i.index()];
                        let recovered = build.salvage_on(self.world.map, installed);
                        self.world.store_salvage(province, recovered)?;
                        let p = &mut self.world.provinces[province.0 as usize];
                        p.industries[i.index()] -= 1;
                        p.last_batches[i.index()] = p.last_batches[i.index()].min(
                            crate::society::batches_for(p.industries[i.index()], 1300)
                                + if i.output() == Good::MachineTools {
                                    p.workshop_last_batches
                                } else {
                                    0
                                },
                        );
                    }
                    Build::PowerPlant(k) => {
                        if p.grid_level == 0 || p.generation[k.index()] < 24 {
                            return Err("No complete plant level to close".into());
                        }
                        p.generation[k.index()] -= 24;
                        p.grid_level -= 1;
                        p.energy -= 24;
                        p.power_output = p.power_output.min(p.energy);
                        p.energy_used = p.energy_used.min(p.energy);
                    }
                    Build::Grid => {
                        if p.grid_level == 0
                            || p.energy.saturating_sub(p.generation.iter().sum()) < 24
                        {
                            return Err("No installed grid capacity to remove".into());
                        }
                        p.grid_level -= 1;
                        p.energy -= 24;
                        p.power_output = p.power_output.min(p.energy);
                        p.energy_used = p.energy_used.min(p.energy);
                    }
                    Build::School => {
                        if p.schools == 0 {
                            return Err("No schools to close".into());
                        }
                        p.schools -= 1;
                    }
                    Build::MilitaryBase => {
                        if p.military_bases == 0 {
                            return Err("No military base to close".into());
                        }
                        p.military_bases -= 1;
                        if p.military_bases == 0 {
                            self.world.countries[actor.0 as usize]
                                .army
                                .stationed
                                .retain(|(base, _)| *base != province);
                        }
                    }
                    Build::University => {
                        if p.universities == 0 {
                            return Err("No university to close".into());
                        }
                        p.universities -= 1;
                    }
                    Build::IndustrialPark => {
                        if p.industrial_parks == 0 {
                            return Err("No industrial park to close".into());
                        }
                        p.industrial_parks -= 1;
                    }
                    Build::RoadAccess => {
                        if p.road_access == 0 {
                            return Err("No road access to close".into());
                        }
                        p.road_access -= 1;
                    }
                    Build::Port => {
                        if p.ports == 0 {
                            return Err("No port to close".into());
                        }
                        p.ports -= 1;
                    }
                }
            }
            Command::UpgradePlant {
                actor,
                province,
                build,
                anchor,
            } => {
                if !matches!(build, Build::Industry(_) | Build::PowerPlant(_)) {
                    return Err("Only factories and power plants upgrade in place".into());
                }
                let index = province.0 as usize;
                let at = self.world.provinces.get(index).ok_or("Unknown province")?;
                if at.owner != actor {
                    return Err("You can upgrade only in your own territory".into());
                }
                // An upgrade still under way from an older save finishes first,
                // so its new line keeps the number it was promised.
                let level = at.level_of(build);
                if let (Some(job), Build::Industry(industry)) = (&at.construction, build)
                    && job.build == build
                    && self.world.plant_freight.annexes.iter().any(|(a, _)| {
                        a.province == province && a.industry == Some(industry) && a.unit == level
                    })
                {
                    self.finish_project(index);
                }
                let level = self.world.provinces[index].level_of(build);
                if anchor >= level {
                    return Err("That building is not finished yet".into());
                }
                // A new building of the same kind under way here was promised the
                // next level number; a line added now would take it, and the two
                // buildings' stores and freight would swap when it opened.
                if self.world.provinces[index]
                    .construction
                    .as_ref()
                    .is_some_and(|job| job.build == build)
                {
                    return Err(
                        "A new building of this kind is under construction here. Upgrade once it opens"
                            .into(),
                    );
                }
                // It adds to a working building at once, so a project elsewhere
                // in the province neither blocks it nor is disturbed by it.
                self.install_now(actor, province, build)?;
                if let Build::Industry(industry) = build {
                    let site = crate::plant_freight::Terminal {
                        workshop: false,
                        unit: anchor,
                        province,
                        industry: Some(industry),
                    };
                    let annex = crate::plant_freight::Terminal {
                        unit: level,
                        ..site
                    };
                    let annexes = &mut self.world.plant_freight.annexes;
                    annexes.retain(|(a, _)| *a != annex);
                    annexes.push((annex, site));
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
                let level = self.world.provinces[province.0 as usize].level_of(build);
                for (g, material) in build
                    .materials_on(self.world.map, level)
                    .into_iter()
                    .enumerate()
                {
                    if let Some(freight) = &mut self.world.local_freight {
                        // The state's own stockpile pays first; market stock covers the rest.
                        let house = freight
                            .warehouse_mut(province)
                            .expect("validated warehouse");
                        let from_reserve = material.min(house.reserve[g]);
                        house.reserve[g] -= from_reserve;
                        house.stock[g] -= material - from_reserve;
                    } else {
                        c.stock[g] -= material;
                    }
                    self.world.ledger.construction[g] += u64::from(material);
                }
                self.world.provinces[province.0 as usize].construction = Some(Construction {
                    build,
                    days_left: build.days_on(self.world.map),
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
        self.dispatch_checked(actor, from, to, good, amount, None)
    }
    /// [`Self::dispatch_local`] along a path already found, or a fresh one.
    fn dispatch_checked(
        &mut self,
        actor: CountryId,
        from: ProvinceId,
        to: ProvinceId,
        good: Good,
        amount: u32,
        path: Option<crate::provincial_freight::ReservedPath>,
    ) -> Result<(), String> {
        if self.world.besieged(from) || self.world.besieged(to) {
            return Err("The province is under siege".into());
        }
        if let Some(f) = &self.world.local_freight {
            let warehouse = f.warehouse_at(to).ok_or("Unknown destination")?;
            let incoming = path.as_ref().map_or_else(
                || {
                    u64::from(warehouse.reserve[good.index()])
                        + self.world.province_incoming(to, good)
                },
                |p| p.incoming,
            );
            if u64::from(warehouse.stock[good.index()]) + incoming + u64::from(amount)
                > u64::from(warehouse.room())
            {
                return Err(
                    "Destination storage reserved by domestic or international cargo".into(),
                );
            }
        }
        // Cargo may not cross a besieged province either: new transit would keep
        // its freight obligations open and stop ownership ever passing.
        let campaign = self
            .world
            .local_freight
            .as_ref()
            .is_some_and(|f| f.campaign());
        let path = match path {
            Some(path) if self.crosses_siege(&path.links) => {
                return Err("The route crosses a province under siege".into());
            }
            Some(path) => Some(path),
            None if campaign => {
                let graph = self.siege_free_graph();
                let f = self.world.local_freight.as_ref().expect("campaign");
                let links = f
                    .path_in(&graph, actor, from, to)
                    .ok_or("No open freight path")?;
                let incoming = f.incoming(to, good);
                Some(crate::provincial_freight::ReservedPath { links, incoming })
            }
            None => None,
        };
        let freight = self
            .world
            .local_freight
            .as_mut()
            .ok_or("Local logistics is not enabled")?;
        match path {
            Some(path) => freight.dispatch_reserved(actor, from, to, good, amount, path),
            None => freight.dispatch(actor, from, to, good, amount),
        }
    }
    /// Open same-owner corridors that neither start, end nor pass through a
    /// besieged province.
    fn siege_free_graph(&self) -> Vec<Vec<(usize, usize)>> {
        let f = self.world.local_freight.as_ref().expect("campaign");
        let besieged: Vec<bool> = f
            .warehouses()
            .iter()
            .map(|w| self.world.besieged(w.province))
            .collect();
        let mut graph = f.open_graph();
        for (at, edges) in graph.iter_mut().enumerate() {
            if besieged[at] {
                edges.clear();
            } else {
                edges.retain(|(next, _)| !besieged[*next]);
            }
        }
        graph
    }
    fn crosses_siege(&self, links: &[usize]) -> bool {
        self.world.local_freight.as_ref().is_some_and(|f| {
            links.iter().any(|&i| {
                f.links()
                    .get(i)
                    .is_some_and(|l| self.world.besieged(l.a) || self.world.besieged(l.b))
            })
        })
    }

    pub fn advance(&mut self, days: u32) {
        for _ in 0..days {
            self.step();
        }
    }

    /// Each month central banks create a twelfth of [`money_growth_permille`] of
    /// the world's money and pay it to governments by their share of world real
    /// output over the last year; they spend it like taxes. With a fixed stock
    /// of Crowns a growing world economy could only see prices fall. The total
    /// issued is recorded in [`Ledger::issued`].
    fn issue_money(&mut self) {
        let w = &self.world;
        let money: Money = w
            .countries
            .iter()
            .map(|c| (c.treasury + c.industry_cash + c.household_cash).max(0))
            .sum();
        let rate = money_growth_permille(w);
        let total = money * rate / 1_000 / 12;
        // Shared by each country's real output over the last year.
        let output: Vec<Money> = (0..w.countries.len())
            .map(|ci| crate::history::yearly_real_gdp(w, CountryId(ci as u16)).max(0))
            .collect();
        let all: Money = output.iter().sum();
        let mut issued = 0;
        for (c, out) in self.world.countries.iter_mut().zip(output) {
            let new = if all > 0 { total * out / all } else { 0 };
            c.treasury += new;
            issued += new;
        }
        self.world.ledger.issued += issued;
    }

    /// Whether bonds can be sold and are serviced: the Earth campaign.
    fn bonds_open(&self) -> bool {
        self.world.map == MapKind::Earth && self.world.provincial_campaign()
    }

    /// Monthly bond service and AI borrowing ([`crate::debt::month`]), with each
    /// country's war status and the share of its installed levels idle for want
    /// of buyers (permille).
    fn debt_month(&mut self) {
        let n = self.world.countries.len();
        let at_war: Vec<bool> = (0..n)
            .map(|ci| {
                let id = CountryId(ci as u16);
                self.world
                    .wars
                    .iter()
                    .any(|x| x.attacker == id || x.defender == id)
            })
            .collect();
        let mut levels = vec![(0_u64, 0_u64); n];
        for p in &self.world.provinces {
            let slot = &mut levels[p.owner.0 as usize];
            for i in Industry::ALL {
                let level = u64::from(p.industries[i.index()]);
                slot.0 += level;
                if p.status[i.index()] == Bottleneck::Demand {
                    slot.1 += level;
                }
            }
        }
        let slack: Vec<u64> = levels
            .iter()
            .map(|&(all, idle)| (idle * 1_000).checked_div(all).unwrap_or(0))
            .collect();
        crate::debt::month(&mut self.world, &at_war, &slack);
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
        // Preserve paid orders placed between days before prepare clears their
        // reports. Day zero is recorded only if an actual payment occurred.
        if self.world.day > 0
            || self
                .world
                .countries
                .iter()
                .any(|c| c.report.imports > 0 || c.report.exports > 0)
        {
            crate::reporting::record(&mut self.world);
        }
        self.prepare();
        self.arrive();
        if let Some(freight) = &mut self.world.local_freight {
            freight.step().expect("local logistics day limit");
        }
        self.take_over_private_works();
        self.construct();
        crate::plant_freight::prepare(&mut self.world);
        self.refresh_provincial_incoming();
        self.plan_targets();
        self.order_cheap_steel();
        self.working_capital();
        let production = Instant::now();
        self.release_stockpile_to_plants();
        self.sell_food_reserves();
        self.produce();
        crate::plant_freight::dispatch(&mut self.world);
        self.refresh_provincial_incoming();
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
                self.replenish_provinces::<true>();
            }
            self.trade();
            self.fill_import_orders();
        }
        self.timings.market = market.elapsed();
        if self.world.map == MapKind::Earth {
            self.inventory_costs();
        }
        // After every goods purchase and import has settled today's household cash.
        self.services();
        self.company_profits();
        self.dividends();
        self.army_upkeep();
        self.fiscal_budget();
        self.household_income();
        crate::industrialisation::learn(&mut self.world);
        crate::history::tally(&mut self.world);
        let open = self.world.local_freight.is_none() || self.world.provincial_campaign();
        // Campaign rules run on Earth; prototype worlds keep their original economy.
        let earth = self.world.map == MapKind::Earth;
        // On Earth each government reviews its projects on its own day of the
        // week, so the whole world's review does not stall one frame.
        if open && (earth || self.world.day.is_multiple_of(7)) {
            self.invest_ai();
            if earth && self.world.provincial_campaign() {
                self.buy_oversupplied_goods();
            }
        }
        if open && self.world.day.is_multiple_of(7) && earth {
            self.invest_lanes();
            let mut home = self.project_candidates();
            self.invest_private(&mut home);
            self.invest_savings(&mut home);
            self.upgrade_with_cheap_steel();
            self.geopolitics_ai();
        }
        self.resolve_invasion_warning();
        if open {
            self.return_cut_off();
            self.fight();
        }
        if self.world.map == MapKind::Earth && self.world.day.is_multiple_of(MAINTENANCE_DAYS) {
            self.maintenance();
        }
        if self.world.day.is_multiple_of(crate::history::MONTH) {
            self.localise_companies();
            if earth {
                self.labour_market();
            }
            self.army_maintenance();
            if earth && self.world.provincial_campaign() {
                self.issue_money();
                self.debt_month();
                if self.world.day.is_multiple_of(crate::demography::YEAR) {
                    crate::demography::year(&mut self.world);
                }
            }
            self.relations_month();
            crate::history::snapshot(&mut self.world);
            self.award_progress();
        }
        crate::reporting::record(&mut self.world);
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
            table.resize(count, PerGood::splat(0));
            table.fill(PerGood::splat(0));
        }
        self.scratch.workers.resize(self.world.provinces.len(), 0);
        self.scratch.workers.fill(0);
        self.scratch
            .local_population
            .resize(self.world.provinces.len(), 0);
        self.scratch.local_population.fill(0);
        self.scratch
            .local_output
            .resize(self.world.provinces.len(), PerGood::splat(0));
        self.scratch.local_output.fill(PerGood::splat(0));
        self.scratch.population.resize(count, 0);
        self.scratch.population.fill(0);
        self.scratch.service_budget.resize(count, 0);
        self.scratch.service_budget.fill(0);
        self.scratch.routes.resize(count * count, None);
        self.scratch.routes.fill(None);
        for (index, route) in self.world.routes.iter().enumerate() {
            let a = route.a.0 as usize;
            let b = route.b.0 as usize;
            self.scratch.routes[a * count + b] = Some(index);
            self.scratch.routes[b * count + a] = Some(index);
        }
        // Only the goods-producing share of the labour force works in the modelled
        // farms, mines and works; the rest are in services (see
        // `development::Profile::goods_share_permille`). Full share off Earth.
        let share: Vec<u32> = if self.world.map == MapKind::Earth {
            self.world
                .countries
                .iter()
                .map(|c| crate::development::goods_share(&c.name))
                .collect()
        } else {
            vec![1_000; count]
        };
        for s in &self.world.settlements {
            let owner = self.world.provinces[s.province.0 as usize].owner.0 as usize;
            self.scratch.workers[s.province.0 as usize] += s.population / 2 * share[owner] / 1_000;
            self.scratch.local_population[s.province.0 as usize] += s.population;
            self.scratch.population
                [self.world.provinces[s.province.0 as usize].owner.0 as usize] += s.population;
        }
        // Soldiers leave the labour force, evenly across the country's provinces.
        for (p, workers) in self.world.provinces.iter().zip(&mut self.scratch.workers) {
            let ci = p.owner.0 as usize;
            let soldiers = self.world.countries[ci].army.divisions;
            let residents = self.scratch.population[ci];
            if soldiers > 0
                && residents > 0
                && !crate::geopolitics::uses_arsenal(&self.world, p.owner)
            {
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
                    let house = world
                        .local_freight
                        .as_mut()
                        .expect("provincial trade")
                        .warehouse_mut(to)
                        .expect("validated destination");
                    if s.state {
                        house.reserve[s.good.index()] += s.amount;
                    } else {
                        house.stock[s.good.index()] += s.amount;
                    }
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
        let mut finished = vec![];
        for (index, p) in self.world.provinces.iter_mut().enumerate() {
            let Some(job) = &mut p.construction else {
                continue;
            };
            job.days_left -= 1;
            if job.days_left == 0 {
                finished.push(index);
            }
        }
        for index in finished {
            self.finish_project(index);
        }
    }

    /// Installs a province's current project and registers any new plant's depot.
    pub(crate) fn finish_project(&mut self, index: usize) {
        let physical = self.world.map == MapKind::Earth && self.world.provincial_campaign();
        let player = self.world.player();
        let mut new_terminals = vec![];
        {
            let p = &mut self.world.provinces[index];
            let Some(job) = &mut p.construction else {
                return;
            };
            match job.build {
                Build::MachineToolWorkshop => p.machine_tool_workshops += 1,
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
                Build::PowerPlant(k) => {
                    p.energy += 24;
                    p.grid_level += 1;
                    p.generation[k.index()] += 24;
                }
                Build::Grid => {
                    p.energy += 24;
                    p.grid_level += 1;
                }
                Build::School => p.schools += 1,
                Build::MilitaryBase => p.military_bases += 1,
                Build::University => p.universities += 1,
                Build::Port => p.ports += 1,
                Build::IndustrialPark => p.industrial_parks += 1,
                Build::RoadAccess => p.road_access += 1,
            }
            if physical
                && (p.owner == player || job.build == Build::MachineToolWorkshop)
                && let Some(industry) = job.build.industry()
            {
                let workshop = job.build == Build::MachineToolWorkshop;
                let level = if workshop {
                    p.machine_tool_workshops
                } else {
                    p.industries[industry.index()]
                };
                new_terminals.push((
                    crate::plant_freight::Terminal {
                        workshop,
                        unit: level - 1,
                        province: p.id,
                        industry: Some(industry),
                    },
                    p.owner == player,
                ));
            }
            p.construction = None;
        }
        // Registration cannot fall back to pooled production for newly built player plants.
        for (terminal, requires_connection) in new_terminals {
            if let Some(d) = self.world.plant_freight.depot_index(terminal) {
                self.world.plant_freight.depots[d].requires_connection = requires_connection;
            } else if self.world.plant_freight.depots.len() < 4096 {
                self.world
                    .plant_freight
                    .depots
                    .push(crate::plant_freight::Depot {
                        requires_connection,
                        terminal,
                        stock: PerGood::splat(0),
                        last_batches: 0,
                        status: Bottleneck::Freight,
                    });
            }
        }
    }

    fn produce(&mut self) {
        // In local mode, national working targets are shared by every province.
        let campaign = self.world.provincial_campaign();
        // Cargo is owned by the sender's country and is counted only once.
        self.scratch
            .local_committed
            .resize(self.world.countries.len(), PerGood::splat(0));
        self.scratch.local_committed.fill(PerGood::splat(0));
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
        self.scratch
            .plant_depots
            .resize_with(province_count, Vec::new);
        for depots in &mut self.scratch.plant_depots {
            depots.clear();
        }
        for (index, depot) in self.world.plant_freight.depots.iter().enumerate() {
            self.scratch.plant_depots[depot.terminal.province.0 as usize].push(index);
        }
        for offset in 0..province_count {
            let index = (offset + self.world.day as usize % province_count) % province_count;
            let p = &mut self.world.provinces[index];
            p.status.fill(Bottleneck::Idle);
            p.last_batches.fill(0);
            p.workshop_last_batches = 0;
            p.energy_used = 0;
            p.workers_used = 0;
            let owner = p.owner.0 as usize;
            let c = &mut self.world.countries[owner];
            let freight = &mut self.world.local_freight;
            let stock = if let Some(f) = freight.as_mut() {
                &mut f.warehouse_mut(p.id).expect("validated warehouse").stock
            } else {
                &mut c.stock
            };
            let burned = crate::power::dispatch(p, stock);
            for (g, used) in burned.iter().enumerate() {
                self.world.ledger.recipe_inputs[g] += u64::from(*used);
                if campaign {
                    self.scratch.local_committed[owner][g] -= u64::from(*used);
                }
            }
            c.report.power_fuel[0] += burned[Good::Coal];
            c.report.power_fuel[1] += burned[Good::NaturalGas];
            let power = p.power_output;
            // Each installed player factory plans from its own arrived stock.
            // Countries outside the local-factory rollout keep their aggregate work item.
            let mut work = Vec::new();
            let mut individual_workshops = 0;
            for i in Industry::ALL {
                let mut individual = 0;
                let mut any = false;
                for &d in &self.scratch.plant_depots[index] {
                    let depot = &self.world.plant_freight.depots[d];
                    let t = depot.terminal;
                    let installed = if t.workshop {
                        p.machine_tool_workshops
                    } else {
                        p.industries[i.index()]
                    };
                    if t.province == p.id && t.industry == Some(i) && t.unit < installed {
                        work.push((
                            i,
                            Some(d),
                            1,
                            t.recipe(self.world.map).expect("plant"),
                            t.workshop,
                        ));
                        if t.workshop {
                            individual_workshops += 1;
                        } else {
                            individual += 1;
                        }
                        any = true;
                    }
                }
                let pooled = p.industries[i.index()].saturating_sub(individual);
                if pooled > 0 || !any {
                    work.push((i, None, pooled, i.recipe_on(self.world.map), false));
                }
            }
            let pooled_workshops = p
                .machine_tool_workshops
                .saturating_sub(individual_workshops);
            if pooled_workshops > 0 {
                work.push((
                    Industry(Good::MachineTools),
                    None,
                    pooled_workshops,
                    crate::goods::MACHINE_TOOL_WORKSHOP,
                    true,
                ));
            }
            if work.iter().any(|(_, depot, ..)| depot.is_some()) {
                let rotate = self.world.day as usize % work.len();
                work.rotate_left(rotate);
            }
            let mut plans = vec![0; work.len()];
            let mut causes = vec![Bottleneck::Idle; work.len()];
            // Skills and health set workers per batch; institutions set batches per level.
            let labour = c.labour();
            let capacity = c.society.capacity_permille();
            let crew = |r: Recipe| crate::society::workers_per_batch(r.workers, labour);
            let pay = |r: Recipe, level: u32| batch_pay(r.workers, labour, level);
            let level = c.wage;
            let credit = self.scratch.credit.get(owner).copied().unwrap_or(0);
            // Prototype worlds keep their original rules.
            let active_society = c.society.active;
            for (job, &(_, depot, levels, r, workshop)) in work.iter().enumerate() {
                let installed = if workshop {
                    u32::from(levels)
                } else {
                    crate::society::batches_for(levels, capacity)
                };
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
                if depot.is_some_and(|d| {
                    self.world.plant_freight.depots[d].requires_connection
                        && !self.world.plant_freight.connected_to_warehouse(
                            self.world.plant_freight.depots[d].terminal,
                            p.owner,
                            p.ports,
                        )
                }) {
                    limit(0, Bottleneck::Freight);
                }
                // Firms stop batches that lose money at world prices: output value
                // below wages plus inputs valued at what they would sell for. In
                // the campaign, output its own country is short of is worth what
                // replacing it would cost: an import bought into suppliers' working
                // stock at the priority price (twice spot). A chemical plant two
                // Crowns under the world price otherwise stood idle while the
                // country's pharmaceutical and wafer plants starved for chemicals.
                let prices = &self.world.market.prices;
                let short = campaign && self.scratch.orders[owner][r.output.index()] > 0;
                let worth = prices[r.output.index()] * if short { 2 } else { 1 };
                // Firms stop only batches whose output is worth less than their
                // materials. Between that and full profit they run the share of
                // their batches the margin over materials pays the crews for, so
                // the dearest plants in the world cut back first and supply
                // shrinks gradually as a price falls, instead of every plant
                // shutting on the same day and restarting together (the swings).
                // Every batch run still pays its crew in full.
                let gross = Money::from(r.output_amount) * worth
                    - r.inputs
                        .iter()
                        .map(|&(g, q)| Money::from(q) * prices[g])
                        .sum::<Money>();
                let wages = pay(r, level);
                if active_society && gross <= 0 {
                    limit(0, Bottleneck::Unprofitable);
                } else if active_society && gross < wages {
                    limit(
                        (Money::from(installed) * gross / wages) as u32,
                        Bottleneck::Unprofitable,
                    );
                }
                for &(g, input) in r.inputs {
                    let stock = depot.map_or_else(
                        || {
                            freight.as_ref().map_or(c.stock[g.index()], |f| {
                                f.warehouse_at(p.id).expect("validated warehouse").stock[g.index()]
                            })
                        },
                        |d| self.world.plant_freight.depots[d].stock[g],
                    );
                    if let Some(available) = stock.checked_div(input) {
                        limit(available, Bottleneck::Input(g));
                    }
                }
                match r.source {
                    Source::Deposit(crate::natural::ResourceType::IronOre) => {
                        limit(p.iron_deposit / r.output_amount, Bottleneck::Deposit)
                    }
                    Source::Deposit(kind) => limit(
                        (crate::natural::reserve(
                            &self.world.deposits,
                            &self.world.deposit_index,
                            p.id,
                            kind,
                        ) / u64::from(r.output_amount))
                        .min(u64::from(u32::MAX)) as u32,
                        Bottleneck::Deposit,
                    ),
                    _ => {}
                }
                let output = r.output.index();
                // `reserved`: the state stockpile of the output in this
                // warehouse. It takes space but is not for sale.
                let (committed, capacity, reserved) = if let Some(d) = depot {
                    (
                        self.world.plant_freight.depots[d].stock[r.output],
                        crate::plant_freight::CAPACITY,
                        0,
                    )
                } else if let Some(f) = freight.as_ref() {
                    let warehouse = f
                        .warehouses()
                        .iter()
                        .find(|w| w.province == p.id)
                        .expect("validated warehouse");
                    (
                        warehouse.stock[output]
                            + warehouse.reserve[output]
                            + if campaign {
                                self.scratch.provincial_incoming[index][output]
                            } else {
                                f.incoming(p.id, r.output) as u32
                            }
                            + self.scratch.local_output[index][output],
                        warehouse.room(),
                        warehouse.reserve[output],
                    )
                } else {
                    (
                        c.stock[output]
                            + self.scratch.incoming[owner][output]
                            + self.scratch.output[owner][output],
                        STOCK_CAPACITY,
                        0,
                    )
                };
                limit(
                    capacity.saturating_sub(committed) / r.output_amount,
                    Bottleneck::Storage,
                );
                if let Some(d) = depot {
                    let terminal = self.world.plant_freight.depots[d].terminal;
                    let occupied = self.world.plant_freight.occupied(terminal);
                    let consumed: u32 = r.inputs.iter().map(|(_, q)| *q).sum();
                    // Consumed inputs free the same store used by finished output.
                    let net = r.output_amount.saturating_sub(consumed);
                    if net > 0 {
                        limit(
                            (u64::from(crate::plant_freight::CAPACITY).saturating_sub(occupied)
                                / u64::from(net))
                            .min(u64::from(u32::MAX)) as u32,
                            Bottleneck::Storage,
                        );
                    }
                }
                // Firms replenish working buffers and observable export orders, rather than
                // spending their last wages filling a mine's store with unsaleable ore.
                // In the provincial campaign a province produces against its
                // country's open orders (see `plan_orders`), which shrink as each
                // province makes goods. Comparing each province's own stock with
                // the whole national target let every province fill that target
                // separately, a glut multiplied by the number of producers.
                let operating_target = if campaign {
                    self.scratch.orders[owner][output] + u64::from(r.output_amount)
                } else {
                    u64::from(
                        (self.scratch.targets[owner][output]
                            + self.world.market.demand[output]
                            + r.output_amount * 4)
                            .min(STOCK_CAPACITY),
                    )
                };
                let demand_committed = if campaign {
                    0
                } else if freight.is_some() {
                    self.scratch.local_committed[owner][output]
                } else {
                    u64::from(committed)
                };
                if depot.is_none() {
                    limit(
                        (operating_target.saturating_sub(demand_committed)
                            / u64::from(r.output_amount))
                        .min(u64::from(u32::MAX)) as u32,
                        Bottleneck::Demand,
                    );
                }
                if campaign {
                    // Output nobody collects stays at the plant. A province stops
                    // once it holds four days of its own output beyond twice its
                    // working target, so orders it cannot reach (no open corridor,
                    // full links) are left to imports instead of a growing pile.
                    // A factory store empties into the shared warehouse, so its
                    // limit has to count what is already waiting there.
                    // Goods already on a train or in the state stockpile are not
                    // waiting for a buyer, and every line of this industry shares
                    // the one warehouse, so the allowance covers them all.
                    let held = match (depot, freight.as_ref()) {
                        (Some(_), Some(f)) => {
                            let warehouse = f
                                .warehouses()
                                .iter()
                                .find(|w| w.province == p.id)
                                .expect("validated warehouse");
                            committed
                                + warehouse.stock[output]
                                + self.scratch.local_output[index][output]
                        }
                        // A state stockpile is not waiting for a buyer: counting
                        // it left Eastasia's bakeries idle beside empty shops.
                        _ => committed - reserved,
                    };
                    // Two weeks gives a factory room to start above an opening
                    // stock of its own product, while still ending a glut early.
                    // A machine-tool workshop is counted apart from the
                    // industry levels and makes one batch per workshop.
                    let (days, lines) = if depot.is_some() && workshop {
                        (14, u32::from(p.machine_tool_workshops))
                    } else if depot.is_some() {
                        (14, u32::from(p.industries[Industry(r.output).index()]) * 4)
                    } else {
                        (4, installed)
                    };
                    let own = self.scratch.provincial_targets[index][output] * 2
                        + lines * r.output_amount * days;
                    limit(
                        own.saturating_sub(held) / r.output_amount,
                        Bottleneck::Demand,
                    );
                }
                limit(
                    ((c.industry_cash + credit) / pay(r, level)).clamp(0, i64::from(u32::MAX))
                        as u32,
                    Bottleneck::Cash,
                );
                plans[job] = batches;
                causes[job] = cause;
            }
            let energy_demand: u32 = work
                .iter()
                .enumerate()
                .map(|(job, (_, _, _, r, _))| plans[job] * r.energy)
                .sum();
            for (job, &(i, depot, _, r, workshop)) in work.iter().enumerate() {
                let planned = plans[job];
                let mut batches = planned;
                let mut cause = causes[job];
                let mut limit = |amount: u32, reason| {
                    if amount < batches {
                        batches = amount;
                        cause = reason;
                    }
                };
                if r.energy > 0 {
                    limit(planned * power / energy_demand.max(1), Bottleneck::Power);
                }
                limit(
                    ((c.industry_cash + credit) / pay(r, level)).clamp(0, i64::from(u32::MAX))
                        as u32,
                    Bottleneck::Cash,
                );
                // Several industries can share an input (coal feeds blast furnaces,
                // steel works and cement works): each takes from what earlier plants
                // in this province left.
                for &(good, input) in r.inputs {
                    let left = if let Some(d) = depot {
                        self.world.plant_freight.depots[d].stock[good]
                    } else {
                        match freight.as_ref() {
                            Some(f) => {
                                f.warehouse_at(p.id).expect("validated warehouse").stock[good]
                            }
                            None => c.stock[good],
                        }
                    };
                    limit(left / input, Bottleneck::Input(good));
                }
                // Multiple individual mines may share a finite deposit. Recheck after
                // earlier factories consumed their allocation, before subtracting stock.
                match r.source {
                    Source::Deposit(crate::natural::ResourceType::IronOre) => {
                        limit(p.iron_deposit / r.output_amount, Bottleneck::Deposit)
                    }
                    Source::Deposit(kind) => limit(
                        (crate::natural::reserve(
                            &self.world.deposits,
                            &self.world.deposit_index,
                            p.id,
                            kind,
                        ) / u64::from(r.output_amount))
                        .min(u64::from(u32::MAX)) as u32,
                        Bottleneck::Deposit,
                    ),
                    _ => {}
                }
                // Every input is removed now; all outputs become available together after planning.
                for &(good, input) in r.inputs {
                    let g = good.index();
                    let used = input * batches;
                    if let Some(d) = depot {
                        self.world.plant_freight.depots[d].stock[good] -= used;
                    } else if let Some(f) = freight.as_mut() {
                        f.warehouse_mut(p.id).expect("validated warehouse").stock[g] -= used;
                        self.scratch.local_committed[owner][g] -= u64::from(used);
                    } else {
                        c.stock[g] -= used;
                    }
                    self.world.ledger.recipe_inputs[g] += u64::from(used);
                }
                let made = batches * r.output_amount;
                let output = r.output.index();
                if campaign {
                    let open = &mut self.scratch.orders[owner][output];
                    *open = open.saturating_sub(u64::from(made));
                }
                if let Some(d) = depot {
                    self.world.plant_freight.depots[d].stock[r.output] += made;
                } else if freight.is_some() {
                    self.scratch.local_output[index][output] += made;
                    self.scratch.local_committed[owner][output] += u64::from(made);
                } else {
                    self.scratch.output[owner][output] += made;
                }
                c.report.produced[output] += made;
                self.world.ledger.produced[output] += u64::from(made);
                match r.source {
                    Source::Deposit(crate::natural::ResourceType::IronOre) => {
                        p.iron_deposit -= made;
                        crate::natural::consume_iron(&mut self.world.deposits, p.id, made);
                    }
                    Source::Deposit(kind) => crate::natural::consume(
                        &mut self.world.deposits,
                        &self.world.deposit_index,
                        p.id,
                        kind,
                        made,
                    ),
                    _ => {}
                }
                let workers = batches * crew(r);
                let wages = Money::from(batches) * pay(r, level);
                c.industry_cash -= wages;
                c.household_cash += wages;
                c.report.workers += workers;
                c.report.wages += wages;
                p.workers_used += workers;
                p.energy_used += batches * r.energy;
                p.last_batches[i.index()] += batches;
                if workshop {
                    p.workshop_last_batches += batches;
                }
                if p.status[i.index()] == Bottleneck::Idle || cause != Bottleneck::Operating {
                    p.status[i.index()] = cause;
                }
                if let Some(d) = depot {
                    self.world.plant_freight.depots[d].last_batches = batches;
                    self.world.plant_freight.depots[d].status = cause;
                }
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
            c.demand.fill(0);
            let basic: Inventory =
                PerGood::with(&crate::households::needs(population, 0, 0, &prices, earth));
            // Only unmet necessities fall back to bread, not luxury meal plans.
            let mut short = 0;
            let budget = if earth {
                let total = crate::households::spending(c.income, c.household_cash);
                let basket: Money = Good::ALL
                    .iter()
                    .map(|g| Money::from(basic[*g]) * prices[*g])
                    .sum();
                let spare = (total - basket).max(0);
                let goods = spare * Money::from(crate::development::goods_share(&c.name)) / 1_000;
                self.scratch.service_budget[index] = spare - goods;
                goods
            } else {
                0
            };
            for (good, need) in crate::households::planned_needs(
                population,
                c.household_cash,
                budget,
                &prices,
                earth,
                &mut c.purchase_plans,
            ) {
                let need = if good == Good::Bread {
                    need + short
                } else {
                    need
                };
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
                crate::households::settle_plan(
                    &mut c.purchase_plans,
                    good,
                    amount,
                    basic[g],
                    price,
                );
                c.report.household_consumed[g] = amount;
                c.report.wanted[g] = need;
                c.demand[g] = need;
                self.world.ledger.consumed[g] += u64::from(amount);
                if good == Good::Bread {
                    c.report.unmet_food = need - amount;
                } else if crate::households::is_food(good) {
                    short += basic[g].saturating_sub(amount);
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
            country.demand.fill(0);
            let basic: Inventory =
                PerGood::with(&crate::households::needs(population, 0, 0, &prices, earth));
            let mut short = 0;
            let budget = if earth {
                let total = crate::households::spending(country.income, country.household_cash);
                let basket: Money = Good::ALL
                    .iter()
                    .map(|g| Money::from(basic[*g]) * prices[*g])
                    .sum();
                let spare = (total - basket).max(0);
                let goods =
                    spare * Money::from(crate::development::goods_share(&country.name)) / 1_000;
                self.scratch.service_budget[index] = spare - goods;
                goods
            } else {
                0
            };
            for (good, need) in crate::households::planned_needs(
                population,
                country.household_cash,
                budget,
                &prices,
                earth,
                &mut country.purchase_plans,
            ) {
                let need = if good == Good::Bread {
                    need + short
                } else {
                    need
                };
                let g = good.index();
                let price = self.world.market.prices[g];
                let mut cumulative = 0_u64;
                let mut allocated = 0_u64;
                let mut bought = 0_u32;
                let mut from_reserve = 0_u32;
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
                    // An AI government sells food from its stockpile to hungry
                    // households once the shops are empty, for the treasury.
                    // Cascadia's state held 4,578 bread while its people went
                    // without: households could not reach it, and its bakeries
                    // counted it as stock and stood idle.
                    if country.ai && crate::households::is_food(good) {
                        let more = (local_need - amount)
                            .min(warehouse.reserve[g])
                            .min((country.household_cash / price).min(i64::from(u32::MAX)) as u32);
                        warehouse.reserve[g] -= more;
                        country.household_cash -= Money::from(more) * price;
                        country.treasury += Money::from(more) * price;
                        from_reserve += more;
                    }
                }
                let bought_from_shops = bought;
                let bought = bought + from_reserve;
                let paid = Money::from(bought_from_shops) * price;
                let tax = country.policy.tax_on(paid);
                country.industry_cash += paid - tax;
                country.treasury += tax;
                country.report.sales += paid;
                country.report.tax += tax;
                crate::households::settle_plan(
                    &mut country.purchase_plans,
                    good,
                    bought,
                    basic[g],
                    price,
                );
                country.report.household_consumed[g] = bought;
                country.report.wanted[g] = need;
                country.demand[g] = need;
                self.world.ledger.consumed[g] += u64::from(bought);
                if good == Good::Bread {
                    country.report.unmet_food = need - bought;
                    country.unfed += u64::from(need - bought);
                } else if crate::households::is_food(good) {
                    short += basic[g].saturating_sub(bought);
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
            .map(|p| {
                self.world
                    .province_target_for(p.id, self.scratch.local_population[p.id.0 as usize])
            })
            .collect();
        let inbound_days = self.inbound_days();
        for d in &self.world.plant_freight.depots {
            let needs = crate::plant_freight::target(&self.world, d.terminal);
            let daily = crate::plant_freight::daily_inputs(&self.world, d.terminal);
            let province = d.terminal.province.0 as usize;
            let target = &mut self.scratch.provincial_targets[province];
            for g in Good::ALL {
                let missing = needs[g].saturating_sub(d.stock[g]);
                // Arrivals cannot create a shortage when stock already meets the target.
                let shortage = if missing == 0 {
                    0
                } else {
                    missing.saturating_sub(self.world.plant_freight.incoming(d.terminal, g))
                };
                // Cargo on its way to the warehouse counts against the order, so
                // the target must cover the trip or the factory outruns its supply.
                let transit = inbound_days
                    .get(&(province, g.index()))
                    .map_or(0, |days| daily[g] * days);
                target[g] = (target[g] + shortage + transit).min(STOCK_CAPACITY / 2);
            }
        }
        if self.world.map == MapKind::Earth {
            // Retailers stock four days of what households asked for beyond the
            // basic need already in the targets, in each province by population.
            // Without this, rich households' spending on manufactures that are not
            // made at home never became an import order, and the money stayed idle.
            let mut allocated_population = vec![0_u64; self.world.countries.len()];
            for (p, target) in self
                .world
                .provinces
                .iter()
                .zip(&mut self.scratch.provincial_targets)
            {
                let ci = p.owner.0 as usize;
                let population = self.scratch.population[ci];
                let residents = u64::from(population.max(1));
                let local = u64::from(self.scratch.local_population[p.id.0 as usize]);
                let before = allocated_population[ci];
                allocated_population[ci] += local;
                let basic = crate::households::basic_needs(population);
                for g in Good::ALL {
                    // Food is already covered: each province's target holds four
                    // days of its whole ration, with bread standing in for forms
                    // too small to stock. Adding households' bread substitutions
                    // again counted the shortfall twice and held bread bids above
                    // any stock the world could hold. Packaged meals are both a
                    // food form and a discretionary purchase: what households buy
                    // beyond their ration from spare cash must still be stocked,
                    // or it never became an order and meal works stood idle
                    // while Eastasia's households held millions of meals unbought.
                    if crate::households::is_food(g) && !crate::households::is_discretionary(g) {
                        continue;
                    }
                    let extra =
                        self.world.countries[ci].demand[g.index()].saturating_sub(basic[g.index()]);
                    let total = u64::from(extra) * 4;
                    let share =
                        (total * (before + local) / residents - total * before / residents) as u32;
                    target[g.index()] = (target[g.index()] + share).min(STOCK_CAPACITY / 2);
                }
            }
        }
        if self.world.map == MapKind::Earth {
            // The army's unfilled equipment becomes an order at the country's most
            // populous province, where the treasury collects it.
            let n = self.world.countries.len();
            let mut depot: Vec<Option<(u32, usize)>> = vec![None; n];
            for p in &self.world.provinces {
                let people = self.scratch.local_population[p.id.0 as usize];
                let slot = &mut depot[p.owner.0 as usize];
                if slot.is_none_or(|(best, _)| people > best) {
                    *slot = Some((people, p.id.0 as usize));
                }
            }
            for (ci, slot) in depot.into_iter().enumerate() {
                let Some((_, pi)) = slot else { continue };
                let id = CountryId(ci as u16);
                let mut wanted = Simulation::equipment_order(&self.world, id);
                // Rifles and ammunition for the divisions it plans to raise in the
                // next few weeks, bought like anything else: from home industry
                // or imported, with real money.
                if !crate::geopolitics::uses_arsenal(&self.world, id) {
                    let army = &self.world.countries[ci].army;
                    let lot = army
                        .target
                        .saturating_sub(army.divisions)
                        .min(crate::geopolitics::MAX_WAR_BATCH * 2);
                    for (g, q) in crate::geopolitics::division_materials_for(true)
                        .into_iter()
                        .enumerate()
                    {
                        wanted[g] += q * lot;
                    }
                }
                // An army at war keeps three war ticks of ammunition and fuel.
                if self
                    .world
                    .wars
                    .iter()
                    .any(|x| x.attacker == id || x.defender == id)
                {
                    let divisions = if crate::geopolitics::uses_arsenal(&self.world, id) {
                        0
                    } else {
                        self.world.countries[ci].army.divisions
                    };
                    for (g, q) in crate::geopolitics::war_supplies(divisions)
                        .into_iter()
                        .enumerate()
                    {
                        wanted[g] += q * 3;
                    }
                }
                let target = &mut self.scratch.provincial_targets[pi];
                for (g, q) in wanted.into_iter().enumerate() {
                    target[g] = (target[g] + q).min(STOCK_CAPACITY / 2);
                }
            }
        }
        for country in &self.world.countries {
            if let Some((province, build)) = country.public_project {
                let p = &self.world.provinces[province.0 as usize];
                if p.owner != country.id || p.construction.is_some() {
                    continue;
                }
                if let Ok(cost) = self.world.build_site_quote(country.id, province, build) {
                    let need = self.project_goods(province, build);
                    let stock = self.world.province_stock(province);
                    let materials: Money = need
                        .iter()
                        .enumerate()
                        .map(|(g, q)| {
                            Money::from(q.saturating_sub(stock[g])) * self.world.market.prices[g]
                        })
                        .sum();
                    if country.treasury >= cost + materials + 500 {
                        let target = &mut self.scratch.provincial_targets[province.0 as usize];
                        for g in Good::ALL {
                            target[g] = target[g].max(need[g]).min(STOCK_CAPACITY / 2);
                        }
                    }
                }
            }
        }
        self.plan_orders();
        for c in &self.world.countries {
            let ci = c.id.0 as usize;
            let pop = self.scratch.population[ci];
            let mut t = crate::households::basic_needs_on(pop, self.world.map);
            for v in t.iter_mut() {
                *v *= 4;
            }
            t[Good::Steel] += 8;
            t[Good::Tools] += 6;
            self.scratch.targets[ci] = t;
        }
        for p in &self.world.provinces {
            let target = &mut self.scratch.targets[p.owner.0 as usize];
            for (index, fuel) in [Good::Coal, Good::NaturalGas].into_iter().enumerate() {
                target[fuel] += (p.generation[index] * 4).div_ceil(crate::power::FUEL_MW_DAYS);
            }
            for i in Industry::ALL {
                let level = u32::from(p.industries[i.index()]);
                if level == 0 {
                    continue;
                }
                for &(g, input) in i.recipe_on(self.world.map).inputs {
                    target[g] += input * level * BATCHES_PER_LEVEL * 3;
                }
            }
        }
    }

    /// Open orders for the day in the provincial campaign: the sum of every
    /// province's shortfall against its working target (stock and cargo on the
    /// way count), so a region short of grain is served even when another holds
    /// a surplus it cannot ship; plus, when the world's import orders exceed the
    /// stock offered, that shortfall, so exporters produce only for buyers who
    /// are not already served.
    fn plan_orders(&mut self) {
        let n = self.world.countries.len();
        self.scratch.orders.resize(n, PerGood::splat(0));
        self.scratch.orders.fill(PerGood::splat(0));
        let Some(freight) = self.world.local_freight.as_ref().filter(|f| f.campaign()) else {
            return;
        };
        for w in freight.warehouses() {
            let i = w.province.0 as usize;
            let (target, incoming) = (
                self.scratch.provincial_targets[i],
                self.scratch.provincial_incoming[i],
            );
            for g in 0..GOOD_COUNT {
                self.scratch.orders[w.owner.0 as usize][g] +=
                    u64::from(target[g].saturating_sub(w.stock[g] + incoming[g]));
            }
        }
        // The world's shortfall is shared among its producers by capacity.
        // Showing each of them the whole of it made every one fill it alone.
        let mut levels = vec![PerGood::splat(0_u64); n];
        let mut world_levels = PerGood::splat(0_u64);
        for p in &self.world.provinces {
            let owner = p.owner.0 as usize;
            for i in Industry::ALL {
                // A mine on a worked-out deposit cannot fill an order: sharing
                // the world's shortfall with it lost that share (476 of 843
                // crude-oil levels were on spent deposits while oil sat at its
                // ceiling).
                if p.status[i.index()] == Bottleneck::Deposit {
                    continue;
                }
                let installed = u64::from(p.industries[i.index()]);
                let g = i.output().index();
                levels[owner][g] += installed;
                world_levels[g] += installed;
            }
            let workshops = u64::from(p.machine_tool_workshops);
            levels[owner][Good::MachineTools] += workshops;
            world_levels[Good::MachineTools] += workshops;
        }
        let market = &self.world.market;
        for (ci, orders) in self.scratch.orders.iter_mut().enumerate() {
            for (g, open) in orders.iter_mut().enumerate() {
                let shortfall = u64::from(market.demand[g].saturating_sub(market.supply[g]));
                if world_levels[g] > 0 {
                    *open += (shortfall * levels[ci][g]).div_ceil(world_levels[g]);
                }
            }
        }
        // Standing import orders are shared the same way among the producers
        // that could sell to the buyer (every country but the buyer itself).
        for o in &self.world.import_orders {
            let (buyer, g) = (o.actor.0 as usize, o.good.index());
            let others = world_levels[g] - levels[buyer][g];
            if others == 0 {
                continue;
            }
            // At most what the order can buy in a day; more would sit unsold.
            let owed = u64::from(o.remaining.min(crate::lanes::IMPORT_DAILY));
            for (ci, orders) in self.scratch.orders.iter_mut().enumerate() {
                if ci != buyer && levels[ci][g] > 0 {
                    orders[g] += (owed * levels[ci][g]).div_ceil(others);
                }
            }
        }
    }

    /// A state stockpile that factories and generators could not touch left
    /// plants idle beside a full warehouse. Whatever they need for the next ten
    /// days moves into market stock; both sit in the same warehouse.
    fn release_stockpile_to_plants(&mut self) {
        let w = &self.world;
        if w.local_freight.is_none() {
            return;
        }
        let mut wanted = std::collections::BTreeMap::<(u16, usize), u32>::new();
        for d in &w.plant_freight.depots {
            let t = d.terminal;
            let owner = w.provinces[t.province.0 as usize].owner.0 as usize;
            let capacity = w.countries[owner].society.capacity_permille();
            if let Some(r) = t.recipe(w.map) {
                for &(good, per_batch) in r.inputs {
                    *wanted.entry((t.province.0, good.index())).or_default() +=
                        per_batch * t.batches(capacity) * PLANT_STOCK_DAYS;
                }
            }
        }
        for p in w.provinces.iter().filter(|p| p.owner == w.player()) {
            for kind in [crate::PowerKind::Coal, crate::PowerKind::Gas] {
                let megawatts = p.generation[kind.index()];
                if let (true, Some(fuel)) = (megawatts > 0, kind.fuel()) {
                    *wanted.entry((p.id.0, fuel.index())).or_default() +=
                        (megawatts * PLANT_STOCK_DAYS).div_ceil(crate::power::FUEL_MW_DAYS);
                }
            }
        }
        let freight = self.world.local_freight.as_mut().expect("checked above");
        for ((province, good), want) in wanted {
            let Some(house) = freight.warehouse_mut(ProvinceId(province)) else {
                continue;
            };
            let moved = want
                .saturating_sub(house.stock[good])
                .min(house.reserve[good]);
            house.reserve[good] -= moved;
            house.stock[good] += moved;
        }
    }

    /// Daily: an AI government sells stockpiled food to its firms, at the
    /// market price paid to the treasury, until the warehouse holds twice its
    /// working target. Shoppers buy only from their own province and freight
    /// moves only market stock, so food in the stockpile fed nobody beyond its
    /// own province: Eastasia's state held 58,000 bread while 37 of its 69
    /// provinces had none in the shops.
    fn sell_food_reserves(&mut self) {
        if self.world.map != MapKind::Earth || !self.world.provincial_campaign() {
            return;
        }
        let prices = self.world.market.prices;
        let n = self.world.provinces.len();
        for i in 0..n {
            let province = ProvinceId(i as u16);
            let owner = self.world.provinces[i].owner.0 as usize;
            if !self.world.countries[owner].ai {
                continue;
            }
            let target = self.scratch.provincial_targets[i];
            for good in crate::households::FOOD.map(|(g, _)| g) {
                let g = good.index();
                let price = prices[g].max(1);
                let freight = self.world.local_freight.as_mut().expect("campaign");
                let Some(house) = freight.warehouse_mut(province) else {
                    break;
                };
                let cash = self.world.countries[owner].industry_cash.max(0);
                let moved = (target[g] * 2)
                    .saturating_sub(house.stock[g])
                    .min(house.reserve[g])
                    .min((cash / price).min(i64::from(u32::MAX)) as u32);
                if moved == 0 {
                    continue;
                }
                house.reserve[g] -= moved;
                house.stock[g] += moved;
                let c = &mut self.world.countries[owner];
                c.industry_cash -= Money::from(moved) * price;
                c.treasury += Money::from(moved) * price;
            }
        }
    }

    /// On its review day each AI government with money to spare buys into its
    /// state stockpile whatever the world has too much of. The goods are paid for
    /// from the treasury and leave the market, so makers always find a buyer.
    fn buy_oversupplied_goods(&mut self) {
        let n = self.world.countries.len();
        let day = self.world.day;
        let rivals = self.world.countries.iter().filter(|c| c.ai).count().max(1) as u32;
        for ci in 0..n {
            let c = &self.world.countries[ci];
            if !c.ai || c.treasury < GLUT_BUYER_FLOOR || !(day + ci as u64).is_multiple_of(7) {
                continue;
            }
            let actor = c.id;
            let mut budget = c.treasury / 100;
            let owned: Vec<ProvinceId> = self
                .world
                .provinces
                .iter()
                .filter(|p| p.owner == actor)
                .map(|p| p.id)
                .collect();
            let Some(&province) = owned.get((day / 7) as usize % owned.len().max(1)) else {
                continue;
            };
            let market = &self.world.market;
            // No food into the stockpile while its own people go short of it:
            // Eastasia's state held 56,549 bread, its bakeries counted it as
            // stock and stopped, and a tenth of its households went hungry.
            let hungry = c.report.unmet_food > 0;
            let mut gluts: Vec<(Money, Good, u32)> = Good::ALL
                .into_iter()
                .filter(|g| !(hungry && crate::households::is_food(*g)))
                .filter_map(|g| {
                    let surplus = market.supply[g].saturating_sub(market.demand[g]);
                    let price = market.prices[g];
                    (surplus > 0 && price <= g.base_price() * 2).then_some((
                        Money::from(surplus) * price,
                        g,
                        surplus,
                    ))
                })
                .collect();
            gluts.sort_by_key(|(value, g, _)| (std::cmp::Reverse(*value), g.index()));
            for (_, good, surplus) in gluts.into_iter().take(GLUT_GOODS) {
                let price = self.world.market.prices[good].max(1);
                let wanted = (surplus / rivals + 1)
                    .min((budget / price).clamp(0, i64::from(crate::lanes::PURCHASE_MAX)) as u32);
                if wanted == 0 {
                    continue;
                }
                // Spare stock only: a government does not bid up others' working stock.
                let Ok(quote) = self.world.purchase_quote(actor, province, good, wanted) else {
                    continue;
                };
                let spare = quote.amount - quote.premium_amount;
                if spare > 0
                    && self
                        .command(Command::Purchase {
                            actor,
                            province,
                            good,
                            amount: spare,
                            stockpile: true,
                        })
                        .is_ok()
                {
                    budget -= Money::from(spare) * price;
                }
            }
        }
    }

    fn steel_is_cheap(&self) -> bool {
        self.world.map == MapKind::Earth
            && self.world.market.prices[Good::Steel] * 4 < Good::Steel.base_price() * 3
    }

    /// While steel is cheap, AI provinces with working factories order enough for
    /// an upgrade, so spare steel always has a buyer.
    fn order_cheap_steel(&mut self) {
        if !self.steel_is_cheap() {
            return;
        }
        for (p, target) in self
            .world
            .provinces
            .iter()
            .zip(&mut self.scratch.provincial_targets)
        {
            if self.world.countries[p.owner.0 as usize].ai
                && p.status.contains(&Bottleneck::Operating)
            {
                target[Good::Steel] = (target[Good::Steel] + STEEL_SINK).min(STOCK_CAPACITY / 2);
            }
        }
    }

    /// Weekly: each AI country puts cheap steel into its single most profitable
    /// working factory making something not in oversupply, if it has the power
    /// to run the extra level. One a week keeps this a steel sink: upgrading
    /// every province let capacity outrun demand and sank food prices.
    fn upgrade_with_cheap_steel(&mut self) {
        if !self.steel_is_cheap() {
            return;
        }
        let w = &self.world;
        let expected = crate::enterprise::expected_prices(w);
        let mut best: Vec<Option<(Money, ProvinceId, Industry)>> = vec![None; w.countries.len()];
        for p in &w.provinces {
            let owner = p.owner.0 as usize;
            if !w.countries[owner].ai || w.besieged(p.id) {
                continue;
            }
            // Too little steel delivered here simply leaves it for next week.
            for i in Industry::ALL {
                let next = Build::Industry(i).materials_on(w.map, p.industries[i.index()]);
                let energy = i.recipe_on(w.map).energy;
                if p.industries[i.index()] == 0
                    || p.status[i.index()] != Bottleneck::Operating
                    || expected[i.output()] < i.output().base_price()
                    || p.energy_used + energy * 4 > p.power_output
                    || w.province_stock(p.id)[Good::Steel] < next[Good::Steel]
                {
                    continue;
                }
                let margin = crate::enterprise::expected_margin(w, i, p.owner, &expected);
                if margin > 0 && best[owner].is_none_or(|b| margin > b.0) {
                    best[owner] = Some((margin, p.id, i));
                }
            }
        }
        for (owner, choice) in best.into_iter().enumerate() {
            if let Some((_, province, industry)) = choice {
                let actor = CountryId(owner as u16);
                let _ = self.install_now(actor, province, Build::Industry(industry));
            }
        }
    }

    /// Pays for a level and installs it at once, leaving any project already under
    /// way in the province untouched.
    fn install_now(
        &mut self,
        actor: CountryId,
        province: ProvinceId,
        build: Build,
    ) -> Result<(), String> {
        let index = province.0 as usize;
        let waiting = self.world.provinces[index].construction.take();
        let paid = self.command(Command::Build {
            actor,
            province,
            build,
        });
        if paid.is_ok() {
            self.finish_project(index);
        }
        self.world.provinces[index].construction = waiting;
        paid
    }

    fn refresh_provincial_incoming(&mut self) {
        let n = self.world.provinces.len();
        self.scratch
            .provincial_incoming
            .resize(n, PerGood::splat(0));
        self.scratch.provincial_incoming.fill(PerGood::splat(0));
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
        for c in &self.world.plant_freight.cargo {
            if c.to.industry.is_none() {
                self.scratch.provincial_incoming[c.to.province.0 as usize][c.good] += c.amount;
            }
        }
    }
    /// Mean trip, weighted by quantity and rounded up, of goods now travelling to
    /// each province that has factory stores, keyed by province and good. Observed
    /// cargo, not a forecast: nothing in transit means no allowance is needed.
    fn inbound_days(&self) -> std::collections::BTreeMap<(usize, usize), u32> {
        let mut sited = vec![false; self.world.provinces.len()];
        for d in &self.world.plant_freight.depots {
            sited[d.terminal.province.0 as usize] = true;
        }
        let mut trips = std::collections::BTreeMap::<(usize, usize), (u64, u64)>::new();
        let mut add = |to: usize, good: Good, amount: u32, days: u64| {
            if sited[to] {
                let trip = trips.entry((to, good.index())).or_default();
                trip.0 += u64::from(amount);
                trip.1 += u64::from(amount) * days;
            }
        };
        if !self.world.plant_freight.depots.is_empty() {
            for s in &self.world.shipments {
                if let Some(to) = s.to_province {
                    add(to.0 as usize, s.good, s.amount, s.arrives - s.departed);
                }
            }
            if let Some(f) = &self.world.local_freight {
                for c in f.cargo() {
                    add(
                        c.to.0 as usize,
                        c.good,
                        c.quantity,
                        u64::from(c.arrival - c.departed),
                    );
                }
            }
        }
        trips
            .into_iter()
            .map(|(key, (amount, days))| (key, days.div_ceil(amount) as u32))
            .collect()
    }
    /// Deterministic standing warehouse orders. Buyers cannot consume inbound cargo;
    /// every movement uses the ordinary path/capacity/reservation validator.
    fn replenish_provinces<const CACHED: bool>(&mut self) {
        let n = self.world.provinces.len();
        let graph = self.siege_free_graph();
        // Dispatching changes no siege, so each province is checked once.
        let besieged: Vec<bool> = (0..n)
            .map(|p| self.world.besieged(ProvinceId(p as u16)))
            .collect();
        // Preserve the rotated global priority within each owner while avoiding
        // a full world scan for every good and destination.
        let mut suppliers = vec![Vec::new(); self.world.countries.len()];
        for offset in 0..n {
            let id = ProvinceId(((offset + self.world.day as usize) % n) as u16);
            suppliers[self.world.provinces[id.0 as usize].owner.0 as usize].push(id);
        }
        // Food first, then the rest in a daily rotation: links are shared by
        // every good, and on the busiest ones bread found the day's capacity
        // already taken by steel and coal while whole provinces went hungry.
        let rotated =
            (0..GOOD_COUNT).map(|go| Good::ALL[(go + self.world.day as usize) % GOOD_COUNT]);
        let order: Vec<Good> = rotated
            .clone()
            .filter(|g| crate::households::is_food(*g))
            .chain(rotated.filter(|g| !crate::households::is_food(*g)))
            .collect();
        for good in order {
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
                let stock = self.world.province_stock_ref(to)[g];
                let mut need = self.scratch.provincial_targets[to.0 as usize][g]
                    .saturating_sub(stock + self.scratch.provincial_incoming[to.0 as usize][g]);
                if need == 0 || besieged[to.0 as usize] {
                    continue;
                }
                for &from in &suppliers[owner.0 as usize] {
                    if from == to
                        || self.world.provinces[from.0 as usize].owner != owner
                        || besieged[from.0 as usize]
                    {
                        continue;
                    }
                    let available = self.world.province_stock_ref(from)[g]
                        .saturating_sub(self.scratch.provincial_targets[from.0 as usize][g]);
                    if available == 0 {
                        continue;
                    }
                    let f = self.world.local_freight.as_ref().expect("campaign");
                    let Some(path) = f.path_with_scratch(
                        &graph,
                        owner,
                        from,
                        to,
                        &mut self.scratch.freight_path,
                    ) else {
                        continue;
                    };
                    let capacity = path
                        .iter()
                        .map(|i| f.links()[*i].capacity - f.links()[*i].used)
                        .min()
                        .unwrap_or(0);
                    let amount = need.min(available).min(capacity);
                    // The table was rebuilt after plant dispatch. During this
                    // phase only successful domestic departures add reservations.
                    // The uncached specialization is a reference for regression tests.
                    let incoming =
                        if CACHED {
                            u64::from(self.scratch.provincial_incoming[to.0 as usize][g])
                        } else {
                            self.world.province_incoming(to, good)
                        } + u64::from(f.warehouse_at(to).expect("destination").reserve[g]);
                    if amount > 0
                        && self
                            .dispatch_checked(
                                owner,
                                from,
                                to,
                                good,
                                amount,
                                Some(crate::provincial_freight::ReservedPath {
                                    links: path,
                                    incoming,
                                }),
                            )
                            .is_ok()
                    {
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
        let all = f.warehouses();
        let houses = |c: usize| self.scratch.trade_houses[c].iter().map(move |&i| &all[i]);
        let from = houses(seller).max_by_key(|w| {
            w.stock[good]
                .saturating_sub(self.scratch.provincial_targets[w.province.0 as usize][good])
        })?;
        let to = houses(buyer).max_by_key(|w| {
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
            to.room().saturating_sub(committed + to.reserve[good]),
        ))
    }
    /// State stockpiles on sale abroad fill real foreign orders before private
    /// exporters do. Buyers' firms pay the treasury; the goods leave as cargo.
    fn sell_state_exports(&mut self) {
        if self.world.state_exports.is_empty() {
            return;
        }
        let count = self.world.countries.len();
        let orders = std::mem::take(&mut self.world.state_exports);
        for (actor, province, good) in orders {
            let (gi, seller) = (good.index(), actor.0 as usize);
            let mut left = self.world.province_reserve(province)[gi];
            if left == 0 || self.world.provinces[province.0 as usize].owner != actor {
                continue;
            }
            self.world.market.supply[gi] += left;
            let price = self.world.market.prices[gi];
            let blocked = !self.world.countries[seller].trade_open || self.world.besieged(province);
            for bo in 0..count {
                if left == 0 || blocked {
                    break;
                }
                let buyer = (bo + self.world.day as usize % count) % count;
                let buyer_id = CountryId(buyer as u16);
                if buyer == seller
                    || self.scratch.bids[buyer][gi] == 0
                    || !crate::policy::may_trade(&self.world, buyer_id, actor)
                {
                    continue;
                }
                let Some(route_index) = self.scratch.routes[buyer * count + seller] else {
                    continue;
                };
                let route = &self.world.routes[route_index];
                if !route.enabled
                    || self.world.shipments.len() >= 32768
                    || self.world.day + u64::from(route.travel_days)
                        > u64::from(crate::provincial_freight::MAX_DAY)
                {
                    continue;
                }
                let Some((_, to, _, needed, space)) = self.trade_provinces(seller, buyer, gi)
                else {
                    continue;
                };
                let policy = &self.world.countries[buyer].policy;
                let tariff_rate = if policy.agreements.contains(&actor) {
                    0
                } else {
                    Money::from(policy.tariff)
                };
                let landed = price + price * tariff_rate / 1_000;
                let logistics = |c: CountryId| {
                    self.world.countries[c.0 as usize]
                        .progress
                        .bonus(crate::progress::NationalSkill::Logistics)
                };
                let lane = good.fits_in_lane(
                    (self.scratch.lane_capacities[route_index]
                        * logistics(route.a).max(logistics(route.b))
                        / 1_000
                        * crate::lanes::PRIVATE_LANE_SHARE
                        / 1_000)
                        .saturating_sub(route.last_volume),
                );
                let spendable = ((self.world.countries[buyer].industry_cash
                    - self.scratch.payroll.get(buyer).copied().unwrap_or(0))
                .max(0)
                    / landed)
                    .min(i64::from(u32::MAX)) as u32;
                let amount = left
                    .min(self.scratch.bids[buyer][gi])
                    .min(lane)
                    .min(spendable)
                    .min(needed)
                    .min(space);
                if amount == 0 {
                    continue;
                }
                let paid = Money::from(amount) * price;
                let tariff = paid * tariff_rate / 1_000;
                let seller_country = &mut self.world.countries[seller];
                seller_country.treasury += paid;
                seller_country.report.exports += paid;
                seller_country.report.exported[gi] += amount;
                let buyer_country = &mut self.world.countries[buyer];
                buyer_country.industry_cash -= paid + tariff;
                buyer_country.treasury += tariff;
                buyer_country.report.tariffs += tariff;
                buyer_country.report.imports += paid;
                buyer_country.report.imported[gi] += amount;
                let travel = self.world.routes[route_index].travel_days;
                self.world.shipments.push(Shipment {
                    from_province: Some(province),
                    to_province: Some(to),
                    from: actor,
                    to: buyer_id,
                    route: route_index as u16,
                    good,
                    amount,
                    departed: self.world.day,
                    arrives: self.world.day + u64::from(travel),
                    state: false,
                });
                self.world
                    .local_freight
                    .as_mut()
                    .expect("stockpiles are provincial")
                    .warehouse_mut(province)
                    .expect("held this stockpile")
                    .reserve[gi] -= amount;
                self.scratch.provincial_incoming[to.0 as usize][gi] += amount;
                self.world.routes[route_index].last_volume += good.lane_load(amount);
                self.scratch.incoming[buyer][gi] += amount;
                self.scratch.bids[buyer][gi] -= amount;
                self.world.market.traded[gi] += amount;
                self.world.ledger.traded[gi] += u64::from(amount);
                left -= amount;
            }
            if left > 0 {
                self.world.state_exports.push((actor, province, good));
            }
        }
    }
    fn trade(&mut self) {
        let market = &mut self.world.market;
        market.recent.push(market.prices);
        if market.recent.len() > crate::RECENT_DAYS {
            market.recent.remove(0);
        }
        self.scratch.lane_capacities.clear();
        self.scratch.lane_capacities.extend(
            self.world
                .routes
                .iter()
                .map(|r| self.world.lane_capacity(r)),
        );
        let campaign = self.world.provincial_campaign();
        let count = self.world.countries.len();
        self.scratch.trade_houses.resize(count, Vec::new());
        for houses in &mut self.scratch.trade_houses {
            houses.clear();
        }
        if let Some(f) = &self.world.local_freight {
            for (i, w) in f.warehouses().iter().enumerate() {
                if let Some(houses) = self.scratch.trade_houses.get_mut(w.owner.0 as usize)
                    && !self.world.besieged(w.province)
                {
                    houses.push(i);
                }
            }
        }
        let market = &mut self.world.market;
        market.supply.fill(0);
        market.demand.fill(0);
        market.traded.fill(0);
        if campaign {
            self.scratch.bids.fill(PerGood::splat(0));
            self.scratch.offers.fill(PerGood::splat(0));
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
                    // Nothing it keeps at home or is still importing on a
                    // standing order goes abroad: firms re-exported the steel
                    // their own country was buying for its construction.
                    let held = self.world.countries[ci].policy.keep_home.contains(&good)
                        || self
                            .world
                            .import_orders
                            .iter()
                            .any(|o| o.actor.0 as usize == ci && o.good == good);
                    let offer = if held {
                        0
                    } else {
                        w.stock[g].saturating_sub(target)
                    };
                    self.scratch.bids[ci][g] += bid;
                    self.scratch.offers[ci][g] += offer;
                    market.supply[g] += offer;
                }
            }
            // Buyers turn to domestic suppliers first: a country does not import
            // what its own plants, idle today only for want of orders, will make
            // tomorrow. Without this, imports bought right after households shopped
            // arrived as cargo that pre-empted the next day's domestic orders, so
            // countries imported food while their own food works stood idle.
            if self.world.map == MapKind::Earth {
                let mut spare = vec![PerGood::splat(0_u32); count];
                let freight = self.world.local_freight.as_ref().expect("campaign");
                for p in &self.world.provinces {
                    let capacity = self.world.countries[p.owner.0 as usize]
                        .society
                        .capacity_permille();
                    let held = freight.warehouse_at(p.id).map(|h| h.stock);
                    for i in Industry::ALL {
                        let r = i.recipe_on(self.world.map);
                        let o = r.output.index();
                        // A plant idle beside output it cannot ship (no open
                        // corridor, full links) stopped so it would not pile up
                        // more: it will not supply tomorrow, so it must not hold
                        // back imports. Counting it deadlocked whole industries:
                        // furnaces starved while stranded ore was exported.
                        let stranded = held.is_some_and(|h| {
                            h[o] > self.scratch.provincial_targets[p.id.0 as usize][o]
                        });
                        if p.status[i.index()] == Bottleneck::Demand && !stranded {
                            let idle =
                                (crate::society::batches_for(p.industries[i.index()], capacity)
                                    + if i.output() == Good::MachineTools {
                                        u32::from(p.machine_tool_workshops)
                                    } else {
                                        0
                                    })
                                .saturating_sub(p.last_batches[i.index()]);
                            spare[p.owner.0 as usize][r.output.index()] += idle * r.output_amount;
                        }
                    }
                }
                for (bids, spare) in self.scratch.bids.iter_mut().zip(&spare) {
                    for (bid, idle) in bids.iter_mut().zip(spare) {
                        *bid = bid.saturating_sub(*idle);
                    }
                }
            }
            // A country's firms pay for what it imports, so it bids only what
            // they can pay for at today's quotes, beyond five days' wages, as on
            // the prototype maps. Unpayable bids from broke countries held coal
            // at its ceiling for years while mines elsewhere sat full and steel
            // works lost money on coal nobody could sell to those bidders.
            for (ci, bids) in self.scratch.bids.iter_mut().enumerate() {
                let cash = (self.world.countries[ci].industry_cash
                    - self.scratch.payroll.get(ci).copied().unwrap_or(0))
                .max(0);
                for g in Good::ALL {
                    let afford = (cash / market.prices[g].max(1)).min(i64::from(u32::MAX)) as u32;
                    bids[g] = bids[g].min(afford);
                }
            }
            for bids in &self.scratch.bids {
                for (total, bid) in market.demand.iter_mut().zip(bids) {
                    *total += bid;
                }
            }
            // What standing import orders still want is demand prices must see,
            // even on days no seller has any to offer.
            for o in &self.world.import_orders {
                market.demand[o.good] += o.remaining.min(crate::lanes::IMPORT_DAILY);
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
                    let bid = target.saturating_sub(available).min(
                        (c.industry_cash.max(0) / market.prices[gi]).min(i64::from(u32::MAX))
                            as u32,
                    );
                    let offer = c.stock[gi].saturating_sub(target);
                    self.scratch.bids[ci][gi] = bid;
                    self.scratch.offers[ci][gi] = offer;
                    market.demand[gi] += bid;
                    market.supply[gi] += offer;
                }
            }
        }
        self.sell_state_exports();
        // Sellers in the order buyers turn to them. On Earth buyers take the
        // lowest unit labour cost first (wage over labour productivity): with one
        // world price, cheaper producers win the orders, so a country that cuts
        // its costs exports more. Elsewhere, and between equal costs, a daily
        // rotation keeps the order fair.
        let rotation = self.world.day as usize % count;
        let mut sellers: Vec<usize> = (0..count).map(|so| (so + rotation) % count).collect();
        if self.world.map == MapKind::Earth {
            sellers.sort_by_key(|s| {
                let c = &self.world.countries[*s];
                // The Trade skill (marketing, standards, finance) makes a country's
                // exporters more competitive at the same cost.
                u64::from(c.wage) * 1_000 / u64::from(c.labour().max(1))
                    * u64::from(c.progress.reduction(crate::progress::NationalSkill::Trade))
                    / 1_000
            });
        }
        // Every good's unit cost from the day's opening quotes, before any moves.
        let costs = (self.world.map == MapKind::Earth).then(|| {
            crate::pricing::unit_costs(
                &self.world.market.prices,
                self.world.map,
                self.median_unit_labour_cost(),
            )
        });
        // Rotate goods and countries. Capacity is shared across all contracts on each route.
        for go in 0..GOOD_COUNT {
            let gi = (go + self.world.day as usize % GOOD_COUNT) % GOOD_COUNT;
            let price = self.world.market.prices[gi];
            for bo in 0..count {
                let buyer = (bo + self.world.day as usize % count) % count;
                if self.scratch.bids[buyer][gi] == 0 {
                    continue;
                }
                for &seller in &sellers {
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
                    // In the campaign each pass ships between one pair of warehouses:
                    // the seller's with the most to spare and the buyer's with the
                    // most missing. Stopping after one pair left a country's other
                    // warehouses unsold while the world went short (coal: 57k
                    // wanted, 19k offered, 3k traded a day).
                    for _ in 0..if campaign { TRADE_PAIRS } else { 1 } {
                        let route = &self.world.routes[route_index];
                        let provincial = if campaign {
                            self.trade_provinces(seller, buyer, gi)
                        } else {
                            None
                        };
                        let (available, needed, space) = if campaign {
                            let Some((_, _, available, needed, space)) = provincial else {
                                break;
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
                            .min(
                                // The Logistics skill of either party lifts what the lane carries.
                                Good::ALL[gi].fits_in_lane(
                                    (self.scratch.lane_capacities[route_index] * {
                                        let p = |c: CountryId| {
                                            self.world.countries[c.0 as usize]
                                                .progress
                                                .bonus(crate::progress::NationalSkill::Logistics)
                                        };
                                        p(route.a).max(p(route.b))
                                    } / 1_000
                                        * crate::lanes::PRIVATE_LANE_SHARE
                                        / 1_000)
                                        .saturating_sub(route.last_volume),
                                ),
                            )
                            .min(
                                // Firms do not spend the payroll abroad: imports come
                                // from cash above five days of wages, so a trade deficit
                                // ends when that is gone instead of emptying the
                                // country's money and stopping its domestic economy.
                                ((self.world.countries[buyer].industry_cash
                                    - self.scratch.payroll.get(buyer).copied().unwrap_or(0))
                                .max(0)
                                    / landed)
                                    .min(i64::from(u32::MAX))
                                    as u32,
                            )
                            .min(available)
                            .min(needed)
                            .min(space);
                        if amount == 0 {
                            break;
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
                            state: false,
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
                        self.world.routes[route_index].last_volume +=
                            Good::ALL[gi].lane_load(amount);
                        self.scratch.incoming[buyer][gi] += amount;
                        self.scratch.bids[buyer][gi] -= amount;
                        self.scratch.offers[seller][gi] -= amount;
                        self.world.market.traded[gi] += amount;
                        self.world.ledger.traded[gi] += u64::from(amount);
                    }
                }
            }
            // Bounded, integer price discovery from submitted orders. No external price cycle.
            let demand = i64::from(self.world.market.demand[gi]);
            let supply = i64::from(self.world.market.supply[gi]);
            let imbalance = demand - supply;
            if self.world.map == MapKind::Earth {
                crate::pricing::discover(
                    &mut self.world.market,
                    Good::ALL[gi],
                    costs.as_ref().map(|c| c[gi]),
                );
            } else if imbalance != 0 {
                let delta = (price * imbalance / (demand + supply).max(1) / 20)
                    .abs()
                    .max(1)
                    * imbalance.signum();
                let base = Good::ALL[gi].base_price();
                self.world.market.prices[gi] = (price + delta).clamp((base / 4).max(1), base * 4);
            }
        }
    }

    /// The world's median unit labour cost: national wage level over labour
    /// productivity, as a wage level (permille of base) for a neutral worker.
    fn median_unit_labour_cost(&self) -> u32 {
        let mut ulc: Vec<u64> = self
            .world
            .countries
            .iter()
            .map(|c| u64::from(c.wage) * 1_000 / u64::from(c.labour().max(1)))
            .collect();
        ulc.sort_unstable();
        ulc.get(ulc.len() / 2)
            .map_or(1_000, |m| (*m).min(u64::from(u32::MAX)) as u32)
    }

    /// Monthly wage adjustment, a twentieth or tenth at a time. Wages fall only
    /// where lower pay restores work: firms short of cash for crews they could
    /// hire, or plants idle because costs exceed world prices. They rise when firms
    /// hold spare cash and labour is short or mostly employed. Money is never
    /// created: wages only change what firms pay.
    fn labour_market(&mut self) {
        let n = self.world.countries.len();
        let earth = self.world.map == MapKind::Earth;
        let prices = self.world.market.prices;
        let mut cash = vec![0_u32; n];
        let mut short = vec![0_u32; n];
        let mut unprofitable = vec![0_u32; n];
        let mut waiting = vec![0_u32; n];
        let mut workforce = vec![0_u64; n];
        for (p, workers) in self.world.provinces.iter().zip(&self.scratch.workers) {
            let ci = p.owner.0 as usize;
            workforce[ci] += u64::from(*workers);
            for status in p.status {
                match status {
                    Bottleneck::Cash => cash[ci] += 1,
                    Bottleneck::Labour => short[ci] += 1,
                    Bottleneck::Unprofitable => unprofitable[ci] += 1,
                    Bottleneck::Demand => waiting[ci] += 1,
                    _ => {}
                }
            }
        }
        // Unit labour cost (wage over labour productivity) and its median: who
        // buyers turn to first.
        let ulc: Vec<u64> = self
            .world
            .countries
            .iter()
            .map(|c| u64::from(c.wage) * 1_000 / u64::from(c.labour().max(1)))
            .collect();
        let median = {
            let mut sorted = ulc.clone();
            sorted.sort_unstable();
            sorted[sorted.len() / 2]
        };
        for (ci, c) in self.world.countries.iter_mut().enumerate() {
            // Goods and service jobs against the whole labour force on Earth.
            let employed = if earth {
                let all = u64::from(self.scratch.population.get(ci).copied().unwrap_or(0) / 2);
                (u64::from(c.report.workers) + u64::from(c.report.service_workers)) * 10
                    / all.max(1)
            } else {
                u64::from(c.report.workers) * 10 / workforce[ci].max(1)
            };
            let money = c.treasury + c.industry_cash + c.household_cash;
            let opening = c.month.opening_money;
            // The month's external balance: money changes only through
            // payments abroad.
            let surplus = opening > 0 && money > opening + opening / 100;
            let deficit = opening > 0 && money < opening - opening / 100;
            let reserve = self.scratch.capital_target.get(ci).copied().unwrap_or(0);
            if cash[ci] > 0 && employed < 9 && c.industry_cash < reserve {
                // Firms genuinely short of money for the crews they could employ.
                c.wage -= c.wage / 10;
            } else if c.society.active
                && employed < 6
                && (unprofitable[ci] > 0 || (waiting[ci] > 0 && deficit && ulc[ci] > median))
            {
                // Also when plants wait for orders while money leaves the country
                // and its unit labour cost is above the median: it is losing sales
                // to cheaper producers, so lower costs win export orders back.
                // People idle while installed plants stand idle only because their
                // costs exceed world prices: cheaper labour restores that work. This
                // is how a region of a currency union regains competitiveness. It
                // stops once no plant is held back by cost or at the reservation
                // wage. Unsold stock alone is not a reason: cutting for any glut
                // set off a race to the bottom in every country (median wage 35%
                // -> 10% of base), so it counts only for a country losing money
                // abroad with costs above the median, and surplus countries raise
                // pay below.
                c.wage -= c.wage / if employed < 3 { 10 } else { 20 };
            } else if c.society.active && surplus && ulc[ci] < median && c.industry_cash >= reserve
            {
                // The other half of adjustment in a currency union: a low-cost
                // country earning a surplus bids pay up, so wages converge instead
                // of every deficit country cutting toward the floor.
                c.wage += c.wage / 20;
            } else if c.industry_cash > reserve * 2
                && (employed >= 7 || (short[ci] > 0 && (!earth || employed >= 6)))
            {
                // Recovery: firms with cash to spare and work for people bid pay up.
                // On Earth a plant short of hands in one province is not a national
                // labour shortage while most of the labour force is idle: pay is bid
                // up only once employment is high.
                c.wage += c.wage / 20;
            }
            // Firms never pay more than a worker produces at base prices: on Earth
            // the wage is capped at labour productivity.
            let ceiling = if earth {
                c.labour().max(WAGE_RANGE.0)
            } else {
                WAGE_RANGE.1
            };
            // The reservation wage follows the price of the basket, but even when
            // staples are dear, idle workers accept pay below what they produce
            // rather than none: the floor stays a fifth under the ceiling so pay
            // can still answer to labour demand and profitability.
            let floor = reservation_wage(&c.society, &prices).min(if earth {
                ceiling * 4 / 5
            } else {
                ceiling
            });
            c.wage = c.wage.clamp(floor, ceiling);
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
        // Fresh food spoils; everything else keeps (storage still costs money).
        let loss = |g: usize| -> u64 {
            match Good::ALL[g].category() {
                Category::Agriculture => 10,
                Category::Food => 50,
                _ => 0,
            }
        };
        let w = &mut self.world;
        let n = w.countries.len();
        let mut excess = vec![0_u64; n];
        let lose = |stock: &mut u32, target: u32, g: usize, ledger: &mut Ledger| {
            let above = stock.saturating_sub(target * 2);
            let loss = (u64::from(above) * loss(g) / 10_000) as u32;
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
                // Earth plants use their tier's upkeep good; the prototype maps keep
                // their original rule (a tool per level).
                let (good, per) = if w.map == MapKind::Earth {
                    crate::goods::maintenance(i)
                } else {
                    (Good::Tools, 1)
                };
                let need = u32::from(levels) * per;
                let tools = good.index();
                let lube = if w.map == MapKind::Earth {
                    crate::goods::lubrication(i)
                } else {
                    None
                };
                let player = owner == w.player();
                // The player's own state stockpile also maintains its works: the
                // upkeep good often waits there, bought for construction.
                if player && let Some(f) = &mut w.local_freight {
                    let house = f.warehouse_mut(id).expect("warehouse");
                    let short = need.saturating_sub(house.stock[tools]);
                    let moved = short.min(house.reserve[tools]);
                    house.reserve[tools] -= moved;
                    house.stock[tools] += moved;
                }
                let stock = match &mut w.local_freight {
                    Some(f) => &mut f.warehouse_mut(id).expect("warehouse").stock,
                    None => &mut w.countries[owner.0 as usize].stock,
                };
                // Lubricant is used when stocked; going without it is not modelled
                // as wear, so it never decides whether a plant is scrapped.
                if let Some((g, per)) = lube {
                    let n = u32::from(levels) * per;
                    if stock[g.index()] >= n {
                        stock[g.index()] -= n;
                        w.ledger.construction[g.index()] += u64::from(n);
                    }
                }
                if stock[tools] >= need {
                    stock[tools] -= need;
                    w.ledger.construction[tools] += u64::from(need);
                    w.provinces[pi].neglected[i.index()] = 0;
                    continue;
                }
                let p = &mut w.provinces[pi];
                if p.industry_batches(i) > 0 || p.construction.is_some() {
                    continue;
                }
                p.neglected[i.index()] = p.neglected[i.index()].saturating_add(1);
                if p.neglected[i.index()] < NEGLECT_ROUNDS {
                    continue;
                }
                // The player's works are never torn down behind their back: an
                // idle, unmaintained works waits for its upkeep, with a warning.
                if player {
                    p.neglected[i.index()] = NEGLECT_ROUNDS;
                    let text = format!(
                        "An idle {} in {} needs {} for maintenance",
                        i.recipe().name.to_lowercase(),
                        p.name,
                        good.name().to_lowercase()
                    );
                    crate::geopolitics::news(w, text);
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
                // State works give their steel back; a company's goes with the company.
                if levels > private {
                    let recovered = Build::Industry(i).salvage_on(w.map, levels);
                    let _ = w.store_salvage(id, recovered);
                }
                w.provinces[pi].industries[i.index()] -= 1;
                if owner == w.player() {
                    let text = format!(
                        "An idle {} in {} was scrapped: no {} to maintain it",
                        i.recipe().name.to_lowercase(),
                        w.provinces[pi].name,
                        good.name().to_lowercase()
                    );
                    crate::geopolitics::news(w, text);
                }
            }
        }
    }

    /// Households' usual income: a thirty-day average of what reached them today
    /// (wages, service pay, dividends, public pay and transfers, soldiers' pay).
    fn household_income(&mut self) {
        if self.world.map != MapKind::Earth {
            return;
        }
        for c in &mut self.world.countries {
            let r = &c.report;
            let today = r.wages
                + r.service_wages
                + r.dividends
                + r.public_transfers
                + r.public_services
                + r.military;
            // The first observed day seeds the average rather than averaging
            // up from nothing.
            if c.income == 0 {
                c.income = today;
            } else {
                c.income += (today - c.income) / 30;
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
                - c.report.storage_costs
                + (c.report.service_sales - c.report.service_wages);
            // Owners receive realised operating profits. On Earth firms retain
            // [`RETAINED`] permille for the weekly investment round, which spends
            // cash above twice the working reserve on the best projects; retaining
            // nothing left no money to build what high prices called for.
            let payout = if earth {
                profit.max(0) * (1_000 - RETAINED) / 1_000
            } else {
                profit.max(0)
            };
            let mut dividend = payout.min(c.industry_cash.max(0));
            // Cash investment leaves beyond three times the reserve found no
            // profitable use, so it goes back to owners, a fifteenth a day,
            // instead of sitting idle while households cannot buy.
            if earth {
                let reserve = self.scratch.capital_target.get(ci).copied().unwrap_or(0);
                dividend += ((c.industry_cash - dividend) - reserve * 3).max(0) / 15;
            }
            c.industry_cash -= dividend;
            c.household_cash += dividend;
            c.report.dividends = dividend;
        }
    }

    #[allow(clippy::needless_range_loop)] // the country index addresses several tables
    fn working_capital(&mut self) {
        let earth = self.world.map == MapKind::Earth;
        // Yesterday's actual payroll by country, from the batches each province ran.
        let mut running = vec![0 as Money; self.world.countries.len()];
        if earth {
            for p in &self.world.provinces {
                let c = &self.world.countries[p.owner.0 as usize];
                let labour = c.labour();
                for i in Industry::ALL {
                    let batches = p.industry_batches(i);
                    running[p.owner.0 as usize] += Money::from(batches)
                        * batch_pay(i.recipe_on(self.world.map).workers, labour, c.wage);
                }
                running[p.owner.0 as usize] += Money::from(p.workshop_last_batches)
                    * batch_pay(crate::goods::MACHINE_TOOL_WORKSHOP.workers, labour, c.wage);
            }
        }
        for ci in 0..self.world.countries.len() {
            let capacity: Money = self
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
                                * batch_pay(
                                    i.recipe_on(self.world.map).workers,
                                    self.world.countries[ci].labour(),
                                    self.world.countries[ci].wage,
                                )
                        })
                        .sum::<Money>()
                        + Money::from(p.machine_tool_workshops)
                            * batch_pay(
                                crate::goods::MACHINE_TOOL_WORKSHOP.workers,
                                self.world.countries[ci].labour(),
                                self.world.countries[ci].wage,
                            )
                })
                .sum();
            // Owners can invest up to a quarter of their savings to maintain a
            // five-day wage and two-day food-import buffer. No outside lender exists.
            // On Earth the wage buffer is five days of the payroll firms actually
            // run plus one day of their idle capacity, enough to restart it. Sizing
            // it to full capacity made households hand idle plants their savings
            // every day while they could not afford food.
            let wages = if earth {
                running[ci] * 5 + (capacity - running[ci]).max(0)
            } else {
                capacity * 5
            };
            // Retailers need cash to acquire goods before households can buy
            // them. Fund only whole-unit purchase intentions not already covered
            // by national stock or paid inbound cargo, from owners' real savings.
            let retail = if earth {
                let c = &self.world.countries[ci];
                let stock = self.world.country_stock(c.id);
                crate::households::DISCRETIONARY
                    .iter()
                    .map(|(g, _)| {
                        let price = self.world.market.prices[*g].max(1);
                        let ordered = (c.purchase_plans[*g] / (price * 100)) as u64;
                        let covered = stock[*g] + u64::from(self.scratch.incoming[ci][*g]);
                        ordered
                            .saturating_sub(covered)
                            .min(i64::MAX as u64 / price as u64) as Money
                            * price
                    })
                    .sum::<Money>()
                    .min(c.household_cash)
                    // Retailers finance a few days of sales, not every purchase
                    // households are still saving up for.
                    .min(
                        c.income.max(0)
                            * RETAIL_DAYS
                            * Money::from(crate::development::goods_share(&c.name))
                            / 1_000,
                    )
            } else {
                0
            };
            let target = wages
                + retail
                + Money::from(self.scratch.population[ci].div_ceil(100))
                    * self.world.market.prices[Good::Bread.index()]
                    * 2;
            self.scratch
                .capital_target
                .resize(self.world.countries.len(), 0);
            self.scratch.capital_target[ci] = target;
            self.scratch.payroll.resize(self.world.countries.len(), 0);
            self.scratch.credit.resize(self.world.countries.len(), 0);
            if earth {
                self.scratch.payroll[ci] = wages;
                // Domestic banks lend firms up to five days of their installed
                // payroll, repaid first from sales. The overdraft is a negative
                // firm balance matched by the deposits it pays out, so no money is
                // created in total. Firms in debt cannot import (imports need cash
                // above payroll), so credit keeps domestic exchange going when a
                // country has lost its money abroad but never pays for a deficit.
                self.scratch.credit[ci] = capacity * 5;
            }
            let c = &mut self.world.countries[ci];
            let contribution = (target - c.industry_cash).max(0).min(c.household_cash / 4);
            c.household_cash -= contribution;
            c.industry_cash += contribution;
            c.report.equity = contribution;
        }
    }

    fn fiscal_budget(&mut self) {
        // Bond service comes first: the budget pays out only cash above it.
        let reserves: Vec<Money> = (0..self.world.countries.len())
            .map(|ci| crate::debt::service_reserve(&self.world, CountryId(ci as u16)))
            .collect();
        // Workers in steel and tool works today: on-the-job training.
        let mut industrial = vec![0_u32; self.world.countries.len()];
        // School-age residents in classrooms: seats, capped by each province's
        // own school-age population (a fifth of residents).
        let mut seated = vec![0_u32; self.world.countries.len()];
        let mut enrolled = vec![0_u32; self.world.countries.len()];
        for (p, local) in self
            .world
            .provinces
            .iter()
            .zip(&self.scratch.local_population)
        {
            seated[p.owner.0 as usize] += (u32::from(p.schools) * crate::society::SCHOOL_SEATS)
                .min(crate::society::school_age(*local));
            enrolled[p.owner.0 as usize] += (u32::from(p.universities)
                * crate::society::UNIVERSITY_SEATS)
                .min(crate::society::student_age(*local));
        }
        for p in &self.world.provinces {
            let c = &self.world.countries[p.owner.0 as usize];
            for i in [Industry::SteelWorks, Industry::ToolWorks] {
                industrial[p.owner.0 as usize] += p.last_batches[i.index()]
                    * crate::society::workers_per_batch(
                        i.recipe_on(self.world.map).workers,
                        c.labour(),
                    );
            }
        }
        for (((((c, residents), industrial), seated), enrolled), reserve) in self
            .world
            .countries
            .iter_mut()
            .zip(&self.scratch.population)
            .zip(industrial)
            .zip(seated)
            .zip(enrolled)
            .zip(reserves)
        {
            // A transparent sixty-day disbursement budget recirculates tax receipts.
            // Part pays for education, healthcare and governance (public-sector pay);
            // the rest is household transfers. All of it reaches households: services
            // build skills, health and institutions, not manufactured GDP or money.
            let disbursement =
                (c.treasury - reserve).max(0) / Money::from(c.policy.spending_days.max(1));
            use crate::progress::NationalSkill as N;
            let (teaching, clean) = (
                c.progress.bonus(N::Education),
                c.progress.reduction(N::Governance),
            );
            let services = c.society.fund_skilled(
                disbursement,
                *residents,
                c.wage,
                industrial,
                seated,
                enrolled,
                teaching,
                clean,
            );
            c.treasury -= disbursement;
            c.household_cash += disbursement;
            c.report.public_services = services.spent;
            c.report.diverted = services.diverted;
            c.report.public_transfers = disbursement - services.spent;
        }
    }

    fn project_goods(&self, province: ProvinceId, build: Build) -> Inventory {
        let p = &self.world.provinces[province.0 as usize];
        let mut goods = build.materials_on(self.world.map, p.level_of(build));
        if let Some(r) = build.recipe_on(self.world.map) {
            let batches = if build == Build::MachineToolWorkshop {
                1
            } else {
                4
            };
            for &(g, q) in r.inputs {
                goods[g] += q * batches;
            }
        }
        goods
    }

    fn procure_public_project(&mut self, actor: CountryId, province: ProvinceId, build: Build) {
        let Ok(cost) = self.world.build_site_quote(actor, province, build) else {
            return;
        };
        let materials = self.project_goods(province, build);
        let reserve = self.world.province_reserve(province);
        for good in Good::ALL {
            // Nothing can be missing of a good the project does not use; skip the
            // stock copy and the scans of every shipment in transit.
            if materials[good] == 0 {
                continue;
            }
            let stock = self.world.province_stock(province)[good] + reserve[good];
            let incoming = self
                .world
                .province_incoming(province, good)
                .min(u64::from(u32::MAX)) as u32;
            let mut missing = materials[good].saturating_sub(stock.saturating_add(incoming));
            if missing == 0 {
                continue;
            }
            let suppliers: Vec<_> = self
                .world
                .provinces
                .iter()
                .filter(|p| p.owner == actor && p.id != province)
                .map(|p| p.id)
                .collect();
            for from in suppliers {
                let spare = self.world.province_stock(from)[good]
                    .saturating_sub(self.world.province_target(from)[good]);
                let amount = missing.min(spare);
                if amount > 0
                    && self
                        .dispatch_local(actor, from, province, good, amount)
                        .is_ok()
                {
                    missing -= amount;
                }
                if missing == 0 {
                    break;
                }
            }
            if missing > 0 && self.world.provincial_campaign() {
                let cash = (self.world.countries[actor.0 as usize].treasury - cost - 500).max(0);
                let amount = missing.min(
                    (cash / self.world.market.prices[good].max(1))
                        .min(i64::from(crate::lanes::PURCHASE_MAX)) as u32,
                );
                if amount > 0 {
                    let _ = self.command(Command::Purchase {
                        actor,
                        province,
                        good,
                        amount,
                        stockpile: true,
                    });
                }
            }
        }
        if materials.iter().enumerate().any(|(g, q)| {
            self.world.province_stock(province)[g] + self.world.province_reserve(province)[g] < *q
        }) {
            return;
        }
        if self
            .command(Command::Build {
                actor,
                province,
                build,
            })
            .is_ok()
        {
            self.world.countries[actor.0 as usize].public_project = None;
        }
    }

    fn invest_ai(&mut self) {
        // Works are judged at the prices investors expect, not a passing spike.
        let expected = crate::enterprise::expected_prices(&self.world);
        // Observe actual surplus goods before scoring start-up inputs. A new
        // plant need not already own inputs nobody had reason to send there.
        let mut surplus = vec![PerGood::splat(0_u64); self.world.countries.len()];
        if let Some(f) = &self.world.local_freight {
            for house in f.warehouses() {
                if self.world.besieged(house.province) {
                    continue;
                }
                let target = self.world.province_target(house.province);
                for g in Good::ALL {
                    surplus[house.owner.0 as usize][g] +=
                        u64::from(house.stock[g].saturating_sub(target[g]));
                }
            }
        }

        for ci in 0..self.world.countries.len() {
            let c = &self.world.countries[ci];
            if !c.ai
                || c.treasury < 1_500
                || (self.world.map == MapKind::Earth
                    && !(self.world.day + ci as u64).is_multiple_of(7))
            {
                continue;
            }
            let actor = c.id;
            let mut accessible = surplus[ci];
            for (seller, goods) in surplus.iter().enumerate() {
                if seller == ci
                    || !self.world.countries[seller].trade_open
                    || !crate::policy::may_trade(&self.world, actor, CountryId(seller as u16))
                {
                    continue;
                }
                let connected = self.world.routes.iter().any(|r| {
                    r.enabled
                        && ((r.a == actor && r.b.0 as usize == seller)
                            || (r.b == actor && r.a.0 as usize == seller))
                });
                if connected {
                    for g in Good::ALL {
                        accessible[g] += goods[g];
                    }
                }
            }
            // World demand the government can see, as private investors do: unfilled
            // orders and other countries' standing orders, at an eighth weight.
            let backlog = self.import_backlog(actor);
            let market = &self.world.market;
            let mut world_gap = PerGood::splat(0_u64);
            for g in Good::ALL {
                world_gap[g] =
                    (u64::from(market.demand[g].saturating_sub(market.traded[g])) + backlog[g]) / 8;
            }
            // A works that would pay and has buyers, but whose inputs nobody here
            // can supply, passes four batches of each missing input on as demand
            // for the works that would make it: chains get built from the end.
            let mut chain = PerGood::splat(0_u64);
            for i in Industry::ALL {
                let r = i.recipe_on(self.world.map);
                if world_gap[r.output] == 0
                    || crate::enterprise::expected_margin(&self.world, i, actor, &expected) <= 0
                {
                    continue;
                }
                for &(g, q) in r.inputs {
                    if accessible[g] < u64::from(q) * 4 {
                        chain[g] += u64::from(q) * 4;
                    }
                }
            }
            let previous = c.public_project;
            let mut viable_previous = None;
            let mut best: Option<(Money, ProvinceId, Build)> = None;
            // A country without a port cannot be reached by sea, however much
            // its people want to buy. One whose lanes are nearly full adds another.
            let ports: u32 = self
                .world
                .provinces
                .iter()
                .filter(|p| p.owner == actor)
                .map(|p| u32::from(p.ports))
                .sum();
            let shipped: u32 = self
                .world
                .routes
                .iter()
                .filter(|r| r.sea && (r.a == actor || r.b == actor))
                .map(|r| r.last_volume)
                .sum();
            let wants_port = ports == 0
                || (ports < AI_PORTS && shipped * 4 >= self.world.port_capacity(actor) * 3);
            // A country with the engineering and electronics experience for
            // frontier works, and the skills to staff one, builds a university
            // in its most populous province: frontier works need one, and no AI
            // country ever built one, so only Eastasia's industry could make
            // frontier goods.
            let experience = crate::industrialisation::experience(&self.world, actor);
            let university_site = (experience.engineering_days
                >= crate::industrialisation::FRONTIER_DAYS
                && experience.electronics_days >= crate::industrialisation::ELECTRONICS_DAYS
                && c.society.skills >= crate::society::UNIVERSITY_SKILLS
                && !self
                    .world
                    .provinces
                    .iter()
                    .any(|p| p.owner == actor && p.universities > 0))
            .then(|| {
                self.world
                    .provinces
                    .iter()
                    .filter(|p| p.owner == actor)
                    .max_by_key(|p| (self.scratch.local_population[p.id.0 as usize], p.id.0))
                    .map(|p| p.id)
            })
            .flatten();
            for p in &self.world.provinces {
                if p.owner != actor || p.construction.is_some() {
                    continue;
                }
                let stock = self.world.province_stock(p.id);
                for build in Build::ALL {
                    // The scoring match below always gives these candidates zero.
                    // Quoting them cannot affect project selection or settlement.
                    if match build {
                        Build::Port => !wants_port || !p.coastal,
                        Build::University => university_site != Some(p.id),
                        Build::School
                        | Build::IndustrialPark
                        | Build::RoadAccess
                        | Build::MilitaryBase => true,
                        Build::Industry(i) => {
                            crate::enterprise::expected_margin(&self.world, i, actor, &expected)
                                <= 0
                        }
                        Build::Grid | Build::PowerPlant(_) => {
                            !p.status.contains(&Bottleneck::Power)
                        }
                        Build::MachineToolWorkshop => false,
                    } {
                        continue;
                    }
                    let Ok(cost) = self.world.build_site_quote(actor, p.id, build) else {
                        continue;
                    };
                    let materials = self.project_goods(p.id, build);
                    let material_cost: Money = materials
                        .iter()
                        .enumerate()
                        .map(|(g, q)| {
                            Money::from(q.saturating_sub(stock[g])) * self.world.market.prices[g]
                        })
                        .sum();
                    if c.treasury - cost - material_cost < 500 {
                        continue;
                    }
                    let score = match build {
                        Build::Grid if p.status.contains(&Bottleneck::Power) => 10_000 / cost,
                        Build::PowerPlant(kind) if p.status.contains(&Bottleneck::Power) => {
                            if kind.fuel().is_none_or(|fuel| stock[fuel] > 0) {
                                10_000 / cost
                            } else {
                                0
                            }
                        }
                        Build::Grid | Build::PowerPlant(_) => 0,
                        // Ahead of any factory, at the most populous coast.
                        Build::Port => {
                            PORT_PRIORITY
                                + Money::from(self.scratch.local_population[p.id.0 as usize])
                        }
                        // One per qualified country, right after ports (see
                        // `university_site`).
                        Build::University => PORT_PRIORITY / 2,
                        // The planner funds teachers through the budget; it does
                        // not yet weigh classrooms against industry.
                        Build::School
                        | Build::IndustrialPark
                        | Build::RoadAccess
                        | Build::MilitaryBase => 0,
                        Build::MachineToolWorkshop => {
                            let r = crate::goods::MACHINE_TOOL_WORKSHOP;
                            let g = Good::MachineTools;
                            let margin = self.world.market.prices[g]
                                - batch_pay(r.workers, c.labour(), c.wage)
                                - r.inputs
                                    .iter()
                                    .map(|(g, q)| self.world.market.prices[*g] * Money::from(*q))
                                    .sum::<Money>();
                            let shortage = self.world.market.demand[g]
                                .saturating_sub(self.world.market.supply[g]);
                            if shortage > 0
                                && margin > 0
                                && p.power_output.saturating_sub(p.energy_used) >= r.energy
                                && r.inputs.iter().all(|(g, q)| {
                                    u64::from(stock[*g]) + accessible[*g] >= u64::from(*q) * 5
                                })
                            {
                                Money::from(shortage.min(1)) * self.world.market.prices[g] * 10
                                    / cost
                            } else {
                                0
                            }
                        }
                        Build::Industry(i) => {
                            let r = i.recipe_on(self.world.map);
                            let g = r.output.index();
                            // Invest only into genuine national shortages with input/power access.
                            let local = if self.world.provincial_campaign() {
                                self.scratch.provincial_targets[p.id.0 as usize][g].saturating_sub(
                                    stock[g] + self.scratch.provincial_incoming[p.id.0 as usize][g],
                                )
                            } else {
                                self.scratch.targets[ci][g]
                                    .saturating_sub(c.stock[g] + self.scratch.incoming[ci][g])
                            };
                            let shortage = (u64::from(local) + world_gap[g] + chain[g])
                                .min(u64::from(r.output_amount) * 4);
                            let viable = crate::enterprise::expected_margin(
                                &self.world,
                                i,
                                actor,
                                &expected,
                            ) > 0
                                && r.inputs.iter().all(|&(g, input)| {
                                    u64::from(stock[g])
                                        + u64::from(
                                            self.scratch.provincial_incoming[p.id.0 as usize][g],
                                        )
                                        + accessible[g]
                                        >= u64::from(input) * 4
                                });
                            if viable && p.energy_used + r.energy * 4 <= p.energy {
                                shortage as Money * self.world.market.prices[g] * 10 / cost
                            } else {
                                0
                            }
                        }
                    };
                    if score > 0 && previous == Some((p.id, build)) {
                        viable_previous = previous;
                    }
                    if score > 0 && best.as_ref().is_none_or(|b| score > b.0) {
                        best = Some((score, p.id, build));
                    }
                }
            }
            let chosen = viable_previous.or_else(|| best.map(|(_, p, b)| (p, b)));
            self.world.countries[ci].public_project = chosen;
            if let Some((province, build)) = chosen {
                self.procure_public_project(actor, province, build);
            }
        }
    }
}

#[cfg(test)]
mod procurement_tests {
    use super::*;
    #[test]
    fn cached_freight_reservations_match_live_cargo_scans_and_survive_reload() {
        let mut sim = Simulation::new(crate::earth_world());
        for day in 0..21 {
            sim.step();
            sim.refresh_provincial_incoming();
            let mut reference = Simulation::new(sim.world.clone());
            reference.refresh_provincial_incoming();
            reference.scratch.provincial_targets = sim.scratch.provincial_targets.clone();
            let before = sim.world.total_goods();
            let money = sim.world.total_money();
            sim.replenish_provinces::<true>();
            reference.replenish_provinces::<false>();
            assert_eq!(sim.world, reference.world, "dispatch order on day {day}");
            assert_eq!(sim.world.total_goods(), before);
            assert_eq!(sim.world.total_money(), money);
            crate::persistence::validate(&sim.world).unwrap();
            if day == 10 {
                sim = Simulation::new(
                    crate::persistence::decode(&crate::persistence::encode(&sim.world).unwrap())
                        .unwrap(),
                );
            }
        }
    }
    #[test]
    fn earth_factories_finish_only_after_their_paid_construction_period() {
        for good in [Good::Flour, Good::Cars, Good::FighterJets] {
            let mut w = crate::earth_world();
            let actor = w.player();
            let province = crate::projects::zanzibar(&w).unwrap().province;
            let build = Build::Industry(Industry(good));
            // Explicit test endowment, measured before the real command. No
            // production inputs: commissioning must not manufacture output.
            w.countries[actor.0 as usize].society.skills = 1_000_000;
            w.countries[actor.0 as usize].progress.industry =
                crate::industrialisation::Experience {
                    tracked: true,
                    engineering_days: 720,
                    electronics_days: 360,
                };
            w.provinces[province.0 as usize].industrial_parks = 1;
            w.provinces[province.0 as usize].universities = 1;
            w.provinces[province.0 as usize].energy = 1000;
            w.countries[actor.0 as usize].treasury = 1_000_000;
            let need = build.materials_on(w.map, w.provinces[province.0 as usize].level_of(build));
            let house = w
                .local_freight
                .as_mut()
                .unwrap()
                .warehouse_mut(province)
                .unwrap();
            house.reserve = need;
            let goods = w.total_goods();
            let money = w.total_money();
            let original = w.provinces[province.0 as usize].industries[good];
            let mut sim = Simulation::new(w);
            sim.command(Command::Build {
                actor,
                province,
                build,
            })
            .unwrap();
            let paid = sim.world.clone();
            assert_eq!(paid.total_money(), money);
            assert_eq!(
                paid.provinces[province.0 as usize]
                    .construction
                    .as_ref()
                    .unwrap()
                    .days_left,
                build.days_on(MapKind::Earth)
            );
            // A long job, including more than 255 days, round-trips without a
            // byte-sized truncation. Existing jobs keep their saved remainder.
            assert_eq!(
                persistence::decode(&persistence::encode(&paid).unwrap()).unwrap(),
                paid
            );
            for _ in 1..build.days_on(MapKind::Earth) {
                sim.construct();
                assert_eq!(
                    sim.world.provinces[province.0 as usize].industries[good],
                    original
                );
                assert_eq!(
                    sim.world.countries[actor.0 as usize].report.produced[good],
                    0
                );
                assert_eq!(sim.world.total_money(), money);
            }
            sim.construct();
            assert!(
                sim.world.provinces[province.0 as usize]
                    .construction
                    .is_none()
            );
            assert_eq!(
                sim.world.provinces[province.0 as usize].industries[good],
                original + 1
            );
            assert_eq!(sim.world.total_money(), money);
            for g in Good::ALL {
                assert_eq!(
                    goods[g],
                    sim.world.total_goods()[g] + sim.world.ledger.construction[g]
                        - paid.ledger.construction[g]
                        + u64::from(need[g])
                );
            }
            persistence::validate(&sim.world).unwrap();
        }
    }

    #[test]
    fn retailers_stock_discretionary_meals_beyond_the_ration() {
        let target_with = |extra: u32| {
            let mut w = crate::earth_world();
            let nation = crate::projects::zanzibar(&w).unwrap().province;
            let owner = w.provinces[nation.0 as usize].owner;
            w.choose_nation(owner).unwrap();
            let mut sim = Simulation::new(w);
            sim.prepare();
            sim.refresh_provincial_incoming();
            let ci = owner.0 as usize;
            let basic = crate::households::basic_needs(sim.scratch.population[ci]);
            let meals = Good::PackagedMeals;
            sim.world.countries[ci].demand[meals] = basic[meals] + extra;
            sim.plan_targets();
            (0..sim.world.provinces.len())
                .filter(|p| sim.world.provinces[*p].owner == owner)
                .map(|p| u64::from(sim.scratch.provincial_targets[p][meals]))
                .sum::<u64>()
        };
        let ration = target_with(0);
        // Ten units a day beyond the ration: four days of them are stocked.
        assert_eq!(target_with(10), ration + 40);
    }

    #[test]
    fn warehouse_orders_cover_the_trip_of_factory_inputs_at_sea() {
        let target_with = |cargo: Option<u64>| {
            let mut w = crate::earth_world();
            let nation = crate::projects::zanzibar(&w).unwrap().province;
            let owner = w.provinces[nation.0 as usize].owner;
            w.choose_nation(owner).unwrap();
            let flour = Industry(Good::Flour);
            let p = &mut w.provinces[nation.0 as usize];
            p.industries[flour.index()] = 1;
            p.road_access = 1;
            crate::plant_freight::prepare(&mut w);
            if let Some(days) = cargo {
                w.shipments.push(Shipment {
                    from_province: None,
                    to_province: Some(nation),
                    from: CountryId(1),
                    to: owner,
                    route: 0,
                    good: Good::Wheat,
                    amount: 30,
                    departed: w.day,
                    arrives: w.day + days,
                    state: false,
                });
            }
            let mut sim = Simulation::new(w);
            sim.prepare();
            sim.refresh_provincial_incoming();
            sim.plan_targets();
            let terminal = crate::plant_freight::PlantFreight::port(nation, 0);
            let mill = crate::plant_freight::Terminal {
                industry: Some(flour),
                ..terminal
            };
            (
                sim.scratch.provincial_targets[nation.0 as usize][Good::Wheat],
                crate::plant_freight::daily_inputs(&sim.world, mill)[Good::Wheat],
            )
        };
        let (bare, daily) = target_with(None);
        let (ordered, _) = target_with(Some(9));
        assert!(daily > 0);
        // Bound for the warehouse, so only the trip allowance differs.
        assert_eq!(ordered, bare + daily * 9);
    }

    #[test]
    fn old_earth_jobs_keep_their_remaining_days_and_invalid_timers_are_rejected() {
        let mut w = crate::earth_world();
        let p = crate::projects::zanzibar(&w).unwrap().province;
        w.provinces[p.0 as usize].construction = Some(Construction {
            build: Build::Industry(Industry(Good::Flour)),
            days_left: 3,
            investor: None,
        });
        let raw = persistence::encode(&w)
            .unwrap()
            .replace("earth-provincial-6", "earth-provincial-2");
        let mut sim = Simulation::new(persistence::decode(&raw).unwrap());
        sim.construct();
        assert_eq!(
            sim.world.provinces[p.0 as usize]
                .construction
                .as_ref()
                .unwrap()
                .days_left,
            2
        );
        sim.construct();
        sim.construct();
        assert!(sim.world.provinces[p.0 as usize].construction.is_none());
        w.provinces[p.0 as usize]
            .construction
            .as_mut()
            .unwrap()
            .days_left = 16;
        assert!(persistence::validate(&w).is_err());
        w.provinces[p.0 as usize]
            .construction
            .as_mut()
            .unwrap()
            .days_left = 0;
        assert!(persistence::validate(&w).is_err());
    }
    #[test]
    fn retail_working_capital_is_paid_by_owners_not_created() {
        let mut sim = Simulation::new(crate::earth_world());
        sim.step();
        let ci = 0;
        let price = sim.world.market.prices[Good::Computers];
        let c = &mut sim.world.countries[ci];
        c.household_cash += c.industry_cash;
        c.industry_cash = 0;
        c.purchase_plans[Good::Computers] = price * 200;
        let mut control = Simulation::new(sim.world.clone());
        control.scratch = Scratch::default();
        control.world.countries[ci].purchase_plans.fill(0);
        // Rebuild the same derived phase data without economic mutations.
        control.scratch.population = sim.scratch.population.clone();
        control.scratch.incoming = sim.scratch.incoming.clone();
        let money = sim.world.total_money();
        let before = sim.world.countries[ci].household_cash;
        sim.working_capital();
        control.working_capital();
        let c = &sim.world.countries[ci];
        assert_eq!(sim.world.total_money(), money);
        assert_eq!(before - c.household_cash, c.report.equity);
        assert_eq!(c.industry_cash, c.report.equity);
        assert!(sim.scratch.capital_target[ci] > control.scratch.capital_target[ci]);
    }
    #[test]
    fn a_budgeted_project_pays_for_missing_goods_waits_and_uses_the_build_validator() {
        let mut world = crate::earth_world();
        let actor = world
            .countries
            .iter()
            .find(|c| c.name == "Zanzibar")
            .unwrap()
            .id;
        world.choose_nation(actor).unwrap();
        let province = world
            .provinces
            .iter()
            .find(|p| p.owner == actor && p.fertile)
            .unwrap()
            .id;
        world.provinces[province.0 as usize].ports = 1; // Procurement fixture has sea access.
        let build = Build::Industry(Industry::Farm);
        let legal = world.build_site_quote(actor, province, build).unwrap();
        assert!(legal > 0);
        // Move existing lumber out of the project warehouse; do not create stock.
        let other = world
            .local_freight
            .as_ref()
            .unwrap()
            .warehouses()
            .iter()
            .find(|h| h.owner != actor && h.stock[Good::Lumber] < 1900)
            .unwrap()
            .province;
        let freight = world.local_freight.as_mut().unwrap();
        let removed = freight.warehouse_mut(province).unwrap().stock[Good::Lumber];
        freight.warehouse_mut(province).unwrap().stock[Good::Lumber] = 0;
        freight.warehouse_mut(other).unwrap().stock[Good::Lumber] += removed;
        world.countries[actor.0 as usize].public_project = Some((province, build));
        let money = world.total_money();
        let goods = world.total_goods();
        let mut sim = Simulation::new(world);
        assert!(
            sim.command(Command::Build {
                actor,
                province,
                build
            })
            .is_err()
        );
        let treasury = sim.world.countries[actor.0 as usize].treasury;
        sim.procure_public_project(actor, province, build);
        assert!(
            sim.world.provinces[province.0 as usize]
                .construction
                .is_none()
        );
        assert!(sim.world.countries[actor.0 as usize].treasury < treasury);
        let arrival = sim
            .world
            .shipments
            .iter()
            .filter(|s| s.to_province == Some(province) && s.good == Good::Lumber)
            .map(|s| s.arrives)
            .max()
            .expect("paid material cargo");
        sim.advance(arrival as u32);
        sim.procure_public_project(actor, province, build);
        assert!(
            sim.world.provinces[province.0 as usize]
                .construction
                .is_some()
        );
        assert!(
            sim.world.countries[actor.0 as usize]
                .public_project
                .is_none()
        );
        assert_eq!(sim.world.total_money(), money);
        let now = sim.world.total_goods();
        for g in Good::ALL {
            assert_eq!(
                goods[g] + sim.world.ledger.produced[g],
                now[g]
                    + sim.world.ledger.consumed[g]
                    + sim.world.ledger.recipe_inputs[g]
                    + sim.world.ledger.construction[g]
                    + sim.world.ledger.spoiled[g]
            );
        }
        crate::persistence::validate(&sim.world).unwrap();
        let mut resumed = Simulation::new(
            crate::persistence::decode(&crate::persistence::encode(&sim.world).unwrap()).unwrap(),
        );
        sim.advance(9);
        resumed.advance(9);
        assert_eq!(sim.world, resumed.world);
    }
    #[test]
    fn state_construction_uses_the_stockpile_before_market_stock() {
        let mut world = crate::earth_world();
        let actor = world
            .countries
            .iter()
            .find(|c| c.name == "Zanzibar")
            .unwrap()
            .id;
        world.choose_nation(actor).unwrap();
        let province = world
            .provinces
            .iter()
            .find(|p| p.owner == actor)
            .unwrap()
            .id;
        let materials = Build::School.materials_on(world.map, 0);
        // Move the school's materials into the stockpile from market stock; nothing is created.
        let house = world
            .local_freight
            .as_mut()
            .unwrap()
            .warehouse_mut(province)
            .unwrap();
        for g in Good::ALL {
            house.stock[g] = house.stock[g].max(materials[g]);
        }
        let before = world.total_goods();
        let house = world
            .local_freight
            .as_mut()
            .unwrap()
            .warehouse_mut(province)
            .unwrap();
        for g in Good::ALL {
            house.stock[g] -= materials[g];
            house.reserve[g] += materials[g];
        }
        assert_eq!(world.total_goods(), before);
        let market = world.province_stock(province);
        let mut sim = Simulation::new(world);
        sim.command(Command::Build {
            actor,
            province,
            build: Build::School,
        })
        .unwrap();
        assert_eq!(sim.world.province_reserve(province), PerGood::splat(0));
        assert_eq!(sim.world.province_stock(province), market);
    }
}
