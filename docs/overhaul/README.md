# Visual overhaul: where things live

The overhaul replaces StateCraft's look with a realistic one (see
`docs/ground-visual-plan.md` and `docs/handoff.md`). Keep everything for it in
these places, so nothing gets lost in old worktrees again.

## In git

| Path | What goes there |
| --- | --- |
| `docs/overhaul/briefs/` | Prompts and briefs handed to agents (Fable, Opus, Codex), one file per task, named `NN-topic.md`. Each says the goal, the files involved, the references to match and what done looks like. Keep them after the task: they record why things were built. |
| `docs/overhaul/decisions.md` | Short dated entries: art style, asset packs chosen or rejected, licences, anything a later agent must not undo. |
| `assets/overhaul/<pack>/` | Only assets the game actually ships, optimised for runtime (glTF/GLB models, compressed textures). Each pack has its licence file and a `provenance.json` with the source URL, archive SHA-256 and download date, as `assets/kenney/source-archives.json` does. Stored with Git LFS. |
| `source-art/` | Editable sources: `.blend`, `.psd`, `.fbx`, raw texture sets, full pack archives. Stored with Git LFS. |

## Outside git (local only)

| Path | What goes there |
| --- | --- |
| `docs/overhaul/references/` | The pictures, ignored by git: `target-board.jpg` and `target-best/` (the 16 store screenshots closest to the target look), `ui-board.jpg` and `ui-best/` (30 interface screens from 15 strategy games), `by-subject/` (boards for world map, cities, towns, industry, transport and ports, terrain, war), `current-game/` (StateCraft today, the "before") and `asset-scouting/` (free Sketchfab models with links). |
| `artifacts/local/visual-references/steam/` | All 427 store screenshots from 24 games, named by game. |
| `artifacts/local/asset-candidates/` | Downloaded packs under evaluation, with a `PROVENANCE.md` (licence, source, SHA-256). Empty for now: the cartoon CC0 packs tried on 13 November were set aside. |
| `artifacts/local/overhaul-baseline/` | The day-16,778 save used for the benchmark in `baseline.md`. |
| `artifacts/local/overhaul-captures/` | Before and after captures of the game for each step. |

`artifacts/local/` is ignored by git and exists only on the owner's Mac.

## Git LFS

Binary files under `assets/overhaul/` and `source-art/` (models, textures,
`.blend`, `.psd`, audio) are stored with Git LFS; see `.gitattributes`. Run
`git lfs install` once on any machine before cloning. LFS covers only those two
folders: older assets (Kenney models, UI icons, map data) stay ordinary git
files. GitHub's free plan includes 10 GiB of LFS storage and 10 GiB of
download a month ([GitHub Docs](https://docs.github.com/en/billing/concepts/product-billing/git-lfs)).
Without a payment method on file, going over the download allowance disables
LFS for the account until the next month, and going over storage blocks new
pushes. Check usage in the account's billing settings before adding large packs.

## Rules

- Branches are named `overhaul/<what-it-does>`, for example
  `overhaul/realistic-lighting`.
- No generated (AI) images in the game: the generated icons and portraits were
  removed on 13 November 2026 for looking far below the references.
- The repository is private and the game is for personal use only, so any free
  download may be used; record its source and licence anyway. See `sources.md`.
- The game must not download anything at runtime.
