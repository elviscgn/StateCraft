# Where to get assets

StateCraft is a private, personal project that is never sold or distributed,
so any free download is usable whatever its licence. Still record where every
asset came from (`provenance.json` beside it: URL, author, licence label, date),
as `AGENTS.md` requires, so the project could be cleaned up if that ever changed.

Researched 13 November 2026. Scouting boards of real free models are in
`docs/overhaul/references/asset-scouting/` (local only): `board-industry.jpg`,
`board-cities.jpg`, `board-transport-war.jpg`, with links in
`sketchfab-finds.json`.

## Best sources, by what they are good for

| Source | Best for | Notes |
| --- | --- | --- |
| [Fab: Quixel Megascans](https://www.fab.com) | Photo-scanned rock, cliffs, ground, plants, trees, building surfaces | The whole Megascans library became free again on 5 November 2026. The single biggest step toward realism. Needs a free Epic account. |
| [Fab free content](https://www.fab.com) | Game-ready environments and building packs | Epic releases free assets every two weeks; many are realistic. |
| [Sketchfab](https://sketchfab.com/search?features=downloadable&type=models) (filter: Downloadable) | Individual buildings, industry, vehicles, ships, trains, military | Huge. Free models include oil tanks, refinery towers, warehouses, Soviet apartment blocks, city sets, desert houses, locomotives, container ships, tanks and trucks. Needs a free account. Sort by likes; check face counts. |
| [Poly Haven](https://polyhaven.com) | Terrain and ground textures (869 textures, 131 terrain, 125 rock), rocks, cliffs, trees, HDRI skies | Photoreal and consistent. Almost no whole buildings. |
| [ambientCG](https://ambientcg.com) | More PBR ground, rock, asphalt, concrete textures | Large library, consistent quality. |
| [CGTrader free](https://www.cgtrader.com/free-3d-models) | Buildings, factories, power plants, vehicles | Over 150,000 free models; quality varies. |
| [TurboSquid free](https://www.turbosquid.com/Search/3D-Models/free) | Vehicles, buildings | Varies. |
| [SketchUp 3D Warehouse](https://3dwarehouse.sketchup.com) | Real buildings and landmarks | Often heavy; needs cleanup and texture work. |
| [BlenderKit](https://www.blenderkit.com) (free tier) | Buildings, props, materials | Works through Blender. |

## How to use them

- **Pick a consistent look first.** Mixing a photoscan with a cartoon model
  looks worse than either. Prefer realistic PBR models (base colour, roughness,
  metal, normal maps) with weathering, like the reference screenshots.
- **Budget polygons for a strategy camera.** Thousands of buildings may be on
  screen. Keep each building to a few thousand triangles, or make low-detail
  versions (LODs) in Blender; use instancing for repeats.
- **Convert to glTF/GLB** for Bevy, with textures at sensible sizes (1–2K for
  buildings, 512 for props). Optimised files go in `assets/overhaul/<pack>/`;
  originals in `source-art/` (both under Git LFS).
- **Record provenance** for each file when it is added, not later.
- Downloading from these sites needs the owner's accounts; agents should ask
  the owner to sign in or download, not create accounts themselves.
