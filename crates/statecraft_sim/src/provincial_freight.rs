//! Opt-in local freight model, also used by the restricted campaign experiment.
//!
//! Warehouses own all stocks after the validated campaign allocation.
//! A link's capacity is shared by both directions and all goods within a day.
use crate::{CountryId, GOOD_COUNT, Good, Inventory, ProvinceId};
use serde::{Deserialize, Serialize};

const VERSION: u8 = 1;
const LIMIT: u32 = 1_000_000;
pub(crate) const MAX_DAY: u32 = 10_000_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Warehouse {
    pub province: ProvinceId,
    pub owner: CountryId,
    pub capacity: u32,
    pub stock: Inventory,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub a: ProvinceId,
    pub b: ProvinceId,
    pub capacity: u32,
    pub travel_days: u32,
    /// Total dispatched in both directions across all goods on the current day.
    pub used: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cargo {
    pub from: ProvinceId,
    pub to: ProvinceId,
    pub owner: CountryId,
    pub good: Good,
    pub quantity: u32,
    pub departed: u32,
    pub arrival: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FreightWorld {
    version: u8,
    day: u32,
    warehouses: Vec<Warehouse>,
    links: Vec<Link>,
    cargo: Vec<Cargo>,
}

impl FreightWorld {
    /// Builds a separate experimental world; no campaign goods or money are imported.
    pub fn new(warehouses: Vec<Warehouse>, links: Vec<Link>) -> Result<Self, String> {
        let world = Self {
            version: VERSION,
            day: 0,
            warehouses,
            links,
            cargo: vec![],
        };
        world.validate()?;
        Ok(world)
    }
    pub fn day(&self) -> u32 {
        self.day
    }
    pub fn warehouses(&self) -> &[Warehouse] {
        &self.warehouses
    }
    pub fn links(&self) -> &[Link] {
        &self.links
    }
    pub fn cargo(&self) -> &[Cargo] {
        &self.cargo
    }
    fn warehouse(&self, id: ProvinceId) -> Option<usize> {
        self.warehouses.iter().position(|w| w.province == id)
    }
    fn link(&self, a: ProvinceId, b: ProvinceId) -> Option<usize> {
        self.links
            .iter()
            .position(|l| (l.a == a && l.b == b) || (l.a == b && l.b == a))
    }
    pub(crate) fn incoming(&self, to: ProvinceId, good: Good) -> u64 {
        self.cargo
            .iter()
            .filter(|c| c.to == to && c.good == good)
            .map(|c| u64::from(c.quantity))
            .sum()
    }
    pub(crate) fn warehouse_mut(&mut self, id: ProvinceId) -> Option<&mut Warehouse> {
        let index = self.warehouse(id)?;
        Some(&mut self.warehouses[index])
    }
    /// Same-owner movement only: neither a sale nor a transfer of ownership.
    /// Rejects the whole order if any capacity, stock, or reservation is insufficient.
    pub fn dispatch(
        &mut self,
        actor: CountryId,
        from: ProvinceId,
        to: ProvinceId,
        good: Good,
        quantity: u32,
    ) -> Result<(), String> {
        let src = self.warehouse(from).ok_or("unknown source")?;
        let dst = self.warehouse(to).ok_or("unknown destination")?;
        let route = self.link(from, to).ok_or("no direct link")?;
        let l = &self.links[route];
        let arrival = self
            .day
            .checked_add(l.travel_days)
            .filter(|x| *x <= MAX_DAY)
            .ok_or("day limit")?;
        let (a, b) = (&self.warehouses[src], &self.warehouses[dst]);
        if actor != a.owner || actor != b.owner {
            return Err("both warehouses must belong to actor".into());
        }
        if quantity == 0
            || self.cargo.len() >= 4096
            || quantity > a.stock[good.index()]
            || quantity > l.capacity - l.used
            || u64::from(b.stock[good.index()]) + self.incoming(to, good) + u64::from(quantity)
                > u64::from(b.capacity)
        {
            return Err("stock, route, destination capacity or quantity".into());
        }
        self.warehouses[src].stock[good.index()] -= quantity;
        self.links[route].used += quantity;
        self.cargo.push(Cargo {
            from,
            to,
            owner: actor,
            good,
            quantity,
            departed: self.day,
            arrival,
        });
        Ok(())
    }
    /// Advance one day and deliver all due cargo in stable dispatch order.
    pub fn step(&mut self) -> Result<(), String> {
        if self.day >= MAX_DAY {
            return Err("day limit".into());
        }
        self.day += 1;
        for l in &mut self.links {
            l.used = 0;
        }
        let mut retained = Vec::with_capacity(self.cargo.len());
        for c in std::mem::take(&mut self.cargo) {
            if c.arrival == self.day {
                let dst = self.warehouse(c.to).expect("validated destination");
                self.warehouses[dst].stock[c.good.index()] += c.quantity;
            } else {
                retained.push(c);
            }
        }
        self.cargo = retained;
        Ok(())
    }
    /// Consume a local input into an explicit external sink, not an economic sale.
    /// Returns false without mutation when the warehouse lacks the input.
    pub fn consume_local(
        &mut self,
        actor: CountryId,
        at: ProvinceId,
        good: Good,
        quantity: u32,
    ) -> Result<bool, String> {
        let i = self.warehouse(at).ok_or("unknown warehouse")?;
        let w = &mut self.warehouses[i];
        if w.owner != actor || quantity == 0 {
            return Err("invalid actor or quantity".into());
        }
        if w.stock[good.index()] < quantity {
            return Ok(false);
        }
        w.stock[good.index()] -= quantity;
        Ok(true)
    }
    /// Apply one already-bounded recipe atomically, respecting inbound reservations.
    pub(crate) fn transform_local(
        &mut self,
        at: ProvinceId,
        inputs: Inventory,
        output: Good,
        amount: u32,
    ) -> Result<bool, String> {
        let i = self.warehouse(at).ok_or("unknown warehouse")?;
        let w = &self.warehouses[i];
        if w.stock
            .iter()
            .zip(inputs)
            .any(|(stock, input)| *stock < input)
            || u64::from(w.stock[output.index()] - inputs[output.index()])
                + self.incoming(at, output)
                + u64::from(amount)
                > u64::from(w.capacity)
        {
            return Ok(false);
        }
        for (stock, input) in self.warehouses[i].stock.iter_mut().zip(inputs) {
            *stock -= input;
        }
        self.warehouses[i].stock[output.index()] += amount;
        Ok(true)
    }
    pub fn total_goods(&self) -> [u64; GOOD_COUNT] {
        let mut totals = [0; GOOD_COUNT];
        for w in &self.warehouses {
            for (total, stock) in totals.iter_mut().zip(w.stock) {
                *total += u64::from(stock);
            }
        }
        for c in &self.cargo {
            totals[c.good.index()] += u64::from(c.quantity);
        }
        totals
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        serde_json::to_vec(self).map_err(|e| e.to_string())
    }
    pub fn decode(data: &[u8]) -> Result<Self, String> {
        if data.len() > 1024 * 1024 {
            return Err("freight checkpoint too large".into());
        }
        let w: Self = serde_json::from_slice(data).map_err(|e| e.to_string())?;
        w.validate()?;
        Ok(w)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.version != VERSION
            || self.day > MAX_DAY
            || self.warehouses.is_empty()
            || self.warehouses.len() > 256
            || self.links.len() > 1024
            || self.cargo.len() > 4096
        {
            return Err("freight version, day or size".into());
        }
        for (i, w) in self.warehouses.iter().enumerate() {
            if w.capacity == 0
                || w.capacity > LIMIT
                || w.stock.iter().any(|v| *v > w.capacity)
                || self.warehouses[..i]
                    .iter()
                    .any(|x| x.province == w.province)
            {
                return Err("warehouse".into());
            }
        }
        for (i, l) in self.links.iter().enumerate() {
            if l.a == l.b
                || self.warehouse(l.a).is_none()
                || self.warehouse(l.b).is_none()
                || l.capacity == 0
                || l.capacity > LIMIT
                || l.used > l.capacity
                || !(1..=365).contains(&l.travel_days)
                || self.links[..i]
                    .iter()
                    .any(|x| (x.a == l.a && x.b == l.b) || (x.a == l.b && x.b == l.a))
            {
                return Err("link".into());
            }
        }
        let mut used = vec![0_u64; self.links.len()];
        let mut departures = std::collections::BTreeMap::new();
        for c in &self.cargo {
            let src = self.warehouse(c.from).ok_or("cargo source")?;
            let dst = self.warehouse(c.to).ok_or("cargo destination")?;
            let li = self.link(c.from, c.to).ok_or("cargo link")?;
            let l = &self.links[li];
            if c.quantity == 0
                || c.quantity > l.capacity
                || c.owner != self.warehouses[src].owner
                || c.owner != self.warehouses[dst].owner
                || c.departed > self.day
                || c.arrival <= self.day
                || c.departed.checked_add(l.travel_days) != Some(c.arrival)
                || c.arrival > MAX_DAY
            {
                return Err("cargo".into());
            }
            let aggregate = departures.entry((li, c.departed)).or_insert(0_u64);
            *aggregate += u64::from(c.quantity);
            if *aggregate > u64::from(l.capacity) {
                return Err("daily link capacity".into());
            }
            if c.departed == self.day {
                used[li] += u64::from(c.quantity);
            }
        }
        if self
            .links
            .iter()
            .zip(used)
            .any(|(l, u)| u != u64::from(l.used))
        {
            return Err("daily link usage".into());
        }
        for w in &self.warehouses {
            for good in Good::ALL {
                if u64::from(w.stock[good.index()]) + self.incoming(w.province, good)
                    > u64::from(w.capacity)
                {
                    return Err("destination reservation".into());
                }
            }
        }
        Ok(())
    }
}
