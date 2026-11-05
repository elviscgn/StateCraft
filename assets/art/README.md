# StateCraft 2D art library

This library covers the intended catalogue, independently of the five-good Rust
prototype. It contains original generated icons and fictional portrait studies.
No 3D model pipeline or Rust compilation is required.

Start with `coverage.json` for current completeness and `catalogue.json` for the
historical reference reconciliation. `goods/` contains game-size transparent PNGs;
`source/` retains full-resolution accepted originals. `portraits/` contains display
versions of the fictional country portrait studies. See `portrait-coverage.json` and
`artifacts/art-review/portraits.html` for the complete collection. `manifest.json` records prompts,
source/runtime SHA-256s, generation method and review status.

The supplied 119-item production atlas is preserved in `reference/`. Owner-approved
removals/merge leave 114 retained draft entries. Milk and Cheese are held pending
the dairy decision, leaving 112 ready for artwork. Ten further cuts/merges are
unresolved; this library does not pretend to define the final 104-item economy.

`geology-audit.json` records the newer Opus resource definitions, including the
eight additional minerals. Geology-only types remain separate from trading items.

Regenerate coverage, check files and build the offline gallery:

```sh
.cache/art-venv/bin/python scripts/art-catalogue.py report
.cache/art-venv/bin/python scripts/check-art.py
.cache/art-venv/bin/python scripts/art-gallery.py
```

Run commands from the repository root. Dependencies are in
`scripts/art-requirements.txt`. `scripts/art-catalogue.py pending` prints only missing
icon briefs; use the built-in image-generation tool for those prompts, then register
the saved output using `register --id ID --source /absolute/tool-output.png`.
Generation is stochastic; preserving the accepted source makes image processing
reproducible. Do not overwrite an accepted revision when making variants.

The gallery is `artifacts/art-review/gallery.html`. Sector contact sheets and
`qa-40px.png` are beside it. The catalogue figures and coverage update when rebuilt.
See `docs/asset-pipeline.md` and `docs/catalogue-decisions.md` for conventions,
integration limits and decisions that must precede freezing simulation IDs.
