//! Regional settlement banners. Names, locations and flags come from the current world;
//! the diamond marks a country's largest settlement, not a capital or a gameplay bonus.
use crate::{
    camera::{Rig, WorldCamera, nearest_copy},
    icons::Icons,
    navigation::Navigation,
    runtime::{Game, Options},
    ui::{ACCENT, INK, MapFonts, WorldSummary, flag_for, serif},
};
use bevy::{prelude::*, window::PrimaryWindow};
use statecraft_sim::{CountryId, SettlementId, World};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    country: CountryId,
    settlement: SettlementId,
    name: String,
    flag: String,
    position: [i32; 2],
}

fn entries(world: &World) -> Vec<Entry> {
    world
        .countries
        .iter()
        .filter_map(|country| {
            // Stable ID breaks population ties, independent of vector/entity iteration.
            let site = world
                .settlements
                .iter()
                .filter(|site| world.provinces[site.province.0 as usize].owner == country.id)
                .max_by_key(|site| (site.population, std::cmp::Reverse(site.id.0)))?;
            Some(Entry {
                country: country.id,
                settlement: site.id,
                name: site.name.clone(),
                flag: country.flag.clone(),
                position: site.position,
            })
        })
        .collect()
}

#[derive(Component)]
pub struct Banner {
    at: Vec2,
    country: CountryId,
}

pub fn sync(
    mut commands: Commands,
    game: Res<Game>,
    icons: Res<Icons>,
    fonts: Res<MapFonts>,
    existing: Query<Entity, With<Banner>>,
    mut previous: Local<Option<Vec<Entry>>>,
) {
    if previous.is_some() && !game.is_changed() {
        return;
    }
    let next = entries(&game.sim.world);
    if previous.as_ref() == Some(&next) {
        return;
    }
    for entity in &existing {
        commands.entity(entity).despawn();
    }
    for entry in &next {
        commands
            .spawn((
                Banner {
                    at: Vec2::from_array(entry.position.map(|p| p as f32 / 100.)),
                    country: entry.country,
                },
                Node {
                    position_type: PositionType::Absolute,
                    // Hidden with Visibility, so Bevy still measures the actual text width.
                    height: px(26),
                    align_items: AlignItems::Center,
                    column_gap: px(6),
                    padding: UiRect::axes(px(8), px(3)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(3)),
                    ..default()
                },
                Visibility::Hidden,
                Pickable::IGNORE,
                BackgroundColor(Color::srgba(0.09, 0.075, 0.065, 0.96)),
                BorderColor::all(ACCENT.with_alpha(0.65)),
                BoxShadow(vec![ShadowStyle {
                    color: Color::BLACK.with_alpha(0.3),
                    y_offset: px(2),
                    blur_radius: px(4),
                    ..default()
                }]),
                GlobalZIndex(2),
            ))
            .with_children(|b| {
                b.spawn((
                    Node {
                        width: px(6),
                        height: px(6),
                        flex_shrink: 0.,
                        ..default()
                    },
                    Pickable::IGNORE,
                    UiTransform::from_rotation(Rot2::degrees(45.)),
                    BackgroundColor(ACCENT),
                ));
                serif(b, entry.name.clone(), 13., INK, &fonts.places);
                flag_for(b, &icons, &entry.flag, 18., u16::MAX);
            });
    }
    *previous = Some(next);
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.min.x < b.max.x && a.max.x > b.min.x && a.min.y < b.max.y && a.max.y > b.min.y
}

fn rect_at(min: Vec2, size: Vec2) -> Rect {
    Rect::from_corners(min, min + size)
}

fn fits(rect: Rect, size: Vec2, nav: &Navigation, summary: Option<Rect>) -> bool {
    rect.min.x >= 184.
        && rect.min.y >= 64.
        && rect.max.x <= size.x - 8.
        && rect.max.y <= size.y - 64.
        && ![
            rect.min,
            Vec2::new(rect.max.x, rect.min.y),
            rect.max,
            Vec2::new(rect.min.x, rect.max.y),
            rect.center(),
        ]
        .into_iter()
        .any(|p| nav.covers(p, size))
        && summary.is_none_or(|s| !overlaps(rect, s))
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn layout(
    game: Res<Game>,
    rig: Res<Rig>,
    nav: Res<Navigation>,
    options: Res<Options>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<WorldCamera>>,
    summary: Query<(&Node, &ComputedNode), (With<WorldSummary>, Without<Banner>)>,
    mut banners: Query<(&Banner, &ComputedNode, &mut Node, &mut Visibility)>,
) {
    let size = options.ui_size(&window);
    let show = !game.detail && rig.shown < 17.;
    let summary = summary.iter().find_map(|(node, computed)| {
        (node.display != Display::None).then(|| {
            rect_at(
                Vec2::new(192., 72.),
                computed.size() * computed.inverse_scale_factor(),
            )
        })
    });
    // Give the player's country priority, then use country IDs. ECS order is incidental.
    let mut order: Vec<_> = banners.iter_mut().collect();
    order.sort_by_key(|(b, ..)| (b.country != game.sim.world.player(), b.country.0));
    // Country names sit at their catalogue anchors; banners keep clear of them.
    let mut taken: Vec<Rect> = Vec::new();
    if show {
        for c in &game.sim.world.countries {
            if let Some(at) = crate::earth::country_label(&game.sim.world, c.id.0) {
                let x = nearest_copy(at.x, rig.target.x);
                if let Ok(screen) = camera
                    .0
                    .world_to_viewport(camera.1, Vec3::new(x, 0.12, at.y))
                {
                    taken.push(Rect::from_center_size(screen, Vec2::new(150., 34.)));
                }
            }
        }
    }
    for (banner, computed, mut node, mut visibility) in order {
        let mut next = Visibility::Hidden;
        let extent = computed.size() * computed.inverse_scale_factor();
        if show && extent.x > 0. && extent.y > 0. {
            let x = nearest_copy(banner.at.x, rig.target.x);
            if let Ok(screen) = camera
                .0
                .world_to_viewport(camera.1, Vec3::new(x, 0.12, banner.at.y))
            {
                let rect = rect_at(screen - Vec2::new(12., 13.), extent);
                if fits(rect, size, &nav, summary) && !taken.iter().any(|r| overlaps(rect, *r)) {
                    next = Visibility::Inherited;
                    node.left = px(rect.min.x);
                    node.top = px(rect.min.y);
                    taken.push(rect.inflate(5.));
                }
            }
        }
        visibility.set_if_neq(next);
    }
}

/// A soft dusk vignette over the map area, under labels and panels.
pub fn vignette(mut commands: Commands) {
    let clear = Color::srgba(0.04, 0.05, 0.1, 0.0);
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(176),
            top: px(56),
            right: px(0),
            bottom: px(0),
            ..default()
        },
        BackgroundGradient::from(RadialGradient::new(
            UiPosition::CENTER,
            RadialGradientShape::FarthestCorner,
            vec![
                ColorStop::new(clear, percent(52)),
                ColorStop::new(Color::srgba(0.05, 0.05, 0.12, 0.22), percent(82)),
                ColorStop::new(Color::srgba(0.03, 0.03, 0.09, 0.5), percent(100)),
            ],
        )),
        GlobalZIndex(0),
        bevy::picking::Pickable::IGNORE,
    ));
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banners_follow_settlement_and_ownership_changes_in_a_loaded_world() {
        let mut world = statecraft_sim::small_world();
        for site in &mut world.settlements {
            site.population = 1;
        }
        let first = entries(&world);
        let original = first.iter().find(|e| e.country == CountryId(0)).unwrap();
        let id = original.settlement;
        world.countries[0].flag = "changed".into();
        let site = world.settlements.iter_mut().find(|s| s.id == id).unwrap();
        site.name = "Restored settlement".into();
        site.position = [123, 456];
        let province = site.province;
        let restored = entries(&world);
        let updated = restored.iter().find(|e| e.country == CountryId(0)).unwrap();
        assert_eq!(updated.name, "Restored settlement");
        assert_eq!(updated.position, [123, 456]);
        assert_eq!(updated.flag, "changed");
        // The banner must cease to represent this settlement after its owner changes.
        world.provinces[province.0 as usize].owner = CountryId(1);
        assert!(
            !entries(&world)
                .iter()
                .any(|e| e.country == CountryId(0) && e.settlement == id)
        );
        // Equal populations always choose the lowest settlement ID.
        world.settlements.reverse();
        let reordered = entries(&world);
        world.settlements.reverse();
        assert_eq!(reordered, entries(&world));
    }

    #[test]
    fn banner_bounds_keep_the_whole_name_clear_of_panels_and_edges() {
        let size = Vec2::new(1366., 768.);
        let mut nav = Navigation::default();
        let rect = |x, y, width| rect_at(Vec2::new(x, y), Vec2::new(width, 26.));
        assert!(fits(rect(600., 400., 200.), size, &nav, None));
        assert!(!fits(rect(1250., 400., 200.), size, &nav, None));
        assert!(!fits(rect(600., 695., 200.), size, &nav, None));
        let summary = Some(rect_at(Vec2::new(192., 72.), Vec2::new(360., 610.)));
        assert!(!fits(rect(530., 400., 100.), size, &nav, summary));
        nav.open(crate::navigation::Screen::Economy);
        assert!(!fits(rect(700., 400., 180.), size, &nav, None));
        nav.peek = true;
        assert!(fits(rect(700., 400., 180.), size, &nav, None));
    }
}
