//! Derived visual clearance. Vegetation never creates timber, money or a second economy.
use crate::{
    construction::{Construction, Layout, RouteKind},
    ground::Land,
    runtime::Game,
};
use bevy::prelude::*;
use std::collections::BTreeMap;

const CELL: f32 = 0.5;
#[derive(Clone, Copy)]
enum Shape {
    Site(Vec2),
    Corridor(Vec2, Vec2),
}
#[derive(Resource, Default)]
pub struct Clearing {
    layout: Option<Layout>,
    owner: Option<statecraft_sim::CountryId>,
    scene: u64,
    shapes: Vec<Shape>,
    bins: BTreeMap<(i32, i32), Vec<usize>>,
    pub revision: u64,
}
impl Clearing {
    fn cell(p: Vec2) -> (i32, i32) {
        ((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32)
    }
    fn add(&mut self, shape: Shape) {
        let id = self.shapes.len();
        self.shapes.push(shape);
        let (a, b) = match shape {
            Shape::Site(at) => (at, at),
            Shape::Corridor(a, b) => (a, b),
        };
        let count = (a.distance(b) / 0.25).ceil().clamp(1., 256.) as usize;
        for step in 0..=count {
            let (x, y) = Self::cell(a.lerp(b, step as f32 / count as f32));
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let bin = self.bins.entry((x + dx, y + dy)).or_default();
                    if bin.last() != Some(&id) {
                        bin.push(id);
                    }
                }
            }
        }
    }
    pub fn contains(&self, at: Vec2) -> bool {
        self.bins.get(&Self::cell(at)).is_some_and(|ids| {
            ids.iter().any(|&id| match self.shapes[id] {
                Shape::Site(p) => p.distance_squared(at) < 0.40 * 0.40,
                Shape::Corridor(a, b) => {
                    let t = ((at - a).dot(b - a) / (b - a).length_squared().max(0.000001))
                        .clamp(0., 1.);
                    at.distance_squared(a.lerp(b, t)) < 0.19 * 0.19
                }
            })
        })
    }
}
pub fn update(
    game: Res<Game>,
    state: Res<Construction>,
    land: Res<Land>,
    mut clearing: ResMut<Clearing>,
) {
    let w = &game.sim.world;
    if clearing.owner == Some(w.player()) && clearing.layout.as_ref() == Some(&state.layout) {
        return;
    }
    clearing.shapes.clear();
    clearing.bins.clear();
    for f in state
        .layout
        .facilities
        .iter()
        .filter(|f| w.provinces[f.province.0 as usize].owner == w.player())
    {
        let at = f.point.ground(w);
        clearing.add(Shape::Site(at));
        if f.build == statecraft_sim::Build::Port
            && let Some((shore, _, _)) = crate::construction::port_quay(&land, at)
        {
            clearing.add(Shape::Site(shore));
            clearing.add(Shape::Corridor(at, shore));
        }
    }
    for r in state
        .layout
        .routes
        .iter()
        .filter(|r| r.actor == w.player() && r.kind != RouteKind::Power)
    {
        for pair in r.points.windows(2) {
            clearing.add(Shape::Corridor(pair[0].ground(w), pair[1].ground(w)));
        }
    }
    clearing.owner = Some(w.player());
    clearing.scene = game.scene_revision;
    clearing.layout = Some(state.layout.clone());
    clearing.revision += 1;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::construction::{Facility, Point, RoutePlan};
    use statecraft_sim::{Build, ProvinceId, Simulation};
    #[test]
    fn committed_and_loaded_layouts_clear_the_corridor_and_site_without_changing_the_world() {
        let w = statecraft_sim::earth_world();
        let owner = w.player();
        let land = Land::from_world(&w);
        let at = land.anchor(ProvinceId(0));
        let mut app = App::new();
        app.insert_resource(Game {
            sim: Simulation::new(w.clone()),
            selected: ProvinceId(0),
            province_picked: true,
            ground_country: owner,
            selected_deposit: None,
            detail: true,
            notice: String::new(),
            revision: 0,
            scene_revision: 0,
        })
        .insert_resource(land)
        .init_resource::<Clearing>()
        .init_resource::<Construction>()
        .add_systems(Update, update);
        app.update();
        assert!(!app.world().resource::<Clearing>().contains(at));
        let layout = Layout {
            next_id: 3,
            facilities: vec![Facility {
                id: 1,
                province: ProvinceId(0),
                build: Build::School,
                point: Point::from_ground(&w, at + Vec2::Y),
                rotation: 0,
                ready_day: 100,
            }],
            routes: vec![RoutePlan {
                id: 2,
                actor: owner,
                kind: RouteKind::Rail,
                points: vec![
                    Point::from_ground(&w, at - Vec2::X),
                    Point::from_ground(&w, at + Vec2::X),
                ],
            }],
        };
        // Loading a sidecar produces the same derived clearing as drawing it.
        let raw = serde_json::to_string(&layout).unwrap();
        app.world_mut().resource_mut::<Construction>().layout = serde_json::from_str(&raw).unwrap();
        app.update();
        let c = app.world().resource::<Clearing>();
        assert!(c.contains(at));
        assert!(c.contains(at + Vec2::Y));
        assert!(!c.contains(at + Vec2::new(0., 0.5)));
        let revision = c.revision;
        app.update();
        assert_eq!(app.world().resource::<Clearing>().revision, revision);
        assert_eq!(app.world().resource::<Game>().sim.world, w);
    }
}
