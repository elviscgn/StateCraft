# Ground visual pass — 4 November 2026

Presentation-only changes; no statecraft_sim files or Industrialise files changed.

- Removed district-wide height plateaus and their cliff edges. Roads are now narrow,
  terrain-draped strips; lot pads are removed. The shared road/lot plan bends gently.
- Replaced five overlapping coastal shelves with a continuous vertex-colour water
  gradient on a fixed 320-square grid (204,800 triangles).
- Softened both cultivated-ground texture passes and relief normals.
- Derived one visual capital per owner from largest population, breaking ties with
  lowest settlement ID. Capitals have wider districts, mid-rise cores, central
  paving and a civic tower. This has no economic or political simulation effect.
- Increased clustered vegetation and retained chunk streaming with a hard maximum
  of 6,000 live placements. The far forest texture remains an abstraction.

Rebuilt the macOS debug bundle and inspected native captures for Sahelia, Zanzibar,
Congo, and close Sahelia town/capital views. Final images are under
artifacts/local/world-fix/: final-sahelia.png, final-zanzibar.png, final-congo.png,
final-capital-close.png. Baseline: before-sahelia.png. Intermediate close view:
after-sahelia-close.png.

Remaining weaknesses: models still have a stylised toy-like palette and silhouettes;
district layouts retain a grid skeleton; coarse/detailed town switching can still
pop; rivers have repetitive rounded joins, and shoreline geometry is angular in
places. Dense forest composition still needs work, particularly on Zanzibar.
This is visibly cleaner than the baseline, but is not Victoria 3 visual quality.
No minimum FPS, power, thermal or long-session claims were measured.

Validation: cargo fmt --all --check; cargo test --workspace --locked;
cargo clippy --workspace --all-targets --locked -- -D warnings; debug app bundle.
Earth native smoke printed STATECRAFT_SMOKE_OK, day 5, checksum
3943df352b24701f before the final canopy-size/civic-square adjustment. The final
repeat could not complete: the smoke runner requires a focused native window, and
the desktop automation surface reported cgWindowNotFound. That repeat was stopped;
it must not be counted as a passing final smoke run. Final native captures did
report still-capture success. The final Rust test and lint checks passed.
