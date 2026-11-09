//! Paid freight acceptance through native intents on the normal Earth campaign.
//! Factory construction/production is covered by the campaign and placement tests;
//! this smoke must not assume a particular starting industry chain or skill unlock.
use crate::runtime::{Action, Game, Intents, Options, Telemetry};
use bevy::{app::AppExit, prelude::*};
use statecraft_sim::{Good, Industry, World, persistence};
use std::time::Instant;

#[derive(Default)]
pub struct State {
    stage: u8,
    started: Option<Instant>,
    initial: statecraft_sim::PerGood<u64>,
    money: i64,
    snapshot: Option<World>,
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
fn corridor(w: &World) -> usize {
    let congo = w
        .countries
        .iter()
        .find(|c| c.name == "Congo")
        .expect("normal Congo")
        .id;
    w.local_freight
        .as_ref()
        .expect("provincial authority")
        .links()
        .iter()
        .position(|l| {
            w.provinces[l.a.0 as usize].owner == congo
                && w.provinces[l.b.0 as usize].industries[Industry::Mine.index()] > 0
        })
        .expect("Congo hub-to-mine corridor")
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
        "Earth freight acceptance timed out at stage {}",
        state.stage
    );
    if start.elapsed().as_secs() < 8 {
        return;
    }
    let w = &game.sim.world;
    let link = corridor(w);
    let freight = w.local_freight.as_ref().unwrap();
    let route = &freight.links()[link];
    let (hub, spoke) = (route.a, route.b);
    if state.stage > 0 {
        persistence::validate(w).expect("Earth native state validates");
        assert_eq!(w.total_money(), state.money);
        let now = w.total_goods();
        for (g, initial) in state.initial.iter().enumerate() {
            assert_eq!(
                *initial + w.ledger.produced[g],
                now[g]
                    + w.ledger.recipe_inputs[g]
                    + w.ledger.consumed[g]
                    + w.ledger.construction[g]
                    + w.ledger.spoiled[g]
            );
        }
    }
    match state.stage {
        0 => {
            assert_eq!(w.day, 0);
            assert_eq!(w.provinces[hub.0 as usize].owner, w.player());
            state.initial = w.total_goods();
            state.money = w.total_money();
            intents.0.extend([
                Action::AutoFreight(false),
                Action::Trade,
                Action::ExpandLink(link),
                Action::LocalDispatch(hub, spoke, Good::Steel, 1),
                Action::LocalLink(link, false),
                Action::Save,
            ]);
        }
        1 => {
            assert!(freight.cargo().iter().any(|c| c.from == hub
                && c.to == spoke
                && c.good == Good::Steel
                && c.quantity == 1));
            assert!(!freight.link_open(link));
            state.snapshot = Some(w.clone());
            intents.0.extend([Action::Step, Action::Load]);
        }
        2 => {
            assert_eq!(state.snapshot.as_ref(), Some(w));
            steps(&mut intents, route.travel_days);
        }
        3 => {
            assert!(
                !freight
                    .cargo()
                    .iter()
                    .any(|c| c.from == hub && c.to == spoke && c.good == Good::Steel)
            );
            assert!(w.province_stock(spoke)[Good::Steel] > 0);
            state.snapshot = Some(w.clone());
            // The same UI action must reject a new contract across the closed link.
            intents
                .0
                .push(Action::LocalDispatch(hub, spoke, Good::Steel, 1));
        }
        4 => {
            assert_eq!(
                state.snapshot.as_ref(),
                Some(w),
                "rejected dispatch changed accounts or cargo"
            );
            intents.0.extend([
                Action::Select(spoke),
                Action::Panel(crate::navigation::Screen::Economy),
                Action::Tab(5),
            ]);
        }
        5 => {
            if options.capture.is_some() {
                request(
                    &mut commands,
                    Capture {
                        bit: 1,
                        suffix: "closed",
                    },
                );
            } else {
                telemetry.smoke_captures |= 1;
            }
        }
        6 => {
            if telemetry.smoke_captures & 1 == 0 {
                return;
            }
            intents.0.extend([
                Action::LocalLink(link, true),
                Action::LocalDispatch(hub, spoke, Good::Steel, 1),
            ]);
            steps(&mut intents, route.travel_days);
        }
        7 => {
            assert!(freight.link_open(link));
            assert!(w.province_stock(spoke)[Good::Steel] >= 2);
            intents.0.push(Action::Save);
            if options.capture.is_some() {
                request(
                    &mut commands,
                    Capture {
                        bit: 2,
                        suffix: "recovered",
                    },
                );
            } else {
                telemetry.smoke_captures |= 2;
            }
        }
        _ => {
            if telemetry.smoke_captures & 3 != 3 {
                return;
            }
            info!(
                "STATECRAFT_EARTH_ECONOMY_OK day={} checksum={:016x} paid_freight=closed,recovered exact_save=true",
                w.day,
                w.checksum()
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

#[cfg(test)]
mod tests {
    #[test]
    fn current_starting_world_has_the_smoke_corridor_and_dispatch_stock() {
        let w = statecraft_sim::earth_world();
        let route = &w.local_freight.as_ref().unwrap().links()[super::corridor(&w)];
        assert!(w.province_stock(route.a)[statecraft_sim::Good::Steel] >= 2);
    }
}
