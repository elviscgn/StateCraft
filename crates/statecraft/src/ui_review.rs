//! Opt-in native review captures: STATECRAFT_UI_REVIEW=directory with --capture.
//! Visits every management tab and build category without changing economic state.
use crate::{
    navigation::{Navigation, Screen},
    runtime::{Game, Options},
    scene::CaptureSurface,
};
use bevy::prelude::*;
use std::path::PathBuf;

type Case = (String, Option<Screen>, u8, Option<u8>, u8);

#[derive(Resource)]
pub struct Review {
    directory: Option<PathBuf>,
    cases: Vec<Case>,
    index: usize,
    frames: u8,
    pending: bool,
}
impl Default for Review {
    fn default() -> Self {
        let mut cases = vec![];
        for (screen, count) in [
            (Screen::Country, 5),
            (Screen::Provinces, 1),
            (Screen::Economy, 6),
            (Screen::Diplomacy, 2),
            (Screen::Military, 1),
            (Screen::Technology, 1),
            (Screen::Skills, 1),
            (Screen::Rankings, 10),
        ] {
            for tab in 0..count {
                cases.push((format!("{screen:?}-{tab}"), Some(screen), tab, None, 0));
            }
        }
        for category in 0..statecraft_sim::Category::ALL.len() as u8 {
            cases.push((format!("Build-{category}"), None, 0, Some(0), category));
        }
        cases.push(("Logistics-plan".into(), None, 0, Some(1), 0));
        cases.push(("Energy-plan".into(), None, 0, Some(2), 0));
        cases.push(("Build-scroll-end".into(), None, 0, Some(0), 0));
        cases.push(("Market-Steel".into(), Some(Screen::Economy), 2, None, 0));
        cases.push((
            "Markets-scroll-end".into(),
            Some(Screen::Economy),
            2,
            None,
            0,
        ));
        cases.push((
            "GDP-per-person-chart".into(),
            Some(Screen::Rankings),
            5,
            None,
            0,
        ));
        cases.push(("World-summary".into(), None, 0, None, 0));
        cases.push(("Menu".into(), None, 0, None, 0));
        Self {
            directory: std::env::var_os("STATECRAFT_UI_REVIEW").map(PathBuf::from),
            cases,
            index: 0,
            frames: 0,
            pending: false,
        }
    }
}
impl Review {
    pub fn active(&self) -> bool {
        self.directory.is_some()
    }
}
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn capture(
    mut review: ResMut<Review>,
    options: Res<Options>,
    time: Res<Time<Real>>,
    mut nav: ResMut<Navigation>,
    mut game: ResMut<Game>,
    mut brand: ResMut<crate::branding::BrandState>,
    surface: Res<CaptureSurface>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
    mut scroll: Query<
        (&mut ScrollPosition, &ComputedNode),
        Or<(With<crate::ui::Workspace>, With<crate::ui::Catalogue>)>,
    >,
) {
    if review.active() {
        redraw.write(bevy::window::RequestRedraw);
    }
    if !review.active() || time.elapsed_secs() < 12. || review.pending {
        return;
    }
    assert!(
        options.still(),
        "UI review requires --capture for isolated render target"
    );
    if review.index >= review.cases.len() {
        exit.write(AppExit::Success);
        return;
    }
    if review.frames == 0 {
        let (name, screen, tab, catalogue, category) = review.cases[review.index].clone();
        nav.close();
        if let Some(screen) = screen {
            nav.open_tab(screen, tab);
        }
        nav.catalogue = catalogue;
        nav.build_category = category;
        nav.build_page = 0;
        nav.good = if name.starts_with("Market") {
            Some(statecraft_sim::Good::Steel)
        } else {
            None
        };
        nav.chart_metric = if name == "GDP-per-person-chart" { 1 } else { 0 };
        game.detail = name != "World-summary";
        brand.open = name == "Menu";
    }
    review.frames += 1;
    if review.frames == 8 && review.cases[review.index].0.ends_with("scroll-end") {
        for (mut offset, node) in &mut scroll {
            offset.y =
                ((node.content_size().y - node.size().y) * node.inverse_scale_factor()).max(0.);
        }
    }
    if review.frames < 18 {
        return;
    }
    review.pending = true;
    commands
        .spawn(bevy::render::view::screenshot::Screenshot::image(
            surface.0.clone().expect("review render target"),
        ))
        .observe(save);
}
fn save(event: On<bevy::render::view::screenshot::ScreenshotCaptured>, mut review: ResMut<Review>) {
    let dir = review.directory.as_ref().unwrap();
    std::fs::create_dir_all(dir).expect("review directory");
    let path = dir.join(format!(
        "{:02}-{}.png",
        review.index, review.cases[review.index].0
    ));
    event
        .image
        .clone()
        .try_into_dynamic()
        .expect("review pixels")
        .save(&path)
        .expect("review PNG");
    info!("STATECRAFT_UI_REVIEW {}", path.display());
    review.index += 1;
    review.frames = 0;
    review.pending = false;
}
