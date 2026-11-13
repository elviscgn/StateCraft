# StateCraft visual and UI overhaul: start here

You are taking on a large overhaul of StateCraft's look and interface. The
simulation underneath is deep, deterministic and well tested; the presentation
is not. Make the game look and feel like the best shipped strategy and
management games, in steps the owner can see and approve.

## Read first, in this order

1. `AGENTS.md`: rules every change follows. The simulation crate
   (`crates/statecraft_sim`) stays untouched by this work.
2. `docs/handoff.md`: where the project stands, known limits, how to check
   and capture.
3. `docs/ground-visual-plan.md`: what is wrong with the look and the plan.
4. `docs/overhaul/README.md`, `decisions.md` and `sources.md`: where things
   live, what is already decided, and where to get assets.
5. Reference images in `docs/overhaul/references/` (local, not in git; ask
   the owner if missing):
   - `target-board.jpg`, `target-best/`: the 3D look to reach.
   - `ui-board.jpg`, `ui-best/`: the interface to reach (30 screens).
   - `by-subject/`: more per subject, including `ui-all-games.jpg`.
   - `current-game/`: StateCraft today, the "before".
   - `asset-scouting/`: free models already found, with links.

   The boards are small overviews (about 500 px per image). Study the
   full-size files: `target-best/`, `ui-best/` and `current-game/` are
   1920×1080, and every image on the subject boards is full size in
   `artifacts/local/visual-references/steam/`, named by game. Open UI screens
   at full size before copying a layout, colour or type size from them.
6. `docs/overhaul/baseline.md`: the "before" frame-time numbers.

## The target

- **World and Ground:** realistic, like Workers & Resources: Soviet Republic,
  Victoria 3, Transport Fever 2, Cities: Skylines II and Anno 1800. Real
  terrain relief and materials, dense cities of many small realistic
  buildings, industry with pipes, stacks and smoke, warm sun, real shadows and
  haze. Not cartoon or toy-like.
- **Interface:** like Victoria 3 first (owner's favourite), with the best of
  Europa Universalis V, Frostpunk 2 and Dune: Spice Wars. Dark translucent
  panels over a visible map, restrained gold or brass accents, serif headings
  over a clean sans for data, illustrated panel headers, dense but readable
  tables and charts, consistent icons, tooltips that explain numbers.
- No generated (AI) images in the game. Any free asset may be used (private,
  personal project); record provenance as you add it.

## How to work

Work in steps. After each step, capture the same views as
`docs/overhaul/references/current-game/` (commands in `docs/handoff.md`),
put before and after side by side in `artifacts/local/overhaul-captures/`,
measure frame time against `baseline.md`, and stop for the owner's approval
before the next step. A bad direction should cost an hour, not a week.

Suggested order (each its own brief in this folder):

1. **Lighting and terrain** (`01-lighting-and-terrain.md`): turn on proper
   tonemapping, ambient occlusion, fog, shadows and colour grading; realistic
   ground textures. Biggest gain, no new models.
2. **Interface foundation:** a design system (colours, type, panel frames,
   spacing, icons) and the top bar, side navigation and one full panel
   (Country or Budget) rebuilt to the Victoria 3 standard. Then roll it out.
3. **One realistic town district:** source buildings (Megascans, Sketchfab,
   Fab), convert to glTF, place them as a density field (towers at the centre,
   houses at the edge). Judge it before scaling.
4. **Industry and infrastructure:** factories, mines, power, ports, rail.
5. **Scale up:** every country, instancing and LODs so frame time holds.
6. **Life:** traffic, ships, smoke, lit windows.

Write the brief for each later step yourself when you reach it, in this
folder, named `NN-topic.md`, and add decisions to `decisions.md`.

## Rules that matter most

- Keep `cargo fmt --all --check`, `cargo clippy --workspace --all-targets
  --locked -- -D warnings` and `cargo test --workspace --locked` passing.
  Use `cargo +1.97.1`, `-j 2`, no `--release` unless asked, one heavy job at
  a time (the owner's machine is an M1 with 16 GB).
- Do not run full test suites while the owner has the game open.
- Name branches `overhaul/<what-it-does>`. Commit in small steps.
- Large binaries go under `assets/overhaul/` or `source-art/` (Git LFS).
- Never claim frame rate or smoothness beyond what was measured.
- Ask the owner to sign in for Fab or Sketchfab downloads; never create
  accounts.
