//! Read-only building inspectors. Every figure has an explicit factory/province/nation scope.
use crate::{
    construction::{Facility, Layout},
    icons::{Icons, good_art},
    runtime::Action,
    ui::{
        ACCENT, INK, INK2, LINE, MUTED, PANEL, POS, Style, WARM, art, bold, button, control, icon,
        label, money, number, section,
    },
};
use bevy::prelude::*;
use statecraft_sim::{
    Bottleneck, Build, Good, PowerKind, Province, World,
    calibration::item_count,
    plant_freight::{CAPACITY, Terminal},
};

fn row(parent: &mut ChildSpawnerCommands, build: impl FnOnce(&mut ChildSpawnerCommands)) {
    parent
        .spawn(Node {
            width: percent(100),
            flex_shrink: 0.,
            align_items: AlignItems::Center,
            column_gap: px(10),
            ..default()
        })
        .with_children(build);
}
fn column(parent: &mut ChildSpawnerCommands, build: impl FnOnce(&mut ChildSpawnerCommands)) {
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            flex_grow: 1.,
            flex_basis: px(0),
            row_gap: px(3),
            ..default()
        })
        .with_children(build);
}
pub(crate) fn meter(parent: &mut ChildSpawnerCommands, value: u64, capacity: u64, colour: Color) {
    parent
        .spawn((
            Node {
                width: percent(100),
                flex_shrink: 0.,
                height: px(5),
                border_radius: BorderRadius::all(px(3)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(LINE),
        ))
        .with_children(|track| {
            track.spawn((
                Node {
                    width: percent(
                        (value as f64 / capacity.max(1) as f64 * 100.).clamp(0., 100.) as f32,
                    ),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(colour),
            ));
        });
}
fn notice(
    parent: &mut ChildSpawnerCommands,
    icons: &Icons,
    title: &str,
    detail: &str,
    colour: Color,
) {
    parent
        .spawn((
            Node {
                width: percent(100),
                flex_shrink: 0.,
                padding: UiRect::all(px(10)),
                border: UiRect::left(px(3)),
                column_gap: px(8),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(colour),
        ))
        .with_children(|r| {
            icon(r, icons, "help", 17., colour);
            column(r, |c| {
                bold(c, title, 13., colour);
                label(c, detail, 11., INK2);
            });
        });
}
#[allow(clippy::too_many_arguments)]
fn tile(
    parent: &mut ChildSpawnerCommands,
    icons: &Icons,
    key: &str,
    title: &str,
    value: String,
    detail: String,
    fraction: Option<(u64, u64)>,
    colour: Color,
) {
    parent
        .spawn((
            Node {
                flex_grow: 1.,
                flex_basis: px(0),
                min_width: px(0),
                padding: UiRect::all(px(10)),
                flex_direction: FlexDirection::Column,
                row_gap: px(5),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(PANEL),
        ))
        .with_children(|c| {
            row(c, |r| {
                icon(r, icons, key, 15., colour);
                label(r, title, 10., MUTED);
            });
            bold(c, value, 20., INK);
            if let Some((a, b)) = fraction {
                meter(c, a, b, colour);
            }
            label(c, detail, 10., INK2);
        });
}
fn good_row(
    parent: &mut ChildSpawnerCommands,
    icons: &Icons,
    good: Good,
    main: String,
    detail: String,
    fill: Option<(u64, u64)>,
    colour: Color,
) {
    parent
        .spawn((
            Node {
                width: percent(100),
                flex_shrink: 0.,
                padding: UiRect::vertical(px(5)),
                border: UiRect::bottom(px(1)),
                column_gap: px(9),
                align_items: AlignItems::Center,
                ..default()
            },
            BorderColor::all(LINE),
        ))
        .with_children(|r| {
            art(r, icons, good_art(good), 34., 34.);
            column(r, |c| {
                row(c, |r| {
                    column(r, |name| {
                        bold(name, good.name(), 12., INK);
                    });
                    bold(r, main, 12., colour);
                });
                label(c, detail, 10., INK2);
                if let Some((a, b)) = fill {
                    meter(c, a, b, colour);
                }
            });
        });
}
fn header(parent: &mut ChildSpawnerCommands, icons: &Icons, f: &Facility, p: &Province) {
    row(parent, |r| {
        if let Some(i) = f.build.industry() {
            art(r, icons, good_art(i.output()), 44., 44.);
        } else {
            icon(r, icons, build_icon(f.build), 32., ACCENT);
        }
        column(r, |c| {
            bold(c, f.build.name(), 19., INK);
            label(c, format!("{} · Province", p.name), 11., MUTED);
        });
        button(r, "Close", Action::CancelTool, Val::Auto, None);
    });
}
fn build_icon(build: Build) -> &'static str {
    match build {
        Build::Industry(_) | Build::MachineToolWorkshop => "industry",
        Build::PowerPlant(_) | Build::Grid => "energy",
        Build::School | Build::University => "skills",
        Build::Port => "trade",
        Build::RoadAccess => "logistics",
        Build::MilitaryBase => "military",
        Build::IndustrialPark => "companies",
    }
}
/// Used both before commissioning and while an already-paid building is unfinished.
pub fn requirements(
    parent: &mut ChildSpawnerCommands,
    icons: &Icons,
    w: &World,
    p: &Province,
    build: Build,
) {
    match build {
        Build::Industry(_) | Build::MachineToolWorkshop => {
            let r = build.recipe_on(w.map).expect("production building");
            let c = &w.countries[p.owner.0 as usize];
            let batches = if build == Build::MachineToolWorkshop {
                1
            } else {
                statecraft_sim::society::batches_for(1, c.society.capacity_permille())
            };
            row(parent, |r2| {
                tile(
                    r2,
                    icons,
                    "energy",
                    "POWER AT FULL SPEED",
                    format!("{} MW", batches * r.energy),
                    format!(
                        "{} MW spare in province",
                        p.power_output.saturating_sub(p.energy_used)
                    ),
                    None,
                    ACCENT,
                );
                tile(
                    r2,
                    icons,
                    "skills",
                    "WORKERS AT FULL SPEED",
                    number(i64::from(
                        batches * statecraft_sim::society::workers_per_batch(r.workers, c.labour()),
                    )),
                    "Shared provincial workforce".into(),
                    None,
                    ACCENT,
                );
            });
            section(parent, "Daily input requirements", None);
            for &(g, q) in r.inputs {
                good_row(
                    parent,
                    icons,
                    g,
                    item_count(u64::from(q * batches)),
                    "Per day at full speed · delivered before use".into(),
                    None,
                    INK2,
                );
            }
            if r.inputs.is_empty() {
                label(
                    parent,
                    "No purchased recipe inputs. Requires a suitable resource site or farmland, workers and wages.",
                    11.,
                    INK2,
                );
            }
        }
        Build::PowerPlant(k) => {
            if let Some(g) = k.fuel() {
                good_row(
                    parent,
                    icons,
                    g,
                    "1 every 10 days".into(),
                    "Fuel for 24 MW · supplied from the province warehouse".into(),
                    None,
                    ACCENT,
                );
            } else {
                label(
                    parent,
                    "Adds 24 MW to the province grid. No fuel is consumed in the current model.",
                    12.,
                    INK2,
                );
            }
        }
        Build::Grid => {
            label(
                parent,
                "Adds 24 MW of legacy generation to the provincial grid. Drawn power lines do not transmit electricity yet.",
                12.,
                INK2,
            );
        }
        Build::School => {
            label(
                parent,
                "Needs the national education budget to pay teachers. Classrooms increase training capacity; they do not create funding.",
                12.,
                INK2,
            );
        }
        Build::University => {
            label(
                parent,
                "Needs funded lecturers and at least 40% national skills. Lecture halls do not create their own education budget.",
                12.,
                INK2,
            );
        }
        Build::Port => {
            label(
                parent,
                "Adds sea trade access and handling capacity. Actual trade still needs a partner port, paid goods and an open shipping lane.",
                12.,
                INK2,
            );
        }
        Build::IndustrialPark => {
            label(
                parent,
                "Needs road access and available generation. Provides space for eight private plant levels; investors still pay for factories and inputs.",
                12.,
                INK2,
            );
        }
        Build::MilitaryBase => {
            label(
                parent,
                "Barracks and depots. Attacks it reaches fight at full strength.",
                12.,
                INK2,
            );
        }
        Build::RoadAccess => {
            label(
                parent,
                "Provides provincial site access and retains service for older factories. New factories need a road or railway drawn to the port / warehouse.",
                12.,
                INK2,
            );
        }
    }
}

pub fn building(
    parent: &mut ChildSpawnerCommands,
    icons: &Icons,
    w: &World,
    layout: &Layout,
    f: &Facility,
) {
    let p = &w.provinces[f.province.0 as usize];
    header(parent, icons, f, p);
    if f.ready_day > w.day {
        notice(
            parent,
            icons,
            "Under construction",
            &format!(
                "{} economic days remaining. Production starts after completion.",
                f.ready_day - w.day
            ),
            ACCENT,
        );
        requirements(parent, icons, w, p, f.build);
        return;
    }
    if layout.closed(w, f) {
        notice(
            parent,
            icons,
            "Closed works",
            "This factory no longer has installed capacity. Closed works have no blue freight connection dot. Build a new works to resume production.",
            INK2,
        );
        return;
    }
    match f.build {
        Build::Industry(_) | Build::MachineToolWorkshop => {
            plant(parent, icons, w, p, layout.terminal(f))
        }
        Build::PowerPlant(k) => generation(parent, icons, w, p, Some(k)),
        Build::Grid => generation(parent, icons, w, p, None),
        Build::School => education(parent, icons, w, p, false),
        Build::University => education(parent, icons, w, p, true),
        Build::Port => port(parent, icons, w, p),
        Build::IndustrialPark => park(parent, icons, w, p),
        Build::RoadAccess => access(parent, icons, w, p),
        Build::MilitaryBase => {
            label(
                parent,
                "Keeps attacks in this and connected provinces supplied at full strength.",
                12.,
                INK2,
            );
        }
    }
    if matches!(f.build, Build::Industry(_)) && p.owner == w.player() {
        steel_ladder(parent, w, layout, p, f);
    }
    if matches!(f.build, Build::PowerPlant(_)) && p.owner == w.player() {
        let next = f.build.materials_on(w.map, p.level_of(f.build))[Good::Steel];
        let lines = 1 + layout.annexes(f).count() as u32;
        bold(
            parent,
            format!("Level {lines} · {} MW", lines * 24),
            15.,
            ACCENT,
        );
        control(
            parent,
            &format!("Upgrade · {next} steel · +24 MW"),
            Action::UpgradeFacility(f.id),
            percent(100),
            Style::Primary,
            None,
            None,
        );
    }
}

/// Steel goes in to upgrade a factory and 80% of it comes back out on a downgrade.
fn steel_ladder(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    layout: &Layout,
    p: &Province,
    f: &Facility,
) {
    let build = f.build;
    let installed = p.level_of(build);
    let next = build.materials_on(w.map, installed)[Good::Steel];
    let back = build.salvage_on(w.map, installed);
    let private = build.industry().map_or(0, |i| {
        statecraft_sim::enterprise::private_levels(w, p.id, i)
    });
    let spare = w.province_reserve(p.id)[Good::Steel] + w.province_stock(p.id)[Good::Steel];
    let opening = layout
        .annexes(f)
        .filter(|a| a.ready_day > w.day)
        .map(|a| a.ready_day - w.day)
        .max();
    let lines = 1 + layout.annexes(f).filter(|a| a.ready_day <= w.day).count();
    bold(parent, format!("Level {lines}"), 15., ACCENT);
    if lines > 1 {
        let batches: u32 = std::iter::once(f)
            .chain(layout.annexes(f).filter(|a| a.ready_day <= w.day))
            .filter_map(|line| w.plant_freight.depot_index(layout.terminal(line)))
            .map(|d| w.plant_freight.depots[d].last_batches)
            .sum();
        label(
            parent,
            format!(
                "{lines} production lines made {batches} batches today. The figures above are for line 1."
            ),
            11.,
            INK2,
        );
    }
    label(
        parent,
        match opening {
            Some(days) => {
                format!("Upgrade under way: the new production line opens in {days} days.")
            }
            None => format!(
                "Upgrading adds a production line at once, inside this building, using the same road. You have {spare} steel here."
            ),
        },
        11.,
        INK2,
    );
    control(
        parent,
        &format!("Upgrade · {next} steel"),
        Action::UpgradeFacility(f.id),
        percent(100),
        Style::Primary,
        None,
        None,
    );
    // Only worth offering when it gives something back.
    if installed > private && back > 0 {
        row(parent, |r| {
            column(r, |t| {
                label(
                    t,
                    format!("Need cash? Taking down a level returns {back} steel."),
                    11.,
                    MUTED,
                );
            });
            button(
                r,
                "Downgrade",
                Action::Downgrade(p.id.0, build),
                Val::Auto,
                None,
            );
        });
    }
    let held = w.province_reserve(p.id)[Good::Steel];
    if held > 0 {
        row(parent, |r| {
            column(r, |t| {
                bold(t, format!("{held} steel in your stockpile"), 13., INK);
                label(
                    t,
                    format!(
                        "Worth about {} at today's price.",
                        money(i64::from(held) * w.market.prices[Good::Steel])
                    ),
                    11.,
                    INK2,
                );
            });
            let abroad = w.state_exports.contains(&(p.owner, p.id, Good::Steel));
            if abroad {
                bold(r, "On sale abroad", 11., POS);
                button(
                    r,
                    "Stop",
                    Action::SellSteelAbroad(p.id.0, false),
                    Val::Auto,
                    None,
                );
            } else {
                button(
                    r,
                    "Sell abroad",
                    Action::SellSteelAbroad(p.id.0, true),
                    Val::Auto,
                    None,
                );
                button(
                    r,
                    "Sell at home",
                    Action::SellSteel(p.id.0),
                    Val::Auto,
                    None,
                );
            }
        });
    }
}

pub(crate) fn cause(status: Bottleneck) -> (&'static str, &'static str) {
    match status {
        Bottleneck::Freight => (
            "Connect this factory",
            "Draw a road or railway from this factory to the port / warehouse. Provincial road access does not deliver to new factories.",
        ),
        Bottleneck::Operating => (
            "Operating",
            "The factory is producing from its own delivered inputs.",
        ),
        Bottleneck::Idle => (
            "Waiting for first production",
            "Advance an economic day to observe this factory.",
        ),
        Bottleneck::Power => (
            "Electricity shortage",
            "Add generation or fuel in this province. The grid is shared with other factories.",
        ),
        Bottleneck::Labour => (
            "Workforce shortage",
            "Other employers share this province's workers. More input stock will not fix this bottleneck.",
        ),
        Bottleneck::Input(_) => (
            "Waiting for inputs",
            "Only goods that have arrived in this factory's store can be used. Check the highlighted inputs below.",
        ),
        Bottleneck::Storage => (
            "Output store blocked",
            "Collection needs route capacity and space at the receiving warehouse.",
        ),
        Bottleneck::Cash => (
            "Cannot fund payroll",
            "Enterprise working capital is too low to pay wages.",
        ),
        Bottleneck::Deposit => (
            "Resource exhausted",
            "This site's remaining deposit limits extraction.",
        ),
        Bottleneck::Demand => ("Waiting for buyers", "Current working orders are filled."),
        Bottleneck::Unprofitable => (
            "Production would lose money",
            "At current quotes, output is worth less than wages and recipe inputs.",
        ),
    }
}
fn plant(
    parent: &mut ChildSpawnerCommands,
    icons: &Icons,
    w: &World,
    p: &Province,
    terminal: Terminal,
) {
    let c = &w.countries[p.owner.0 as usize];
    let recipe = terminal.recipe(w.map).expect("production building");
    let depot = w.plant_freight.depot_index(terminal);
    let max = terminal.batches(c.society.capacity_permille());
    let ran = depot.map_or(0, |d| w.plant_freight.depots[d].last_batches);
    let status = depot.map_or(Bottleneck::Idle, |d| w.plant_freight.depots[d].status);
    let colour = if status == Bottleneck::Operating {
        POS
    } else {
        WARM
    };
    let (title, detail) = cause(status);
    let title = if let Bottleneck::Input(g) = status {
        format!("Waiting for {}", g.name().to_lowercase())
    } else {
        title.to_string()
    };
    notice(parent, icons, &title, detail, colour);
    row(parent, |r| {
        tile(
            r,
            icons,
            "industry",
            "OUTPUT TODAY",
            item_count(u64::from(ran * recipe.output_amount)),
            recipe.output.name().into(),
            None,
            colour,
        );
        tile(
            r,
            icons,
            "rankings",
            "UTILISATION",
            format!("{}%", ran * 100 / max.max(1)),
            format!("{ran} / {max} batches · factory #{}", terminal.unit + 1),
            Some((u64::from(ran), u64::from(max))),
            colour,
        );
    });
    row(parent, |r| {
        tile(
            r,
            icons,
            "energy",
            "POWER · USED / FULL SPEED",
            format!("{} / {} MW", ran * recipe.energy, max * recipe.energy),
            format!(
                "Grid spare: {} MW",
                p.power_output.saturating_sub(p.energy_used)
            ),
            Some((
                u64::from(ran * recipe.energy),
                u64::from(max * recipe.energy),
            )),
            if status == Bottleneck::Power {
                WARM
            } else {
                ACCENT
            },
        );
        let crew = statecraft_sim::society::workers_per_batch(recipe.workers, c.labour());
        tile(
            r,
            icons,
            "skills",
            "WORKERS · USED / FULL SPEED",
            format!("{} / {}", ran * crew, max * crew),
            format!(
                "Province spare: {}",
                w.workers(p.id).saturating_sub(p.workers_used)
            ),
            Some((u64::from(ran), u64::from(max))),
            if status == Bottleneck::Labour {
                WARM
            } else {
                ACCENT
            },
        );
    });
    let stock = depot.map_or_else(
        || w.province_stock(p.id),
        |d| w.plant_freight.depots[d].stock,
    );
    section(parent, "Inputs", Some("5-day automatic buffer".into()));
    let mut short = false;
    for &(g, q) in recipe.inputs {
        let daily = q * max;
        let have = stock[g];
        let incoming = if depot.is_some() {
            u64::from(w.plant_freight.incoming(terminal, g))
        } else {
            w.province_incoming(p.id, g)
        };
        let coverage = u64::from(have) * 10 / u64::from(daily.max(1));
        good_row(
            parent,
            icons,
            g,
            format!("{}.{} days", coverage / 10, coverage % 10),
            format!(
                "{} held · +{} arriving · {} / day",
                item_count(u64::from(have)),
                item_count(incoming),
                item_count(u64::from(daily))
            ),
            Some((u64::from(have), u64::from(daily) * 5)),
            if have < daily { WARM } else { POS },
        );
        short |= u64::from(have)
            + incoming
            + u64::from(w.province_stock(p.id)[g])
            + w.province_incoming(p.id, g)
            < u64::from(daily) * 5;
    }
    if recipe.inputs.is_empty() {
        label(
            parent,
            "No purchased recipe inputs. Extraction still needs a suitable site, wages and workers.",
            11.,
            INK2,
        );
    }
    section(parent, "Storage & collection", None);
    good_row(
        parent,
        icons,
        recipe.output,
        item_count(u64::from(stock[recipe.output])),
        "Finished output waiting for collection".into(),
        None,
        INK2,
    );
    if depot.is_some() {
        let held: u64 = stock.iter().map(|q| u64::from(*q)).sum();
        let reserved = w.plant_freight.occupied(terminal).saturating_sub(held);
        label(
            parent,
            format!(
                "{} held + {} reserved / {} shared space",
                item_count(held),
                item_count(reserved),
                item_count(u64::from(CAPACITY))
            ),
            10.,
            MUTED,
        );
        meter(parent, held + reserved, u64::from(CAPACITY), ACCENT);
    }
    freight(parent, icons, w, p, terminal);
    if short && p.owner == w.player() && w.provincial_campaign() {
        button(
            parent,
            "Fund missing inputs from treasury",
            Action::BuyInputs(terminal),
            Val::Auto,
            None,
        );
    }
}
fn freight(
    parent: &mut ChildSpawnerCommands,
    icons: &Icons,
    w: &World,
    p: &Province,
    terminal: Terminal,
) {
    let routes: Vec<_> = w
        .plant_freight
        .routes
        .iter()
        .filter(|r| r.owner == p.owner && (r.a == terminal || r.b == terminal))
        .collect();
    let legacy = w.plant_freight.legacy_service(w, terminal);
    let connected = w
        .plant_freight
        .connected_to_warehouse(terminal, p.owner, p.ports);
    let next = w
        .plant_freight
        .cargo
        .iter()
        .filter(|c| c.to == terminal)
        .map(|c| c.arrival)
        .min();
    row(parent, |r| {
        icon(r, icons, "logistics", 18., ACCENT);
        column(r, |c| {
            bold(
                c,
                if routes.is_empty() {
                    if legacy {
                        "Existing road delivery"
                    } else {
                        "No freight access"
                    }
                } else {
                    if connected {
                        "Connected to harbour / warehouse"
                    } else {
                        "Freight network has no warehouse connection"
                    }
                },
                12.,
                if !legacy && !connected { WARM } else { INK },
            );
            label(
                c,
                next.map_or_else(
                    || {
                        if routes.is_empty() && legacy {
                            "3-day local service · no delivery currently in transit".into()
                        } else {
                            "No incoming delivery currently scheduled".into()
                        }
                    },
                    |d| format!("Next delivery in {} days", d.saturating_sub(w.day)),
                ),
                10.,
                INK2,
            );
        });
    });
    if !connected {
        label(
            parent,
            "New factories require a drawn connection. Click Road or Railway, then the factory and port / warehouse; finish with Build connection.",
            11.,
            WARM,
        );
        button(
            parent,
            "Draw road",
            Action::Tool(crate::construction::Tool::Route(
                crate::construction::RouteKind::Road,
            )),
            percent(100),
            None,
        );
        button(
            parent,
            "Draw railway",
            Action::Tool(crate::construction::Tool::Route(
                crate::construction::RouteKind::Rail,
            )),
            percent(100),
            None,
        );
    }
    if !routes.is_empty() {
        let used: u64 = routes.iter().map(|r| u64::from(r.used)).sum();
        let cap: u64 = routes.iter().map(|r| u64::from(r.mode.capacity())).sum();
        label(
            parent,
            format!(
                "{} / {} dispatched today · {} connections",
                item_count(used),
                item_count(cap),
                routes.len()
            ),
            10.,
            MUTED,
        );
        meter(parent, used, cap, if used >= cap { WARM } else { POS });
    }
}

fn generation(
    parent: &mut ChildSpawnerCommands,
    icons: &Icons,
    w: &World,
    p: &Province,
    kind: Option<PowerKind>,
) {
    let low = p.power_output < p.energy;
    notice(
        parent,
        icons,
        if low {
            "Provincial generation constrained"
        } else {
            "Generation available"
        },
        "This station feeds the provincial grid. Generation and demand are shared across the province.",
        if low { WARM } else { POS },
    );
    row(parent, |r| {
        tile(
            r,
            icons,
            "energy",
            "THIS BUILDING · RATED",
            "24 MW".into(),
            "Installed generation per building".into(),
            None,
            ACCENT,
        );
        tile(
            r,
            icons,
            "energy",
            "PROVINCE · AVAILABLE",
            format!("{} / {} MW", p.power_output, p.energy),
            format!("{} MW in use", p.energy_used),
            Some((u64::from(p.power_output), u64::from(p.energy))),
            if low { WARM } else { POS },
        );
    });
    section(
        parent,
        "Provincial grid load",
        Some(format!("{} / {} MW", p.energy_used, p.power_output)),
    );
    meter(
        parent,
        u64::from(p.energy_used),
        u64::from(p.power_output),
        if p.energy_used >= p.power_output {
            WARM
        } else {
            POS
        },
    );
    if let Some(k) = kind
        && let Some(g) = k.fuel()
    {
        let held = w.province_stock(p.id)[g];
        let incoming = w.province_incoming(p.id, g);
        let rated = p.generation[k.index()];
        let energy = u64::from(held) * u64::from(statecraft_sim::power::FUEL_MW_DAYS)
            + u64::from(p.fuel_credit[k.index()]);
        let days = energy * 10 / u64::from(rated.max(1));
        section(
            parent,
            "Shared provincial fuel",
            Some(format!("{}.{} days at full rate", days / 10, days % 10)),
        );
        good_row(
            parent,
            icons,
            g,
            item_count(u64::from(held)),
            format!(
                "+{} arriving · this building uses 1 every 10 days at full output",
                item_count(incoming)
            ),
            Some((energy, u64::from(rated) * 5)),
            if energy < u64::from(rated) { WARM } else { POS },
        );
        label(
            parent,
            "Fuel is held in the province warehouse, shared by generators of this type. Stored MW-days also count toward coverage.",
            10.,
            MUTED,
        );
    } else {
        label(
            parent,
            if kind.is_some() {
                "No fuel required. Renewable variability is not simulated."
            } else {
                "Legacy generation has no tracked fuel requirement. Drawn power lines do not transmit electricity yet."
            },
            11.,
            INK2,
        );
    }
}
fn education(
    parent: &mut ChildSpawnerCommands,
    icons: &Icons,
    w: &World,
    p: &Province,
    university: bool,
) {
    let c = &w.countries[p.owner.0 as usize];
    let residents: u32 = w
        .settlements
        .iter()
        .filter(|s| s.province == p.id)
        .map(|s| s.population)
        .sum();
    let seats = if university {
        statecraft_sim::society::UNIVERSITY_SEATS
    } else {
        statecraft_sim::society::SCHOOL_SEATS
    };
    let levels = if university {
        p.universities
    } else {
        p.schools
    };
    let pupils = if university {
        statecraft_sim::society::student_age(residents)
    } else {
        statecraft_sim::society::school_age(residents)
    };
    let allocation = (c.report.public_services + c.report.public_transfers)
        * i64::from(c.society.education)
        / 1000;
    let skill_ok = !university || c.society.skills >= statecraft_sim::society::UNIVERSITY_SKILLS;
    let funded = allocation > 0;
    let (title, detail, colour) = if !c.society.active {
        (
            "Installed education capacity",
            "Public-service funding is not simulated in this fixture.",
            ACCENT,
        )
    } else if !skill_ok {
        (
            "Limited skilled lecturers",
            "Lecture halls contribute in proportion to national skills. Building a new university requires 40% skills.",
            WARM,
        )
    } else if w.day == 0 {
        (
            "Awaiting the first budget",
            "Classrooms need nationally funded teachers or lecturers to train students.",
            ACCENT,
        )
    } else if !funded {
        (
            "Education funding missing",
            "Allocate education spending in the national budget. Buildings alone do not train students.",
            WARM,
        )
    } else {
        (
            "Education budget allocated",
            "Training depends on paid staff, national skills and governance. The budget is national, not assigned per building.",
            POS,
        )
    };
    notice(parent, icons, title, detail, colour);
    row(parent, |r| {
        tile(
            r,
            icons,
            "skills",
            "THIS BUILDING · SEATS",
            number(i64::from(seats) * i64::from(w.people_per_resident)),
            "Installed capacity; not measured attendance".into(),
            None,
            ACCENT,
        );
        tile(
            r,
            icons,
            "economy",
            "NATIONAL EDUCATION",
            money(allocation),
            "Last day · gross budget allocation".into(),
            None,
            if funded { POS } else { WARM },
        );
    });
    let capacity = u64::from(seats) * u64::from(levels);
    let eligible = u64::from(pupils);
    section(
        parent,
        "Province classroom capacity",
        Some(format!(
            "{}% covered",
            capacity.min(eligible) * 100 / eligible.max(1)
        )),
    );
    meter(parent, capacity, eligible, ACCENT);
    label(
        parent,
        format!(
            "{} seats for {} eligible students in the province",
            number((capacity * u64::from(w.people_per_resident)) as i64),
            number((eligible * u64::from(w.people_per_resident)) as i64)
        ),
        11.,
        INK2,
    );
    section(
        parent,
        "National skills",
        Some(format!("{}%", c.society.skills / 10000)),
    );
    meter(parent, u64::from(c.society.skills), 1_000_000, POS);
    label(
        parent,
        "Electricity use and goods consumption are not tracked for public services yet.",
        10.,
        MUTED,
    );
}
fn port(parent: &mut ChildSpawnerCommands, icons: &Icons, w: &World, p: &Province) {
    let lanes: Vec<_> = w
        .routes
        .iter()
        .filter(|r| r.sea && (r.a == p.owner || r.b == p.owner))
        .collect();
    let active = lanes
        .iter()
        .filter(|r| r.enabled && w.lane_capacity(r) > 0)
        .count();
    notice(
        parent,
        icons,
        if active == 0 {
            "No active sea trade lane"
        } else {
            "Sea trade access available"
        },
        "Imports and exports need both countries' ports, an open lane, stock and a funded buyer.",
        if active == 0 { WARM } else { POS },
    );
    row(parent, |r| {
        tile(
            r,
            icons,
            "trade",
            "THIS PORT · CAPACITY",
            format!(
                "{} / day",
                item_count(u64::from(
                    statecraft_sim::PORT_STEP * statecraft_sim::LANE_SCALE
                ))
            ),
            "Added to each eligible sea lane".into(),
            None,
            ACCENT,
        );
        tile(
            r,
            icons,
            "logistics",
            "NATIONAL SEA LANES",
            active.to_string(),
            format!("{} recorded sea links", lanes.len()),
            None,
            if active > 0 { POS } else { WARM },
        );
    });
    section(parent, "Cargo at this province", None);
    let stock = w.province_stock(p.id);
    let mut shown = 0;
    for g in Good::ALL {
        let incoming = w.province_incoming(p.id, g);
        if stock[g] == 0 && incoming == 0 {
            continue;
        }
        good_row(
            parent,
            icons,
            g,
            item_count(u64::from(stock[g])),
            format!(
                "+{} arriving · shared warehouse stock",
                item_count(incoming)
            ),
            None,
            INK2,
        );
        shown += 1;
        if shown == 5 {
            break;
        }
    }
    if shown == 0 {
        label(parent, "No warehouse cargo held or arriving.", 11., MUTED);
    }
    section(parent, "Sea-lane traffic · nation", None);
    for lane in lanes.iter().take(4) {
        let other = if lane.a == p.owner { lane.b } else { lane.a };
        let cap = w.lane_capacity(lane);
        row(parent, |r| {
            column(r, |c| {
                label(c, &w.countries[other.0 as usize].name, 12., INK);
            });
            label(
                r,
                format!(
                    "{} / {} today",
                    item_count(u64::from(lane.last_volume)),
                    item_count(u64::from(cap))
                ),
                11.,
                INK2,
            );
        });
        meter(
            parent,
            u64::from(lane.last_volume),
            u64::from(cap),
            if cap == 0 || lane.last_volume >= cap {
                WARM
            } else {
                POS
            },
        );
    }
    label(
        parent,
        "Lane use is national and shared in both directions. Separate berth queues, per-port traffic and port electricity demand are not tracked yet.",
        10.,
        MUTED,
    );
}
fn park(parent: &mut ChildSpawnerCommands, icons: &Icons, w: &World, p: &Province) {
    let road = p.road_access > 0;
    let power = p.energy > 0 && (w.day == 0 || p.power_output > 0);
    let free = w.park_space(p.id);
    notice(
        parent,
        icons,
        if !road {
            "Road access missing"
        } else if !power {
            "Grid power missing"
        } else if free == 0 {
            "Serviced sites filled"
        } else {
            "Ready for private investment"
        },
        "Roads and available generation service the sites. Investors still need capital, demand, skills and delivered inputs.",
        if road && power && free > 0 { POS } else { WARM },
    );
    row(parent, |r| {
        tile(
            r,
            icons,
            "companies",
            "THIS PARK",
            "8 plant levels".into(),
            "Private industrial site capacity".into(),
            None,
            ACCENT,
        );
        tile(
            r,
            icons,
            "industry",
            "PROVINCE · FREE SITES",
            format!("{free} levels"),
            format!("{} parks in province", p.industrial_parks),
            None,
            if free > 0 { POS } else { WARM },
        );
    });
    section(parent, "Site requirements", None);
    row(parent, |r| {
        icon(r, icons, "logistics", 18., if road { POS } else { WARM });
        label(
            r,
            if road {
                "Provincial road access available"
            } else {
                "Build provincial road access"
            },
            12.,
            INK2,
        );
    });
    row(parent, |r| {
        icon(r, icons, "energy", 18., if power { POS } else { WARM });
        label(
            r,
            format!("{} MW generation available in province", p.power_output),
            12.,
            INK2,
        );
    });
}
fn access(parent: &mut ChildSpawnerCommands, icons: &Icons, w: &World, p: &Province) {
    notice(
        parent,
        icons,
        if p.road_access > 0 {
            "Local delivery service available"
        } else {
            "Road access missing"
        },
        "New factories require drawn roads or railways to the port / warehouse. This building alone does not commission those connections.",
        if p.road_access > 0 { POS } else { WARM },
    );
    let factories = w
        .plant_freight
        .depots
        .iter()
        .filter(|d| d.terminal.province == p.id)
        .count();
    let loads = w
        .plant_freight
        .cargo
        .iter()
        .filter(|c| c.from.province == p.id && c.path.is_empty())
        .count();
    row(parent, |r| {
        tile(
            r,
            icons,
            "logistics",
            "LOCAL DELIVERY TIME",
            "3 days".into(),
            "Existing warehouse service".into(),
            None,
            ACCENT,
        );
        tile(
            r,
            icons,
            "industry",
            "PROVINCE FACTORIES",
            factories.to_string(),
            format!("{loads} local-service loads in transit"),
            None,
            POS,
        );
    });
    label(
        parent,
        "Inter-province corridors have their own capacity. This access building does not expand them or provide electricity.",
        11.,
        INK2,
    );
}

pub fn connection(
    parent: &mut ChildSpawnerCommands,
    icons: &Icons,
    w: &World,
    route: &crate::construction::RoutePlan,
) {
    use crate::construction::RouteKind;
    row(parent, |r| {
        icon(
            r,
            icons,
            if route.kind == RouteKind::Power {
                "energy"
            } else {
                "logistics"
            },
            30.,
            ACCENT,
        );
        bold(r, route.kind.name(), 19., INK);
    });
    let active = w.plant_freight.routes.iter().find(|r| {
        let kind = match r.mode {
            statecraft_sim::plant_freight::Mode::Road => RouteKind::Road,
            statecraft_sim::plant_freight::Mode::Rail => RouteKind::Rail,
        };
        route.kind == kind
            && r.points
                .iter()
                .map(|p| (p.x, p.z))
                .eq(route.points.iter().map(|p| (p.x, p.z)))
    });
    if let Some(r) = active {
        let cap = u64::from(r.mode.capacity());
        let used = u64::from(r.used);
        notice(
            parent,
            icons,
            if used >= cap {
                "Freight capacity fully used"
            } else {
                "Freight connection active"
            },
            "Capacity is shared by every good in both directions. Full connections delay the next load.",
            if used >= cap { WARM } else { POS },
        );
        row(parent, |row| {
            tile(
                row,
                icons,
                "logistics",
                "DAILY CAPACITY",
                item_count(cap),
                "Shared in both directions".into(),
                None,
                ACCENT,
            );
            tile(
                row,
                icons,
                "trade",
                "DISPATCHED TODAY",
                item_count(used),
                format!("{}% of capacity", used * 100 / cap.max(1)),
                Some((used, cap)),
                if used >= cap { WARM } else { POS },
            );
        });
        label(
            parent,
            "New connections take 4–30 economic days per leg, based on length and mode. Older routes retain their saved timing. Crossings alone do not create junctions.",
            11.,
            INK2,
        );
    } else {
        notice(
            parent,
            icons,
            "Saved plan",
            if route.kind == RouteKind::Power {
                "Power lines do not transmit electricity in the current model. Generation is shared within each province."
            } else {
                "This drawing is not registered as a freight connection. Build a paid connection between completed terminals to carry goods."
            },
            ACCENT,
        );
    }
}

/// The short headline of a [`cause`].
pub(crate) fn status_line((title, _): (&'static str, &'static str)) -> &'static str {
    title
}
