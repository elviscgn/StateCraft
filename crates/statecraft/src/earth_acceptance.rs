//! Acceptance through native intents on the unmodified normal Earth campaign.
//! No stock edits, alternative scenario, or economic rules are present here.
use crate::runtime::{Action, Game, Intents, Options, Telemetry};
use bevy::{app::AppExit, prelude::*};
use statecraft_sim::{Build, Good, Industry, ProvinceId, Shipment, World, persistence};
use std::time::Instant;

#[derive(Default)]
pub struct State {
    stage: u8,
    started: Option<Instant>,
    initial: statecraft_sim::PerGood<u64>,
    money: i64,
    snapshot: Option<World>,
    import: Option<Shipment>,
}
#[derive(Component, Clone)]
struct Capture {
    bit: u8,
    suffix: &'static str,
}
fn steps(intents: &mut Intents, days: u32) {
    intents.0.extend((0..days).map(|_| Action::Step));
}
fn request(commands: &mut Commands, capture: Capture) {
    commands
        .spawn((
            bevy::render::view::screenshot::Screenshot::primary_window(),
            capture,
        ))
        .observe(save_capture);
}
#[allow(clippy::too_many_arguments)]
pub fn run(
    options: Res<Options>,
    game: Res<Game>,
    mut intents: ResMut<Intents>,
    mut state: Local<State>,
    mut commands: Commands,
    mut telemetry: ResMut<Telemetry>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
    mut exit: MessageWriter<AppExit>,
) {
    if !options.earth_economy_smoke {
        return;
    }
    redraw.write(bevy::window::RequestRedraw);
    let start = *state.started.get_or_insert_with(Instant::now);
    assert!(
        start.elapsed().as_secs() < 180,
        "Earth acceptance timed out"
    );
    if start.elapsed().as_secs() < 8 {
        return;
    }
    let w = &game.sim.world;
    let congo = w
        .countries
        .iter()
        .find(|c| c.name == "Congo")
        .expect("normal Congo")
        .id;
    let zanzibar = w
        .countries
        .iter()
        .find(|c| c.name == "Zanzibar")
        .expect("normal Zanzibar")
        .id;
    assert!(w.provincial_campaign() && w.map == statecraft_sim::MapKind::Earth);
    let f = w
        .local_freight
        .as_ref()
        .expect("normal provincial authority");
    let link = f
        .links()
        .iter()
        .position(|l| {
            // The national hub supplies a spoke that already mines iron and makes steel.
            let spoke = &w.provinces[l.b.0 as usize];
            w.provinces[l.a.0 as usize].owner == congo
                && spoke.industries[Industry::Mine.index()] > 0
                && spoke.industries[Industry::SteelWorks.index()] > 0
        })
        .expect("Congo corridor");
    let route = &f.links()[link];
    let (tools, steel) = (route.a, route.b);
    let batches = w.provinces[tools.0 as usize].last_batches[Industry::ToolWorks.index()];
    if state.stage > 0 {
        persistence::validate(w).expect("Earth native state validates");
        assert_eq!(w.total_money(), state.money);
        let now = w.total_goods();
        for (i, initial) in state.initial.iter().enumerate() {
            assert_eq!(
                *initial + w.ledger.produced[i],
                now[i]
                    + w.ledger.recipe_inputs[i]
                    + w.ledger.consumed[i]
                    + w.ledger.construction[i]
            );
        }
    }
    match state.stage {
        0 => {
            assert_eq!(w.player(), congo);
            assert_eq!(w.day, 0);
            state.initial = w.total_goods();
            state.money = w.total_money();
            intents.0.extend([
                Action::AutoFreight(false),
                Action::Trade,
                Action::Select(tools),
                Action::Build(Build::Industry(Industry::ToolWorks)),
                Action::LocalDispatch(tools, steel, Good::Steel, 6),
                Action::LocalDispatch(tools, steel, Good::Tools, 2 + route.travel_days),
            ]);
            steps(&mut intents, route.travel_days);
        }
        1 => {
            intents.0.extend([
                Action::Select(steel),
                Action::Build(Build::Industry(Industry::SteelWorks)),
            ]);
            steps(&mut intents, 8);
        }
        2 => {
            assert_eq!(batches, 0);
            assert!(w.provinces[steel.0 as usize].industries[Industry::SteelWorks.index()] > 1);
            intents.0.extend([
                Action::Select(tools),
                Action::LocalDispatch(steel, tools, Good::Steel, 2),
                Action::LocalLink(link, false),
                Action::Save,
            ]);
        }
        3 => {
            state.snapshot = Some(w.clone());
            intents.0.extend([Action::Step, Action::Load]);
        }
        4 => {
            assert_eq!(state.snapshot.as_ref(), Some(w));
            steps(&mut intents, route.travel_days);
        }
        5 => {
            assert_eq!(batches, 1);
            intents.0.push(Action::Step);
        }
        6 => {
            assert_eq!(batches, 0);
            intents.0.extend([
                Action::LocalLink(link, true),
                Action::LocalDispatch(steel, tools, Good::Steel, 10),
            ]);
            steps(&mut intents, route.travel_days);
        }
        7 => {
            assert_eq!(batches, 4);
            intents.0.extend([
                Action::ExpandLink(link),
                Action::Panel(crate::navigation::Screen::Economy),
                Action::Tab(5),
                Action::Save,
            ]);
        }
        8 => {
            assert_eq!(route.capacity, 14);
            if options.capture.is_some() {
                request(
                    &mut commands,
                    Capture {
                        bit: 1,
                        suffix: "congo",
                    },
                );
            } else {
                telemetry.smoke_captures |= 1;
            }
        }
        9 => {
            if telemetry.smoke_captures & 1 == 0 {
                return;
            }
            intents.0.extend([
                Action::Select(ProvinceId(0)),
                Action::Panel(crate::navigation::Screen::Economy),
                Action::Tab(5),
            ]);
        }
        10 => {
            assert_eq!(game.inspected_country(), zanzibar);
            assert_eq!(w.player(), congo);
            if let Some(import) = w.shipments.iter().find(|s| s.to == zanzibar) {
                assert_eq!(import.to_province, Some(ProvinceId(0)));
                state.import = Some(import.clone());
                if options.capture.is_some() {
                    request(
                        &mut commands,
                        Capture {
                            bit: 2,
                            suffix: "zanzibar-transit",
                        },
                    );
                } else {
                    telemetry.smoke_captures |= 2;
                }
            } else {
                assert!(w.day < 200, "Normal Zanzibar received no import order");
                intents.0.push(Action::Step);
                return;
            }
        }
        11 => {
            if telemetry.smoke_captures & 2 == 0 {
                return;
            }
            let contract = state.import.as_ref().expect("paid import");
            if w.day < contract.arrives {
                intents.0.push(Action::Step);
                return;
            }
            assert!(
                !w.shipments.contains(contract),
                "import must arrive in actual Zanzibar warehouse"
            );
            assert_eq!(game.inspected_country(), zanzibar);
            assert_eq!(w.player(), congo);
            intents.0.push(Action::Save);
        }
        12 => {
            if options.capture.is_some() {
                request(
                    &mut commands,
                    Capture {
                        bit: 4,
                        suffix: "zanzibar-delivered",
                    },
                );
            } else {
                telemetry.smoke_captures |= 4;
            }
        }
        _ => {
            if telemetry.smoke_captures != 7 {
                return;
            }
            info!(
                "STATECRAFT_EARTH_ECONOMY_OK day={} checksum={:016x} Congo=0,1,0,4 Zanzibar_import={}t_{} arrival={}",
                w.day,
                w.checksum(),
                state.import.as_ref().unwrap().amount,
                state.import.as_ref().unwrap().good.name(),
                state.import.as_ref().unwrap().arrives
            );
            exit.write(AppExit::Success);
        }
    }
    state.stage += 1;
}
fn save_capture(
    captured: On<bevy::render::view::screenshot::ScreenshotCaptured>,
    kinds: Query<&Capture>,
    options: Res<Options>,
    mut telemetry: ResMut<Telemetry>,
    mut commands: Commands,
) {
    let kind = kinds
        .get(captured.entity)
        .expect("Earth capture kind")
        .clone();
    let visible = captured
        .image
        .data
        .as_ref()
        .expect("pixels")
        .chunks_exact(4)
        .filter(|p| p[0] > 100 && p[1] > 100 && p[2] > 100)
        .count();
    if visible < 1000 {
        request(&mut commands, kind);
        return;
    }
    let path = options
        .capture
        .as_ref()
        .expect("capture base")
        .with_extension(format!("{}.png", kind.suffix));
    captured
        .image
        .clone()
        .try_into_dynamic()
        .expect("native PNG")
        .save(&path)
        .expect("write Earth capture");
    telemetry.smoke_captures |= kind.bit;
    info!("STATECRAFT_EARTH_CAPTURE {}", path.display());
}
