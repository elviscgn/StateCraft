//! One indicative vehicle per active connection, following a real saved cargo journey.
use crate::{
    ground::Land,
    kit::Kit,
    runtime::{Game, GameClock},
};
use bevy::prelude::*;
use statecraft_sim::{
    CountryId, World,
    plant_freight::{Cargo, Mode, Terminal},
};
use std::collections::BTreeMap;

#[derive(Component)]
pub struct Vehicle {
    slot: usize,
    rail: bool,
}
#[derive(PartialEq)]
pub struct AnimationKey {
    revision: u64,
    scene: u64,
    owner: CountryId,
    visible: bool,
    fraction: u64,
}
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Journey {
    from: Terminal,
    to: Terminal,
    departed: u64,
    path: Vec<usize>,
}
impl Journey {
    fn matches(&self, c: &Cargo) -> bool {
        self.from == c.from && self.to == c.to && self.departed == c.departed && self.path == c.path
    }
    fn of(c: &Cargo) -> Self {
        Self {
            from: c.from,
            to: c.to,
            departed: c.departed,
            path: c.path.clone(),
        }
    }
}
struct Leg<'a> {
    cargo: &'a Cargo,
    route: usize,
    progress: f32,
    from: Terminal,
}
fn representative_cargo<'a>(
    w: &'a World,
    owner: CountryId,
    fraction: f64,
    tracked: &mut BTreeMap<usize, Journey>,
) -> Vec<Leg<'a>> {
    let mut active = BTreeMap::<usize, Vec<Leg<'a>>>::new();
    for c in
        w.plant_freight.cargo.iter().filter(|c| {
            !c.path.is_empty() && w.provinces[c.from.province.0 as usize].owner == owner
        })
    {
        let mut age = w.day.saturating_sub(c.departed) as f64 + fraction;
        let mut leg = 0;
        let mut at = c.from;
        while leg + 1 < c.path.len() && age >= f64::from(w.plant_freight.routes[c.path[leg]].days) {
            let r = &w.plant_freight.routes[c.path[leg]];
            age -= f64::from(r.days);
            at = if r.a == at { r.b } else { r.a };
            leg += 1;
        }
        let id = c.path[leg];
        if active.len() >= 64 && !active.contains_key(&id) {
            continue;
        }
        active.entry(id).or_default().push(Leg {
            cargo: c,
            route: id,
            progress: (age / f64::from(w.plant_freight.routes[id].days)).clamp(0., 1.) as f32,
            from: at,
        });
    }
    tracked.retain(|id, _| active.contains_key(id));
    active
        .into_iter()
        .filter_map(|(id, candidates)| {
            // Keep following a particular journey to its arrival. Selecting the oldest
            // contract afresh each day made a steady pipeline appear motionless.
            let index = tracked
                .get(&id)
                .and_then(|j| candidates.iter().position(|l| j.matches(l.cargo)))
                .or_else(|| {
                    candidates
                        .iter()
                        .enumerate()
                        .max_by_key(|(_, l)| l.cargo.departed)
                        .map(|(i, _)| i)
                })?;
            let leg = candidates.into_iter().nth(index)?;
            tracked
                .entry(id)
                .and_modify(|j| {
                    if !j.matches(leg.cargo) {
                        *j = Journey::of(leg.cargo);
                    }
                })
                .or_insert_with(|| Journey::of(leg.cargo));
            Some(leg)
        })
        .collect()
}
pub fn setup(mut commands: Commands, kit: Res<Kit>) {
    for slot in 0..64 {
        for rail in [false, true] {
            commands
                .spawn((
                    Transform::from_scale(Vec3::splat(if rail { 0.04 } else { 0.026 })),
                    Visibility::Hidden,
                    Vehicle { slot, rail },
                ))
                .with_children(|root| {
                    kit.get(if rail {
                        "train/train-locomotive-b"
                    } else {
                        "car/truck"
                    })
                    .spawn(root, Transform::IDENTITY);
                    if rail {
                        kit.get("train/train-carriage-box")
                            .spawn(root, Transform::from_xyz(0., 0., -2.8));
                    }
                });
        }
    }
}
pub fn animate(
    game: Res<Game>,
    clock: Res<GameClock>,
    land: Res<Land>,
    mut vehicles: Query<(&Vehicle, &mut Transform, &mut Visibility)>,
    mut tracked: Local<BTreeMap<usize, Journey>>,
    mut last: Local<Option<AnimationKey>>,
) {
    let w = &game.sim.world;
    let visible = game.detail
        && game.ground_country == w.player()
        && land.viewed == Some(game.ground_country);
    let fraction = clock.accumulator.clamp(0., 0.999);
    let key = AnimationKey {
        revision: game.revision,
        scene: game.scene_revision,
        owner: game.ground_country,
        visible,
        fraction: fraction.to_bits(),
    };
    if last.as_ref() == Some(&key) && !land.is_changed() {
        return;
    }
    *last = Some(key);
    let cargo = if visible {
        representative_cargo(w, game.ground_country, fraction, &mut tracked)
    } else {
        tracked.clear();
        Vec::new()
    };
    for (vehicle, mut transform, mut visibility) in &mut vehicles {
        let leg = cargo
            .get(vehicle.slot)
            .filter(|leg| vehicle.rail == (w.plant_freight.routes[leg.route].mode == Mode::Rail));
        let Some(leg) = leg else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let route = &w.plant_freight.routes[leg.route];
        let mut points: Vec<_> = route
            .points
            .iter()
            .map(|p| land.project(Vec2::new(p.x as f32, p.z as f32) / 1_000_000.))
            .collect();
        if route.b == leg.from {
            points.reverse();
        }
        let total: f32 = points.windows(2).map(|p| p[0].distance(p[1])).sum();
        let mut distance = total * leg.progress;
        for (index, pair) in points.windows(2).enumerate() {
            let length = pair[0].distance(pair[1]);
            if distance > length && index + 2 < points.len() {
                distance -= length;
                continue;
            }
            let pos = pair[0].lerp(pair[1], (distance / length.max(0.00001)).clamp(0., 1.));
            let direction = pair[1] - pair[0];
            let mut next = *transform;
            next.translation = Vec3::new(
                pos.x,
                land.height(pos) + if vehicle.rail { 0.003 } else { 0.012 },
                pos.y,
            );
            next.rotation = Quat::from_rotation_y(direction.x.atan2(direction.y));
            transform.set_if_neq(next);
            visibility.set_if_neq(Visibility::Inherited);
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use statecraft_sim::{
        Good, Industry, ProvinceId,
        plant_freight::{PlantFreight, Point, Route},
    };
    #[test]
    fn a_connection_keeps_one_real_journey_moving_instead_of_a_wall_of_stationary_markers() {
        let mut w = statecraft_sim::small_world();
        let from = PlantFreight::hub(ProvinceId(0));
        let to = Terminal {
            province: ProvinceId(0),
            industry: Some(Industry::ToolWorks),
            workshop: false,
            unit: 0,
        };
        w.plant_freight.routes.push(Route {
            owner: w.player(),
            a: from,
            b: to,
            mode: Mode::Rail,
            days: 4,
            points: vec![Point { x: 0, z: 0 }, Point { x: 1000, z: 0 }],
            used: 0,
        });
        let contract = |day| Cargo {
            from,
            to,
            good: Good::Steel,
            amount: 1,
            departed: day,
            arrival: day + 4,
            path: vec![0],
        };
        w.day = 2;
        w.plant_freight.cargo = vec![contract(0), contract(1)];
        let mut tracked = BTreeMap::new();
        let first = representative_cargo(&w, w.player(), 0., &mut tracked);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].cargo.departed, 1);
        let progress = first[0].progress;
        w.day = 3;
        w.plant_freight.cargo.push(contract(2));
        let next = representative_cargo(&w, w.player(), 0., &mut tracked);
        assert_eq!(next.len(), 1);
        assert_eq!(next[0].cargo.departed, 1);
        assert!(next[0].progress > progress);
        let paused = next[0].progress;
        assert_eq!(
            representative_cargo(&w, w.player(), 0., &mut tracked)[0].progress,
            paused
        );
        w.day = 5;
        w.plant_freight.cargo.retain(|c| c.arrival > 5);
        w.plant_freight.cargo.push(contract(5));
        let arrived = representative_cargo(&w, w.player(), 0., &mut tracked);
        assert_eq!(arrived[0].cargo.departed, 5);
        assert_eq!(arrived[0].progress, 0.);
    }
}
