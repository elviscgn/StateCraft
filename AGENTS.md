# StateCraft development

- Read `docs/architecture.md` and `docs/industrialise-audit.md` before changing rules.
- Industrialise is a read-only reference at `../Industrialise`. Never modify it,
  its saves, dependencies or caches. Run reference tests only in a separate copy.
- Keep `statecraft_sim` independent of Bevy and presentation. World rules use integer
  quantities and stable iteration. Every transfer needs a real counterparty.
- New mechanics must preserve goods/account invariants, deterministic continuation
  and paid command validation. Do not manufacture GDP, stock or AI income.
- Check `cargo fmt --all --check`, `cargo test --workspace --locked`, and
  `cargo clippy --workspace --all-targets --locked -- -D warnings`.
- For native changes, launch the app and inspect it. Use `--smoke --save-dir /tmp/...`
  for isolated command checks. Build with `./scripts/bundle-macos.sh --debug`.
- After focused checks pass, make the playable debug bundle available before
  waiting for long workspace checks. Run those checks in the background at lower
  CPU priority so the user can play meanwhile. Keep test saves isolated, avoid
  interactive smoke windows during play, and clearly report pending checks.
- Preserve licence/provenance for copied assets; do not add runtime network access.
- Document abstractions and measured limits candidly. Do not claim minimum FPS,
  energy efficiency, thermal stability or long-session performance from short tests.
