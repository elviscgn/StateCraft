"""Refresh the East African province lookup after assets/world/earth.json changes.

Rebuilds only assets/world/east-africa/province.u16 and the `province` field of
deposits.json, using the same grid and rules as prepare-region.py. Height, land cover
and the USGS records are left untouched, so no network access or raster cache is needed.
Needs numpy and shapely from scripts/geography-requirements.txt.
"""
import json
from pathlib import Path
import numpy as np
from shapely.geometry import Polygon, MultiPolygon
from shapely import contains_xy

ROOT = Path(__file__).resolve().parents[1]; OUT = ROOT / 'assets/world/east-africa'
manifest = json.loads((OUT / 'manifest.json').read_text())
WEST, SOUTH, EAST, NORTH = manifest['bounds']; PPD = manifest['samples_per_degree']
W, H = manifest['width'], manifest['height']
assert (W, H) == ((EAST - WEST) * PPD, (NORTH - SOUTH) * PPD)
catalog = json.loads((ROOT / 'assets/world/earth.json').read_text())
xx, yy = np.meshgrid(WEST + (np.arange(W) + .5) / PPD, NORTH - (np.arange(H) + .5) / PPD)
# Geographic province lookup stores province identity, never current owner.
province = np.full((H, W), 65535, dtype='<u2')
for p in catalog['provinces']:
    g = MultiPolygon([Polygon(np.array(g['rings'][0]) / 1e6, [np.array(r) / 1e6 for r in g['rings'][1:]]) for g in p['geometry']])
    lo, la, hi, ha = g.bounds
    if hi < WEST or lo > EAST or ha < SOUTH or la > NORTH: continue
    province[contains_xy(g, xx, yy)] = p['id']
province.tofile(OUT / 'province.u16')
deposits = json.loads((OUT / 'deposits.json').read_text())
for d in deposits:
    x, y = d['position'][0] / 1e6, d['position'][1] / 1e6
    ix = min(W - 1, max(0, int((x - WEST) * PPD))); iy = min(H - 1, max(0, int((NORTH - y) * PPD)))
    pid = int(province[iy, ix])
    assert pid != 65535, f"{d['id']} no longer lies in a province"
    d['province'] = pid
(OUT / 'deposits.json').write_text(json.dumps(deposits, indent=2))
used = np.unique(province[province != 65535])
print('rasterized', len(used), 'provinces;', len(deposits), 'deposits re-resolved')
