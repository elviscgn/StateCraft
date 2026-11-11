//! A live feed of attacks, like a stream chat: new lines arrive at the bottom,
//! push older ones up and fade out at the top. Presentation only.
use crate::{
    icons::{Icons, good_art},
    play::{BIG_DAMAGE, BIG_HIT_RED, damage_text},
    runtime::Game,
    ui::{INK, INK2, MUTED, art, bold, label},
};
use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{Activate, Button},
};
use statecraft_sim::{
    Good, World,
    geopolitics::{self, Battle, StrikeResult},
};
use std::collections::{BTreeMap, VecDeque};

use crate::battle_hud::{RIGHT_MARGIN, STACK_TOP, STACK_WIDTH};

/// One side's column: on the map the two lanes share the battle cards' width.
const GAP: f32 = 10.;
const LANE: f32 = (STACK_WIDTH - GAP) / 2.;
const HEADER: f32 = 20.;
const LINE_HEIGHT: f32 = 30.;
/// Space between the battle cards and the feed docked under them.
const BELOW_CARDS: f32 = 10.;
/// Lines on screen in each lane; the oldest fade across the top few.
const VISIBLE: usize = 6;
const FADING: usize = 2;
/// Most lines one battle adds per round.
const PER_ROUND: usize = 14;
/// Seconds between lines arriving.
const SPACING: f64 = 0.11;
const LIFETIME: f64 = 7.;
/// Narrow lanes that fit the strip of map beside an open panel.
const COMPACT_LANE: f32 = 104.;
const COMPACT_GAP: f32 = 6.;
const ATTACKER: Color = Color::srgb(0.45, 0.65, 1.);
const DEFENDER: Color = Color::srgb(1., 0.5, 0.45);

#[derive(Component)]
pub struct FeedRoot;

/// Names the side fighting in a lane.
#[derive(Component)]
pub struct LaneHeader(bool);

#[derive(Clone)]
pub struct Attack {
    /// Which side fired; `collect` turns this into "yours" for the lanes.
    pub attacker: bool,
    pub weapon: Good,
    pub damage: u64,
    pub result: StrikeResult,
}

struct Line {
    entity: Entity,
    attacker: bool,
    born: f64,
    y: f32,
}

#[derive(Resource, Default)]
pub struct Feed {
    seen: BTreeMap<u16, u64>,
    pending: VecDeque<(f64, Attack)>,
    lines: Vec<Line>,
    names: [String; 2],
    clicks: BTreeMap<u16, usize>,
    /// Clicks waiting to burst on screen.
    pops: Vec<(u64, StrikeResult)>,
    popped: u32,
}

/// A hit bursting up from the middle of the screen.
#[derive(Component)]
pub struct Pop {
    born: f64,
}
const POP_SECONDS: f64 = 0.9;

/// Half of the battle's damage bar, sliding to its new size rather than jumping.
#[derive(Component)]
pub struct SmoothShare {
    pub province: u16,
    pub enemy: bool,
    pub target: f32,
}

#[derive(Resource, Default)]
pub struct ShownShares(BTreeMap<u16, f32>);

/// How fast war-room bars and scores close on a new value: about 0.6 s to 90%.
const BAR_EASE: f32 = 4.;

/// One side's ground in a battle, drawn as a lane fill (`count: false`) or the
/// score number (`count: true`); both glide to the simulation's value.
#[derive(Component)]
pub struct SmoothGround {
    pub province: u16,
    pub attacker: bool,
    pub count: bool,
}

#[derive(Resource, Default)]
pub struct ShownGround(BTreeMap<(u16, bool), f32>);

pub fn smooth_ground(
    time: Res<Time>,
    game: Res<Game>,
    mut shown: ResMut<ShownGround>,
    mut parts: Query<(&SmoothGround, Option<&mut Node>, Option<&mut Text>)>,
) {
    let ease = 1. - (-time.delta_secs() * BAR_EASE).exp();
    let mut live = BTreeMap::new();
    for b in game.sim.world.wars.iter().flat_map(|x| x.battles.iter()) {
        for (attacker, ground) in [(true, b.attacker_ground), (false, b.defender_ground)] {
            let target = f32::from(ground);
            let now = shown
                .0
                .get(&(b.province.0, attacker))
                .copied()
                .unwrap_or(0.);
            live.insert((b.province.0, attacker), now + (target - now) * ease);
        }
    }
    shown.0 = live;
    let goal = f32::from(geopolitics::GROUND_GOAL);
    for (part, node, text) in &mut parts {
        let Some(value) = shown.0.get(&(part.province, part.attacker)).copied() else {
            continue;
        };
        if part.count {
            let line = format!("{:.0}", value);
            if let Some(mut text) = text
                && text.0 != line
            {
                text.0 = line;
            }
        } else if let Some(mut node) = node {
            let width = percent((value * 100. / goal).clamp(0., 100.));
            if node.width != width {
                node.width = width;
            }
        }
    }
}

pub fn smooth_shares(
    time: Res<Time>,
    mut shown: ResMut<ShownShares>,
    mut bars: Query<(&SmoothShare, &mut Node)>,
) {
    let ease = 1. - (-time.delta_secs() * BAR_EASE).exp();
    let targets: BTreeMap<u16, f32> = bars
        .iter()
        .filter(|(bar, _)| bar.enemy)
        .map(|(bar, _)| (bar.province, bar.target))
        .collect();
    for (province, target) in targets {
        let now = shown.0.entry(province).or_insert(target);
        *now += (target - *now) * ease;
    }
    for (bar, mut node) in &mut bars {
        if let Some(enemy) = shown.0.get(&bar.province) {
            let width = percent(if bar.enemy { *enemy } else { 100. - *enemy });
            if node.width != width {
                node.width = width;
            }
        }
    }
}

pub fn setup(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(14),
                bottom: px(112),
                width: px(LANE * 2. + GAP),
                height: px(LINE_HEIGHT * VISIBLE as f32 + HEADER),
                overflow: Overflow::clip(),
                ..default()
            },
            GlobalZIndex(20),
            Pickable::IGNORE,
            FeedRoot,
        ))
        .with_children(|root| {
            for attacker in [true, false] {
                root.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        bottom: px(0),
                        height: px(HEADER),
                        left: px(if attacker { 0. } else { LANE + GAP }),
                        width: px(LANE),
                        ..default()
                    },
                    Text::new(""),
                    TextFont::from_font_size(13.),
                    TextColor(if attacker { ATTACKER } else { DEFENDER }),
                    TextLayout {
                        justify: Justify::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                    LaneHeader(attacker),
                ));
            }
        });
}

/// The day's attacks in a battle: real ones in the player's, otherwise the day's
/// damage divided across each side's weapons by what they contribute.
pub fn attacks(w: &World, b: &Battle, with_clicks: bool) -> Vec<Attack> {
    if !b.strikes.is_empty() {
        // Clicks already appeared the moment they were fired.
        let mut ranked: Vec<usize> = (0..b.strikes.len())
            .filter(|i| with_clicks || !b.strikes[*i].manual)
            .collect();
        ranked.sort_by_key(|i| std::cmp::Reverse((b.strikes[*i].damage, *i)));
        ranked.truncate(PER_ROUND);
        ranked.sort_by_key(|i| (i * 7) % b.strikes.len().max(1));
        return ranked
            .into_iter()
            .map(|i| {
                let s = b.strikes[i];
                Attack {
                    attacker: s.attacker,
                    weapon: s.weapon,
                    damage: s.damage,
                    result: s.result,
                }
            })
            .collect();
    }
    let Some(round) = b.last else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (side, damage, attacker) in [
        (b.attacker, round.attacker_damage, true),
        (b.defender, round.defender_damage, false),
    ] {
        let force = geopolitics::forces(w, side, !attacker);
        let total: u64 = force.iter().map(|(_, _, weight)| *weight).sum();
        if damage == 0 || total == 0 {
            continue;
        }
        for (weapon, units, weight) in force {
            if units > 0 {
                out.push(Attack {
                    attacker,
                    weapon,
                    damage: (u128::from(damage) * u128::from(weight) / u128::from(total)) as u64,
                    result: StrikeResult::Hit,
                });
            }
        }
    }
    out
}

/// Queues new rounds from the player's own wars.
pub fn collect(game: Res<Game>, time: Res<Time>, mut feed: ResMut<Feed>) {
    let w = &game.sim.world;
    let me = w.player();
    let now = time.elapsed_secs_f64();
    let mut live = BTreeMap::new();
    let mut next = feed.pending.back().map_or(now, |(at, _)| at.max(now));
    for war in &w.wars {
        // A click lands in its lane at once, ahead of the day's queue.
        for b in &war.battles {
            let shown = feed
                .clicks
                .get(&b.province.0)
                .copied()
                .unwrap_or(0)
                .min(b.clicks.len());
            for s in b.clicks[shown..].iter().rev() {
                feed.pops.push((s.damage, s.result));
                feed.pending.push_front((
                    now,
                    Attack {
                        // Your lane is on the left in every battle, attacking or not.
                        attacker: s.attacker == (b.attacker == me),
                        weapon: s.weapon,
                        damage: s.damage,
                        result: s.result,
                    },
                ));
            }
            feed.clicks.insert(b.province.0, b.clicks.len());
        }
        let focused = war.attacker == me || war.defender == me;
        for b in war.battles.iter().filter(|_| focused) {
            let Some(round) = b.last else {
                continue;
            };
            live.insert(b.province.0, round.day);
            let enemy = if b.attacker == me {
                b.defender
            } else {
                b.attacker
            };
            feed.names = [
                w.countries[me.0 as usize].name.clone(),
                w.countries[enemy.0 as usize].name.clone(),
            ];
            if feed
                .seen
                .get(&b.province.0)
                .is_some_and(|d| *d >= round.day)
            {
                continue;
            }
            // Falling behind a fast clock drops old rounds rather than lagging.
            if feed.pending.len() < VISIBLE * 2 {
                for mut attack in attacks(w, b, false) {
                    attack.attacker = attack.attacker == (b.attacker == me);
                    next += SPACING;
                    feed.pending.push_back((next, attack));
                }
            }
        }
    }
    feed.seen = live;
}

/// A lane's left edge and width.
fn lane_box(attacker: bool, compact: bool) -> (f32, f32) {
    let (lane, gap) = if compact {
        (COMPACT_LANE, COMPACT_GAP)
    } else {
        (LANE, GAP)
    };
    (if attacker { 0. } else { lane + gap }, lane)
}

fn spawn_line(commands: &mut Commands, icons: &Icons, a: &Attack, compact: bool) -> Entity {
    let (left, width) = lane_box(a.attacker, compact);
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(left),
                width: px(width),
                bottom: px(-LINE_HEIGHT),
                height: px(LINE_HEIGHT - 3.),
                align_items: AlignItems::Center,
                column_gap: px(if compact { 3 } else { 6 }),
                padding: UiRect::horizontal(px(if compact { 4 } else { 8 })),
                overflow: Overflow::clip(),
                border_radius: BorderRadius::all(px(7)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.78)),
            Pickable::IGNORE,
        ))
        .with_children(|r| {
            if icons.find(good_art(a.weapon)).is_some() {
                art(r, icons, good_art(a.weapon), 22., 22.);
            }
            // Lanes are too narrow for names beside the damage; the art says it.
            r.spawn((
                Node {
                    flex_grow: 1.,
                    ..default()
                },
                Pickable::IGNORE,
            ));
            match a.result {
                StrikeResult::Miss => {
                    label(r, "missed", 11., MUTED);
                }
                _ if a.damage >= BIG_DAMAGE => {
                    bold(r, damage_text(a.damage), 16., BIG_HIT_RED);
                }
                StrikeResult::Critical => {
                    bold(r, format!("{} crit", damage_text(a.damage)), 13., INK);
                }
                StrikeResult::Hit => {
                    bold(r, damage_text(a.damage), 12., INK);
                }
            }
        })
        .id()
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn tick(
    mut commands: Commands,
    icons: Res<Icons>,
    time: Res<Time>,
    root: Single<Entity, With<FeedRoot>>,
    mut feed: ResMut<Feed>,
    mut nodes: Query<
        (&mut Node, &mut BackgroundColor, &Children),
        (Without<FeedRoot>, Without<LaneHeader>),
    >,
    mut texts: Query<&mut TextColor>,
    mut images: Query<&mut ImageNode>,
    mut headers: Query<(Entity, &mut Text, &LaneHeader, &mut Node)>,
    nav: Res<crate::navigation::Navigation>,
    mut root_node: Query<&mut Node, (With<FeedRoot>, Without<LaneHeader>)>,
    stack: Query<&ComputedNode, With<crate::battle_hud::Stack>>,
) {
    // Other panels need the screen, but attacks stay in view from the war room.
    let compact = nav.screen == Some(crate::navigation::Screen::Military) && !nav.peek;
    if let Ok(mut root) = root_node.single_mut() {
        let wide = if compact {
            COMPACT_LANE * 2. + COMPACT_GAP
        } else {
            LANE * 2. + GAP
        };
        // On the map the feed docks under the battle cards at their width, so
        // the middle of the map and the province names stay clear.
        let (width, right, top, bottom) = if compact {
            (px(wide), px(4), Val::Auto, px(112))
        } else {
            let cards = stack
                .single()
                .map_or(0., |n| n.size().y * n.inverse_scale_factor());
            (
                px(wide),
                px(RIGHT_MARGIN),
                px(STACK_TOP + cards + BELOW_CARDS),
                Val::Auto,
            )
        };
        if root.width != width || root.right != right || root.top != top || root.bottom != bottom {
            root.width = width;
            root.right = right;
            root.top = top;
            root.bottom = bottom;
        }
        let hidden = nav
            .screen
            .is_some_and(|s| s != crate::navigation::Screen::Military);
        let display = if hidden && !nav.peek {
            Display::None
        } else {
            Display::Flex
        };
        if root.display != display {
            root.display = display;
        }
    }
    let now = time.elapsed_secs_f64();
    for (damage, result) in std::mem::take(&mut feed.pops) {
        feed.popped = feed.popped.wrapping_add(1);
        let (text, size, colour) = match result {
            StrikeResult::Miss => ("MISS".to_string(), 30., MUTED),
            _ if damage >= BIG_DAMAGE => (damage_text(damage), 58., BIG_HIT_RED),
            StrikeResult::Critical => (format!("{} CRIT", damage_text(damage)), 46., GOLD),
            StrikeResult::Hit => (damage_text(damage), 38., INK),
        };
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: percent(36. + (feed.popped.wrapping_mul(37) % 24) as f32),
                top: percent(52.),
                ..default()
            },
            Text::new(text),
            TextFont::from_font_size(size),
            TextColor(colour),
            GlobalZIndex(30),
            Pickable::IGNORE,
            Pop { born: now },
        ));
    }
    while feed.pending.front().is_some_and(|(at, _)| *at <= now) {
        let (_, attack) = feed.pending.pop_front().expect("checked");
        let entity = spawn_line(&mut commands, &icons, &attack, compact);
        commands.entity(*root).add_child(entity);
        feed.lines.push(Line {
            entity,
            attacker: attack.attacker,
            born: now,
            y: -LINE_HEIGHT,
        });
    }
    for attacker in [true, false] {
        while feed.lines.iter().filter(|l| l.attacker == attacker).count() > VISIBLE {
            let oldest = feed
                .lines
                .iter()
                .position(|l| l.attacker == attacker)
                .expect("counted");
            let line = feed.lines.remove(oldest);
            commands.entity(line.entity).despawn();
        }
    }
    let keep: Vec<bool> = feed.lines.iter().map(|l| now - l.born < LIFETIME).collect();
    let mut index = 0;
    feed.lines.retain(|line| {
        let alive = keep[index];
        index += 1;
        if !alive {
            commands.entity(line.entity).despawn();
        }
        alive
    });
    let in_lane =
        |attacker: bool, lines: &[Line]| lines.iter().filter(|l| l.attacker == attacker).count();
    let mut remaining = [in_lane(true, &feed.lines), in_lane(false, &feed.lines)];
    let mut header_entities = [None, None];
    for (entity, mut text, header, mut node) in &mut headers {
        header_entities[usize::from(!header.0)] = Some(entity);
        let (left, width) = lane_box(header.0, compact);
        // Sits just above the lane's top line, not at the top of an empty feed.
        let rows = remaining[usize::from(!header.0)].min(VISIBLE) as f32;
        let bottom = px(rows * LINE_HEIGHT);
        if node.left != px(left) || node.width != px(width) || node.bottom != bottom {
            node.left = px(left);
            node.width = px(width);
            node.bottom = bottom;
        }
        let lane = usize::from(!header.0);
        let shown = if remaining[lane] > 0 {
            feed.names[lane].clone()
        } else {
            String::new()
        };
        if text.0 != shown {
            text.0 = shown;
        }
    }
    let ease = (time.delta_secs() * 14.).min(1.);
    // Each lane's name fades with its most visible line, so it never floats alone.
    let mut lane_alpha = [0f32; 2];
    for line in feed.lines.iter_mut() {
        let lane = usize::from(!line.attacker);
        remaining[lane] -= 1;
        let from_bottom = remaining[lane];
        let target = from_bottom as f32 * LINE_HEIGHT;
        line.y += (target - line.y) * ease;
        let Ok((mut node, mut background, children)) = nodes.get_mut(line.entity) else {
            continue;
        };
        node.bottom = px(line.y);
        let (left, width) = lane_box(line.attacker, compact);
        if node.left != px(left) || node.width != px(width) {
            node.left = px(left);
            node.width = px(width);
        }
        // Fades on approaching the top of the feed, and with age.
        let height = ((VISIBLE - from_bottom) as f32 / FADING as f32).clamp(0., 1.);
        let age = ((LIFETIME - (now - line.born)) as f32).clamp(0., 1.);
        let alpha = height.min(age);
        lane_alpha[lane] = lane_alpha[lane].max(alpha);
        background.0.set_alpha(0.78 * alpha);
        for child in children.iter() {
            if let Ok(mut colour) = texts.get_mut(child) {
                colour.0.set_alpha(alpha);
            }
            if let Ok(mut image) = images.get_mut(child) {
                image.color.set_alpha(alpha);
            }
        }
    }
    for (lane, entity) in header_entities.into_iter().enumerate() {
        if let Some(mut colour) = entity.and_then(|e| texts.get_mut(e).ok()) {
            colour.0.set_alpha(lane_alpha[lane]);
        }
    }
}

/// Floats each burst up and fades it out.
pub fn animate_pops(
    mut commands: Commands,
    time: Res<Time>,
    mut pops: Query<(Entity, &Pop, &mut Node, &mut TextColor)>,
) {
    let now = time.elapsed_secs_f64();
    for (entity, pop, mut node, mut colour) in &mut pops {
        let t = ((now - pop.born) / POP_SECONDS) as f32;
        if t >= 1. {
            commands.entity(entity).despawn();
            continue;
        }
        let rise = 1. - (1. - t) * (1. - t);
        node.top = percent(52. - 16. * rise);
        colour.0.set_alpha((1. - t * t * t).clamp(0., 1.));
    }
}

#[derive(Component)]
pub struct Hotbar;

const SLOT: f32 = 58.;
const GOLD: Color = Color::srgb(0.95, 0.72, 0.25);

pub fn setup_hotbar(mut commands: Commands) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            bottom: px(8),
            left: percent(50),
            margin: UiRect::left(px(-250)),
            width: px(500),
            justify_content: JustifyContent::Center,
            column_gap: px(5),
            display: Display::None,
            ..default()
        },
        GlobalZIndex(21),
        Pickable::IGNORE,
        Hotbar,
    ));
}

/// The weapons in hand, like a game's hotbar: pick one and FIGHT fires it.
#[allow(clippy::type_complexity)]
pub fn sync_hotbar(
    mut commands: Commands,
    game: Res<Game>,
    nav: Res<crate::navigation::Navigation>,
    icons: Res<Icons>,
    bar: Single<(Entity, &mut Node), With<Hotbar>>,
    mut last: Local<Option<(Good, Vec<(Good, u32)>)>>,
) {
    let w = &game.sim.world;
    let me = w.player();
    let fighting = w
        .wars
        .iter()
        .flat_map(|x| x.battles.iter())
        .any(|b| b.attacker == me || b.defender == me);
    let (entity, mut node) = bar.into_inner();
    // Above the build toolbar on the map; at the very bottom over a panel.
    let bottom = if nav.screen.is_none() || nav.peek {
        px(72)
    } else {
        px(8)
    };
    if node.bottom != bottom {
        node.bottom = bottom;
    }
    // On the map and in the war room; other panels need their full height.
    let in_view =
        nav.screen.is_none() || nav.peek || nav.screen == Some(crate::navigation::Screen::Military);
    let display = if fighting && in_view {
        Display::Flex
    } else {
        Display::None
    };
    if node.display != display {
        node.display = display;
    }
    if !fighting {
        return;
    }
    let army = &w.countries[me.0 as usize].army;
    let mut slots = vec![(Good::InfantryWeapons, army.equipment[Good::InfantryWeapons])];
    for (good, _, _) in geopolitics::EQUIPMENT {
        if geopolitics::click_weapon(good).is_some() && army.equipment[good] > 0 {
            slots.push((good, army.equipment[good]));
        }
    }
    let held = nav
        .weapon
        .filter(|g| slots.iter().any(|(s, _)| s == g))
        .unwrap_or(Good::InfantryWeapons);
    let key = (held, slots.clone());
    if last.as_ref() == Some(&key) {
        return;
    }
    *last = Some(key);
    commands.entity(entity).despawn_children();
    commands.entity(entity).with_children(|row| {
        for (good, count) in slots {
            let selected = good == held;
            let mut slot = row.spawn((
                Button,
                Hovered::default(),
                Node {
                    width: px(SLOT),
                    height: px(SLOT),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border: UiRect::all(px(if selected { 3. } else { 1. })),
                    border_radius: BorderRadius::all(px(6)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.9)),
                BorderColor::all(if selected {
                    GOLD
                } else {
                    Color::WHITE.with_alpha(0.25)
                }),
                crate::input::PointerRegion::Overlay,
            ));
            slot.observe(
                move |_: On<Activate>, mut intents: ResMut<crate::runtime::Intents>| {
                    intents.0.push(crate::runtime::Action::SelectWeapon(good));
                },
            );
            slot.with_children(|s| {
                if icons.find(good_art(good)).is_some() {
                    art(s, &icons, good_art(good), 34., 34.);
                } else {
                    label(s, good.name(), 9., INK2);
                }
                bold(s, count.to_string(), 11., INK);
            });
        }
    });
}
