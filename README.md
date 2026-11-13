<p align="center">
  <img src="assets/branding/statecraft-dark.png" alt="StateCraft" width="140">
</p>

<h1 align="center">StateCraft</h1>

<p align="center">
  A grand strategy game about running a country's economy, on the real map of Earth.<br>
  Native, offline, built in Rust and Bevy for Apple Silicon Macs.
</p>

---

## What it is

Lead one of **34 fictional nations** across **1,418 real provinces**. Build mines,
farms, plants and ports; move goods by road, rail and sea; trade with the world;
borrow, invest, educate your people and go to war. Every country, the player's
included, runs on the same rules.

The economy is a real simulation, not a set of modifiers:

| System | What happens |
| --- | --- |
| **Production** | 112 goods, from wheat and iron ore to semiconductors and fighter jets, made by plants that need workers, power, inputs and upkeep. |
| **Freight** | Goods physically move between provinces over links with daily capacity, and between countries over sea lanes. |
| **Markets** | Prices move with supply and demand between a floor and a ceiling; firms invest where they expect profit. |
| **Households** | People earn wages, keep savings, buy food and necessities, then spend on goods and services as they grow richer. |
| **Money and credit** | A central bank issues money as the economy grows. Governments sell bonds at home and abroad; firms and households borrow. Defaults have consequences. |
| **Population** | Births and deaths follow health; hunger kills. Education and universities raise skills and unlock frontier industry. |
| **War** | Armies need equipment and supplies, fight province by province, and can force a surrender. |

Money and goods are conserved: nothing appears from nowhere, and every
transfer has a real counterparty. Runs are deterministic, so a save continues
exactly the same way every time.

> **Status:** the simulation is deep and well tested. The look is not there yet:
> a full visual overhaul toward a realistic style is next. See
> [the handoff](docs/handoff.md) and [the Ground view plan](docs/ground-visual-plan.md).

## Run it

You need [Rust](https://rustup.rs/) and the Xcode Command Line Tools
(`xcode-select --install`). The repository pins Rust 1.97.1 and Bevy 0.20.1.
The first build downloads crates and takes a few minutes.

```sh
cargo run --locked
```

Or build a double-clickable app:

```sh
./scripts/bundle-macos.sh --debug   # quick build → dist/StateCraft.app
./scripts/bundle-macos.sh           # release build
open dist/StateCraft.app
```

The built app needs no network, account or external files. Choose
**Enter world**, then press **Space** to start time.

## Controls

| Key | Action |
| --- | --- |
| Click / Tab | Select a province / next province |
| Drag, WASD or arrows | Pan (Shift for faster) |
| Wheel, pinch | Zoom |
| Q / E, middle drag | Orbit and tilt |
| G | Switch Ground and World view |
| Home / A | Frame your country |
| B / J | Lead / focus the selected nation |
| Space / `.` | Pause or resume / advance one day |
| 1 / 2 / 3 | Speed 1× / 4× / 12× |
| F / M / C / L / T | Place a farm, mine, food plant, steel works, tool works |
| R / Enter | Rotate placement / finish a route |
| P | Cycle map presentation |
| Alt+1–9 | Open management panels |
| Escape / H | Close a tool or panel / peek at the map |
| F5 / F9 | Save / load |
| F1 / F8 / F3 | Menu / light or dark theme / diagnostics |

Saves live in `~/Library/Application Support/StateCraft/`. Use
`--save-dir /tmp/somewhere` to keep experiments separate.

## Develop

```sh
./scripts/check.sh    # formatting, all tests, strict Clippy
cargo test -p statecraft_sim --locked                       # simulation only, no window
cargo run --locked -- --smoke --save-dir /tmp/sc-smoke       # native smoke test
cargo run -p statecraft_sim --release --bin statecraft-headless -- --days 3650 --runs 5
```

The project is two crates:

- **`crates/statecraft_sim`**: the whole simulation. Pure Rust, no Bevy,
  integer quantities, deterministic.
- **`crates/statecraft`**: the Bevy app: rendering, camera, interface and input.

Read [`AGENTS.md`](AGENTS.md) before changing anything. It holds the rules
every change must follow.

## Documentation

| Doc | About |
| --- | --- |
| [Handoff](docs/handoff.md) | Where the project stands and what to read first |
| [Architecture](docs/architecture.md) | Every simulation rule, with measured results |
| [Ground view plan](docs/ground-visual-plan.md) | The visual overhaul: target, problems, plan |
| [Economics review](docs/economics-review-2026-11-12.md) | How the economy was audited and fixed |
| [State-machine audit](docs/state-machine-audit-2026-11-12.md) | Ranked risks in war, construction and saving |
| [World rendering](docs/world-rendering.md) | How terrain, water and towns are drawn |
| [Geographic data](docs/geographical-data.md) | Map sources, accuracy and limits |
| [Overhaul workspace](docs/overhaul/README.md) | Where overhaul briefs, decisions and assets live |
| [Archive](docs/archive/README.md) | Finished milestones, old logs and superseded plans |

## Credits and licences

Geographic data and processed map assets carry their
[attributions and licences](assets/world/ATTRIBUTION.md). 3D models are from
[Kenney](https://kenney.nl) (CC0), with provenance in `assets/kenney*`. The
Work Sans font is under the [OFL](assets/fonts/worksans-OFL.txt). The logo and
app icon provenance is in `assets/branding/provenance.json`.
