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
            return Err(format!("Requires {cost} Crowns in the treasury"));
        }
        if !crate::enterprise::take_materials(&mut self.world, actor, materials) {
            return Err(format!(
                "Requires {} Steel in one warehouse",
                crate::calibration::tonnes(u64::from(materials[Good::Steel.index()]))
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
        let days = travel_days(&self.world, actor, partner);
        let (cost, materials) = open_cost(days);
        self.pay_works(actor, cost, materials)?;
        self.world.routes.push(TradeRoute {
            a: actor,
            b: partner,
            capacity: LANE_STEP,
            travel_days: days,
            enabled: true,
            last_volume: 0,
            sea: self.world.sea_between(actor, partner),
        });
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
                        && r.last_volume * 10 >= r.capacity * 9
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
pub const PURCHASE_MAX: u32 = 500;

impl Simulation {
    /// The treasury buys `amount` t of `good` abroad for `province`, from the
    /// cheapest sellers (unit labour cost) holding stock above their working
    /// target, over open lanes with spare capacity. The seller is paid the world
    /// price like any export (its sales tax included); goods arrive after the
    /// lane's sailing days, into the province's state stockpile, which only the
    /// state's construction or a paid release can draw on. Fails without effect
    /// when nothing can be bought.
    pub fn purchase(
        &mut self,
        actor: CountryId,
        province: ProvinceId,
        good: Good,
        amount: u32,
        stockpile: bool,
    ) -> Result<(), String> {
        let w = &self.world;
        let p = w
            .provinces
            .get(province.0 as usize)
            .ok_or("Unknown province")?;
        if p.owner != actor {
            return Err("Goods can be delivered only to your own provinces".into());
        }
        if amount == 0 || amount > PURCHASE_MAX {
            return Err(format!("Order 1 to {PURCHASE_MAX} t"));
        }
        if w.besieged(province) {
            return Err("The province is under siege".into());
        }
        if !w.provincial_campaign() {
            return Err("Purchases need the provincial campaign".into());
        }
        let g = good.index();
        let price = w.market.prices[g];
        let space = {
            let f = w.local_freight.as_ref().expect("campaign");
            let house = f
                .warehouses()
                .iter()
                .find(|h| h.province == province)
                .ok_or("No warehouse in that province")?;
            house.capacity.saturating_sub(
                house.stock[g] + house.reserve[g] + w.province_incoming(province, good) as u32,
            )
        };
        let mut left = amount.min(space);
        let mut sellers: Vec<CountryId> = w
            .countries
            .iter()
            .filter(|c| c.id != actor && c.trade_open && crate::policy::may_trade(w, actor, c.id))
            .map(|c| c.id)
            .collect();
        sellers.sort_by_key(|s| {
            let c = &w.countries[s.0 as usize];
            (
                u64::from(c.wage) * 1_000 / u64::from(c.labour().max(1)),
                s.0,
            )
        });
        let mut bought = 0;
        for seller in sellers {
            if left == 0 {
                break;
            }
            let w = &self.world;
            let Some(route) = w.routes.iter().position(|r| {
                r.enabled && ((r.a == actor && r.b == seller) || (r.b == actor && r.a == seller))
            }) else {
                continue;
            };
            let r = &w.routes[route];
            let arrives = w.day + u64::from(r.travel_days);
            if arrives > u64::from(crate::provincial_freight::MAX_DAY)
                || w.shipments.len() >= 32_768
            {
                continue;
            }
            let lane = w.lane_capacity(r).saturating_sub(r.last_volume);
            // The seller's warehouse with most stock above its working target.
            let Some((from, spare)) = w
                .local_freight
                .as_ref()
                .expect("campaign")
                .warehouses()
                .iter()
                .filter(|h| h.owner == seller && !w.besieged(h.province))
                .map(|h| {
                    (
                        h.province,
                        h.stock[g].saturating_sub(w.province_target(h.province)[g]),
                    )
                })
                .max_by_key(|(id, spare)| (*spare, std::cmp::Reverse(id.0)))
            else {
                continue;
            };
            let afford = (self.world.countries[actor.0 as usize].treasury / price)
                .clamp(0, i64::from(u32::MAX)) as u32;
            let take = left.min(lane).min(spare).min(afford);
            if take == 0 {
                continue;
            }
            let paid = Money::from(take) * price;
            let w = &mut self.world;
            let sc = &mut w.countries[seller.0 as usize];
            let tax = sc.policy.tax_on(paid);
            sc.industry_cash += paid - tax;
            sc.treasury += tax;
            sc.report.tax += tax;
            sc.report.exports += paid;
            sc.report.exported[g] += take;
            let bc = &mut w.countries[actor.0 as usize];
            bc.treasury -= paid;
            bc.report.imports += paid;
            bc.report.imported[g] += take;
            w.local_freight
                .as_mut()
                .expect("campaign")
                .warehouse_mut(from)
                .expect("seller")
                .stock[g] -= take;
            w.routes[route].last_volume += take;
            w.ledger.traded[g] += u64::from(take);
            w.shipments.push(Shipment {
                from_province: Some(from),
                to_province: Some(province),
                from: seller,
                to: actor,
                route: route as u16,
                good,
                amount: take,
                departed: w.day,
                arrives,
                state: stockpile,
            });
            left -= take;
            bought += take;
        }
        if bought == 0 {
            return Err(format!(
                "No {} for sale abroad over your lanes, or not enough in the treasury",
                good.name().to_lowercase()
            ));
        }
        Ok(())
    }
}

impl Simulation {
    /// Moves up to `amount` t of `good` from the state stockpile in `province` to
    /// the market stock beside it. The country's enterprises are the buyer and
    /// pay the world price to the treasury; the sale is cut to what they can pay.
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
