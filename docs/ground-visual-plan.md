# Ground view: plan for beautiful cities

Written 13 November 2026, from native captures of the visual-pass build (commit
`8b429eb`, branch `claude/great-solomon-f5f67c`) and research into how good-looking
strategy and city games do it. Presentation only: nothing here changes the
simulation.

## What good-looking games do

1. **Lighting and post-processing carry the look, not polygons.** Townscaper,
   Dorfromantik and Tiny Glade use simple low-poly models. They look rich because
   of soft ambient occlusion (dark creases where walls meet the ground), one warm
   sun with lifted shadows, gentle fog, and a tonemapped, colour-graded image. The
   developer of a Tiny Glade-style city builder says it "still amazes" him "how much
   of a difference ambient occlusion makes" ([80.lv](https://80.lv/articles/screen-space-ambient-occlusion-test-for-upcoming-cozy-city-builder)).
2. **A strict palette.** Dorfromantik limits every asset to five colour channels,
   checks every palette in greyscale for readability, and recolours everything per
   biome from a shared palette rather than unique textures ([80.lv](https://80.lv/articles/how-dorfromantik-expands-its-cozy-world-through-minimalist-design)).
3. **Cities grow as a density field.** Victoria 3 and Imperator start a city as a
   small cluster at the centre and spread it outward as it develops, along a
   loosely predefined footprint ([ACOUP](https://acoup.blog/2024/08/09/collections-teaching-paradox-imperator-part-iib-built-in-a-day/)).
   Procedural city tools set building height from density at each lot, tallest at
   the centre or along main roads ([Columbia](https://smorgasbord.cdp.arch.columbia.edu/modules/5-computational-design-modeling-in-grasshopper/5-4-street-grid/)).
4. **Buildings sit on ground, not on grass.** Anno 117 separates a building from
   its ground plane, which adapts to the surface around it so there are no gaps,
   and artists add decals after procedural terrain ([Anno Union](https://anno-union.com/?p=20739)).
5. **Hierarchy over detail.** Victoria 3 balances asset complexity and scale so
   the map never competes with the interface ([Dev Diary 49](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-49-graphic-overview)).

## What StateCraft does now

- **The renderer is set up flat.** `crates/statecraft/src/scene.rs`: the world
  camera has `Tonemapping::None`, `DebandDither::Disabled`, MSAA and no ambient
  occlusion, fog or colour grading. Ambient light is bright (540) and bluish, which
  washes out shading. There is one shadow cascade out to 160 units. The Bevy
  feature list in `crates/statecraft/Cargo.toml` leaves out tonemapping LUTs,
  anti-aliasing (TAA/SMAA) and post-processing.
- **Models are Kenney only.** The game uses six Kenney kits. Kenney is clean but
  very simple, and the commercial towers, suburban houses and industrial sheds
  read as three styles.
- **Towns are already planned on a grid.** The visual pass bakes streets and
  paving into the terrain (`townground.rs`) and sizes towns from real population
  (`towns.rs`). That is the right foundation to build on.

## The plan, in order of payoff

### 1. Lighting and post-processing (biggest win, least work)
- Turn on tonemapping (`TonyMcMapface` or `AgX`): add Bevy's `tonemapping_luts`
  feature.
- Add `ScreenSpaceAmbientOcclusion`. It needs `Msaa::Off` and works best with
  `TemporalAntiAliasing`, so add the `bevy_anti_alias` feature and switch MSAA to
  TAA (or SMAA if TAA ghosts on moving cars).
- Add `DistanceFog` with a pale warm-blue tint, so wide views gain depth.
- Lower ambient light to about 200–300 and warm it slightly; raise the sun a
  little; use two or three shadow cascades so close views get crisp shadows.
- Add a light `ColorGrading` (slightly warmer midtones, a touch more saturation).
- Optional: a subtle tilt-shift depth of field at close zoom, for a miniature
  look (`bevy_post_process`). Test it; it can blur the interface's focus.
- Check: before and after captures of the same views; frame time measured on
  the same machine, and not claimed beyond what is measured.

### 2. One art family: realistic, not toy-like
The owner chose a **realistic** target (13 November): Workers & Resources:
Soviet Republic, Victoria 3, Transport Fever 2, Cities: Skylines II and
Anno 1800, not Townscaper. See "Reference images" below. That rules out the
cartoon CC0 packs (Kenney, KayKit, the free Quaternius kits) as the main style:
- Buildings need realistic proportions, materials and roofs, and many small
  buildings per city rather than a few big blocks. That likely means a paid
  realistic pack or custom models. Check every licence allows the files in a
  public repository before adding them.
- Whatever is chosen, use one family and one palette; retire or recolour the
  rest so nothing clashes.
- The downloaded CC0 packs stay available for props, trees or placeholders.

### 3. Cities as a density field
- For each settlement, compute density from population and development, falling
  off from the centre (and along main roads).
- High density: towers and apartment blocks, tightly packed, paved ground.
  Middle: terraced houses and shops. Edge: detached houses with gardens, then
  farms. Poor countries: dense low blocks; rich countries: towers plus suburbs
  (`towns.rs` already varies this; extend it to a smooth gradient).
- Cap building counts by what reads at each zoom level, not by population: many
  small buildings at the centre read as "city"; one big block per lot reads as a
  toy.
- Keep growth visible: as population changes, add or upgrade lots outward from
  the centre, as Victoria 3 does.

### 4. Ground under everything
- Extend the baked town ground: every building gets a footprint of paving, yard
  or packed earth that blends into the terrain, with no hard pads.
- Industrial plots get concrete and gravel, with fences; farms get field
  patterns around villages.
- Terrain: a detail texture for grass, dirt and rock from Poly Haven or ambientCG
  (CC0), blended by slope and moisture, to replace the blurry blotches.

### 5. Life and detail (last)
- Instanced cars on streets, a few boats in harbours, smoke from factory chimneys,
  and lit windows at dusk if a day cycle is ever added.
- Trees in clusters and along streets, not scattered evenly.

## Assets ready to use

Downloaded to `artifacts/local/asset-candidates/` in the main folder (not in
git). All are CC0; `PROVENANCE.md` there lists sources and SHA-256 checksums.

| Pack | Models | Size unpacked |
| --- | ---: | ---: |
| KayKit City Builder Bits 1.0 | 41 glTF | 5 MB |
| KayKit Forest Nature Pack 1.0 (Free) | 105 glTF | 19 MB |
| Quaternius Downtown City MegaKit (Standard) | 153 glTF | 468 MB |
| Quaternius Stylized Nature MegaKit (Standard) | 68 glTF | 217 MB |

When a pack is chosen, copy only the models used into `assets/`, with the
pack's licence file, and record the archive URL and checksum, as
`assets/kenney/source-archives.json` does. The game must not download anything
at runtime.

## Reference images

Official Steam screenshots of shipped games, saved locally (not in git; they
are other studios' copyrighted images, for reference only):

- `artifacts/local/visual-references/BOARD.jpg`: the 16 closest to the target
  look, full size in `visual-references/best/`.
- `artifacts/local/visual-references/boards/`: one board per subject, uncurated (cities,
  industry, ports, farming, terrain, war, world map, interface).
- `artifacts/local/visual-references/steam/`: every screenshot, named by game.
- The owner's concept renders (AI images of the intended look and interface)
  are in `art/concepts/` in the owner's main checkout: Ground views of the
  Andean coast, central Europe, New Zealand, North Africa, Southeast Asia,
  southern Africa and an industrial site, plus an economy dashboard and a world
  resource map. They are untracked; ask the owner before committing them.

What the best references share: real terrain relief with rock, soil and grass
variation; hundreds of small, realistically proportioned buildings per city;
industry with pipes, stacks and smoke; warm sun, real shadows and atmospheric
haze. StateCraft lacks all four today.

## Constraints

From `AGENTS.md`: keep `statecraft_sim` untouched; preserve licence and
provenance; inspect native captures for every change; no claims about frame
rate or energy use from short tests; `cargo fmt`, strict clippy and the workspace
tests must pass; build the debug bundle with `./scripts/bundle-macos.sh --debug`.
