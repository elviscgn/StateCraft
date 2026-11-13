use bevy::{app::AppExit, prelude::*, window::PrimaryWindow};
use statecraft_sim::{Build, Command, Industry, ProvinceId, Simulation, persistence};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

#[derive(Resource)]
pub struct Options {
    pub peak_test: bool,
    pub provincial_slice: bool,
    pub save: PathBuf,
    pub smoke: bool,
    pub earth_smoke: bool,
    pub earth_economy_smoke: bool,
    pub capture: Option<PathBuf>,
    pub capture_size: [u32; 2],
    pub focus_country: Option<String>,
    pub capture_mode: u8,
    pub light_theme: bool,
    pub capture_menu: bool,
    pub capture_panel: bool,
    pub capture_screen: Option<String>,
    pub world_view: bool,
    /// Map-view camera for captures: east-west and north-south map units, distance.
    pub capture_view: Option<[f32; 3]>,
    pub capture_town: Option<String>,
    /// Lead this country at launch (same rules as the in-game lead action).
    pub lead: Option<String>,
    /// Capped frame-time run on the real window, including paused/background phases.
    pub measure: bool,
}
impl Options {
    pub fn still(&self) -> bool {
        self.capture.is_some() && !self.smoke
    }
    pub fn ui_size(&self, window: &Window) -> Vec2 {
        if self.still() {
            Vec2::new(self.capture_size[0] as f32, self.capture_size[1] as f32)
        } else {
            Vec2::new(window.width(), window.height())
        }
    }
    pub fn parse() -> Self {
        let mut save = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Library/Application Support/StateCraft/earth-checkpoint.json");
        let mut smoke = false;
        let mut peak_test = false;
        let mut provincial_slice = false;
        let mut isolated = false;
        let mut earth_smoke = false;
        let mut earth_economy_smoke = false;
        let mut capture = None;
        let mut capture_size = [1440, 900];
        let mut focus_country = None;
        let mut capture_mode = 1;
        let mut light_theme = false;
        let mut capture_menu = false;
        let mut capture_panel = false;
        let mut capture_screen = None;
        let mut world_view = false;
        let mut capture_view = None;
        let mut capture_town = None;
        let mut lead = None;
        let mut measure = false;
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--save-dir" => {
                    isolated = true;
                    save = PathBuf::from(args.next().expect("--save-dir needs a directory"))
                        .join("checkpoint.json")
                }
                "--smoke" => smoke = true,
                "--provincial-slice" => provincial_slice = true,
                "--peak-test" => peak_test = true,
                "--earth-economy-smoke" => {
                    smoke = true;
                    earth_smoke = true;
                    earth_economy_smoke = true;
                }
                "--earth-smoke" => {
                    smoke = true;
                    earth_smoke = true;
                }
                "--capture" => {
                    capture = Some(PathBuf::from(
                        args.next().expect("--capture needs a PNG path"),
                    ))
                }
                "--capture-size" => {
                    let size = args.next().expect("--capture-size needs WIDTHxHEIGHT");
                    let (width, height) = size
                        .split_once('x')
                        .expect("--capture-size needs WIDTHxHEIGHT");
                    capture_size = [
                        width.parse().expect("capture width"),
                        height.parse().expect("capture height"),
                    ];
                    assert!(
                        (1024..=3840).contains(&capture_size[0])
                            && (768..=2160).contains(&capture_size[1]),
                        "capture size outside supported bounds"
                    );
                }
                "--capture-panel" => capture_panel = true,
                "--capture-screen" => {
                    let screen = args.next().expect("--capture-screen needs a screen name");
                    assert!(
                        [
                            "country",
                            "budget",
                            "people",
                            "country-economy",
                            "inventory",
                            "provinces",
                            "economy",
                            "production",
                            "markets",
                            "opportunities",
                            "trade",
                            "companies",
                            "logistics",
                            "summary",
                            "plant",
                            "inspect-port",
                            "inspect-road",
                            "inspect-school",
                            "inspect-university",
                            "inspect-generator",
                            "inspect-grid",
                            "inspect-park",
                            "inspect-access",
                            "diplomacy",
                            "military",
                            "factories",
                            "technology",
                            "skills",
                            "rankings",
                            "rankings-resources",
                            "rankings-untracked",
                            "rankings-gdp",
                            "rankings-graphs",
                            "rankings-education",
                            "rankings-power",
                            "rankings-military",
                            "rankings-industry"
                        ]
                        .contains(&screen.as_str()),
                        "unknown capture screen"
                    );
                    capture_screen = Some(screen);
                }
                "--capture-town" => {
                    capture_town =
                        Some(args.next().expect("--capture-town needs a settlement name"))
                }
                "--world" => world_view = true,
                "--measure" => measure = true,
                "--lead" => lead = Some(args.next().expect("--lead needs a country name")),
                "--capture-view" => {
                    let text = args.next().expect("--capture-view needs X,Z,DISTANCE");
                    let v: Vec<f32> = text
                        .split(',')
                        .map(|n| n.parse().expect("--capture-view needs numbers"))
                        .collect();
                    capture_view =
                        Some(<[f32; 3]>::try_from(v).expect("--capture-view needs X,Z,DISTANCE"));
                }
                "--light" => light_theme = true,
                "--capture-menu" => capture_menu = true,
                "--focus-country" => {
                    focus_country = Some(args.next().expect("--focus-country needs a name"))
                }
                "--capture-mode" => {
                    capture_mode = match args.next().as_deref() {
                        Some("political") => 1,
                        Some("terrain") => 2,
                        Some("resources") => 5,
                        _ => panic!("--capture-mode needs terrain, political or resources"),
                    };
                }
                "--help" => {
                    println!(
                        "StateCraft [--save-dir DIRECTORY] [--smoke] [--capture FILE.png]\nSpace pause | . step | 1/2/3 speed | WASD/arrows pan | Q/E orbit | wheel / two-finger scroll / pinch zoom\nLeft click select | left/right drag pan | middle drag orbit | G Ground/World\nTab next province | A all provinces | H peek | J focus nation | B lead | P map mode\nF1 menu | F8 theme | F3 diagnostics | F10 uncapped FPS | Home reset | F5 save | F9 load\nAlt+1–9 panels | Esc close | F farm, M mine, C food, L steel, T tools\n--smoke runs a scripted native interaction check and exits; isolate with --save-dir.\n--earth-economy-smoke --save-dir DIRECTORY validates paid Congo freight, disconnection and exact save recovery on normal Earth.\n--earth-smoke checks the global campaign; --smoke checks the small fixture.\n--capture without --smoke captures the normal launch view and exits.\n--focus-country NAME frames that nation; --capture-mode terrain|political|resources selects the mode.\n--capture-menu captures the branded menu; --light selects the light theme.\n--world opens World; --capture-panel opens Economy over the current scene.\n--capture-screen NAME selects a review panel (country, budget, people, country-economy, provinces, economy, production, markets, trade, companies, logistics, diplomacy, military, technology, skills, summary).\n--provincial-slice --save-dir DIRECTORY opens the experimental physical chain.\n--peak-test --save-dir DIRECTORY starts an isolated peak Earth planning fixture.\n--capture-town NAME frames a settlement; --capture-view X,Z,DISTANCE sets zoom."
                    );
                    std::process::exit(0);
                }
                _ => {
                    eprintln!("Unknown option: {arg}");
                    std::process::exit(2);
                }
            }
        }
        assert!(
            !peak_test || (isolated && !smoke),
            "--peak-test requires --save-dir and cannot be combined with --smoke"
        );
        assert!(
            !provincial_slice || (isolated && !peak_test && !earth_smoke),
            "--provincial-slice requires --save-dir and a separate scenario"
        );
        assert!(
            !earth_economy_smoke || (isolated && !provincial_slice),
            "Earth acceptance requires --save-dir and the normal Earth campaign"
        );
        if earth_economy_smoke && lead.is_none() {
            lead = Some("Congo".into());
        }
        Self {
            earth_economy_smoke,
            provincial_slice,
            peak_test,
            save,
            smoke,
            earth_smoke,
            focus_country,
            capture_mode,
            light_theme,
            capture_menu,
            capture_panel,
            capture_screen,
            world_view,
            capture_view,
            capture_town,
            lead,
            measure,
            capture,
            capture_size,
        }
    }
}

#[derive(Resource)]
pub struct Game {
    pub sim: Simulation,
    pub selected: ProvinceId,
    /// False while the World map has only a country chosen; a second click in it picks
    /// `selected` itself. Province lists, Tab and Ground always pick a province.
    pub province_picked: bool,
    /// Country currently shown on the physical ground; does not grant command authority.
    pub ground_country: statecraft_sim::CountryId,
    /// Resource marker selected for map inspection, never an economic command.
    pub selected_deposit: Option<usize>,
    pub detail: bool,
    pub notice: String,
    pub revision: u64,
    pub scene_revision: u64,
}
/// The authored starting world for these options, before any checkpoint is consulted.
fn starting_simulation(options: &Options) -> Simulation {
    if options.smoke && !options.earth_smoke && !options.provincial_slice && !options.peak_test {
        Simulation::default()
    } else if options.provincial_slice {
        Simulation::new(statecraft_sim::provincial_slice_world())
    } else if options.peak_test {
        Simulation::new(statecraft_sim::peak_earth_world())
    } else {
        Simulation::new(statecraft_sim::earth_world())
    }
}

/// Presentation-only preparation shared by launch and a new campaign.
fn prepare_world(options: &Options, sim: &mut Simulation) {
    if sim.world.map == statecraft_sim::MapKind::Earth {
        for country in &mut sim.world.countries {
            if country.flag.is_empty()
                && let Some(author) = statecraft_sim::earth_catalog()
                    .countries
                    .iter()
                    .find(|c| c.name == country.name)
            {
                country.flag = author.flag.clone();
            }
        }
    }
    // Saves from before the Crown carry national labels ("ZSh", "credits", "units")
    // for what was always one shared money. The label is display-only.
    for country in &mut sim.world.countries {
        country.currency = statecraft_sim::CURRENCY.into();
    }
    if let Some(name) = &options.lead
        && let Some(id) = sim
            .world
            .countries
            .iter()
            .find(|c| &c.name == name)
            .map(|c| c.id)
    {
        let _ = sim.world.choose_nation(id);
    }
}

/// Opens on the chosen nation's seat of government (else its largest town), so
/// Ground starts on the capital rather than whichever province is listed first.
fn starting_selection(sim: &Simulation, options: &Options) -> ProvinceId {
    let w = &sim.world;
    let Some(c) = options
        .focus_country
        .as_ref()
        .or(options.lead.as_ref())
        .map(|name| {
            w.countries
                .iter()
                .find(|c| c.name.eq_ignore_ascii_case(name))
                .unwrap_or_else(|| panic!("Unknown country: {name}"))
        })
    else {
        return ProvinceId(0);
    };
    let first = w
        .provinces
        .iter()
        .find(|p| p.owner == c.id)
        .expect("selected country has territory")
        .id;
    c.army
        .capital
        .filter(|p| w.provinces[p.0 as usize].owner == c.id)
        .or_else(|| {
            w.settlements
                .iter()
                .filter(|s| !s.rural && w.provinces[s.province.0 as usize].owner == c.id)
                .max_by_key(|s| (s.population, std::cmp::Reverse(s.id.0)))
                .map(|s| s.province)
        })
        .unwrap_or(first)
}

impl Game {
    pub fn open(options: &Options) -> Self {
        let (mut sim, notice) = if options.provincial_slice {
            let world = if !options.smoke && options.save.exists() {
                let world =
                    persistence::load(&options.save).expect("valid isolated slice checkpoint");
                assert!(
                    world.local_freight.is_some(),
                    "Slice directory contains a national campaign"
                );
                world
            } else {
                statecraft_sim::provincial_slice_world()
            };
            (Simulation::new(world), "Experimental provincial chain · Economy → Logistics. Build steel in Greenfold, tools in Westhaven; dispatch steel, then step two days. F5 saves.".into())
        } else if options.peak_test {
            (Simulation::new(statecraft_sim::peak_earth_world()), "Peak Earth planning fixture · 1,000,000 people per settlement · authored maximum installed capacity. Real costs, shortages and conservation still apply.".into())
        } else if options.smoke {
            (starting_simulation(options), "Native smoke check".into())
        } else if options.save.exists() {
            match persistence::load(&options.save) {
                Ok(world) => (
                    Simulation::new(world),
                    "Checkpoint restored. Press Space to begin.".into(),
                ),
                Err(error) => match persistence::load(&persistence::previous_path(&options.save)) {
                    Ok(world) => (
                        Simulation::new(world),
                        format!("Recovered previous checkpoint. Current save: {error}"),
                    ),
                    Err(_) => (
                        starting_simulation(options),
                        format!("Checkpoint could not be loaded; a fresh world is paused. {error}"),
                    ),
                },
            }
        } else {
            (
                starting_simulation(options),
                "Build an economy that can stand on its own. Select a province to begin.".into(),
            )
        };
        prepare_world(options, &mut sim);
        let selected = starting_selection(&sim, options);
        let ground_country = sim.world.provinces[selected.0 as usize].owner;
        Self {
            sim,
            selected,
            province_picked: false,
            ground_country,
            selected_deposit: None,
            detail: false,
            notice,
            revision: 0,
            scene_revision: 0,
        }
    }
    /// Selection is an inspection context, independent of command authority.
    pub fn inspected_country(&self) -> statecraft_sim::CountryId {
        self.sim.world.provinces[self.selected.0 as usize].owner
    }
    pub fn change(&mut self) {
        self.revision += 1;
    }
}

#[derive(Resource)]
pub struct GameClock {
    pub paused: bool,
    pub speed: u8,
    pub accumulator: f64,
    pub slow_frames: u64,
    /// Days stepping on a worker whose result is not shown yet. Moving things are
    /// drawn that far past the shown day, so they never jump back while it runs.
    pub in_flight: u32,
}
impl GameClock {
    /// How far past the shown day the world has advanced, in days.
    pub fn progress(&self) -> f64 {
        f64::from(self.in_flight) + self.accumulator
    }
}
impl Default for GameClock {
    fn default() -> Self {
        Self {
            paused: true,
            speed: 1,
            accumulator: 0.0,
            slow_frames: 0,
            in_flight: 0,
        }
    }
}

#[derive(Resource, Default)]
pub struct Telemetry {
    pub fps: f64,
    pub rendered_frames: u64,
    pub smoke_render_start: u64,
    pub last_tick: Duration,
    pub max_tick: Duration,
    pub updates: u64,
    pub smoke_stage: u8,
    pub smoke_started: Option<Instant>,
    pub smoke_camera: Option<Vec3>,
    pub smoke_captures: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// Open the led Zanzibar project's details; never commission anything.
    Project,
    ProjectTask(statecraft_sim::projects::Task),
    ProjectMaterials(Build),
    HideProject(bool),
    CountryTab(u8),
    Markets,
    HoldTrade(bool),
    MarketMargins(bool),
    Panel(crate::navigation::Screen),
    Tab(u8),
    /// Raise (`true`) or withdraw one level of a national skill.
    NationalSkill(statecraft_sim::progress::NationalSkill, bool),
    /// Build catalogue: show a goods category's industries, or turn its page.
    BuildCategory(u8),
    BuildPage(bool),
    /// Rankings › Graphs metric.
    ChartMetric(u8),
    /// Buy what is spare now and keep the rest of the amount on standing order.
    OrderImport(statecraft_sim::Good, u32),
    /// Cancel the standing import order for a good into a province.
    CancelImport(statecraft_sim::Good, statecraft_sim::ProvinceId),
    /// Stop (`true`) or allow your firms selling a good abroad.
    KeepHome(statecraft_sim::Good, bool),
    /// Item graphs: step to the next (`true`) or previous item.
    ChartGood(bool),
    /// Add or remove one chart line.
    ChartSeries(u16),
    /// Rankings › GDP order.
    GdpSort(u8),
    /// Inventory view: false is the state stockpile, true the whole country.
    InventoryView(bool),
    /// Selects an item on the current screen without opening Markets.
    PickGood(statecraft_sim::Good),
    /// Where new orders are delivered: true for plants (market stock).
    OrderForPlants(bool),
    /// Orders every material a build in the selected province still lacks.
    BuyMissing(statecraft_sim::Build),
    /// Orders five days of a plant's short inputs into market stock.
    BuyInputs(statecraft_sim::plant_freight::Terminal),
    Market(statecraft_sim::Good),
    Scene(bool),
    DismissCountry,
    GroundBuild(u8),
    MapMode(u8),
    ResourceFilter(Option<crate::earth::ResourceFamily>),
    SelectDeposit(usize),
    Zoom(i8),
    WorldOverview,
    Activity,
    ClosePanel,
    BackPanel,
    Peek,
    Catalogue(u8),
    OrderAmount(u32),
    ClearItemSearch,
    NextProvince(i8),
    /// A map click: on the World map the first click in a country chooses the country,
    /// a second click in the chosen country chooses the province under the cursor.
    MapPick(ProvinceId),
    Pause,
    Speed(u8),
    Step,
    Select(ProvinceId),
    View,
    Home,
    Diagnostics,
    Menu,
    ResumeMenu,
    Theme,
    Credits,
    Focus,
    Lead,
    LeadReady(u16),
    Build(Build),
    Tool(crate::construction::Tool),
    ConfirmSite,
    RotateSite,
    MoveSite,
    FinishRoute,
    CancelRoute,
    CancelTool,
    Trade,
    LocalDispatch(ProvinceId, ProvinceId, statecraft_sim::Good, u32),
    LocalLink(usize, bool),
    ExpandLink(usize),
    AutoFreight(bool),
    /// Move public service `0` education, `1` healthcare, `2` governance by permille.
    Services(u8, i16),
    /// Move a policy lever: `0` tax, `1` spending pace, `2` tariff (by permille or
    /// days), `4` cycles the priority industry.
    Policy(u8, i16),
    /// Sell (true) or buy back (false) a month of national income in bonds.
    Bonds(bool),
    Diplomacy(u16, statecraft_sim::Act),
    OpenLane(u16),
    ExpandLane(u16),
    /// Open a provincial battle.
    Attack(u16),
    Downgrade(u16, Build),
    /// Add a production line inside a placed factory.
    UpgradeFacility(u64),
    /// Add 24 MW to a province's power plant of this kind.
    UpgradePower(u16, statecraft_sim::PowerKind),
    /// Close the panels and show this factory on the ground.
    InspectFacility(u64),
    SellSteel(u16),
    Strike(u16),
    SelectWeapon(statecraft_sim::Good),
    AutoFight(u16, u16),
    LoadBackup,
    ToggleWar(u16, u16),
    FocusBattle(u16),
    SellSteelAbroad(u16, bool),
    /// The treasury imports tonnes of a good into the selected province.
    Purchase(statecraft_sim::Good, u32),
    Save,
    Load,
    NewGame,
}
/// Game speed while one of the player's battles is running: two seconds a day.
pub const WAR_DAYS_PER_SECOND: f64 = 0.5;
/// Peacetime game days per real second at 1x.
pub const BASE_DAYS_PER_SECOND: f64 = 1.0;
#[derive(Resource, Default)]
pub struct Intents(pub Vec<Action>);

pub fn keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    brand: Res<crate::branding::BrandState>,
    mut intents: ResMut<Intents>,
    focus: Res<bevy::input_focus::InputFocus>,
    buttons: Query<(), With<bevy::ui_widgets::Button>>,
    search: Option<Res<crate::item_search::Search>>,
    text_inputs: Query<(), With<bevy::ui_widgets::TextInput>>,
) {
    if focus
        .get()
        .is_some_and(|entity| text_inputs.contains(entity))
        || search.as_ref().is_some_and(|s| s.block_shortcuts)
    {
        // Saving remains available while editing; printable shortcuts must not fire.
        if keys.just_pressed(KeyCode::F5) {
            intents.0.push(Action::Save);
        }
        return;
    }
    if brand.open {
        return;
    }
    let button_focused = focus.get().is_some_and(|entity| buttons.contains(entity));
    let shortcuts = [
        (KeyCode::Space, Action::Pause),
        (KeyCode::Digit1, Action::Speed(1)),
        (KeyCode::Digit2, Action::Speed(4)),
        (KeyCode::Digit3, Action::Speed(12)),
        (KeyCode::Period, Action::Step),
        (KeyCode::KeyG, Action::View),
        (KeyCode::Home, Action::Home),
        (KeyCode::KeyJ, Action::Focus),
        (KeyCode::KeyH, Action::Peek),
        (KeyCode::KeyA, Action::Home),
        (KeyCode::KeyB, Action::Lead),
        (KeyCode::F5, Action::Save),
        (KeyCode::F9, Action::Load),
        (KeyCode::KeyR, Action::RotateSite),
        (KeyCode::Enter, Action::FinishRoute),
        (
            KeyCode::KeyF,
            Action::Tool(crate::construction::Tool::Facility(Build::Industry(
                Industry::Farm,
            ))),
        ),
        (
            KeyCode::KeyM,
            Action::Tool(crate::construction::Tool::Facility(Build::Industry(
                Industry::Mine,
            ))),
        ),
        (
            KeyCode::KeyC,
            Action::Tool(crate::construction::Tool::Facility(Build::Industry(
                Industry::FoodWorks,
            ))),
        ),
        (
            KeyCode::KeyL,
            Action::Tool(crate::construction::Tool::Facility(Build::Industry(
                Industry::SteelWorks,
            ))),
        ),
        (
            KeyCode::KeyT,
            Action::Tool(crate::construction::Tool::Facility(Build::Industry(
                Industry::ToolWorks,
            ))),
        ),
    ];
    for (key, action) in shortcuts {
        // Focused widgets handle Enter/Space before global shortcuts.
        if keys.just_pressed(key)
            && !keys.pressed(KeyCode::AltLeft)
            && !keys.pressed(KeyCode::AltRight)
            && !(button_focused && matches!(key, KeyCode::Enter | KeyCode::Space))
        {
            intents.0.push(action);
        }
    }
    if keys.just_pressed(KeyCode::Tab) && !button_focused {
        intents.0.push(Action::NextProvince(1));
    }
    if keys.just_pressed(KeyCode::Escape) {
        intents.0.push(Action::ClosePanel);
    }
    if keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight) {
        for (key, screen) in [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
            KeyCode::Digit7,
            KeyCode::Digit8,
            KeyCode::Digit9,
        ]
        .into_iter()
        .zip(crate::navigation::Screen::ALL)
        {
            if keys.just_pressed(key) {
                intents.0.push(Action::Panel(screen));
            }
        }
    }
}

/// Where automatic backups go; manual saves and new games never write here.
pub fn backup_path(save: &std::path::Path) -> PathBuf {
    save.with_extension("backup.json")
}

#[derive(Default)]
pub struct AutoBackup {
    last: Option<Instant>,
    day: Option<u64>,
    writing: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

/// Seconds between background backups while the world has moved on.
const BACKUP_SECONDS: u64 = 120;

/// Writes a separate backup on exit and every two minutes, the latter on a thread
/// so the frame never waits on a multi-megabyte save.
pub fn auto_backup(
    game: Res<Game>,
    options: Res<Options>,
    construction: Res<crate::construction::Construction>,
    mut exits: MessageReader<AppExit>,
    mut state: Local<AutoBackup>,
) {
    use std::sync::atomic::Ordering;
    if options.smoke
        || options.earth_smoke
        || options.earth_economy_smoke
        || options.capture.is_some()
    {
        return;
    }
    let path = backup_path(&options.save);
    let world = &game.sim.world;
    if exits.read().next().is_some() {
        for _ in 0..150 {
            if !state.writing.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        // The layout first: see `Layout::save`.
        if construction.layout.save(&path, world).is_ok() {
            let _ = persistence::save_atomic(&path, world);
        }
        return;
    }
    let last = *state.last.get_or_insert_with(Instant::now);
    if last.elapsed() < Duration::from_secs(BACKUP_SECONDS)
        || state.day == Some(world.day)
        || state.writing.swap(true, Ordering::SeqCst)
    {
        return;
    }
    state.last = Some(Instant::now());
    state.day = Some(world.day);
    let (world, layout) = (world.clone(), construction.layout.clone());
    let writing = state.writing.clone();
    std::thread::spawn(move || {
        if layout.save(&path, &world).is_ok() {
            let _ = persistence::save_atomic(&path, &world);
        }
        writing.store(false, Ordering::SeqCst);
    });
}

#[allow(clippy::too_many_arguments)]
pub fn apply_intents(
    mut intents: ResMut<Intents>,
    mut game: ResMut<Game>,
    mut clock: ResMut<GameClock>,
    mut navigation: ResMut<crate::navigation::Navigation>,
    options: Res<Options>,
    mut brand: ResMut<crate::branding::BrandState>,
    mut style: ResMut<crate::landscape::MapStyle>,
    mut rig: ResMut<crate::camera::Rig>,
    mut construction: ResMut<crate::construction::Construction>,
    land: Res<crate::ground::Land>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
    mut commands: Commands,
    telemetry: Option<Res<Telemetry>>,
    mut pending_lead: Local<Option<(u16, Instant, u64)>>,
    mut loading_overlay: Local<Option<Entity>>,
    ui_state: (
        Option<ResMut<crate::item_search::Search>>,
        Option<ResMut<crate::market_ui::OrderFeedback>>,
    ),
) {
    let (mut search, mut order_feedback) = ui_state;
    if pending_lead.is_none() {
        if let Some(entity) = loading_overlay.take() {
            commands.entity(entity).despawn();
        }
    } else if let Some((owner, started, frames)) = *pending_lead {
        redraw.write(bevy::window::RequestRedraw);
        if started.elapsed() >= Duration::from_millis(150)
            && telemetry
                .as_ref()
                .is_none_or(|t| t.rendered_frames > frames + 1)
        {
            intents.0.insert(0, Action::LeadReady(owner));
            *pending_lead = None;
        }
    }
    if options.still() {
        intents.0.clear();
        return;
    }
    for action in intents.0.drain(..) {
        debug!(?action, "Applying player intent");
        // Deep links resolve the led country's actual project site, independent
        // of a foreign province the player happened to inspect. Execution still
        // uses the ordinary placement or paid purchase command below.
        let action = match action {
            Action::Project | Action::ProjectTask(_) | Action::ProjectMaterials(_) => {
                let Some(project) = statecraft_sim::projects::zanzibar(&game.sim.world) else {
                    continue;
                };
                game.selected = project.province;
                game.province_picked = true;
                game.selected_deposit = None;
                match action {
                    Action::ProjectTask(statecraft_sim::projects::Task::Build(build)) => {
                        Action::Tool(crate::construction::Tool::Facility(build))
                    }
                    Action::ProjectMaterials(build) => Action::BuyMissing(build),
                    Action::ProjectTask(statecraft_sim::projects::Task::Inputs(terminal)) => {
                        Action::BuyInputs(terminal)
                    }
                    Action::ProjectTask(statecraft_sim::projects::Task::Connect) => Action::Tool(
                        crate::construction::Tool::Route(crate::construction::RouteKind::Road),
                    ),
                    Action::ProjectTask(statecraft_sim::projects::Task::Budget) => {
                        navigation.open_tab(crate::navigation::Screen::Country, 1);
                        game.change();
                        continue;
                    }
                    Action::ProjectTask(task) => {
                        navigation.open_tab(
                            crate::navigation::Screen::Economy,
                            if task == statecraft_sim::projects::Task::Trade {
                                3
                            } else {
                                1
                            },
                        );
                        game.change();
                        continue;
                    }
                    _ => Action::Panel(crate::navigation::Screen::Economy),
                }
            }
            _ => action,
        };
        match action {
            Action::Project | Action::ProjectTask(_) | Action::ProjectMaterials(_) => {
                unreachable!("project action resolved above")
            }
            Action::MarketMargins(show) => navigation.show_margins = show,
            Action::HoldTrade(hold) => {
                navigation.trade_snapshot = hold.then(|| {
                    let country = game.inspected_country();
                    (
                        country,
                        statecraft_sim::reporting::recent(&game.sim.world, country),
                    )
                });
            }
            Action::HideProject(hidden) => {
                navigation.project_visible = !hidden;
                if !hidden {
                    navigation.close();
                    let owner = game.sim.world.player();
                    if game.ground_country != owner {
                        game.ground_country = owner;
                        game.scene_revision += 1;
                    }
                    if !game.detail {
                        game.detail = true;
                        rig.focus(&game);
                    }
                }
            }
            Action::CountryTab(tab) => {
                let player = game.sim.world.player();
                if game.inspected_country() != player {
                    if let Some(p) = game.sim.world.provinces.iter().find(|p| p.owner == player) {
                        game.selected = p.id;
                    }
                    game.selected_deposit = None;
                    game.province_picked = false;
                    game.change();
                }
                navigation.open_tab(crate::navigation::Screen::Country, tab);
            }
            Action::Markets => navigation.open_tab(crate::navigation::Screen::Economy, 2),
            Action::Panel(screen) => navigation.open(screen),
            Action::Tab(tab) => navigation.tab = tab,
            Action::SelectWeapon(weapon) => navigation.weapon = Some(weapon),
            Action::FocusBattle(province) => navigation.battle = Some(province),
            Action::ToggleWar(attacker, defender) => {
                let war = Some((attacker, defender));
                navigation.expanded_war = if navigation.expanded_war == war {
                    None
                } else {
                    war
                };
            }
            Action::ChartMetric(m) => navigation.chart_metric = m,
            Action::ChartGood(next) => {
                let i = crate::play::chart_good(&navigation).index();
                let n = statecraft_sim::GOOD_COUNT;
                let j = if next { (i + 1) % n } else { (i + n - 1) % n };
                navigation.good = Some(statecraft_sim::Good::ALL[j]);
            }
            Action::BuildCategory(c) => {
                navigation.build_category = c;
                navigation.build_page = 0;
            }
            Action::BuildPage(next) => {
                navigation.build_page = if next {
                    navigation.build_page.saturating_add(1)
                } else {
                    navigation.build_page.saturating_sub(1)
                };
            }
            Action::GdpSort(s) => navigation.gdp_sort = s,
            Action::InventoryView(country) => navigation.inventory_country = country,
            Action::PickGood(good) => navigation.good = Some(good),
            Action::OrderForPlants(plants) => navigation.order_for_plants = plants,
            Action::ChartSeries(code) => {
                let chosen = navigation
                    .chart_series
                    .get_or_insert_with(|| crate::play::default_series(&game.sim.world));
                if let Some(i) = chosen.iter().position(|c| *c == code) {
                    chosen.remove(i);
                } else {
                    chosen.push(code);
                }
            }
            Action::ClearItemSearch => {
                if let Some(search) = search.as_deref_mut() {
                    search.clear = true;
                    search.query.clear();
                }
            }
            Action::OrderAmount(amount) => {
                navigation.order_amount = amount.clamp(1, statecraft_sim::lanes::PURCHASE_MAX)
            }
            Action::Market(good) => {
                navigation.open_tab(crate::navigation::Screen::Economy, 2);
                navigation.good = Some(good);
            }
            Action::DismissCountry => navigation.summary_hidden = true,
            Action::Scene(local) => {
                if !local {
                    navigation.summary_hidden = false;
                } else {
                    if navigation.screen == Some(crate::navigation::Screen::Provinces) {
                        // The province panel stays available without covering the destination.
                        navigation.peek = true;
                    }
                    // Visiting another country changes only the visual ground frame.
                    // Build, trade and military commands still belong to world.player().
                    let visited = game.inspected_country();
                    if game.ground_country != visited {
                        game.ground_country = visited;
                        game.scene_revision += 1;
                    }
                }
                if game.detail != local {
                    game.detail = local;
                    rig.focus(&game);
                } else if local {
                    // The user may click "Go to the ground" while already in Ground.
                    rig.focus_province(&game);
                }
            }
            Action::GroundBuild(tab) => {
                // Construction belongs to the led country, even after foreign inspection.
                let returning = game.ground_country != game.sim.world.player();
                if returning {
                    game.ground_country = game.sim.world.player();
                    game.scene_revision += 1;
                }
                let entering = !game.detail;
                if entering {
                    game.detail = true;
                }
                if returning || entering {
                    rig.focus(&game);
                }
                navigation.catalogue = Some(tab);
                navigation.peek = true;
            }
            Action::MapMode(mode) => {
                style.mode = mode;
                game.selected_deposit = None;
            }
            Action::ResourceFilter(filter) => {
                style.resource_filter = filter;
                game.selected_deposit = None;
            }
            Action::SelectDeposit(index) => {
                if let Some(province) = game.sim.world.deposits.get(index).map(|d| d.province) {
                    game.selected = province;
                    game.selected_deposit = Some(index);
                    game.province_picked = true;
                    navigation.summary_hidden = false;
                }
            }
            Action::WorldOverview => {
                game.detail = false;
                rig.target = Vec3::ZERO;
                rig.distance = 62.;
                rig.yaw = 0.;
                rig.pitch = std::f32::consts::FRAC_PI_2 - 0.001;
            }
            Action::Zoom(direction) => {
                rig.distance = (rig.distance * (1. - f32::from(direction) * 0.15)).clamp(0.3, 100.);
            }
            Action::Activity => navigation.activity = !navigation.activity,
            Action::Tool(tool) => {
                let returning = game.ground_country != game.sim.world.player();
                if returning {
                    game.ground_country = game.sim.world.player();
                    game.scene_revision += 1;
                }
                let entering = !game.detail;
                if entering {
                    game.detail = true;
                }
                if returning || entering {
                    rig.focus(&game);
                }
                navigation.catalogue = None;
                navigation.peek = true;
                construction.pick(tool);
                game.notice = format!("{}: choose a position on the ground.", tool.name());
            }
            Action::ConfirmSite => match construction.confirm(&mut game, &land) {
                Ok(()) => {
                    game.notice = format!(
                        "Commissioned. Paid from the treasury; {}.",
                        construction
                            .selection
                            .and_then(|s| match s {
                                crate::construction::Selection::Facility(id) => construction
                                    .layout
                                    .facility(id)
                                    .map(|f| format!("ready on day {}", f.ready_day)),
                                _ => None,
                            })
                            .unwrap_or_else(|| "capacity retained".into())
                    )
                }
                Err(error) => construction.reason = error,
            },
            Action::RotateSite => {
                construction.rotation = (construction.rotation + 1) % 4;
                let rotation = construction.rotation;
                if let Some(p) = construction.pending.as_mut() {
                    p.rotation = rotation;
                }
                construction.revision += 1;
            }
            Action::MoveSite => {
                if let Err(e) = construction.move_selected(&game.sim.world) {
                    construction.reason = e;
                }
            }
            Action::FinishRoute => {
                if matches!(construction.tool, Some(crate::construction::Tool::Route(_))) {
                    match construction.finish_route(&mut game, &land) {
                        Ok(()) => {}
                        Err(error) => construction.reason = error,
                    }
                }
            }
            Action::CancelRoute => {
                construction.route.clear();
                construction.tool = None;
                construction.reason.clear();
                construction.revision += 1;
            }
            Action::CancelTool => {
                construction.cancel_step();
            }
            Action::ClosePanel => {
                if construction.cancel_step() {
                } else if navigation.catalogue.take().is_none() {
                    navigation.close();
                }
            }
            Action::BackPanel => navigation.back(),
            Action::Peek => navigation.peek = !navigation.peek,
            Action::Catalogue(tab) => {
                navigation.catalogue = Some(tab);
                navigation.peek = true;
            }
            Action::NextProvince(direction) => {
                let provinces: Vec<_> = game
                    .sim
                    .world
                    .provinces
                    .iter()
                    .filter(|p| p.owner == game.inspected_country())
                    .map(|p| p.id)
                    .collect();
                if let Some(index) = provinces.iter().position(|id| *id == game.selected) {
                    game.selected = provinces[(index as isize + direction as isize)
                        .rem_euclid(provinces.len() as isize)
                        as usize];
                    game.selected_deposit = None;
                    game.province_picked = true;
                    rig.focus_province(&game);
                }
            }
            Action::Diagnostics => brand.diagnostics = !brand.diagnostics,
            Action::Menu => {
                brand.open = !brand.open;
                clock.paused = true;
            }
            Action::ResumeMenu => {
                brand.open = false;
                brand.credits = false;
            }
            Action::Credits => brand.credits = !brand.credits,
            Action::Theme => {
                brand.dark = !brand.dark;
                let p = options.save.with_file_name("theme.txt");
                if let Some(parent) = p.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(p, if brand.dark { "dark" } else { "light" });
            }
            Action::Pause => {
                clock.paused = !clock.paused;
                clock.accumulator = 0.0;
            }
            Action::Speed(speed) => {
                clock.speed = speed;
                clock.paused = false;
            }
            Action::Step => {
                clock.paused = true;
                clock.accumulator = 0.0;
                game.sim.step();
            }
            Action::Select(id) => {
                navigation.summary_hidden = false;
                game.selected_deposit = None;
                if (id.0 as usize) < game.sim.world.provinces.len() {
                    game.selected = id;
                    game.province_picked = true;
                }
            }
            Action::MapPick(id) => {
                navigation.summary_hidden = false;
                game.selected_deposit = None;
                if let Some(p) = game.sim.world.provinces.get(id.0 as usize) {
                    let same_country = p.owner == game.inspected_country();
                    game.province_picked = game.detail || same_country;
                    game.selected = id;
                }
            }
            Action::View => {
                if !game.detail {
                    let visited = game.inspected_country();
                    if game.ground_country != visited {
                        game.ground_country = visited;
                        game.scene_revision += 1;
                    }
                }
                game.detail = !game.detail;
                rig.focus(&game);
            }
            Action::Home => rig.focus(&game),
            Action::Focus => {
                if crate::earth::enabled(&game.sim.world) && !game.detail {
                    rig.focus_selected(&game);
                }
            }
            Action::Lead => {
                if pending_lead.is_some() {
                    continue;
                }
                let owner = game.sim.world.provinces[game.selected.0 as usize].owner;
                // Smoke checks visit every nation; real games choose one, once.
                let w = &game.sim.world;
                if !options.smoke && w.nation_chosen && owner != w.player() {
                    game.notice = format!(
                        "You lead {} for this whole game; a nation is chosen once.",
                        w.countries[w.player().0 as usize].name
                    );
                    continue;
                }
                let name = &game.sim.world.countries[owner.0 as usize].name;
                *loading_overlay = Some(
                    commands
                        .spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                left: px(176),
                                right: px(0),
                                top: px(56),
                                bottom: px(0),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.04, 0.04, 0.035, 0.94)),
                            GlobalZIndex(1000),
                        ))
                        .with_children(|p| {
                            p.spawn((
                                Text::new(format!("Loading {name}…")),
                                TextFont {
                                    font_size: FontSize::Px(26.),
                                    ..default()
                                },
                                TextColor(Color::WHITE),
                            ));
                        })
                        .id(),
                );
                *pending_lead = Some((
                    owner.0,
                    Instant::now(),
                    telemetry.as_ref().map_or(0, |t| t.rendered_frames),
                ));
                redraw.write(bevy::window::RequestRedraw);
            }
            Action::LeadReady(owner) => {
                let owner = statecraft_sim::CountryId(owner);
                let _ = if options.smoke {
                    game.sim.world.lead(owner)
                } else {
                    game.sim.world.choose_nation(owner)
                };
                game.selected_deposit = None;
                if game.ground_country != owner {
                    game.ground_country = owner;
                    game.scene_revision += 1;
                    if game.detail {
                        rig.focus(&game);
                    }
                }
                clock.paused = true;
                game.notice = format!(
                    "Leading {}. Same economic rules; no accounts reset.",
                    game.sim.world.countries[owner.0 as usize].name
                );
            }
            Action::Build(build) => {
                let province = game.selected;
                let player = game.sim.world.player();
                match game.sim.command(Command::Build {
                    actor: player,
                    province,
                    build,
                }) {
                    Ok(()) => {
                        game.notice = format!(
                            "{} commissioned in {}. Ready in {} days.",
                            build.name(),
                            game.sim.world.provinces[province.0 as usize].name,
                            build.days_on(game.sim.world.map)
                        )
                    }
                    Err(error) => game.notice = error,
                }
            }
            Action::AutoFreight(enabled) => {
                let actor = game.sim.world.player();
                game.notice = match game.sim.command(Command::SetAutoFreight { actor, enabled }) {
                    Ok(()) => if enabled {
                        "Automatic provincial replenishment enabled."
                    } else {
                        "Manual provincial dispatch selected. Existing cargo still arrives."
                    }
                    .into(),
                    Err(e) => e,
                };
            }
            Action::LocalDispatch(from, to, good, amount) => {
                let actor = game.sim.world.player();
                game.notice = match game.sim.dispatch_local(actor, from, to, good, amount) {
                    Ok(()) => format!(
                        "Dispatched {amount} {}. Arrival is scheduled; stock is reserved.",
                        good.name()
                    ),
                    Err(e) => e,
                };
            }
            Action::LocalLink(link, open) => {
                let actor = game.sim.world.player();
                game.notice = match game
                    .sim
                    .command(Command::SetLocalLink { actor, link, open })
                {
                    Ok(()) => {
                        "Connection updated. Cargo already dispatched keeps its arrival date."
                            .into()
                    }
                    Err(e) => e,
                };
            }
            Action::ExpandLink(link) => {
                let actor = game.sim.world.player();
                let before = game
                    .sim
                    .world
                    .local_freight
                    .as_ref()
                    .and_then(|f| f.links().get(link))
                    .map_or(0, |l| l.capacity);
                game.notice = match game.sim.command(Command::UpgradeLocalLink { actor, link }) {
                    Ok(()) => format!(
                        "Corridor widened: +{} a day.",
                        statecraft_sim::corridors::step(before)
                    ),
                    Err(e) => e,
                };
            }
            Action::NationalSkill(skill, up) => {
                let actor = game.sim.world.player();
                game.notice = match game
                    .sim
                    .command(Command::AllocateSkill { actor, skill, up })
                {
                    Ok(()) => format!(
                        "{} is now level {}.",
                        skill.name(),
                        game.sim.world.countries[actor.0 as usize]
                            .progress
                            .of(skill)
                    ),
                    Err(e) => e,
                };
            }
            Action::Services(which, delta) => {
                let actor = game.sim.world.player();
                let s = game.sim.world.countries[actor.0 as usize].society;
                let mut shares = [s.education, s.healthcare, s.governance];
                let slot = &mut shares[usize::from(which.min(2))];
                *slot = (i32::from(*slot) + i32::from(delta)).clamp(0, 1_000) as u16;
                game.notice = match game.sim.command(Command::SetPublicServices {
                    actor,
                    education: shares[0],
                    healthcare: shares[1],
                    governance: shares[2],
                }) {
                    Ok(()) => format!(
                        "Public services: education {}%, healthcare {}%, governance {}%.",
                        shares[0] / 10,
                        shares[1] / 10,
                        shares[2] / 10
                    ),
                    Err(e) => e,
                };
            }
            Action::Bonds(borrow) => {
                use statecraft_sim::debt;
                let w = &game.sim.world;
                let actor = w.player();
                let step = (debt::national_income(w, actor) / 12).max(100);
                let amount = if borrow {
                    step.min(debt::lendable(w, actor))
                } else {
                    step.min(debt::debt(w, actor))
                        .min(w.countries[actor.0 as usize].treasury)
                };
                let command = if borrow {
                    Command::IssueBonds { actor, amount }
                } else {
                    Command::RepayBonds { actor, amount }
                };
                game.notice = match game.sim.command(command) {
                    Ok(()) => format!(
                        "{} {} in bonds.",
                        if borrow { "Borrowed" } else { "Repaid" },
                        crate::ui::money(amount)
                    ),
                    Err(e) => e,
                };
            }
            Action::Policy(lever, delta) => {
                let actor = game.sim.world.player();
                let p = game.sim.world.countries[actor.0 as usize].policy.clone();
                let step = |v: u16, (lo, hi): (u16, u16)| {
                    (i32::from(v) + i32::from(delta)).clamp(i32::from(lo), i32::from(hi)) as u16
                };
                let mut next = (
                    p.tax,
                    p.spending_days,
                    p.tariff,
                    p.foreign_investment,
                    p.priority,
                );
                match lever {
                    0 => next.0 = step(p.tax, statecraft_sim::policy::TAX_RANGE),
                    1 => next.1 = step(p.spending_days, statecraft_sim::policy::SPENDING_RANGE),
                    2 => next.2 = step(p.tariff, (0, statecraft_sim::policy::TARIFF_MAX)),
                    _ => {
                        let all = statecraft_sim::Industry::ALL;
                        next.4 = match p.priority {
                            None => Some(all[0]),
                            Some(i) => all.get(i.index() + 1).copied(),
                        };
                    }
                }
                game.notice = match game.sim.command(Command::SetPolicy {
                    actor,
                    tax: next.0,
                    spending_days: next.1,
                    tariff: next.2,
                    foreign_investment: next.3,
                    priority: next.4,
                }) {
                    Ok(()) => "Policy updated.".into(),
                    Err(e) => e,
                };
            }
            Action::Diplomacy(target, act) => {
                let actor = game.sim.world.player();
                game.notice = match game.sim.command(Command::Diplomacy {
                    actor,
                    target: statecraft_sim::CountryId(target),
                    act,
                }) {
                    Ok(()) => "Done.".into(),
                    Err(e) => e,
                };
            }
            Action::OpenLane(partner) => {
                let actor = game.sim.world.player();
                game.notice = match game.sim.command(Command::OpenLane {
                    actor,
                    partner: statecraft_sim::CountryId(partner),
                }) {
                    Ok(()) => "Shipping lane opened.".into(),
                    Err(e) => e,
                };
            }
            Action::ExpandLane(route) => {
                let actor = game.sim.world.player();
                game.notice = match game.sim.command(Command::ExpandLane { actor, route }) {
                    Ok(()) => "Lane expanded.".into(),
                    Err(e) => e,
                };
            }
            Action::OrderImport(good, amount) => {
                let actor = game.sim.world.player();
                let province = crate::market_ui::delivery(&game.sim.world, &game);
                let before = game.sim.world.countries[actor.0 as usize].report.imported[good];
                let treasury = game.sim.world.countries[actor.0 as usize].treasury;
                game.notice = match game.sim.command(Command::OrderImport {
                    actor,
                    province,
                    good,
                    amount,
                    stockpile: !navigation.order_for_plants,
                }) {
                    Ok(()) => {
                        let w = &game.sim.world;
                        let now = w.countries[actor.0 as usize].report.imported[good] - before;
                        let owed: u64 = w
                            .import_orders
                            .iter()
                            .filter(|o| {
                                o.actor == actor && o.province == province && o.good == good
                            })
                            .map(|o| u64::from(o.remaining))
                            .sum();
                        format!(
                            "Bought {} {} now for {} · {} on standing order. Foreign works now make it for you; it ships as it is made.",
                            statecraft_sim::calibration::item_count(u64::from(now)),
                            good.name().to_lowercase(),
                            crate::ui::money(treasury - w.countries[actor.0 as usize].treasury),
                            statecraft_sim::calibration::item_count(owed),
                        )
                    }
                    Err(e) => e,
                };
            }
            Action::KeepHome(good, on) => {
                let actor = game.sim.world.player();
                game.notice = match game.sim.command(Command::KeepHome { actor, good, on }) {
                    Ok(()) if on => format!(
                        "{} is kept at home: your firms no longer sell it abroad.",
                        good.name()
                    ),
                    Ok(()) => format!(
                        "Your firms may export {} again.",
                        good.name().to_lowercase()
                    ),
                    Err(e) => e,
                };
            }
            Action::CancelImport(good, province) => {
                let actor = game.sim.world.player();
                game.notice = match game.sim.command(Command::CancelImport {
                    actor,
                    province,
                    good,
                }) {
                    Ok(()) => format!(
                        "Standing order for {} cancelled.",
                        good.name().to_lowercase()
                    ),
                    Err(e) => e,
                };
            }
            Action::Purchase(good, amount) => {
                let actor = game.sim.world.player();
                let province = crate::market_ui::delivery(&game.sim.world, &game);
                let before = game.sim.world.countries[actor.0 as usize].report.imported[good];
                let treasury = game.sim.world.countries[actor.0 as usize].treasury;
                let shipments = game.sim.world.shipments.len();
                let result = game.sim.command(Command::Purchase {
                    actor,
                    province,
                    good,
                    amount,
                    stockpile: !navigation.order_for_plants,
                });
                if let Some(feedback) = order_feedback.as_deref_mut() {
                    feedback.record(
                        &game.sim.world,
                        province,
                        good,
                        amount,
                        before,
                        treasury,
                        shipments,
                        result.as_ref().err().cloned(),
                    );
                }
                game.notice = match result {
                    Ok(()) => format!(
                        "Ordered {} {} for {} · paid {} · cargo is on the way.",
                        statecraft_sim::calibration::item_count(u64::from(
                            game.sim.world.countries[actor.0 as usize].report.imported[good]
                                - before
                        )),
                        good.name().to_lowercase(),
                        game.sim.world.provinces[province.0 as usize].name,
                        crate::ui::money(
                            treasury - game.sim.world.countries[actor.0 as usize].treasury
                        )
                    ),
                    Err(e) => e,
                };
            }
            Action::BuyInputs(terminal) => {
                let province = terminal.province;
                let actor = game.sim.world.player();
                let w = &game.sim.world;
                let p = &w.provinces[province.0 as usize];
                let max =
                    terminal.batches(w.countries[p.owner.0 as usize].society.capacity_permille());
                let stock = w.province_stock(province);
                let wants: Vec<(statecraft_sim::Good, u32)> = terminal
                    .recipe(w.map)
                    .expect("production building")
                    .inputs
                    .iter()
                    .map(|&(g, per)| {
                        let depot = w.plant_freight.depot_index(terminal);
                        let held = depot.map_or(0, |d| w.plant_freight.depots[d].stock[g]);
                        let inbound = w.plant_freight.incoming(terminal, g);
                        let have =
                            u64::from(stock[g] + held + inbound) + w.province_incoming(province, g);
                        let want = (u64::from(per * max) * 5).saturating_sub(have);
                        (
                            g,
                            want.min(u64::from(statecraft_sim::lanes::PURCHASE_MAX)) as u32,
                        )
                    })
                    .filter(|(_, n)| *n > 0)
                    .collect();
                let treasury = w.countries[actor.0 as usize].treasury;
                let mut ordered = Vec::new();
                let mut failed = Vec::new();
                for (good, amount) in wants {
                    match game.sim.command(Command::Purchase {
                        actor,
                        province,
                        good,
                        amount,
                        stockpile: false,
                    }) {
                        Ok(()) => ordered.push(good.name().to_lowercase()),
                        Err(e) => failed.push(format!("{}: {e}", good.name())),
                    }
                }
                let paid = treasury - game.sim.world.countries[actor.0 as usize].treasury;
                game.notice = if ordered.is_empty() {
                    if failed.is_empty() {
                        "This plant already has its inputs.".into()
                    } else {
                        failed.join(" · ")
                    }
                } else {
                    let mut text = format!(
                        "Ordered {} for the plant · paid {} · delivered to market stock.",
                        ordered.join(", "),
                        crate::ui::money(paid)
                    );
                    if !failed.is_empty() {
                        text += &format!(" Not available: {}", failed.join(" · "));
                    }
                    text
                };
            }
            Action::BuyMissing(build) => {
                let actor = game.sim.world.player();
                let province = game.selected;
                let short = crate::market_ui::missing(&game.sim.world, province, build);
                let treasury = game.sim.world.countries[actor.0 as usize].treasury;
                let mut ordered = Vec::new();
                let mut failed = Vec::new();
                for good in statecraft_sim::Good::ALL {
                    let amount = short[good].min(statecraft_sim::lanes::PURCHASE_MAX);
                    if amount == 0 {
                        continue;
                    }
                    match game.sim.command(Command::Purchase {
                        actor,
                        province,
                        good,
                        amount,
                        stockpile: true,
                    }) {
                        Ok(()) => ordered.push(good.name().to_lowercase()),
                        Err(e) => failed.push(format!("{}: {e}", good.name())),
                    }
                }
                let paid = treasury - game.sim.world.countries[actor.0 as usize].treasury;
                game.notice = match (ordered.is_empty(), failed.is_empty()) {
                    (true, true) => format!("{} has everything it needs here.", build.name()),
                    (true, false) => failed.join(" · "),
                    _ => {
                        let mut text = format!(
                            "Ordered {} for {} · paid {} · it lands in your state stockpile.",
                            ordered.join(", "),
                            build.name(),
                            crate::ui::money(paid)
                        );
                        if !failed.is_empty() {
                            text += &format!(" Not available: {}", failed.join(" · "));
                        }
                        text
                    }
                };
            }
            Action::Attack(province) => {
                let actor = game.sim.world.player();
                let province = statecraft_sim::ProvinceId(province);
                game.notice = match game.sim.command(Command::LaunchAttack { actor, province }) {
                    Ok(()) => "Attack orders issued.".into(),
                    Err(e) => e,
                };
            }
            Action::InspectFacility(id) => {
                if let Some(province) = construction.layout.facility(id).map(|f| f.province) {
                    game.selected = province;
                    let entering = !game.detail;
                    game.detail = true;
                    if entering {
                        rig.focus(&game);
                    }
                    navigation.peek = true;
                    construction.selection = Some(crate::construction::Selection::Facility(id));
                }
            }
            Action::UpgradePower(province, kind) => {
                game.notice = match construction.upgrade_power(
                    &mut game,
                    statecraft_sim::ProvinceId(province),
                    kind,
                ) {
                    Ok(()) => "Upgraded: 24 MW more power.".into(),
                    Err(e) => e,
                };
            }
            Action::UpgradeFacility(id) => {
                game.notice = match construction.upgrade(&mut game, id) {
                    Ok(()) => "Upgraded. The new level is open.".into(),
                    Err(e) => e,
                };
            }
            Action::Downgrade(province, build) => {
                let actor = game.sim.world.player();
                let province = statecraft_sim::ProvinceId(province);
                let w = &game.sim.world;
                let steel =
                    build.salvage_on(w.map, w.provinces[province.0 as usize].level_of(build));
                game.notice = match game.sim.command(Command::Demolish {
                    actor,
                    province,
                    build,
                }) {
                    Ok(()) => format!("Downgraded. {steel} steel moved to your stockpile."),
                    Err(e) => e,
                };
            }
            Action::SellSteel(province) => {
                let actor = game.sim.world.player();
                let province = statecraft_sim::ProvinceId(province);
                let good = statecraft_sim::Good::Steel;
                let held = game.sim.world.province_reserve(province)[good];
                let before = game.sim.world.countries[actor.0 as usize].treasury;
                game.notice = match game.sim.command(Command::ReleaseReserve {
                    actor,
                    province,
                    good,
                    amount: held,
                }) {
                    Ok(()) => {
                        let gained = game.sim.world.countries[actor.0 as usize].treasury - before;
                        format!("Steel sold for {}.", crate::ui::money(gained))
                    }
                    Err(e) => e,
                };
            }
            Action::SellSteelAbroad(province, on) => {
                let actor = game.sim.world.player();
                game.notice = match game.sim.command(Command::ExportReserve {
                    actor,
                    province: statecraft_sim::ProvinceId(province),
                    good: statecraft_sim::Good::Steel,
                    on,
                }) {
                    Ok(()) if on => {
                        "Steel on sale abroad. Foreign buyers pay your treasury.".into()
                    }
                    Ok(()) => "Stopped selling steel abroad.".into(),
                    Err(e) => e,
                };
            }
            Action::Strike(province) => {
                navigation.battle = Some(province);
                let actor = game.sim.world.player();
                match game.sim.command(Command::ClickStrike {
                    actor,
                    province: statecraft_sim::ProvinceId(province),
                    weapon: navigation
                        .weapon
                        .unwrap_or(statecraft_sim::Good::InfantryWeapons),
                }) {
                    Ok(()) => game.change(),
                    Err(e) => game.notice = e,
                }
            }
            Action::AutoFight(days, permille) => {
                let actor = game.sim.world.player();
                game.notice = match game.sim.command(Command::SetAutoFight {
                    actor,
                    days,
                    permille,
                }) {
                    Ok(()) if days == 0 => {
                        "Auto-fight off. Your army fights only when you click.".into()
                    }
                    Ok(()) => format!(
                        "Auto-fight set for {days} days at {}% power.",
                        permille / 10
                    ),
                    Err(e) => e,
                };
            }
            Action::Trade => {
                let player = game.sim.world.player();
                let open = !game.sim.world.countries[player.0 as usize].trade_open;
                if let Err(e) = game.sim.command(Command::SetTrade {
                    actor: player,
                    open,
                }) {
                    game.notice = e;
                    game.change();
                    continue;
                }
                game.notice = if open {
                    "Borders open. Enterprises can place trade orders."
                } else {
                    "Borders closed to new trade. Existing contracts still arrive."
                }
                .into();
            }
            Action::Save => {
                // The layout first: see `Layout::save`.
                let sidecar = construction.layout.save(&options.save, &game.sim.world);
                game.notice = match (
                    persistence::save_atomic(&options.save, &game.sim.world),
                    sidecar,
                ) {
                    (Ok(()), Ok(())) => format!("Checkpoint saved · {}", options.save.display()),
                    (Ok(()), Err(e)) => format!("Checkpoint saved, but layout sidecar failed: {e}"),
                    (Err(error), _) => format!("Save failed: {error}"),
                };
            }
            action @ (Action::Load | Action::LoadBackup) => {
                let source = if action == Action::LoadBackup {
                    backup_path(&options.save)
                } else {
                    options.save.clone()
                };
                let result = persistence::load(&source)
                    .map(|world| (world, false))
                    .or_else(|current| {
                        persistence::load(&persistence::previous_path(&source))
                            .map_err(|_| current)
                            .map(|world| (world, true))
                    });
                match result {
                    Ok((world, recovered)) => {
                        game.sim = Simulation::new(world);
                        let layout = crate::construction::Layout::load(&source, &game.sim.world);
                        construction.reset(layout);
                        navigation.trade_snapshot = None;
                        if game.selected.0 as usize >= game.sim.world.provinces.len() {
                            game.selected = ProvinceId(0);
                        }
                        game.ground_country = game.sim.world.player();
                        game.selected_deposit = None;
                        game.scene_revision += 1;
                        if game.detail {
                            rig.focus(&game);
                        }
                        clock.paused = true;
                        clock.accumulator = 0.0;
                        game.notice = if recovered {
                            "Recovered previous checkpoint, simulation paused."
                        } else {
                            "Checkpoint loaded, simulation paused."
                        }
                        .into();
                    }
                    Err(error) => game.notice = format!("Load failed: {error}"),
                }
            }
            Action::NewGame => {
                // The game being replaced is still recoverable from Load backup.
                let backup = backup_path(&options.save);
                if construction.layout.save(&backup, &game.sim.world).is_ok() {
                    let _ = persistence::save_atomic(&backup, &game.sim.world);
                }
                let mut sim = starting_simulation(&options);
                prepare_world(&options, &mut sim);
                let selected = starting_selection(&sim, &options);
                let sidecar =
                    crate::construction::Layout::default().save(&options.save, &sim.world);
                let saved = persistence::save_atomic(&options.save, &sim.world);
                game.sim = sim;
                game.selected = selected;
                game.province_picked = false;
                game.ground_country = game.sim.world.provinces[selected.0 as usize].owner;
                game.selected_deposit = None;
                game.scene_revision += 1;
                navigation.trade_snapshot = None;
                construction.reset(crate::construction::Layout::default());
                if game.detail {
                    rig.focus(&game);
                }
                clock.paused = true;
                clock.accumulator = 0.0;
                brand.open = false;
                brand.credits = false;
                game.notice = match (saved, sidecar) {
                    (Ok(()), Ok(())) => {
                        "New game started. The previous checkpoint is kept as a backup. Press Space to begin.".into()
                    }
                    (Ok(()), Err(e)) => format!("New game started. Layout reset failed: {e}"),
                    (Err(e), _) => format!(
                        "New game started, but it could not be saved: {e}. The old checkpoint will reload next launch."
                    ),
                };
            }
        }
        game.change();
        redraw.write(bevy::window::RequestRedraw);
    }
}

/// Economic days computed off the frame. The live [`Simulation`] moves to a
/// worker with its warm caches; the frame keeps a copy of the same world. When
/// the days finish they replace the copy, unless a command changed the copy in
/// the meantime: then the result is dropped and the days are run again from the
/// changed world. Loading a world continues exactly as the original would, so
/// either way the outcome equals stepping in place.
pub struct PendingDays {
    task: bevy::tasks::Task<Simulation>,
    base: statecraft_sim::World,
    days: u32,
}

#[allow(clippy::too_many_arguments)]
pub fn drive_simulation(
    time: Res<Time<Real>>,
    options: Res<Options>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut game: ResMut<Game>,
    mut clock: ResMut<GameClock>,
    mut telemetry: ResMut<Telemetry>,
    mut pending: Local<Option<PendingDays>>,
) {
    use bevy::tasks::{AsyncComputeTaskPool, block_on, poll_once};
    let elapsed = time.delta_secs_f64();
    telemetry.updates += 1;
    let player = game.sim.world.player();
    // Finish days already under way, even if the game was paused meanwhile.
    let mut finished = 0;
    if let Some(job) = pending.as_mut()
        && let Some(stepped) = block_on(poll_once(&mut job.task))
    {
        let job = pending.take().expect("polled");
        clock.in_flight = 0;
        if game.sim.world == job.base {
            telemetry.last_tick = stepped.timings.total;
            telemetry.max_tick = telemetry.max_tick.max(telemetry.last_tick);
            game.sim = stepped;
            finished = job.days;
        } else if !clock.paused {
            // A command changed the world: run those days again from it.
            clock.accumulator = (clock.accumulator + f64::from(job.days)).min(8.0);
        }
    }
    // Sleeping, minimising and unfocusing never schedule hours of surprise catch-up.
    if clock.paused
        || !window.focused
        || window.physical_width() == 0
        || window.physical_height() == 0
    {
        clock.accumulator = 0.0;
        after_days(&mut game, &mut clock, player, finished);
        return;
    }
    // Time crawls while the player's own battles are being fought.
    let at_the_front = game
        .sim
        .world
        .wars
        .iter()
        .flat_map(|w| w.battles.iter())
        .any(|b| b.attacker == player || b.defender == player);
    let days_per_second = if at_the_front {
        WAR_DAYS_PER_SECOND
    } else {
        BASE_DAYS_PER_SECOND * f64::from(clock.speed)
    };
    clock.accumulator = (clock.accumulator + elapsed.min(0.25) * days_per_second).min(8.0);
    // Scripted checks step on the frame so their sequencing stays exact.
    let background = !(options.smoke
        || options.earth_economy_smoke
        || options.provincial_slice
        || options.capture.is_some());
    if background {
        if pending.is_none() && clock.accumulator >= 1.0 {
            let days = (clock.accumulator.floor() as u32).min(8);
            clock.accumulator -= f64::from(days);
            let base = game.sim.world.clone();
            let shown = game.sim.snapshot();
            let mut sim = std::mem::replace(&mut game.sim, shown);
            let task = AsyncComputeTaskPool::get().spawn(async move {
                for _ in 0..days {
                    sim.step();
                }
                sim
            });
            clock.in_flight = days;
            *pending = Some(PendingDays { task, base, days });
        }
    } else {
        let budget = Instant::now();
        while clock.accumulator >= 1.0
            && finished < 8
            && budget.elapsed() < Duration::from_millis(3)
        {
            game.sim.step();
            clock.accumulator -= 1.0;
            finished += 1;
            telemetry.last_tick = game.sim.timings.total;
            telemetry.max_tick = telemetry.max_tick.max(telemetry.last_tick);
        }
    }
    after_days(&mut game, &mut clock, player, finished);
    if clock.accumulator >= 1.0 {
        clock.slow_frames += 1;
    }
}

/// What follows completed days: redraw, and a game over once the player holds nothing.
fn after_days(
    game: &mut Game,
    clock: &mut GameClock,
    player: statecraft_sim::CountryId,
    days: u32,
) {
    if days == 0 {
        return;
    }
    game.change();
    let world = &game.sim.world;
    if !world.provinces.iter().any(|p| p.owner == player) {
        clock.paused = true;
        let name = world.countries[player.0 as usize].name.clone();
        game.notice = format!("{name} has fallen. Load a save or start a new game.");
    }
}

/// Opt-in native smoke workflow: exercises the same command queue as the UI.
#[allow(clippy::too_many_arguments)]
pub fn smoke_test(
    options: Res<Options>,
    mut telemetry: ResMut<Telemetry>,
    game: Res<Game>,
    mut intents: ResMut<Intents>,
    mut exit: MessageWriter<AppExit>,
    mut commands: Commands,
    camera: Single<&Transform, With<crate::camera::WorldCamera>>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
    mut key_events: MessageWriter<bevy::input::keyboard::KeyboardInput>,
    window: Single<(Entity, &Window), With<PrimaryWindow>>,
    buttons: Query<(Entity, &crate::ui::ClickAction, &crate::ui::Style)>,
    mut focus: ResMut<bevy::input_focus::InputFocus>,
    mut rig: ResMut<crate::camera::Rig>,
    mut last_stage: Local<Option<(u8, bool, bool)>>,
) {
    if !options.smoke || options.provincial_slice || options.earth_economy_smoke {
        return;
    }
    let status = (telemetry.smoke_stage, window.1.focused, game.detail);
    if last_stage.as_ref() != Some(&status) {
        info!(
            stage = status.0,
            focused = status.1,
            ground = status.2,
            day = game.sim.world.day,
            "native smoke progress"
        );
        *last_stage = Some(status);
    }
    redraw.write(bevy::window::RequestRedraw);
    // macOS may suppress GPU work for an occluded/background window. A native
    // render check must warm up and capture a foreground window, not certify a
    // black readback while only its command systems were running.
    if !window.1.focused && telemetry.smoke_captures != 7 {
        return;
    }
    let start = *telemetry.smoke_started.get_or_insert_with(Instant::now);
    if start.elapsed() < Duration::from_secs(4) {
        return;
    }
    assert!(
        telemetry.smoke_captures == 7 || start.elapsed() < Duration::from_secs(180),
        "native smoke check timed out"
    );
    let check_province = if options.earth_smoke { 0 } else { 1 };
    match telemetry.smoke_stage {
        0 => {
            if options.earth_smoke {
                for country in &game.sim.world.countries {
                    let p = game
                        .sim
                        .world
                        .provinces
                        .iter()
                        .find(|p| p.owner == country.id)
                        .expect("every starting nation has territory");
                    intents.0.extend([Action::Select(p.id), Action::Lead]);
                }
                intents
                    .0
                    .extend([Action::Select(ProvinceId(0)), Action::Lead]);
            }
            telemetry.smoke_camera = Some(camera.translation);
            intents.0.extend([
                Action::Select(ProvinceId(check_province as u16)),
                Action::Build(Build::Industry(Industry::Farm)),
                Action::Step,
            ]);
        }
        1 => {
            assert!(
                game.sim.world.provinces[check_province]
                    .construction
                    .is_some()
            );
            let (view_button, _, _) = buttons
                .iter()
                .find(|(_, action, style)| {
                    matches!(action.0, Action::Scene(true)) && **style == crate::ui::Style::Segment
                })
                .expect("view button exists");
            focus.set(view_button, bevy::input_focus::FocusCause::Navigated);
            key_events.write(bevy::input::keyboard::KeyboardInput {
                key_code: KeyCode::Enter,
                logical_key: bevy::input::keyboard::Key::Enter,
                state: bevy::input::ButtonState::Pressed,
                text: None,
                repeat: false,
                window: window.0,
            });
            redraw.write(bevy::window::RequestRedraw);
        }
        2 => {
            // Focused keyboard input queues widget activation. Depending on native
            // event scheduling it can take another update to reach apply_intents.
            // Keep the overall smoke deadline; never certify an unhandled action.
            if !game.detail {
                return;
            }
            assert_ne!(camera.translation, telemetry.smoke_camera.unwrap());
            key_events.write(bevy::input::keyboard::KeyboardInput {
                key_code: KeyCode::Enter,
                logical_key: bevy::input::keyboard::Key::Enter,
                state: bevy::input::ButtonState::Released,
                text: None,
                repeat: false,
                window: window.0,
            });
            focus.clear();
            intents.0.extend([
                Action::Step,
                Action::Step,
                Action::Step,
                Action::Step,
                Action::Save,
            ]);
        }
        3 => {
            assert_eq!(game.sim.world.provinces[check_province].industries[0], 2);
            assert!(options.save.exists());
            if let Some(path) = &options.capture {
                commands
                    .spawn((
                        bevy::render::view::screenshot::Screenshot::primary_window(),
                        CaptureKind(1),
                    ))
                    .observe(verify_native_capture)
                    .observe(bevy::render::view::screenshot::save_to_disk(
                        path.with_extension("settlement.png"),
                    ));
            }
            intents.0.extend([Action::Step, Action::Load]);
        }
        4 => {
            assert_eq!(game.sim.world.day, 5);
            assert!(game.notice.contains("loaded"));
            intents.0.extend([Action::Trade, Action::View]);
        }
        5 => {
            assert!(!game.sim.world.countries[0].trade_open);
            assert!(!game.detail);
        }
        6 => {
            if start.elapsed() < Duration::from_secs(12) {
                return;
            }
            if let Some(path) = &options.capture {
                commands
                    .spawn((
                        bevy::render::view::screenshot::Screenshot::primary_window(),
                        CaptureKind(2),
                    ))
                    .observe(verify_native_capture)
                    .observe(bevy::render::view::screenshot::save_to_disk(path.clone()));
            }
        }
        7 => {
            // Do not switch scenes while the regional capture is still pending.
            if options.capture.is_some() && telemetry.smoke_captures & 2 == 0 {
                return;
            }
            rig.distance = 50.;
            key_events.write(bevy::input::keyboard::KeyboardInput {
                key_code: KeyCode::KeyP,
                logical_key: bevy::input::keyboard::Key::Character("p".into()),
                state: bevy::input::ButtonState::Pressed,
                text: None,
                repeat: false,
                window: window.0,
            });
        }
        8 => {
            rig.unlimited = true;
            telemetry.smoke_render_start = telemetry.rendered_frames;
            key_events.write(bevy::input::keyboard::KeyboardInput {
                key_code: KeyCode::KeyP,
                logical_key: bevy::input::keyboard::Key::Character("p".into()),
                state: bevy::input::ButtonState::Released,
                text: None,
                repeat: false,
                window: window.0,
            });
        }
        9 => {
            if start.elapsed() < Duration::from_secs(18)
                || camera.translation.distance(rig.transform().translation) > 0.05
                || telemetry.rendered_frames <= telemetry.smoke_render_start + 3
                || telemetry.fps <= 0.
            {
                return;
            }
            assert!(
                telemetry.rendered_frames > telemetry.smoke_render_start,
                "renderer frame counter must advance"
            );
            assert_eq!(
                window.1.present_mode,
                bevy::window::PresentMode::AutoNoVsync
            );
            if let Some(path) = &options.capture {
                commands
                    .spawn((
                        bevy::render::view::screenshot::Screenshot::primary_window(),
                        CaptureKind(4),
                    ))
                    .observe(verify_native_capture)
                    .observe(bevy::render::view::screenshot::save_to_disk(
                        path.with_extension("political.png"),
                    ));
            }
        }
        10.. if start.elapsed() < Duration::from_secs(22) => {}
        _ => {
            if options.capture.is_some() && telemetry.smoke_captures < 7 {
                assert!(
                    start.elapsed() < Duration::from_secs(180),
                    "GPU captures timed out"
                );
                return;
            }
            if options.capture.is_some() {
                assert_eq!(
                    telemetry.smoke_captures, 7,
                    "all three native views must be rendered and captured"
                );
            }
            persistence::validate(&game.sim.world).expect("native smoke world validates");
            info!(
                "STATECRAFT_SMOKE_OK day={} checksum={:016x}",
                game.sim.world.day,
                game.sim.world.checksum()
            );
            exit.write(AppExit::Success);
        }
    }
    telemetry.smoke_stage = telemetry.smoke_stage.saturating_add(1);
    if !intents.0.is_empty() {
        redraw.write(bevy::window::RequestRedraw);
    }
}

#[derive(Component)]
struct CaptureKind(u8);
fn verify_native_capture(
    captured: On<bevy::render::view::screenshot::ScreenshotCaptured>,
    mut telemetry: ResMut<Telemetry>,
    kinds: Query<&CaptureKind>,
    options: Res<Options>,
    mut commands: Commands,
) {
    let data = captured
        .image
        .data
        .as_ref()
        .expect("native capture has pixel data");
    let visible = data
        .chunks_exact(4)
        .filter(|p| p[0] > 100 && p[1] > 100 && p[2] > 100)
        .count();
    let kind = kinds.get(captured.entity).expect("capture kind").0;
    if visible > 1_000 {
        telemetry.smoke_captures |= kind;
        return;
    }
    // GPU readbacks can precede presentation after a scene switch or occlusion.
    // Retry a later rendered frame; never certify a blank image as a visual pass.
    if let Some(path) = &options.capture {
        let path = match kind {
            1 => path.with_extension("settlement.png"),
            4 => path.with_extension("political.png"),
            _ => path.clone(),
        };
        commands
            .spawn((
                bevy::render::view::screenshot::Screenshot::primary_window(),
                CaptureKind(kind),
            ))
            .observe(verify_native_capture)
            .observe(bevy::render::view::screenshot::save_to_disk(path));
    }
}

/// Keep first-use shader preparation moving even while the initial world is paused.
/// After warmup the normal reactive camera pacing owns redraws again.
pub fn warm_up_renderer(
    time: Res<Time<Real>>,
    mut frames: Local<u32>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
) {
    *frames = frames.saturating_add(1);
    if time.elapsed_secs() < 6. || *frames < 60 {
        redraw.write(bevy::window::RequestRedraw);
    }
}

/// A still capture of the normal launch view, without scripted economic actions.
pub fn frame_settlement(
    options: Res<Options>,
    game: Res<Game>,
    land: Res<crate::ground::Land>,
    mut rig: ResMut<crate::camera::Rig>,
) {
    if let Some(name) = &options.capture_town {
        let site = game
            .sim
            .world
            .settlements
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(name))
            .expect("known settlement");
        let town = land
            .towns
            .iter()
            .find(|t| t.province == site.province)
            .expect("settlement in ground region");
        rig.target = Vec3::new(town.centre.x, land.height(town.centre), town.centre.y);
        rig.distance = options.capture_view.map_or(1.2, |v| v[2]);
        rig.frame_town = None;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn capture_still(
    review: Res<crate::ui_review::Review>,
    options: Res<Options>,
    surface: Res<crate::scene::CaptureSurface>,
    mut started: Local<Option<Instant>>,
    mut rig: ResMut<crate::camera::Rig>,
    game: Res<Game>,
    land: Res<crate::ground::Land>,
    mut style: ResMut<crate::landscape::MapStyle>,
    mut requested: Local<bool>,
    mut commands: Commands,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
) {
    if review.active() || options.smoke || options.capture.is_none() || *requested {
        return;
    }
    // The finite still workflow owns its framing; interactive play is unchanged.
    *rig = crate::camera::Rig::for_world(&game.sim.world);
    if game.detail {
        rig.focus(&game);
    }
    if options.focus_country.is_some() && !game.detail {
        rig.focus_selected(&game);
    }
    if let Some([x, z, distance]) = options.capture_view {
        rig.target = Vec3::new(x, 0., z);
        rig.distance = distance;
        rig.frame_town = None;
    }
    if let Some(name) = &options.capture_town {
        rig.frame_town = None;
        let site = game
            .sim
            .world
            .settlements
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(name))
            .expect("known capture settlement");
        let town = land
            .towns
            .iter()
            .find(|t| t.province == site.province)
            .expect("capture settlement is in ground region");
        rig.target = Vec3::new(town.centre.x, land.height(town.centre), town.centre.y);
        rig.distance = options.capture_view.map_or(1.2, |v| v[2]);
    }
    style.mode = options.capture_mode;
    redraw.write(bevy::window::RequestRedraw);
    if started.get_or_insert_with(Instant::now).elapsed() < Duration::from_secs(10) {
        return;
    }
    *requested = true;
    commands
        .spawn(bevy::render::view::screenshot::Screenshot::image(
            surface.0.clone().expect("native capture target"),
        ))
        .observe(save_still);
}
fn save_still(
    captured: On<bevy::render::view::screenshot::ScreenshotCaptured>,
    options: Res<Options>,
    surface: Res<crate::scene::CaptureSurface>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let data = captured.image.data.as_ref().expect("still pixel data");
    if data
        .chunks_exact(4)
        .filter(|p| p[0] > 100 && p[1] > 100 && p[2] > 100)
        .count()
        < 1000
    {
        commands
            .spawn(bevy::render::view::screenshot::Screenshot::image(
                surface.0.clone().expect("native capture target"),
            ))
            .observe(save_still);
        return;
    }
    let path = options.capture.as_ref().expect("still output path");
    captured
        .image
        .clone()
        .try_into_dynamic()
        .expect("PNG compatible capture")
        .save(path)
        .expect("write native still");
    info!("STATECRAFT_STILL_OK {}", path.display());
    exit.write(AppExit::Success);
}

/// Scripted frame-time measurement on the real window. Not a sustained-performance claim.
#[derive(Default)]
pub struct MeasureState {
    started: Option<f64>,
    phase: usize,
    phase_started: f64,
    announced: bool,
    background_started: bool,
}
const PHASES: [(&str, f64); 6] = [
    ("world-pan", 8.),
    ("world-zoom", 8.),
    ("regional-hold", 8.),
    ("ground", 12.),
    ("paused", 8.),
    ("background", 8.),
];
#[allow(clippy::too_many_arguments)]
pub fn measure(
    options: Res<Options>,
    time: Res<Time<Real>>,
    frames: Res<crate::performance::RenderedFrames>,
    land: Res<crate::ground::Land>,
    mut rig: ResMut<crate::camera::Rig>,
    mut game: ResMut<Game>,
    mut clock: ResMut<GameClock>,
    mut state: Local<MeasureState>,
    mut exit: MessageWriter<AppExit>,
    meshes: Query<&ViewVisibility, With<Mesh3d>>,
    window: Single<&Window, With<PrimaryWindow>>,
) {
    if !options.measure {
        return;
    }
    let now = time.elapsed_secs_f64();
    rig.unlimited = false;
    if !window.focused && state.phase < 5 {
        clock.paused = true;
        if state.phase_started > 0. {
            eprintln!("STATECRAFT_MEASURE_ABORT unexpected focus loss");
            exit.write(AppExit::error());
        }
        return;
    }
    let start = *state.started.get_or_insert(now + 8.);
    if now < start {
        clock.paused = true;
        return;
    }
    if state.phase_started == 0. {
        state.phase_started = now;
        frames.take_samples();
    }
    let phase = state.phase;
    let (name, length) = PHASES[phase];
    clock.paused = phase >= 4;
    clock.speed = 1;
    if phase == 5 && !state.background_started {
        if window.focused {
            if !state.announced {
                println!("STATECRAFT_MEASURE_AWAIT_BACKGROUND");
                state.announced = true;
            }
            frames.take_samples();
            return;
        }
        state.background_started = true;
        state.phase_started = now;
        state.announced = false;
        frames.take_samples();
    }
    if !state.announced {
        println!(
            "STATECRAFT_MEASURE_START {}",
            serde_json::json!({ "phase": name, "day": game.sim.world.day, "wall_s": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("system time").as_secs_f64() })
        );
        state.announced = true;
    }
    let elapsed = now - state.phase_started;
    let progress = (elapsed / length).clamp(0., 1.) as f32;
    match phase {
        0 => {
            game.detail = false;
            rig.target = Vec3::new(-45. + 90. * progress, 0., -3.25);
            rig.distance = 35.5;
            rig.pitch = std::f32::consts::FRAC_PI_2 - 0.001;
            rig.yaw = 0.;
        }
        1 => {
            rig.distance = (35.5_f32.ln() + (1.2_f32.ln() - 35.5_f32.ln()) * progress).exp();
            rig.target = Vec3::new(9.8, 0., 1.5);
        }
        2 => {
            rig.distance = 6.;
            rig.target = Vec3::new(9.8, 0., 1.5);
        }
        3 => {
            if !game.detail {
                game.detail = true;
                rig.focus(&game);
            }
            if let Some(town) = land
                .towns
                .iter()
                .find(|t| t.capital && t.owner == game.ground_country)
            {
                rig.target = Vec3::new(town.centre.x, land.height(town.centre), town.centre.y);
                rig.distance = 3.2;
            }
            rig.yaw = std::f32::consts::FRAC_PI_4 + progress * 0.6;
        }
        _ => {}
    }
    rig.shown = rig.distance;
    if elapsed < length {
        return;
    }
    let samples = frames.take_samples();
    assert!(
        phase >= 4 || samples.len() > 3,
        "active measurement requires rendered window frames"
    );
    let mut intervals: Vec<f64> = samples
        .windows(2)
        .map(|p| p[1].duration_since(p[0]).as_secs_f64() * 1000.)
        .collect();
    intervals.sort_by(f64::total_cmp);
    let percentile = |p: usize| {
        intervals
            .get(intervals.len().saturating_sub(1) * p / 100)
            .copied()
    };
    println!(
        "STATECRAFT_MEASURE {}",
        serde_json::json!({
            "phase": name, "profile": if cfg!(debug_assertions) { "debug" } else { "release" },
            "frames": samples.len(), "elapsed_s": elapsed, "fps": samples.len() as f64 / elapsed,
            "p50_ms": percentile(50), "p95_ms": percentile(95), "p99_ms": percentile(99),
            "max_ms": intervals.last(), "over_33ms": intervals.iter().filter(|v| **v > 33.333).count(),
            "over_50ms": intervals.iter().filter(|v| **v > 50.).count(),
            "over_100ms": intervals.iter().filter(|v| **v > 100.).count(),
            "physical_size": [window.physical_width(), window.physical_height()],
            "scale_factor": window.scale_factor(), "cap_fps": if phase < 4 { 60 } else { 1 },
            "mesh_entities": meshes.iter().count(), "visible": meshes.iter().filter(|v| v.get()).count(),
            "day": game.sim.world.day,
        })
    );
    state.phase += 1;
    state.phase_started = now;
    state.announced = false;
    if state.phase == PHASES.len() {
        exit.write(AppExit::Success);
    }
}

/// Native vertical-slice acceptance runs through the same intents as panel buttons.
#[allow(clippy::too_many_arguments)]
pub fn provincial_smoke(
    options: Res<Options>,
    game: Res<Game>,
    mut intents: ResMut<Intents>,
    mut stage: Local<u8>,
    mut started: Local<Option<Instant>>,
    mut snapshot: Local<Option<statecraft_sim::World>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
) {
    if !options.smoke || !options.provincial_slice {
        return;
    }
    redraw.write(bevy::window::RequestRedraw);
    let start = *started.get_or_insert_with(Instant::now);
    if start.elapsed() < Duration::from_secs(8) {
        return;
    }
    use statecraft_sim::{Good, persistence};
    match *stage {
        0 => intents.0.extend([
            Action::Select(ProvinceId(1)),
            Action::Build(Build::Industry(Industry::SteelWorks)),
            Action::Select(ProvinceId(0)),
            Action::Build(Build::Industry(Industry::ToolWorks)),
            Action::Step,
            Action::Step,
            Action::Step,
            Action::Step,
            Action::Step,
        ]),
        1 => {
            assert_eq!(game.sim.world.day, 5);
            assert_eq!(
                game.sim.world.provinces[0].last_batches[Industry::ToolWorks.index()],
                0
            );
            intents.0.extend([
                Action::LocalDispatch(ProvinceId(1), ProvinceId(0), Good::Steel, 2),
                Action::Step,
                Action::Save,
            ]);
        }
        2 => {
            assert_eq!(
                game.sim.world.provinces[0].last_batches[Industry::ToolWorks.index()],
                0
            );
            assert_eq!(
                game.sim.world.local_freight.as_ref().unwrap().cargo().len(),
                1
            );
            *snapshot = Some(game.sim.world.clone());
            intents.0.extend([Action::Step, Action::Load]);
        }
        3 => {
            assert_eq!(&game.sim.world, snapshot.as_ref().unwrap());
            intents
                .0
                .extend([Action::LocalLink(0, false), Action::Step]);
        }
        4 => {
            assert_eq!(
                game.sim.world.provinces[0].last_batches[Industry::ToolWorks.index()],
                1
            );
            intents.0.push(Action::Step);
        }
        5 => {
            assert_eq!(
                game.sim.world.provinces[0].last_batches[Industry::ToolWorks.index()],
                0
            );
            intents.0.extend([
                Action::LocalLink(0, true),
                Action::ExpandLink(0),
                Action::LocalDispatch(ProvinceId(1), ProvinceId(0), Good::Steel, 4),
                Action::Step,
                Action::Step,
            ]);
        }
        6 => {
            assert_eq!(
                game.sim.world.local_freight.as_ref().unwrap().links()[0].capacity,
                4
            );
            assert_eq!(
                game.sim.world.provinces[0].last_batches[Industry::ToolWorks.index()],
                2
            );
            persistence::validate(&game.sim.world).expect("native local checkpoint");
            intents.0.extend([
                Action::Panel(crate::navigation::Screen::Economy),
                Action::Tab(5),
                Action::Save,
            ]);
        }
        _ => {
            if start.elapsed() < Duration::from_secs(14) {
                return;
            }
            if options.capture.is_some() {
                if *stage == 7 {
                    *stage = 8;
                    commands
                        .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
                        .observe(finish_provincial_capture);
                }
                return;
            }
            info!(
                "STATECRAFT_PROVINCIAL_SMOKE_OK day={} checksum={:016x}",
                game.sim.world.day,
                game.sim.world.checksum()
            );
            exit.write(AppExit::Success);
        }
    }
    *stage += 1;
}

fn finish_provincial_capture(
    captured: On<bevy::render::view::screenshot::ScreenshotCaptured>,
    options: Res<Options>,
    game: Res<Game>,
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
    mut exit: MessageWriter<AppExit>,
) {
    let data = captured.image.data.as_ref().expect("native slice pixels");
    if data
        .chunks_exact(4)
        .filter(|p| p[0] > 100 && p[1] > 100 && p[2] > 100)
        .count()
        <= 1000
    {
        assert!(
            time.elapsed_secs() < 180.,
            "native slice capture timed out without a visible frame"
        );
        redraw.write(bevy::window::RequestRedraw);
        commands
            .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
            .observe(finish_provincial_capture);
        return;
    }
    captured
        .image
        .clone()
        .try_into_dynamic()
        .expect("PNG capture")
        .save(options.capture.as_ref().expect("capture path"))
        .expect("write slice capture");
    info!(
        "STATECRAFT_PROVINCIAL_SMOKE_OK day={} checksum={:016x}",
        game.sim.world.day,
        game.sim.world.checksum()
    );
    exit.write(AppExit::Success);
}

#[cfg(test)]
mod panel_acceptance {
    use super::*;
    use crate::{
        camera::Rig,
        navigation::{Navigation, Screen},
    };
    #[test]
    fn stray_o_does_not_queue_a_trade_policy_change() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<crate::branding::BrandState>()
            .init_resource::<Intents>()
            .init_resource::<bevy::input_focus::InputFocus>()
            .add_systems(Update, keyboard);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyO);
        app.update();
        assert!(app.world().resource::<Intents>().0.is_empty());
    }

    #[test]
    fn every_panel_preserves_scene_camera_and_province_in_both_views() {
        let options = Options {
            peak_test: false,
            provincial_slice: false,
            save: PathBuf::from("/tmp/statecraft-panel-test/checkpoint.json"),
            smoke: true,
            earth_smoke: false,
            earth_economy_smoke: false,
            capture: None,
            capture_size: [1440, 900],
            focus_country: None,
            capture_mode: 2,
            light_theme: false,
            capture_menu: false,
            capture_panel: false,
            capture_screen: None,
            world_view: false,
            capture_view: None,
            capture_town: None,
            lead: None,
            measure: false,
        };
        let game = Game::open(&options);
        let land = crate::ground::Land::from_world(&game.sim.world);
        let mut app = App::new();
        app.insert_resource(land)
            .insert_resource(game)
            .insert_resource(options)
            .init_resource::<crate::landscape::MapStyle>()
            .init_resource::<Rig>()
            .init_resource::<Navigation>()
            .init_resource::<Intents>()
            .init_resource::<GameClock>()
            .init_resource::<crate::construction::Construction>()
            .init_resource::<crate::branding::BrandState>()
            .add_message::<bevy::window::RequestRedraw>()
            .add_systems(Update, apply_intents);
        let entity = app
            .world_mut()
            .spawn((crate::camera::WorldCamera, Transform::from_xyz(11., 8., 4.)))
            .id();
        for detail in [true, false] {
            app.world_mut().resource_mut::<Game>().detail = detail;
            for screen in Screen::ALL {
                let before = app.world().resource::<Rig>().transform();
                let selected = app.world().resource::<Game>().selected;
                let transform = *app.world().get::<Transform>(entity).unwrap();
                for action in [
                    Action::Panel(screen),
                    Action::Peek,
                    Action::Peek,
                    Action::Panel(Screen::Country),
                    Action::BackPanel,
                    Action::ClosePanel,
                    Action::DismissCountry,
                    Action::MarketMargins(true),
                    Action::MarketMargins(false),
                ] {
                    app.world_mut().resource_mut::<Intents>().0.push(action);
                    app.update();
                    assert_eq!(app.world().resource::<Rig>().transform(), before);
                    assert_eq!(app.world().resource::<Game>().selected, selected);
                    assert_eq!(app.world().resource::<Game>().detail, detail);
                    assert_eq!(*app.world().get::<Transform>(entity).unwrap(), transform);
                    if matches!(action, Action::DismissCountry) {
                        assert!(app.world().resource::<Navigation>().summary_hidden);
                    }
                }
            }
        }
        let selected = app.world().resource::<Game>().selected;
        app.world_mut()
            .resource_mut::<Intents>()
            .0
            .push(Action::Select(selected));
        app.update();
        assert!(!app.world().resource::<Navigation>().summary_hidden);
        let world_before = app.world().resource::<Game>().sim.world.clone();
        let camera_before = *app.world().get::<Transform>(entity).unwrap();
        let rig_before = app.world().resource::<Rig>().transform();
        for action in [
            Action::Select(ProvinceId(2)),
            Action::Panel(Screen::Country),
            Action::Panel(Screen::Provinces),
            Action::Panel(Screen::Economy),
            Action::Tab(5),
        ] {
            app.world_mut().resource_mut::<Intents>().0.push(action);
            app.update();
            assert_eq!(
                app.world().resource::<Game>().inspected_country(),
                statecraft_sim::CountryId(1)
            );
            assert_eq!(app.world().resource::<Game>().sim.world, world_before);
            assert_eq!(
                *app.world().get::<Transform>(entity).unwrap(),
                camera_before
            );
            assert_eq!(app.world().resource::<Rig>().transform(), rig_before);
        }
        app.world_mut()
            .resource_mut::<Intents>()
            .0
            .push(Action::NextProvince(1));
        app.update();
        assert_eq!(app.world().resource::<Game>().selected, ProvinceId(3));
        assert_eq!(app.world().resource::<Game>().sim.world, world_before);

        // "Go to the ground" on a foreign inspector visits that nation,
        // without silently transferring control or spending any resources.
        let foreign = app.world().resource::<Game>().inspected_country();
        let led = app.world().resource::<Game>().sim.world.player();
        assert_ne!(foreign, led);
        app.world_mut()
            .resource_mut::<Intents>()
            .0
            .push(Action::Scene(true));
        app.update();
        let visit = app.world().resource::<Game>();
        assert!(visit.detail);
        assert_eq!(visit.ground_country, foreign);
        assert_eq!(visit.sim.world.player(), led);
        assert_eq!(visit.sim.world, world_before);
        app.world_mut()
            .resource_mut::<Intents>()
            .0
            .push(Action::Scene(false));
        app.update();
        let back = app.world().resource::<Game>();
        assert!(!back.detail);
        assert_eq!(back.ground_country, foreign);
        assert_eq!(back.sim.world.player(), led);
        assert_eq!(back.sim.world, world_before);

        // The explicit home controls return to the player's dashboard without
        // moving the camera, changing authority or touching economic state.
        let before_home = app.world().resource::<Rig>().transform();
        app.world_mut()
            .resource_mut::<Intents>()
            .0
            .push(Action::CountryTab(0));
        app.update();
        assert_eq!(app.world().resource::<Game>().inspected_country(), led);
        assert_eq!(app.world().resource::<Game>().sim.world, world_before);
        assert_eq!(app.world().resource::<Rig>().transform(), before_home);
        assert_eq!(
            app.world().resource::<Navigation>().page(),
            Some(crate::navigation::Page {
                screen: Screen::Country,
                tab: 0
            })
        );
        assert!(!app.world().resource::<Navigation>().project_visible);

        // Project deep links always return to the led Zanzibar site, even after
        // inspecting abroad. Opening placement must not spend or install anything.
        let earth = statecraft_sim::earth_world();
        let project = statecraft_sim::projects::zanzibar(&earth).unwrap();
        let foreign = earth
            .provinces
            .iter()
            .find(|p| p.owner != earth.player())
            .unwrap()
            .id;
        {
            let mut g = app.world_mut().resource_mut::<Game>();
            g.sim = Simulation::new(earth.clone());
            g.selected = foreign;
            g.ground_country = earth.player();
            g.detail = true;
        }
        for action in [
            Action::Project,
            Action::ProjectTask(statecraft_sim::projects::Task::Build(Build::Port)),
        ] {
            app.world_mut().resource_mut::<Intents>().0.push(action);
            app.update();
            let g = app.world().resource::<Game>();
            assert_eq!(g.selected, project.province);
            assert_eq!(g.sim.world, earth);
        }
        assert_eq!(
            app.world()
                .resource::<crate::construction::Construction>()
                .tool,
            Some(crate::construction::Tool::Facility(Build::Port))
        );
        app.world_mut()
            .resource_mut::<Intents>()
            .0
            .push(Action::HoldTrade(true));
        app.update();
        let snapshot = app.world().resource::<Navigation>().trade_snapshot.clone();
        assert!(snapshot.is_some());
        assert_eq!(app.world().resource::<Game>().sim.world, earth);
        let mut control = Simulation::new(earth);
        control.step();
        app.world_mut()
            .resource_mut::<Intents>()
            .0
            .push(Action::Step);
        app.update();
        assert_eq!(app.world().resource::<Game>().sim.world, control.world);
        assert_eq!(
            app.world().resource::<Navigation>().trade_snapshot,
            snapshot
        );
        app.world_mut()
            .resource_mut::<Intents>()
            .0
            .push(Action::HoldTrade(false));
        app.update();
        assert!(
            app.world()
                .resource::<Navigation>()
                .trade_snapshot
                .is_none()
        );
    }

    #[test]
    fn new_game_discards_progress_and_replaces_the_checkpoint() {
        let dir = std::env::temp_dir().join(format!("statecraft-new-game-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let save = dir.join("checkpoint.json");
        let options = Options {
            peak_test: false,
            provincial_slice: false,
            save: save.clone(),
            smoke: true,
            earth_smoke: false,
            earth_economy_smoke: false,
            capture: None,
            capture_size: [1440, 900],
            focus_country: None,
            capture_mode: 2,
            light_theme: false,
            capture_menu: false,
            capture_panel: false,
            capture_screen: None,
            world_view: false,
            capture_view: None,
            capture_town: None,
            lead: None,
            measure: false,
        };
        let mut game = Game::open(&options);
        game.sim.step();
        persistence::save_atomic(&save, &game.sim.world).expect("old checkpoint");
        let old = game.sim.world.clone();
        let land = crate::ground::Land::from_world(&game.sim.world);
        let mut app = App::new();
        app.insert_resource(land)
            .insert_resource(game)
            .insert_resource(options)
            .init_resource::<crate::landscape::MapStyle>()
            .init_resource::<Rig>()
            .init_resource::<Navigation>()
            .init_resource::<Intents>()
            .init_resource::<GameClock>()
            .init_resource::<crate::construction::Construction>()
            .init_resource::<crate::branding::BrandState>()
            .add_message::<bevy::window::RequestRedraw>()
            .add_systems(Update, apply_intents);
        app.world_mut()
            .spawn((crate::camera::WorldCamera, Transform::default()));
        {
            let mut brand = app
                .world_mut()
                .resource_mut::<crate::branding::BrandState>();
            brand.open = true;
            brand.credits = true;
        }
        {
            let mut clock = app.world_mut().resource_mut::<GameClock>();
            clock.paused = false;
            clock.accumulator = 0.5;
        }
        app.world_mut()
            .resource_mut::<Intents>()
            .0
            .push(Action::NewGame);
        app.update();

        let game = app.world().resource::<Game>();
        assert_ne!(game.sim.world, old);
        assert_eq!(game.sim.world.day, 0);
        assert!(game.notice.contains("New game started"));
        assert_eq!(
            persistence::load(&save).expect("new checkpoint"),
            game.sim.world
        );
        let clock = app.world().resource::<GameClock>();
        assert!(clock.paused);
        assert_eq!(clock.accumulator, 0.0);
        let brand = app.world().resource::<crate::branding::BrandState>();
        assert!(!brand.open);
        assert!(!brand.credits);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
