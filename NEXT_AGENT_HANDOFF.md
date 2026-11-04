# StateCraft UI — continuation handoff

Prepared 4 November 2026 at the owner's request to hand this work to another AI.
**The UI goal is unfinished. Do not claim construction or the full UI is done.**

## Read first

1. The owner's original `HANDOFF.md` in `design-reference/` of the transfer archive.
   In this workspace it is also `/tmp/statecraft-handoff/HANDOFF.md`.
2. Original dark screenshots in `design-reference/reference/screenshots/`.
3. Project `AGENTS.md`, `docs/architecture.md`, and `docs/industrialise-audit.md`.
4. This continuation note and the current native captures.

The original attachment is still available at:
`/Users/enzi/.t3/userdata/attachments/c4f0fda1-076b-4b27-8dab-4dcd0cc2bf8e-9e87214a-3c55-453c-a80c-290e80e04c62-zip.zip`.
It is extracted to `/tmp/statecraft-handoff`. The React source is extracted to
`/tmp/statecraft-prototype/statecraft-ui`. It is a visual/interaction reference,
**not the implementation**. Do not port React or restart the design.

## Owner's intent and corrections

- Continue until the native Rust + Bevy UI actually resembles the supplied design.
  The owner repeatedly rejected the earlier sparse scene and oversized placeholder UI.
  Do not respond with promises of progress while stopping at another crude shell.
- Ground first. Panels overlay the current scene. Opening/closing/peeking/back navigation
  must preserve camera transform, zoom, view and active province exactly.
- Ground and World are explicit, clearly labelled scene choices. The world must be a
  full-scene map, not a tilted bright texture floating in empty space.
- Freeform construction, no fixed lots. Routes are drawn point by point.
- One identity: the player's country. No avatar, character level or title.
- Names, currency, balances, population and management data must come from the sim.
  Prototype numbers are mock; do not copy them to make the UI look populated.
- Keep the current simulation/campaign intact. Do not rename an unrelated country
  to Zanzibar. The Earth catalog already contains Zanzibar (currently one province
  comprising both source island polygons). Its eventual full playable-country/province,
  capital, currency and progression work remains distinct future scope.
- Country selection should eventually allow Zanzibar or any nation. Existing `lead`
  changes player control without resetting accounts. Do not introduce free AI income.
- Work Sans, factory/sunrise mark, sun `#DDA63F`, warm graphite dark chrome. No navy UI.
- Show dark native captures at milestones before moving to the next milestone.
- Kenney assets are in **`../Industrialise/public/assets/`**. The owner explicitly
  directed us there. Industrialise is read-only: never modify its assets, saves,
  dependencies or caches; reference tests only in a separate copy.

## Progress that is actually implemented

The last visually inspected checkpoint is **v10**:

- Native `bevy_ui`; no React runtime and no runtime network access.
- 56 px top bar and 176 px icon/label rail, country flags from catalog metadata,
  compact play/speed/menu controls, selected Ground/World buttons, sun accents.
- Shared dock frame, tabs, close/back, peek, history, real Economy shortcuts.
- Economy Today/Production/Markets/Trade/Companies and Country/Provinces read real
  simulation data. The UI explicitly identifies unavailable research, skills,
  military and individual-company mechanics instead of inventing state.
- National ground at one scale, actual offline coastline contours, shore shelves,
  isometric grid, shared Kenney houses, vegetation, crops, industry. Decorations
  do not create population, inventory or productive capacity.
- Flat political world map with actual province/country geometry and metadata,
  country-level labels/flags, a national summary card, map controls and reduced
  label overlap. Satellite/terrain derive from the existing offline raster.
- Orthographic 3D scene camera and a **separate full-window UI camera**. The scene
  viewport excludes only the permanent rail and top bar; never management panels.
- Real country currency/flag display metadata with legacy defaults. Startup fills
  missing Earth display metadata only by matching an existing catalog country name;
  no country is renamed and no finances change.
- Input-independent, fixed-size **native GPU render captures** to an image target.
  This avoids macOS DPI/window-size races and user clicks corrupting captures.
  Normal interactive play still renders to the window. Capture mode does not apply
  player intents or write normal saves.

### Current captures

In this workspace:

- `artifacts/local/ui-shell/ground-v10-dark.png`
- `artifacts/local/ui-shell/world-v10-dark.png`
- `artifacts/local/ui-shell/economy-v10-dark.png`

These are all 1440 × 900 and were visually inspected. In the transfer archive they
are in `native-captures/`. **Use v10, not v3–v9:** several older captures have DPI,
framing, tearing or accidental user-input defects. In particular, the v9 Economy
capture was accidentally switched to the catalogue and is not valid evidence.

The current native app is `dist/StateCraft.app`. Some already-open app processes
may still be older builds: replacing the bundle does not update a running process.
Do not tell the owner their old open window proves what the latest code looks like.

## Files and architecture

- `main.rs`: startup/scheduling, window, default Ground scene, capture setup.
- `camera.rs`: orthographic rig, pan/orbit/zoom, fixed permanent viewport, national
  ground framing. Panels never own camera framing.
- `ground.rs`: coastline contour extraction/smoothing, geometry, bounded scenery,
  current aggregate-facility visual positions, material recolouring, land queries.
- `kenney.rs`: embedded model/texture registration and shared mesh/material handles.
- `icons.rs` / `assets/ui/`: vector-derived native icons and flags from owner's art.
- `earth.rs` / `region.rs`: existing offline geographical map renderer, political
  fills, raster modes, borders and metadata anchors. Political geometry is flattened
  to avoid terrain/fill intersection artifacts.
- `navigation.rs`: panel/scene-independent routing, tab/history/peek/catalogue state.
- `ui.rs`: native shell primitives, panels, real-data workspaces, labels and scrolling.
- `runtime.rs`: real commands, clock, saves, keyboard, native smoke and captures.
- `statecraft_sim`: authoritative integer economic state; keep Bevy/presentation out.

`docs/architecture.md` and `docs/geographical-data.md` have older sections describing
procedural towns, a perspective map and no glTF. Those sections are stale relative
 to this UI revision; update them candidly when the next milestone is verified.

## Exact unfinished construction work

`crates/statecraft/src/construction.rs` is a **WIP draft, NOT declared in main.rs,
NOT compiled, NOT scheduled, and NOT available in the app**. It was formatted for
review, but the workspace checks do not validate it.

The draft contains:

- integer source-map points for camera-independent layout storage;
- facility/site records, route-plan records, checksum-bound layout sidecar sketches;
- facility land/footprint/settlement/spacing checks and existing paid `Command::Build`;
- pending placement, rotation state, cancellation order, route points and finish;
- proposed move/demolition/inspection state;
- shared-model rendering sketches, scaffold, ghost footprint/model, road/rail/power
  lines and pylons.

It still needs at least:

1. A `construction_ui.rs` module: toolbar, pending confirmation popover, inspector,
   catalogue tool cards with real price/material/day values and UI hit regions.
   The draft already refers to nonexistent `construction_ui::covers`.
2. Runtime actions, keyboard routing, resources, startup/scheduling and save/load
   integration. Normal build hotkeys still directly invoke the aggregate build
   command; change them to choose a tool and require confirmation (retain isolated
   smoke command checks appropriately).
3. Actual compilation/borrow-check fixes. Do not just add `mod construction` and
   assume it works; there may be borrow errors and unused imports.
4. Reconcile ownership/capacity/load changes; remove the old facility-render path in
   `ground.rs` when enabling the new one, or facilities will draw twice.
5. Fix the visual cache: selection changes are not in its site-cache key; route
   tool changes are not in its draft-cache key. Otherwise rings/lines can stay stale.
6. Decide/document spatial authority. Current simulation facilities are aggregate
   province capacities, not spatial objects. The draft sidecar is visual layout
   metadata bound to a world checksum. It does not yet make geography authoritative
   in the simulation or affect freight connectivity.
7. Harden sidecar validation and atomic/backup writes, including recovery matching
   the correct world checkpoint. Test save/restore and exact continuation.
8. Bound route points/pylons/entity counts and clear vegetation under placed sites.
9. All handoff construction acceptance checks with actual native input/captures.

**Do not invent route costs or transport capacity.** The current sim has no paid
local road/rail/power construction command. The announced direction was to make
point-by-point drawings clearly labelled *saved route plans*, with no fake income,
capacity or completed-project claims, until real economic rules exist. This remains
unimplemented. The original prototype's dock/warehouse/pylon model mappings also
remain incomplete; no unavailable catalogue entry should silently commission
some unrelated facility.

### Small active simulation changes started for construction

These tracked changes are in the working tree, and compile, but have not received
new targeted construction tests:

- exported `BUILD_DAYS = 5`, replacing the same literal in funded construction;
- a new `Command::Demolish` sketch with owner/capacity/project checks, no refund;
- build-validation text uses actual currency, and capacity-limit wording is cleaned up.

Do not expose demolition without review/tests. In particular, reducing grid energy
can leave the previous day's `energy_used` greater than the new budget; persistence
validation rejects that. Decide proper daily-report handling rather than masking
invariants. Existing regression-test success is not proof this new branch is complete.

`serde`/`serde_json` were added directly to the app crate for the future sidecar.
The lockfile has been updated offline; no new package versions were introduced.

## Remaining UI/interaction work

- Catalogue/placement/routes/inspector are unfinished as detailed above. The current
  catalogue still contains temporary nonfunctional construction text.
- Skills/technology/military/etc. do not match every reference workspace. Their real
  mechanics do not exist; keep missing state honest, not mock stats/unlocks.
- Finish visual polish: world coastal halos/ocean texture/scale indicator, relevant
  native typography/spacing, contextual activity, tool-specific model mapping.
- Map Trade mode currently mostly uses political styling; actual trade lane overlay
  is not complete. Some panel tabs still share content and need proper destinations.
- A peek-return handle and full attention badge behaviour are not finished.
- Alt+1–9 currently route management screens; the reference assigns the first rail
  items (including Build). Reconcile shortcuts and make remaining destinations
  reachable without conflicting with speed controls.
- Responsive rail tightening exists below 820 px, but restore-on-resize and the
  full 1366 × 768 scroll/accessibility audit need attention.
- Dark screenshots match current progress substantially better than the owner's
  rejected captures, but **do not call the whole UI an exact match**.
- Latest interactive CUA playtest is still due. Fixed native renderer captures were
  inspected, not a complete manual playthrough of every screen/tool.

## Verification and commands

Run from the project root. Never use the owner's normal save for automation.

```sh
cargo fmt --all --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
./scripts/bundle-macos.sh --debug
```

Capture current scenes without user input or window-focus dependence:

```sh
dist/StateCraft.app/Contents/MacOS/statecraft \
  --save-dir /tmp/statecraft-ui-review \
  --capture /tmp/ground-dark.png

dist/StateCraft.app/Contents/MacOS/statecraft \
  --save-dir /tmp/statecraft-ui-review --world \
  --capture /tmp/world-dark.png

dist/StateCraft.app/Contents/MacOS/statecraft \
  --save-dir /tmp/statecraft-ui-review --capture-panel \
  --capture /tmp/economy-dark.png
```

`--capture-size 1366x768` selects another supported native image size.
`--capture-mode political|terrain` selects the initial map style. Capture mode is
read-only and suppresses intents, so do not use it to test interactive commands.

Native command smoke, separately (requires its visible window/focus):

```sh
dist/StateCraft.app/Contents/MacOS/statecraft \
  --smoke --save-dir /tmp/statecraft-next-agent-smoke
```

At handoff: 63 compiled-workspace tests passed. See `VERIFICATION.txt` in the
transfer archive for the final format/check/Clippy/build results and their scope.
No sustained FPS, thermal, energy or long-session performance claim is justified.

## Recommended continuation

1. Inspect v10 against the original screenshots before editing. Preserve the improved
   shell and scenes instead of replacing them with another placeholder design.
2. Compile/review the construction draft and choose its authority/persistence boundary.
3. Finish actual freeform facility placement first, using the existing paid validator.
4. Finish clearly labelled route planning, cancellation, inspection and removal.
5. Native-test acceptance A–E and show dark captures before proceeding.
6. Finish remaining panels/polish with real simulation data and explicit unavailability.

Do not leave the owner with another claim of completion based only on compilation.
