"""Offline catalog preparation. Uses scripts/geography-requirements.txt; no Python at game runtime.

The supplied fictional-nation GeoJSON remains unchanged and defines every national
outline. Province geography comes from Natural Earth 1:10m admin-1 states/provinces
(public domain), clipped to those outlines. Gaps between the coarse national shapes
and real admin-1 coverage, and tiny or sliver pieces, are merged into the neighbour
sharing the longest border. Province IDs are stable catalogue indices independent of
mutable national ownership; regenerating this file is a content migration.

  python scripts/import-earth.py --fetch     # download the pinned admin-1 source once
  python scripts/import-earth.py             # rebuild from .cache/geography
  python scripts/rasterize-provinces.py      # then refresh the regional province grid
"""
import json, hashlib, math, sys
from pathlib import Path
import shapely, shapely.validation
from shapely.geometry import shape, Point, MultiPolygon
from shapely import make_valid, STRtree
from shapely.ops import unary_union

root = Path(__file__).resolve().parents[1]; assets = root / 'assets/world'
cache = root / '.cache/geography'
ADMIN_URL = 'https://raw.githubusercontent.com/nvkelso/natural-earth-vector/v5.1.2/geojson/ne_10m_admin_1_states_provinces.geojson'
ADMIN_SHA256 = '22d0e3ad85eb3e27f17cabf8ba2d50e554fbc27a87796ff891d958185da62fb5'
MIN_KM2 = 15_000      # smaller admin-1 units merge into a neighbour
SLIVER = 0.04         # Polsby-Popper compactness below which a piece counts as a sliver
TOLERANCE = 0.04      # degrees; shared-border simplification (national outlines are never simplified)

admin_path = cache / 'ne_10m_admin_1_states_provinces.geojson'
if not admin_path.exists():
    if '--fetch' not in sys.argv:
        raise SystemExit(f'Missing {admin_path}; run with --fetch once')
    import requests
    cache.mkdir(parents=True, exist_ok=True)
    r = requests.get(ADMIN_URL, timeout=120); r.raise_for_status(); admin_path.write_bytes(r.content)
admin_sha = hashlib.sha256(admin_path.read_bytes()).hexdigest()
assert admin_sha == ADMIN_SHA256, f'admin-1 source changed: {admin_sha}'

data = json.loads((assets / 'source-nations.geojson').read_text())
labels = {n['name']: n for n in json.loads((assets / 'reference-labels.json').read_text())}
admin = json.loads(admin_path.read_text())['features']
admin_geoms = [make_valid(shape(f['geometry'])) for f in admin]
tree = STRtree(admin_geoms)

def polygon_parts(g):
    if g.is_empty: return []
    if g.geom_type == 'Polygon': return [g]
    return [p for q in getattr(g, 'geoms', []) for p in polygon_parts(q)]
def multi(g):
    return MultiPolygon([p for p in polygon_parts(make_valid(g)) if p.area > 1e-9])
def km2(g):
    return g.area * 111.32 ** 2 * math.cos(math.radians(g.representative_point().y))
def shared(a, b):
    return a.boundary.intersection(b.buffer(1e-7)).length
def admin_name(p):
    import unicodedata
    name = (p.get('name') or p.get('name_en') or p.get('gn_name') or 'Unnamed').strip()
    # Keep Latin/Latin Extended letters the UI font covers; fold anything else
    # (for example Vietnamese stacked diacritics) to its base letter.
    return ''.join(ch if ord(ch) <= 0x24F else unicodedata.normalize('NFKD', ch)[0] for ch in name)

def nation_provinces(g):
    """Real admin-1 pieces of one fictional nation, as [(geometry, name, (admin0, admin1 index))]."""
    pieces = []
    for i in sorted(tree.query(g, predicate='intersects')):
        piece = multi(g.intersection(admin_geoms[i]))
        if not piece.is_empty:
            p = admin[i]['properties']
            pieces.append([piece, admin_name(p), (p.get('admin') or '', int(i))])
    # The coarse national coastline extends past real admin-1 coverage in places.
    for gap in polygon_parts(make_valid(g.difference(unary_union([p[0] for p in pieces])))):
        if gap.area < 1e-10: continue
        k = max(range(len(pieces)), key=lambda k: (shared(gap, pieces[k][0]), -pieces[k][0].distance(gap)))
        pieces[k][0] = multi(unary_union([pieces[k][0], gap]))
    # Greedily fold small units and thin slivers (left where a real admin-1 unit
    # crosses a fictional border) into the neighbour with the longest shared border.
    def weak(p):
        a = km2(p)
        return a < MIN_KM2 or (4 * math.pi * p.area / p.length ** 2 < SLIVER and a < 4 * MIN_KM2)
    while len(pieces) > 1:
        small = [k for k, p in enumerate(pieces) if weak(p[0])]
        if not small: break
        k = min(small, key=lambda k: (km2(pieces[k][0]), k))
        piece, _, country = pieces[k]
        near = [j for j in range(len(pieces)) if j != k and pieces[j][0].distance(piece) < 1e-6]
        if not near:  # an island: attach it to the closest province instead
            near = [min((j for j in range(len(pieces)) if j != k), key=lambda j: (pieces[j][0].distance(piece), j))]
        j = max(near, key=lambda j: (pieces[j][2][0] == country[0], shared(piece, pieces[j][0]), -j))
        # The larger constituent keeps its name.
        if km2(piece) > km2(pieces[j][0]): pieces[j][1:] = pieces[k][1:]
        pieces[j][0] = multi(unary_union([pieces[j][0], piece]))
        pieces.pop(k)
    simplified = shapely.coverage_simplify([p[0] for p in pieces], TOLERANCE, simplify_boundary=False)
    return [(multi(s), name, country) for s, (_, name, country) in zip(simplified, pieces)]

def node(provinces):
    """Insert every vertex lying on another province's edge into that edge, so both
    sides of a shared (including national) border use identical integer segments."""
    CELL = 100_000
    # Independent clips can round the same border point to integers one or two
    # microdegrees apart; snap such clusters to one canonical vertex first.
    points = sorted({tuple(v) for p in provinces for g in p['geometry'] for r in g['rings'] for v in r})
    canonical = {}; buckets = {}
    for v in points:
        cx, cy = v[0] // 4, v[1] // 4
        match = next((c for dx in (-1, 0, 1) for dy in (-1, 0, 1) for c in buckets.get((cx + dx, cy + dy), ())
                      if abs(c[0] - v[0]) <= 2 and abs(c[1] - v[1]) <= 2), None)
        canonical[v] = match or v
        if match is None: buckets.setdefault((cx, cy), []).append(v)
    def clean(r):
        out = []
        for v in r:
            if not out or out[-1] != v: out.append(v)
        while len(out) > 1 and out[0] == out[-1]: out.pop()
        changed = True
        while changed and len(out) > 3:  # remove A-B-A spikes
            changed = False
            for i in range(len(out)):
                if out[i - 1] == out[(i + 1) % len(out)]:
                    j = (i + 1) % len(out)
                    for k in sorted({i, j}, reverse=True): out.pop(k)
                    changed = True; break
        return out
    for p in provinces:
        for g in p['geometry']:
            g['rings'] = [clean([list(canonical[tuple(v)]) for v in r]) for r in g['rings']]
    grid = {}
    for p in provinces:
        for g in p['geometry']:
            for r in g['rings']:
                for v in r: grid.setdefault((v[0] // CELL, v[1] // CELL), set()).add(tuple(v))
    inserted = 0
    for p in provinces:
        for g in p['geometry']:
            for ri, r in enumerate(g['rings']):
                out = []
                for a, b in zip(r, r[1:] + r[:1]):
                    out.append(a)
                    lo = (min(a[0], b[0]), min(a[1], b[1])); hi = (max(a[0], b[0]), max(a[1], b[1]))
                    length2 = (b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2
                    if length2 == 0: continue
                    found = []
                    for cx in range(lo[0] // CELL, hi[0] // CELL + 1):
                        for cy in range(lo[1] // CELL, hi[1] // CELL + 1):
                            for v in grid.get((cx, cy), ()):
                                if max(abs(v[0] - a[0]), abs(v[1] - a[1])) <= 2 or max(abs(v[0] - b[0]), abs(v[1] - b[1])) <= 2: continue
                                if not (lo[0] - 2 <= v[0] <= hi[0] + 2 and lo[1] - 2 <= v[1] <= hi[1] + 2): continue
                                cross = (b[0] - a[0]) * (v[1] - a[1]) - (b[1] - a[1]) * (v[0] - a[0])
                                if cross * cross > 4 * length2: continue  # more than 2 microdegrees off the edge
                                t = ((v[0] - a[0]) * (b[0] - a[0]) + (v[1] - a[1]) * (b[1] - a[1])) / length2
                                if 0 < t < 1: found.append((t, list(v)))
                    inserted += len(found)
                    out.extend(v for _, v in sorted(found))
                g['rings'][ri] = clean(out)
    return inserted

def region(g):
    return {'rings': [[[round(x * 1_000_000), round(y * 1_000_000)] for x, y in list(r.coords)[:-1]] for r in [g.exterior, *g.interiors]]}

# Flags and currencies are authored in the catalogue itself; carry them over.
previous = json.loads((assets / 'earth.json').read_text()) if (assets / 'earth.json').exists() else {'countries': []}
authored = {c['name']: {k: c[k] for k in ('flag', 'currency') if k in c} for c in previous['countries']}
features = []; provinces = []; names = {}
for ci, f in enumerate(data['features']):
    prop = f['properties'].copy(); name = prop['name']; g = make_valid(shape(f['geometry'])); label = labels[name]
    prop['name'] = 'Azania' if name == 'Capeland' else name
    anchor = Point(label['x'] / 5 - 180, 90 - label['y'] / 5)
    features.append(dict(name=prop['name'], **authored.get(prop['name'], {}), region=prop['region'], color=[int(prop['color'][i:i + 2], 16) for i in (1, 3, 5)], label=[anchor.x, anchor.y]))
    pieces = [(multi(g), prop['name'], ('', -1))] if name == 'Zanzibar' else nation_provinces(g)
    # The first province is the national freight hub (campaign_logistics links every
    # other province to it). Pick the most central one: least total centre distance,
    # in the same plain lon/lat metric that sets link travel days. The rest run north
    # to south, west to east, so IDs are stable for a given source.
    def centre(piece):
        return sorted(polygon_parts(piece[0]), key=lambda p: -p.area)[0].representative_point()
    def key(piece):
        pt = centre(piece)
        return (round(-pt.y, 3), round(pt.x, 3))
    centres = [centre(p) for p in pieces]
    hub = pieces[min(range(len(pieces)), key=lambda i: (round(sum(centres[i].distance(c) for c in centres), 6), key(pieces[i])))]
    pieces = [hub] + sorted((p for p in pieces if p is not hub), key=key)
    print(f'{prop["name"]:12} {len(pieces):4} provinces', flush=True)
    for geom, pname, country in pieces:
        parts = sorted(polygon_parts(geom), key=lambda p: -p.area); main = parts[0]; pt = main.representative_point()
        provinces.append(dict(id=len(provinces), name=pname, source=country, centre=(pt.x, pt.y), owner=ci, center=[round(pt.x * 25), round(-pt.y * 25)], geometry=[region(p) for p in parts], fertile=abs(pt.y) < 58 and not (12 < pt.y < 33 and -18 < pt.x < 57) and not (-32 < pt.y < -19 and 116 < pt.x < 140), iron_deposit=500000 if main.area > 8 else 0))
# Names identify settlements too, so make them unique. A real unit cut by a
# fictional border is named by direction from the whole unit's centre
# (`Alberta (north)`); distinct units sharing a name gain their real country
# (`Western, Fiji`); a number is the last resort.
for p in provinces: names.setdefault(p['name'], []).append(p)
for name, same in names.items():
    if len(same) < 2: continue
    units = {}
    for p in same: units.setdefault(p['source'][1], []).append(p)
    for index, pieces in units.items():
        if len(pieces) > 1 and index >= 0:
            whole = admin_geoms[index].representative_point()
            for p in pieces:
                dx = (p['centre'][0] - whole.x) * math.cos(math.radians(whole.y)); dy = p['centre'][1] - whole.y
                p['name'] = f"{name} ({('east' if dx > 0 else 'west') if abs(dx) > abs(dy) else ('north' if dy > 0 else 'south')})"
    if len(units) > 1:
        for p in same:
            if p['source'][0]: p['name'] = p['name'].replace(name, f"{name}, {p['source'][0]}", 1)
seen = {}
for p in provinces:
    seen[p['name']] = seen.get(p['name'], 0) + 1
    if seen[p['name']] > 1: p['name'] = f"{p['name']} {seen[p['name']]}"
for p in provinces: del p['source'], p['centre']
assert len({p['name'] for p in provinces}) == len(provinces)
inserted = node(provinces)
assert len(provinces) < 65535
for p in provinces:
    for g in p['geometry']:
        assert all(len(r) >= 3 for r in g['rings']), p['name']
        poly = shapely.Polygon(*[[(x / 1e6, y / 1e6) for x, y in r] for r in g['rings'][:1]], [[(x / 1e6, y / 1e6) for x, y in r] for r in g['rings'][1:]])
        assert poly.is_valid, f"invalid province polygon {p['id']} {p['name']}: {shapely.validation.explain_validity(poly)}"
# Source polygons include both enclaves as part of the Southern African state.
az = shape(data['features'][8]['geometry']); assert az.covers(Point(28.23, -29.61)) and az.covers(Point(31.47, -26.52))
assert len(features) == 34 and sum(f['region'] == 'Africa' for f in features) == 11
catalog = {'schema': 1, 'source': 'source-nations.geojson', 'countries': features, 'provinces': provinces}
(assets / 'earth.json').write_text(json.dumps(catalog, separators=(',', ':'), ensure_ascii=False))
(assets / 'provenance.json').write_text(json.dumps({
    'source_nations_sha256': hashlib.sha256((assets / 'source-nations.geojson').read_bytes()).hexdigest(),
    'terrain_jpeg_sha256': hashlib.sha256((assets / 'earth-terrain.jpg').read_bytes()).hexdigest(),
    'geography': 'User supplied Natural Earth/GSHHS-derived GeoJSON; original retained unchanged',
    'texture': 'Verified public-domain Natural Earth I raster; see earth-raster-provenance.json. The original HTML embedded image was used as a development reference only.',
    'normalization': 'Capeland renamed Azania per explicit world design; shape retained, including Lesotho and Eswatini.',
    'provinces': f'Natural Earth 1:10m admin-1 states/provinces v5.1.2 (public domain) clipped to the fictional national outlines. Units under {MIN_KM2} km2 and slivers (Polsby-Popper < {SLIVER}) merged into the longest-border neighbour; interior borders coverage-simplified at {TOLERANCE} degrees; national outlines unsimplified. Zanzibar retained as one multi-island province. Socioeconomic endowments remain provisional.',
    'admin1_url': ADMIN_URL,
    'admin1_sha256': admin_sha,
    'admin1_terms': 'https://www.naturalearthdata.com/about/terms-of-use/',
}, indent=2))
print(len(features), 'countries;', len(provinces), 'provinces;', sum(len(r) for p in provinces for g in p['geometry'] for r in g['rings']), 'vertices;', inserted, 'shared-border vertices noded')

# Extend the same offline import workflow with bounded regional datasets.
if '--regional' in sys.argv:
    import subprocess
    subprocess.run([sys.executable, str(root / 'scripts/prepare-region.py'), *[a for a in sys.argv[1:] if a != '--regional']], check=True)
