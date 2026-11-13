//! Opt-in local freight model, also used by the restricted campaign experiment.
//!
//! Warehouses own all stocks after the validated campaign allocation.
//! A link's capacity is shared by both directions and all goods within a day.
use crate::{CountryId, Good, Inventory, PerGood, ProvinceId};
use serde::{Deserialize, Serialize};

const VERSION: u8 = 1;
const LIMIT: u32 = 1_000_000;
pub(crate) const MAX_DAY: u32 = 10_000_000;

/// Transient BFS workspace, deliberately outside the saved FreightWorld.
/// Clear only visited warehouses, retaining allocations between standing orders.
#[derive(Default)]
pub(crate) struct PathSearch {
    previous: Vec<Option<(usize, usize)>>,
    queue: Vec<usize>,
}

/// Phase-local storage reservations for an already searched path. `incoming`
/// includes all cargo sources and state stockpiles that occupy the destination.
/// The caller updates its reservation table after each successful dispatch.
pub(crate) struct ReservedPath {
    pub links: Vec<usize>,
    pub incoming: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Warehouse {
    pub province: ProvinceId,
    pub owner: CountryId,
    pub capacity: u32,
    pub stock: Inventory,
    /// The owning state's stockpile: goods its treasury bought, held apart from
    /// the market stock so plants, households and freight cannot draw on them.
    /// Only the state's own construction uses it, or a paid release to market.
    #[serde(default, skip_serializing_if = "crate::provincial_freight::is_empty")]
    pub reserve: Inventory,
}

/// Warehouses hold this many times their stored capacity of each item
/// (2026-11-12). At one times 2,000 of an item, shared between market stock and
/// the state stockpile, filled as soon as a government armed for a war, and its
/// orders could buy nothing more. Scaled where read, so saves are unchanged.
pub const WAREHOUSE_SCALE: u32 = 10;
impl Warehouse {
    /// Units of each item the warehouse holds: market stock, the state's
    /// stockpile and inbound cargo together.
    pub fn room(&self) -> u32 {
        self.capacity.saturating_mul(WAREHOUSE_SCALE)
    }
}

pub(crate) fn is_empty(goods: &Inventory) -> bool {
    goods.iter().all(|g| *g == 0)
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<usize>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FreightWorld {
    version: u8,
    day: u32,
    warehouses: Vec<Warehouse>,
    links: Vec<Link>,
    cargo: Vec<Cargo>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    closed_links: Vec<usize>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    campaign: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    manual_countries: Vec<CountryId>,
    /// Days this month each link left at least nine tenths of its capacity
    /// used, by link index. Empty means none yet; cleared monthly once
    /// governments have reviewed their corridors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    busy: Vec<u16>,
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
            closed_links: vec![],
            campaign: false,
            manual_countries: vec![],
            busy: vec![],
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
    /// World construction only: starting infrastructure is authored, never earned here.
    pub(crate) fn links_mut(&mut self) -> &mut [Link] {
        &mut self.links
    }
    pub fn links(&self) -> &[Link] {
        &self.links
    }
    pub fn cargo(&self) -> &[Cargo] {
        &self.cargo
    }
    pub fn link_open(&self, index: usize) -> bool {
        index < self.links.len() && !self.closed_links.contains(&index)
    }
    pub(crate) fn owned_link(&self, actor: CountryId, index: usize) -> Result<&Link, String> {
        let link = self.links.get(index).ok_or("Unknown freight link")?;
        if [link.a, link.b].iter().any(|p| {
            self.warehouses[self.warehouse(*p).expect("validated endpoint")].owner != actor
        }) {
            return Err("Both link endpoints must belong to actor".into());
        }
        Ok(link)
    }
    /// Closing stops new departures; existing contracts retain their arrival dates.
    pub fn set_link_open(
        &mut self,
        actor: CountryId,
        index: usize,
        open: bool,
    ) -> Result<(), String> {
        self.owned_link(actor, index)?;
        self.closed_links.retain(|i| *i != index);
        if !open {
            self.closed_links.push(index);
            self.closed_links.sort_unstable();
        }
        Ok(())
    }
    /// Adds daily capacity to a link, never beyond the saved limit.
    pub(crate) fn expand_link(&mut self, index: usize, units: u32) {
        let link = &mut self.links[index];
        link.capacity = link.capacity.saturating_add(units).min(LIMIT);
    }
    /// Days this month the link was at least nine tenths full.
    pub fn busy_days(&self, index: usize) -> u16 {
        self.busy.get(index).copied().unwrap_or(0)
    }
    pub(crate) fn clear_busy(&mut self) {
        self.busy.clear();
    }
    fn warehouse(&self, id: ProvinceId) -> Option<usize> {
        if self
            .warehouses
            .get(id.0 as usize)
            .is_some_and(|w| w.province == id)
        {
            Some(id.0 as usize)
        } else {
            self.warehouses.iter().position(|w| w.province == id)
        }
    }
    pub fn campaign(&self) -> bool {
        self.campaign
    }
    pub(crate) fn activate_campaign(&mut self, day: u32) {
        self.campaign = true;
        self.day = day;
    }
    pub fn automatic(&self, actor: CountryId) -> bool {
        !self.manual_countries.contains(&actor)
    }
    pub(crate) fn set_automatic(&mut self, actor: CountryId, enabled: bool) -> Result<(), String> {
        if !self.campaign || !self.warehouses.iter().any(|w| w.owner == actor) {
            return Err("No provincial economy for actor".into());
        }
        self.manual_countries.retain(|c| *c != actor);
        if !enabled {
            self.manual_countries.push(actor);
            self.manual_countries.sort_by_key(|c| c.0);
        }
        Ok(())
    }
    pub(crate) fn change_owner(
        &mut self,
        province: ProvinceId,
        owner: CountryId,
    ) -> Result<(), String> {
        if !self.campaign
            || self.cargo.iter().any(|c| {
                c.from == province
                    || c.to == province
                    || c.path
                        .iter()
                        .any(|i| self.links[*i].a == province || self.links[*i].b == province)
            })
        {
            return Err("Ownership change has outstanding freight obligations".into());
        }
        self.warehouse_mut(province)
            .ok_or("Unknown warehouse")?
            .owner = owner;
        for (i, link) in self.links.iter().enumerate() {
            if (link.a == province || link.b == province) && !self.closed_links.contains(&i) {
                self.closed_links.push(i);
            }
        }
        self.closed_links.sort_unstable();
        self.manual_countries
            .retain(|c| self.warehouses.iter().any(|w| w.owner == *c));
        Ok(())
    }
    /// Stable breadth-first corridors. All edge throughput is reserved at departure;
    /// delivery takes the sum of edge travel days. No individual vehicles are simulated.
    pub fn path(&self, actor: CountryId, from: ProvinceId, to: ProvinceId) -> Option<Vec<usize>> {
        self.path_in(&self.open_graph(), actor, from, to)
    }
    /// Open corridors with spare capacity between warehouses of the same owner,
    /// as (neighbour, link) lists by warehouse. Building it once and searching it
    /// many times is what makes daily replenishment affordable.
    pub(crate) fn open_graph(&self) -> Vec<Vec<(usize, usize)>> {
        let mut edges = vec![Vec::new(); self.warehouses.len()];
        for (i, l) in self.links.iter().enumerate() {
            if !self.link_open(i) || l.used >= l.capacity {
                continue;
            }
            let (Some(a), Some(b)) = (self.warehouse(l.a), self.warehouse(l.b)) else {
                continue;
            };
            if self.warehouses[a].owner == self.warehouses[b].owner {
                edges[a].push((b, i));
                edges[b].push((a, i));
            }
        }
        edges
    }
    /// Shortest path in a graph from [`Self::open_graph`]. Links filled since the
    /// graph was built are rejected later by the dispatch validator.
    pub(crate) fn path_in(
        &self,
        edges: &[Vec<(usize, usize)>],
        actor: CountryId,
        from: ProvinceId,
        to: ProvinceId,
    ) -> Option<Vec<usize>> {
        self.path_with_scratch(edges, actor, from, to, &mut PathSearch::default())
    }
    pub(crate) fn path_with_scratch(
        &self,
        edges: &[Vec<(usize, usize)>],
        actor: CountryId,
        from: ProvinceId,
        to: ProvinceId,
        search: &mut PathSearch,
    ) -> Option<Vec<usize>> {
        let src = self.warehouse(from)?;
        let dst = self.warehouse(to)?;
        if src == dst || self.warehouses[src].owner != actor || self.warehouses[dst].owner != actor
        {
            return None;
        }
        for &at in &search.queue {
            search.previous[at] = None;
        }
        search.previous.resize(edges.len(), None);
        search.queue.clear();
        let previous = &mut search.previous;
        let queue = &mut search.queue;
        queue.push(src);
        previous[src] = Some((src, usize::MAX));
        let mut cursor = 0;
        while cursor < queue.len() {
            let at = queue[cursor];
            cursor += 1;
            if at == dst {
                break;
            }
            for &(next, link) in &edges[at] {
                if previous[next].is_none() {
                    previous[next] = Some((at, link));
                    queue.push(next);
                }
            }
        }
        previous[dst]?;
        let mut path = vec![];
        let mut at = dst;
        while at != src {
            let (prev, link) = previous[at]?;
            path.push(link);
            at = prev;
        }
        path.reverse();
        Some(path)
    }
    pub(crate) fn dispatch_path(
        &mut self,
        actor: CountryId,
        from: ProvinceId,
        to: ProvinceId,
        good: Good,
        quantity: u32,
        path: Vec<usize>,
    ) -> Result<(), String> {
        let incoming = self.incoming(to, good);
        self.dispatch_reserved(
            actor,
            from,
            to,
            good,
            quantity,
            ReservedPath {
                links: path,
                incoming,
            },
        )
    }
    pub(crate) fn dispatch_reserved(
        &mut self,
        actor: CountryId,
        from: ProvinceId,
        to: ProvinceId,
        good: Good,
        quantity: u32,
        reserved: ReservedPath,
    ) -> Result<(), String> {
        let ReservedPath {
            links: path,
            incoming,
        } = reserved;
        let src = self.warehouse(from).ok_or("Unknown source")?;
        let dst = self.warehouse(to).ok_or("Unknown destination")?;
        if path.is_empty() || path.len() > self.links.len() || from == to {
            return Err("Invalid freight path".into());
        }
        let mut at = from;
        let mut days = 0;
        for (position, &index) in path.iter().enumerate() {
            let l = self.owned_link(actor, index)?;
            if path[..position].contains(&index)
                || !self.link_open(index)
                || quantity > l.capacity - l.used
            {
                return Err("Closed or congested corridor".into());
            }
            at = if l.a == at {
                l.b
            } else if l.b == at {
                l.a
            } else {
                return Err("Disconnected path".into());
            };
            days += l.travel_days;
        }
        let arrival = self
            .day
            .checked_add(days)
            .filter(|d| *d <= MAX_DAY)
            .ok_or("Day limit")?;
        if at != to
            || self.warehouses[src].owner != actor
            || self.warehouses[dst].owner != actor
            || quantity == 0
            || quantity > self.warehouses[src].stock[good.index()]
            || self.cargo.len() >= 32768
            || u64::from(self.warehouses[dst].stock[good.index()]) + incoming + u64::from(quantity)
                > u64::from(self.warehouses[dst].room())
        {
            return Err("Stock, owner or destination reservation".into());
        }
        self.warehouses[src].stock[good.index()] -= quantity;
        for i in &path {
            self.links[*i].used += quantity;
        }
        self.cargo.push(Cargo {
            from,
            to,
            owner: actor,
            good,
            quantity,
            departed: self.day,
            arrival,
            path,
        });
        Ok(())
    }
    fn link(&self, a: ProvinceId, b: ProvinceId) -> Option<usize> {
        self.links
            .iter()
            .position(|l| (l.a == a && l.b == b) || (l.a == b && l.b == a))
    }
    pub fn incoming(&self, to: ProvinceId, good: Good) -> u64 {
        self.cargo
            .iter()
            .filter(|c| c.to == to && c.good == good)
            .map(|c| u64::from(c.quantity))
            .sum()
    }
    /// The province's warehouse (warehouses are stored in province order).
    pub fn warehouse_at(&self, id: ProvinceId) -> Option<&Warehouse> {
        Some(&self.warehouses[self.warehouse(id)?])
    }
    pub fn warehouse_mut(&mut self, id: ProvinceId) -> Option<&mut Warehouse> {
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
        let path = if self.campaign {
            self.path(actor, from, to).ok_or("No open freight path")?
        } else {
            vec![self.link(from, to).ok_or("no direct link")?]
        };
        self.dispatch_path(actor, from, to, good, quantity, path)
    }
    /// Advance one day and deliver all due cargo in stable dispatch order.
    pub fn step(&mut self) -> Result<(), String> {
        if self.day >= MAX_DAY {
            return Err("day limit".into());
        }
        self.day += 1;
        if self.campaign {
            self.busy.resize(self.links.len(), 0);
            for (busy, l) in self.busy.iter_mut().zip(&self.links) {
                if l.used > 0 && u64::from(l.used) * 10 >= u64::from(l.capacity) * 9 {
                    *busy = busy.saturating_add(1);
                }
            }
        }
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
                > u64::from(w.room())
        {
            return Ok(false);
        }
        for (stock, input) in self.warehouses[i].stock.iter_mut().zip(inputs) {
            *stock -= input;
        }
        self.warehouses[i].stock[output.index()] += amount;
        Ok(true)
    }
    pub fn total_goods(&self) -> PerGood<u64> {
        let mut totals = PerGood::splat(0);
        for w in &self.warehouses {
            for ((total, stock), reserve) in totals.iter_mut().zip(w.stock).zip(w.reserve) {
                *total += u64::from(stock) + u64::from(reserve);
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
            || self.warehouses.len() > 4096
            || self.links.len() > 8192
            || self.cargo.len() > 32768
        {
            return Err("freight version, day or size".into());
        }
        if self
            .closed_links
            .iter()
            .enumerate()
            .any(|(i, link)| *link >= self.links.len() || self.closed_links[..i].contains(link))
        {
            return Err("invalid closed link".into());
        }
        for (i, w) in self.warehouses.iter().enumerate() {
            if w.capacity == 0
                || w.capacity > LIMIT
                || w.stock
                    .iter()
                    .zip(w.reserve)
                    .any(|(v, r)| u64::from(*v) + u64::from(r) > u64::from(w.room()))
                || self.warehouses[..i]
                    .iter()
                    .any(|x| x.province == w.province)
            {
                return Err("warehouse".into());
            }
        }
        if !self.busy.is_empty() && self.busy.len() != self.links.len() {
            return Err("link busy record".into());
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
            let legacy;
            let path = if c.path.is_empty() {
                legacy = vec![self.link(c.from, c.to).ok_or("cargo link")?];
                &legacy
            } else {
                &c.path
            };
            if path.len() > self.links.len() {
                return Err("cargo path size".into());
            }
            let mut at = c.from;
            let mut days = 0_u32;
            for (position, &li) in path.iter().enumerate() {
                let l = self.links.get(li).ok_or("cargo path link")?;
                if path[..position].contains(&li) || c.quantity > l.capacity {
                    return Err("cargo path capacity".into());
                }
                at = if l.a == at {
                    l.b
                } else if l.b == at {
                    l.a
                } else {
                    return Err("cargo disconnected path".into());
                };
                if self.warehouses[self.warehouse(at).ok_or("path endpoint")?].owner != c.owner {
                    return Err("cargo path owner".into());
                }
                days += l.travel_days;
                let aggregate = departures.entry((li, c.departed)).or_insert(0_u64);
                *aggregate += u64::from(c.quantity);
                if *aggregate > u64::from(l.capacity) {
                    return Err("daily link capacity".into());
                }
                if c.departed == self.day {
                    used[li] += u64::from(c.quantity);
                }
            }
            if at != c.to
                || c.quantity == 0
                || c.owner != self.warehouses[src].owner
                || c.owner != self.warehouses[dst].owner
                || c.departed > self.day
                || c.arrival <= self.day
                || c.departed.checked_add(days) != Some(c.arrival)
                || c.arrival > MAX_DAY
            {
                return Err("cargo".into());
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
        if self.manual_countries.iter().enumerate().any(|(i, c)| {
            self.manual_countries[..i].contains(c) || !self.warehouses.iter().any(|w| w.owner == *c)
        }) {
            return Err("automatic freight owner".into());
        }
        let mut incoming = vec![PerGood::splat(0_u64); self.warehouses.len()];
        for c in &self.cargo {
            incoming[self.warehouse(c.to).expect("validated")][c.good.index()] +=
                u64::from(c.quantity);
        }
        for (w, inbound) in self.warehouses.iter().zip(incoming) {
            for good in Good::ALL {
                if u64::from(w.stock[good.index()]) + inbound[good.index()] > u64::from(w.room()) {
                    return Err("destination reservation".into());
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod path_search_tests {
    use super::*;

    // The original allocation-per-search BFS is an independent equivalence oracle.
    fn reference(edges: &[Vec<(usize, usize)>], src: usize, dst: usize) -> Option<Vec<usize>> {
        if src == dst {
            return None;
        }
        let mut previous = vec![None; edges.len()];
        let mut queue = std::collections::VecDeque::from([src]);
        previous[src] = Some((src, usize::MAX));
        while let Some(at) = queue.pop_front() {
            if at == dst {
                break;
            }
            for &(next, link) in &edges[at] {
                if previous[next].is_none() {
                    previous[next] = Some((at, link));
                    queue.push_back(next);
                }
            }
        }
        previous[dst]?;
        let mut path = vec![];
        let mut at = dst;
        while at != src {
            let (prev, link) = previous[at]?;
            path.push(link);
            at = prev;
        }
        path.reverse();
        Some(path)
    }

    #[test]
    fn reused_search_matches_original_bfs_after_graph_and_owner_changes() {
        // Noncontiguous IDs exercise the warehouse lookup fallback too.
        let ids: Vec<_> = (0..12).map(|i| ProvinceId(i * 2)).collect();
        let warehouses = ids
            .iter()
            .map(|&province| Warehouse {
                province,
                owner: CountryId(0),
                capacity: 20,
                stock: PerGood::splat(10),
                reserve: PerGood::splat(0),
            })
            .collect();
        let mut links = vec![];
        for a in 0..ids.len() {
            for b in a + 1..ids.len() {
                if b == a + 1 || b == a + 3 {
                    links.push(Link {
                        a: ids[a],
                        b: ids[b],
                        capacity: 5,
                        travel_days: 2,
                        used: 0,
                    });
                }
            }
        }
        let mut world = FreightWorld::new(warehouses, links).unwrap();
        let mut search = PathSearch::default();
        for stage in 0..4 {
            if stage == 1 {
                world.set_link_open(CountryId(0), 0, false).unwrap();
            }
            if stage == 2 {
                for link in &mut world.links {
                    link.used = link.capacity;
                }
            }
            if stage == 3 {
                for link in &mut world.links {
                    link.used = 0;
                }
                world.warehouses[3].owner = CountryId(1);
            }
            let graph = world.open_graph();
            for (a, &from) in ids.iter().enumerate() {
                for (b, &to) in ids.iter().enumerate().rev() {
                    let expected = if world.warehouses[a].owner != CountryId(0)
                        || world.warehouses[b].owner != CountryId(0)
                    {
                        None
                    } else {
                        reference(&graph, a, b)
                    };
                    assert_eq!(
                        world.path_with_scratch(&graph, CountryId(0), from, to, &mut search),
                        expected,
                        "stage {stage}: {a} -> {b}"
                    );
                }
            }
        }
    }
}
