"""Offline starting settlements: real city locations, populations scaled to the profiles.

WHERE people live: Natural Earth 10m Populated Places (public domain, 7,342 places),
assigned to the bundled Earth province containing each point. Within one province,
places closer than METRO_KM to a larger kept place are treated as the same metropolitan
area (Natural Earth lists suburbs and twin cities with overlapping metro populations).

HOW MANY: each country's total comes from assets/world/development-profiles.json, a
calibration reference. Kept places carry their Natural Earth metro population (pop_max),
scaled down if together they would exceed URBAN_CAP of the country total. The rest is
rural, split between provinces by fertile-weighted land area and by how many places
(including small ones) Natural Earth records there, a proxy for settled land.

Each province gets up to URBAN_PER_PROVINCE urban settlements and one rural settlement
standing for its villages and farms; a province without a listed place gets only the
rural one, at an interior point. Output: assets/world/settlements.json.

  python scripts/import-settlements.py --fetch   # download Natural Earth places once
  python scripts/import-settlements.py           # rebuild assets/world/settlements.json
"""
import hashlib, json, math, sys
from collections import defaultdict
from pathlib import Path
import numpy as np
from shapely.geometry import MultiPolygon, Point, Polygon
from shapely import STRtree

root = Path(__file__).resolve().parents[1]; assets = root / 'assets/world'
PLACES = root / '.cache/geography/ne/ne_10m_populated_places_simple.geojson'
PLACES_URL = ('https://raw.githubusercontent.com/nvkelso/natural-earth-vector/'
              'master/geojson/ne_10m_populated_places_simple.geojson')
PLACES_SHA256 = 'fd3fa867a320cbd5c5b6bb5bc550afeec2939fb2cef688e508007282a55ac42f'
METRO_KM = 30
URBAN_CAP = 0.85
URBAN_PER_PROVINCE = 6
RURAL_INFERTILE = 0.15   # an infertile province's land counts this much towards rural share

if not PLACES.exists():
    if '--fetch' not in sys.argv:
        raise SystemExit(f'Missing {PLACES}; run with --fetch once')
    import requests
    PLACES.parent.mkdir(parents=True, exist_ok=True)
    r = requests.get(PLACES_URL, timeout=300); r.raise_for_status(); PLACES.write_bytes(r.content)
assert hashlib.sha256(PLACES.read_bytes()).hexdigest() == PLACES_SHA256, 'Places source changed'

earth = json.loads((assets / 'earth.json').read_text())
profiles = {c['name']: c for c in json.loads((assets / 'development-profiles.json').read_text())['countries']}
countries = [c['name'] for c in earth['countries']]
provinces = earth['provinces']
shapes = [MultiPolygon([Polygon(np.array(g['rings'][0]) / 1e6, [np.array(r) / 1e6 for r in g['rings'][1:]])
                        for g in p['geometry']]) for p in provinces]
tree = STRtree(shapes)

def km(a, b):
    """Great-circle distance between (lon, lat) points."""
    la1, la2 = math.radians(a[1]), math.radians(b[1])
    h = math.sin((la2 - la1) / 2) ** 2 + math.cos(la1) * math.cos(la2) * math.sin(math.radians(b[0] - a[0]) / 2) ** 2
    return 12742 * math.asin(math.sqrt(h))

def area_km2(i):
    lat = shapes[i].centroid.y
    return shapes[i].area * 111.32 ** 2 * math.cos(math.radians(lat))

places = defaultdict(list)      # province -> [(pop, name, lon, lat)]
for f in json.loads(PLACES.read_text())['features']:
    p = f['properties']; lon, lat = p['longitude'], p['latitude']
    hit = tree.query(Point(lon, lat), predicate='within')
    if not len(hit):
        near = int(tree.nearest(Point(lon, lat)))
        if shapes[near].distance(Point(lon, lat)) > 0.1:
            continue            # islands and coasts outside the province mesh
        hit = [near]
    places[int(min(hit))].append((max(int(p['pop_max'] or 0), 0), p['nameascii'] or p['name'], lon, lat))

def interior(i):
    q = shapes[i].representative_point(); return q.x, q.y

out = []
for ci, name in enumerate(countries):
    owned = [i for i, p in enumerate(provinces) if p['owner'] == ci]
    target = profiles[name]['population']
    urban = {}                 # province -> kept [(pop, name, lon, lat)]
    for i in owned:
        kept = []
        for place in sorted(places[i], key=lambda q: (-q[0], q[1])):
            if all(km(place[2:], k[2:]) >= METRO_KM for k in kept):
                kept.append(place)
        urban[i] = kept[:URBAN_PER_PROVINCE]
    total_urban = sum(q[0] for i in owned for q in urban[i])
    scale = min(1.0, URBAN_CAP * target / total_urban) if total_urban else 0.0
    rural = target - sum(int(q[0] * scale) for i in owned for q in urban[i])
    fertile = {i: area_km2(i) * (1 if provinces[i]['fertile'] else RURAL_INFERTILE) for i in owned}
    count = {i: len(places[i]) for i in owned}
    fsum, csum = sum(fertile.values()) or 1, sum(count.values()) or 1
    weight = {i: 0.6 * fertile[i] / fsum + 0.4 * count[i] / csum for i in owned}
    wsum = sum(weight.values()) or 1
    shares = {i: int(rural * weight[i] / wsum) for i in owned}
    # Integer remainder goes to the heaviest provinces so the country total is exact.
    for i in sorted(owned, key=lambda i: (-weight[i], i))[: rural - sum(shares.values())]:
        shares[i] += 1
    for i in owned:
        for pop, pname, lon, lat in urban[i]:
            out.append({'province': i, 'name': pname, 'people': int(pop * scale),
                        'lon': round(lon, 4), 'lat': round(lat, 4), 'rural': False})
        # Rural settlement: named after the next listed place, placed away from cities.
        spare = [q for q in sorted(places[i], key=lambda q: (-q[0], q[1])) if q not in urban[i]]
        lon, lat = interior(i)
        rname = spare[0][1] if spare else provinces[i]['name']
        if spare and shapes[i].contains(Point(spare[0][2], spare[0][3])):
            lon, lat = spare[0][2], spare[0][3]
        out.append({'province': i, 'name': rname, 'people': shares[i],
                    'lon': round(lon, 4), 'lat': round(lat, 4), 'rural': True})
    got = sum(s['people'] for s in out if provinces[s['province']]['owner'] == ci)
    assert got == target, (name, got, target)

assert all(s['people'] >= 0 for s in out)
(assets / 'settlements.json').write_text(json.dumps({
    'source': 'Natural Earth 10m Populated Places (public domain), scaled to development-profiles.json',
    'source_sha256': PLACES_SHA256,
    'settlements': out}, separators=(',', ':')) + '\n')
by = defaultdict(int)
for s in out: by[countries[provinces[s['province']]['owner']]] += 1
print(len(out), 'settlements;', sum(not s['rural'] for s in out), 'urban')
big = sorted((s for s in out if not s['rural']), key=lambda s: -s['people'])[:12]
print([(s['name'], s['people'] // 1000) for s in big])
