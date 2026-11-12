//! Bounded, offline Earth presentation. Province ownership remains in the simulation.
use crate::{camera::Rig, runtime::Game};
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::PrimitiveTopology};
use statecraft_sim::{MapKind, ProvinceId, World, natural::ResourceType};
use std::collections::BTreeMap;
#[derive(Component)]
pub struct EarthPatch(pub usize);
#[derive(Component)]
pub struct EarthBorders;
/// Dashed sea lanes and port nodes: sized for world scale, hidden when zoomed in close.
#[derive(Component)]
pub struct SeaLanes;
#[derive(Component)]
pub struct EarthSelection;
#[derive(Component)]
pub struct EarthMarker(pub usize);
/// World-only geological markers, one visual instance per wrapped map copy.
#[derive(Component)]
pub struct EarthResource(pub usize);

/// Coloured resource markers correspond to geographically fixed deposit sites.
/// Presentation grouping for the Resources map. Each commodity belongs to exactly
/// one family, so no mineral falls back to a shared, misleading colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResourceFamily {
    Energy,
    IronSteel,
    BaseMetals,
    Battery,
    Precious,
    Industrial,
}
impl ResourceFamily {
    pub const ALL: [Self; 6] = [
        Self::Energy,
        Self::IronSteel,
        Self::BaseMetals,
        Self::Battery,
        Self::Precious,
        Self::Industrial,
    ];
    pub fn of(kind: ResourceType) -> Self {
        use ResourceType as R;
        match kind {
            R::Coal | R::CrudeOil | R::NaturalGas | R::Uranium | R::Thorium => Self::Energy,
            R::IronOre | R::Manganese | R::Vanadium | R::Titanium | R::Chromium | R::Tungsten => {
                Self::IronSteel
            }
            R::Copper | R::Lead | R::Zinc | R::Nickel | R::Cobalt | R::Tin => Self::BaseMetals,
            R::Lithium | R::Graphite | R::RareEarths | R::Niobium | R::Tantalum => Self::Battery,
            R::Gold | R::Silver | R::Gemstones | R::Platinum => Self::Precious,
            R::Bauxite
            | R::Phosphate
            | R::Silica
            | R::Magnesium
            | R::Zirconium
            | R::Fluorspar
            | R::Potash => Self::Industrial,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Energy => "Energy",
            Self::IronSteel => "Iron & steel",
            Self::BaseMetals => "Base metals",
            Self::Battery => "Battery",
            Self::Precious => "Precious",
            Self::Industrial => "Industrial",
        }
    }
    pub fn color(self) -> Color {
        match self {
            Self::Energy => Color::srgb_u8(214, 72, 64),
            Self::IronSteel => Color::srgb_u8(232, 140, 50),
            Self::BaseMetals => Color::srgb_u8(38, 172, 158),
            Self::Battery => Color::srgb_u8(84, 126, 232),
            Self::Precious => Color::srgb_u8(240, 202, 62),
            Self::Industrial => Color::srgb_u8(186, 140, 222),
        }
    }
}
pub fn resource_color(kind: ResourceType) -> Color {
    ResourceFamily::of(kind).color()
}
/// A deposit's mineral, with the ore it is worked as when it has no item of
/// its own: "Gold, mined as copper".
pub fn mined_label(kind: ResourceType) -> String {
    if kind.borrowed() {
        format!(
            "{}, mined as {}",
            resource_name(kind),
            resource_name(kind.mined_as()).to_lowercase()
        )
    } else {
        resource_name(kind).to_string()
    }
}
pub fn resource_name(kind: ResourceType) -> &'static str {
    match kind {
        ResourceType::IronOre => "Iron ore",
        ResourceType::Copper => "Copper",
        ResourceType::Coal => "Coal",
        ResourceType::CrudeOil => "Crude oil",
        ResourceType::NaturalGas => "Natural gas",
        ResourceType::Bauxite => "Bauxite",
        ResourceType::Lithium => "Lithium",
        ResourceType::Nickel => "Nickel",
        ResourceType::Cobalt => "Cobalt",
        ResourceType::RareEarths => "Rare earths",
        ResourceType::Uranium => "Uranium",
        ResourceType::Phosphate => "Phosphate",
        ResourceType::Silica => "Silica",
        ResourceType::Graphite => "Graphite",
        ResourceType::Gold => "Gold",
        ResourceType::Platinum => "Platinum metals",
        ResourceType::Chromium => "Chromium",
        ResourceType::Tantalum => "Tantalum",
        ResourceType::Tin => "Tin",
        ResourceType::Tungsten => "Tungsten",
        ResourceType::Zirconium => "Zirconium",
        ResourceType::Fluorspar => "Fluorspar",
        ResourceType::Potash => "Potash",
        ResourceType::Manganese => "Manganese",
        ResourceType::Magnesium => "Magnesium",
        ResourceType::Lead => "Lead",
        ResourceType::Silver => "Silver",
        ResourceType::Zinc => "Zinc",
        ResourceType::Niobium => "Niobium",
        ResourceType::Thorium => "Thorium",
        ResourceType::Titanium => "Titanium",
        ResourceType::Vanadium => "Vanadium",
        ResourceType::Gemstones => "Gemstones",
    }
}

/// Add up the visible deposits for each commodity within a province. We exclude
/// undiscovered occurrences so a map does not reveal hidden information.
pub fn province_resource_totals(world: &World, province: ProvinceId) -> Vec<(ResourceType, u64)> {
    resource_totals(world, |id| id == province)
}
/// Mapped reserves summed over every province the country currently owns.
pub fn country_resource_totals(
    world: &World,
    country: statecraft_sim::CountryId,
) -> Vec<(ResourceType, u64)> {
    resource_totals(world, |id| world.provinces[id.0 as usize].owner == country)
}
fn resource_totals(
    world: &World,
    include: impl Fn(ProvinceId) -> bool,
) -> Vec<(ResourceType, u64)> {
    let mut totals: Vec<(ResourceType, u64)> = Vec::new();
    for deposit in world.deposits.iter().filter(|d| {
        include(d.province)
            && d.quantity > 0
            && d.discovery != statecraft_sim::natural::DiscoveryState::Undiscovered
    }) {
        if let Some((_, amount)) = totals
            .iter_mut()
            .find(|(kind, _)| *kind == deposit.resource_type)
        {
            *amount = amount.saturating_add(deposit.quantity);
        } else {
            totals.push((deposit.resource_type, deposit.quantity));
        }
    }
    totals.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then(resource_name(a.0).cmp(resource_name(b.0)))
    });
    totals
}

/// Convert physical deposit locations to a *thematic* province coverage map.
/// Strength is relative to the richest province for the same commodity, so
/// differently measured resources (oil, gold, copper, etc.) are not compared
/// as though their raw tonnages had a common strategic value.
pub fn resource_coverage(
    world: &World,
    filter: Option<ResourceFamily>,
) -> Vec<Option<(ResourceType, f32)>> {
    // One pass over the catalogue: per-province commodity totals and per-commodity maxima.
    let mut grouped: Vec<Vec<(ResourceType, u64)>> = vec![Vec::new(); world.provinces.len()];
    for d in world.deposits.iter().filter(|d| {
        d.quantity > 0 && d.discovery != statecraft_sim::natural::DiscoveryState::Undiscovered
    }) {
        let totals = &mut grouped[d.province.0 as usize];
        match totals.iter_mut().find(|(k, _)| *k == d.resource_type) {
            Some((_, amount)) => *amount = amount.saturating_add(d.quantity),
            None => totals.push((d.resource_type, d.quantity)),
        }
    }
    let mut maxima: Vec<(ResourceType, u64)> = Vec::new();
    for deposits in &grouped {
        for (kind, amount) in deposits {
            if let Some((_, highest)) = maxima.iter_mut().find(|(k, _)| k == kind) {
                *highest = (*highest).max(*amount);
            } else {
                maxima.push((*kind, *amount));
            }
        }
    }
    grouped
        .iter()
        .map(|deposits| {
            let mut strongest: Option<(ResourceType, f32, u64)> = None;
            for (kind, amount) in deposits {
                if filter.is_some_and(|f| f != ResourceFamily::of(*kind)) {
                    continue;
                }
                let max = maxima
                    .iter()
                    .find(|(k, _)| k == kind)
                    .map_or(1, |(_, n)| *n);
                let strength = (*amount as f64 / max.max(1) as f64) as f32;
                if strongest.is_none_or(|(k, score, total)| {
                    strength > score
                        || (strength == score && (*amount, *kind as u8) > (total, k as u8))
                }) {
                    strongest = Some((*kind, strength, *amount));
                }
            }
            strongest.map(|(kind, strength, _)| (kind, strength))
        })
        .collect()
}

fn resource_province_color(coverage: Option<(ResourceType, f32)>) -> Color {
    // Opaque, flat cartographic fills: the mineral map must not show aerial
    // imagery or relief through the province colours.
    let neutral = Color::srgb_u8(79, 85, 90).to_srgba();
    match coverage {
        None => Color::srgb(neutral.red, neutral.green, neutral.blue),
        Some((kind, relative)) => {
            let source = resource_color(kind).to_srgba();
            // Retain the mineral's hue at every reserve size. Richer provinces
            // receive a stronger shade relative to this same mineral elsewhere.
            let intensity = 0.48 + 0.52 * relative.clamp(0., 1.).sqrt();
            Color::srgb(
                neutral.red * (1. - intensity) + source.red * intensity,
                neutral.green * (1. - intensity) + source.green * intensity,
                neutral.blue * (1. - intensity) + source.blue * intensity,
            )
        }
    }
}

/// Find the closest visible marker under a World-map click. The site is selected
/// using a screen-relative hit radius, independent of the currently led nation.
pub fn pick_resource(
    world: &World,
    hit: Vec2,
    view_height: f32,
    filter: Option<ResourceFamily>,
) -> Option<usize> {
    world
        .deposits
        .iter()
        .enumerate()
        .filter(|(_, d)| {
            d.quantity > 0
                && d.discovery != statecraft_sim::natural::DiscoveryState::Undiscovered
                && filter.is_none_or(|f| f == ResourceFamily::of(d.resource_type))
        })
        .filter_map(|(index, deposit)| {
            let mut q = geo(deposit.position);
            q.x = crate::camera::nearest_copy(q.x, hit.x);
            let dist = q.distance(hit);
            (dist <= (view_height * 0.015).max(0.005)).then_some((index, dist))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
        .map(|(index, _)| index)
}
#[derive(Resource)]
pub struct WorldSurface {
    material: Handle<StandardMaterial>,
    texture: Handle<Image>,
}
#[derive(Resource, Default)]
pub struct EarthCache {
    owners: Vec<u16>,
    marker_positions: Vec<Option<Vec3>>,
    mode: i32,
    border_bucket: i32,
    selected: u16,
    detail: bool,
    revision: u64,
    paints: Vec<Handle<StandardMaterial>>,
    /// Resources mode requires one tint per province, unlike national Political paint.
    resource_paints: Vec<Handle<StandardMaterial>>,
    resource_filter: Option<ResourceFamily>,
    resource_day: Option<u64>,
    border_job: Option<bevy::tasks::Task<Mesh>>,
    border_request: Option<(i32, bool, u64)>,
    border_ready: Option<(i32, bool, u64)>,
    /// Zoom bucket, scene, selected country and picked province of the outline.
    selection_ready: Option<(i32, u64, u16, Option<u16>)>,
}
/// Tint applied to the textured base map and to the regional detail alike.
pub const TEXTURE_TINT: Color = Color::srgb(0.55, 0.52, 0.45);
pub fn enabled(w: &World) -> bool {
    w.map == MapKind::Earth
}
pub fn geo(p: [i32; 2]) -> Vec2 {
    Vec2::new(p[0] as f32 / 4_000_000., -p[1] as f32 / 4_000_000.)
}
pub fn point(p: Vec2) -> [i32; 2] {
    [
        (p.x * 4_000_000.).round() as i32,
        (-p.y * 4_000_000.).round() as i32,
    ]
}
pub fn height(p: Vec2) -> f32 {
    let lon = p.x as f64 * 4.;
    let lat = -p.y as f64 * 4.;
    let mut metres = statecraft_sim::terrain::metres(lon, lat);
    if statecraft_sim::terrain::regional_xy(lon, lat).is_some() {
        let t = ((lon - 36.).min(41. - lon).min(lat + 9.).min(-3. - lat) / 0.25).clamp(0., 1.);
        let t = t * t * (3. - 2. * t);
        metres = metres * t + statecraft_sim::terrain::global_metres(lon, lat) * (1. - t);
    }
    metres.max(0.) as f32 * 0.000035
}

fn mesh(points: Vec<[f32; 3]>, colors: Option<Vec<[f32; 4]>>) -> Mesh {
    let mut lookup = std::collections::HashMap::new();
    let mut vertices = Vec::new();
    let mut palette = Vec::new();
    let mut indices = Vec::with_capacity(points.len());
    for (i, p) in points.into_iter().enumerate() {
        let c = colors.as_ref().map(|v| v[i]);
        let key = (p.map(f32::to_bits), c.map(|c| c.map(f32::to_bits)));
        let index = *lookup.entry(key).or_insert_with(|| {
            let index = vertices.len() as u32;
            vertices.push(p);
            if let Some(c) = c {
                palette.push(c);
            }
            index
        });
        indices.push(index);
    }
    let n = vertices.len();
    let uv: Vec<_> = vertices
        .iter()
        .map(|p| [(p[0] + 45.) / 90., (p[2] + 22.5) / 45.])
        .collect();
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vertices)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; n])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(bevy::mesh::Indices::U32(indices));
    if colors.is_some() {
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, palette);
    }
    m
}
fn at(p: Vec2, lift: f32) -> [f32; 3] {
    [p.x, lift, p.y]
}
fn subdivide(out: &mut Vec<[f32; 3]>, t: [Vec2; 3], depth: u8) {
    if depth > 0
        && t[0]
            .distance(t[1])
            .max(t[1].distance(t[2]))
            .max(t[2].distance(t[0]))
            > 0.24
    {
        let a = (t[0] + t[1]) * 0.5;
        let b = (t[1] + t[2]) * 0.5;
        let c = (t[2] + t[0]) * 0.5;
        for q in [[t[0], a, c], [a, t[1], b], [c, b, t[2]], [a, b, c]] {
            subdivide(out, q, depth - 1);
        }
    } else {
        let mut t = t;
        if (t[1] - t[0]).perp_dot(t[2] - t[0]) > 0. {
            t.swap(1, 2);
        }
        out.extend(t.map(|p| at(p, 0.03)));
    }
}
fn province_mesh(p: &statecraft_sim::Province) -> Mesh {
    let mut vertices = Vec::new();
    if statecraft_sim::coastline::covers(p) {
        crate::coast::cells(|id, q| {
            if id == p.id {
                for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
                    subdivide(&mut vertices, t, 0);
                }
            }
        });
    } else {
        for polygon in &p.geometry {
            let mut coords = Vec::new();
            let mut points = Vec::new();
            let mut holes = Vec::new();
            for (i, ring) in polygon.rings.iter().enumerate() {
                if i > 0 {
                    holes.push(points.len());
                }
                for q in ring {
                    let v = geo(*q);
                    coords.extend([v.x as f64, v.y as f64]);
                    points.push(v);
                }
            }
            for tri in earcutr::earcut(&coords, &holes, 2)
                .expect("valid imported polygon")
                .chunks_exact(3)
            {
                subdivide(
                    &mut vertices,
                    [points[tri[0]], points[tri[1]], points[tri[2]]],
                    6,
                );
            }
        }
    }
    let colors = vertices
        .iter()
        .map(|v| {
            let grain = ((v[0] * 113.7 + v[2] * 97.3).sin() * 437.3).fract().abs() * 0.035;
            Color::srgb(0.94 + grain, 0.94 + grain, 0.92 + grain)
                .to_linear()
                .to_f32_array()
        })
        .collect();
    mesh(vertices, Some(colors))
}
fn ribbon(
    v: &mut Vec<[f32; 3]>,
    c: &mut Vec<[f32; 4]>,
    a: Vec2,
    b: Vec2,
    width: f32,
    color: [f32; 4],
) {
    let side = Vec2::new(-(b - a).y, (b - a).x).normalize_or_zero() * width;
    for p in [a - side, a + side, b + side, a - side, b + side, b - side] {
        v.push(at(p, 0.05));
        c.push(color);
    }
}
fn border_bucket(distance: f32) -> i32 {
    // Four small steps per doubling keep screen widths approximately constant without
    // rebuilding the whole border mesh on every frame of an eased zoom.
    (distance.clamp(0.125, 90.).log2() * 4.).round() as i32
}
fn border_scale(distance: f32) -> f32 {
    2_f32.powf(border_bucket(distance) as f32 / 4.) / 35.5
}
/// A single continuous alpha ramp, rather than nested opaque-looking coastal bands.
fn feathered_ribbon(
    v: &mut Vec<[f32; 3]>,
    c: &mut Vec<[f32; 4]>,
    a: Vec2,
    b: Vec2,
    width: f32,
    color: [f32; 4],
) {
    let side = (b - a).perp().normalize_or_zero() * width;
    for sign in [-1., 1.] {
        for (p, alpha) in [
            (a, color[3]),
            (b, color[3]),
            (b + side * sign, 0.),
            (a, color[3]),
            (b + side * sign, 0.),
            (a + side * sign, 0.),
        ] {
            v.push(at(p, 0.05));
            c.push([color[0], color[1], color[2], alpha]);
        }
    }
}
#[allow(clippy::too_many_arguments)]
/// Country borders: a warm halo under a bright double line; provinces: pale and fine.
fn style_border(
    v: &mut Vec<[f32; 3]>,
    c: &mut Vec<[f32; 4]>,
    a: Vec2,
    b: Vec2,
    national: bool,
    coast: bool,
    tint: [u8; 3],
    scale: f32,
) {
    if coast {
        // A soft country-coloured rim on the sea edge, as on a printed political map.
        let t = tint.map(|v| f32::from(v) / 255. * 0.8 + 0.12);
        let color = Color::srgba(t[0], t[1], t[2], 0.55)
            .to_linear()
            .to_f32_array();
        feathered_ribbon(v, c, a, b, 0.14 * scale, color);
        ribbon(v, c, a, b, 0.008 * scale, [1., 0.96, 0.84, 0.38]);
    } else if national {
        // Each border glows in its owner's colour around a bright cream core.
        let t = tint.map(|v| f32::from(v) / 255. * 0.7 + 0.2);
        let glow = Color::srgba(t[0], t[1], t[2], 0.5)
            .to_linear()
            .to_f32_array();
        feathered_ribbon(v, c, a, b, 0.24 * scale, glow);
        ribbon(v, c, a, b, 0.07 * scale, [1., 0.93, 0.7, 0.35]);
        ribbon(v, c, a, b, 0.04 * scale, [1., 0.97, 0.84, 1.]);
    } else {
        ribbon(v, c, a, b, 0.0036 * scale, [0.95, 0.92, 0.82, 0.38]);
    }
}
/// Dashed lanes for the simulation's trade routes, bowed gently so they read as sea lanes.
fn trade_lanes(w: &World) -> Mesh {
    let mut v = Vec::new();
    let mut c = Vec::new();
    // Coastal vertices per country: edges owned by exactly one province face open water.
    let mut seen: BTreeMap<([i32; 2], [i32; 2]), (u16, u8)> = BTreeMap::new();
    for p in &w.provinces {
        for poly in &p.geometry {
            for ring in &poly.rings {
                for (a, b) in ring
                    .iter()
                    .zip(ring.iter().cycle().skip(1))
                    .take(ring.len())
                {
                    let key = if a < b { (*a, *b) } else { (*b, *a) };
                    let e = seen.entry(key).or_insert((p.owner.0, 0));
                    e.1 += 1;
                }
            }
        }
    }
    let mut coast: Vec<Vec<Vec2>> = vec![Vec::new(); w.countries.len()];
    for ((a, _), (owner, count)) in &seen {
        if *count == 1 {
            coast[*owner as usize].push(geo(*a));
        }
    }
    // The port of `from` facing `toward`: its coastal vertex closest to that point.
    let port = |from: u16, toward: Vec2| {
        coast[from as usize]
            .iter()
            .copied()
            .min_by(|p, q| p.distance(toward).total_cmp(&q.distance(toward)))
    };
    let mut ports: Vec<Vec2> = Vec::new();
    for route in w.routes.iter().filter(|r| r.enabled) {
        let (Some(la), Some(lb)) = (country_label(w, route.a.0), country_label(w, route.b.0))
        else {
            continue;
        };
        let (Some(a), Some(b)) = (port(route.a.0, lb), port(route.b.0, la)) else {
            continue;
        };
        for at in [a, b] {
            if ports.iter().all(|p| p.distance(at) > 0.6) {
                ports.push(at);
            }
        }
        let dir = b - a;
        let length = dir.length();
        if !(0.5..=60.).contains(&length) {
            continue;
        }
        let normal = Vec2::new(-dir.y, dir.x).normalize_or_zero();
        let bow = length * 0.14;
        let point = |t: f32| a.lerp(b, t) + normal * (4. * t * (1. - t)) * bow;
        let dashes = (length / 1.0).ceil().max(3.) as usize;
        for i in 0..dashes {
            let (t0, t1) = (i as f32 / dashes as f32, (i as f32 + 0.55) / dashes as f32);
            // Sea lanes only: skip dashes whose middle lies on land.
            let mid = point((t0 + t1) * 0.5);
            if statecraft_sim::terrain::global_metres(f64::from(mid.x) * 4., -f64::from(mid.y) * 4.)
                > 15.
            {
                continue;
            }
            ribbon(
                &mut v,
                &mut c,
                point(t0),
                point(t1),
                0.075,
                [0.28, 0.50, 0.92, 0.95],
            );
        }
    }
    // Port markers: solid gold nodes with a dark rim, like Victoria's lane junctions.
    for at in &ports {
        for (radius, color) in [
            (0.27, [0.10, 0.12, 0.2, 0.95]),
            (0.21, [0.96, 0.78, 0.30, 1.]),
            (0.11, [1.0, 0.92, 0.6, 1.]),
        ] {
            for k in 0..12 {
                let (a0, a1) = (
                    k as f32 / 12. * std::f32::consts::TAU,
                    (k + 1) as f32 / 12. * std::f32::consts::TAU,
                );
                let centre = *at;
                for p in [
                    centre,
                    centre + Vec2::new(a0.cos(), a0.sin()) * radius,
                    centre + Vec2::new(a1.cos(), a1.sin()) * radius,
                ] {
                    v.push([p.x, 0.06, p.y]);
                    c.push(color);
                }
            }
        }
    }
    mesh(v, Some(c))
}
fn borders(w: &World, _regional: bool, scale: f32) -> Mesh {
    let mut edges: BTreeMap<([i32; 2], [i32; 2]), Vec<u16>> = BTreeMap::new();
    for p in &w.provinces {
        if statecraft_sim::coastline::covers(p) {
            continue;
        }
        for poly in &p.geometry {
            for ring in &poly.rings {
                for (a, b) in ring
                    .iter()
                    .zip(ring.iter().cycle().skip(1))
                    .take(ring.len())
                {
                    let key = if a < b { (*a, *b) } else { (*b, *a) };
                    edges.entry(key).or_default().push(p.owner.0);
                }
            }
        }
    }
    let mut v = Vec::new();
    let mut c = Vec::new();
    for ((a, b), owners) in edges {
        let coast = owners.len() == 1;
        let national = !coast && owners.iter().any(|o| *o != owners[0]);
        if !national && !coast {
            continue;
        }
        let a = geo(a);
        let b = geo(b);
        let count = (a.distance(b) / 0.08).ceil().max(1.) as usize;
        for i in 0..count {
            let (p, q) = (
                a.lerp(b, i as f32 / count as f32),
                a.lerp(b, (i + 1) as f32 / count as f32),
            );
            let tint = w.countries[owners[0] as usize].color;
            style_border(&mut v, &mut c, p, q, national, coast, tint, scale);
        }
    }
    crate::coast::edges(|a, b, left, right| {
        let coast = left.is_none() || right.is_none();
        let national = match (left, right) {
            (Some(a), Some(b)) => {
                w.provinces[a.0 as usize].owner != w.provinces[b.0 as usize].owner
            }
            _ => false,
        };
        if national || coast {
            let owner = left
                .or(right)
                .map_or(0, |p| w.provinces[p.0 as usize].owner.0);
            let tint = w.countries[owner as usize].color;
            style_border(&mut v, &mut c, a, b, national, coast, tint, scale);
        }
    });
    mesh(v, Some(c))
}
fn selection(w: &World, selected: usize, picked: bool, scale: f32) -> Mesh {
    let mut v = Vec::new();
    let mut c = Vec::new();
    let owner = w.provinces[selected].owner;
    let mut boundary = BTreeMap::new();
    for province in w.provinces.iter().filter(|p| p.owner == owner) {
        if statecraft_sim::coastline::covers(province) {
            continue;
        }
        for poly in &province.geometry {
            for ring in &poly.rings {
                for (a, b) in ring
                    .iter()
                    .zip(ring.iter().cycle().skip(1))
                    .take(ring.len())
                {
                    let edge = if a < b { (*a, *b) } else { (*b, *a) };
                    *boundary.entry(edge).or_insert(0usize) += 1;
                }
            }
        }
    }
    for ((a, b), count) in boundary {
        if count == 1 {
            ribbon(
                &mut v,
                &mut c,
                geo(a),
                geo(b),
                0.024 * scale,
                [1., 0.78, 0.24, 1.],
            );
        }
    }
    crate::coast::edges(|a, b, left, right| {
        if left.is_some_and(|p| w.provinces[p.0 as usize].owner == owner)
            != right.is_some_and(|p| w.provinces[p.0 as usize].owner == owner)
        {
            ribbon(&mut v, &mut c, a, b, 0.012 * scale, [0.95, 0.77, 0.34, 1.]);
        }
    });
    if picked && statecraft_sim::coastline::covers(&w.provinces[selected]) {
        crate::coast::edges(|a, b, left, right| {
            if (left == Some(w.provinces[selected].id)) != (right == Some(w.provinces[selected].id))
            {
                ribbon(&mut v, &mut c, a, b, 0.016 * scale, [1., 1., 1., 1.]);
            }
        });
    } else if picked {
        // A picked province is drawn inside the national outline in white.
        for ring in w.provinces[selected].geometry.iter().flat_map(|p| &p.rings) {
            for (a, b) in ring
                .iter()
                .zip(ring.iter().cycle().skip(1))
                .take(ring.len())
            {
                ribbon(
                    &mut v,
                    &mut c,
                    geo(*a),
                    geo(*b),
                    0.016 * scale,
                    [1., 1., 1., 1.],
                );
            }
        }
    }
    mesh(v, Some(c))
}
pub fn spawn(
    root: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    w: &World,
    texture: Handle<Image>,
) {
    let natural = materials.add(StandardMaterial {
        base_color_texture: Some(texture.clone()),
        unlit: true,
        perceptual_roughness: 1.,
        ..default()
    });
    root.commands().insert_resource(WorldSurface {
        material: natural.clone(),
        texture,
    });
    // Small tiles supply ordinary frustum culling; no detailed global entities.
    // The map is drawn three times (west, centre, east of the date line) as a purely
    // presentational repeat. Mesh handles are shared and every simulation id appears once.
    let mut tiles = Vec::new();
    for z in 0..12 {
        for x in 0..24 {
            let mut v = Vec::new();
            for j in 0..30 {
                for i in 0..30 {
                    let p = Vec2::new(
                        -45. + x as f32 * 3.75 + i as f32 * 0.125,
                        -22.5 + z as f32 * 3.75 + j as f32 * 0.125,
                    );
                    for q in [
                        Vec2::ZERO,
                        Vec2::ONE,
                        Vec2::X,
                        Vec2::ZERO,
                        Vec2::Y,
                        Vec2::ONE,
                    ] {
                        v.push(at(p + q * 0.125, 0.));
                    }
                }
            }
            tiles.push(meshes.add(mesh(v, None)));
        }
    }
    let fills: Vec<_> = w
        .countries
        .iter()
        .map(|_| {
            materials.add(StandardMaterial {
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                ..default()
            })
        })
        .collect();
    let province_meshes: Vec<_> = w
        .provinces
        .iter()
        .map(|p| meshes.add(province_mesh(p)))
        .collect();
    let border_mesh = meshes.add(borders(w, false, 1.));
    let selection_mesh = meshes.add(selection(w, 0, false, 1.));
    let line = materials.add(StandardMaterial {
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    let lanes = meshes.add(trade_lanes(w));
    let lane_material = materials.add(StandardMaterial {
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    let disc = meshes.add(Cylinder::new(0.06, 0.015));
    let resource_disc = meshes.add(Cylinder::new(0.095, 0.028));
    // Markers share one material per family; thousands of sites need no unique materials.
    let resource_materials: Vec<_> = ResourceFamily::ALL
        .iter()
        .map(|family| {
            materials.add(StandardMaterial {
                base_color: family.color(),
                unlit: true,
                ..default()
            })
        })
        .collect();
    let marker_material = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(221, 166, 63),
        unlit: true,
        ..default()
    });
    for copy in [-1., 0., 1.] {
        root.spawn((
            Transform::from_xyz(copy * crate::camera::WORLD_WIDTH, 0., 0.),
            Visibility::default(),
        ))
        .with_children(|root| {
            for tile in &tiles {
                root.spawn((Mesh3d(tile.clone()), MeshMaterial3d(natural.clone())));
            }
            crate::settlements::spawn(root, meshes, materials);
            for (i, p) in w.provinces.iter().enumerate() {
                root.spawn((
                    Mesh3d(province_meshes[i].clone()),
                    MeshMaterial3d(fills[p.owner.0 as usize].clone()),
                    EarthPatch(i),
                ));
            }
            root.spawn((
                Mesh3d(border_mesh.clone()),
                MeshMaterial3d(line.clone()),
                EarthBorders,
            ));
            root.spawn((
                Mesh3d(selection_mesh.clone()),
                MeshMaterial3d(line.clone()),
                EarthSelection,
            ));
            root.spawn((
                Mesh3d(lanes.clone()),
                MeshMaterial3d(lane_material.clone()),
                SeaLanes,
            ));
            for (index, deposit) in w.deposits.iter().enumerate() {
                let point = geo(deposit.position);
                root.spawn((
                    Mesh3d(resource_disc.clone()),
                    MeshMaterial3d(
                        resource_materials[ResourceFamily::of(deposit.resource_type) as usize]
                            .clone(),
                    ),
                    Transform::from_xyz(point.x, height(point) + 0.19, point.y),
                    Visibility::Hidden,
                    EarthResource(index),
                ));
            }
            for country in &w.countries {
                if let Some(p) = w.provinces.iter().find(|p| p.owner == country.id) {
                    let pt = Vec2::new(p.center[0] as f32 / 100., p.center[1] as f32 / 100.);
                    root.spawn((
                        Mesh3d(disc.clone()),
                        MeshMaterial3d(marker_material.clone()),
                        Transform::from_xyz(pt.x, height(pt) + 0.09, pt.y),
                        EarthMarker(country.id.0 as usize),
                    ));
                }
            }
        });
    }
    info!(
        countries = w.countries.len(),
        provinces = w.provinces.len(),
        "Offline Earth map prepared"
    );
}
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update(
    options: Option<Res<crate::runtime::Options>>,
    game: Res<Game>,
    rig: Res<Rig>,
    style: Res<crate::landscape::MapStyle>,
    surface: Option<Res<WorldSurface>>,
    mut cache: ResMut<EarthCache>,
    // Both queries write Visibility. Their filters must prove disjointness to Bevy.
    mut patches: Query<
        (
            &EarthPatch,
            &mut MeshMaterial3d<StandardMaterial>,
            &mut Visibility,
        ),
        Without<EarthMarker>,
    >,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut edges: Query<&mut Mesh3d, With<EarthBorders>>,
    mut selected_edges: Query<&mut Mesh3d, (With<EarthSelection>, Without<EarthBorders>)>,
    mut markers: Query<
        (&EarthMarker, &mut Transform, &mut Visibility),
        (Without<EarthPatch>, Without<EarthResource>),
    >,
    mut resources: Query<
        (&EarthResource, &mut Transform, &mut Visibility),
        (Without<EarthPatch>, Without<EarthMarker>, Without<SeaLanes>),
    >,
    mut lanes: Query<
        &mut Visibility,
        (
            With<SeaLanes>,
            Without<EarthMarker>,
            Without<EarthPatch>,
            Without<EarthResource>,
        ),
    >,
) {
    if !enabled(&game.sim.world) {
        return;
    }
    let w = &game.sim.world;
    for mut v in &mut lanes {
        v.set_if_neq(if rig.shown > 11. && style.mode == 4 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    if let Some(surface) = surface
        && let Some(mut material) = materials.get_mut(&surface.material)
    {
        material.base_color_texture = if matches!(style.mode, 4 | 5) {
            None
        } else {
            Some(surface.texture.clone())
        };
        material.base_color = match style.mode {
            // Trade and Resources use a plain ocean so the map reads as a map,
            // not a geographic photograph. Other map styles are unchanged.
            4 => Color::srgb_u8(24, 62, 98),
            5 => Color::srgb_u8(33, 58, 76),
            _ => TEXTURE_TINT,
        };
    }
    let blend = match style.mode {
        4 => 1.,
        5 => 0.08,
        // Political: a translucent country colour over the painted terrain.
        1 => 0.6,
        2 => 0.02,
        _ => ((rig.distance - 10.) / 100.).clamp(0.08, 0.55),
    };
    let mode = (blend * 30.).round() as i32
        + if rig.distance < 3. {
            300
        } else if rig.distance < 12. {
            200
        } else if rig.distance < 25. {
            100
        } else {
            0
        };
    let border_bucket = border_bucket(rig.shown);
    let border_changed = cache.border_bucket != border_bucket;
    let changed = cache.owners.len() != w.provinces.len()
        || cache
            .owners
            .iter()
            .zip(&w.provinces)
            .any(|(o, p)| *o != p.owner.0);
    if changed || cache.revision != game.scene_revision {
        cache.border_job = None;
        cache.border_request = None;
        cache.border_ready = None;
        cache.selection_ready = None;
        cache.marker_positions = vec![None; w.countries.len()];
        for province in &w.provinces {
            cache.marker_positions[province.owner.0 as usize].get_or_insert_with(|| {
                let pt = Vec2::new(
                    province.center[0] as f32 / 100.,
                    province.center[1] as f32 / 100.,
                );
                Vec3::new(pt.x, height(pt) + 0.09, pt.y)
            });
        }
    }
    if cache.paints.len() != w.countries.len() {
        cache.paints = w
            .countries
            .iter()
            .map(|_| {
                materials.add(StandardMaterial {
                    unlit: true,
                    alpha_mode: AlphaMode::Blend,
                    ..default()
                })
            })
            .collect();
    }
    let new_resource_paints = cache.resource_paints.len() != w.provinces.len();
    if new_resource_paints {
        cache.resource_paints = w
            .provinces
            .iter()
            .map(|_| {
                materials.add(StandardMaterial {
                    unlit: true,
                    // Resource mode is a plain political-style thematic map.
                    // An opaque province surface must hide the raster below.
                    alpha_mode: AlphaMode::Opaque,
                    ..default()
                })
            })
            .collect();
    }
    // Only rescore the atlas when the filter or simulated day changes.
    // All three horizontally wrapped map copies reuse the same province material.
    let resource_changed = style.mode == 5
        && (new_resource_paints
            || cache.resource_filter != style.resource_filter
            || cache.resource_day != Some(w.day));
    if resource_changed {
        let coverage = resource_coverage(w, style.resource_filter);
        for (index, site) in coverage.into_iter().enumerate() {
            if let Some(mut material) = materials.get_mut(&cache.resource_paints[index]) {
                material.base_color = resource_province_color(site);
            }
        }
        cache.resource_filter = style.resource_filter;
        cache.resource_day = Some(w.day);
    }
    if changed
        || border_changed
        || cache.mode != mode
        || cache.selected != game.inspected_country().0
        || cache.detail != game.detail
        || cache.revision != game.scene_revision
        || resource_changed
    {
        let selected = w.provinces[game.selected.0 as usize].owner;
        for c in &w.countries {
            if let Some(mut m) = materials.get_mut(&cache.paints[c.id.0 as usize]) {
                let a = blend + if c.id == selected { 0.10 } else { 0. };
                let rgb = c.color;
                let color = if style.mode == 1 {
                    let ch = [
                        f32::from(rgb[0]) / 255.,
                        f32::from(rgb[1]) / 255.,
                        f32::from(rgb[2]) / 255.,
                    ];
                    let lum = ch[0] * 0.3 + ch[1] * 0.59 + ch[2] * 0.11;
                    let v: [f32; 3] =
                        std::array::from_fn(|i| (lum + (ch[i] - lum) * 1.7).clamp(0., 1.));
                    let boost = if c.id == selected { 0.08 } else { 0. };
                    Color::srgba(v[0], v[1], v[2], 0.8 + boost)
                } else if style.mode == 4 {
                    // Bold, slightly saturated country colour, as on a printed political map.
                    let c = [
                        f32::from(rgb[0]) / 255.,
                        f32::from(rgb[1]) / 255.,
                        f32::from(rgb[2]) / 255.,
                    ];
                    let lum = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
                    let v: [f32; 3] = std::array::from_fn(|i| {
                        ((lum + (c[i] - lum) * 1.45) * 0.92 + 0.02).clamp(0., 1.)
                    });
                    Color::srgb(v[0], v[1], v[2])
                } else {
                    Color::srgba_u8(rgb[0], rgb[1], rgb[2], (a.min(0.82) * 255.) as u8)
                };
                if m.base_color != color {
                    m.base_color = color;
                }
            }
        }
        for (patch, mut material, mut visibility) in &mut patches {
            visibility.set_if_neq(Visibility::Inherited);
            let handle = if style.mode == 5 {
                &cache.resource_paints[patch.0]
            } else {
                &cache.paints[w.provinces[patch.0].owner.0 as usize]
            };
            if material.0 != *handle {
                material.0 = handle.clone();
            }
        }
        cache.owners = w.provinces.iter().map(|p| p.owner.0).collect();
        cache.mode = mode;
        cache.border_bucket = border_bucket;
        cache.selected = game.inspected_country().0;
        cache.detail = game.detail;
        cache.revision = game.scene_revision;
    }
    // Rebuilding coast topology used to block the input/render frame at each
    // zoom bucket. Keep the last mesh while one bounded worker prepares its replacement.
    use bevy::tasks::{AsyncComputeTaskPool, block_on, poll_once};
    if let Some(task) = cache.border_job.as_mut()
        && let Some(border) = block_on(poll_once(task))
    {
        let handle = meshes.add(border);
        for mut edge in &mut edges {
            *edge = Mesh3d(handle.clone());
        }
        cache.border_ready = cache.border_request.take();
        cache.border_job = None;
    }
    // Selecting only redraws the small selection outline, never the world borders.
    let outline = (
        border_bucket,
        game.scene_revision,
        game.inspected_country().0,
        game.province_picked.then_some(game.selected.0),
    );
    if cache.selection_ready != Some(outline) {
        let handle = meshes.add(selection(
            w,
            game.selected.0 as usize,
            game.province_picked,
            border_scale(rig.shown),
        ));
        for mut edge in &mut selected_edges {
            *edge = Mesh3d(handle.clone());
        }
        cache.selection_ready = Some(outline);
    }
    let wanted = (border_bucket, rig.distance < 25., game.scene_revision);
    if cache.border_ready != Some(wanted) && cache.border_job.is_none() {
        let distance = rig.shown;
        let regional = wanted.1;
        if options.as_ref().is_none_or(|options| options.still()) {
            let handle = meshes.add(borders(w, regional, border_scale(distance)));
            for mut edge in &mut edges {
                *edge = Mesh3d(handle.clone());
            }
            cache.border_ready = Some(wanted);
        } else {
            // Borders depend only on geometry and ownership, not on the full world state.
            let snapshot = w.clone();
            cache.border_request = Some(wanted);
            cache.border_job = Some(
                AsyncComputeTaskPool::get()
                    .spawn(async move { borders(&snapshot, regional, border_scale(distance)) }),
            );
        }
    }
    for (site, mut transform, mut visibility) in &mut resources {
        let deposit = &w.deposits[site.0];
        let selected = game.selected_deposit == Some(site.0);
        let scale = (rig.shown * 0.08).clamp(0.04, 6.0) * if selected { 1.6 } else { 1.0 };
        let wanted = Vec3::new(scale, 1.0, scale);
        if transform.scale != wanted {
            transform.scale = wanted;
        }
        let show = !game.detail
            && style.mode == 5
            && deposit.quantity > 0
            // The tint is the overview; markers list the picked province's sites.
            && ((game.province_picked && deposit.province == game.selected && rig.shown < 9.)
                || selected)
            && style
                .resource_filter
                .is_none_or(|family| family == ResourceFamily::of(deposit.resource_type));
        visibility.set_if_neq(if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    for (marker, mut t, mut v) in &mut markers {
        let position = cache.marker_positions[marker.0];
        if let Some(position) = position
            && t.translation != position
        {
            t.translation = position;
        }
        let scale = (rig.distance * 0.06).clamp(0.2, 6.);
        if t.scale != Vec3::new(scale, 1., scale) {
            t.scale = Vec3::new(scale, 1., scale);
        }
        let visible = if position.is_none()
            || game.detail
            || style.mode == 5
            || (marker.0 != w.player().0 as usize
                && marker.0 != w.provinces[game.selected.0 as usize].owner.0 as usize)
        {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        if *v != visible {
            *v = visible;
        }
    }
}
pub fn pick(w: &World, p: Vec2) -> Option<ProvinceId> {
    if crate::region::contains(p) {
        return crate::coast::pick(p);
    }
    let p = point(p);
    w.provinces
        .iter()
        .find(|r| r.geometry.iter().any(|g| g.contains(p)))
        .map(|p| p.id)
}
pub fn country_label(w: &World, c: u16) -> Option<Vec2> {
    let country = w.countries.get(c as usize)?;
    let index = statecraft_sim::earth_catalog()
        .countries
        .iter()
        .position(|n| n.name == country.name)?;
    let p = statecraft_sim::earth_catalog().countries[index].label;
    Some(Vec2::new(p[0] as f32 * 0.25, -p[1] as f32 * 0.25))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn world_outlines_keep_a_consistent_screen_width_through_zoom_thresholds() {
        for distance in [0.25, 1., 2.99, 3.01, 8., 11.99, 12.01, 25., 35.5, 60.] {
            // Orthographic pixels per map unit are inversely proportional to distance.
            let relative_width = border_scale(distance) / distance * 35.5;
            assert!(
                (0.91..1.10).contains(&relative_width),
                "distance={distance}"
            );
        }
        for threshold in [3., 12.] {
            let before = border_scale(threshold - 0.001);
            let after = border_scale(threshold + 0.001);
            assert!(after / before < 1.20);
        }
    }

    #[test]
    fn coastal_halo_fades_to_transparent_at_both_outer_edges() {
        let (mut positions, mut colors) = (Vec::new(), Vec::new());
        feathered_ribbon(
            &mut positions,
            &mut colors,
            Vec2::ZERO,
            Vec2::X,
            0.2,
            [0.2, 0.3, 0.4, 0.55],
        );
        assert_eq!(positions.len(), 12);
        for (p, c) in positions.iter().zip(&colors) {
            assert_eq!(c[3], if p[2] == 0. { 0.55 } else { 0. });
        }
    }
    #[test]
    fn resources_are_pickable_in_the_world_and_respect_filters() {
        let w = statecraft_sim::earth_world();
        let copper = w
            .deposits
            .iter()
            .position(|d| d.resource_type == ResourceType::Copper)
            .expect("Congo and other copper districts");
        let at = geo(w.deposits[copper].position);
        let found = pick_resource(&w, at, 0.6, Some(ResourceFamily::BaseMetals)).unwrap();
        assert_eq!(w.deposits[found].resource_type, ResourceType::Copper);
        assert_eq!(
            pick_resource(&w, at, 0.6, Some(ResourceFamily::Energy)),
            None
        );
        let owner = w.provinces[w.deposits[found].province.0 as usize].owner;
        assert_ne!(owner, w.player());
    }
    #[test]
    fn resources_use_flat_opaque_province_colours() {
        for tint in [
            resource_province_color(None),
            resource_province_color(Some((ResourceType::IronOre, 0.0))),
            resource_province_color(Some((ResourceType::Copper, 0.35))),
            resource_province_color(Some((ResourceType::CrudeOil, 1.0))),
        ] {
            assert_eq!(
                tint.to_srgba().alpha,
                1.0,
                "the plain Resources map must fully hide terrain imagery"
            );
        }
        assert_ne!(
            resource_province_color(None),
            resource_province_color(Some((ResourceType::Copper, 1.0))),
        );
        assert_ne!(
            resource_province_color(Some((ResourceType::Copper, 0.1))),
            resource_province_color(Some((ResourceType::Copper, 1.0))),
        );
    }

    #[test]
    fn provinces_are_coloured_from_actual_sites_not_fictional_national_bonuses() {
        let mut w = statecraft_sim::earth_world();
        let copper_site = w
            .deposits
            .iter()
            .find(|d| d.resource_type == ResourceType::Copper)
            .expect("global atlas includes copper");
        let province = copper_site.province;
        let base = ResourceFamily::BaseMetals;
        let copper = resource_coverage(&w, Some(base));
        let iron = resource_coverage(&w, Some(ResourceFamily::IronSteel));
        assert_eq!(copper.len(), w.provinces.len());
        assert_eq!(
            copper[province.0 as usize].map(|(kind, _)| ResourceFamily::of(kind)),
            Some(base)
        );
        assert!(copper[province.0 as usize].unwrap().1 > 0.);
        assert!(copper.iter().flatten().all(|(kind, strength)| {
            ResourceFamily::of(*kind) == base && *strength > 0. && *strength <= 1.
        }));
        for p in &w.provinces {
            if !w.deposits.iter().any(|d| {
                d.province == p.id
                    && ResourceFamily::of(d.resource_type) == ResourceFamily::IronSteel
                    && d.quantity > 0
            }) {
                assert!(
                    iron[p.id.0 as usize].is_none(),
                    "iron placeholder cannot colour a province"
                );
            }
        }
        let old_owner = w.provinces[province.0 as usize].owner;
        let new_owner = if old_owner.0 == 0 {
            statecraft_sim::CountryId(1)
        } else {
            statecraft_sim::CountryId(0)
        };
        w.assign_owner(province, new_owner).unwrap();
        assert_eq!(resource_coverage(&w, Some(base)), copper);
    }

    #[test]
    fn resource_mode_assigns_individual_province_materials_and_repaints_on_filter() {
        let world = statecraft_sim::earth_world();
        let copper_province = world
            .deposits
            .iter()
            .find(|d| d.resource_type == ResourceType::Copper)
            .unwrap()
            .province;
        let mut app = App::new();
        app.insert_resource(Game {
            sim: statecraft_sim::Simulation::new(world),
            selected: copper_province,
            province_picked: false,
            ground_country: statecraft_sim::CountryId(0),
            selected_deposit: None,
            detail: false,
            notice: String::new(),
            revision: 0,
            scene_revision: 0,
        })
        .insert_resource(Rig::default())
        .init_resource::<crate::landscape::MapStyle>()
        .init_resource::<EarthCache>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_systems(Update, update);
        let patch = app
            .world_mut()
            .spawn((
                EarthPatch(copper_province.0 as usize),
                MeshMaterial3d::<StandardMaterial>::default(),
                Visibility::Hidden,
            ))
            .id();
        app.world_mut()
            .resource_mut::<crate::landscape::MapStyle>()
            .mode = 5;
        app.world_mut()
            .resource_mut::<crate::landscape::MapStyle>()
            .resource_filter = Some(ResourceFamily::BaseMetals);
        app.update();
        let coloured_handle = app
            .world()
            .get::<MeshMaterial3d<StandardMaterial>>(patch)
            .unwrap()
            .0
            .clone();
        let copper_color = app
            .world()
            .resource::<Assets<StandardMaterial>>()
            .get(&coloured_handle)
            .unwrap()
            .base_color;
        assert_eq!(
            app.world().resource::<EarthCache>().resource_paints.len(),
            app.world().resource::<Game>().sim.world.provinces.len(),
        );
        assert_ne!(copper_color, resource_province_color(None));

        app.world_mut()
            .resource_mut::<crate::landscape::MapStyle>()
            .resource_filter = Some(ResourceFamily::Energy);
        app.update();
        let new_handle = app
            .world()
            .get::<MeshMaterial3d<StandardMaterial>>(patch)
            .unwrap()
            .0
            .clone();
        assert_eq!(
            coloured_handle, new_handle,
            "filter should recolour cached material"
        );
        let uranium_coverage = resource_coverage(
            &app.world().resource::<Game>().sim.world,
            Some(ResourceFamily::Energy),
        );
        let filtered_color = app
            .world()
            .resource::<Assets<StandardMaterial>>()
            .get(&new_handle)
            .unwrap()
            .base_color;
        assert_eq!(
            filtered_color,
            resource_province_color(uranium_coverage[copper_province.0 as usize]),
        );

        app.world_mut()
            .resource_mut::<crate::landscape::MapStyle>()
            .mode = 1;
        app.update();
        let political_handle = app
            .world()
            .get::<MeshMaterial3d<StandardMaterial>>(patch)
            .unwrap()
            .0
            .clone();
        assert_ne!(
            political_handle, coloured_handle,
            "political palette must be preserved"
        );
    }
    #[test]
    fn resources_persist_in_wilderness_and_do_not_modify_the_economy() {
        let world = statecraft_sim::earth_world();
        let deposits = world.deposits.clone();
        let goods = world.total_goods();
        let player = world.player();
        assert!(deposits.len() >= 72);
        assert_eq!(world.total_goods(), goods);
        assert_eq!(world.player(), player);
        let saved = statecraft_sim::persistence::decode(
            &statecraft_sim::persistence::encode(&world).unwrap(),
        )
        .unwrap();
        assert_eq!(saved.deposits, deposits);
    }
    #[test]
    fn territory_and_marker_visibility_queries_run_together() {
        let world = statecraft_sim::earth_world();
        let rig = Rig::for_world(&world);
        let mut app = App::new();
        app.insert_resource(Game {
            sim: statecraft_sim::Simulation::new(world),
            selected: ProvinceId(0),
            province_picked: false,
            ground_country: statecraft_sim::CountryId(0),
            selected_deposit: None,
            detail: false,
            notice: String::new(),
            revision: 0,
            scene_revision: 0,
        })
        .insert_resource(rig)
        .init_resource::<crate::landscape::MapStyle>()
        .init_resource::<EarthCache>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_systems(Update, update);
        let patch = app
            .world_mut()
            .spawn((
                EarthPatch(0),
                MeshMaterial3d::<StandardMaterial>::default(),
                Visibility::Hidden,
            ))
            .id();
        let marker = app
            .world_mut()
            .spawn((EarthMarker(0), Transform::default(), Visibility::Hidden))
            .id();
        let resource = app
            .world_mut()
            .spawn((EarthResource(0), Transform::default(), Visibility::Hidden))
            .id();
        // Initializing and executing the real system catches Bevy B0001 conflicts.
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(patch),
            Some(&Visibility::Inherited)
        );
        assert_eq!(
            app.world().get::<Visibility>(marker),
            Some(&Visibility::Inherited)
        );
        assert_eq!(
            app.world().get::<Visibility>(resource),
            Some(&Visibility::Hidden)
        );
        app.world_mut()
            .resource_mut::<crate::landscape::MapStyle>()
            .mode = 5;
        app.update();
        // Markers belong to a picked province; a country selection shows only the tint.
        assert_eq!(
            app.world().get::<Visibility>(resource),
            Some(&Visibility::Hidden)
        );
        {
            let mut game = app.world_mut().resource_mut::<Game>();
            game.selected = game.sim.world.deposits[0].province;
            game.province_picked = true;
        }
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(resource),
            Some(&Visibility::Inherited)
        );
        app.world_mut().resource_mut::<Game>().detail = true;
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(marker),
            Some(&Visibility::Hidden)
        );
        assert_eq!(
            app.world().get::<Visibility>(resource),
            Some(&Visibility::Hidden)
        );
    }
    #[test]
    fn island_fill_stays_inside_the_detailed_coast_instead_of_coarse_triangles() {
        let w = statecraft_sim::earth_world();
        let m = province_mesh(&w.provinces[0]);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(vertices)) =
            m.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        assert!(vertices.len() > 1000);
        let indices: Vec<_> = m.indices().expect("indexed triangles").iter().collect();
        for indices in indices.chunks_exact(3) {
            let tri = [
                vertices[indices[0]],
                vertices[indices[1]],
                vertices[indices[2]],
            ];
            let mid = Vec2::new(
                (tri[0][0] + tri[1][0] + tri[2][0]) / 3.,
                (tri[0][2] + tri[1][2] + tri[2][2]) / 3.,
            );
            assert_eq!(crate::coast::pick(mid), Some(ProvinceId(0)));
        }
    }

    #[test]
    fn real_elevation_and_projection_are_consistent() {
        assert!(height(Vec2::new(86.9 * 0.25, -28. * 0.25)) > 0.1);
        assert_eq!(height(Vec2::new(-30. * 0.25, 0.)), 0.);
        let p = [39_280_000, -6_050_000];
        let q = point(geo(p));
        assert!((p[0] - q[0]).abs() < 16 && (p[1] - q[1]).abs() < 16);
        let w = statecraft_sim::earth_world();
        assert_eq!(pick(&w, geo(p)), Some(ProvinceId(0)));
        let m = province_mesh(&w.provinces[0]);
        assert!(m.count_vertices() > 6);
    }
}
