//! Panels for the campaign's decisions: policy, companies, market intelligence,
//! diplomacy, military, technology and the economy adviser. Every figure is read
//! from the simulation; nothing here estimates or stores state.
use crate::icons::Icons;
use crate::runtime::{Action, Game};
use crate::ui::{
    ACCENT, CARD, INK, INK2, LINE, MUTED, POS, WARM, art, bold, button, flag, label, ledger,
    metric, number, section,
};
use bevy::prelude::*;
use statecraft_sim::{
    Act, Bottleneck, CountryId, Good, Industry, World, enterprise, geopolitics, history, lanes,
};

fn row(parent: &mut ChildSpawnerCommands, build: impl FnOnce(&mut ChildSpawnerCommands)) {
    parent
        .spawn((
            Node {
                width: percent(100),
                min_height: px(38),
                align_items: AlignItems::Center,
                column_gap: px(8),
                flex_wrap: FlexWrap::Wrap,
                row_gap: px(4),
                padding: UiRect::vertical(px(4)),
                border: UiRect::bottom(px(1)),
                ..default()
            },
            BorderColor::all(LINE),
        ))
        .with_children(build);
}
fn grow(parent: &mut ChildSpawnerCommands, build: impl FnOnce(&mut ChildSpawnerCommands)) {
    parent
        .spawn(Node {
            flex_grow: 1.,
            flex_direction: FlexDirection::Column,
            min_width: px(140),
            ..default()
        })
        .with_children(build);
}
fn bars(parent: &mut ChildSpawnerCommands, values: &[i64], color: Color) {
    let max = values.iter().copied().max().unwrap_or(0).max(1);
    parent
        .spawn(Node {
            height: px(36),
            width: percent(100),
            align_items: AlignItems::FlexEnd,
            column_gap: px(2),
            ..default()
        })
        .with_children(|b| {
            for v in values {
                b.spawn((
                    Node {
                        flex_grow: 1.,
                        height: percent((*v as f32 / max as f32 * 100.).max(2.)),
                        ..default()
                    },
                    BackgroundColor(color),
                ));
            }
        });
}
fn pct(permille: u16) -> String {
    format!("{}.{}%", permille / 10, permille % 10)
}
fn name(w: &World, c: CountryId) -> &str {
    &w.countries[c.0 as usize].name
}

/// Country › Budget: the economic levers and what they did today.
pub fn policy(parent: &mut ChildSpawnerCommands, w: &World, c: &statecraft_sim::Country) {
    let p = &c.policy;
    let mine = c.id == w.player();
    section(
        parent,
        "Economic policy",
        Some("applies from tomorrow".into()),
    );
    let lever = |parent: &mut ChildSpawnerCommands,
                 title: &str,
                 value: String,
                 hint: &str,
                 index: u8,
                 step: i16| {
        row(parent, |r| {
            grow(r, |t| {
                label(t, title, 13., INK2);
                label(t, hint, 11., MUTED);
            });
            if mine && step != 0 {
                button(r, "−", Action::Policy(index, -step), px(28), None);
            }
            bold(r, value, 14., INK);
            if mine {
                let text = if step == 0 { "Change" } else { "+" };
                button(
                    r,
                    text,
                    Action::Policy(index, step),
                    px(if step == 0 { 70. } else { 28. }),
                    None,
                );
            }
        });
    };
    lever(
        parent,
        "Sales tax",
        pct(p.tax),
        "Treasury income; leaves firms less cash",
        0,
        25,
    );
    lever(
        parent,
        "Spending pace",
        format!("{} days", p.spending_days),
        "Days to pay out the treasury; slower saves for projects",
        1,
        10,
    );
    lever(
        parent,
        "Import tariff",
        pct(p.tariff),
        "Paid by importers; strains partner relations",
        2,
        50,
    );
    lever(
        parent,
        "Foreign companies",
        if p.foreign_investment {
            "Welcome"
        } else {
            "Closed"
        }
        .into(),
        "They build and hire here; their profits go home",
        3,
        0,
    );
    lever(
        parent,
        "Priority industry",
        p.priority
            .map_or("None".into(), |i| i.recipe().name.to_string()),
        "Treasury co-funds 30% of private projects in it",
        4,
        0,
    );
    let r = &c.report;
    let unit = &c.currency;
    ledger(
        parent,
        "Wage level",
        format!("{}% of base", c.wage / 10),
        INK,
    );
    ledger(
        parent,
        "Tariffs collected",
        format!("{} {unit} / day", number(r.tariffs)),
        INK,
    );
    ledger(
        parent,
        "Private investment",
        format!("{} {unit} / day", number(r.private_investment)),
        POS,
    );
    ledger(
        parent,
        "Profits sent abroad",
        format!("{} {unit} / day", number(r.repatriated)),
        WARM,
    );
    ledger(
        parent,
        "Income from companies abroad",
        format!("{} {unit} / day", number(r.foreign_income)),
        POS,
    );
    ledger(
        parent,
        "Soldiers' pay",
        format!("{} {unit} / day", number(r.military)),
        INK,
    );
}

/// Economy › Companies: who owns what, here and abroad.
pub fn companies(parent: &mut ChildSpawnerCommands, w: &World, game: &Game) {
    let c = &w.countries[game.inspected_country().0 as usize];
    parent
        .spawn((
            Node {
                height: px(70),
                width: percent(100),
                ..default()
            },
            BackgroundColor(CARD),
        ))
        .with_children(|row| {
            metric(
                row,
                "Enterprise cash",
                number(c.industry_cash),
                &c.currency,
                INK,
            );
            metric(
                row,
                "Wage level",
                format!("{}%", c.wage / 10),
                "of base",
                INK,
            );
            metric(
                row,
                "Private investment",
                number(c.report.private_investment),
                "today",
                POS,
            );
        });
    label(
        parent,
        "Firms reinvest spare cash in their most profitable project, and companies from skilled, high-saving countries invest abroad where labour is idle. Plants the treasury builds stay state-owned.",
        12.,
        MUTED,
    );
    let list = |parent: &mut ChildSpawnerCommands, title: &str, abroad: bool| {
        let mut owned: Vec<_> = w
            .companies
            .iter()
            .filter(|co| {
                let host = w.provinces[co.province.0 as usize].owner;
                if abroad {
                    co.home == c.id && host != c.id
                } else {
                    host == c.id
                }
            })
            .collect();
        owned.sort_by_key(|co| (std::cmp::Reverse(co.levels), co.province.0));
        section(parent, title, Some(format!("{}", owned.len())));
        if owned.is_empty() {
            label(parent, "None yet.", 13., MUTED);
        }
        for co in owned.iter().take(24) {
            row(parent, |r| {
                grow(r, |t| {
                    bold(t, co.name(w), 13., INK);
                    let host = w.provinces[co.province.0 as usize].owner;
                    label(
                        t,
                        format!(
                            "{} · {} · {}",
                            w.provinces[co.province.0 as usize].name,
                            if abroad {
                                name(w, host).to_string()
                            } else if co.home == c.id {
                                "domestic".into()
                            } else {
                                "foreign-owned".into()
                            },
                            if co.levels == 0 {
                                "building".into()
                            } else {
                                format!("{} levels", co.levels)
                            }
                        ),
                        11.,
                        MUTED,
                    );
                });
                bold(
                    r,
                    format!("{} / month", number(co.profit_last)),
                    13.,
                    if co.profit_last >= 0 { POS } else { WARM },
                );
            });
        }
    };
    list(parent, &format!("Companies in {}", c.name), false);
    list(parent, &format!("{} companies abroad", c.name), true);
    section(parent, "Installed levels by owner", None);
    for i in Industry::ALL {
        let (mut total, mut private) = (0_u32, 0_u32);
        for p in w.provinces.iter().filter(|p| p.owner == c.id) {
            total += u32::from(p.industries[i.index()]);
            private += u32::from(enterprise::private_levels(w, p.id, i));
        }
        if total > 0 {
            ledger(
                parent,
                i.recipe().name,
                format!("{total} · {} state, {private} private", total - private),
                INK,
            );
        }
    }
}

/// Twelve-month production and export sums per country for a good.
fn year_totals(w: &World, good: Good) -> (Vec<u64>, Vec<u64>) {
    let n = w.countries.len();
    let (mut made, mut sold) = (vec![0; n], vec![0; n]);
    for snap in w.history.iter().rev().take(12) {
        for ci in 0..n {
            made[ci] += snap.produced.get(ci).map_or(0, |p| p[good.index()]);
            sold[ci] += snap.exported.get(ci).map_or(0, |p| p[good.index()]);
        }
    }
    (made, sold)
}
fn leaders(w: &World, values: &[u64]) -> Vec<(CountryId, u64)> {
    let mut list: Vec<_> = values
        .iter()
        .enumerate()
        .filter(|(_, v)| **v > 0)
        .map(|(i, v)| (CountryId(i as u16), *v))
        .collect();
    list.sort_by_key(|(c, v)| (std::cmp::Reverse(*v), c.0));
    let _ = w;
    list
}
fn ranking(parent: &mut ChildSpawnerCommands, w: &World, title: &str, values: &[u64], unit: &str) {
    let total: u64 = values.iter().sum();
    section(
        parent,
        title,
        Some(format!("world {} {unit}", number(total as i64))),
    );
    let list = leaders(w, values);
    if list.is_empty() {
        label(
            parent,
            "No recorded months yet; history starts after 30 days.",
            12.,
            MUTED,
        );
    }
    for (place, (c, v)) in list.iter().take(6).enumerate() {
        ledger(
            parent,
            &format!("{}. {}", place + 1, name(w, *c)),
            format!("{} {unit} · {}%", number(*v as i64), v * 100 / total.max(1)),
            if *c == w.player() { ACCENT } else { INK },
        );
    }
}

/// Economy › Markets, below the quotes: who makes, sells, holds and owns a good.
pub fn intelligence(parent: &mut ChildSpawnerCommands, w: &World, good: Good) {
    section(
        parent,
        &format!("World market intelligence · {}", good.name()),
        None,
    );
    let (made, sold) = year_totals(w, good);
    ranking(parent, w, "Largest producers · last 12 months", &made, "t");
    ranking(parent, w, "Largest exporters · last 12 months", &sold, "t");
    // Geological potential is not production: only iron ore and farmland are modelled.
    let n = w.countries.len();
    let mut endowment = vec![0_u64; n];
    for p in &w.provinces {
        endowment[p.owner.0 as usize] += match good {
            Good::IronOre => u64::from(p.iron_deposit),
            Good::Grain | Good::Food => u64::from(p.fertile),
            _ => 0,
        };
    }
    match good {
        Good::IronOre => ranking(parent, w, "Known iron reserves", &endowment, "t"),
        Good::Grain | Good::Food => {
            ranking(parent, w, "Farmland provinces", &endowment, "provinces")
        }
        _ => {}
    }
    // Capacity by owner country: companies by their home, the rest by the state.
    let mut owners = vec![0_u64; n];
    let industry = Industry::ALL
        .into_iter()
        .find(|i| i.recipe().output == good)
        .expect("one industry per good");
    for p in &w.provinces {
        let installed = u64::from(p.industries[industry.index()]);
        let private = u64::from(enterprise::private_levels(w, p.id, industry));
        owners[p.owner.0 as usize] += installed - private;
    }
    for co in w.companies.iter().filter(|co| co.industry == industry) {
        owners[co.home.0 as usize] += u64::from(co.levels);
    }
    ranking(parent, w, "Capacity by owner country", &owners, "levels");
    // How the current leader's share and the price moved, month by month.
    let months: Vec<_> = w.history.iter().rev().take(24).rev().collect();
    if let Some((leader, _)) = leaders(w, &made).first() {
        let share: Vec<i64> = months
            .iter()
            .map(|m| {
                let total: u64 = m.produced.iter().map(|p| p[good.index()]).sum();
                let mine = m
                    .produced
                    .get(leader.0 as usize)
                    .map_or(0, |p| p[good.index()]);
                (mine * 1_000 / total.max(1)) as i64
            })
            .collect();
        section(
            parent,
            &format!("{}'s share of world output", name(w, *leader)),
            Some(format!("{} months", months.len())),
        );
        bars(parent, &share, ACCENT);
    }
    let prices: Vec<i64> = months.iter().map(|m| m.prices[good.index()]).collect();
    if !prices.is_empty() {
        section(
            parent,
            "Month-end world price",
            Some(format!("now {} Crowns / t", w.market.prices[good.index()])),
        );
        bars(parent, &prices, POS);
    }
}

/// Rankings › GDP: value added from goods production, every nation, ranked by
/// real GDP (constant base prices) so falling prices do not read as collapse.
pub fn output_rankings(parent: &mut ChildSpawnerCommands, w: &World) {
    let n = w.countries.len();
    let gdp: Vec<i64> = (0..n)
        .map(|i| history::yearly_gdp(w, CountryId(i as u16)))
        .collect();
    let real: Vec<i64> = (0..n)
        .map(|i| history::yearly_real_gdp(w, CountryId(i as u16)))
        .collect();
    let output: Vec<i64> = (0..n)
        .map(|i| history::yearly_output(w, CountryId(i as u16)))
        .collect();
    section(
        parent,
        "GDP from goods production · yearly rate",
        Some(format!("{} recorded months", w.history.len().min(12))),
    );
    label(
        parent,
        "Real GDP: output of farms, mines and works less the inputs they used, valued at constant base prices, so it moves only with quantities. Nominal GDP uses the month's world prices. Services, construction and government are not counted, so rich economies are understated. History begins after the first 30 days.",
        12.,
        MUTED,
    );
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|i| (std::cmp::Reverse(real[*i]), *i));
    let people = |i: usize| w.people(CountryId(i as u16)).max(1);
    for (place, i) in order.into_iter().enumerate() {
        let c = &w.countries[i];
        let you = c.id == w.player();
        ledger(
            parent,
            &format!(
                "{}. {}{}",
                place + 1,
                c.name,
                if you { " (you)" } else { "" }
            ),
            format!(
                "real {} · per million people {} · nominal {} · gross output {}",
                number(real[i]),
                number((real[i] as i128 * 1_000_000 / people(i) as i128) as i64),
                number(gdp[i]),
                number(output[i])
            ),
            if you { ACCENT } else { INK },
        );
    }
}

/// Diplomacy › Relations: one row and a set of actions per foreign country.
pub fn diplomacy(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    icons: &Icons,
    sim: &statecraft_sim::Simulation,
) {
    let me = w.player();
    let mine = &w.countries[me.0 as usize];
    section(
        parent,
        "Foreign relations",
        Some(format!(
            "{} allies · {} trade pacts · {} wars",
            mine.policy.allies.len(),
            mine.policy.agreements.len(),
            w.wars
                .iter()
                .filter(|x| x.attacker == me || x.defender == me)
                .count()
        )),
    );
    label(
        parent,
        "Trade pacts remove tariffs both ways (AI needs relations +10). Alliances bring help when attacked (+50). Sanctions stop trade and investment. Aid moves 500 Crowns from your treasury. War needs a land border or a shipping lane.",
        12.,
        MUTED,
    );
    let mut others: Vec<_> = w.countries.iter().filter(|c| c.id != me).collect();
    others.sort_by_key(|c| {
        (
            std::cmp::Reverse(geopolitics::relation(w, me, c.id)),
            c.id.0,
        )
    });
    for c in others {
        let id = c.id.0;
        let rel = geopolitics::relation(w, me, c.id);
        let lane = w
            .routes
            .iter()
            .position(|r| (r.a == me && r.b == c.id) || (r.b == me && r.a == c.id));
        let war = geopolitics::at_war(w, me, c.id);
        row(parent, |r| {
            art(r, icons, &crate::icons::portrait(&c.flag), 28., 35.);
            flag(r, icons, &c.flag, 24.);
            grow(r, |t| {
                bold(t, &c.name, 13., INK);
                let mut tags = vec![];
                if war {
                    tags.push("AT WAR".to_string());
                }
                if mine.policy.allies.contains(&c.id) {
                    tags.push("ally".into());
                }
                if mine.policy.agreements.contains(&c.id) {
                    tags.push("trade pact".into());
                }
                if mine.policy.embargo.contains(&c.id) {
                    tags.push("sanctioned by you".into());
                }
                if c.policy.embargo.contains(&me) {
                    tags.push("sanctions you".into());
                }
                if let Some(l) = lane {
                    tags.push(format!("lane {} t/day", w.routes[l].capacity));
                }
                tags.push(format!("{} divisions", c.army.divisions));
                label(t, tags.join(" · "), 11., if war { WARM } else { MUTED });
            });
            bold(
                r,
                format!("{rel:+}"),
                14.,
                if rel >= 10 {
                    POS
                } else if rel <= -30 {
                    WARM
                } else {
                    INK
                },
            );
        });
        parent
            .spawn(Node {
                width: percent(100),
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(6),
                row_gap: px(4),
                padding: UiRect::bottom(px(6)),
                ..default()
            })
            .with_children(|b| {
                let pact = mine.policy.agreements.contains(&c.id);
                button(
                    b,
                    if pact { "End pact" } else { "Trade pact" },
                    Action::Diplomacy(id, Act::Agreement(!pact)),
                    Val::Auto,
                    None,
                );
                let ally = mine.policy.allies.contains(&c.id);
                button(
                    b,
                    if ally { "Leave alliance" } else { "Ally" },
                    Action::Diplomacy(id, Act::Alliance(!ally)),
                    Val::Auto,
                    None,
                );
                let sanctioned = mine.policy.embargo.contains(&c.id);
                button(
                    b,
                    if sanctioned {
                        "Lift sanctions"
                    } else {
                        "Sanction"
                    },
                    Action::Diplomacy(id, Act::Embargo(!sanctioned)),
                    Val::Auto,
                    None,
                );
                button(
                    b,
                    "Aid 500",
                    Action::Diplomacy(id, Act::Aid(500)),
                    Val::Auto,
                    None,
                );
                match lane {
                    Some(l) => {
                        let (cost, _) = lanes::expand_cost(w.routes[l].travel_days);
                        button(
                            b,
                            &format!("Expand lane ({cost})"),
                            Action::ExpandLane(l as u16),
                            Val::Auto,
                            None,
                        );
                    }
                    None => {
                        let (cost, _) = lanes::open_cost(lanes::travel_days(w, me, c.id));
                        button(
                            b,
                            &format!("Open lane ({cost} + 4 t steel)"),
                            Action::OpenLane(id),
                            Val::Auto,
                            None,
                        );
                    }
                }
                if war {
                    button(
                        b,
                        "Seek peace",
                        Action::Diplomacy(id, Act::Peace),
                        Val::Auto,
                        None,
                    );
                } else if sim.reachable(me, c.id) {
                    button(
                        b,
                        "Declare war",
                        Action::Diplomacy(id, Act::DeclareWar),
                        Val::Auto,
                        None,
                    );
                }
            });
    }
}

/// Military › Forces: raise and keep divisions; fight and end wars.
pub fn military(parent: &mut ChildSpawnerCommands, w: &World, sim: &statecraft_sim::Simulation) {
    let me = w.player();
    let c = &w.countries[me.0 as usize];
    parent
        .spawn((
            Node {
                height: px(70),
                width: percent(100),
                ..default()
            },
            BackgroundColor(CARD),
        ))
        .with_children(|row| {
            metric(
                row,
                "Divisions",
                c.army.divisions.to_string(),
                &format!("of {} manpower", geopolitics::manpower(w, me)),
                INK,
            );
            metric(
                row,
                "Readiness",
                format!("{}%", c.army.readiness / 10_000),
                "equipment",
                INK,
            );
            metric(
                row,
                "Upkeep",
                number(i64::from(c.army.divisions) * geopolitics::DIVISION_PAY),
                "Crowns / day",
                WARM,
            );
        });
    row(parent, |r| {
        grow(r, |t| {
            label(t, "Raise divisions", 13., INK2);
            label(
                t,
                format!(
                    "Each: {} Crowns, 3 t steel and 2 t tools; {} Crowns a day; 1 t tools a month per 4 divisions",
                    geopolitics::DIVISION_COST,
                    geopolitics::DIVISION_PAY
                ),
                11.,
                MUTED,
            );
        });
        button(r, "Stand down 1", Action::Recruit(-1), Val::Auto, None);
        button(r, "+1", Action::Recruit(1), px(40), None);
        button(r, "+5", Action::Recruit(5), px(40), None);
    });
    label(
        parent,
        "Strength is divisions × readiness × plant capacity. Every ten days of war both sides take losses; a side clearly stronger takes a bordering province, or overseas a landing its shipping lanes can supply (two divisions per tonne of lane capacity). Peace keeps what was taken.",
        12.,
        MUTED,
    );
    section(parent, "Wars", Some(w.wars.len().to_string()));
    if w.wars.is_empty() {
        label(parent, "The world is at peace.", 13., MUTED);
    }
    for war in &w.wars {
        let ours = war.attacker == me || war.defender == me;
        row(parent, |r| {
            grow(r, |t| {
                bold(
                    t,
                    format!(
                        "{} against {}",
                        name(w, war.attacker),
                        name(w, war.defender)
                    ),
                    13.,
                    if ours { WARM } else { INK },
                );
                label(
                    t,
                    format!(
                        "Day {} · strength {} vs {} · {} provinces changed hands · losses {} / {}",
                        w.day - war.started,
                        sim.front_strength(war.attacker, war.defender) / 1_000,
                        geopolitics::strength(w, war.defender) / 1_000,
                        war.taken.len(),
                        war.attacker_losses,
                        war.defender_losses
                    ),
                    11.,
                    MUTED,
                );
            });
            if ours {
                let enemy = if war.attacker == me {
                    war.defender
                } else {
                    war.attacker
                };
                button(
                    r,
                    "Seek peace",
                    Action::Diplomacy(enemy.0, Act::Peace),
                    Val::Auto,
                    None,
                );
            }
        });
    }
    news(parent, w);
}

pub fn news(parent: &mut ChildSpawnerCommands, w: &World) {
    section(parent, "World news", None);
    if w.news.is_empty() {
        label(parent, "Nothing reported yet.", 12., MUTED);
    }
    for n in w.news.iter().rev().take(12) {
        ledger(parent, &n.text, format!("day {}", n.day), INK2);
    }
}

/// Technology › Research: the skills each industry needs.
pub fn technology(parent: &mut ChildSpawnerCommands, w: &World) {
    let c = &w.countries[w.player().0 as usize];
    let s = &c.society;
    section(
        parent,
        "Industrial capabilities",
        Some(format!("national skills {}%", s.skills / 10_000)),
    );
    label(
        parent,
        "Advanced works need trained people before they can be built. Skills come from education spending (Country › Budget) and grow over years. Foreign companies bring their own managers and can build with 10 points less.",
        12.,
        MUTED,
    );
    for i in Industry::ALL {
        let need = i.skill_required();
        let open = s.skills >= need;
        let foreign = s.skills + geopolitics::KNOW_HOW >= need;
        row(parent, |r| {
            grow(r, |t| {
                bold(t, i.recipe().name, 13., INK);
                let inputs: Vec<String> = Good::ALL
                    .iter()
                    .filter(|g| i.recipe().inputs[g.index()] > 0)
                    .map(|g| {
                        format!(
                            "{} t {}",
                            i.recipe().inputs[g.index()],
                            g.name().to_lowercase()
                        )
                    })
                    .collect();
                label(
                    t,
                    format!(
                        "Makes {} t {} from {} · {} workers, {} MWh a batch",
                        i.recipe().output_amount,
                        i.recipe().output.name().to_lowercase(),
                        if inputs.is_empty() {
                            "land and labour".into()
                        } else {
                            inputs.join(", ")
                        },
                        i.recipe().workers,
                        i.recipe().energy
                    ),
                    11.,
                    MUTED,
                );
            });
            bold(
                r,
                if open {
                    "Available".to_string()
                } else if foreign {
                    format!("Needs {}% (foreign firms can)", need / 10_000)
                } else {
                    format!("Needs {}% skills", need / 10_000)
                },
                12.,
                if open { POS } else { WARM },
            );
        });
    }
    section(parent, "Productivity", None);
    ledger(
        parent,
        "Labour productivity",
        format!("{}%", s.labour_permille() / 10),
        INK,
    );
    ledger(
        parent,
        "Plant capacity",
        format!("{}%", s.capacity_permille() / 10),
        INK,
    );
}

/// Today: the adviser's reading of the player's economy, from real bottlenecks.
pub fn adviser(parent: &mut ChildSpawnerCommands, w: &World, icons: &Icons) {
    let me = w.player();
    let c = &w.countries[me.0 as usize];
    let mut tips: Vec<String> = vec![];
    if c.report.unmet_food > 0 {
        tips.push(format!(
            "{} t of food went unbought today. Build farms and food works, or import food.",
            c.report.unmet_food
        ));
    }
    let mut seen = [false; 9];
    for p in w.provinces.iter().filter(|p| p.owner == me) {
        for (i, status) in p.status.iter().enumerate() {
            let (k, text) = match status {
                Bottleneck::Power => (
                    0,
                    format!(
                        "{} in {} lacks electricity: build a local grid there.",
                        Industry::ALL[i].recipe().name,
                        p.name
                    ),
                ),
                Bottleneck::Labour => (
                    1,
                    format!(
                        "{} in {} is short of workers.",
                        Industry::ALL[i].recipe().name,
                        p.name
                    ),
                ),
                Bottleneck::Cash => (
                    2,
                    format!(
                        "Firms cannot pay wages ({}). Wages are falling ({}% of base) until they can.",
                        p.name,
                        c.wage / 10
                    ),
                ),
                Bottleneck::Input(g) => (
                    3,
                    format!(
                        "{} in {} needs {}: produce or import it.",
                        Industry::ALL[i].recipe().name,
                        p.name,
                        g.name().to_lowercase()
                    ),
                ),
                Bottleneck::Unprofitable => (
                    5,
                    format!(
                        "{} in {} loses money at world prices. Wages ({}% of base) fall while people are idle; meanwhile build what pays.",
                        Industry::ALL[i].recipe().name,
                        p.name,
                        c.wage / 10
                    ),
                ),
                Bottleneck::Storage => (
                    4,
                    format!(
                        "{} in {} has full storage: open or expand a shipping lane to sell it.",
                        Industry::ALL[i].recipe().name,
                        p.name
                    ),
                ),
                _ => continue,
            };
            if !seen[k] {
                seen[k] = true;
                tips.push(text);
            }
        }
    }
    let s = &c.society;
    if let Some(next) = Industry::ALL.iter().find(|i| s.skills < i.skill_required()) {
        tips.push(format!(
            "{} need {}% national skills (now {}%). Raise education in Country › Budget.",
            next.recipe().name,
            next.skill_required() / 10_000,
            s.skills / 10_000
        ));
    }
    if c.report.imports > c.report.exports * 2 && c.report.imports > 0 {
        tips.push(
            "Imports far exceed exports today. A tariff (Country › Budget) keeps savings at home; the treasury still imports steel, tools and ore tariff-free from a province's panel.".into(),
        );
    }
    if c.treasury < 1_000 {
        tips.push("The treasury is low. Slow the spending pace or raise the sales tax.".into());
    }
    if !c.policy.foreign_investment {
        tips.push(
            "Foreign companies are closed out. Welcoming them brings jobs and construction.".into(),
        );
    }
    if let Some(r) = w
        .routes
        .iter()
        .find(|r| (r.a == me || r.b == me) && r.last_volume >= r.capacity)
    {
        let other = if r.a == me { r.b } else { r.a };
        tips.push(format!(
            "The lane to {} is full. Expand it in Diplomacy.",
            name(w, other)
        ));
    }
    if tips.is_empty() {
        tips.push("Plants are running. Look for the next industry to build in Provinces, or new markets in Diplomacy.".into());
    }
    parent
        .spawn((
            Node {
                width: percent(100),
                column_gap: px(14),
                padding: UiRect::all(px(10)),
                margin: UiRect::bottom(px(12)),
                ..default()
            },
            BackgroundColor(CARD),
        ))
        .with_children(|card| {
            let key = crate::icons::adviser(&c.flag);
            card.spawn(Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(3),
                ..default()
            })
            .with_children(|f| {
                if icons.find(&key).is_some() {
                    art(f, icons, &key, 64., 80.);
                } else {
                    art(f, icons, &crate::icons::portrait(&c.flag), 64., 80.);
                }
                label(f, "Economy adviser", 10., MUTED);
            });
            grow(card, |t| {
                bold(t, "Adviser's briefing", 14., ACCENT);
                for tip in tips.iter().take(5) {
                    label(t, format!("• {tip}"), 12., INK2);
                }
            });
        });
}
