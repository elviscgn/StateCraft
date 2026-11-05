# Fictional country portrait studies

The scope is all 34 countries in `assets/world/earth.json`. The country names were
also checked against the main checkout and Opus's newer worktree, which agree.
The two existing Zanzibar/Nordmark studies are preserved; 32 further originals
extend coverage to the other countries. These are visual studies, not canonical
presidents, election outcomes, demographic descriptions or additions to world state.

## Visual direction

The industrial-atlas identity continues with observational oil/gouache handling,
soft warm light from upper left, muted graphite/umber studio backgrounds, natural
skin texture and contemporary civilian clothing. Framing is a 4:5 shoulder bust,
complete hair/head inside the frame, near eye-level gaze. Wardrobe differs in cut,
colour and fabric without national costumes, invented medals or geopolitical props.
No flags, campaign text, watermark or real public figure is used as a substitute.

The 32 new briefs deliberately vary ages, faces, skin tones, hair, expressions and
clothes. Their ages range from 42 to 71. Individuals may have Indigenous, mixed or
diaspora backgrounds where appropriate; each is one plausible fictional citizen
within a diverse population. Those choices do not claim a nation has one ethnic
identity, gender norm, religion or preferred leader appearance. Names and biographies
are left unauthored. Cultural context can be refined alongside a future leader roster.

## Data, provenance and rebuild

- `assets/art/portrait-subjects.json`: individual character art briefs for 32 new studies.
- `portrait-scope.json`: the complete country list, exact names/flag keys, region,
  geographical anchors and art-only character choices.
- `portrait-generation-queue.json`: exact complete image-generation prompts.
- `portrait-coverage.json`: current country-by-country file bindings and missing count.
- `manifest.json`: accepted original/derivative SHA-256s, method, full actual prompt,
  country identity and review status. Historical prompts are retained verbatim.
- `source/COUNTRY-v1.png`: accepted full-resolution source; never overwritten.
- `portraits/COUNTRY-v1.png`: 384×480 RGB display derivative.

The built-in OpenAI image_gen tool is used, one call per portrait, no external API
key or model CLI. The tool's underlying model version is not exposed. No third-party portrait or real-person reference image was supplied for the original
34-country commission. The later Zanzibar v4 edit uses an owner-supplied hairstyle
reference as documented below. Generation is stochastic;
accepted source files make the downsampling and checks reproducible. Pillow 13.0.0
handles derivatives, review sheets and ZIP export; it does not generate faces.

```sh
.cache/art-venv/bin/python scripts/portrait-studies.py briefs
.cache/art-venv/bin/python scripts/portrait-studies.py pending
.cache/art-venv/bin/python scripts/portrait-studies.py register --id COUNTRY --source /absolute/tool-output.png
.cache/art-venv/bin/python scripts/portrait-studies.py report
.cache/art-venv/bin/python scripts/portrait-studies.py gallery
.cache/art-venv/bin/python scripts/portrait-studies.py export
.cache/art-venv/bin/python scripts/check-art.py
```

The `briefs` command generates a queue only for currently missing countries; the
subject records remain in the complete scope file. Registration refuses an existing
portrait ID or source path. Manifests are written atomically and batch imports are
serialized; an individual failure must not poison later valid imports. Use a new
revision and explicit binding change when replacing an accepted study.

## Review and integration

The offline country/region-searchable gallery is
`artifacts/art-review/portraits.html`. `StateCraft-portrait-studies.png` is a named
contact sheet. The ZIP in `artifacts/local/StateCraft-portrait-studies.zip` includes
all portraits, originals, country scope, prompts, a portrait-only manifest, gallery,
processing script and the Work Sans font with its licence/provenance.

Review headroom, eyes, facial proportions, clothing, repeated facial templates,
obvious resemblance to real leaders and consistency of paint/light. Still images
cannot establish cultural endorsement or native rendering performance. Facial
features should not be treated as proof of someone's country or ancestry.

The studies are not registered in the native country inspector because there is
no authored canonical leader roster. No Rust compilation, 3D changes, runtime
networking, simulation modification or performance claim is part of this task.

## Zanzibar revision 2

The owner requested a Black male Zanzibar portrait. The current manifest binding
now selects `portraits/zanzibar-v2.png`, with an original fictional 54-year-old man.
The female v1 study remains unchanged in source/display files and in the manifest
record’s `previous_revisions`. The portrait archive includes both revisions.

## Zanzibar revision 3

At the owner’s request, the current Zanzibar study is around 30 years old.
`portraits/zanzibar-v3.png` is an image_gen edit of v2, preserving the man’s identity,
clothing, pose and painted treatment while making the face and hair younger.
The manifest records the exact edit prompt and input hash; v1 and v2 remain intact
in `previous_revisions` and the portrait archive.

## Zanzibar revision 4

The current study is age 25, clean-shaven, with a modestly lighter warm-brown
complexion and reference-inspired locs/faded sides. It is bound to
`portraits/zanzibar-v4.png`. The owner supplied a photograph for hairstyle/general
youthful appearance; its face, clothing, tattoo and earring were not copied.
The exact edit prompt and both input hashes are recorded in the manifest. The
reference photograph is not redistributed. All earlier generated revisions remain
unchanged in source/display files and the portrait archive.

## Zanzibar revision 5

The owner requested a slimmer face. `portraits/zanzibar-v5.png` is now selected:
cheeks and jaw are tapered while age 25, complexion, clean-shaven face, locs,
wardrobe and painted treatment are retained. V1–v4 are preserved unchanged.

## Zanzibar revision 6

At the owner’s request, facial proportions, cheekbones, jawline, eyes and expression
were refined for a more handsome appearance. `portraits/zanzibar-v6.png` is selected.
Age 25, complexion, clean-shaven face, hairstyle, clothing and painted treatment
remain the design constraints; all prior generated revisions are preserved.
