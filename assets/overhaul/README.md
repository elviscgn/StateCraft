# Overhaul assets (shipped)

Models, textures and sounds the game ships for the realistic overhaul, one
folder per pack: `assets/overhaul/<pack>/`. Binary files here are stored with
Git LFS (see `.gitattributes`); run `git lfs install` once before cloning.

Each pack folder needs its licence file and a `provenance.json` with the
source URL, archive SHA-256 and download date. Only runtime-ready files go
here; editable sources go in `source-art/`. See `docs/overhaul/README.md`.
