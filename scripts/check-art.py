#!/usr/bin/env python3
"""Offline production preflight; no regeneration or network access."""
import hashlib
import json
from pathlib import Path
from PIL import Image
ROOT=Path(__file__).resolve().parents[1]
ART=ROOT/'assets/art'
manifest=json.loads((ART/'manifest.json').read_text())
ids=set()
for asset in manifest['assets']:
    assert asset['id'] not in ids, asset['id']
    ids.add(asset['id'])
    for field in ['source','runtime']:
        path=ART/asset[field]
        assert path.is_relative_to(ART) and '..' not in Path(asset[field]).parts
        expected=asset.get(field+'_sha256')
        if expected: assert hashlib.sha256(path.read_bytes()).hexdigest()==expected, path
    path=ART/asset['runtime']
    with Image.open(path) as im:
        if asset['kind']=='good':
            assert im.size==(256,256) and im.mode=='RGBA'
            assert im.getbbox() and im.getextrema()[3][0]==0
            bounds=im.getbbox();assert min(bounds[:2])>=15 and max(bounds[2:])<=241
        else: assert im.size==(384,480)
print(f'PASS: {len(ids)} unique assets; hashes, dimensions and true alpha')
