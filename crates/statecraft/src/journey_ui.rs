//! The Zanzibar project is a view of existing rules, with explicit paid actions.
use crate::{
    construction::Construction,
    icons::Icons,
    navigation::Navigation,
    runtime::{Action, Game, GameClock},
    ui::*,
};
use bevy::prelude::*;
use statecraft_sim::{
    Build, Good, World,
    projects::{self, Project, Task},
};

#[derive(Component)]
pub struct ProjectCard;

pub fn setup(mut commands: Commands) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: px(16),
            top: px(140),
            width: px(310),
            padding: UiRect::all(px(16)),
            flex_direction: FlexDirection::Column,
            row_gap: px(10),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(8)),
            display: Display::None,
            ..default()
        },
        BackgroundColor(CARD),
        BorderColor::all(ACCENT.with_alpha(0.5)),
        GlobalZIndex(3),
        ProjectCard,
        crate::input::PointerRegion::Overlay,
    ));
}

#[derive(Default)]
pub struct Observed {
    last: Option<(u64, [bool; 5])>,
    recent: Option<(u64, String)>,
}
impl Observed {
    fn update(&mut self, day: u64, project: &Project) {
        if let Some((last_day, before)) = self.last {
            if day < last_day {
                self.recent = None;
            } else if let Some(i) = (0..5).rev().find(|i| !before[*i] && project.completed[*i]) {
                let text = [
                    "Your industrial harbour is open.",
                    "Construction materials are being produced locally.",
                    "Your tool works and machine-tool workshop are installed.",
                    "Both works are connected to the harbour.",
                    "Machine tools have been produced locally.",
                ][i];
                self.recent = Some((day, text.into()));
            }
        }
        self.last = Some((day, project.completed));
        if self
            .recent
            .as_ref()
            .is_some_and(|(at, _)| day.saturating_sub(*at) > 15)
        {
            self.recent = None;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn refresh(
    mut commands: Commands,
    game: Res<Game>,
    nav: Res<Navigation>,
    clock: Res<GameClock>,
    construction: Res<Construction>,
    mut cards: Query<(Entity, &mut Node), With<ProjectCard>>,
    mut retained: Local<crate::retained_ui::RetainedUi>,
    mut observed: Local<Observed>,
    mut last: Local<Option<(u64, bool, u64)>>,
    mut published: Local<Option<std::time::Instant>>,
) {
    let w = &game.sim.world;
    let visible = game.detail
        && game.ground_country == w.player()
        && nav.project_visible
        && (nav.screen.is_none() || nav.peek)
        && nav.catalogue.is_none()
        && !nav.activity
        && construction.tool.is_none()
        && construction.selection.is_none();
    let key = (game.revision, visible, game.scene_revision);
    if *last == Some(key) {
        return;
    }
    if last.is_some_and(|old| old.1 == visible)
        && !clock.paused
        && published.is_some_and(|at| at.elapsed().as_millis() < 250)
    {
        return;
    }
    *last = Some(key);
    *published = Some(std::time::Instant::now());
    let project = projects::zanzibar(w);
    // Keep evidence up to date even with a panel open; opening it must not
    // manufacture a new achievement or lose an already observed production day.
    if let Some(project) = &project {
        observed.update(w.day, project);
    } else {
        *observed = Observed::default();
    }
    for (entity, mut node) in &mut cards {
        let show = visible && project.is_some();
        let display = if show { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        let Some(project) = project.as_ref().filter(|_| show) else {
            continue;
        };
        retained.publish(&mut commands, entity, |p| {
            section(
                p,
                "YOUR FIRST INDUSTRY",
                Some(format!(
                    "{} / 5",
                    project.completed.iter().filter(|v| **v).count()
                )),
            );
            bold(p, "Materials → tools → machinery", 18., INK);
            if let Some((_, text)) = &observed.recent {
                label(p, text, 13., POS);
            }
            label(p, &project.headline, 14., ACCENT);
            let recent = statecraft_sim::reporting::recent(w, w.player());
            label(
                p,
                format!(
                    "Last {} days · {} tools made · {} machine tools made",
                    recent.days,
                    statecraft_sim::calibration::item_count(recent.produced[Good::Tools]),
                    statecraft_sim::calibration::item_count(recent.produced[Good::MachineTools])
                ),
                12.,
                INK2,
            );
            button(
                p,
                "View project & next action",
                Action::Project,
                percent(100),
                None,
            );
            control(
                p,
                "Hide · reopen in Economy → Today",
                Action::HideProject(true),
                percent(100),
                Style::Ghost,
                None,
                None,
            );
        });
    }
}

fn item_count(amount: u32) -> String {
    statecraft_sim::calibration::item_count(u64::from(amount))
}

/// Shared project detail, visible in Today even after the floating card is hidden.
pub fn detail(parent: &mut ChildSpawnerCommands, w: &World, icons: &Icons) {
    let Some(project) = projects::zanzibar(w) else {
        return;
    };
    let province = project.province;
    let p = &w.provinces[province.0 as usize];
    let c = &w.countries[w.player().0 as usize];
    let recent = statecraft_sim::reporting::recent(w, c.id);
    parent.spawn((
        Node { width: percent(100), padding: UiRect::all(px(16)), flex_direction: FlexDirection::Column, row_gap: px(12), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(8)), ..default() },
        BackgroundColor(CARD), BorderColor::all(ACCENT.with_alpha(0.4)),
    )).with_children(|card| {
        section(card, "ZANZIBAR · YOUR FIRST INDUSTRY", Some(p.name.clone()));
        bold(card, "Materials → tools → machinery", 22., INK);
        label(card, "Build industrial supply, connect freight, then make machine tools.", 13., INK2);
        for (i, name) in projects::CHECKPOINTS.iter().enumerate() {
            label(card, format!("{}  {}", if project.completed[i] { "✓".into() } else { format!("{}.", i + 1) }, name), 13., if project.completed[i] { POS } else { MUTED });
        }
        section(card, "Next action", None);
        bold(card, &project.headline, 16., ACCENT);
        label(card, &project.detail, 13., INK2);
        match project.task {
            Task::Build(build) => build_action(card, w, &project, build),
            Task::Inputs(terminal) => {
                let recipe = terminal.recipe(w.map).expect("plant");
                let price: i64 = recipe.inputs.iter().map(|(g, q)| {
                    let have = u64::from(w.province_stock(province)[*g]) + w.province_incoming(province, *g);
                    let need = u64::from(*q) * u64::from(terminal.batches(c.society.capacity_permille())) * 5;
                    need.saturating_sub(have).min(u64::from(statecraft_sim::lanes::PURCHASE_MAX)) as i64 * w.market.prices[*g]
                }).sum();
                label(card, format!("Five-day input buffer · up to {} from the treasury. Orders enter plant stock; arrival takes time.", money(price)), 12., MUTED);
                button(card, "Order available inputs", Action::ProjectTask(project.task), percent(100), None);
            }
            Task::Connect => { button(card, "Draw a road connection", Action::ProjectTask(Task::Connect), percent(100), None); }
            Task::Wait => {
                label(card, "Use the play or advance-day button in the top bar to run the calendar.", 12., MUTED);
                button(card, "Inspect production & warehouses", Action::ProjectTask(project.task), percent(100), None);
            }
            Task::Budget => { button(card, "Review the budget", Action::ProjectTask(project.task), percent(100), None); }
            Task::Trade => { button(card, "Review buyers & shipping", Action::ProjectTask(project.task), percent(100), None); }
        }
        section(card, "Your chain today", Some(format!("Day {}", w.day)));
        for good in [Good::Cement, Good::Tools, Good::MachineTools] {
            let i = statecraft_sim::Industry(good);
            good_ledger(card, icons, good, format!("{} made · {} in stock", item_count(c.report.produced[good]), item_count(w.province_stock(province)[good])), if p.last_batches[good] > 0 { POS } else { INK2 });
            label(card, format!("{} · {} levels · {} batches · {}", i.recipe().name, p.industries[good], p.last_batches[good], p.status[good]), 12., MUTED);
        }
        label(card, format!("Over {} recorded days: {} tools and {} machine tools produced locally. Export receipts: {} (all goods).", recent.days, statecraft_sim::calibration::item_count(recent.produced[Good::Tools]), statecraft_sim::calibration::item_count(recent.produced[Good::MachineTools]), money(recent.exports)), 13., INK2);
        let mut deliveries: Vec<_> = w.shipments.iter().filter(|s| s.to_province == Some(province)).collect();
        deliveries.sort_by_key(|s| (s.arrives, s.good.index()));
        if !deliveries.is_empty() {
            section(card, "Follow your deliveries", None);
            for s in deliveries.iter().take(5) {
                label(card, format!("{} {} · from {} · arrives in {} days · {}", item_count(s.amount), s.good.name().to_lowercase(), w.countries[s.from.0 as usize].name, s.arrives.saturating_sub(w.day), if s.state { "state construction stock" } else { "plant stock" }), 12., INK2);
            }
        }
        control(card, "Show project on the ground", Action::HideProject(false), percent(100), Style::Ghost, None, None);
    });
}

fn build_action(card: &mut ChildSpawnerCommands, w: &World, project: &Project, build: Build) {
    let p = &w.provinces[project.province.0 as usize];
    let owner = w.player();
    match w.build_quote(owner, p.id, build) {
        Ok(price) => {
            label(
                card,
                format!(
                    "{} to contractors · materials consumed on confirmation · ready in {} days",
                    money(price),
                    build.days_on(w.map)
                ),
                12.,
                MUTED,
            );
            button(
                card,
                &format!("Place {} on the ground", build.name()),
                Action::ProjectTask(Task::Build(build)),
                percent(100),
                None,
            );
        }
        Err(reason) => {
            let short = crate::market_ui::missing(w, p.id, build);
            let cost: i64 = Good::ALL
                .into_iter()
                .map(|g| {
                    w.purchase_quote(
                        w.player(),
                        p.id,
                        g,
                        short[g].min(statecraft_sim::lanes::PURCHASE_MAX),
                    )
                    .map_or(i64::from(short[g]) * w.market.prices[g], |q| q.cost)
                })
                .sum();
            let pending: Vec<_> = Good::ALL
                .into_iter()
                .filter(|g| {
                    w.province_incoming(p.id, *g) > 0
                        && build.materials_on(w.map, p.level_of(build))[*g] > 0
                })
                .collect();
            let needs: Vec<_> = Good::ALL
                .into_iter()
                .filter(|g| short[*g] > 0)
                .map(|g| format!("{} {}", item_count(short[g]), g.name().to_lowercase()))
                .collect();
            if !needs.is_empty() && w.build_site_quote(owner, p.id, build).is_ok() {
                label(
                    card,
                    format!(
                        "Still needed: {}. Estimated material bill: {}. Contractor payment is separate.",
                        needs.join(", "),
                        money(cost)
                    ),
                    13.,
                    WARM,
                );
                // Availability is an estimate. The existing purchase validator
                // rechecks cash, sellers, stock, lane capacity and reservations.
                let available = Good::ALL
                    .into_iter()
                    .any(|g| short[g] > 0 && crate::market_ui::availability(w, p.id, g).is_ok());
                if available {
                    button(
                        card,
                        "Order available construction materials",
                        Action::ProjectMaterials(build),
                        percent(100),
                        None,
                    );
                } else {
                    label(
                        card,
                        "No missing material can be ordered right now. Check sellers and shipping, or advance a day for their stocks to replenish.",
                        12.,
                        MUTED,
                    );
                    button(
                        card,
                        "Inspect trade access",
                        Action::ProjectTask(Task::Trade),
                        percent(100),
                        None,
                    );
                }
            } else if !pending.is_empty() {
                label(
                    card,
                    "Your materials are on the way. Wait for delivery before placing the building; the same goods won't be ordered twice.",
                    13.,
                    ACCENT,
                );
            } else {
                label(card, reason, 13., WARM);
            }
        }
    }
}
