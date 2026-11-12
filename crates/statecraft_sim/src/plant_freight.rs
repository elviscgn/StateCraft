//! Individual factory buffers and automatic last-mile deliveries.
//! Each installed industry level has a stable terminal and its own stock. No vehicle accounts
//! or second production economy: recipes, wages and buyers remain the campaign's.
use crate::{CountryId, Good, Industry, Inventory, MapKind, Money, PerGood, ProvinceId, World};
use serde::{Deserialize, Serialize};

fn standard_method(workshop: &bool) -> bool {
    !*workshop
}

impl Terminal {
    pub fn recipe(self, map: MapKind) -> Option<crate::Recipe> {
        if self.workshop {
            Some(crate::goods::MACHINE_TOOL_WORKSHOP)
        } else {
            self.industry.map(|i| i.recipe_on(map))
        }
    }
    pub fn batches(self, capacity: u32) -> u32 {
        if self.workshop {
            1
        } else {
            crate::society::batches_for(1, capacity)
        }
    }
}

fn zero_unit(unit: &u16) -> bool {
    *unit == 0
}

pub const BUFFER_DAYS: u32 = 5;
const LOCAL_SERVICE_DAYS: u32 = 3;
pub const CAPACITY: u32 = 2_000;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub z: i32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Road,
    Rail,
}
impl Mode {
    /// Route construction is a cash contract; no player stockpile is required.
    pub fn materials(self) -> Inventory {
        PerGood::splat(0)
    }
    pub fn days(self, points: &[Point]) -> u8 {
        let length: u64 = points
            .windows(2)
            .map(|p| {
                let dx = i64::from(p[0].x) - i64::from(p[1].x);
                let dz = i64::from(p[0].z) - i64::from(p[1].z);
                (dx * dx + dz * dz).isqrt() as u64
            })
            .sum();
        let speed = if self == Self::Rail { 20_000 } else { 10_000 };
        length.div_ceil(speed).clamp(4, 30) as u8
    }
    pub fn capacity(self) -> u32 {
        match self {
            Self::Road => 128,
            Self::Rail => 512,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Terminal {
    #[serde(default, skip_serializing_if = "standard_method")]
    pub workshop: bool,
    /// Stable installed-level ordinal; old complex saves keep their stock in unit zero.
    #[serde(default, skip_serializing_if = "zero_unit")]
    pub unit: u16,
    pub province: ProvinceId,
    pub industry: Option<Industry>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Depot {
    /// New construction requires a player-authored connection. Absent in old saves.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub requires_connection: bool,
    pub terminal: Terminal,
    pub stock: Inventory,
    #[serde(default, skip_serializing_if = "zero_batches")]
    pub last_batches: u32,
    #[serde(default = "idle", skip_serializing_if = "is_idle")]
    pub status: crate::Bottleneck,
}
fn one_day() -> u8 {
    1
}
fn is_one_day(days: &u8) -> bool {
    *days == 1
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    #[serde(default = "one_day", skip_serializing_if = "is_one_day")]
    pub days: u8,
    pub owner: CountryId,
    pub a: Terminal,
    pub b: Terminal,
    pub mode: Mode,
    pub points: Vec<Point>,
    pub used: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cargo {
    pub from: Terminal,
    pub to: Terminal,
    pub good: Good,
    pub amount: u32,
    pub departed: u64,
    pub arrival: u64,
    pub path: Vec<usize>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlantFreight {
    pub depots: Vec<Depot>,
    pub routes: Vec<Route>,
    pub cargo: Vec<Cargo>,
    /// Production lines added inside an existing building, and that building's
    /// line. They share its road and rail connections.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub annexes: Vec<(Terminal, Terminal)>,
}
fn zero_batches(n: &u32) -> bool {
    *n == 0
}
fn is_idle(s: &crate::Bottleneck) -> bool {
    *s == crate::Bottleneck::Idle
}
fn idle() -> crate::Bottleneck {
    crate::Bottleneck::Idle
}

impl PlantFreight {
    pub fn hub(province: ProvinceId) -> Terminal {
        Self::port(province, 0)
    }
    pub fn port(province: ProvinceId, unit: u16) -> Terminal {
        Terminal {
            workshop: false,
            unit,
            province,
            industry: None,
        }
    }
    pub fn legacy_service(&self, w: &World, terminal: Terminal) -> bool {
        w.provinces[terminal.province.0 as usize].road_access > 0
            && self
                .depot_index(terminal)
                .is_none_or(|i| !self.depots[i].requires_connection)
    }
    pub fn connected_to_warehouse(&self, terminal: Terminal, owner: CountryId, ports: u16) -> bool {
        (0..ports.max(1))
            .any(|unit| self.connected(terminal, Self::port(terminal.province, unit), owner))
    }
    pub fn served(&self, w: &World, terminal: Terminal) -> bool {
        let p = &w.provinces[terminal.province.0 as usize];
        self.legacy_service(w, terminal) || self.connected_to_warehouse(terminal, p.owner, p.ports)
    }
    fn warehouse_terminal(&self, w: &World, terminal: Terminal) -> Terminal {
        let p = &w.provinces[terminal.province.0 as usize];
        let mut connected = None;
        for unit in 0..p.ports.max(1) {
            let hub = Self::port(p.id, unit);
            if self.path(terminal, hub, p.owner).is_some() {
                return hub;
            }
            if connected.is_none() && self.connected(terminal, hub, p.owner) {
                connected = Some(hub);
            }
        }
        connected.unwrap_or_else(|| Self::hub(p.id))
    }
    pub fn is_empty(&self) -> bool {
        self.depots.is_empty() && self.routes.is_empty() && self.cargo.is_empty()
    }
    pub fn index(&self, province: ProvinceId, industry: Industry) -> Option<usize> {
        self.depot_index(Terminal {
            workshop: false,
            province,
            industry: Some(industry),
            unit: 0,
        })
    }
    pub fn depot_index(&self, terminal: Terminal) -> Option<usize> {
        self.depots.iter().position(|d| d.terminal == terminal)
    }
    pub fn active(w: &World, terminal: Terminal) -> bool {
        terminal.industry.is_some_and(|i| {
            let p = &w.provinces[terminal.province.0 as usize];
            terminal.unit
                < if terminal.workshop {
                    p.machine_tool_workshops
                } else {
                    p.industries[i.index()]
                }
        })
    }
    pub fn incoming(&self, terminal: Terminal, good: Good) -> u32 {
        self.cargo
            .iter()
            .filter(|c| c.to == terminal && c.good == good)
            .fold(0_u32, |total, c| total.saturating_add(c.amount))
    }
    pub fn occupied(&self, terminal: Terminal) -> u64 {
        let held: u64 = self.depot_index(terminal).map_or(0, |d| {
            self.depots[d].stock.iter().map(|q| u64::from(*q)).sum()
        });
        held + self
            .cargo
            .iter()
            .filter(|c| c.to == terminal)
            .map(|c| u64::from(c.amount))
            .sum::<u64>()
    }
    pub fn total_goods(&self) -> PerGood<u64> {
        let mut total = PerGood::splat(0);
        for d in &self.depots {
            for (t, q) in total.iter_mut().zip(d.stock) {
                *t += u64::from(q);
            }
        }
        for c in &self.cargo {
            total[c.good] += u64::from(c.amount);
        }
        total
    }
    /// Stable BFS; crossings alone are not freight terminals/interchanges.
    pub fn connected(&self, from: Terminal, to: Terminal, owner: CountryId) -> bool {
        self.find_path(from, to, owner, false).is_some()
    }
    /// The terminal whose routes serve `terminal`.
    fn site(&self, terminal: Terminal) -> Terminal {
        self.annexes
            .iter()
            .find(|(annex, _)| *annex == terminal)
            .map_or(terminal, |(_, site)| *site)
    }
    fn path(&self, from: Terminal, to: Terminal, owner: CountryId) -> Option<Vec<usize>> {
        self.find_path(from, to, owner, true)
    }
    fn find_path(
        &self,
        from: Terminal,
        to: Terminal,
        owner: CountryId,
        available: bool,
    ) -> Option<Vec<usize>> {
        let (from, to) = (self.site(from), self.site(to));
        if from == to {
            return Some(Vec::new());
        }
        // Most terminals sit on no route at all: answer without searching.
        let touches = |t: Terminal| {
            self.routes
                .iter()
                .any(|r| r.owner == owner && (r.a == t || r.b == t))
        };
        if !touches(from) || !touches(to) {
            return None;
        }
        // Breadth-first in route order; each entry keeps its parent entry and the
        // route that reached it, so no partial path is copied.
        let mut queue: Vec<(Terminal, usize, usize)> = vec![(from, usize::MAX, usize::MAX)];
        let mut cursor = 0;
        while cursor < queue.len() {
            let at = queue[cursor].0;
            if at == to {
                let mut path = Vec::new();
                let mut entry = cursor;
                while queue[entry].1 != usize::MAX {
                    path.push(queue[entry].2);
                    entry = queue[entry].1;
                }
                path.reverse();
                return Some(path);
            }
            for (i, r) in self.routes.iter().enumerate() {
                if r.owner != owner || (available && r.used >= r.mode.capacity()) {
                    continue;
                }
                let next = if r.a == at {
                    r.b
                } else if r.b == at {
                    r.a
                } else {
                    continue;
                };
                if queue.iter().any(|(seen, _, _)| *seen == next) {
                    continue;
                }
                queue.push((next, cursor, i));
            }
            cursor += 1;
        }
        None
    }
    /// The exact same land check is used for native previews and paid commissioning.
    pub fn check_ground(province: &crate::Province, points: &[Point]) -> Result<(), String> {
        for pair in points.windows(2) {
            let distance = (i64::from(pair[0].x) - i64::from(pair[1].x))
                .unsigned_abs()
                .max((i64::from(pair[0].z) - i64::from(pair[1].z)).unsigned_abs());
            let steps = distance.div_ceil(250).clamp(1, 1024) as i64;
            for n in 0..=steps {
                let x = i64::from(pair[0].x)
                    + (i64::from(pair[1].x) - i64::from(pair[0].x)) * n / steps;
                let z = i64::from(pair[0].z)
                    + (i64::from(pair[1].z) - i64::from(pair[0].z)) * n / steps;
                if !(if crate::coastline::covers(province) {
                    // The land mask's cells are about 870 m across, coarser than
                    // the drawn shore: a point on the visible beach can fall in a
                    // sea cell. A cell beside the province counts too, so only
                    // open water wider than about two cells blocks a route.
                    let cell = crate::coastline::CELL;
                    [
                        (0, 0),
                        (1, 0),
                        (-1, 0),
                        (0, 1),
                        (0, -1),
                        (1, 1),
                        (1, -1),
                        (-1, 1),
                        (-1, -1),
                    ]
                    .iter()
                    .any(|(dx, dz)| {
                        crate::coastline::province_at(x * 4 + dx * cell, -z * 4 + dz * cell)
                            == Some(province.id)
                    })
                } else {
                    province
                        .geometry
                        .iter()
                        .any(|poly| poly.contains([(x * 4) as i32, (-z * 4) as i32]))
                }) {
                    return Err(
                        "This stretch crosses water or leaves the province. Click a point on land to go around it."
                            .into(),
                    );
                }
            }
        }
        Ok(())
    }
    pub fn route_cost(mode: Mode, points: &[Point]) -> Result<Money, String> {
        if !(2..=128).contains(&points.len())
            || points
                .iter()
                .any(|p| p.x.unsigned_abs() > 100_000_000 || p.z.unsigned_abs() > 100_000_000)
        {
            return Err("Route geometry is out of bounds".into());
        }
        let length: u64 = points
            .windows(2)
            .map(|p| {
                let x = i64::from(p[0].x) - i64::from(p[1].x);
                let z = i64::from(p[0].z) - i64::from(p[1].z);
                (x * x + z * z).isqrt() as u64
            })
            .sum();
        if length == 0 || length > 10_000_000 {
            return Err("Route length is out of bounds".into());
        }
        // A bounded gameplay cost in fixed map units; not a surveyed engineering quote.
        Ok(100
            + length.div_ceil(1_000) as Money
                * match mode {
                    Mode::Road => 10,
                    Mode::Rail => 30,
                })
    }
    pub fn validate(&self, w: &World) -> Result<(), String> {
        if self.depots.len() > 4096 || self.routes.len() > 512 || self.cargo.len() > 32768 {
            return Err("Plant freight size".into());
        }
        if self.annexes.len() > 4096
            || self.annexes.iter().any(|(annex, site)| {
                annex.industry.is_none()
                    || (annex.province.0 as usize) >= w.provinces.len()
                    || annex.unit <= site.unit
                    || Terminal {
                        unit: site.unit,
                        ..*annex
                    } != *site
            })
        {
            return Err("Plant annex".into());
        }
        let terminal = |t: Terminal| {
            (t.province.0 as usize) < w.provinces.len()
                && (t.industry.is_none() && t.unit < crate::MAX_LEVEL && !t.workshop
                    || t.industry.is_some() && self.depot_index(t).is_some())
        };
        for (i, d) in self.depots.iter().enumerate() {
            if d.terminal.industry.is_none()
                || !terminal(d.terminal)
                || self.depots[..i].iter().any(|x| x.terminal == d.terminal)
                || (d.terminal.workshop
                    && d.terminal.industry != Some(Industry(Good::MachineTools)))
                || d.terminal.unit >= crate::MAX_LEVEL
                || d.stock.iter().any(|q| *q > CAPACITY)
                || d.last_batches > d.terminal.batches(1300)
            {
                return Err("Plant depot".into());
            }
            for g in Good::ALL {
                if u64::from(d.stock[g]) + u64::from(self.incoming(d.terminal, g))
                    > u64::from(CAPACITY)
                {
                    return Err("Plant reservation".into());
                }
            }
        }
        for r in &self.routes {
            if !terminal(r.a)
                || !terminal(r.b)
                || r.a == r.b
                || r.a.province != r.b.province
                || (r.owner.0 as usize) >= w.countries.len()
                || !(1..=30).contains(&r.days)
                || r.used > r.mode.capacity()
                || Self::route_cost(r.mode, &r.points).is_err()
            {
                return Err("Plant route".into());
            }
        }
        for (index, r) in self.routes.iter().enumerate() {
            for (terminal, point) in [(r.a, r.points[0]), (r.b, *r.points.last().expect("route"))] {
                for prior in &self.routes[..index] {
                    for (t, p) in [
                        (prior.a, prior.points[0]),
                        (prior.b, *prior.points.last().expect("route")),
                    ] {
                        if terminal == t && point != p {
                            return Err("Plant terminal location changed".into());
                        }
                    }
                }
            }
        }
        let mut used = vec![0; self.routes.len()];
        let mut departures = std::collections::BTreeMap::<(usize, u64), u64>::new();
        for c in &self.cargo {
            if !terminal(c.from)
                || !terminal(c.to)
                || c.from == c.to
                || c.from.province != c.to.province
                || c.amount == 0
                || c.amount > CAPACITY
                || c.departed > w.day
                || c.arrival <= w.day
                || c.arrival > 10_000_000
                || c.path.len() > self.routes.len()
                || (c.path.is_empty() && c.from.industry.is_some() == c.to.industry.is_some())
            {
                return Err("Plant cargo".into());
            }
            let mut at = self.site(c.from);
            for (position, &id) in c.path.iter().enumerate() {
                let r = self.routes.get(id).ok_or("Plant cargo route")?;
                if c.path[..position].contains(&id) {
                    return Err("Repeated plant route".into());
                }
                at = if r.a == at {
                    r.b
                } else if r.b == at {
                    r.a
                } else {
                    return Err("Plant cargo path".into());
                };
                let q = departures.entry((id, c.departed)).or_default();
                *q += u64::from(c.amount);
                if *q > u64::from(r.mode.capacity()) {
                    return Err("Plant route capacity".into());
                }
                if c.departed == w.day {
                    used[id] += c.amount;
                }
            }
            let days = if c.path.is_empty() {
                3
            } else {
                c.path
                    .iter()
                    .map(|id| u64::from(self.routes[*id].days))
                    .sum()
            };
            if (!c.path.is_empty() && at != self.site(c.to))
                || c.departed.checked_add(days) != Some(c.arrival)
            {
                return Err("Plant cargo timing".into());
            }
        }
        if self.routes.iter().zip(used).any(|(r, u)| r.used != u) {
            return Err("Plant route usage".into());
        }
        Ok(())
    }
}

/// Existing capacities enter with empty stores: every first fill is an actual transfer.
/// Pilot rollout is the chosen player's country; other provinces retain pooled delivery.
pub(crate) fn prepare(w: &mut World) {
    for r in &mut w.plant_freight.routes {
        r.used = 0;
        r.owner = w.provinces[r.a.province.0 as usize].owner;
    }
    let cargo = std::mem::take(&mut w.plant_freight.cargo);
    for c in cargo {
        if c.arrival > w.day {
            w.plant_freight.cargo.push(c);
            continue;
        }
        if c.to.industry.is_some() {
            let d = w.plant_freight.depot_index(c.to).expect("validated plant");
            w.plant_freight.depots[d].stock[c.good] += c.amount;
        } else {
            w.local_freight
                .as_mut()
                .expect("campaign")
                .warehouse_mut(c.to.province)
                .expect("warehouse")
                .stock[c.good] += c.amount;
        }
    }
    if w.map != MapKind::Earth || !w.provincial_campaign() {
        return;
    }
    let player = w.player();
    for p in &w.provinces {
        for unit in 0..p.machine_tool_workshops {
            let terminal = Terminal {
                workshop: true,
                province: p.id,
                industry: Some(Industry(Good::MachineTools)),
                unit,
            };
            if w.plant_freight.depot_index(terminal).is_none()
                && w.plant_freight.depots.len() < 4096
            {
                w.plant_freight.depots.push(Depot {
                    requires_connection: false,
                    terminal,
                    stock: PerGood::splat(0),
                    last_batches: 0,
                    status: crate::Bottleneck::Idle,
                });
            }
        }
        if p.owner != player {
            continue;
        }
        for i in Industry::ALL {
            for unit in 0..p.industries[i.index()] {
                let terminal = Terminal {
                    workshop: false,
                    province: p.id,
                    industry: Some(i),
                    unit,
                };
                if w.plant_freight.depot_index(terminal).is_none()
                    && w.plant_freight.depots.len() < 4096
                {
                    w.plant_freight.depots.push(Depot {
                        requires_connection: false,
                        terminal,
                        stock: PerGood::splat(0),
                        last_batches: 0,
                        status: crate::Bottleneck::Idle,
                    });
                }
            }
        }
    }
    let keep: Vec<bool> = w
        .plant_freight
        .annexes
        .iter()
        .map(|(annex, _)| {
            PlantFreight::active(w, *annex)
                || w.provinces[annex.province.0 as usize]
                    .construction
                    .as_ref()
                    .is_some_and(|c| {
                        annex
                            .industry
                            .is_some_and(|i| c.build == crate::Build::Industry(i))
                    })
        })
        .collect();
    let mut keep = keep.into_iter();
    w.plant_freight
        .annexes
        .retain(|_| keep.next().unwrap_or(false));
    for d in &mut w.plant_freight.depots {
        d.last_batches = 0;
    }
}

/// Inputs a served, operating factory uses in a day at full speed.
pub fn daily_inputs(w: &World, terminal: Terminal) -> Inventory {
    let mut daily = PerGood::splat(0);
    if terminal.industry.is_some() {
        let p = &w.provinces[terminal.province.0 as usize];
        if !PlantFreight::active(w, terminal)
            || !w.plant_freight.served(w, terminal)
            || w.plant_freight.depot_index(terminal).is_some_and(|d| {
                w.plant_freight.depots[d].status == crate::Bottleneck::Unprofitable
            })
        {
            return daily;
        }
        let batches = terminal.batches(w.countries[p.owner.0 as usize].society.capacity_permille());
        for &(g, q) in terminal.recipe(w.map).expect("factory").inputs {
            daily[g] = q * batches;
        }
    }
    daily
}

/// Days a warehouse load takes to reach this factory over its drawn connections,
/// or the three-day local service where it has none.
fn delivery_days(w: &World, terminal: Terminal) -> u32 {
    let owner = w.provinces[terminal.province.0 as usize].owner;
    let hub = w.plant_freight.warehouse_terminal(w, terminal);
    w.plant_freight
        .find_path(terminal, hub, owner, false)
        .map_or(LOCAL_SERVICE_DAYS, |path| {
            path.iter()
                .map(|id| u32::from(w.plant_freight.routes[*id].days))
                .sum()
        })
}

/// Stock plus reserved deliveries a factory keeps. Goods on the rail cannot be
/// used, so a slow connection needs its transit on top of the days held on site.
pub fn target(w: &World, terminal: Terminal) -> Inventory {
    let mut needs = daily_inputs(w, terminal);
    if needs.iter().any(|q| *q > 0) {
        let days = BUFFER_DAYS + delivery_days(w, terminal);
        for q in needs.iter_mut() {
            *q = (*q * days).min(CAPACITY);
        }
    }
    needs
}

/// Supply and collection are standing orders, paid imports still settle in ordinary trade.
/// Existing access provides a three-day service; authored links take one day per leg.
/// Plant cargo in transit to each depot during one dispatch pass, by good and in
/// total. [`move_goods`] only appends cargo, so adding each new load keeps this
/// equal to [`PlantFreight::incoming`] and the cargo part of
/// [`PlantFreight::occupied`] without rescanning every shipment.
///
/// It also keeps, per province, what [`World::province_incoming`] would report
/// for its warehouse: trade shipments, local freight and plant cargo. Dispatch
/// adds only plant cargo, so the table stays equal to that scan.
struct InTransit {
    goods: Vec<PerGood<u32>>,
    total: Vec<u64>,
    warehouses: Vec<PerGood<u64>>,
}
impl InTransit {
    fn new(w: &World) -> Self {
        let f = &w.plant_freight;
        let mut out = Self {
            goods: vec![PerGood::splat(0); f.depots.len()],
            total: vec![0; f.depots.len()],
            warehouses: vec![PerGood::splat(0); w.provinces.len()],
        };
        for c in &f.cargo {
            if let Some(d) = f.depot_index(c.to) {
                out.add(d, c.good, c.amount);
            }
            if c.to.industry.is_none() {
                out.warehouses[c.to.province.0 as usize][c.good] += u64::from(c.amount);
            }
        }
        for s in &w.shipments {
            if let Some(to) = s.to_province {
                out.warehouses[to.0 as usize][s.good] += u64::from(s.amount);
            }
        }
        if let Some(local) = &w.local_freight {
            for c in local.cargo() {
                out.warehouses[c.to.0 as usize][c.good] += u64::from(c.quantity);
            }
        }
        out
    }
    fn add(&mut self, depot: usize, good: Good, amount: u32) {
        self.goods[depot][good] = self.goods[depot][good].saturating_add(amount);
        self.total[depot] += u64::from(amount);
    }
}

pub(crate) fn dispatch(w: &mut World) {
    let count = w.plant_freight.depots.len();
    if count == 0 {
        return;
    }
    let mut fallback_used = vec![0_u32; count];
    let mut transit = InTransit::new(w);
    for offset in 0..count {
        let index = (offset + w.day as usize) % count;
        let terminal = w.plant_freight.depots[index].terminal;
        let p = &w.provinces[terminal.province.0 as usize];
        if w.besieged(p.id) {
            continue;
        }
        let owner = p.owner;
        let hub = w.plant_freight.warehouse_terminal(w, terminal);
        let needs = target(w, terminal);
        // Visit goods in rotating order, sharing both directions' route capacity.
        for go in 0..crate::GOOD_COUNT {
            let good = Good::ALL[(go + w.day as usize) % crate::GOOD_COUNT];
            if needs[good] <= w.plant_freight.depots[index].stock[good] {
                continue;
            }
            let incoming = transit.goods[index][good];
            let need =
                needs[good].saturating_sub(w.plant_freight.depots[index].stock[good] + incoming);
            if need > 0 {
                let suppliers: Vec<_> = w
                    .plant_freight
                    .depots
                    .iter()
                    .filter(|d| {
                        d.terminal != terminal
                            && d.terminal.province == terminal.province
                            && d.terminal
                                .industry
                                .is_some_and(|i| i.recipe_on(w.map).output == good)
                            && d.stock[good] > 0
                    })
                    .map(|d| d.terminal)
                    .collect();
                for from in suppliers {
                    if w.plant_freight.path(from, terminal, owner).is_some() {
                        let left = needs[good].saturating_sub(
                            w.plant_freight.depots[index].stock[good] + transit.goods[index][good],
                        );
                        move_goods(
                            w,
                            from,
                            terminal,
                            good,
                            left,
                            index,
                            &mut fallback_used,
                            &mut transit,
                            owner,
                        );
                    }
                }
                // The transit allowance waits until output has been collected.
                let held = (daily_inputs(w, terminal)[good] * BUFFER_DAYS).min(CAPACITY);
                let left = held.saturating_sub(
                    w.plant_freight.depots[index].stock[good] + transit.goods[index][good],
                );
                move_goods(
                    w,
                    hub,
                    terminal,
                    good,
                    left,
                    index,
                    &mut fallback_used,
                    &mut transit,
                    owner,
                );
            }
        }
    }
    // Collect output only after every consumer has had a chance to order directly.
    for offset in 0..count {
        let index = (offset + w.day as usize) % count;
        let terminal = w.plant_freight.depots[index].terminal;
        let p = &w.provinces[terminal.province.0 as usize];
        if w.besieged(p.id) {
            continue;
        }
        let owner = p.owner;
        let hub = w.plant_freight.warehouse_terminal(w, terminal);
        let output = terminal.recipe(w.map).expect("plant").output;
        let active = PlantFreight::active(w, terminal);
        for good in Good::ALL {
            if good != output && active {
                continue;
            }
            let amount = w.plant_freight.depots[index].stock[good];
            if amount > 0 {
                move_goods(
                    w,
                    terminal,
                    hub,
                    good,
                    amount,
                    index,
                    &mut fallback_used,
                    &mut transit,
                    owner,
                );
            }
        }
    }
    // Spare capacity now tops each factory up to cover its delivery time.
    for offset in 0..count {
        let index = (offset + w.day as usize) % count;
        let terminal = w.plant_freight.depots[index].terminal;
        let p = &w.provinces[terminal.province.0 as usize];
        if w.besieged(p.id) {
            continue;
        }
        let owner = p.owner;
        let hub = w.plant_freight.warehouse_terminal(w, terminal);
        let needs = target(w, terminal);
        for go in 0..crate::GOOD_COUNT {
            let good = Good::ALL[(go + w.day as usize) % crate::GOOD_COUNT];
            // Stock alone covers the target: nothing can be short, so skip the
            // scan of every shipment in transit (the result would be zero).
            if needs[good] <= w.plant_freight.depots[index].stock[good] {
                continue;
            }
            let left = needs[good].saturating_sub(
                w.plant_freight.depots[index].stock[good] + transit.goods[index][good],
            );
            if left > 0 {
                move_goods(
                    w,
                    hub,
                    terminal,
                    good,
                    left,
                    index,
                    &mut fallback_used,
                    &mut transit,
                    owner,
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn move_goods(
    w: &mut World,
    from: Terminal,
    to: Terminal,
    good: Good,
    want: u32,
    index: usize,
    fallback_used: &mut [u32],
    transit: &mut InTransit,
    owner: CountryId,
) {
    if w.plant_freight.cargo.len() >= 32768 {
        return;
    }
    let path = w.plant_freight.path(from, to, owner);
    // Existing delivery remains until a physical path exists. A full physical
    // path must wait for capacity; it cannot bypass congestion through fallback.
    let attached = w.plant_freight.connected(from, to, owner);
    let (path, capacity, days) = if let Some(path) = path {
        let cap = path
            .iter()
            .map(|&id| {
                let r = &w.plant_freight.routes[id];
                r.mode.capacity() - r.used
            })
            .min()
            .unwrap_or(0);
        let days = path
            .iter()
            .map(|id| u64::from(w.plant_freight.routes[*id].days))
            .sum();
        (path, cap, days)
    } else if !attached
        && w.plant_freight
            .legacy_service(w, w.plant_freight.depots[index].terminal)
    {
        // Preserve a viable legacy service when upgrading a developed campaign.
        let terminal = w.plant_freight.depots[index].terminal;
        let r = terminal.recipe(w.map).expect("plant");
        let daily = terminal.batches(1300)
            * (r.output_amount + r.inputs.iter().map(|(_, q)| *q).sum::<u32>());
        (
            vec![],
            daily.max(64).saturating_sub(fallback_used[index]),
            3,
        )
    } else {
        return;
    };
    let source = if from.industry.is_some() {
        w.plant_freight.depots[w.plant_freight.depot_index(from).expect("plant")].stock[good]
    } else {
        w.province_stock(from.province)[good]
    };
    let to_depot = to
        .industry
        .map(|_| w.plant_freight.depot_index(to).expect("plant"));
    let (held, incoming, limit) = if let Some(d) = to_depot {
        (
            w.plant_freight.depots[d].stock[good],
            transit.goods[d][good],
            CAPACITY,
        )
    } else {
        let f = w.local_freight.as_ref().expect("campaign");
        let h = f.warehouse_at(to.province).expect("warehouse");
        (
            h.stock[good] + h.reserve[good],
            transit.warehouses[to.province.0 as usize][good].min(u64::from(u32::MAX)) as u32,
            h.room(),
        )
    };
    // Inputs and output share finite physical storage, including every reserved
    // incoming good. Old complex stores can drain an overfull inherited balance;
    // they cannot accept another load until back below the factory limit.
    let receiving_free = if let Some(d) = to_depot {
        let stored: u64 = w.plant_freight.depots[d]
            .stock
            .iter()
            .map(|q| u64::from(*q))
            .sum();
        u64::from(CAPACITY)
            .saturating_sub(stored + transit.total[d])
            .min(u64::from(u32::MAX)) as u32
    } else {
        u32::MAX
    };
    let amount = want
        .min(source)
        .min(capacity)
        .min(receiving_free)
        .min(limit.saturating_sub(held + incoming));
    if amount == 0 || w.day + days > 10_000_000 {
        return;
    }
    if from.industry.is_some() {
        let idx = w.plant_freight.depot_index(from).expect("plant");
        w.plant_freight.depots[idx].stock[good] -= amount;
    } else {
        w.local_freight
            .as_mut()
            .expect("campaign")
            .warehouse_mut(from.province)
            .expect("warehouse")
            .stock[good] -= amount;
    }
    for &id in &path {
        w.plant_freight.routes[id].used += amount;
    }
    if path.is_empty() {
        fallback_used[index] += amount;
    }
    if let Some(d) = to_depot {
        transit.add(d, good, amount);
    } else {
        transit.warehouses[to.province.0 as usize][good] += u64::from(amount);
    }
    w.plant_freight.cargo.push(Cargo {
        from,
        to,
        good,
        amount,
        departed: w.day,
        arrival: w.day + days,
        path,
    });
}

impl crate::Simulation {
    /// Author a paid road/rail edge between existing terminals. No capacity or stock
    /// is invented by endpoint registration. Native terrain validation is additional.
    pub fn build_plant_route(
        &mut self,
        actor: CountryId,
        a: Terminal,
        b: Terminal,
        mode: Mode,
        points: Vec<Point>,
    ) -> Result<Money, String> {
        let w = &self.world;
        let cost = PlantFreight::route_cost(mode, &points)?;
        let p = w
            .provinces
            .get(a.province.0 as usize)
            .ok_or("Unknown province")?;
        if !w.provincial_campaign()
            || w.map != MapKind::Earth
            || p.owner != actor
            || a.province != b.province
            || a == b
        {
            return Err("Connect two different terminals in an owned province".into());
        }
        if w.plant_freight.routes.len() >= 512 {
            return Err("Route limit reached".into());
        }
        for t in [a, b] {
            if (t.industry.is_none() && (t.unit >= p.ports.max(1) || t.workshop))
                || (t.industry.is_some()
                    && (!PlantFreight::active(w, t) || w.plant_freight.depot_index(t).is_none()))
            {
                return Err("Finish the plant and advance a day before connecting it".into());
            }
        }
        if w.plant_freight
            .routes
            .iter()
            .any(|r| (r.a == a && r.b == b || r.a == b && r.b == a) && r.mode == mode)
        {
            return Err("These terminals already have this connection".into());
        }
        for (terminal, point) in [(a, points[0]), (b, *points.last().expect("two points"))] {
            for r in &w.plant_freight.routes {
                for (t, p) in [(r.a, r.points[0]), (r.b, *r.points.last().expect("route"))] {
                    if terminal == t && point != p {
                        return Err("Connect to the existing terminal position".into());
                    }
                }
            }
        }
        PlantFreight::check_ground(p, &points)?;
        if w.countries[actor.0 as usize].treasury < cost {
            return Err("Treasury cannot afford this route".into());
        }
        let w = &mut self.world;
        let c = &mut w.countries[actor.0 as usize];
        c.treasury -= cost;
        c.industry_cash += cost;
        w.plant_freight.routes.push(Route {
            days: mode.days(&points),
            owner: actor,
            a,
            b,
            mode,
            points,
            used: 0,
        });
        Ok(cost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Simulation, persistence};
    const CAR: Industry = Industry(Good::Cars);
    fn fixture() -> World {
        let mut w = crate::small_world();
        w.map = MapKind::Earth;
        w.choose_nation(CountryId(0)).unwrap();
        for c in &mut w.countries {
            c.stock = PerGood::splat(0);
            c.trade_open = false;
        }
        w.countries[0].stock = PerGood::splat(100);
        w.countries[0].treasury = 100_000;
        w.countries[0].industry_cash = 100_000;
        for p in &mut w.provinces {
            p.industries.fill(0);
        }
        let p = &mut w.provinces[0];
        p.industries[CAR.index()] = 1;
        p.road_access = 1;
        p.energy = 1000;
        p.geometry = vec![crate::GeoPolygon {
            rings: vec![vec![[0, 0], [100_000, 0], [100_000, 100_000], [0, 100_000]]],
        }];
        crate::campaign_logistics::migrate_earth(&mut w).unwrap();
        prepare(&mut w);
        w
    }
    /// Fixture stock includes finished cars, which would count as an unsold pile.
    fn no_unsold_cars(w: &mut World) {
        w.local_freight
            .as_mut()
            .unwrap()
            .warehouse_mut(ProvinceId(0))
            .unwrap()
            .stock[Good::Cars] = 0;
    }
    fn terminals() -> (Terminal, Terminal, Vec<Point>) {
        (
            Terminal {
                workshop: false,
                unit: 0,
                province: ProvinceId(0),
                industry: None,
            },
            Terminal {
                workshop: false,
                unit: 0,
                province: ProvinceId(0),
                industry: Some(CAR),
            },
            vec![
                Point { x: 1000, z: -1000 },
                Point {
                    x: 10_000,
                    z: -10_000,
                },
            ],
        )
    }
    fn reconcile(w: &World, initial: PerGood<u64>, money: Money) {
        persistence::validate(w).unwrap();
        assert_eq!(w.total_money(), money);
        for g in Good::ALL {
            assert_eq!(
                initial[g] + w.ledger.produced[g],
                w.total_goods()[g]
                    + w.ledger.recipe_inputs[g]
                    + w.ledger.consumed[g]
                    + w.ledger.construction[g]
                    + w.ledger.spoiled[g],
                "{}",
                g.name()
            );
        }
    }
    #[test]
    fn route_contracts_need_cash_without_stockpiled_goods_and_reject_without_charging() {
        for mode in [Mode::Road, Mode::Rail] {
            let mut w = fixture();
            let (hub, plant, points) = terminals();
            let h = w
                .local_freight
                .as_mut()
                .unwrap()
                .warehouse_mut(hub.province)
                .unwrap();
            h.stock = PerGood::splat(0);
            h.reserve = PerGood::splat(0);
            let goods = w.total_goods();
            let money = w.total_money();
            let before = w.countries[0].clone();
            let mut sim = Simulation::new(w);
            let cost = sim
                .build_plant_route(CountryId(0), hub, plant, mode, points.clone())
                .unwrap();
            assert_eq!(sim.world.countries[0].treasury, before.treasury - cost);
            assert_eq!(
                sim.world.countries[0].industry_cash,
                before.industry_cash + cost
            );
            assert_eq!(sim.world.total_goods(), goods);
            assert_eq!(sim.world.total_money(), money);
            let mut w = fixture();
            w.countries[0].treasury = 0;
            let mut sim = Simulation::new(w);
            let before = sim.world.clone();
            assert!(
                sim.build_plant_route(CountryId(0), hub, plant, mode, points)
                    .unwrap_err()
                    .contains("Treasury")
            );
            assert_eq!(sim.world, before);
        }
    }

    #[test]
    fn a_stockpile_nobody_buys_stops_a_connected_factory() {
        let run = |held: u32| {
            let mut w = fixture();
            let r = w.plant_freight.depots[0].terminal.recipe(w.map).unwrap();
            for &(g, q) in r.inputs {
                w.plant_freight.depots[0].stock[g] = q * 4;
            }
            w.market.prices[Good::Cars] = Good::Cars.base_price() * 4;
            w.local_freight
                .as_mut()
                .unwrap()
                .warehouse_mut(ProvinceId(0))
                .unwrap()
                .stock[Good::Cars] = held;
            let mut sim = Simulation::new(w);
            sim.step();
            (
                sim.world.ledger.produced[Good::Cars],
                sim.world.plant_freight.depots[0].status,
            )
        };
        let (open, _) = run(0);
        assert!(open > 0, "an empty warehouse must still let the plant run");
        let (glut, status) = run(crate::STOCK_CAPACITY - 5);
        assert_eq!(glut, 0, "an unsold pile must stop further batches");
        assert_eq!(status, crate::Bottleneck::Demand);
    }

    #[test]
    fn every_port_reserves_the_shared_province_warehouse() {
        let mut w = fixture();
        w.provinces[0].ports = 2;
        w.provinces[0].coastal = true;
        let (_, plant, points) = terminals();
        w.plant_freight.depots[0].requires_connection = true;
        w.plant_freight.depots[0].status = crate::Bottleneck::Unprofitable;
        w.plant_freight.depots[0].stock[Good::Cars] = 5;
        w.local_freight
            .as_mut()
            .unwrap()
            .warehouse_mut(plant.province)
            .unwrap()
            .stock[Good::Cars] = crate::STOCK_CAPACITY - 5;
        let goods = w.total_goods();
        let money = w.total_money();
        let mut sim = Simulation::new(w);
        sim.build_plant_route(
            CountryId(0),
            PlantFreight::port(plant.province, 1),
            plant,
            Mode::Road,
            points,
        )
        .unwrap();
        dispatch(&mut sim.world);
        assert_eq!(sim.world.province_incoming(plant.province, Good::Cars), 5);
        let before = sim.world.clone();
        assert!(
            sim.dispatch_local(CountryId(0), ProvinceId(1), plant.province, Good::Cars, 1)
                .is_err()
        );
        assert_eq!(
            sim.world, before,
            "a second order cannot overbook shared port storage"
        );
        reconcile(&sim.world, goods, money);
    }
    #[test]
    fn separate_port_endpoints_deliver_independently_and_closed_ports_keep_contracted_cargo() {
        let mut w = fixture();
        w.provinces[0].ports = 2;
        w.provinces[0].coastal = true;
        let (_, plant, points) = terminals();
        let second = PlantFreight::port(plant.province, 1);
        let first = PlantFreight::hub(plant.province);
        w.plant_freight.depots[0].requires_connection = true;
        let goods = w.total_goods();
        let money = w.total_money();
        let mut sim = Simulation::new(w);
        sim.build_plant_route(CountryId(0), second, plant, Mode::Road, points.clone())
            .unwrap();
        assert!(sim.world.plant_freight.served(&sim.world, plant));
        assert!(
            !sim.world
                .plant_freight
                .connected(first, plant, CountryId(0))
        );
        dispatch(&mut sim.world);
        assert!(
            sim.world
                .plant_freight
                .cargo
                .iter()
                .any(|c| c.from == second && c.to == plant)
        );
        assert!(
            sim.world
                .plant_freight
                .cargo
                .iter()
                .all(|c| c.from != first && c.to != first)
        );
        reconcile(&sim.world, goods, money);
        let before = sim.world.clone();
        assert!(
            sim.build_plant_route(
                CountryId(0),
                PlantFreight::port(plant.province, 2),
                plant,
                Mode::Road,
                points
            )
            .is_err()
        );
        assert_eq!(sim.world, before);
        let mut restored = Simulation::new(
            serde_json::from_str(&serde_json::to_string(&sim.world).unwrap()).unwrap(),
        );
        for _ in 0..8 {
            sim.step();
            restored.step();
            assert_eq!(sim.world, restored.world);
            reconcile(&sim.world, goods, money);
        }
        sim.world.provinces[0].ports = 1;
        restored.world.provinces[0].ports = 1;
        for _ in 0..6 {
            sim.step();
            restored.step();
            assert_eq!(sim.world, restored.world);
            reconcile(&sim.world, goods, money);
        }
        assert!(!sim.world.plant_freight.served(&sim.world, plant));
        assert_eq!(
            sim.world.provinces[0].status[CAR.index()],
            crate::Bottleneck::Freight
        );
    }

    #[test]
    fn existing_stock_becomes_reserved_cargo_before_a_plant_can_use_it() {
        let mut w = fixture();
        let goods = w.total_goods();
        let money = w.total_money();
        let (hub, plant, _) = terminals();
        let before = w.province_stock(hub.province)[Good::Engines];
        dispatch(&mut w);
        assert_eq!(w.plant_freight.depots[0].stock[Good::Engines], 0);
        assert!(w.plant_freight.incoming(plant, Good::Engines) > 0);
        assert!(w.province_stock(hub.province)[Good::Engines] < before);
        assert_eq!(w.total_goods(), goods);
        reconcile(&w, goods, money);
        for day in 1..=3 {
            w.day = day;
            w.local_freight.as_mut().unwrap().step().unwrap();
            prepare(&mut w);
        }
        assert!(w.plant_freight.depots[0].stock[Good::Engines] > 0);
        reconcile(&w, goods, money);
    }
    #[test]
    fn paid_links_share_capacity_reserve_storage_and_survive_exact_continuation() {
        let mut w = fixture();
        w.provinces[0].industries[CAR.index()] = 8;
        // Inputs and output compete for the same road's daily capacity.
        w.plant_freight.depots[0].stock[Good::Cars] = 100;
        let goods = w.total_goods();
        let money = w.total_money();
        let mut sim = Simulation::new(w);
        let (hub, plant, points) = terminals();
        let before = sim.world.clone();
        assert!(
            sim.build_plant_route(CountryId(1), hub, plant, Mode::Road, points.clone())
                .is_err()
        );
        assert_eq!(sim.world, before);
        let cost = sim
            .build_plant_route(CountryId(0), hub, plant, Mode::Road, points.clone())
            .unwrap();
        assert_eq!(
            sim.world.countries[0].treasury,
            before.countries[0].treasury - cost
        );
        assert_eq!(
            sim.world.countries[0].industry_cash,
            before.countries[0].industry_cash + cost
        );
        dispatch(&mut sim.world);
        assert_eq!(
            sim.world.plant_freight.routes[0].used,
            Mode::Road.capacity()
        );
        assert!(sim.world.plant_freight.cargo.iter().all(
            |c| c.path == [0] && c.arrival == u64::from(sim.world.plant_freight.routes[0].days)
        ));
        reconcile(&sim.world, goods, money);
        // Small synthetic Earth fixture: the public decoder correctly requires
        // the full shipped province map. Exercise exact serde continuation here.
        let mut restored = Simulation::new(
            serde_json::from_str(&serde_json::to_string(&sim.world).unwrap()).unwrap(),
        );
        for _ in 0..15 {
            sim.step();
            restored.step();
            assert_eq!(sim.world, restored.world);
            reconcile(&sim.world, goods, money);
        }
        let invalid = vec![
            Point { x: 1000, z: -1000 },
            Point {
                x: 2_000_000,
                z: -10_000,
            },
        ];
        let before = sim.world.clone();
        assert!(
            sim.build_plant_route(CountryId(0), hub, plant, Mode::Rail, invalid)
                .is_err()
        );
        assert_eq!(sim.world, before);
    }
    #[test]
    fn all_goods_and_incoming_loads_share_the_factory_store() {
        let mut w = fixture();
        let (_, plant, _) = terminals();
        w.plant_freight.depots[0].stock[Good::CrudeOil] = CAPACITY - 1;
        let goods = w.total_goods();
        dispatch(&mut w);
        assert_eq!(w.plant_freight.occupied(plant), u64::from(CAPACITY));
        assert_eq!(
            w.plant_freight
                .cargo
                .iter()
                .filter(|c| c.to == plant)
                .map(|c| c.amount)
                .sum::<u32>(),
            1
        );
        assert_eq!(w.total_goods(), goods);
        w.plant_freight.validate(&w).unwrap();
    }

    #[test]
    fn inherited_complex_stock_and_route_stay_with_first_factory_without_a_grant() {
        let mut w = fixture();
        w.provinces[0].industries[CAR.index()] = 2;
        w.plant_freight.depots[0].stock[Good::Engines] = 47;
        let goods = w.total_goods();
        prepare(&mut w);
        let (_, first, _) = terminals();
        let second = Terminal { unit: 1, ..first };
        assert_eq!(
            w.plant_freight.depots[w.plant_freight.depot_index(first).unwrap()].stock
                [Good::Engines],
            47
        );
        assert_eq!(
            w.plant_freight.depots[w.plant_freight.depot_index(second).unwrap()].stock,
            PerGood::splat(0)
        );
        assert_eq!(w.total_goods(), goods);
        w.plant_freight.validate(&w).unwrap();
    }

    #[test]
    fn identical_factories_do_not_borrow_each_others_inputs_or_delivery_terminal() {
        let mut w = fixture();
        no_unsold_cars(&mut w);
        w.provinces[0].industries[CAR.index()] = 2;
        prepare(&mut w);
        let (_, first, _) = terminals();
        let second = Terminal { unit: 1, ..first };
        let a = w.plant_freight.depot_index(first).unwrap();
        let b = w.plant_freight.depot_index(second).unwrap();
        for &(g, q) in CAR.recipe_on(w.map).inputs {
            w.plant_freight.depots[a].stock[g] = q * 20;
        }
        let goods = w.total_goods();
        let money = w.total_money();
        let mut sim = Simulation::new(w);
        sim.step();
        assert!(sim.world.plant_freight.depots[a].last_batches > 0);
        assert_eq!(sim.world.plant_freight.depots[b].last_batches, 0);
        assert!(matches!(
            sim.world.plant_freight.depots[b].status,
            crate::Bottleneck::Input(_)
        ));
        assert!(sim.world.plant_freight.cargo.iter().any(|c| c.to == second));
        assert!(
            sim.world
                .plant_freight
                .cargo
                .iter()
                .any(|c| c.from == first && c.good == Good::Cars)
        );
        reconcile(&sim.world, goods, money);
        let mut restored = Simulation::new(
            serde_json::from_str(&serde_json::to_string(&sim.world).unwrap()).unwrap(),
        );
        for _ in 0..10 {
            sim.step();
            restored.step();
            assert_eq!(sim.world, restored.world);
            reconcile(&sim.world, goods, money);
        }
    }

    #[test]
    fn a_slow_connection_orders_its_transit_and_keeps_the_factory_at_full_speed() {
        let mut w = fixture();
        no_unsold_cars(&mut w);
        let (hub, plant, points) = terminals();
        let r = plant.recipe(w.map).unwrap();
        w.market.prices[Good::Cars] = Good::Cars.base_price() * 4;
        w.provinces[0].energy = 100_000;
        let h = w
            .local_freight
            .as_mut()
            .unwrap()
            .warehouse_mut(hub.province)
            .unwrap();
        for &(g, _) in r.inputs {
            h.stock[g] = CAPACITY;
        }
        w.plant_freight.routes.push(Route {
            days: 8,
            owner: CountryId(0),
            a: hub,
            b: plant,
            mode: Mode::Rail,
            points,
            used: 0,
        });
        let daily = daily_inputs(&w, plant);
        let needs = target(&w, plant);
        for &(g, _) in r.inputs {
            assert_eq!(needs[g], daily[g] * (BUFFER_DAYS + 8));
        }
        let full = plant.batches(w.countries[0].society.capacity_permille());
        let mut sim = Simulation::new(w);
        // Unsold cars eventually stop the plant, so look before that limit.
        for day in 0..21 {
            sim.step();
            if day >= 13 {
                assert_eq!(sim.world.plant_freight.depots[0].last_batches, full);
            }
        }
    }

    #[test]
    fn production_consumes_the_plant_store_and_waits_for_delivery() {
        let mut w = fixture();
        no_unsold_cars(&mut w);
        let goods = w.total_goods();
        let money = w.total_money();
        let mut sim = Simulation::new(w);
        for _ in 0..3 {
            sim.step();
            assert_eq!(sim.world.provinces[0].last_batches[CAR.index()], 0);
            reconcile(&sim.world, goods, money);
        }
        let mut ran = false;
        for _ in 0..7 {
            sim.step();
            ran |= sim.world.provinces[0].last_batches[CAR.index()] > 0;
            reconcile(&sim.world, goods, money);
        }
        assert!(
            ran,
            "the initial buffer can require several capacity-limited loads"
        );
        assert!(
            sim.world
                .plant_freight
                .cargo
                .iter()
                .any(|c| c.good == Good::Cars && c.from.industry == Some(CAR))
        );
        reconcile(&sim.world, goods, money);
    }
    #[test]
    fn plant_to_plant_delivery_requires_a_connected_path_and_keeps_real_stock() {
        let mut w = fixture();
        let engines = Industry(Good::Engines);
        w.provinces[0].industries[engines.index()] = 1;
        prepare(&mut w);
        let source = Terminal {
            workshop: false,
            unit: 0,
            province: ProvinceId(0),
            industry: Some(engines),
        };
        let (_, plant, points) = terminals();
        let source_index = w.plant_freight.index(source.province, engines).unwrap();
        w.plant_freight.depots[source_index].stock[Good::Engines] = 20;
        w.plant_freight.routes.push(Route {
            days: 1,
            owner: CountryId(0),
            a: source,
            b: plant,
            mode: Mode::Rail,
            points,
            used: 0,
        });
        let goods = w.total_goods();
        dispatch(&mut w);
        assert!(w.plant_freight.cargo.iter().any(|c| c.from == source
            && c.to == plant
            && c.good == Good::Engines
            && c.path == [0]));
        assert_eq!(w.total_goods(), goods);
        assert!(w.plant_freight.connected(source, plant, CountryId(0)));
        assert!(!w.plant_freight.connected(
            Terminal {
                workshop: false,
                unit: 0,
                province: ProvinceId(0),
                industry: None
            },
            plant,
            CountryId(0)
        ));
    }
}

#[cfg(test)]
mod annex_tests {
    use super::*;
    #[test]
    fn an_added_line_shares_its_buildings_connection() {
        let province = ProvinceId(0);
        let line = |unit| Terminal {
            workshop: false,
            unit,
            province,
            industry: Some(Industry(Good::Bread)),
        };
        let hub = PlantFreight::hub(province);
        let mut freight = PlantFreight::default();
        freight.routes.push(Route {
            days: 1,
            owner: CountryId(0),
            a: line(0),
            b: hub,
            mode: Mode::Road,
            points: Vec::new(),
            used: 0,
        });
        assert!(!freight.connected(line(1), hub, CountryId(0)));
        freight.annexes.push((line(1), line(0)));
        assert!(freight.connected(line(1), hub, CountryId(0)));
        assert!(!freight.connected(line(2), hub, CountryId(0)));
    }
}
