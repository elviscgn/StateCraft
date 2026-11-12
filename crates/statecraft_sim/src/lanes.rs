//! Shipping lanes as paid national infrastructure.
//!
//! A lane is an ordinary trade route. Opening one costs Crowns (port and shipping
//! works paid to the builder's households) and steel; expanding one adds 22 tonnes a
//! day of shared capacity. AI governments open and expand lanes when their goods
//! go unsold or their buyers go unserved.
use crate::*;

pub const LANE_STEP: u32 = 22;
pub const LANE_MAX: u32 = 440;

/// Mean of a country's province centres, map units.
fn centre(w: &World, c: CountryId) -> Option<[i64; 2]> {
    let owned: Vec<_> = w.provinces.iter().filter(|p| p.owner == c).collect();
    let n = owned.len() as i64;
    (n > 0).then(|| {
        let (x, y) = owned.iter().fold((0, 0), |(x, y), p| {
            (x + i64::from(p.center[0]), y + i64::from(p.center[1]))
        });
        [x / n, y / n]
    })
}
/// Sailing days between two countries, from the distance between their centres.
pub fn travel_days(w: &World, a: CountryId, b: CountryId) -> u8 {
    let (Some(p), Some(q)) = (centre(w, a), centre(w, b)) else {
        return 30;
    };
    let dx = (p[0] - q[0]).abs();
    let dx = dx.min((36_000 - dx).abs());
    let d = ((dx * dx + (p[1] - q[1]).pow(2)) as f64).sqrt() as i64;
    (2 + d / 300).clamp(2, 30) as u8
}
/// A base-size lane between two countries, not yet added to the world.
fn new_lane(w: &World, a: CountryId, b: CountryId) -> TradeRoute {
    TradeRoute {
        a,
        b,
        capacity: LANE_STEP,
        travel_days: travel_days(w, a, b),
        enabled: true,
        last_volume: 0,
        sea: w.sea_between(a, b),
    }
}
pub fn open_cost(days: u8) -> (Money, Inventory) {
    (
        600 + 60 * Money::from(days),
        PerGood::with(&[(Good::Steel, 4)]),
    )
}
pub fn expand_cost(days: u8) -> (Money, Inventory) {
    (
        300 + 20 * Money::from(days),
        PerGood::with(&[(Good::Steel, 2)]),
    )
}

impl Simulation {
    fn pay_works(
        &mut self,
        actor: CountryId,
        cost: Money,
        materials: Inventory,
    ) -> Result<(), String> {
        let ci = actor.0 as usize;
        if self.world.countries[ci].treasury < cost {
            return Err(format!(
                "Requires {} in the treasury",
                crate::calibration::usd(cost)
            ));
        }
        if !crate::enterprise::take_materials(&mut self.world, actor, materials) {
            return Err(format!(
                "Requires {} Steel in one warehouse",
                crate::calibration::item_count(u64::from(materials[Good::Steel.index()]))
            ));
        }
        let c = &mut self.world.countries[ci];
        c.treasury -= cost;
        c.household_cash += cost;
        Ok(())
    }
    pub(crate) fn open_lane(&mut self, actor: CountryId, partner: CountryId) -> Result<(), String> {
        let n = self.world.countries.len();
        if actor.0 as usize >= n || partner.0 as usize >= n || actor == partner {
            return Err("Choose another country".into());
        }
        if self.world.local_freight.is_some() && !self.world.provincial_campaign() {
            return Err("International trade is unavailable in this scenario".into());
        }
        if self
            .world
            .routes
            .iter()
            .any(|r| (r.a == actor && r.b == partner) || (r.a == partner && r.b == actor))
        {
            return Err("A lane already exists; expand it instead".into());
        }
        if !may_trade(&self.world, actor, partner) {
            return Err("Sanctions or war prevent trade".into());
        }
        if self.world.routes.len() >= 8_000 {
            return Err("Lane limit reached".into());
        }
        let lane = new_lane(&self.world, actor, partner);
        let (cost, materials) = open_cost(lane.travel_days);
        self.pay_works(actor, cost, materials)?;
        self.world.routes.push(lane);
        Ok(())
    }
    pub(crate) fn expand_lane(&mut self, actor: CountryId, route: u16) -> Result<(), String> {
        let r = self
            .world
            .routes
            .get(route as usize)
            .ok_or("Unknown lane")?;
        if r.a != actor && r.b != actor {
            return Err("Only a lane's own ports can be expanded".into());
        }
        if r.capacity + LANE_STEP > LANE_MAX {
            return Err("Lane at its largest size".into());
        }
        let (cost, materials) = expand_cost(r.travel_days);
        self.pay_works(actor, cost, materials)?;
        self.world.routes[route as usize].capacity += LANE_STEP;
        Ok(())
    }
    /// Weekly: AI countries with goods left unsold after trading expand their
    /// busiest full lane, or open one to the largest unserved buyer.
    pub(crate) fn invest_lanes(&mut self) {
        let n = self.world.countries.len();
        for ci in 0..n {
            let me = CountryId(ci as u16);
            let c = &self.world.countries[ci];
            if !c.ai || c.treasury < 4_000 {
                continue;
            }
            let prices = self.world.market.prices;
            let unsold: Money = (0..GOOD_COUNT)
                .map(|g| Money::from(self.scratch.offers[ci][g]) * prices[g])
                .sum();
            let unserved: Money = (0..GOOD_COUNT)
                .map(|g| Money::from(self.scratch.bids[ci][g]) * prices[g])
                .sum();
            if unsold.max(unserved) < 400 {
                continue;
            }
            let full = self
                .world
                .routes
                .iter()
                .enumerate()
                .filter(|(_, r)| {
                    (r.a == me || r.b == me)
                        && r.enabled
                        && r.last_volume * 10 >= r.carries() * 9
                        && r.capacity + LANE_STEP <= LANE_MAX
                })
                .max_by_key(|(i, r)| (r.last_volume, std::cmp::Reverse(*i)))
                .map(|(i, _)| i as u16);
            if let Some(route) = full {
                let _ = self.expand_lane(me, route);
                continue;
            }
            // The partner that could take the most of this country's surplus, or
            // supply most of its shortage, among countries without a lane.
            let partner = (0..n)
                .filter(|j| *j != ci)
                .filter(|j| {
                    !self.world.routes.iter().any(|r| {
                        (r.a.0 as usize == ci && r.b.0 as usize == *j)
                            || (r.b.0 as usize == ci && r.a.0 as usize == *j)
                    })
                })
                .map(|j| {
                    let fit: Money = (0..GOOD_COUNT)
                        .map(|g| {
                            Money::from(
                                self.scratch.offers[ci][g].min(self.scratch.bids[j][g])
                                    + self.scratch.bids[ci][g].min(self.scratch.offers[j][g]),
                            ) * prices[g]
                        })
                        .sum();
                    (fit, j)
                })
                .filter(|(fit, _)| *fit > 0)
                .max_by_key(|(fit, j)| (*fit, std::cmp::Reverse(*j)));
            if let Some((_, j)) = partner {
                let _ = self.open_lane(me, CountryId(j as u16));
            }
        }
    }
}

/// Most a state may order in one purchase.
pub const PURCHASE_MAX: u32 = 2_000;
/// Most one standing import order may still be owed.
pub const IMPORT_ORDER_MAX: u32 = 1_000_000;
/// Most standing import orders one country may hold.
pub const IMPORT_ORDERS: usize = 64;
/// Most one standing order buys a day: ten full purchases.
pub const IMPORT_DAILY: u32 = PURCHASE_MAX * 10;
/// Share of each lane's daily capacity, in thousandths, that ordinary trade may
/// fill. The rest stays free for state orders, so a government can still ship
/// what it buys on a day its firms import heavily.
pub const PRIVATE_LANE_SHARE: u32 = 800;

#[cfg(test)]
mod quote_regressions {
    use super::*;

    #[test]
    fn cached_quotes_match_original_supplier_selection_prices_and_rejections() {
        let mut original = small_world();
        original.map = MapKind::Earth;
        for c in &mut original.countries {
            c.treasury = 100_000;
            c.stock = PerGood::splat(150);
        }
        crate::campaign_logistics::migrate_earth(&mut original).unwrap();
        for variant in 0..5 {
            let mut w = original.clone();
            match variant {
                1 => {
                    for c in &mut w.countries {
                        c.trade_open = false;
                    }
                }
                2 => {
                    for r in &mut w.routes {
                        r.last_volume = r.carries();
                    }
                }
                3 => {
                    for c in &mut w.countries {
                        c.treasury = 1;
                    }
                }
                4 => {
                    for h in w.local_freight.as_mut().unwrap().warehouses().to_vec() {
                        w.local_freight
                            .as_mut()
                            .unwrap()
                            .warehouse_mut(h.province)
                            .unwrap()
                            .stock = PerGood::splat(STOCK_CAPACITY);
                    }
                }
                _ => {}
            }
            let before = w.clone();
            for p in &w.provinces {
                for good in Good::ALL {
                    for amount in [0, 1, 17, PURCHASE_MAX, PURCHASE_MAX + 1] {
                        assert_eq!(
                            w.purchase_quote(p.owner, p.id, good, amount),
                            w.purchase_quote_with::<false>(p.owner, p.id, good, amount),
                            "variant={variant} province={:?} good={good:?} amount={amount}",
                            p.id
                        );
                    }
                }
            }
            assert_eq!(w, before);
        }
        // Normal sea lanes, ports, zero stocks and large provincial populations.
        let w = earth_world();
        for owner in [w.player(), CountryId(1), CountryId(3)] {
            let to = w.provinces.iter().find(|p| p.owner == owner).unwrap().id;
            for good in [Good::Bread, Good::Tools, Good::Steel, Good::MachineTools] {
                assert_eq!(
                    w.purchase_quote(owner, to, good, PURCHASE_MAX),
                    w.purchase_quote_with::<false>(owner, to, good, PURCHASE_MAX)
                );
            }
        }
    }
}

/// A read-only executable quote. Regular surplus is used first; additional working
/// stock costs twice spot, retaining at least one day's working needs at the seller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PurchaseQuote {
    pub amount: u32,
    pub cost: Money,
    pub premium_amount: u32,
    pub lines: Vec<PurchaseLine>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PurchaseLine {
    pub seller: CountryId,
    pub from: ProvinceId,
    pub route: usize,
    pub amount: u32,
    pub unit_price: Money,
}
impl World {
    pub fn purchase_quote(
        &self,
        actor: CountryId,
        province: ProvinceId,
        good: Good,
        amount: u32,
    ) -> Result<PurchaseQuote, &'static str> {
        self.purchase_quote_with::<true>(actor, province, good, amount)
    }

    /// The uncached specialization is used to check the exact original quote,
    /// including supplier order, partial fills, premiums and rejection reasons.
    fn purchase_quote_with<const CACHED: bool>(
        &self,
        actor: CountryId,
        province: ProvinceId,
        good: Good,
        amount: u32,
    ) -> Result<PurchaseQuote, &'static str> {
        let p = self
            .provinces
            .get(province.0 as usize)
            .ok_or("Unknown province")?;
        if p.owner != actor {
            return Err("Select one of your own provinces for delivery.");
        }
        if !self.provincial_campaign() {
            return Err("Purchases need the provincial campaign.");
        }
        if amount == 0 || amount > PURCHASE_MAX {
            return Err("Choose an order within the purchase limit.");
        }
        if self.besieged(province) {
            return Err("This province is under siege.");
        }
        let f = self
            .local_freight
            .as_ref()
            .ok_or("No provincial warehouses.")?;
        let h = f
            .warehouse_at(province)
            .ok_or("This province has no warehouse.")?;
        let space = u64::from(h.room()).saturating_sub(
            u64::from(h.stock[good])
                + u64::from(h.reserve[good])
                + self.province_incoming(province, good),
        );
        if space == 0 {
            return Err("The destination warehouse is full for this item.");
        }
        let spot = self.market.prices[good];
        let mut cash = self.countries[actor.0 as usize].treasury;
        if cash < spot {
            return Err("The treasury cannot afford this item.");
        }
        let mut quote = PurchaseQuote {
            amount: 0,
            cost: 0,
            premium_amount: 0,
            lines: vec![],
        };
        let mut left = amount.min(space.min(u64::from(u32::MAX)) as u32);
        // These facts cannot change during one immutable quote. Stocks, cash,
        // route usage and inbound reservations are still read at every quote.
        let mut population = Vec::new();
        let mut ports = Vec::new();
        let mut targets = Vec::new();
        if CACHED {
            population.resize(self.provinces.len(), 0_u32);
            ports.resize(self.countries.len(), 0_u32);
            targets.resize(self.provinces.len(), None);
            for s in &self.settlements {
                population[s.province.0 as usize] += s.population;
            }
            for p in &self.provinces {
                ports[p.owner.0 as usize] += u32::from(p.ports) * PORT_STEP * LANE_SCALE;
            }
        }
        let mut capacities: Vec<_> = self
            .routes
            .iter()
            .map(|r| {
                let capacity = if CACHED && r.sea {
                    r.carries()
                        .min(ports[r.a.0 as usize])
                        .min(ports[r.b.0 as usize])
                } else if CACHED {
                    r.carries()
                } else {
                    self.lane_capacity(r)
                };
                capacity.saturating_sub(r.last_volume)
            })
            .collect();
        let mut sellers: Vec<_> = self
            .countries
            .iter()
            .filter(|c| {
                c.id != actor
                    && c.trade_open
                    && !c.policy.keep_home.contains(&good)
                    && crate::policy::may_trade(self, actor, c.id)
            })
            .map(|c| c.id)
            .collect();
        sellers.sort_by_key(|s| {
            let c = &self.countries[s.0 as usize];
            (u64::from(c.wage) * 1000 / u64::from(c.labour().max(1)), s.0)
        });
        // One world market: a seller with no lane is reached by a charter, which
        // becomes a real lane when the order is placed. A lane someone closed stays shut.
        let mut charters: Vec<(CountryId, TradeRoute)> = Vec::new();
        let mut connected = false;
        let mut port_missing = false;
        let mut lane_room = false;
        let mut exportable = false;
        // A supplier had spare stock but its lane to you was already full today.
        let mut lane_full = false;
        // Regular contracts always precede priority contracts, across all suppliers.
        for priority in [false, true] {
            let price = spot * if priority { 2 } else { 1 };
            for &seller in &sellers {
                let existing = self.routes.iter().position(|r| {
                    (r.a == actor && r.b == seller) || (r.b == actor && r.a == seller)
                });
                let route = match existing {
                    Some(i) if !self.routes[i].enabled => continue,
                    Some(i) => i,
                    None => {
                        let k = charters.iter().position(|(s, _)| *s == seller);
                        k.unwrap_or_else(|| {
                            let lane = new_lane(self, actor, seller);
                            capacities.push(if CACHED && lane.sea {
                                lane.carries()
                                    .min(ports[lane.a.0 as usize])
                                    .min(ports[lane.b.0 as usize])
                            } else if CACHED {
                                lane.carries()
                            } else {
                                self.lane_capacity(&lane)
                            });
                            charters.push((seller, lane));
                            charters.len() - 1
                        }) + self.routes.len()
                    }
                };
                connected = true;
                let r = self
                    .routes
                    .get(route)
                    .unwrap_or_else(|| &charters[route - self.routes.len()].1);
                port_missing |= r.sea
                    && if CACHED {
                        ports[actor.0 as usize] == 0
                    } else {
                        self.port_capacity(actor) == 0
                    };
                lane_room |= capacities[route] > 0;
                if self.day + u64::from(r.travel_days)
                    > u64::from(crate::provincial_freight::MAX_DAY)
                {
                    continue;
                }
                for h in f
                    .warehouses()
                    .iter()
                    .filter(|h| h.owner == seller && !self.besieged(h.province))
                {
                    if CACHED && h.stock[good] == 0 {
                        continue;
                    }
                    let target = if CACHED {
                        let index = h.province.0 as usize;
                        *targets[index].get_or_insert_with(|| {
                            self.province_target_for(h.province, population[index])[good]
                        })
                    } else {
                        self.province_target(h.province)[good]
                    };
                    let regular = h.stock[good].saturating_sub(target);
                    // State orders may bid for a working buffer, but cannot empty a
                    // supplier's next day's needs. It is a paid spot bid, not free stock.
                    let total = h.stock[good].saturating_sub(target.div_ceil(5));
                    let already: u32 = quote
                        .lines
                        .iter()
                        .filter(|l| l.from == h.province)
                        .map(|l| l.amount)
                        .sum();
                    let spare = (if priority { total } else { regular }).saturating_sub(already);
                    exportable |= spare > 0;
                    let room = good.fits_in_lane(capacities[route]);
                    lane_full |= spare > 0 && room == 0;
                    let take = left
                        .min(spare)
                        .min(room)
                        .min((cash / price).clamp(0, i64::from(u32::MAX)) as u32);
                    if take == 0 {
                        continue;
                    }
                    if self.shipments.len() + quote.lines.len() >= 32_768 {
                        continue;
                    }
                    let paid = Money::from(take) * price;
                    quote.lines.push(PurchaseLine {
                        seller,
                        from: h.province,
                        route,
                        amount: take,
                        unit_price: price,
                    });
                    quote.amount += take;
                    quote.cost += paid;
                    if priority {
                        quote.premium_amount += take;
                    }
                    capacities[route] -= good.lane_load(take);
                    cash -= paid;
                    left -= take;
                    if left == 0 {
                        return Ok(quote);
                    }
                }
            }
        }
        if quote.amount > 0 {
            return Ok(quote);
        }
        Err(if port_missing && !lane_room {
            "Build a port first to receive sea imports."
        } else if !connected {
            "No country is able to trade with you right now."
        } else if !lane_room {
            "No shipping capacity is free today. Advance a day or expand your ports and lanes."
        } else if !exportable {
            "Nobody in the world has spare stock of this item right now."
        } else if lane_full {
            "Suppliers have stock, but every shipping lane to them is full today. Each lane carries about 50,000 t a day, set by your ports. Advance a day, order less, or build more ports."
        } else {
            "The treasury cannot afford a supplier's priority price, or the shipment limit was reached."
        })
    }
}
impl Simulation {
    /// Execute exactly the read-only quote, re-evaluated at the command boundary.
    pub fn purchase(
        &mut self,
        actor: CountryId,
        province: ProvinceId,
        good: Good,
        amount: u32,
        stockpile: bool,
    ) -> Result<(), String> {
        let quote = self
            .world
            .purchase_quote(actor, province, good, amount)
            .map_err(str::to_string)?;
        let w = &mut self.world;
        for mut line in quote.lines {
            // A chartered seller gets a permanent lane, free, with this order.
            let known = w.routes.iter().position(|r| {
                (r.a == actor && r.b == line.seller) || (r.b == actor && r.a == line.seller)
            });
            line.route = known.unwrap_or_else(|| {
                let lane = new_lane(w, actor, line.seller);
                w.routes.push(lane);
                w.routes.len() - 1
            });
            let paid = Money::from(line.amount) * line.unit_price;
            let sc = &mut w.countries[line.seller.0 as usize];
            let tax = sc.policy.tax_on(paid);
            sc.industry_cash += paid - tax;
            sc.treasury += tax;
            sc.report.tax += tax;
            sc.report.exports += paid;
            sc.report.exported[good] += line.amount;
            let bc = &mut w.countries[actor.0 as usize];
            bc.treasury -= paid;
            bc.report.imports += paid;
            bc.report.imported[good] += line.amount;
            w.local_freight
                .as_mut()
                .expect("campaign")
                .warehouse_mut(line.from)
                .expect("seller")
                .stock[good] -= line.amount;
            w.routes[line.route].last_volume += good.lane_load(line.amount);
            w.ledger.traded[good] += u64::from(line.amount);
            w.shipments.push(Shipment {
                from_province: Some(line.from),
                to_province: Some(province),
                from: line.seller,
                to: actor,
                route: line.route as u16,
                good,
                amount: line.amount,
                departed: w.day,
                arrives: w.day + u64::from(w.routes[line.route].travel_days),
                state: stockpile,
            });
        }
        Ok(())
    }
}

impl Simulation {
    /// Moves up to `amount` t of `good` from the state stockpile in `province` to
    /// the market stock beside it. The country's enterprises are the buyer and
    /// pay the world price to the treasury; the sale is cut to what they can pay.
    pub fn export_reserve(
        &mut self,
        actor: CountryId,
        province: ProvinceId,
        good: Good,
        on: bool,
    ) -> Result<(), String> {
        let w = &self.world;
        let p = w
            .provinces
            .get(province.0 as usize)
            .ok_or("Unknown province")?;
        if p.owner != actor {
            return Err("Only your own stockpile can be sold".into());
        }
        let order = (actor, province, good);
        if !on {
            self.world.state_exports.retain(|x| *x != order);
            return Ok(());
        }
        if !w.countries[actor.0 as usize].trade_open {
            return Err("Open your borders to sell abroad".into());
        }
        if w.province_reserve(province)[good] == 0 {
            return Err(format!(
                "No {} in the state stockpile here",
                good.name().to_lowercase()
            ));
        }
        if !w.state_exports.contains(&order) {
            self.world.state_exports.push(order);
        }
        Ok(())
    }
    pub fn release_reserve(
        &mut self,
        actor: CountryId,
        province: ProvinceId,
        good: Good,
        amount: u32,
    ) -> Result<(), String> {
        let w = &self.world;
        let p = w
            .provinces
            .get(province.0 as usize)
            .ok_or("Unknown province")?;
        if p.owner != actor {
            return Err("Only your own stockpile can be released".into());
        }
        if amount == 0 {
            return Err("Release at least 1 t".into());
        }
        let g = good.index();
        let held = w.province_reserve(province)[g];
        let price = w.market.prices[g].max(1);
        let c = &w.countries[actor.0 as usize];
        let afford = (c.industry_cash.max(0) / price).min(i64::from(u32::MAX)) as u32;
        let take = amount.min(held).min(afford);
        if take == 0 {
            return Err(if held == 0 {
                format!(
                    "No {} in the state stockpile here",
                    good.name().to_lowercase()
                )
            } else {
                "Local enterprises cannot afford to buy it now".into()
            });
        }
        let paid = Money::from(take) * price;
        let c = &mut self.world.countries[actor.0 as usize];
        c.industry_cash -= paid;
        c.treasury += paid;
        let house = self
            .world
            .local_freight
            .as_mut()
            .ok_or("No provincial warehouses")?
            .warehouse_mut(province)
            .ok_or("No warehouse in that province")?;
        house.reserve[g] -= take;
        house.stock[g] += take;
        Ok(())
    }
}

impl Simulation {
    /// Buys what is spare abroad now and books the rest as a standing order.
    pub fn order_import(
        &mut self,
        actor: CountryId,
        province: ProvinceId,
        good: Good,
        amount: u32,
        stockpile: bool,
    ) -> Result<(), String> {
        let p = self
            .world
            .provinces
            .get(province.0 as usize)
            .ok_or("Unknown province")?;
        if p.owner != actor {
            return Err("Select one of your own provinces for delivery.".into());
        }
        if !self.world.provincial_campaign() {
            return Err("Purchases need the provincial campaign.".into());
        }
        if amount == 0 || amount > IMPORT_ORDER_MAX {
            return Err(format!("Order between 1 and {IMPORT_ORDER_MAX} items."));
        }
        let open = |o: &ImportOrder| {
            o.actor == actor && o.province == province && o.good == good && o.stockpile == stockpile
        };
        if !self.world.import_orders.iter().any(open)
            && self
                .world
                .import_orders
                .iter()
                .filter(|o| o.actor == actor)
                .count()
                >= IMPORT_ORDERS
        {
            return Err(format!("At most {IMPORT_ORDERS} standing import orders."));
        }
        let bought = self.buy_spare(actor, province, good, amount.min(PURCHASE_MAX), stockpile);
        let rest = amount - bought;
        if rest > 0 {
            match self.world.import_orders.iter_mut().find(|o| open(o)) {
                Some(o) => o.remaining = (o.remaining + rest).min(IMPORT_ORDER_MAX),
                None => self.world.import_orders.push(ImportOrder {
                    actor,
                    province,
                    good,
                    remaining: rest,
                    stockpile,
                }),
            }
        }
        Ok(())
    }

    pub fn cancel_import(
        &mut self,
        actor: CountryId,
        province: ProvinceId,
        good: Good,
    ) -> Result<(), String> {
        let before = self.world.import_orders.len();
        self.world
            .import_orders
            .retain(|o| !(o.actor == actor && o.province == province && o.good == good));
        if self.world.import_orders.len() == before {
            return Err("No standing order for that item here.".into());
        }
        Ok(())
    }

    /// Buys up to `amount` of other countries' spare stock at the world price
    /// (never the priority premium) and returns how much was bought.
    fn buy_spare(
        &mut self,
        actor: CountryId,
        province: ProvinceId,
        good: Good,
        amount: u32,
        stockpile: bool,
    ) -> u32 {
        let Ok(quote) = self.world.purchase_quote(actor, province, good, amount) else {
            return 0;
        };
        let spare = quote.amount - quote.premium_amount;
        if spare == 0
            || self
                .purchase(actor, province, good, spare, stockpile)
                .is_err()
        {
            return 0;
        }
        spare
    }

    /// Each day every standing order buys what is spare abroad, in order of
    /// placement. Orders whose province changed hands lapse.
    pub(crate) fn fill_import_orders(&mut self) {
        if self.world.import_orders.is_empty() {
            return;
        }
        let orders = std::mem::take(&mut self.world.import_orders);
        let mut kept = Vec::with_capacity(orders.len());
        for mut o in orders {
            if self.world.provinces[o.province.0 as usize].owner != o.actor {
                continue;
            }
            let mut budget = o.remaining.min(IMPORT_DAILY);
            while budget > 0 {
                let chunk = budget.min(PURCHASE_MAX);
                let bought = self.buy_spare(o.actor, o.province, o.good, chunk, o.stockpile);
                o.remaining -= bought;
                budget -= chunk;
                if bought < chunk {
                    break;
                }
            }
            if o.remaining > 0 {
                kept.push(o);
            }
        }
        // Orders placed while filling (none today) would follow the kept ones.
        kept.append(&mut self.world.import_orders);
        self.world.import_orders = kept;
    }

    /// Owed units of each good on other countries' standing orders, as seen by
    /// producers in `country`.
    pub(crate) fn import_backlog(&self, country: CountryId) -> PerGood<u64> {
        let mut owed = PerGood::splat(0_u64);
        for o in self
            .world
            .import_orders
            .iter()
            .filter(|o| o.actor != country)
        {
            owed[o.good] += u64::from(o.remaining);
        }
        owed
    }
}
