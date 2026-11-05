# StateCraft 2D art production

Scope correction, 5 November 2026: icons, portraits and other 2D illustration only.
3D models will be sourced separately by the owner. No Rust builds or compilation
caches are part of this workflow. The first branch's procedural 3D experiments and
model binding changes were removed. Existing gameplay/simulation remains untouched.

## Catalogue authority and reconciliation

The owner supplied `StateCraft_catalogue_reference_pack.zip`. Its three original
historical files and README are preserved in `assets/art/reference/`. The 119-item
production atlas carries relationships; the older 120-item market draft is a
secondary historical reference. Neither is a final specification of 104 goods.

`assets/art/catalogue.json` preserves all historical entries and relationships,
with explicit art/design statuses. Applied owner decisions:

- Remove Clay, Stone, Rice and Potatoes.
- Merge Hydraulic systems into Mechanical components; the mechanical-components
  illustration brief includes a hydraulic actuator. Do not invent a separate good.
- Explicitly retain Furniture, Household appliances, Cooking oil and Clothing.
- Hold Milk and Cheese artwork pending the dairy decision. Cheese depends on Milk.

This leaves 114 retained draft entries, of which 112 can receive artwork now.
The further ten cuts/merges needed to reach 104 are unknown. Do not claim these
114 are the final economy or choose the missing cuts without the owner.
Remaining recipe questions include Concrete's Stone, Bricks' Clay, and Agricultural
machinery's Hydraulic systems. Original relationships remain preserved and flagged;
there is no economic recipe rewrite in this art branch. Historical prices/units are
reference data, not newly adopted simulation constants.

## Latest geology audit

The main checkout and this art worktree initially had 25 resource enum variants.
The separate Opus worktree at `.claude/worktrees/game-crash-fix-8016a0` contains newer
geological work: 33 enum variants, 32 represented resource types, 2,698 site records.
Eight additions are Platinum, Chromium, Tantalum, Tin, Tungsten, Zirconium, Fluorspar
and Potash. The audit snapshot, source hash and commit are in
`assets/art/geology-audit.json`. The source worktree was inspected read-only.
Do not silently turn geological resource types into tradable manufacturing goods.
Mineral artwork and catalogue artwork can share a suitable image through explicit
bindings; ore and refined metal need different images where both are goods.

## Artistic identity

Industrial atlas: restrained observational gouache realism, warm upper-left light,
graphite backgrounds supplied by UI, flax/ochre agriculture, hematite rust, blue-grey
metal and ivory highlights. Large distinct silhouettes, deliberate material cues,
no text/logos/borders within images. Production art is original built-in OpenAI
image_gen output, one call per item. No commercial game images or real politicians
are used as source references. Tool model version is not exposed and is not invented.

All 12 sectors receive art: natural resources; agriculture/fishing; processed food;
metals/construction; fuels/chemicals; machinery/components; electronics/computing;
consumer/healthcare; energy/infrastructure; civilian vehicles; military equipment;
recycling/salvage. Generation order interleaves sectors so advanced manufactured
items receive coverage alongside raw materials. No placeholder is counted as art.

Portrait studies share painterly light/framing and natural texture. Zanzibar's
study is a 54-year-old woman; Nordmark's is a 67-year-old man. Neither is a real
politician or an assigned canonical president. Later batches should diversify ages,
genders and identities within regions, with cultural context authored rather than
inferred from stereotypes. No fictional biography or officeholder is added to saves.

## Files and provenance

- `catalogue.json`: reconciled historical scope, relationships and decisions.
- `generation-queue.json`: one explicit full prompt per commissioned catalogue icon.
- `coverage.json`: every historical item, exclusion/hold status and actual image binding.
- `manifest.json`: accepted source/runtime paths, full prompt, method and SHA-256s.
- `source/`: accepted full-resolution PNGs; never destructive edits of originals.
- `goods/`: 256-square RGBA derivatives; occupied bounds fit inside 224 pixels.
- `portraits/`: 384×480 display derivatives; originals remain in `source/`.
- `artifacts/art-review/gallery.html`: offline searchable review gallery with light/dark
  backing and small-icon mode; sector sheets and a true 40px QA sheet sit beside it.

IDs are semantic historical draft IDs, not Rust enum indices or promised save IDs.
Use version suffixes for revisions. Wheat explicitly reuses the original grain
illustration; Steel and Iron ore reuse their exact existing illustrations. Legacy
Food and Tools art remain outside the larger historical catalogue. Do not claim
reuse bindings represent additional independent generations.

## Offline processing and checks

```sh
uv venv .cache/art-venv
uv pip install --python .cache/art-venv/bin/python -r scripts/art-requirements.txt
.cache/art-venv/bin/python scripts/art-catalogue.py reconcile
.cache/art-venv/bin/python scripts/art-catalogue.py report
.cache/art-venv/bin/python scripts/build-art.py
.cache/art-venv/bin/python scripts/check-art.py
.cache/art-venv/bin/python scripts/art-gallery.py
```

Reconciliation can be rerun from the supplied pack and confirmed owner decisions.
Sources are checked by hash. Derivatives are deterministic with Pillow 13.0.0;
image generation itself is stochastic, so preserve accepted sources. Registration
is non-destructive and manifests are replaced atomically. New art can be added
without a build, network request in the game, or a new Cargo dependency.

Review silhouettes at 40px, alpha edges on graphite and ivory, material distinctions,
and functional object anatomy. Prioritise recognisability over miniature detail.
Record rejected images separately; do not report corrupt/missing files as generated.

## Integration and memory

The first five playable goods are embedded using the existing UI image registry
and appear in production rows. Broader historical icons stay available by semantic
ID and manifest until their game content exists. Portraits remain visual studies.
No runtime networking is introduced. The macOS packaging script includes art
provenance alongside existing licence notices, but compilation/launch verification
was stopped at the owner's explicit request to protect disk space. Do not claim
native validation or performance results for this branch.

A 256-square RGBA texture is 256 KiB at base level. Loading 112 simultaneously would
use 28 MiB of base GPU texels before mipmaps/overhead; the current loader also retains
a CPU copy. Keep full-resolution sources out of the executable. Prefer screen-based
loading or a bounded shared atlas as the larger UI ships; measure the chosen approach
on Apple Silicon. Do not claim sustained FPS, thermals or energy use from stills.

## Country-wide portrait expansion

The separate portrait workflow now covers the full 34-country scope. See
[portrait studies](portrait-studies.md), `assets/art/portrait-scope.json` and
`assets/art/portrait-coverage.json` for briefs, country bindings and review status.
The original two studies remain featured in the item gallery; the dedicated
portrait gallery contains the country-wide collection. No officeholders are assigned.
