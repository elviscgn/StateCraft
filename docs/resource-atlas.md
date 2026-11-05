# Global resource atlas (first playable-world foundation)

StateCraft now loads `assets/world/global-deposits.json` alongside the existing
38 USGS MRDS East African occurrences. The global file currently contains
**72 curated geological districts** distributed across 25 of the 34 fictional
countries. Every point is in fixed-point longitude/latitude and is resolved
against the **real Earth province polygons** during world creation.

## What it means

- Resource locations are geographical, not awarded to national owners.
- Conquest changes the owner of a province, not the resource's position.
- Sites have a persistent resource type, game-reserve quantity, quality,
  extraction difficulty, and discovery state; all survive save/load.
- The Provinces inspector shows known sites under *Geological sites
  (estimated)* without claiming they are operating mines.
- The new site positions correspond to approximate well-known mineral and
  petroleum districts, but **their quantities, grades and difficulty are
  invented gameplay estimates, not verified geological reserve estimates**.
  The `gameplay-atlas-v1` source marker intentionally distinguishes them
  from records imported from USGS MRDS. Blank source URLs are intentional.
- This is a **selective initial atlas**, not a claim of exhaustive resources
  or equal geographical coverage. Nations absent from the global seed are
  not necessarily resource-free.
- No compensatory mineral deposits were added to Zanzibar.

## What this milestone does *not* do

- The working economic goods are still Grain, Food, Iron ore, Steel and Tools.
- Only Iron ore is integrated with extractive production and depletion; the
  global atlas includes future item resources (coal, copper, oil, gas, etc.)
  but **does not yet make those goods mineable or tradable**.
- Legacy `assets/world/earth.json` still contains provisional province
  `iron_deposit` amounts in many places. Those are an older economy
  placeholder, *not* authenticated by the new atlas. Removing the old
  placeholder and reconciling starting factories will be a separate
  economy migration, after Earth-wide provincial freight integration.
- Ocean fields, fisheries, crop suitability and recoverable underground
  mineral geometry are not implemented here. Sites are approximate
  geographical anchors, not literal mine footprints.
- No claims are made about the true economic viability or extraction
  tonnage of any named deposit.

## Updating the catalogue

Each global record has an ID, name, integer `position` in microdegrees,
resource type, gameplay quantity, quality and extraction difficulty.

A new site must use a unique ID; lie inside an existing Earth province;
represent a geographically plausible mineral district; and fit the
checkpoint bounds. `natural::global_deposits` resolves and checks the
location at startup, failing conspicuously on an invalid or off-map point
rather than silently changing national ownership.

## Verification

```sh
cargo fmt --all --check
cargo test -p statecraft_sim --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked
```

Select a province containing one of the named districts (for example the
Copperbelt, Pilbara, or Shanxi). In the **Provinces** inspector, the
*Geological sites (estimated)* section should show the resource. Start
as Zanzibar to verify the global seed doesn't grant it arbitrary minerals.

These commands still need to be run on a machine with Rust installed.
