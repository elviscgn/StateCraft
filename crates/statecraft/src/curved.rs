//! Curved country names laid along each country's own shape, as on a printed map.
//!
//! Each large country gets a quadratic curve fitted to its outline (principal axis plus the
//! sideways drift of its cross-sections). The name is placed letter by letter along that
//! curve in screen space, sized to the country's apparent length. Small or far countries
//! fall back to the straight label. Presentation only.
use crate::{
    camera::{Rig, WorldCamera, nearest_copy},
    navigation::Navigation,
    runtime::{Game, Options},
    ui::{MapFonts, serif},
};
use bevy::{prelude::*, window::PrimaryWindow};

/// The straight name text of a world label, hidden while its curved version shows.
#[derive(Component)]
pub struct StraightName(pub u16);
#[derive(Component)]
pub struct Letter {
    country: u16,
    index: usize,
    count: usize,
}
#[derive(Resource, Default)]
pub struct Curves(Vec<Curve>);
struct Curve {
    country: u16,
    points: [Vec2; 3],
    letters: usize,
}
fn quad(p: [Vec2; 3], u: f32) -> Vec2 {
    // Passes through p[1] at u = 0.5.
    let control = p[1] * 2. - (p[0] + p[2]) * 0.5;
    p[0] * (1. - u) * (1. - u) + control * 2. * u * (1. - u) + p[2] * u * u
}
/// Fits a curve to a country's outline. `anchor` is its catalogue label position.
fn fit(vertices: &[Vec2], anchor: Vec2) -> Option<[Vec2; 3]> {
    if vertices.len() < 6 {
        return None;
    }
    let mean = vertices.iter().copied().sum::<Vec2>() / vertices.len() as f32;
    let (mut xx, mut xy, mut yy) = (0., 0., 0.);
    for v in vertices {
        let d = *v - mean;
        xx += d.x * d.x;
        xy += d.x * d.y;
        yy += d.y * d.y;
    }
    let angle = 0.5 * (2. * xy).atan2(xx - yy);
    let mut axis = Vec2::new(angle.cos(), angle.sin());
    if axis.x < 0. {
        axis = -axis;
    }
    let perp = axis.perp();
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for v in vertices {
        let t = (*v - mean).dot(axis);
        lo = lo.min(t);
        hi = hi.max(t);
    }
    let range = hi - lo;
    if range < 0.4 {
        return None;
    }
    // Cross-section centre at a position along the axis.
    let section = |t: f32| {
        let window = range * 0.12;
        let (mut sum, mut n) = (0., 0);
        for v in vertices {
            let d = *v - mean;
            if (d.dot(axis) - t).abs() < window {
                sum += d.dot(perp);
                n += 1;
            }
        }
        (n > 0).then(|| mean + axis * t + perp * (sum / n as f32))
    };
    let mid = (lo + hi) * 0.5;
    let reach = range * 0.31;
    let a = section(mid - reach)?;
    let b = section(mid + reach)?;
    let m = section(mid)?;
    // Keep the middle near the catalogue anchor so the name sits on the country's centre.
    let m = m.lerp(anchor, 0.35);
    Some([a, m, b])
}
pub fn setup(
    mut commands: Commands,
    game: Res<Game>,
    mut curves: ResMut<Curves>,
    fonts: Res<MapFonts>,
    existing: Query<Entity, With<Letter>>,
    mut revision: Local<Option<u64>>,
) {
    if *revision == Some(game.scene_revision) {
        return;
    }
    *revision = Some(game.scene_revision);
    for entity in &existing {
        commands.entity(entity).despawn();
    }
    curves.0.clear();
    let w = &game.sim.world;
    for c in &w.countries {
        let Some(anchor) = crate::earth::country_label(w, c.id.0) else {
            continue;
        };
        let mut vertices = Vec::new();
        for p in w.provinces.iter().filter(|p| p.owner == c.id) {
            for poly in &p.geometry {
                for q in &poly.rings[0] {
                    let v = crate::earth::geo(*q);
                    vertices.push(Vec2::new(nearest_copy(v.x, anchor.x), v.y));
                }
            }
        }
        let Some(points) = fit(&vertices, anchor) else {
            continue;
        };
        let name: Vec<char> = c.name.to_uppercase().chars().collect();
        // Spaces keep their width but get no node.
        for (index, ch) in name.iter().enumerate() {
            if ch.is_whitespace() {
                continue;
            }
            let id = commands
                .spawn((
                    Letter {
                        country: c.id.0,
                        index,
                        count: name.len(),
                    },
                    Node {
                        position_type: PositionType::Absolute,
                        display: Display::Flex,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    UiTransform::default(),
                    Visibility::Hidden,
                    GlobalZIndex(1),
                ))
                .id();
            commands.entity(id).with_children(|parent| {
                let t = serif(
                    parent,
                    ch.to_string(),
                    24.,
                    Color::srgba(0.09, 0.075, 0.06, 0.92),
                    &fonts.capitals,
                );
                parent.commands().entity(t).insert(TextShadow {
                    offset: Vec2::splat(1.),
                    color: Color::srgba(1., 0.96, 0.85, 0.55),
                });
            });
        }
        curves.0.push(Curve {
            country: c.id.0,
            points,
            letters: name.len(),
        });
    }
}
#[allow(clippy::too_many_arguments)]
pub fn layout(
    game: Res<Game>,
    rig: Res<Rig>,
    nav: Res<Navigation>,
    options: Res<Options>,
    regions: Res<crate::input::Regions>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<WorldCamera>>,
    curves: Res<Curves>,
    mut letters: Query<(&Letter, &mut Node, &mut UiTransform, &mut Visibility)>,
    mut curved_before: Local<Vec<bool>>,
    mut straight: Query<(&StraightName, &mut Node), Without<Letter>>,
) {
    let size = options.ui_size(&window);
    curved_before.resize(game.sim.world.countries.len(), false);
    let project = |p: Vec2, anchor: f32| {
        let x = p.x + nearest_copy(anchor, rig.target.x) - anchor;
        camera
            .0
            .world_to_viewport(camera.1, Vec3::new(x, 0.12, p.y))
            .ok()
    };
    // Per country: is the curved version usable at this zoom, and how big?
    let mut state: Vec<Option<(f32, [Vec2; 3])>> = vec![None; game.sim.world.countries.len()];
    if !game.detail && rig.distance < 70. {
        for curve in &curves.0 {
            let (Some(a), Some(m), Some(b)) = (
                project(curve.points[0], curve.points[1].x),
                project(curve.points[1], curve.points[1].x),
                project(curve.points[2], curve.points[1].x),
            ) else {
                continue;
            };
            let length = a.distance(m) + m.distance(b);
            let advance = length / curve.letters.max(1) as f32;
            let was_curved = curved_before[curve.country as usize];
            if curved_usable(length, advance, was_curved)
                && let Some(slot) = state.get_mut(curve.country as usize)
            {
                *slot = Some((advance, curve.points));
            }
        }
    }
    for (previous, current) in curved_before.iter_mut().zip(&state) {
        *previous = current.is_some();
    }
    for (name, mut node) in &mut straight {
        // `u16::MAX` marks flags of countries that never get a curved name.
        let curved = state.get(name.0 as usize).is_some_and(Option::is_some);
        node.display = if curved { Display::None } else { Display::Flex };
    }
    for (letter, mut node, mut transform, mut visibility) in &mut letters {
        let Some(Some((advance, points))) = state.get(letter.country as usize) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        // Cap letter spacing: long countries get a tighter name centred on the curve.
        let glyph_size = (advance * 0.88).clamp(12., 40.);
        let span = (glyph_size * 1.55 / advance).min(1.);
        let u = 0.5 + ((letter.index as f32 + 0.5) / letter.count as f32 - 0.5) * span;
        let (here, behind, ahead) = (
            project(quad(*points, u), points[1].x),
            project(quad(*points, (u - 0.04).max(0.)), points[1].x),
            project(quad(*points, (u + 0.04).min(1.)), points[1].x),
        );
        let (Some(here), Some(behind), Some(ahead)) = (here, behind, ahead) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let glyph = (advance * 0.88).clamp(12., 40.);
        let tangent = ahead - behind;
        let angle = tangent.y.atan2(tangent.x);
        let hidden = here.x < 190.
            || here.y < 64.
            || here.x > size.x - 12.
            || here.y > size.y - 48.
            || nav.covers(here, size)
            || regions.overlaps(Rect::from_center_size(here, Vec2::new(glyph, glyph * 1.2)));
        visibility.set_if_neq(if hidden {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
        // Keep glyphs at one atlas size. Scaling the UI quad avoids reshaping and
        // allocating new glyph rasters for every fractional zoom step.
        node.width = px(24. * 0.9);
        node.height = px(24. * 1.2);
        node.left = px(here.x - 24. * 0.45);
        node.top = px(here.y - 24. * 0.6);
        transform.scale = Vec2::splat(glyph / 24.);
        transform.rotation = Rot2::radians(angle);
    }
}
fn curved_usable(length: f32, advance: f32, was_curved: bool) -> bool {
    // Separate enter/exit thresholds stop tiny zoom changes swapping label modes.
    if was_curved {
        length > 120. && advance > 10.
    } else {
        length > 160. && advance > 12.
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn label_mode_does_not_chatter_near_the_old_threshold() {
        assert!(!curved_usable(140., 11., false));
        assert!(curved_usable(140., 11., true));
        assert!(curved_usable(170., 13., false));
        assert!(!curved_usable(110., 9., true));
    }
    #[test]
    fn curve_passes_through_its_middle_and_ends() {
        let p = [Vec2::new(0., 0.), Vec2::new(5., 3.), Vec2::new(10., 0.)];
        assert!(quad(p, 0.).distance(p[0]) < 1e-5);
        assert!(quad(p, 1.).distance(p[2]) < 1e-5);
        assert!(quad(p, 0.5).distance(p[1]) < 1e-5);
    }
    #[test]
    fn fitting_follows_a_bent_country() {
        // A banana: x runs 0..10, y bows upward in the middle.
        let v: Vec<Vec2> = (0..=40)
            .flat_map(|i| {
                let x = i as f32 * 0.25;
                let y = 4. - (x - 5.) * (x - 5.) * 0.16;
                [Vec2::new(x, y), Vec2::new(x, y + 0.8)]
            })
            .collect();
        let fitted = fit(&v, Vec2::new(5., 4.4)).unwrap();
        assert!(fitted[0].x < fitted[2].x);
        assert!(
            fitted[1].y > fitted[0].y + 0.5,
            "middle bows above the ends: {fitted:?}"
        );
    }
}
