//! Optional, read-only industrial guide. Actions use ordinary paid commands.
use crate::plant_freight::Terminal;
use crate::*;

pub const CHECKPOINTS: [&str; 5] = [
    "Open the harbour",
    "Produce construction materials locally",
    "Install tool works and a basic machine-tool workshop",
    "Connect both works to the harbour by road or rail",
    "Produce machine tools locally",
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Build(Build),
    Inputs(Terminal),
    Connect,
    Wait,
    Budget,
    Trade,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    pub province: ProvinceId,
    pub completed: [bool; 5],
    pub headline: String,
    pub detail: String,
    pub task: Task,
}
fn recorded(w: &World, owner: CountryId, good: Good) -> bool {
    let c = &w.countries[owner.0 as usize];
    c.progress.achieved.contains(&(1_000 + good.index() as u32))
        || c.report.produced[good] > 0
        || c.month.produced[good] > 0
        || w.history.iter().any(|m| {
            m.produced
                .get(owner.0 as usize)
                .is_some_and(|p| p[good] > 0)
        })
}
pub fn zanzibar(w: &World) -> Option<Project> {
    let owner = w.player();
    let c = w.countries.get(owner.0 as usize)?;
    if w.map != MapKind::Earth || !w.provincial_campaign() || c.name != "Zanzibar" {
        return None;
    }
    let p = w
        .provinces
        .iter()
        .filter(|p| p.owner == owner)
        .max_by_key(|p| (p.ports, p.coastal, std::cmp::Reverse(p.id.0)))?;
    let terminal = |good, workshop| Terminal {
        province: p.id,
        industry: Some(Industry(good)),
        unit: 0,
        workshop,
    };
    let tools = terminal(Good::Tools, false);
    let workshop = terminal(Good::MachineTools, true);
    let connected = |t| w.plant_freight.connected_to_warehouse(t, owner, p.ports);
    let completed = [
        p.ports > 0,
        [Good::Cement, Good::Concrete, Good::Lumber]
            .into_iter()
            .any(|g| recorded(w, owner, g)),
        p.industries[Good::Tools] > 0 && p.machine_tool_workshops > 0,
        connected(tools) && connected(workshop),
        recorded(w, owner, Good::MachineTools),
    ];
    let (headline, detail, task) = if let Some(job) = &p.construction {
        (
            format!("{} under construction", job.build.name()),
            format!(
                "{} economic days remaining. Use the time to arrange supplies, generation and your freight layout.",
                job.days_left
            ),
            Task::Wait,
        )
    } else if !completed[0] {
        ("Open the industrial harbour".into(), "Imports supply fuel, steel and equipment while your own industries develop. A port is the physical hub for the island's freight network.".into(), Task::Build(Build::Port))
    } else if !c.trade_open {
        ("Reopen industrial supply".into(), "Trade is closed. Open borders in Trade so firms can import fuel and inputs and sell their output.".into(), Task::Trade)
    } else {
        let mut next = None;
        // A quarry and cement works are an attainable industrial foundation at low skills.
        if !completed[1] {
            for g in [Good::Limestone, Good::Cement] {
                if p.industries[g] == 0 {
                    next = Some((format!("Build your {}", Industry(g).recipe().name.to_lowercase()), "Limestone + imported coal → cement. Make the materials used by construction before moving into machinery.".into(), Task::Build(Build::Industry(Industry(g)))));
                    break;
                }
                let t = terminal(g, false);
                if !connected(t) {
                    next = Some(connection());
                    break;
                }
            }
        }
        if next.is_none() && !completed[1] {
            next = Some(plant_task(w, terminal(Good::Cement, false)));
        }
        if next.is_none() && c.society.skills < Tier::Industrial.skill() {
            next = Some(if p.schools == 0 {
                ("Train the industrial workforce".into(), "Tools and the basic machine-tool workshop require 30% skills. Build a school and fund teachers in Country → Budget; construction industries can operate while skills grow.".into(), Task::Build(Build::School))
            } else {
                (
                    "Fund engineering education".into(),
                    format!(
                        "National skills are {}%; tools need 30%. Fund education and keep construction plants supplied. Skills grow through funded teaching and productive work.",
                        c.society.skills / 10_000
                    ),
                    Task::Budget,
                )
            });
        }
        if next.is_none() {
            for (build, t) in [
                (Build::Industry(Industry(Good::Tools)), tools),
                (Build::MachineToolWorkshop, workshop),
            ] {
                if p.level_of(build) == 0 {
                    next = Some((format!("Build {}", build.name().to_lowercase()), "Imported steel supports tool works. Steel + ordinary tools feed the basic machine-tool workshop, which makes equipment for later factories.".into(), Task::Build(build)));
                    break;
                }
                if !connected(t) {
                    next = Some(connection());
                    break;
                }
            }
        }
        next.unwrap_or_else(|| if !completed[4] {
            plant_task(w, workshop)
        } else {
            ("Your machinery foundation is working".into(), "Next: components and motors, reliable power, an industrial park and continued engineering production. Advanced factories need 180 active engineering days; frontier industry needs 720 plus 360 electronics days and a university. Choose your next industry in Technology.".into(), Task::Trade)
        })
    };
    Some(Project {
        province: p.id,
        completed,
        headline,
        detail,
        task,
    })
}
fn connection() -> (String, String, Task) {
    ("Connect the factory to the harbour".into(), "Open Logistics, choose Road or Railway, click the factory, add points over land, then click the port and Build connection. Cargo moves along the commissioned route. New factories have no invisible delivery service.".into(), Task::Connect)
}
fn plant_task(w: &World, terminal: Terminal) -> (String, String, Task) {
    let status = w
        .plant_freight
        .depot_index(terminal)
        .map_or(Bottleneck::Idle, |d| w.plant_freight.depots[d].status);
    match status {
        Bottleneck::Power => ("Supply the industrial grid".into(), "Check fuel for the existing generators before adding more generation. Production requires delivered inputs, paid workers and available electricity.".into(), Task::Wait),
        Bottleneck::Input(_) => ("Supply your industrial inputs".into(), "Order a five-day buffer into market stock. It still needs a real seller, shipping capacity and a connected factory route.".into(), Task::Inputs(terminal)),
        Bottleneck::Cash | Bottleneck::Unprofitable => ("Check operating costs".into(), "Review wages, taxes and current input/output quotes. Building another factory cannot fix an operating loss.".into(), Task::Budget),
        Bottleneck::Storage => ("Clear the output store".into(), "Follow collection cargo to the harbour and check real export buyers and available shipping capacity.".into(), Task::Trade),
        _ => ("Follow your industrial cargo".into(), format!("{}: {status}. Inspect the plant's inputs, freight, workers and electricity. Imported equipment does not count as local production.", terminal.recipe(w.map).unwrap().name), if w.plant_freight.served(w, terminal) { Task::Wait } else { Task::Connect }),
    }
}
