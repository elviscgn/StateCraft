//! Panels for the campaign's decisions: policy, companies, market intelligence,
//! diplomacy, military, technology and the economy adviser. Every figure is read
//! from the simulation; nothing here estimates or stores state.
use crate::icons::{Icons, good_art};
use crate::navigation::Screen;
use crate::runtime::{Action, Game};
use crate::ui::{
    ACCENT, CARD, INK, INK2, LINE, MUTED, POS, Style, WARM, art, bold, button, control, flag, icon,
    label, ledger, metric, money, number, price_each, section,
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
    let r = &c.report;
    ledger(
        parent,
        "Wage level",
        format!("{}% of base", c.wage / 10),
        INK,
    );
    ledger(
        parent,
        "Tariffs collected",
        format!("{} / day", money(r.tariffs)),
        INK,
    );
    ledger(
        parent,
        "Soldiers' pay",
        format!("{} / day", money(r.military)),
        INK,
    );
    debt(parent, w, c);
}

/// Government bonds: what the treasury owes its households, at what rate, and
/// what they would lend it now.
fn debt(parent: &mut ChildSpawnerCommands, w: &World, c: &statecraft_sim::Country) {
    use statecraft_sim::debt;
    let mine = c.id == w.player();
    let owed = debt::debt(w, c.id);
    let rate = debt::rate(w, c.id);
    section(
        parent,
        "Government debt",
        Some(format!("new bonds pay {}.{}% a year", rate / 10, rate % 10)),
    );
    let ratio = debt::debt_ratio(w, c.id).min(100_000);
    ledger(
        parent,
        "Bonds outstanding",
        format!("{} ({}% of income)", money(owed), ratio / 10),
        if ratio > 600 { WARM } else { INK },
    );
    ledger(
        parent,
        "Interest",
        format!("{} / month", money(debt::monthly_interest(w, c.id))),
        INK,
    );
    let abroad = debt::foreign_debt(w, c.id);
    if abroad > 0 {
        ledger(parent, "Owed abroad", money(abroad), INK);
    }
    let home = debt::lendable(w, c.id);
    ledger(parent, "Households would lend", money(home), INK);
    let foreign = debt::lendable_anywhere(w, c.id) - home;
    ledger(
        parent,
        "Lenders abroad would add",
        format!(
            "{} at +{}.{}%",
            money(foreign),
            debt::FOREIGN_PREMIUM_PERMILLE / 10,
            debt::FOREIGN_PREMIUM_PERMILLE % 10
        ),
        INK,
    );
    if let Some(day) = c.defaulted.filter(|_| debt::excluded(w, c.id)) {
        label(
            parent,
            format!(
                "Defaulted on day {day}: lenders refuse new bonds until day {}.",
                day + debt::EXCLUSION_DAYS
            ),
            12.,
            WARM,
        );
    }
    label(
        parent,
        "Bonds borrow households' spare savings for five years, then savings abroad from trading partners not at war with you. Coupons are paid monthly before the budget; a treasury that cannot pay or refinance defaults, halving what it owes and losing lenders for two years.",
        11.,
        MUTED,
    );
    if mine {
        row(parent, |r| {
            grow(r, |_| {});
            button(r, "Borrow", Action::Bonds(true), px(80), None);
            button(r, "Repay", Action::Bonds(false), px(80), None);
        });
    }
    use statecraft_sim::credit;
    section(parent, "Private credit", None);
    for kind in statecraft_sim::LoanKind::ALL {
        let owed = credit::owed(w, c.id, kind);
        let rate = credit::rate(w, c.id, kind);
        ledger(
            parent,
            kind.name(),
            format!("{} at {}.{}%", money(owed), rate / 10, rate % 10),
            if credit::excluded(w, c.id, kind) {
                WARM
            } else {
                INK
            },
        );
    }
    label(
        parent,
        "Firms borrow households' savings for projects they cannot fund from cash; households short of their savings cushion borrow firms' spare cash for a year. Each is capped at a quarter of national income.",
        11.,
        MUTED,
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
            metric(row, "Enterprise cash", money(c.industry_cash), "", INK);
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
            Good::Wheat | Good::Bread => u64::from(p.fertile),
            _ => 0,
        };
    }
    match good {
        Good::IronOre => ranking(parent, w, "Known iron reserves", &endowment, "t"),
        Good::Wheat | Good::Bread => {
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
            Some(format!("now {}", price_each(w.market.prices[good.index()]))),
        );
        bars(parent, &prices, POS);
    }
}

/// Rankings › GDP: real goods GDP, GDP per person and development status for every
/// nation, ordered by total or per person.
pub fn output_rankings(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    nav: &crate::navigation::Navigation,
    icons: &Icons,
) {
    use statecraft_sim::rankings;
    let n = w.countries.len();
    let real: Vec<i64> = (0..n)
        .map(|i| history::yearly_real_gdp(w, CountryId(i as u16)))
        .collect();
    let nominal: Vec<i64> = (0..n)
        .map(|i| history::yearly_gdp(w, CountryId(i as u16)))
        .collect();
    let dev = rankings::development(w);
    section(
        parent,
        "GDP and development · yearly rate",
        Some(format!("{} recorded months", w.history.len().min(12))),
    );
    if dev.is_empty() {
        label(
            parent,
            "GDP is measured monthly. The first figures appear after day 30.",
            14.,
            INK2,
        );
        return;
    }
    label(
        parent,
        "Real GDP values farm, mine and works output less inputs, plus services, at constant base prices, so only quantities move it. GDP / person divides it by the actual population, in US dollars. Growth compares three months with the same three a year earlier; it needs 15 recorded months. Construction and government are not counted.",
        12.,
        MUTED,
    );
    let mut counts = [0_usize; 4];
    for d in &dev {
        counts[match d.status() {
            "Developed" => 0,
            "Industrialising" => 1,
            "Developing" => 2,
            _ => 3,
        }] += 1;
    }
    parent
        .spawn(Node {
            width: percent(100),
            column_gap: px(10),
            flex_wrap: FlexWrap::Wrap,
            ..default()
        })
        .with_children(|r| {
            for (name, count, color) in [
                ("Developed", counts[0], POS),
                ("Industrialising", counts[1], ACCENT),
                ("Developing", counts[2], INK2),
                ("Least developed", counts[3], WARM),
            ] {
                metric(r, name, count.to_string(), "nations", color);
            }
        });
    label(
        parent,
        format!(
            "Income groups follow the World Bank's method, set relative to the world's average real GDP per person: low below {:.1}%, lower-middle from {:.1}%, upper-middle from {:.1}%, high from {:.1}%. Industrialised: steel and tool works add at least {}% of goods value. Developed = high income and industrialised.",
            rankings::INCOME_PERMILLE[0] as f64 / 10.,
            rankings::INCOME_PERMILLE[0] as f64 / 10.,
            rankings::INCOME_PERMILLE[1] as f64 / 10.,
            rankings::INCOME_PERMILLE[2] as f64 / 10.,
            rankings::INDUSTRIAL_PERMILLE / 10,
        ),
        12.,
        MUTED,
    );
    parent
        .spawn(Node {
            column_gap: px(6),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|r| {
            label(r, "Order by", 12., MUTED);
            for (i, name) in ["Real GDP", "Per person", "Growth"].iter().enumerate() {
                crate::ui::control(
                    r,
                    name,
                    Action::GdpSort(i as u8),
                    Val::Auto,
                    crate::ui::Style::Segment,
                    None,
                    None,
                );
            }
        });
    let growth: Vec<Option<f64>> = (0..n).map(|i| growth(w, CountryId(i as u16))).collect();
    let mut order: Vec<usize> = (0..n).collect();
    if nav.gdp_sort == 2 {
        // Fastest growing first; countries without a figure yet go last.
        order.sort_by(|a, b| {
            let key = |i: usize| growth[i].unwrap_or(f64::NEG_INFINITY);
            key(*b).total_cmp(&key(*a)).then(a.cmp(b))
        });
    } else if nav.gdp_sort == 1 {
        order.sort_by_key(|i| (std::cmp::Reverse(dev[*i].per_million), *i));
    } else {
        order.sort_by_key(|i| (std::cmp::Reverse(real[*i]), *i));
    }
    let header = ["Real GDP", "GDP / person", "Growth", "Nominal", "Status"];
    let widths = [96., 104., 72., 96., 128.];
    table_row(parent, false, |row| {
        row.spawn(Node {
            flex_grow: 1.,
            ..default()
        })
        .with_children(|c| {
            label(c, "Nation", 12., MUTED);
        });
        for (k, (name, width)) in header.iter().zip(widths).enumerate() {
            cell(row, width, |c| {
                let active = usize::from(nav.gdp_sort) == k && k < 3;
                label(c, *name, 12., if active { ACCENT } else { MUTED });
            });
        }
    });
    for (place, i) in order.into_iter().enumerate() {
        let c = &w.countries[i];
        let d = &dev[i];
        let you = c.id == w.player();
        table_row(parent, you, |row| {
            row.spawn(Node {
                width: px(24),
                flex_shrink: 0.,
                ..default()
            })
            .with_children(|p| {
                bold(
                    p,
                    (place + 1).to_string(),
                    14.,
                    if place < 3 { ACCENT } else { MUTED },
                );
            });
            flag(row, icons, &c.flag, 26.);
            row.spawn(Node {
                flex_grow: 1.,
                flex_basis: px(0),
                flex_direction: FlexDirection::Column,
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|name| {
                bold(
                    name,
                    if you {
                        format!("{} (you)", c.name)
                    } else {
                        c.name.clone()
                    },
                    14.,
                    INK,
                );
                label(
                    name,
                    format!(
                        "{} · heavy industry {}%",
                        d.income.name(),
                        d.heavy_permille.max(0) / 10
                    ),
                    12.,
                    MUTED,
                );
            });
            let strong = |c: &mut ChildSpawnerCommands, text: String, on: bool| {
                if on {
                    bold(c, text, 14., INK);
                } else {
                    label(c, text, 13., INK2);
                }
            };
            cell(row, widths[0], |c| {
                strong(c, money(real[i]), nav.gdp_sort == 0)
            });
            cell(row, widths[1], |c| {
                strong(
                    c,
                    per_person(real[i], w.people(w.countries[i].id)),
                    nav.gdp_sort == 1,
                )
            });
            cell(row, widths[2], |c| {
                let text = growth[i].map_or("—".into(), |g| format!("{g:+.1}%"));
                if nav.gdp_sort == 2 {
                    bold(
                        c,
                        text,
                        14.,
                        if growth[i].unwrap_or(0.) < 0. {
                            WARM
                        } else {
                            POS
                        },
                    );
                } else {
                    label(c, text, 13., INK2);
                }
            });
            cell(row, widths[3], |c| {
                label(c, money(nominal[i]), 13., INK2);
            });
            cell(row, widths[4], |c| {
                bold(
                    c,
                    d.status(),
                    13.,
                    match d.status() {
                        "Developed" => POS,
                        "Industrialising" => ACCENT,
                        "Developing" => INK2,
                        _ => WARM,
                    },
                );
            });
        });
    }
}

fn table_row(
    parent: &mut ChildSpawnerCommands,
    highlight: bool,
    build: impl FnOnce(&mut ChildSpawnerCommands),
) {
    parent
        .spawn((
            Node {
                width: percent(100),
                min_height: px(if highlight { 50. } else { 30. }),
                padding: UiRect::axes(px(6), px(6)),
                align_items: AlignItems::Center,
                column_gap: px(8),
                border: UiRect::bottom(px(1)),
                ..default()
            },
            BackgroundColor(if highlight { CARD } else { Color::NONE }),
            BorderColor::all(LINE),
        ))
        .with_children(build);
}
fn cell(row: &mut ChildSpawnerCommands, width: f32, build: impl FnOnce(&mut ChildSpawnerCommands)) {
    row.spawn(Node {
        width: px(width),
        flex_shrink: 0.,
        justify_content: JustifyContent::FlexEnd,
        ..default()
    })
    .with_children(build);
}

/// Chart line code for the whole world; continents follow, countries start at 100.
pub const SERIES_WORLD: u16 = 0;
const SERIES_COUNTRY: u16 = 100;
const CONTINENTS: [&str; 6] = [
    "Africa",
    "Asia",
    "Europe",
    "North America",
    "South America",
    "Oceania",
];
const METRICS: [&str; 9] = [
    "Real GDP",
    "GDP / person",
    "Nominal GDP",
    "Population",
    "Treasury",
    "GDP growth %",
    "Item price",
    "Item output",
    "Item exports",
];
/// First item metric in [`METRICS`].
const ITEM_METRICS: usize = 6;
/// Index of "GDP growth %" in [`METRICS`].
const GROWTH_METRIC: usize = 5;
/// Index of "Treasury" in [`METRICS`].
const TREASURY_METRIC: usize = 4;

/// Real GDP growth in percent a year at month `i` of a monthly real GDP series:
/// the latest three months against the same three a year earlier.
/// `None` until fifteen months exist. Do not extrapolate a startup jump into an
/// annual growth headline from a few weeks of economic activity.
fn growth_at(monthly: &[i64], i: usize) -> Option<f64> {
    if i < 14 || i >= monthly.len() {
        return None;
    }
    let sum = |end: usize| monthly[end - 2..=end].iter().sum::<i64>() as f64;
    let (now, then) = (sum(i), sum(i - 12));
    (then > 0.).then(|| (now / then - 1.) * 100.)
}
/// A country's latest real GDP growth, percent a year.
pub fn growth(w: &World, c: CountryId) -> Option<f64> {
    let monthly: Vec<i64> = w
        .history
        .iter()
        .map(|m| m.real_value_added.get(c.0 as usize).copied().unwrap_or(0))
        .collect();
    growth_at(&monthly, monthly.len().checked_sub(1)?)
}
/// The item the item graphs show: the one last chosen there or in the market.
pub fn chart_good(nav: &crate::navigation::Navigation) -> Good {
    nav.good.unwrap_or(Good::Wheat)
}
const PALETTE: [[u8; 3]; 8] = [
    [221, 166, 63],
    [79, 181, 143],
    [231, 135, 92],
    [110, 160, 230],
    [200, 120, 210],
    [230, 210, 110],
    [120, 210, 220],
    [240, 237, 230],
];
const CHART: (u32, u32) = (1600, 640);
/// One chart line: name, colour and (day, value) points.
type Line = (String, [u8; 3], Vec<(u64, f64)>);

/// The catalog continent of each country; empty off the Earth map.
fn continent(w: &World, c: CountryId) -> Option<&'static str> {
    let catalog = statecraft_sim::geography::earth_catalog();
    (w.map == statecraft_sim::MapKind::Earth && catalog.countries.len() == w.countries.len())
        .then(|| catalog.countries[c.0 as usize].region.as_str())
}
pub fn default_series(w: &World) -> Vec<u16> {
    // A world-total comparison flattens a small nation's line against the axis.
    // Start with its own observed history; comparison chips remain available.
    vec![SERIES_COUNTRY + w.player().0]
}
pub fn chosen_series(nav: &crate::navigation::Navigation, w: &World) -> Vec<u16> {
    nav.chart_series
        .clone()
        .unwrap_or_else(|| default_series(w))
}
fn members(w: &World, code: u16) -> (String, Vec<CountryId>) {
    let all = w.countries.iter().map(|c| c.id);
    match code {
        SERIES_WORLD => ("World".into(), all.collect()),
        c if c >= SERIES_COUNTRY => {
            let id = CountryId(c - SERIES_COUNTRY);
            (w.countries[id.0 as usize].name.clone(), vec![id])
        }
        c => {
            let name = CONTINENTS[(c - 1) as usize];
            (
                name.into(),
                all.filter(|id| continent(w, *id) == Some(name)).collect(),
            )
        }
    }
}
pub fn blank_chart() -> Image {
    chart_image(CHART.0, CHART.1)
}
pub(crate) fn blank_market_chart() -> Image {
    chart_image(640, 280)
}
fn chart_image(width: u32, height: u32) -> Image {
    Image::new_fill(
        bevy::render::render_resource::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        &[0, 0, 0, 0],
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::default(),
    )
}
/// Observed monthly quotes plus today's quote; never fabricate earlier prices.
pub(crate) fn market_price_points(w: &World, good: Good) -> Vec<(u64, f64)> {
    let usd = statecraft_sim::calibration::USD_PER_CROWN as f64;
    let mut points: Vec<_> = w
        .history
        .iter()
        .map(|m| (m.day, m.prices[good] as f64 * usd))
        .collect();
    let current = (w.day, w.market.prices[good] as f64 * usd);
    if points.last().is_some_and(|p| p.0 == w.day) {
        *points.last_mut().expect("last point") = current;
    } else {
        points.push(current);
    }
    points
}

pub(crate) fn market_price_chart(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    good: Good,
    icons: &Icons,
    images: &mut Assets<Image>,
    handle: &Handle<Image>,
) {
    let points = market_price_points(w, good);
    let first = points.first().expect("current quote").0;
    let last = w.day.max(first + 1);
    let high = nice(points.iter().map(|p| p.1).fold(1_f64, f64::max) * 1.1);
    row(parent, |r| {
        art(r, icons, crate::icons::good_art(good), 28., 28.);
        grow(r, |c| {
            bold(c, "Price history", 13., INK);
            label(c, "US dollars per item", 10., MUTED);
        });
        if let Some(change) = w.market.weekly_change(good) {
            bold(
                r,
                format!("{change:+}% / week"),
                11.,
                if change < 0 { WARM } else { POS },
            );
        }
    });
    draw(
        images,
        handle,
        &[(good.name().into(), PALETTE[0], points)],
        first,
        last,
        0.,
        high,
    );
    parent
        .spawn(Node {
            width: percent(100),
            height: px(188),
            flex_shrink: 0.,
            ..default()
        })
        .with_children(|frame| {
            frame.spawn((
                ImageNode::new(handle.clone()),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(38),
                    right: px(0),
                    top: px(0),
                    bottom: px(22),
                    ..default()
                },
            ));
            for (top, value) in [(0., high), (44., high / 2.), (85., 0.)] {
                frame
                    .spawn(Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        top: percent(top),
                        ..default()
                    })
                    .with_children(|tick| {
                        label(tick, format!("${}", short(value)), 10., MUTED);
                    });
            }
            frame
                .spawn(Node {
                    position_type: PositionType::Absolute,
                    left: px(38),
                    bottom: px(0),
                    ..default()
                })
                .with_children(|tick| {
                    label(tick, format!("Day {first}"), 10., MUTED);
                });
            frame
                .spawn(Node {
                    position_type: PositionType::Absolute,
                    right: px(0),
                    bottom: px(0),
                    ..default()
                })
                .with_children(|tick| {
                    label(tick, format!("Now · day {}", w.day), 10., MUTED);
                });
        });
    label(
        parent,
        if w.history.is_empty() {
            "Current quote only. Run the simulation to build history; a price is recorded every 30 days."
        } else {
            "Monthly closing prices and the current quote."
        },
        11.,
        MUTED,
    );
}

pub(crate) fn per_person(gdp: i64, people: u64) -> String {
    if people == 0 {
        return "—".into();
    }
    let usd = gdp as f64 * statecraft_sim::calibration::USD_PER_CROWN as f64 / people as f64;
    format!("${}", crate::ui::number(usd.round() as i64))
}
fn short(v: f64) -> String {
    match v.abs() {
        x if x >= 1e12 => format!("{:.1}T", v / 1e12),
        x if x >= 1e9 => format!("{:.1}B", v / 1e9),
        x if x >= 1e6 => format!("{:.1}M", v / 1e6),
        x if x >= 1e4 => format!("{:.0}k", v / 1e3),
        x if x > 0. && x < 1. => format!("{v:.4}"),
        _ => format!("{v:.0}"),
    }
}

/// Rankings › Graphs: one line per chosen world, continent or country, drawn into
/// one reused image from the monthly history.
fn graph_value(p: history::Point, metric: usize) -> Option<f64> {
    let usd = statecraft_sim::calibration::USD_PER_CROWN as f64;
    match metric {
        0 => Some(p.real as f64 * usd),
        1 if p.people > 0 => Some(p.real as f64 * usd / p.people as f64),
        2 => Some(p.nominal as f64 * usd),
        3 if p.people > 0 => Some(p.people as f64),
        TREASURY_METRIC => p.treasury.map(|t| t as f64 * usd),
        _ => None,
    }
}
pub fn graphs(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    nav: &crate::navigation::Navigation,
    icons: &Icons,
    images: &mut Assets<Image>,
    handle: &Handle<Image>,
) {
    let chosen = chosen_series(nav, w);
    let metric_index = (nav.chart_metric as usize).min(METRICS.len() - 1);
    let good = chart_good(nav);
    let item = metric_index >= ITEM_METRICS;
    let monetary = metric_index <= 2 || metric_index == TREASURY_METRIC;
    let units = match metric_index {
        0 | 2 => "US dollars / year",
        1 => "US dollars / person / year",
        3 => "People",
        TREASURY_METRIC => "US dollars held by the government",
        GROWTH_METRIC => "Year-on-year change (%)",
        ITEM_METRICS => "US dollars / item",
        _ => "Items / month",
    };
    let title = if item {
        format!("{} · {}", METRICS[metric_index], good.name())
    } else {
        METRICS[metric_index].to_string()
    };
    row(parent, |r| {
        if item {
            art(r, icons, crate::icons::good_art(good), 32., 32.);
        } else {
            crate::ui::icon(r, icons, "rankings", 25., ACCENT);
        }
        grow(r, |c| {
            bold(c, &title, 17., INK);
            label(
                c,
                format!("{} recorded months · {units}", w.history.len()),
                11.,
                MUTED,
            );
        });
    });
    parent
        .spawn(Node {
            column_gap: px(6),
            row_gap: px(6),
            flex_wrap: FlexWrap::Wrap,
            ..default()
        })
        .with_children(|r| {
            for (i, name) in METRICS.iter().enumerate() {
                crate::ui::control(
                    r,
                    name,
                    Action::ChartMetric(i as u8),
                    Val::Auto,
                    crate::ui::Style::Segment,
                    None,
                    None,
                );
            }
        });
    if item {
        // Step through every item; the market's choice carries over.
        parent
            .spawn(Node {
                column_gap: px(8),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|r| {
                crate::ui::control(
                    r,
                    "◀ Previous item",
                    Action::ChartGood(false),
                    Val::Auto,
                    crate::ui::Style::Segment,
                    None,
                    None,
                );
                label(
                    r,
                    format!(
                        "{} ({}/{})",
                        good.name(),
                        good.index() + 1,
                        statecraft_sim::GOOD_COUNT
                    ),
                    14.,
                    INK,
                );
                crate::ui::control(
                    r,
                    "Next item ▶",
                    Action::ChartGood(true),
                    Val::Auto,
                    crate::ui::Style::Segment,
                    None,
                    None,
                );
            });
    }
    // Every line: name, colour and (month day, value).
    let g = good.index();
    let lines: Vec<Line> = if metric_index == ITEM_METRICS {
        // One world price, in US dollars per item.
        let usd = statecraft_sim::calibration::USD_PER_CROWN as f64;
        vec![(
            "World price, $ each".into(),
            PALETTE[0],
            w.history
                .iter()
                .map(|m| (m.day, m.prices[g] as f64 * usd))
                .collect(),
        )]
    } else if metric_index == GROWTH_METRIC {
        chosen
            .iter()
            .enumerate()
            .map(|(k, code)| {
                let (name, group) = members(w, *code);
                let monthly: Vec<i64> = w
                    .history
                    .iter()
                    .map(|m| {
                        group
                            .iter()
                            .map(|c| m.real_value_added.get(c.0 as usize).copied().unwrap_or(0))
                            .sum()
                    })
                    .collect();
                let points = w
                    .history
                    .iter()
                    .enumerate()
                    .filter_map(|(i, m)| growth_at(&monthly, i).map(|g| (m.day, g)))
                    .collect();
                (name, PALETTE[k % PALETTE.len()], points)
            })
            .collect()
    } else if item {
        // Tonnes a month made or exported by each chosen group.
        chosen
            .iter()
            .enumerate()
            .map(|(k, code)| {
                let (name, group) = members(w, *code);
                let points = w
                    .history
                    .iter()
                    .map(|m| {
                        let table = if metric_index == ITEM_METRICS + 1 {
                            &m.produced
                        } else {
                            &m.exported
                        };
                        let items: u64 = group
                            .iter()
                            .filter_map(|c| table.get(c.0 as usize))
                            .map(|t| t[g])
                            .sum();
                        (m.day, items as f64)
                    })
                    .collect();
                (name, PALETTE[k % PALETTE.len()], points)
            })
            .collect()
    } else {
        chosen
            .iter()
            .enumerate()
            .map(|(k, code)| {
                let (name, group) = members(w, *code);
                let points = history::series(w, &group)
                    .into_iter()
                    .filter_map(|p| {
                        let v = graph_value(p, metric_index)?;
                        Some((p.day, v))
                    })
                    .collect();
                (name, PALETTE[k % PALETTE.len()], points)
            })
            .collect()
    };
    let first = w.history.first().map_or(0, |m| m.day);
    let last = w.history.last().map_or(0, |m| m.day).max(first + 1);
    let top = lines
        .iter()
        .flat_map(|l| l.2.iter().map(|p| p.1))
        .fold(0_f64, f64::max);
    let top = nice(top.max(if metric_index == 1 { 0.0001 } else { 1. }));
    // Only growth goes below zero: then the axis runs symmetrically about it.
    let low = lines
        .iter()
        .flat_map(|l| l.2.iter().map(|p| p.1))
        .fold(0_f64, f64::min);
    let (low, top) = if low < 0. {
        let span = nice(top.max(-low));
        (-span, span)
    } else {
        (0., top)
    };
    draw(images, handle, &lines, first, last, low, top);
    // The chart: image with axis labels laid over it.
    parent
        .spawn(Node {
            width: percent(100),
            height: px(320),
            margin: UiRect::top(px(4)),
            ..default()
        })
        .with_children(|frame| {
            frame.spawn((
                ImageNode::new(handle.clone()),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(56),
                    right: px(0),
                    top: px(0),
                    bottom: px(22),
                    ..default()
                },
            ));
            for k in 0..=4 {
                let v = low + (top - low) * f64::from(4 - k) / 4.;
                frame
                    .spawn(Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        width: px(50),
                        top: percent(f64::from(k) * 93.0 / 4.0 - 2.0),
                        justify_content: JustifyContent::FlexEnd,
                        ..default()
                    })
                    .with_children(|t| {
                        label(
                            t,
                            if monetary {
                                format!("${}", short(v))
                            } else if metric_index == GROWTH_METRIC {
                                format!("{v:.0}%")
                            } else {
                                short(v)
                            },
                            11.,
                            MUTED,
                        );
                    });
            }
            let years = (last - first) as f64 / 360.;
            let step = if years > 12. {
                5.
            } else if years > 4. {
                2.
            } else {
                1.
            };
            let mut year = (first as f64 / 360.).ceil().max(1.);
            while year * 360. <= last as f64 {
                let x = (year * 360. - first as f64) / (last - first) as f64;
                frame
                    .spawn(Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent((5. + x * 93.) as f32),
                        bottom: px(0),
                        ..default()
                    })
                    .with_children(|t| {
                        label(t, format!("Year {year:.0}"), 11., MUTED);
                    });
                year += step;
            }
        });
    if w.history.len() < 2 {
        label(
            parent,
            "Lines appear once two months are recorded (day 60).",
            13.,
            INK2,
        );
    }
    // Legend with the latest value.
    parent
        .spawn(Node {
            width: percent(100),
            column_gap: px(16),
            row_gap: px(6),
            flex_wrap: FlexWrap::Wrap,
            ..default()
        })
        .with_children(|r| {
            for (name, color, points) in &lines {
                r.spawn(Node {
                    column_gap: px(6),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|item| {
                    if let Some(country) = w.countries.iter().find(|c| c.name == *name) {
                        flag(item, icons, &country.flag, 22.);
                    } else {
                        crate::ui::icon(item, icons, "globe", 16., INK2);
                    }
                    item.spawn((
                        Node {
                            width: px(14),
                            height: px(4),
                            ..default()
                        },
                        BackgroundColor(Color::srgb_u8(color[0], color[1], color[2])),
                    ));
                    label(
                        item,
                        format!(
                            "{name} {}",
                            points.last().map_or("—".into(), |p| {
                                if metric_index == GROWTH_METRIC {
                                    format!("{:+.1}%", p.1)
                                } else if monetary {
                                    format!("${}", short(p.1))
                                } else {
                                    short(p.1)
                                }
                            })
                        ),
                        13.,
                        INK,
                    );
                });
            }
        });
    let chips = |parent: &mut ChildSpawnerCommands, title: &str, codes: Vec<(u16, String)>| {
        label(parent, title, 12., MUTED);
        parent
            .spawn(Node {
                width: percent(100),
                column_gap: px(6),
                row_gap: px(6),
                flex_wrap: FlexWrap::Wrap,
                ..default()
            })
            .with_children(|r| {
                for (code, name) in codes {
                    crate::ui::control(
                        r,
                        &name,
                        Action::ChartSeries(code),
                        Val::Auto,
                        crate::ui::Style::Segment,
                        None,
                        None,
                    );
                }
            });
    };
    let mut regions = vec![(SERIES_WORLD, "World".to_string())];
    if continent(w, w.player()).is_some() {
        regions.extend(
            CONTINENTS
                .iter()
                .enumerate()
                .map(|(i, c)| (1 + i as u16, c.to_string())),
        );
    }
    chips(parent, "World and continents (summed)", regions);
    let mut countries: Vec<(u16, String)> = w
        .countries
        .iter()
        .map(|c| (SERIES_COUNTRY + c.id.0, c.name.clone()))
        .collect();
    countries.sort_by(|a, b| a.1.cmp(&b.1));
    chips(parent, "Countries", countries);
    label(
        parent,
        if item {
            "Item graphs show each month: the world price of one item in US dollars, or how many items the chosen world, continents and countries made or exported. Pick an item here or in the market."
        } else {
            "Each point is a twelve-month rolling rate. Continents add their members' GDP and people, so per-person lines are population-weighted. Up to eight colours repeat."
        },
        12.,
        MUTED,
    );
}

/// Round up to 1, 2 or 5 × a power of ten for tidy gridlines.
fn nice(v: f64) -> f64 {
    let p = 10_f64.powf(v.log10().floor());
    [1., 2., 2.5, 5., 10.]
        .iter()
        .map(|m| m * p)
        .find(|x| *x >= v)
        .unwrap_or(10. * p)
}

fn draw(
    images: &mut Assets<Image>,
    handle: &Handle<Image>,
    lines: &[Line],
    first: u64,
    last: u64,
    low: f64,
    top: f64,
) {
    let Some(mut image) = images.get_mut(handle) else {
        return;
    };
    let (width, height) = (
        image.texture_descriptor.size.width as i32,
        image.texture_descriptor.size.height as i32,
    );
    let mut px = vec![0_u8; (width * height * 4) as usize];
    let mut put = |x: i32, y: i32, c: [u8; 3], a: u8| {
        if x >= 0 && y >= 0 && x < width && y < height {
            let i = ((y * width + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], a]);
        }
    };
    let to_xy = |day: u64, v: f64| {
        (
            ((day.saturating_sub(first)) as f64 / (last - first).max(1) as f64
                * f64::from(width - 8)
                + 4.) as i32,
            (f64::from(height - 4) * (1. - (v - low) / (top - low).max(f64::EPSILON)) + 2.) as i32,
        )
    };
    // Shade only the observed line's interval. A single observation remains a dot;
    // no synthetic history, smoothing or extrapolation is introduced.
    if low >= 0.
        && let [(.., colour, points)] = lines
    {
        for pair in points.windows(2) {
            let (a, b) = (to_xy(pair[0].0, pair[0].1), to_xy(pair[1].0, pair[1].1));
            for x in a.0..=b.0 {
                let y = a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0).max(1);
                for at in y.max(0)..height {
                    let alpha = (48. * (height - at) as f32 / (height - y).max(1) as f32) as u8;
                    put(x, at, *colour, alpha);
                }
            }
        }
    }
    for k in 0..=4 {
        let y = (height - 2) * k / 4 + 1;
        for x in 0..width {
            if x % 8 < 4 {
                put(x, y, [100, 96, 85], 90);
            }
        }
        let x = (width - 2) * k / 4 + 1;
        for y in 0..height {
            if y % 8 < 3 {
                put(x, y, [100, 96, 85], 45);
            }
        }
    }
    for (_, color, points) in lines {
        let mut dot = |x: i32, y: i32| {
            for dy in -3..=3 {
                for dx in -3..=3 {
                    if dx * dx + dy * dy <= 9 {
                        put(x + dx, y + dy, *color, 255);
                    }
                }
            }
        };
        for pair in points.windows(2) {
            let (a, b) = (to_xy(pair[0].0, pair[0].1), to_xy(pair[1].0, pair[1].1));
            let steps = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
            for s in 0..=steps {
                dot(a.0 + (b.0 - a.0) * s / steps, a.1 + (b.1 - a.1) * s / steps);
            }
        }
        if let [only] = points.as_slice() {
            let (x, y) = to_xy(only.0, only.1);
            dot(x, y);
        }
    }
    image.data = Some(px);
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
        "Trade pacts remove tariffs both ways (AI needs relations +10). Alliances bring help when attacked (+50). Sanctions stop trade and investment. Aid moves $25M from your treasury. War needs a land border or a shipping lane.",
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
                    tags.push(format!(
                        "lane {} a day",
                        statecraft_sim::calibration::item_count(u64::from(w.routes[l].carries()))
                    ));
                }
                tags.push(power_text(w, c.id));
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
                            &format!("Open lane ({cost} + 4 units steel)"),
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

/// The war room: who is attacking, what you can do about it, then your army and
/// orders, and the rest of the world last.
pub fn military(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    sim: &statecraft_sim::Simulation,
    icons: &Icons,
    expanded: Option<(u16, u16)>,
    focus: Option<u16>,
) {
    let me = w.player();
    parent
        .spawn(Node {
            width: percent(100),
            flex_direction: FlexDirection::Column,
            row_gap: px(14),
            ..default()
        })
        .with_children(|page| {
            let wars: Vec<_> = w
                .wars
                .iter()
                .filter(|x| x.attacker == me || x.defender == me)
                .collect();
            let at_war = !wars.is_empty();
            army_summary(page, w, icons, &wars);
            if at_war {
                fronts_hero(page, w, sim, icons, &wars, focus);
            }
            for war in &wars {
                war_hero(page, w, sim, icons, war);
            }
            if !at_war {
                match w.invasion_warning {
                    Some(warning) => warning_hero(page, w, sim, icons, warning),
                    None => peace_hero(page, w, icons),
                }
            }
            army_card(page, w, icons);
            orders_panel(page, w, sim, icons);
            world_wars(page, w, icons, expanded);
            // Room to scroll the last card clear of the weapon hotbar.
            page.spawn(Node {
                height: px(if at_war { 96 } else { 0 }),
                ..default()
            });
        });
}

/// Your army in one line of sums: rifles make divisions, heavy weapons add
/// strength, all in "divisions of strength" so the parts compare. Enemies are
/// totalled the same way. Weights come from the simulation's `forces`.
fn army_summary(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    icons: &Icons,
    wars: &[&statecraft_sim::geopolitics::War],
) {
    let me = w.player();
    let force = geopolitics::forces(w, me, false);
    let total: u64 = force.iter().map(|(_, _, s)| *s).sum();
    let tenths = |s: u64| {
        let t = s / 100;
        if t.is_multiple_of(10) {
            format!("{}", t / 10)
        } else {
            format!("{}.{}", t / 10, t % 10)
        }
    };
    parent
        .spawn((
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                padding: UiRect::all(px(16)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(14)),
                ..default()
            },
            BackgroundColor(Color::BLACK.with_alpha(0.3)),
            BorderColor::all(ATTACKER_BLUE.with_alpha(0.4)),
        ))
        .with_children(|card| {
            card.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: px(8),
                ..default()
            })
            .with_children(|h| {
                icon(h, icons, "military", 16., ATTACKER_BLUE);
                bold(h, "Your army", 15., INK);
                label(
                    h,
                    "One army. Its strength is shared across all your battles.",
                    12.,
                    INK2,
                );
            });
            card.spawn(Node {
                width: percent(100),
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                column_gap: px(10),
                row_gap: px(8),
                ..default()
            })
            .with_children(|sum| {
                let chip = |sum: &mut ChildSpawnerCommands, good: Good, top: String, sub: String| {
                    sum.spawn((
                        Node {
                            align_items: AlignItems::Center,
                            column_gap: px(8),
                            padding: UiRect::axes(px(10), px(6)),
                            border_radius: BorderRadius::all(px(10)),
                            ..default()
                        },
                        BackgroundColor(Color::WHITE.with_alpha(0.05)),
                    ))
                    .with_children(|c| {
                        art(c, icons, good_art(good), 30., 30.);
                        c.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            ..default()
                        })
                        .with_children(|t| {
                            bold(t, top, 13., INK);
                            label(t, sub, 11., INK2);
                        });
                    });
                };
                for (i, (good, units, strength)) in force.iter().enumerate() {
                    if i > 0 {
                        bold(sum, "+", 16., MUTED);
                    }
                    let name = if *good == Good::InfantryWeapons {
                        "rifles".to_string()
                    } else {
                        good.name().to_lowercase()
                    };
                    let sub = if *good == Good::InfantryWeapons {
                        format!(
                            "= {} divisions (3 rifles each)",
                            units / u64::from(geopolitics::RIFLES_PER_UNIT)
                        )
                    } else {
                        format!("+{} divisions of strength", tenths(*strength))
                    };
                    chip(sum, *good, format!("{units} {name}"), sub);
                }
                if force.is_empty() {
                    label(sum, "No weapons yet: buy rifles to raise divisions.", 12., WARM);
                }
                bold(sum, "=", 16., MUTED);
                sum.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    ..default()
                })
                .with_children(|t| {
                    bold(t, format!("{} divisions of strength", tenths(total)), 15., ATTACKER_BLUE);
                    for war in wars {
                        let enemy = if war.attacker == me { war.defender } else { war.attacker };
                        let theirs: u64 = geopolitics::forces(w, enemy, true)
                            .iter()
                            .map(|(_, _, s)| *s)
                            .sum();
                        label(
                            t,
                            format!(
                                "{} has {}",
                                w.countries[enemy.0 as usize].name,
                                tenths(theirs)
                            ),
                            12.,
                            if theirs > total { DEFENDER_RED } else { INK2 },
                        );
                    }
                });
            });
            label(
                card,
                "Rifles add divisions. Armoured cars, artillery, tanks and drones make the whole army stronger. Each battle gets its share of divisions, and that share of all your strength.",
                11.,
                MUTED,
            );
        });
}

/// Every battle you are in, across all wars. The focused one is shown in full;
/// the rest are one slim row each with their own button, most urgent first.
fn fronts_hero(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    sim: &statecraft_sim::Simulation,
    icons: &Icons,
    wars: &[&statecraft_sim::geopolitics::War],
    focus: Option<u16>,
) {
    let me = w.player();
    let mut battles: Vec<(&statecraft_sim::geopolitics::Battle, CountryId)> = wars
        .iter()
        .flat_map(|war| {
            let enemy = if war.attacker == me {
                war.defender
            } else {
                war.attacker
            };
            war.battles.iter().map(move |b| (b, enemy))
        })
        .collect();
    if battles.is_empty() {
        return;
    }
    // Most urgent first: the enemy closest to taking ground from you.
    battles.sort_by_key(|(b, _)| {
        let theirs = if b.attacker == me {
            b.defender_ground
        } else {
            b.attacker_ground
        };
        (b.attacker == me, std::cmp::Reverse(theirs), b.province.0)
    });
    let focused = focus
        .and_then(|p| battles.iter().position(|(b, _)| b.province.0 == p))
        .unwrap_or(0);
    let (battle, enemy) = battles[focused];
    hero_shell(
        parent,
        Color::srgb(0.30, 0.09, 0.07),
        WARM.with_alpha(0.55),
        |hero| {
            hero.spawn(Node {
                width: percent(100),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|top| {
                bold(
                    top,
                    format!(
                        "{} {}  ·  {} {}",
                        battles.len(),
                        if battles.len() == 1 {
                            "BATTLE"
                        } else {
                            "BATTLES"
                        },
                        wars.len(),
                        if wars.len() == 1 { "WAR" } else { "WARS" }
                    ),
                    13.,
                    WARM,
                );
                if battles.len() > 1 {
                    label(top, "Click a row to fight there", 12., INK2);
                }
            });
            // Two columns so the battle, its controls and the other fronts fit
            // on one screen; they stack when the panel is narrow.
            hero.spawn(Node {
                width: percent(100),
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(16),
                row_gap: px(14),
                align_items: AlignItems::FlexStart,
                ..default()
            })
            .with_children(|cols| {
                cols.spawn(Node {
                    flex_grow: 3.,
                    flex_basis: px(0),
                    min_width: px(400),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(12),
                    ..default()
                })
                .with_children(|left| {
                    battle_board(left, w, sim, icons, battle, enemy);
                });
                cols.spawn(Node {
                    flex_grow: 2.,
                    flex_basis: px(0),
                    min_width: px(290),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    ..default()
                })
                .with_children(|right| {
                    auto_fight_row(right, w, icons);
                    let others: Vec<_> = battles
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| *i != focused)
                        .map(|(_, b)| *b)
                        .collect();
                    if !others.is_empty() {
                        right
                            .spawn(Node {
                                align_items: AlignItems::Center,
                                column_gap: px(8),
                                ..default()
                            })
                            .with_children(|h| {
                                icon(h, icons, "military", 15., WARM);
                                bold(h, "Other battles", 13., INK);
                            });
                    }
                    for (other, _) in others.iter().take(OTHER_BATTLES) {
                        battle_row(right, w, other);
                    }
                    if others.len() > OTHER_BATTLES {
                        label(
                            right,
                            format!(
                                "+{} more, least urgent last. Win or finish a front to see them.",
                                others.len() - OTHER_BATTLES
                            ),
                            11.,
                            MUTED,
                        );
                    }
                    gear_columns(right, w, icons, enemy, me);
                });
            });
        },
    );
}

/// Other battles listed beside the focused one; the least urgent wait below.
const OTHER_BATTLES: usize = 4;

/// A battle in one line: scores, a thin tug of war and its own button.
fn battle_row(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    battle: &statecraft_sim::geopolitics::Battle,
) {
    let me = w.player();
    let ours_attack = battle.attacker == me;
    let (theirs, ours) = if ours_attack {
        (battle.defender_ground, battle.attacker_ground)
    } else {
        (battle.attacker_ground, battle.defender_ground)
    };
    let (enemy_damage, my_damage) = battle.last.map_or((0, 0), |round| {
        if ours_attack {
            (round.defender_damage, round.attacker_damage)
        } else {
            (round.attacker_damage, round.defender_damage)
        }
    });
    let clicked: u64 = battle.clicks.iter().map(|s| s.damage).sum();
    let my_damage = if clicked > 0 { clicked } else { my_damage };
    let enemy_share = (enemy_damage * 100)
        .checked_div(enemy_damage + my_damage)
        .unwrap_or(50);
    parent
        .spawn(Node {
            width: percent(100),
            align_items: AlignItems::Center,
            column_gap: px(8),
            ..default()
        })
        .with_children(|line| {
            let pick = control(
                line,
                "",
                Action::FocusBattle(battle.province.0),
                Val::Auto,
                Style::Button,
                None,
                None,
            );
            line.commands()
                .entity(pick)
                .insert(Node {
                    flex_grow: 1.,
                    min_width: px(0),
                    align_items: AlignItems::Center,
                    flex_direction: FlexDirection::RowReverse,
                    column_gap: px(10),
                    padding: UiRect::axes(px(10), px(6)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(Node {
                        width: px(36),
                        ..default()
                    })
                    .with_children(|n| {
                        bold(n, theirs.to_string(), 18., DEFENDER_RED);
                    });
                    row.spawn(Node {
                        flex_grow: 1.,
                        min_width: px(0),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(4),
                        ..default()
                    })
                    .with_children(|mid| {
                        // Name over its status, so a narrow column never runs them together.
                        mid.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            ..default()
                        })
                        .with_children(|t| {
                            bold(
                                t,
                                w.provinces[battle.province.0 as usize].name.clone(),
                                13.,
                                INK,
                            );
                            label(
                                t,
                                format!(
                                    "{}  ·  {}/{}",
                                    if ours_attack {
                                        "attacking"
                                    } else {
                                        "defending"
                                    },
                                    battle.clicks.len(),
                                    geopolitics::MAX_CLICKS_PER_ROUND
                                ),
                                11.,
                                MUTED,
                            );
                        });
                        mid.spawn(Node {
                            width: percent(100),
                            height: px(8),
                            border_radius: BorderRadius::all(px(4)),
                            overflow: Overflow::clip(),
                            flex_direction: FlexDirection::RowReverse,
                            ..default()
                        })
                        .with_children(|tug| {
                            for (share, colour) in [
                                (enemy_share, DEFENDER_RED),
                                (100 - enemy_share, ATTACKER_BLUE),
                            ] {
                                tug.spawn((
                                    Node {
                                        width: percent(share as f32),
                                        height: percent(100),
                                        ..default()
                                    },
                                    BackgroundColor(colour.with_alpha(0.7)),
                                ));
                            }
                        });
                    });
                    row.spawn(Node {
                        width: px(36),
                        justify_content: JustifyContent::FlexEnd,
                        ..default()
                    })
                    .with_children(|n| {
                        bold(n, ours.to_string(), 18., ATTACKER_BLUE);
                    });
                });
            control(
                line,
                if ours_attack { "ATTACK" } else { "DEFEND" },
                Action::Strike(battle.province.0),
                px(84),
                Style::Primary,
                None,
                None,
            );
        });
}

fn hero_shell(
    parent: &mut ChildSpawnerCommands,
    deep: Color,
    edge: Color,
    build: impl FnOnce(&mut ChildSpawnerCommands),
) {
    parent
        .spawn((
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Column,
                row_gap: px(16),
                padding: UiRect::all(px(22)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(14)),
                ..default()
            },
            BackgroundGradient::from(LinearGradient::to_right(vec![deep.into(), CARD.into()])),
            BorderColor::all(edge),
        ))
        .with_children(build);
}

/// One side of a matchup: flag, name, how many divisions it has.
fn fighter(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    icons: &Icons,
    country: CountryId,
    color: Color,
    mirrored: bool,
) {
    parent
        .spawn(Node {
            flex_grow: 1.,
            flex_basis: px(0),
            align_items: AlignItems::Center,
            justify_content: if mirrored {
                JustifyContent::FlexEnd
            } else {
                JustifyContent::FlexStart
            },
            column_gap: px(14),
            ..default()
        })
        .with_children(|side| {
            let c = &w.countries[country.0 as usize];
            let words = |side: &mut ChildSpawnerCommands| {
                side.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: if mirrored {
                        AlignItems::FlexEnd
                    } else {
                        AlignItems::FlexStart
                    },
                    ..default()
                })
                .with_children(|t| {
                    bold(t, c.name.clone(), 22., INK);
                    bold(t, power_text(w, c.id), 14., color);
                });
            };
            if mirrored {
                words(side);
                flag(side, icons, &c.flag, 60.);
            } else {
                flag(side, icons, &c.flag, 60.);
                words(side);
            }
        });
}

/// A lane filling from its outer edge towards the middle.
/// `side` is (province, attacker) so the fill glides with the battle's ground.
fn lane(
    parent: &mut ChildSpawnerCommands,
    share: f32,
    color: Color,
    from_right: bool,
    side: (u16, bool),
) {
    parent
        .spawn((
            Node {
                flex_grow: 1.,
                flex_basis: px(0),
                height: px(10),
                justify_content: if from_right {
                    JustifyContent::FlexEnd
                } else {
                    JustifyContent::FlexStart
                },
                border_radius: BorderRadius::all(px(5)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::WHITE.with_alpha(0.08)),
        ))
        .with_children(|l| {
            l.spawn((
                Node {
                    width: percent(share.clamp(0., 100.)),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(color),
                crate::battle_feed::SmoothGround {
                    province: side.0,
                    attacker: side.1,
                    count: false,
                },
            ));
        });
}

fn war_hero(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    sim: &statecraft_sim::Simulation,
    icons: &Icons,
    war: &statecraft_sim::geopolitics::War,
) {
    let me = w.player();
    let enemy = if war.attacker == me {
        war.defender
    } else {
        war.attacker
    };
    let invaded = war.defender == me;
    let age = w.day - war.started;
    let stand = war
        .last_stands
        .iter()
        .find(|(country, until)| *country == me && *until > w.day)
        .map(|(_, until)| *until - w.day);
    hero_shell(
        parent,
        Color::srgb(0.30, 0.09, 0.07),
        WARM.with_alpha(0.55),
        |hero| {
            hero.spawn(Node {
                width: percent(100),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|top| {
                bold(
                    top,
                    if invaded {
                        format!("{} IS INVADING YOU", name(w, enemy).to_uppercase())
                    } else {
                        format!("AT WAR WITH {}", name(w, enemy).to_uppercase())
                    },
                    13.,
                    WARM,
                );
                label(top, format!("{age} days of war"), 12., INK2);
            });
            hero.spawn(Node {
                width: percent(100),
                align_items: AlignItems::Center,
                column_gap: px(16),
                ..default()
            })
            .with_children(|versus| {
                fighter(versus, w, icons, enemy, DEFENDER_RED, false);
                bold(versus, "VS", 16., MUTED);
                fighter(versus, w, icons, me, ATTACKER_BLUE, true);
            });
            if let Some(days) = stand {
                hero.spawn(Node {
                    width: percent(100),
                    align_items: AlignItems::Baseline,
                    column_gap: px(10),
                    ..default()
                })
                .with_children(|line| {
                    bold(line, format!("{days} days"), 26., WARM);
                    label(
                        line,
                        "until the final battle. Nobody can attack you before then.",
                        13.,
                        INK2,
                    );
                });
            }
            if war.battles.is_empty() {
                label(hero, "No battle right now.", 12., MUTED);
            }
            let mine = geopolitics::strength(w, me) / 1_000;
            let theirs = geopolitics::strength(w, enemy) / 1_000;
            if invaded && mine.saturating_mul(2) < theirs {
                label(
                    hero,
                    format!(
                        "Your power is {mine} against their {theirs}. You can't win this on the field yet, so peace is your way out."
                    ),
                    13.,
                    INK,
                );
            }
            hero.spawn(Node {
                width: percent(100),
                align_items: AlignItems::Center,
                column_gap: px(12),
                padding: UiRect::all(px(12)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            })
            .insert(BackgroundColor(Color::BLACK.with_alpha(0.25)))
            .with_children(|peace| {
                grow(peace, |t| {
                    bold(t, "End the war", 14., INK);
                    label(
                        t,
                        if sim.peace_refused(me, enemy) {
                            format!("{} refuses while it is winning. Out-arm it or hold out.", name(w, enemy))
                        } else {
                            format!("{} will accept. The fighting stops and you keep what you still hold.", name(w, enemy))
                        },
                        12.,
                        INK2,
                    );
                });
                button(
                    peace,
                    "Seek peace",
                    Action::Diplomacy(enemy.0, Act::Peace),
                    Val::Auto,
                    None,
                );
            });
        },
    );
}

/// One reason line: a small icon, then the text, both in the line's colour.
fn reason(
    parent: &mut ChildSpawnerCommands,
    icons: &Icons,
    key: &str,
    text: impl Into<String>,
    colour: Color,
) {
    parent
        .spawn(Node {
            align_items: AlignItems::Center,
            column_gap: px(6),
            ..default()
        })
        .with_children(|r| {
            icon(r, icons, key, 13., colour);
            label(r, text.into(), 12., colour);
        });
}

/// Why each side hits as hard as it does here: how much of its army is in this
/// fight, and what raises or cuts its damage. Read from the simulation's rules.
fn damage_reasons(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    sim: &statecraft_sim::Simulation,
    icons: &Icons,
    battle: &statecraft_sim::geopolitics::Battle,
    enemy: CountryId,
) {
    let me = w.player();
    parent
        .spawn((
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                padding: UiRect::all(px(12)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(Color::BLACK.with_alpha(0.25)),
        ))
        .with_children(|why| {
            why.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: px(8),
                ..default()
            })
            .with_children(|h| {
                icon(h, icons, "help", 15., WARM);
                bold(h, "Why this damage", 13., INK);
            });
            why.spawn(Node {
                width: percent(100),
                column_gap: px(24),
                ..default()
            })
            .with_children(|cols| {
                for (side, colour) in [(me, ATTACKER_BLUE), (enemy, DEFENDER_RED)] {
                    let f = sim.damage_factors(side, battle);
                    cols.spawn(Node {
                        flex_grow: 1.,
                        flex_basis: px(0),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(3),
                        ..default()
                    })
                    .with_children(|c| {
                        let here = f.reserve + f.from_bases;
                        c.spawn(Node {
                            align_items: AlignItems::Center,
                            column_gap: px(6),
                            ..default()
                        })
                        .with_children(|r| {
                            art(r, icons, good_art(Good::InfantryWeapons), 20., 20.);
                            bold(
                                r,
                                format!("{} of {} divisions here", here, f.divisions),
                                13.,
                                colour,
                            );
                        });
                        if f.battles > 1 {
                            reason(
                                c,
                                icons,
                                "provinces",
                                format!("Army split across {} battles", f.battles),
                                if f.battles > 3 { WARM } else { INK2 },
                            );
                        }
                        if f.from_bases > 0 {
                            reason(
                                c,
                                icons,
                                "military",
                                format!("+{} from military bases in range", f.from_bases),
                                INK2,
                            );
                        }
                        if !f.supplied {
                            reason(c, icons, "logistics", "No base in range: −30% damage", WARM);
                        }
                        reason(
                            c,
                            icons,
                            if f.defending { "military" } else { "next" },
                            if f.defending {
                                "Defending: +25% strength"
                            } else {
                                "Attacking: no defender bonus"
                            },
                            INK2,
                        );
                        if f.capital_fell {
                            reason(c, icons, "country", "Capital fallen: −50% damage", WARM);
                        }
                    });
                }
            });
            label(
                why,
                "Every 3 rifles is one division. Fewer battles at once and a military base in range (a port base covers every coast) raise your damage.",
                11.,
                MUTED,
            );
        });
}

/// One battle at a glance: the ground race, today's damage as a tug of war, each
/// side's attacks, and one big button. You are always on the left, as on the map.
fn battle_board(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    sim: &statecraft_sim::Simulation,
    icons: &Icons,
    battle: &statecraft_sim::geopolitics::Battle,
    enemy: CountryId,
) {
    let me = w.player();
    let ours_attack = battle.attacker == me;
    let (theirs, ours) = if ours_attack {
        (battle.defender_ground, battle.attacker_ground)
    } else {
        (battle.attacker_ground, battle.defender_ground)
    };
    let last = battle.last.map_or((0, 0), |round| {
        if ours_attack {
            (round.defender_damage, round.attacker_damage)
        } else {
            (round.attacker_damage, round.defender_damage)
        }
    });
    // Clicks land at the next round, so show what is already in the chamber.
    let clicked: u64 = battle.clicks.iter().map(|s| s.damage).sum();
    let (enemy_damage, my_damage) = (last.0, if clicked > 0 { clicked } else { last.1 });
    let total = enemy_damage + my_damage;
    let enemy_share = (enemy_damage * 100).checked_div(total).unwrap_or(50);
    let ammo = geopolitics::army_available(w, me, Good::Ammunition);
    parent
        .spawn((
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                padding: UiRect::all(px(14)),
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            BackgroundColor(Color::BLACK.with_alpha(0.3)),
        ))
        .with_children(|board| {
            board
                .spawn(Node {
                    width: percent(100),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    flex_direction: FlexDirection::RowReverse,
                    ..default()
                })
                .with_children(|top| {
                    let province = battle.province.0;
                    let score =
                        |t: &mut ChildSpawnerCommands, c: CountryId, n: u16, colour, flip| {
                            let attacker = (c == me) == ours_attack;
                            t.spawn(Node {
                                align_items: AlignItems::Center,
                                column_gap: px(8),
                                flex_direction: if flip {
                                    FlexDirection::RowReverse
                                } else {
                                    FlexDirection::Row
                                },
                                ..default()
                            })
                            .with_children(|side| {
                                flag(side, icons, &w.countries[c.0 as usize].flag, 36.);
                                let number = bold(side, n.to_string(), 30., colour);
                                side.commands().entity(number).insert(
                                    crate::battle_feed::SmoothGround {
                                        province,
                                        attacker,
                                        count: true,
                                    },
                                );
                            });
                        };
                    score(top, enemy, theirs, DEFENDER_RED, true);
                    top.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|c| {
                        bold(
                            c,
                            w.provinces[battle.province.0 as usize].name.clone(),
                            15.,
                            INK,
                        );
                        label(
                            c,
                            format!("first to {} ground", geopolitics::GROUND_GOAL),
                            11.,
                            MUTED,
                        );
                    });
                    score(top, me, ours, ATTACKER_BLUE, false);
                });
            board
                .spawn(Node {
                    width: percent(100),
                    align_items: AlignItems::Center,
                    column_gap: px(6),
                    flex_direction: FlexDirection::RowReverse,
                    ..default()
                })
                .with_children(|bars| {
                    let goal = f32::from(geopolitics::GROUND_GOAL);
                    let p = battle.province.0;
                    lane(
                        bars,
                        f32::from(theirs) * 100. / goal,
                        DEFENDER_RED,
                        true,
                        (p, !ours_attack),
                    );
                    lane(
                        bars,
                        f32::from(ours) * 100. / goal,
                        ATTACKER_BLUE,
                        false,
                        (p, ours_attack),
                    );
                });
            board
                .spawn(Node {
                    width: percent(100),
                    height: px(40),
                    border_radius: BorderRadius::all(px(8)),
                    overflow: Overflow::clip(),
                    flex_direction: FlexDirection::RowReverse,
                    ..default()
                })
                .with_children(|tug| {
                    for (share, colour, damage, right) in [
                        (enemy_share, DEFENDER_RED, enemy_damage, false),
                        (100 - enemy_share, ATTACKER_BLUE, my_damage, true),
                    ] {
                        tug.spawn((
                            crate::battle_feed::SmoothShare {
                                province: battle.province.0,
                                enemy: !right,
                                target: enemy_share as f32,
                            },
                            Node {
                                width: percent(share as f32),
                                height: percent(100),
                                align_items: AlignItems::Center,
                                justify_content: if right {
                                    JustifyContent::FlexStart
                                } else {
                                    JustifyContent::FlexEnd
                                },
                                padding: UiRect::horizontal(px(12)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BackgroundColor(colour.with_alpha(0.55)),
                        ))
                        .with_children(|half| {
                            if share >= 18 {
                                bold(
                                    half,
                                    format!("{share}%  ·  {}", damage_text(damage)),
                                    14.,
                                    INK,
                                );
                            }
                        });
                    }
                });
            damage_reasons(board, w, sim, icons, battle, enemy);
            attack_columns(board, w, icons, battle, ours_attack);
            control(
                board,
                if ours_attack { "ATTACK" } else { "DEFEND" },
                Action::Strike(battle.province.0),
                percent(100),
                Style::Primary,
                None,
                None,
            );
            label(
                board,
                format!(
                    "{} / {} clicks today  ·  {} ammunition",
                    battle.clicks.len(),
                    geopolitics::MAX_CLICKS_PER_ROUND,
                    ammo
                ),
                11.,
                if ammo == 0 { BIG_HIT_RED } else { MUTED },
            );
        });
}

/// An enemy is massing: say who, why, when, and what stops it.
fn warning_hero(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    sim: &statecraft_sim::Simulation,
    icons: &Icons,
    warning: geopolitics::InvasionWarning,
) {
    use geopolitics::InvasionMotive as Motive;
    let me = w.player();
    let enemy = warning.attacker;
    let days = warning.strikes.saturating_sub(w.day);
    let relations = geopolitics::relation(w, enemy, me);
    let why = match sim.invasion_motive(enemy, me) {
        Some(Motive::SwornEnemy) => "It is your sworn enemy.",
        Some(Motive::DisputedBorder) => "It claims your land.",
        Some(Motive::Wealth) => "You are rich and poorly defended.",
        None => "Its reason has gone, so it will stand down unless that changes.",
    };
    hero_shell(
        parent,
        Color::srgb(0.32, 0.20, 0.05),
        ACCENT.with_alpha(0.55),
        |hero| {
            bold(
                hero,
                format!("{} IS MASSING AGAINST YOU", name(w, enemy).to_uppercase()),
                13.,
                ACCENT,
            );
            hero.spawn(Node {
                width: percent(100),
                align_items: AlignItems::Center,
                column_gap: px(16),
                ..default()
            })
            .with_children(|versus| {
                fighter(versus, w, icons, enemy, DEFENDER_RED, false);
                bold(versus, "VS", 16., MUTED);
                fighter(versus, w, icons, me, ATTACKER_BLUE, true);
            });
            hero.spawn(Node {
                width: percent(100),
                align_items: AlignItems::Baseline,
                column_gap: px(10),
                ..default()
            })
            .with_children(|line| {
                bold(line, format!("{days} days"), 26., ACCENT);
                label(line, format!("until it invades. {why}"), 13., INK2);
            });
            hero.spawn(Node {
                width: percent(100),
                align_items: AlignItems::Center,
                column_gap: px(12),
                padding: UiRect::all(px(12)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            })
            .insert(BackgroundColor(Color::BLACK.with_alpha(0.25)))
            .with_children(|stop| {
                grow(stop, |t| {
                    bold(t, "Stop it", 14., INK);
                    label(
                        t,
                        format!(
                            "A trade agreement or an alliance calls it off. Relations are {relations:+}; an agreement needs +10, and aid raises them. Or out-arm it."
                        ),
                        12.,
                        INK2,
                    );
                });
                button(
                    stop,
                    "Open Diplomacy",
                    Action::Panel(Screen::Diplomacy),
                    Val::Auto,
                    None,
                );
            });
        },
    );
}

fn peace_hero(parent: &mut ChildSpawnerCommands, w: &World, icons: &Icons) {
    let me = w.player();
    let c = &w.countries[me.0 as usize];
    hero_shell(
        parent,
        Color::srgb(0.10, 0.20, 0.17),
        POS.with_alpha(0.4),
        |hero| {
            hero.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: px(16),
                ..default()
            })
            .with_children(|r| {
                flag(r, icons, &c.flag, 60.);
                grow(r, |t| {
                    bold(t, format!("{} is at peace", c.name), 22., INK);
                    label(
                        t,
                        if geopolitics::strength(w, me) == 0 {
                            "You have no weapons. Enemies, and anyone who wants your land or wealth, can invade. Friends will not."
                        } else {
                            "Enemies, and anyone who wants your land or wealth, can invade. Friends will not."
                        },
                        13.,
                        INK2,
                    );
                });
            });
        },
    );
}

fn army_card(parent: &mut ChildSpawnerCommands, w: &World, icons: &Icons) {
    use statecraft_sim::progress::NationalSkill;
    let me = w.player();
    let c = &w.countries[me.0 as usize];
    let army = &c.army;
    let on_the_way = |good: Good| -> u64 {
        w.provinces
            .iter()
            .filter(|p| p.owner == me)
            .map(|p| w.province_incoming(p.id, good))
            .sum()
    };
    let status = |held: u32, good: Good, unit: &str| match on_the_way(good) {
        0 => format!("{held} {unit}"),
        coming => format!("{held} {unit}, {coming} on the way"),
    };
    let ammo = geopolitics::army_available(w, me, Good::Ammunition);
    let mut weapons: Vec<Good> = vec![Good::InfantryWeapons];
    weapons.extend(
        geopolitics::EQUIPMENT
            .into_iter()
            .map(|(good, _, _)| good)
            .filter(|good| {
                geopolitics::click_weapon(*good).is_some()
                    && (army.equipment[*good] > 0
                        || on_the_way(*good) > 0
                        || w.market.supply[good.index()] > 0)
            }),
    );
    let armed = weapons.iter().any(|good| army.equipment[*good] > 0);
    let buy_row = |r: &mut ChildSpawnerCommands, good: Good, amounts: [u32; 2]| {
        let price = w.market.prices[good];
        for amount in amounts {
            button(
                r,
                &format!("Buy {amount} · {}", money(price * i64::from(amount))),
                Action::Purchase(good, amount),
                Val::Auto,
                None,
            );
        }
    };
    card_shell(parent, |card| {
        card.spawn(Node {
            align_items: AlignItems::Center,
            column_gap: px(10),
            ..default()
        })
        .with_children(|t| {
            icon(t, icons, "military", 20., ACCENT);
            bold(t, "Your arsenal", 16., INK);
            bold(t, power_text(w, me), 14., ACCENT);
        });
        label(
            card,
            "Weapons you buy join your arsenal when they arrive. In a battle, pick one on the hotbar and click ATTACK or DEFEND, or set auto-fight. More weapons hit harder.",
            12.,
            INK2,
        );
        if !armed {
            bold(
                card,
                "You have no weapons yet. Buy rifles and ammunition.",
                12.,
                BIG_HIT_RED,
            );
        } else if ammo == 0 {
            bold(
                card,
                "No ammunition: you cannot fight until you buy some.",
                12.,
                BIG_HIT_RED,
            );
        }
        for good in weapons {
            let title = if good == Good::InfantryWeapons {
                "Rifles"
            } else {
                good.name()
            };
            let held = army.equipment[good];
            let detail = match geopolitics::click_weapon(good) {
                Some((punch, _)) => format!("{}, {punch}% damage", status(held, good, "owned")),
                None => status(held, good, "owned"),
            };
            army_row(card, icons, Some(good), title, detail, |r| {
                let amounts = if good == Good::InfantryWeapons {
                    [10, 50]
                } else {
                    [1, 5]
                };
                buy_row(r, good, amounts);
            });
        }
        let detail = format!(
            "{}. One is used every {} clicks.",
            status(ammo, Good::Ammunition, "in stock"),
            geopolitics::CLICKS_PER_AMMO
        );
        army_row(
            card,
            icons,
            Some(Good::Ammunition),
            "Ammunition",
            detail,
            |r| {
                buy_row(r, Good::Ammunition, [10, 50]);
            },
        );
        label(
            card,
            format!(
                "Skills: Attack {}, Defence {}, Mobilisation {}. Spend points under Your country › Upgrades.",
                c.progress.of(NationalSkill::Attack),
                c.progress.of(NationalSkill::Defence),
                c.progress.of(NationalSkill::Mobilisation)
            ),
            12.,
            MUTED,
        );
    });
}

/// A country's fighting strength as one plain number.
pub(crate) fn power_text(w: &World, country: statecraft_sim::CountryId) -> String {
    format!(
        "Power {}",
        number((geopolitics::strength(w, country) / 1_000) as i64)
    )
}

fn army_row(
    parent: &mut ChildSpawnerCommands,
    icons: &Icons,
    good: Option<Good>,
    title: &str,
    detail: String,
    actions: impl FnOnce(&mut ChildSpawnerCommands),
) {
    row(parent, |r| {
        if let Some(g) = good.filter(|g| icons.find(good_art(*g)).is_some()) {
            art(r, icons, good_art(g), 32., 32.);
        } else {
            icon(r, icons, "military", 24., ACCENT);
        }
        grow(r, |t| {
            bold(t, title, 13., INK);
            label(t, detail, 12., MUTED);
        });
        actions(r);
    });
}

/// Everyone else's wars as matchups; a click opens one to its battles.
fn world_wars(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    icons: &Icons,
    expanded: Option<(u16, u16)>,
) {
    let me = w.player();
    let others: Vec<_> = w
        .wars
        .iter()
        .filter(|x| x.attacker != me && x.defender != me)
        .collect();
    section(parent, "Around the world", Some(others.len().to_string()));
    if others.is_empty() {
        label(parent, "No other wars.", 13., MUTED);
    }
    parent
        .spawn(Node {
            width: percent(100),
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(10),
            row_gap: px(10),
            ..default()
        })
        .with_children(|grid| {
            for war in others {
                let open = expanded == Some((war.attacker.0, war.defender.0));
                let width = percent(if open { 100. } else { 48.8 });
                let card = control(
                    grid,
                    "",
                    Action::ToggleWar(war.attacker.0, war.defender.0),
                    width,
                    Style::Button,
                    None,
                    None,
                );
                grid.commands()
                    .entity(card)
                    .insert(Node {
                        width,
                        flex_direction: FlexDirection::Column,
                        row_gap: px(8),
                        padding: UiRect::all(px(12)),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(10)),
                        ..default()
                    })
                    .with_children(|item| {
                        war_summary(item, w, icons, war, open);
                        if open {
                            war_details(item, w, icons, war);
                        }
                    });
            }
        });
}

fn war_summary(
    item: &mut ChildSpawnerCommands,
    w: &World,
    icons: &Icons,
    war: &statecraft_sim::geopolitics::War,
    open: bool,
) {
    let a = &w.countries[war.attacker.0 as usize];
    let d = &w.countries[war.defender.0 as usize];
    item.spawn(Node {
        width: percent(100),
        align_items: AlignItems::Center,
        column_gap: px(8),
        ..default()
    })
    .with_children(|r| {
        flag(r, icons, &a.flag, 26.);
        bold(r, a.name.clone(), 13., INK);
        r.spawn(Node {
            flex_grow: 1.,
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_children(|m| {
            label(m, "invading", 11., MUTED);
        });
        bold(r, d.name.clone(), 13., INK);
        flag(r, icons, &d.flag, 26.);
    });
    item.spawn(Node {
        width: percent(100),
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    })
    .with_children(|r| {
        label(r, power_text(w, a.id), 11., ATTACKER_BLUE);
        label(
            r,
            format!(
                "{} battle{}  ·  {} days  ·  {}",
                war.battles.len(),
                if war.battles.len() == 1 { "" } else { "s" },
                w.day - war.started,
                if open { "Hide" } else { "Details" }
            ),
            11.,
            MUTED,
        );
        label(r, power_text(w, d.id), 11., DEFENDER_RED);
    });
}

/// Standing orders, so the army can fight while you do something else.
fn auto_fight_row(parent: &mut ChildSpawnerCommands, w: &World, icons: &Icons) {
    let army = &w.countries[w.player().0 as usize].army;
    let status = army.auto_fight.filter(|a| a.active(w.day)).map_or_else(
        || "Off. Your army only fights when you click.".to_string(),
        |a| {
            if a.until == u64::MAX {
                format!(
                    "On at {}% power until you stop it. Uses ammunition each day.",
                    a.permille / 10
                )
            } else {
                format!(
                    "On at {}% power for {} more days. Uses ammunition each day.",
                    a.permille / 10,
                    a.until - w.day
                )
            }
        },
    );
    parent
        .spawn(Node {
            width: percent(100),
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
            ..default()
        })
        .with_children(|col| {
            col.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: px(8),
                ..default()
            })
            .with_children(|h| {
                icon(h, icons, "play", 14., WARM);
                bold(h, "Auto-fight", 13., INK);
            });
            label(col, status, 12., INK2);
            col.spawn(Node {
                width: percent(100),
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(6),
                row_gap: px(6),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|r| {
                let current = w.countries[w.player().0 as usize].army.auto_fight;
                let chosen = current.map_or(1_000, |a| a.permille);
                let forever = geopolitics::AUTO_FIGHT_FOREVER;
                // Changing power keeps the length: an open-ended order stays open.
                let days_left = current.map_or(7, |a| {
                    if a.until == u64::MAX {
                        forever
                    } else {
                        a.until.saturating_sub(w.day).clamp(1, 365) as u16
                    }
                });
                label(r, "Power", 11., MUTED);
                for percent_power in [10_u16, 25, 50, 75, 100] {
                    let permille = percent_power * 10;
                    control(
                        r,
                        &format!("{percent_power}%"),
                        Action::AutoFight(days_left, permille),
                        px(44),
                        if permille == chosen {
                            Style::Primary
                        } else {
                            Style::Segment
                        },
                        None,
                        None,
                    );
                }
                label(r, "Days", 11., MUTED);
                for days in [3_u16, 7, 30] {
                    button(
                        r,
                        &format!("{days}d"),
                        Action::AutoFight(days, chosen),
                        px(44),
                        None,
                    );
                }
                button(
                    r,
                    "Until stopped",
                    Action::AutoFight(forever, chosen),
                    Val::Auto,
                    None,
                );
                button(r, "Off", Action::AutoFight(0, 0), px(44), None);
            });
        });
}

/// Last round's attacks, one column per side, largest first.
fn attack_columns(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    icons: &Icons,
    battle: &statecraft_sim::geopolitics::Battle,
    ours_attack: bool,
) {
    let list = crate::battle_feed::attacks(w, battle, true);
    parent
        .spawn(Node {
            width: percent(100),
            column_gap: px(16),
            ..default()
        })
        .with_children(|r| {
            // You are always on the left.
            for attacker in [ours_attack, !ours_attack] {
                r.spawn(Node {
                    flex_grow: 1.,
                    flex_basis: px(0),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(2),
                    ..default()
                })
                .with_children(|column| {
                    let mut side: Vec<_> = list.iter().filter(|a| a.attacker == attacker).collect();
                    side.sort_by_key(|a| std::cmp::Reverse(a.damage));
                    for attack in side.into_iter().take(4) {
                        column
                            .spawn(Node {
                                width: percent(100),
                                align_items: AlignItems::Center,
                                column_gap: px(6),
                                ..default()
                            })
                            .with_children(|line| {
                                if icons.find(good_art(attack.weapon)).is_some() {
                                    art(line, icons, good_art(attack.weapon), 20., 20.);
                                }
                                let weapon = if attack.weapon == Good::InfantryWeapons {
                                    "Rifles"
                                } else {
                                    attack.weapon.name()
                                };
                                label(line, weapon, 11., INK2);
                                line.spawn(Node {
                                    flex_grow: 1.,
                                    ..default()
                                });
                                if attack.result == geopolitics::StrikeResult::Miss {
                                    label(line, "missed", 11., MUTED);
                                } else {
                                    damage_figure(line, attack.damage);
                                }
                            });
                    }
                });
            }
        });
}

/// Damage from this size up is shouted: red, bold and with an exclamation mark.
pub const BIG_DAMAGE: u64 = 10_000;
pub const BIG_HIT_RED: Color = Color::srgb(1., 0.22, 0.18);

/// 840, 1.3k, 11k!, 326k!
pub fn damage_text(damage: u64) -> String {
    let text = if damage >= 1_000 {
        let k = damage as f64 / 1_000.;
        if k >= 10. {
            format!("{k:.0}k")
        } else {
            format!("{k:.1}k").replace(".0k", "k")
        }
    } else {
        damage.to_string()
    };
    if damage >= BIG_DAMAGE {
        text + "!"
    } else {
        text
    }
}

fn damage_figure(parent: &mut ChildSpawnerCommands, damage: u64) {
    if damage >= BIG_DAMAGE {
        bold(parent, damage_text(damage), 18., BIG_HIT_RED);
    } else {
        bold(parent, damage_text(damage), 13., INK2);
    }
}

/// Last round's damage, one figure for each side of the bars above it.
fn damage_line(parent: &mut ChildSpawnerCommands, left: u64, right: u64) {
    parent
        .spawn(Node {
            width: percent(100),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|r| {
            damage_figure(r, left);
            label(r, "damage last round", 11., MUTED);
            damage_figure(r, right);
        });
}

/// What one country is fighting with.
fn gear_list(parent: &mut ChildSpawnerCommands, w: &World, icons: &Icons, country: CountryId) {
    let c = &w.countries[country.0 as usize];
    let rifles = if geopolitics::uses_arsenal(w, country) {
        c.army.equipment[Good::InfantryWeapons]
    } else {
        c.army.divisions
    };
    let mut gear = vec![(Good::InfantryWeapons, rifles)];
    gear.extend(
        geopolitics::EQUIPMENT
            .into_iter()
            .map(|(good, _, _)| (good, c.army.equipment[good]))
            .filter(|(_, count)| *count > 0),
    );
    parent
        .spawn(Node {
            flex_grow: 1.,
            flex_basis: px(0),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            ..default()
        })
        .with_children(|column| {
            bold(column, format!("{} is using", c.name), 11., MUTED);
            column
                .spawn(Node {
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: px(10),
                    row_gap: px(4),
                    ..default()
                })
                .with_children(|list| {
                    for (good, count) in gear {
                        list.spawn(Node {
                            align_items: AlignItems::Center,
                            column_gap: px(4),
                            ..default()
                        })
                        .with_children(|item| {
                            if icons.find(good_art(good)).is_some() {
                                art(item, icons, good_art(good), 30., 30.);
                            } else {
                                label(item, good.name(), 11., INK2);
                            }
                            bold(item, count.to_string(), 12., INK);
                        });
                    }
                });
        });
}

fn gear_columns(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    icons: &Icons,
    left: CountryId,
    right: CountryId,
) {
    parent
        .spawn(Node {
            width: percent(100),
            column_gap: px(16),
            ..default()
        })
        .with_children(|r| {
            gear_list(r, w, icons, left);
            gear_list(r, w, icons, right);
        });
}

/// The opened card: each province being fought over, and what has changed hands.
fn war_details(
    item: &mut ChildSpawnerCommands,
    w: &World,
    icons: &Icons,
    war: &statecraft_sim::geopolitics::War,
) {
    gear_columns(item, w, icons, war.attacker, war.defender);
    for (country, until) in &war.last_stands {
        if *until > w.day {
            bold(
                item,
                format!(
                    "{} is making its Last Stand  ·  {} days",
                    name(w, *country),
                    until - w.day
                ),
                12.,
                WARM,
            );
        }
    }
    for side in [war.attacker, war.defender] {
        if let Some(day) = statecraft_sim::geopolitics::surrender_day(w, side) {
            let text = if day > w.day {
                format!(
                    "{} has lost its capital  ·  surrenders in {} days unless it retakes it",
                    name(w, side),
                    day - w.day
                )
            } else {
                format!(
                    "{} is surrendering  ·  its regions are changing hands",
                    name(w, side)
                )
            };
            bold(item, text, 12., WARM);
        }
    }
    if war.battles.is_empty() {
        label(item, "No battle under way right now.", 12., MUTED);
    }
    for battle in &war.battles {
        item.spawn(Node {
            width: percent(100),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            padding: UiRect::top(px(6)),
            ..default()
        })
        .with_children(|fight| {
            fight
                .spawn(Node {
                    width: percent(100),
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|t| {
                    bold(t, battle.attacker_ground.to_string(), 15., ATTACKER_BLUE);
                    bold(
                        t,
                        format!(
                            "{}  ·  {} attacking  ·  first to {}",
                            w.provinces[battle.province.0 as usize].name,
                            name(w, battle.attacker),
                            geopolitics::GROUND_GOAL
                        ),
                        12.,
                        INK,
                    );
                    bold(t, battle.defender_ground.to_string(), 15., DEFENDER_RED);
                });
            fight
                .spawn(Node {
                    width: percent(100),
                    align_items: AlignItems::Center,
                    column_gap: px(6),
                    ..default()
                })
                .with_children(|bars| {
                    let goal = f32::from(geopolitics::GROUND_GOAL);
                    lane(
                        bars,
                        f32::from(battle.attacker_ground) * 100. / goal,
                        ATTACKER_BLUE,
                        false,
                        (battle.province.0, true),
                    );
                    bars.spawn((
                        Node {
                            width: px(3),
                            height: px(16),
                            ..default()
                        },
                        BackgroundColor(ACCENT),
                    ));
                    lane(
                        bars,
                        f32::from(battle.defender_ground) * 100. / goal,
                        DEFENDER_RED,
                        true,
                        (battle.province.0, false),
                    );
                });
            if let Some(round) = &battle.last {
                damage_line(fight, round.attacker_damage, round.defender_damage);
                attack_columns(fight, w, icons, battle, false);
            }
        });
    }
    let taken: Vec<&str> = war
        .taken
        .iter()
        .rev()
        .take(6)
        .map(|(p, _)| w.provinces[p.0 as usize].name.as_str())
        .collect();
    label(
        item,
        if taken.is_empty() {
            format!(
                "Nothing has changed hands  ·  losses {} / {} units",
                war.attacker_losses, war.defender_losses
            )
        } else {
            format!(
                "Taken: {}  ·  losses {} / {} units",
                taken.join(", "),
                war.attacker_losses,
                war.defender_losses
            )
        },
        11.,
        INK2,
    );
}

const ATTACKER_BLUE: Color = Color::srgb(0.33, 0.54, 0.91);
const DEFENDER_RED: Color = Color::srgb(0.78, 0.38, 0.35);

fn pill(parent: &mut ChildSpawnerCommands, text: impl Into<String>, color: Color) {
    parent
        .spawn((
            Node {
                padding: UiRect::axes(px(9), px(3)),
                border_radius: BorderRadius::all(px(10)),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(color.with_alpha(0.16)),
        ))
        .with_children(|p| {
            bold(p, text, 11., color);
        });
}

fn card_shell(parent: &mut ChildSpawnerCommands, build: impl FnOnce(&mut ChildSpawnerCommands)) {
    parent
        .spawn((
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
                padding: UiRect::all(px(18)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            BackgroundColor(CARD),
            BorderColor::all(LINE),
        ))
        .with_children(build);
}

/// Attack orders and garrisons, below the fighting itself.
fn orders_panel(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    sim: &statecraft_sim::Simulation,
    icons: &Icons,
) {
    let me = w.player();
    let at_war = w.wars.iter().any(|x| x.attacker == me || x.defender == me);
    let targets = sim.attack_targets(me);
    if at_war {
        section(parent, "Launch an attack", Some(targets.len().to_string()));
    }
    if at_war && targets.is_empty() {
        label(
            parent,
            "No target available. Attacks need a connected province, or warships and a port for a landing, and at least one weapon.",
            12.,
            MUTED,
        );
    }
    parent
        .spawn(Node {
            width: percent(100),
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(10),
            row_gap: px(10),
            ..default()
        })
        .with_children(|grid| {
            for id in targets.iter().take(18) {
                let p = &w.provinces[id.0 as usize];
                grid.spawn((
                    Node {
                        width: percent(48.8),
                        align_items: AlignItems::Center,
                        column_gap: px(10),
                        padding: UiRect::all(px(10)),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(10)),
                        ..default()
                    },
                    BackgroundColor(CARD),
                    BorderColor::all(LINE),
                ))
                .with_children(|item| {
                    flag(item, icons, &w.countries[p.owner.0 as usize].flag, 30.);
                    grow(item, |t| {
                        bold(t, p.name.clone(), 13., INK);
                        label(t, name(w, p.owner), 11., MUTED);
                    });
                    if sim.is_landing(me, *id) {
                        pill(item, "By sea", ATTACKER_BLUE);
                    } else {
                        pill(item, "Land", POS);
                    }
                    button(item, "Attack", Action::Attack(id.0), Val::Auto, None);
                });
            }
        });
    let bases: Vec<_> = w
        .provinces
        .iter()
        .filter(|p| p.owner == me && p.military_bases > 0)
        .collect();
    if !at_war && bases.is_empty() {
        return;
    }
    section(parent, "Military bases", Some(bases.len().to_string()));
    label(
        parent,
        "Attacks away from any base fight at 70%. Build one from Construction › Logistics. Defending needs no base.",
        12.,
        MUTED,
    );
    for p in bases {
        row(parent, |r| {
            icon(r, icons, "military", 20., ACCENT);
            bold(r, p.name.clone(), 13., INK);
        });
    }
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
        "Education funding trains the workforce. Actual engineering and electronics production builds industrial experience. Upgrade points are optional efficiency bonuses; they cannot replace these factory requirements. Imports and waiting do not count as production experience.",
        12.,
        MUTED,
    );
    let experience = statecraft_sim::industrialisation::experience(w, c.id);
    ledger(
        parent,
        "Engineering production days",
        format!(
            "{} / 180 advanced · 720 frontier",
            experience.engineering_days
        ),
        INK,
    );
    ledger(
        parent,
        "Electronics production days",
        format!("{} / 360 frontier", experience.electronics_days),
        INK,
    );
    button(
        parent,
        "Fund workforce education",
        Action::CountryTab(1),
        Val::Auto,
        None,
    );
    label(
        parent,
        "Advanced works also require sufficient installed generation. Frontier works add a local university. Existing plants keep running; these requirements apply to new construction.",
        12.,
        MUTED,
    );
    let site = w.provinces.iter().find(|p| p.owner == c.id);
    for good in [
        Good::Tools,
        Good::ElectricMotors,
        Good::MachineTools,
        Good::CircuitBoards,
        Good::Semiconductors,
    ] {
        let i = Industry(good);
        let need = i.skill_required();
        let requirement =
            site.and_then(|p| statecraft_sim::industrialisation::check(w, p, i).err());
        let open = s.skills >= need && requirement.is_none();
        row(parent, |r| {
            grow(r, |t| {
                bold(t, i.recipe().name, 13., INK);
                let inputs: Vec<String> = i
                    .recipe()
                    .inputs
                    .iter()
                    .map(|(g, q)| {
                        format!(
                            "{} {}",
                            statecraft_sim::calibration::item_count(u64::from(*q)),
                            g.name().to_lowercase()
                        )
                    })
                    .collect();
                label(
                    t,
                    format!(
                        "Makes {} {} from {} · {} workers, {} MW a batch",
                        statecraft_sim::calibration::item_count(u64::from(
                            i.recipe().output_amount
                        )),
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
                    "Requirements met".to_string()
                } else if let Some(reason) = &requirement {
                    reason.clone()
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
/// How long a tip stays on the briefing after its condition was last seen.
pub const TIP_DAYS: u64 = 30;
/// The adviser's memory: each topic keeps its latest wording and the last day it
/// applied, so a condition that flickers day to day reads as one steady tip.
#[derive(Default)]
pub struct Briefing {
    country: Option<CountryId>,
    day: u64,
    topics: std::collections::BTreeMap<&'static str, (String, u64)>,
}
impl Briefing {
    fn update(&mut self, w: &World, today: Vec<(&'static str, String)>) -> Vec<String> {
        if self.country != Some(w.player()) || w.day < self.day {
            self.topics.clear();
            self.country = Some(w.player());
        }
        self.day = w.day;
        for (topic, text) in today {
            self.topics.insert(topic, (text, w.day));
        }
        self.topics.retain(|_, (_, seen)| w.day - *seen <= TIP_DAYS);
        // Current problems first, then the ones fixed most recently.
        let mut out: Vec<_> = self.topics.iter().collect();
        out.sort_by_key(|(topic, (_, seen))| (std::cmp::Reverse(*seen), **topic));
        out.into_iter()
            .map(|(_, (text, seen))| {
                if *seen == w.day {
                    text.clone()
                } else {
                    format!("{text} (last seen {} days ago)", w.day - seen)
                }
            })
            .collect()
    }
}
pub fn adviser(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    icons: &Icons,
    briefing: &mut Briefing,
) {
    let me = w.player();
    let c = &w.countries[me.0 as usize];
    let mut tips: Vec<(&'static str, String)> = vec![];
    if c.report.unmet_food > 0 {
        tips.push((
            "food",
            format!(
                "{} of food went unbought today. Build farms and food works, or import food.",
                statecraft_sim::calibration::item_count(u64::from(c.report.unmet_food))
            ),
        ));
    }
    let mut seen = [false; 6];
    for p in w.provinces.iter().filter(|p| p.owner == me) {
        for (i, status) in p.status.iter().enumerate() {
            const TOPICS: [&str; 6] = ["power", "labour", "cash", "input", "storage", "loss"];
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
                tips.push((TOPICS[k], text));
            }
        }
    }
    let s = &c.society;
    if let Some(next) = Industry::ALL.iter().find(|i| s.skills < i.skill_required()) {
        tips.push((
            "skills",
            format!(
                "{} need {}% national skills (now {}%). Raise education in Country › Budget.",
                next.recipe().name,
                next.skill_required() / 10_000,
                s.skills / 10_000
            ),
        ));
    }
    if c.report.imports > c.report.exports * 2 && c.report.imports > 0 {
        tips.push((
            "imports",
            "Imports far exceed exports today. A tariff (Country › Budget) keeps savings at home; the treasury still imports steel, tools and ore tariff-free from a province's panel.".into(),
        ));
    }
    if c.treasury < 1_000 {
        tips.push((
            "treasury",
            "The treasury is low. Slow the spending pace or raise the sales tax.".into(),
        ));
    }
    if let Some(r) = w
        .routes
        .iter()
        .find(|r| (r.a == me || r.b == me) && r.last_volume >= r.carries())
    {
        let other = if r.a == me { r.b } else { r.a };
        tips.push((
            "lane",
            format!(
                "The lane to {} is full. Expand it in Diplomacy.",
                name(w, other)
            ),
        ));
    }
    let mut tips = briefing.update(w, tips);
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

/// Progress › Skills: national level, experience and skill-point allocation.
pub fn national_skills(parent: &mut ChildSpawnerCommands, w: &World, _icons: &Icons) {
    use statecraft_sim::progress::{
        MAX_SKILL, NationalSkill, POINTS_PER_LEVEL, RESPEC_DAYS, xp_for,
    };
    let c = &w.countries[w.player().0 as usize];
    let p = &c.progress;
    let level = p.level();
    section(
        parent,
        &format!("Optional national upgrades · level {level}"),
        Some(format!("{} upgrade points available", p.available())),
    );
    let (lo, hi) = (xp_for(level), xp_for(level + 1));
    label(
        parent,
        format!(
            "{} / {} experience to level {}. Each level grants {POINTS_PER_LEVEL} points; level k of an upgrade costs k points. These optional efficiency bonuses do not replace education or unlock factories. Experience comes once per achievement: a new industry, a new export market, workforce skills, growth in real GDP per person, grid build-out and territory taken.",
            p.xp - lo,
            hi - lo,
            level + 1
        ),
        12.,
        MUTED,
    );
    // Experience bar.
    parent
        .spawn((
            Node {
                width: percent(100),
                height: px(6),
                ..default()
            },
            BackgroundColor(LINE),
        ))
        .with_children(|bar| {
            bar.spawn((
                Node {
                    width: percent(((p.xp - lo) * 100 / (hi - lo).max(1)) as f32),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(ACCENT),
            ));
        });
    let respec = if p.respec_ready(w.day) {
        "Withdrawing a level opens a reset: you may withdraw more the same day, then not again for a year.".to_string()
    } else {
        format!(
            "Reset available again on day {}.",
            p.respec.unwrap_or(0) + RESPEC_DAYS
        )
    };
    label(parent, respec, 12., INK2);
    for (title, military) in [("Economy", false), ("Military", true)] {
        section(parent, title, None);
        for skill in NationalSkill::ALL
            .iter()
            .filter(|s| s.military() == military)
        {
            let k = p.of(*skill);
            row(parent, |r| {
                grow(r, |t| {
                    bold(
                        t,
                        format!("{} · level {k} of {MAX_SKILL}", skill.name()),
                        14.,
                        if k > 0 { INK } else { INK2 },
                    );
                    label(t, skill.effect(), 12., MUTED);
                    label(
                        t,
                        format!(
                            "{} · next level costs {} points",
                            if k == 0 {
                                "Not taken yet".to_string()
                            } else {
                                format!(
                                    "So far: {}% {}",
                                    k * skill.per_level() / 10,
                                    skill.benefit()
                                )
                            },
                            k + 1
                        ),
                        12.,
                        if k > 0 { POS } else { MUTED },
                    );
                });
                button(r, "−", Action::NationalSkill(*skill, false), px(40.), None);
                button(r, "+", Action::NationalSkill(*skill, true), px(40.), None);
            });
        }
    }
}

/// National warehouse inventory in stable catalogue order, including empty items.
pub fn inventory(
    parent: &mut ChildSpawnerCommands,
    w: &World,
    c: CountryId,
    icons: &Icons,
    query: &str,
    whole_country: bool,
    pick: fn(Good) -> Action,
) {
    let country = &w.countries[c.0 as usize];
    let stock = if whole_country {
        w.country_stock(c)
    } else {
        w.country_reserve(c)
    };
    let value: i64 = Good::ALL
        .into_iter()
        .map(|g| stock[g] as i64 * w.market.prices[g])
        .sum();
    // Treasury orders still at sea, or all inbound cargo for the market view.
    let mut arriving = statecraft_sim::PerGood::splat(0_u64);
    for s in w
        .shipments
        .iter()
        .filter(|s| s.to == c && s.state != whole_country)
    {
        arriving[s.good] += u64::from(s.amount);
    }
    parent
        .spawn(Node {
            column_gap: px(6),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|r| {
            for (name, view) in [("State stockpile", false), ("Country market", true)] {
                crate::ui::control(
                    r,
                    name,
                    Action::InventoryView(view),
                    Val::Auto,
                    crate::ui::Style::Segment,
                    None,
                    None,
                );
            }
        });
    section(
        parent,
        &if whole_country {
            format!("{} market stock", country.name)
        } else {
            format!("{} state stockpile", country.name)
        },
        Some(format!("{} in stock", money(value))),
    );
    crate::factories_ui::stock_strip(parent, w, icons, &stock);
    label(
        parent,
        if whole_country {
            "Goods your plants and households trade. Click a slot to buy more."
        } else {
            "Goods your government owns. Click a slot to buy more."
        },
        12.,
        MUTED,
    );
    for category in statecraft_sim::Category::ALL {
        let goods: Vec<_> = Good::ALL
            .into_iter()
            .filter(|g| g.category() == category && crate::item_search::matches(*g, query))
            .collect();
        if goods.is_empty() {
            continue;
        }
        section(
            parent,
            category.name(),
            Some(format!(
                "{} / {} held",
                goods.iter().filter(|g| stock[**g] > 0).count(),
                goods.len()
            )),
        );
        parent
            .spawn(Node {
                width: percent(100),
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(8),
                row_gap: px(8),
                ..default()
            })
            .with_children(|slots| {
                for good in goods {
                    slots
                        .spawn((
                            bevy::ui_widgets::Button,
                            bevy::picking::hover::Hovered::default(),
                            crate::ui::ClickAction(pick(good)),
                            crate::ui::Available(true),
                            crate::ui::Style::Button,
                            Node {
                                width: px(100),
                                height: px(128),
                                padding: UiRect::all(px(6)),
                                border: UiRect::all(px(2)),
                                border_radius: BorderRadius::all(px(4)),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::SpaceBetween,
                                flex_shrink: 0.,
                                ..default()
                            },
                            BackgroundColor(CARD),
                            BorderColor::all(LINE),
                        ))
                        .with_children(|slot| {
                            if icons.find(crate::icons::good_art(good)).is_some() {
                                art(slot, icons, crate::icons::good_art(good), 48., 48.);
                            } else {
                                slot.spawn((
                                    Node {
                                        width: px(48),
                                        height: px(48),
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        ..default()
                                    },
                                    BackgroundColor(LINE),
                                ))
                                .with_children(|fallback| {
                                    bold(
                                        fallback,
                                        good.name().chars().take(2).collect::<String>(),
                                        20.,
                                        ACCENT,
                                    );
                                });
                            }
                            label(
                                slot,
                                good.name(),
                                10.,
                                if stock[good] == 0 { MUTED } else { INK },
                            );
                            bold(
                                slot,
                                statecraft_sim::calibration::item_count(stock[good]),
                                11.,
                                if stock[good] == 0 { MUTED } else { ACCENT },
                            );
                            if arriving[good] > 0 {
                                label(
                                    slot,
                                    format!(
                                        "+{} arriving",
                                        statecraft_sim::calibration::item_count(arriving[good])
                                    ),
                                    9.,
                                    POS,
                                );
                            }
                        });
                }
            });
    }
}

/// Rankings › Education: countries by national skills, the model's education stock.
/// There is no separate literacy figure; skills is what schooling builds.
pub fn education_rankings(parent: &mut ChildSpawnerCommands, w: &World, icons: &Icons) {
    let mut order: Vec<&statecraft_sim::Country> =
        w.countries.iter().filter(|c| c.society.active).collect();
    order.sort_by_key(|c| (std::cmp::Reverse(c.society.skills), c.id.0));
    let rank = order
        .iter()
        .position(|c| c.id == w.player())
        .map_or("—".to_string(), |i| format!("#{}", i + 1));
    section(
        parent,
        "Most skilled countries",
        Some(format!("You: {rank} of {}", order.len())),
    );
    label(
        parent,
        "Skills is the share of a modern, educated workforce, built by schools, teachers and the education budget. It unlocks advanced industry.",
        12.,
        MUTED,
    );
    for (i, c) in order.iter().take(40).enumerate() {
        let mine = c.id == w.player();
        parent
            .spawn((
                Node {
                    width: percent(100),
                    column_gap: px(10),
                    padding: UiRect::axes(px(8), px(5)),
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(px(4)),
                    ..default()
                },
                BackgroundColor(if mine { CARD } else { Color::NONE }),
            ))
            .with_children(|row| {
                row.spawn(Node {
                    width: px(36),
                    ..default()
                })
                .with_children(|n| {
                    bold(
                        n,
                        format!("{}", i + 1),
                        13.,
                        if i < 3 { ACCENT } else { MUTED },
                    );
                });
                flag(row, icons, &c.flag, 22.);
                row.spawn(Node {
                    flex_grow: 1.,
                    ..default()
                })
                .with_children(|n| {
                    bold(n, c.name.clone(), 13., if mine { ACCENT } else { INK });
                });
                row.spawn(Node {
                    width: px(160),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(3),
                    ..default()
                })
                .with_children(|m| {
                    bold(
                        m,
                        format!("{}% skills", c.society.skills / 10_000),
                        13.,
                        INK,
                    );
                    m.spawn((
                        Node {
                            width: percent(100),
                            height: px(5),
                            border_radius: BorderRadius::all(px(3)),
                            ..default()
                        },
                        BackgroundColor(LINE),
                    ))
                    .with_children(|bar| {
                        bar.spawn((
                            Node {
                                width: percent(c.society.skills as f32 / 10_000.),
                                height: percent(100),
                                border_radius: BorderRadius::all(px(3)),
                                ..default()
                            },
                            BackgroundColor(if mine { ACCENT } else { POS }),
                        ));
                    });
                });
                row.spawn(Node {
                    width: px(90),
                    ..default()
                })
                .with_children(|n| {
                    label(
                        n,
                        format!("{}% health", c.society.health / 10_000),
                        12.,
                        MUTED,
                    );
                });
            });
    }
}

#[cfg(test)]
mod clarity_tests {
    use super::*;
    #[test]
    fn growth_needs_comparable_years_instead_of_extrapolating_startup() {
        let mut monthly = vec![100; 15];
        monthly[12..].fill(150);
        for i in 0..14 {
            assert_eq!(growth_at(&monthly, i), None);
        }
        assert_eq!(growth_at(&monthly, 14), Some(50.));
        monthly[..3].fill(0);
        assert_eq!(growth_at(&monthly, 14), None);
    }
    #[test]
    fn graph_money_uses_the_same_dollars_and_real_people_as_the_rest_of_the_ui() {
        let p = history::Point {
            day: 30,
            real: 100_000,
            nominal: 200_000,
            people: 2_000_000,
            treasury: Some(50_000),
        };
        assert_eq!(graph_value(p, 0), Some(5_000_000_000.));
        assert_eq!(graph_value(p, 1), Some(2_500.));
        assert_eq!(graph_value(p, 2), Some(10_000_000_000.));
        assert_eq!(graph_value(p, 3), Some(2_000_000.));
        assert_eq!(graph_value(history::Point { people: 0, ..p }, 1), None);
        assert_eq!(graph_value(p, TREASURY_METRIC), Some(2_500_000_000.));
        assert_eq!(
            graph_value(
                history::Point {
                    treasury: None,
                    ..p
                },
                TREASURY_METRIC
            ),
            None
        );
    }
    #[test]
    fn capita_uses_real_people_and_retains_small_values() {
        // 0.05 Crowns a person is $2,500 at the calibration rate.
        assert_eq!(per_person(100_000, 2_000_000), "$2,500");
        assert_eq!(per_person(5_000_000, 1_000), "$250,000,000");
        assert_eq!(per_person(100, 0), "—");
        assert_eq!(short(0.0123), "0.0123");
    }
}

#[cfg(test)]
mod damage_tests {
    use super::damage_text;
    #[test]
    fn only_big_damage_is_shouted() {
        assert_eq!(damage_text(840), "840");
        assert_eq!(damage_text(1_316), "1.3k");
        assert_eq!(damage_text(9_000), "9k");
        assert_eq!(damage_text(11_000), "11k!");
        assert_eq!(damage_text(325_500), "326k!");
    }
}
