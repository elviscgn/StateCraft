"""Offline global resource catalogue: real locations sized by real geological endowment.

WHERE minerals are: USGS Mineral Resources Data System (MRDS) records, assigned to the
bundled Earth province that contains them and merged into one site per (province,
commodity) at that province's most significant record (producers and large deposits
first). Each site's real country comes from Natural Earth admin-0 borders.

HOW MUCH: every commodity has the same world pool, split between real countries by
their reserves in USGS Mineral Commodity Summaries 2025 (or 20 years of their 2024
output where that is larger or no reserve is published), then between each country's
sites by development-weighted record counts. A producer with no site gets one inside
that country. The "other countries" share goes to sites in unlisted countries. Fuels
and uranium are not in MCS; their reserve shares and basin locations are authored
approximations in assets/world/energy-shares.json. African locations, which MRDS maps
sparsely, are added from assets/world/african-deposits.json, and named African
rare-earth deposits are sized by published resources (african-rare-earths.json).
Sites under 1/2000 of the world pool are dropped, except hand-checked ones.
Quantities are gameplay units comparable only within one commodity, NOT reserves.

  python scripts/import-resources.py --fetch   # download the MRDS CSV bundle once
  python scripts/import-resources.py           # rebuild assets/world/resource-sites.json

MCS2025_World_Data.csv (CC0, doi:10.5066/P13XCP3R) must be placed in
.cache/geography/mcs by hand; its download page is behind a browser check.
"""
import csv, hashlib, io, json, math, re, sys, zipfile
from collections import Counter, defaultdict
from pathlib import Path
import numpy as np
from shapely.geometry import Polygon, MultiPolygon, Point, shape
from shapely import STRtree, points, make_valid
from shapely.ops import nearest_points

root = Path(__file__).resolve().parents[1]; assets = root / 'assets/world'
cache = root / '.cache/geography'
MRDS_URL = 'https://mrdata.usgs.gov/mrds/mrds-csv.zip'
MRDS_SHA256 = '31be4baaa86b082787bc74989146183db21badf7157db39b3f0a6fe0b38a5477'
MCS_SHA256 = '4cf9adcc5add0f2271b073569635e49adc51392326ac5225bb9d644b1bb11e28'
ADMIN0 = cache / 'ne_10m_admin_0_countries.geojson'
zip_path = cache / 'mrds/mrds-csv.zip'; mcs_path = cache / 'mcs/MCS2025_World_Data.csv'
if not zip_path.exists():
    if '--fetch' not in sys.argv:
        raise SystemExit(f'Missing {zip_path}; run with --fetch once')
    import requests
    zip_path.parent.mkdir(parents=True, exist_ok=True)
    r = requests.get(MRDS_URL, timeout=300); r.raise_for_status(); zip_path.write_bytes(r.content)
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
assert sha(zip_path) == MRDS_SHA256, 'MRDS source changed'
assert mcs_path.exists(), f'Place MCS2025_World_Data.csv in {mcs_path.parent}'
assert sha(mcs_path) == MCS_SHA256, 'MCS source changed'

POOL = 1_000_000_000          # world gameplay units per commodity
KEEP = POOL // 2000           # smallest site kept
# MRDS commodity name -> ResourceType. Unmodelled commodities and fuels are skipped.
TYPES = {
    'Iron': 'IronOre', 'Copper': 'Copper', 'Graphite': 'Graphite', 'Silica': 'Silica',
    'Manganese': 'Manganese', 'Nickel': 'Nickel', 'Nickel Laterite': 'Nickel',
    'Cobalt': 'Cobalt', 'Aluminum': 'Bauxite', 'Magnesite': 'Magnesium',
    'Magnesium Compounds': 'Magnesium', 'Lead': 'Lead', 'Silver': 'Silver', 'Zinc': 'Zinc',
    'Niobium (Columbium)': 'Niobium', 'REE': 'RareEarths', 'Cerium': 'RareEarths',
    'Yttrium': 'RareEarths', 'Titanium': 'Titanium', 'Titanium-Heavy Minerals': 'Titanium',
    'Titanium-Ilmenite': 'Titanium', 'Titanium-Rutile': 'Titanium', 'Vanadium': 'Vanadium',
    'Gemstone': 'Gemstones', 'Semiprecious Gemstone': 'Gemstones', 'Diamond': 'Gemstones',
    'Sapphire': 'Gemstones', 'Ruby': 'Gemstones', 'Emerald': 'Gemstones',
    'Phosphorus-Phosphates': 'Phosphate', 'Lithium': 'Lithium', 'Gold': 'Gold',
    'Platinum': 'Platinum', 'Palladium': 'Platinum', 'PGE': 'Platinum', 'Chromium': 'Chromium',
    'Tantalum': 'Tantalum', 'Tin': 'Tin', 'Tungsten': 'Tungsten', 'Zirconium': 'Zirconium',
    'Fluorine-Fluorite': 'Fluorspar', 'Potassium': 'Potash', 'Potash': 'Potash',
}
# ResourceType -> (MCS commodity, TYPE prefixes); several prefixes are summed (titanium).
MCS = {
    'IronOre': ('Iron Ore', ['Mine production, iron content']),
    'Copper': ('Copper', ['Mine production, recoverable copper content']),
    'Graphite': ('Graphite', ['Mine production']),
    'Silica': ('Sand and gravel (industrial)', ['Mine production']),
    'Manganese': ('Manganese', ['Mine production']),
    'Nickel': ('Nickel', ['Mine production']),
    'Cobalt': ('Cobalt', ['Mine production']),
    'Bauxite': ('Bauxite', ['Mine production']),
    'Magnesium': ('Magnesium Compounds', ['Mine production']),
    'Lead': ('Lead', ['Mine production']), 'Silver': ('Silver', ['Mine production']),
    'Zinc': ('Zinc', ['Mine production']), 'Niobium': ('Niobium', ['Mine production']),
    'RareEarths': ('Rare earths', ['Mine production']),
    'Titanium': ('Titanium Mineral Concentrates', ['Mine production, ilmentite', 'Mine production, rutile']),
    'Vanadium': ('Vanadium', ['Mine production']),
    'Gemstones': ('Gemstones', ['Mine production']),
    'Phosphate': ('Phosphate rock', ['Mine production']),
    'Lithium': ('Lithium', ['Mine production']), 'Gold': ('Gold', ['mine production']),
    # MCS reports combined platinum-group reserves on the palladium row.
    'Platinum': ('Platinum-Group metals', ['Mine production, Palladium content']),
    'Chromium': ('Chromium', ['Mine production']), 'Tantalum': ('Tantalum', ['Mine production']),
    'Tin': ('Tin', ['Mine production']), 'Tungsten': ('Tungsten', ['Mine production']),
    'Zirconium': ('Zirconium and Hafnium', ['Mine production, zirconium']),
    'Fluorspar': ('Fluorspar', ['Mine production']), 'Potash': ('Potash', ['Mine production']),
}
ALIAS = {'Congo (Kinshasa)': 'Democratic Republic of the Congo',
         'Congo (Brazzaville)': 'Republic of the Congo', 'Burma': 'Myanmar',
         'Côte d’Ivoire': 'Ivory Coast', 'Korea, North': 'North Korea',
         'Korea, Republic of': 'South Korea', 'Tanzania': 'United Republic of Tanzania',
         'United States': 'United States of America', 'Serbia': 'Republic of Serbia'}
STATUS = {'Producer': 6, 'Past Producer': 3, 'Prospect': 2, 'Occurrence': 1, 'Unknown': 1}
SIZE = {'L': 4, 'M': 2}

# --- geography -------------------------------------------------------------------
catalog = json.loads((assets / 'earth.json').read_text())['provinces']
shapes = [MultiPolygon([Polygon(np.array(g['rings'][0]) / 1e6, [np.array(r) / 1e6 for r in g['rings'][1:]])
                        for g in p['geometry']]) for p in catalog]
provinces = STRtree(shapes)
admin = [(f['properties']['ADMIN'], make_valid(shape(f['geometry'])))
         for f in json.loads(ADMIN0.read_text())['features']]
countries = STRtree([g for _, g in admin]); admin_names = {n for n, _ in admin}
def country_at(x, y):
    p = Point(x, y); hit = countries.query(p, predicate='within')
    return admin[int(hit[0] if len(hit) else countries.nearest(p))][0]
def province_at(x, y):
    hit = provinces.query(Point(x, y), predicate='within')
    return int(min(hit)) if len(hit) else None
def onshore(x, y, label):
    """(x, y, province); a coastal point just offshore snaps into the nearest province."""
    province = province_at(x, y)
    if province is not None: return x, y, province
    q = Point(x, y); near = int(provinces.nearest(q))
    assert shapes[near].distance(q) < 2, label
    inner = nearest_points(shapes[near], q)[0].buffer(0.05).intersection(shapes[near]).representative_point()
    return inner.x, inner.y, near
def anchor(country):
    """A point inside the real country that also lies inside a game province."""
    geom = next(g for n, g in admin if n == country)
    for part in sorted(getattr(geom, 'geoms', [geom]), key=lambda g: -g.area):
        q = part.representative_point()
        if province_at(q.x, q.y) is not None:
            return q.x, q.y
    raise SystemExit(f'No province inside {country}')

# --- production shares -----------------------------------------------------------
def norm(c):
    c = c.replace('\xa0', ' ').strip()
    if c in ALIAS: return ALIAS[c]
    c = re.sub(r'\s*\(.*?\)|\s*\d+$', '', c).strip()
    return ALIAS.get(c, c)
def number(v):
    try: return float(v.replace(',', '').strip())
    except ValueError: return None
mcs_rows = list(csv.DictReader(open(mcs_path, encoding='utf-8-sig')))
# Endowment, not output: a country's base is its MCS 2024 reserve, or YEARS of its current
# output where that is larger or no reserve is published. Commodities without a world
# reserve total (silica, tantalum) stay on output. RES_UNIT converts a reserve figure to its row's production unit.
YEARS = 20
# Reserves in Mt (iron) and kt (vanadium); zirconium reserves are ZrO2, output is
# concentrate gross weight (about two-thirds ZrO2). Tantalum has no reserve data.
RES_UNIT = {'IronOre': 1000, 'Vanadium': 1000, 'Zirconium': 1.5}
def endowment(kind):
    commodity, prefixes = MCS[kind]
    rows = [r for r in mcs_rows if r['COMMODITY'].strip() == commodity
            and any(r['TYPE'].strip().startswith(p) for p in prefixes)]
    # Without a published world reserve (tantalum, silica) the listed reserves are a
    # few countries' figures, not a world picture: those commodities stay on output.
    world_reserve = any(norm(r['COUNTRY']).startswith('World total')
                        and number(r['RESERVES_2024'].strip().lstrip('>')) for r in rows)
    base = defaultdict(float)
    for r in rows:
        name = norm(r['COUNTRY'])
        if name.startswith('World total'): continue
        if name.lower().startswith('other countries'): name = '*other*'
        produced = number(r['PROD_EST_ 2024'])
        produced = number(r['PROD_2023']) if produced is None else produced
        reserve = number(r['RESERVES_2024'].strip().lstrip('>'))
        if not world_reserve: reserve = None
        base[name] += max((reserve or 0) * RES_UNIT.get(kind, 1), YEARS * (produced or 0))
    unknown = [c for c in base if c != '*other*' and c not in admin_names]
    assert not unknown, (kind, unknown)
    assert sum(base.values()) > 0, kind
    return dict(base)
shares = {}
for kind in MCS:
    base = endowment(kind); total = sum(base.values())
    shares[kind] = {c: v / total for c, v in base.items() if v > 0}
# --- rare earths: published resources for named deposits --------------------------
# Rare earths go one step further than other minerals: most large African deposits are
# unmined and absent from MCS reserves, so named deposits from african-rare-earths.json replace that base with
# their published geological resource. Reserves are a lower bound on resources, so
# countries without named deposits are understated; see docs/resource-atlas.md.
ree = json.loads((assets / 'african-rare-earths.json').read_text())
ree_base = endowment('RareEarths')
named_ree = defaultdict(float)
for d in ree['deposits']:
    assert d['country'] in admin_names, d['key']
    named_ree[d['country']] += d['contained_t'] or 0
ree_rest = {c: max(0.0, t - named_ree[c]) for c, t in ree_base.items()}
ree_total = sum(ree_rest.values()) + sum(named_ree.values())
shares['RareEarths'] = {c: t / ree_total for c, t in ree_rest.items() if t > 0}
energy = json.loads((assets / 'energy-shares.json').read_text())
basins = {}
for kind in ('CrudeOil', 'NaturalGas', 'Coal', 'Uranium'):
    total = sum(v[0] for v in energy[kind].values())   # reserve shares; omitted countries ignored
    shares[kind] = {c: v[0] / total for c, v in energy[kind].items()}
    basins[kind] = {c: v[1] for c, v in energy[kind].items()}
    assert all(c in admin_names for c in shares[kind]), kind

# --- MRDS sites ------------------------------------------------------------------
with zipfile.ZipFile(zip_path) as z:
    rows = list(csv.DictReader(io.TextIOWrapper(z.open('mrds.csv'), encoding='latin-1', newline='')))
records = []
for r in rows:
    status = STATUS.get(r['dev_stat'])
    if status is None or any(k in r['site_name'].lower() for k in ('plant', 'smelter', 'refinery')):
        continue
    try: x, y = float(r['longitude']), float(r['latitude'])
    except ValueError: continue
    major = {TYPES[k.strip()] for k in r['commod1'].split(',') if k.strip() in TYPES}
    minor = {TYPES[k.strip()] for k in (r['commod2'] + ',' + r['commod3']).split(',') if k.strip() in TYPES} - major
    if major or minor:
        records.append((x, y, r, major, minor, 2 * status * SIZE.get(r['prod_size'], 1)))
inside, hit = provinces.query(points([(x, y) for x, y, *_ in records]), predicate='within')
owner = {}
for i, p in zip(inside.tolist(), hit.tolist()):
    owner[i] = min(owner.get(i, p), p)
sites = {}
for i, (x, y, r, major, minor, weight) in enumerate(records):
    if i not in owner: continue
    for kind in major | minor:
        w = weight if kind in major else weight // 2
        s = sites.setdefault((owner[i], kind), dict(score=0, count=0, best=None))
        s['score'] += w; s['count'] += 1
        rank = (w, -int(r['dep_id']))
        if s['best'] is None or rank > s['best'][0]:
            s['best'] = (rank, x, y, r)
candidates = defaultdict(list)
for (province, kind), s in sorted(sites.items()):
    if kind not in shares: continue
    _, x, y, r = s['best']
    name = (r['site_name'].strip() or catalog[province]['name'])[:60]
    if s['count'] > 1: name += f" and {s['count'] - 1} sites"
    candidates[kind].append(dict(
        id=f"mrds-area:{r['dep_id']}:{kind}", name=name, x=x, y=y, province=province,
        country=country_at(x, y), score=s['score'], source_id=r['dep_id'], source_url=r['url']))
for kind, by_country in basins.items():
    for country, entries in by_country.items():
        for title, x, y, weight in entries:
            x, y, province = onshore(x, y, (kind, title))
            candidates[kind].append(dict(
                id=f"basin:{kind}:{title}", name=title, x=x, y=y, province=province,
                country=country, score=weight, source_id='energy-shares-v1', source_url=''))

# Hand-checked African deposits: where each country's endowment lies (not how much).
africa = json.loads((assets / 'african-deposits.json').read_text())
for title, kind, country, x, y, tier in africa['deposits']:
    assert kind in shares and kind not in basins, (title, kind)
    assert country_at(x, y) == country, (title, country_at(x, y))
    x, y, province = onshore(x, y, title)
    slug = re.sub(r'[^a-z0-9]+', '-', title.lower()).strip('-')
    candidates[kind].append(dict(
        id=f"{africa['source_id']}:{slug}:{kind}", name=title, x=x, y=y, province=province,
        country=country, score=africa['tiers'][tier], source_id=africa['source_id'],
        source_url=africa['reference']))
HANDCHECKED = {africa['source_id'], 'energy-shares-v1'}

# --- allocation ------------------------------------------------------------------
deposits, anchored, lost = [], [], Counter()
for kind, share in shares.items():
    pool = list(candidates[kind]) if kind not in basins else [c for c in candidates[kind] if c['id'].startswith('basin:')]
    by_country = defaultdict(list)
    for c in pool: by_country[c['country']].append(c)
    other = [c for country, group in by_country.items() if country not in share for c in group]
    for country, fraction in share.items():
        if country == '*other*':
            group = other
        else:
            group = by_country.get(country)
            if not group:   # a real producer with no mapped site: place one inside it
                x, y = anchor(country); province = province_at(x, y)
                group = [dict(id=f"mcs-2025:{kind}:{country}", name=f"{catalog[province]['name']} mines",
                              x=x, y=y, province=province, country=country, score=1,
                              source_id='mcs-2025', source_url='https://doi.org/10.5066/P13XCP3R')]
                pool += group; anchored.append(f'{kind}:{country}')
        if not group:
            lost[kind] += fraction; continue
        total = sum(c['score'] for c in group)
        for c in group:
            c['quantity'] = c.get('quantity', 0) + round(POOL * fraction * c['score'] / total)
    for c in pool:
        q = c.get('quantity', 0)
        if q < KEEP and not (c['source_id'] in HANDCHECKED and q > 0): continue
        seed = int.from_bytes(hashlib.sha256(c['id'].encode()).digest()[:8], 'little')
        deposits.append(dict(
            id=c['id'], name=c['name'], position=[round(c['x'] * 1e6), round(c['y'] * 1e6)],
            resource_type=kind, quantity=q, quality=350 + (seed >> 12) % 551,
            extraction_difficulty=250 + (seed >> 24) % 601, discovery='Reported',
            province=c['province'], source_id=c['source_id'], source_url=c['source_url']))
# Named African rare-earth deposits, sized by contained oxide in their published resource.
DIFFICULTY = {'phosphogypsum stack': 150, 'ionic clay': 250, 'weathered carbonatite': 400,
              'hard-rock carbonatite': 500, 'heavy-REE xenotime dykes': 600,
              'monazite vein underground': 650}
for d in ree['deposits']:
    x, y = d['lon'], d['lat']
    assert country_at(x, y) == d['country'], (d['key'], country_at(x, y))
    province = province_at(x, y); assert province is not None, d['key']
    contained = d['contained_t']
    grade = d['grade_pct'] or 0.5
    quality = round(100 + 900 * math.log(grade / 0.05) / math.log(60 / 0.05))
    deposits.append(dict(
        id=f"{ree['source_id']}:{d['key']}",
        name=f"{d['name']} ({d['composition'].split(',')[0]})",
        position=[round(x * 1e6), round(y * 1e6)], resource_type='RareEarths',
        # An unquantified occurrence gets the smallest catalogue size, nothing more.
        quantity=max(1, round(POOL * contained / ree_total)) if contained else KEEP,
        quality=min(1000, max(100, quality)), extraction_difficulty=DIFFICULTY[d['style']],
        discovery='Proven' if d['reserve_t'] else 'Surveyed' if contained else 'Reported',
        province=province, source_id=ree['source_id'], source_url=d['source_url']))
# One site per (province, commodity): basins or anchors sharing a province merge into the
# largest; a named geological deposit stays the representative site of its province.
merged, named_in = {}, {}
# Named and hand-checked sites name the merged site ahead of larger MRDS areas.
rank = lambda d: 0 if d['source_id'] == ree['source_id'] else 1 if d['source_id'] in HANDCHECKED else 2
for d in sorted(deposits, key=lambda d: (rank(d), -d['quantity'], d['id'])):
    key = (d['province'], d['resource_type'])
    if d['source_id'] == ree['source_id']:   # each named deposit keeps its own grade and site
        merged[d['id']] = d; named_in.setdefault(key, d); continue
    target = named_in.get(key) or merged.get(key)
    if target: target['quantity'] += d['quantity']
    else: merged[key] = d
deposits = sorted(merged.values(), key=lambda d: (d['province'], d['id']))
iron = Counter()
for d in deposits:
    if d['resource_type'] == 'IronOre': iron[d['province']] += d['quantity']
assert max(iron.values()) <= 1_000_000_000 and all(d['quantity'] <= 1_000_000_000 for d in deposits)
assert len({d['id'] for d in deposits}) == len(deposits) and all(0 < len(d['name']) <= 80 for d in deposits)
out = dict(
    sources=[dict(title='Mineral Resources Data System (MRDS), U.S. Geological Survey', url=MRDS_URL,
                  sha256=MRDS_SHA256, terms='USGS public domain', role='mineral site locations'),
             dict(title='USGS Mineral Commodity Summaries 2025, world production', doi='10.5066/P13XCP3R',
                  file='MCS2025_World_Data.csv', sha256=MCS_SHA256, terms='CC0 1.0',
                  role='country reserves (and 2024 mine production where reserves are missing)'),
             dict(title='StateCraft energy-shares.json (authored approximation)',
                  role='oil, gas, coal and uranium reserve shares and basin locations'),
             dict(title='StateCraft african-deposits.json (authored, hand-checked locations)',
                  url=africa['reference'], role='major African mine and deposit locations'),
             dict(title='StateCraft african-rare-earths.json (published resource estimates, cited per deposit)',
                  role='named African rare-earth deposits and their contained oxide')],
    estimates=f'Each commodity has a world pool of {POOL} gameplay units split by country endowment: '
              f'MCS reserves, or {YEARS} years of output where larger or unreported; authored reserve '
              f'shares for fuels; published resources for named African rare-earth deposits. Sites under '
              f'{KEEP} are dropped unless hand-checked. Units compare only within one commodity. Discovery: Proven = '
              f'declared ore reserve, Surveyed = defined resource only, Reported = occurrence or estimate.',
    deposits=deposits)
(assets / 'resource-sites.json').write_text(json.dumps(out, separators=(',', ':')))
print(len(deposits), 'sites; anchored producers:', len(anchored), '; unplaced share:',
      {k: round(v, 3) for k, v in lost.items() if v > 0.001})
print(Counter(d['resource_type'] for d in deposits).most_common())
print('rare earths, Mt TREO basis:', round(ree_total / 1e6, 1), '; named African:', round(sum(named_ree.values()) / 1e6, 1))
