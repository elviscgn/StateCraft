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
    (600 + 60 * Money::from(days), [0, 0, 0, 4, 0])
}
pub fn expand_cost(days: u8) -> (Money, Inventory) {
    (300 + 20 * Money::from(days), [0, 0, 0, 2, 0])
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
                "Requires {} t steel in one warehouse",
                materials[Good::Steel.index()]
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
