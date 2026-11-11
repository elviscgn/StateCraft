//! Panels for the campaign's decisions: policy, companies, market intelligence,
//! diplomacy, military, technology and the economy adviser. Every figure is read
//! from the simulation; nothing here estimates or stores state.
use crate::icons::Icons;
use crate::runtime::{Action, Game};
use crate::ui::{
    ACCENT, CARD, INK, INK2, LINE, MUTED, POS, WARM, art, bold, button, flag, label, ledger,
    metric, money, number, price_per_tonne, section,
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
        "Private investment",
        format!("{} / day", money(r.private_investment)),
        POS,
    );
    ledger(
        parent,
        "Profits sent abroad",
        format!("{} / day", money(r.repatriated)),
        WARM,
    );
    ledger(
        parent,
        "Income from companies abroad",
        format!("{} / day", money(r.foreign_income)),
        POS,
    );
    ledger(
        parent,
        "Soldiers' pay",
        format!("{} / day", money(r.military)),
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
            Some(format!(
                "now {}",
                price_per_tonne(w.market.prices[good.index()])
            )),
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
const METRICS: [&str; 8] = [
    "Real GDP",
    "GDP / person",
    "Nominal GDP",
    "Population",
    "GDP growth %",
    "Item price",
    "Item output",
    "Item exports",
];
/// First item metric in [`METRICS`].
const ITEM_METRICS: usize = 5;
/// Index of "GDP growth %" in [`METRICS`].
const GROWTH_METRIC: usize = 4;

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
    let usd = statecraft_sim::calibration::USD_PER_CROWN as f64
        / statecraft_sim::calibration::TONNES_PER_UNIT as f64;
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
            label(c, "US dollars per tonne", 10., MUTED);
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
    let monetary = metric_index <= 2;
    let units = match metric_index {
        0 | 2 => "US dollars / year",
        1 => "US dollars / person / year",
        3 => "People",
        GROWTH_METRIC => "Year-on-year change (%)",
        ITEM_METRICS => "US dollars / tonne",
        _ => "Tonnes / month",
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
        // One world price: US dollars a tonne (a Crown a kilotonne is $50 a tonne).
        let usd = statecraft_sim::calibration::USD_PER_CROWN as f64 / 1_000.;
        vec![(
            "World price $/t".into(),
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
                        let kt: u64 = group
                            .iter()
                            .filter_map(|c| table.get(c.0 as usize))
                            .map(|t| t[g])
                            .sum();
                        (m.day, kt as f64 * 1_000.)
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
            "Item graphs show each month: the world price in US dollars a tonne, or the tonnes the chosen world, continents and countries made or exported. Pick an item here or in the market."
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
                        statecraft_sim::calibration::tonnes(u64::from(w.routes[l].capacity))
                    ));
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
                money(i64::from(c.army.divisions) * geopolitics::DIVISION_PAY),
                "/ day",
                WARM,
            );
        });
    row(parent, |r| {
        grow(r, |t| {
            label(t, "Raise divisions", 13., INK2);
            label(
                t,
                format!(
                    "Each: {}, 3,000 t steel and 2,000 t tools; {} a day; 1,000 t of tools a month per 4 divisions",
                    money(geopolitics::DIVISION_COST),
                    money(geopolitics::DIVISION_PAY)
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
        "Advanced works also require a local industrial park and sufficient installed generation. Frontier works add a local university. Existing plants keep running; these requirements apply to new construction.",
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
        let foreign = s.skills + geopolitics::KNOW_HOW >= need && requirement.is_none();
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
                            statecraft_sim::calibration::tonnes(u64::from(*q)),
                            g.name().to_lowercase()
                        )
                    })
                    .collect();
                label(
                    t,
                    format!(
                        "Makes {} {} from {} · {} workers, {} MW a batch",
                        statecraft_sim::calibration::tonnes(u64::from(i.recipe().output_amount)),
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
                statecraft_sim::calibration::tonnes(u64::from(c.report.unmet_food))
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
    if !c.policy.foreign_investment {
        tips.push((
            "foreign",
            "Foreign companies are closed out. Welcoming them brings jobs and construction.".into(),
        ));
    }
    if let Some(r) = w
        .routes
        .iter()
        .find(|r| (r.a == me || r.b == me) && r.last_volume >= r.capacity)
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
    label(
        parent,
        if whole_country {
            "Goods in your country's warehouses that plants, households and companies trade and use. It is not the government's; anyone in the economy can take it."
        } else {
            "What your government owns: goods your treasury bought. Only your own construction uses it; companies cannot touch it."
        },
        13.,
        INK2,
    );
    label(
        parent,
        "Select a slot to buy it right here. Green figures are still on the way. Dim quantities mean none held.",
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
                                statecraft_sim::calibration::tonnes(stock[good]),
                                11.,
                                if stock[good] == 0 { MUTED } else { ACCENT },
                            );
                            if arriving[good] > 0 {
                                label(
                                    slot,
                                    format!(
                                        "+{} arriving",
                                        statecraft_sim::calibration::tonnes(arriving[good])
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
        };
        assert_eq!(graph_value(p, 0), Some(5_000_000_000.));
        assert_eq!(graph_value(p, 1), Some(2_500.));
        assert_eq!(graph_value(p, 2), Some(10_000_000_000.));
        assert_eq!(graph_value(p, 3), Some(2_000_000.));
        assert_eq!(graph_value(history::Point { people: 0, ..p }, 1), None);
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
