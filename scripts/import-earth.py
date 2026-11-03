"""Offline catalog preparation. Uses scripts/geography-requirements.txt; no Python at game runtime.
The supplied GeoJSON remains unchanged. Fixed 8-degree cells are provisional
province geography, with stable IDs independent of mutable national ownership.
"""
import json, hashlib, math
from pathlib import Path
from shapely.geometry import shape, box, mapping, Point, Polygon, MultiPolygon
from shapely import make_valid
root=Path(__file__).resolve().parents[1]; assets=root/'assets/world'
data=json.loads((assets/'source-nations.geojson').read_text())
labels={n['name']:n for n in json.loads((assets/'reference-labels.json').read_text())}
features=[]; provinces=[]
def polygon_parts(g):
 if g.geom_type=='Polygon': return [g]
 return [p for q in getattr(g,'geoms',[]) for p in polygon_parts(q)]
def region(g):
 return {'rings':[[[round(x*1_000_000),round(y*1_000_000)] for x,y in list(r.coords)[:-1]] for r in [g.exterior,*g.interiors]]}
for ci,f in enumerate(data['features']):
 prop=f['properties'].copy();name=prop['name']; g=make_valid(shape(f['geometry'])); label=labels[name]; prop['name']='Azania' if name=='Capeland' else name
 features.append(dict(name=prop['name'],region=prop['region'],color=[int(prop['color'][i:i+2],16) for i in (1,3,5)],label=[(label['x']/5-180),(90-label['y']/5)]))
 cells=[]
 if name=='Zanzibar': cells=[g]
 else:
  a,b,c,d=g.bounds
  for y in range(math.floor(b/8)*8,math.ceil(d/8)*8,8):
   for x in range(math.floor(a/8)*8,math.ceil(c/8)*8,8):
    clipped=make_valid(g.intersection(box(x,y,min(x+8,180),min(y+8,90))))
    parts=[p for p in polygon_parts(clipped) if p.area>0.00001]
    if parts: cells.append(MultiPolygon(parts))
 for i,cell in enumerate(cells):
  parts=sorted(polygon_parts(cell),key=lambda p:-p.area);main=parts[0]; pt=main.representative_point()
  provinces.append(dict(id=len(provinces),name=prop['name'] if name=='Zanzibar' else f"{prop['name']} {i+1:02}",owner=ci,center=[round(pt.x*25),round(-pt.y*25)],geometry=[region(p) for p in parts],fertile=abs(pt.y)<58 and not(12<pt.y<33 and -18<pt.x<57) and not(-32<pt.y<-19 and 116<pt.x<140),iron_deposit=500000 if main.area>8 else 0))
# Source polygons include both enclaves as part of the Southern African state.
az=shape(data['features'][8]['geometry']);assert az.covers(Point(28.23,-29.61)) and az.covers(Point(31.47,-26.52))
assert len(features)==34 and sum(f['region']=='Africa' for f in features)==11
catalog={'schema':1,'source':'source-nations.geojson','countries':features,'provinces':provinces}
(assets/'earth.json').write_text(json.dumps(catalog,separators=(',',':')))
(assets/'provenance.json').write_text(json.dumps({'source_nations_sha256':hashlib.sha256((assets/'source-nations.geojson').read_bytes()).hexdigest(),'terrain_jpeg_sha256':hashlib.sha256((assets/'earth-terrain.jpg').read_bytes()).hexdigest(),'geography':'User supplied Natural Earth/GSHHS-derived GeoJSON; original retained unchanged','texture':'Verified public-domain Natural Earth I raster; see earth-raster-provenance.json. The original HTML embedded image was used as a development reference only.','normalization':'Capeland renamed Azania per explicit world design; shape retained, including Lesotho and Eswatini.','provinces':'8-degree geographic grid intersections, Zanzibar retained as one multi-island province. Province names and socioeconomic endowments provisional.'},indent=2))
print(len(features),'countries;',len(provinces),'provinces;',sum(len(r) for p in provinces for g in p['geometry'] for r in g['rings']),'vertices')

# Extend the same offline import workflow with bounded regional datasets.
if '--regional' in __import__('sys').argv:
 import subprocess,sys
 subprocess.run([sys.executable,str(root/'scripts/prepare-region.py'),*[a for a in sys.argv[1:] if a!='--regional']],check=True)
