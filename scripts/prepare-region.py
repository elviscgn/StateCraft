"""Bounded extension of StateCraft's Earth importer. No downloads at game runtime.
Use --fetch to populate the tile cache; --offline rebuilds from cached windows.
Requires the pinned packages in scripts/geography-requirements.txt.
"""
import argparse,hashlib,json,math,xml.etree.ElementTree as ET
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
import numpy as np
import rasterio
from rasterio.enums import Resampling
from shapely.geometry import Polygon,MultiPolygon
from shapely import contains_xy
import requests
ROOT=Path(__file__).resolve().parents[1]
P=argparse.ArgumentParser();P.add_argument('--cache',type=Path,default=ROOT/'.cache/geography');P.add_argument('--fetch',action='store_true');P.add_argument('--offline',action='store_true');A=P.parse_args()
CACHE=A.cache;CACHE.mkdir(parents=True,exist_ok=True);OUT=ROOT/'assets/world/east-africa';OUT.mkdir(parents=True,exist_ok=True)
WEST,SOUTH,EAST,NORTH=36,-9,41,-3
PPD=256; W,H=(EAST-WEST)*PPD,(NORTH-SOUTH)*PPD
# The verified public-domain global reference replaces the unverified embedded JPEG.
import zipfile
from PIL import Image
def sha(p):
 with p.open('rb') as stream:return hashlib.file_digest(stream,'sha256').hexdigest()
archive=CACHE/'natural-earth.zip'
if not archive.exists():
 if not A.fetch or A.offline:raise RuntimeError('Missing Natural Earth source cache')
 with requests.get('https://naciscdn.org/naturalearth/50m/raster/NE1_50M_SR_W.zip',stream=True,timeout=45) as r:
  r.raise_for_status()
  with archive.open('wb') as f:
   for chunk in r.iter_content(1024*1024):f.write(chunk)
with zipfile.ZipFile(archive) as z:tiff=next(n for n in z.namelist() if n.endswith('.tif'))
with rasterio.Env(GDAL_CACHEMAX=32*1024*1024):
 with rasterio.open(f'zip://{archive}!{tiff}') as d:rgb=d.read(out_shape=(3,900,1800),resampling=Resampling.bilinear).transpose(1,2,0)
Image.fromarray(rgb.astype('u1')).save(ROOT/'assets/world/earth-terrain.jpg',quality=92)
# Tiny colour reference for feathering the regional perimeter into the global map.
rgb=np.asarray(Image.open(ROOT/'assets/world/earth-terrain.jpg').convert('RGB'))
rgb[463:497,1078:1107].tofile(OUT/'global-edge.rgb')
(ROOT/'assets/world/earth-raster-provenance.json').write_text(json.dumps(dict(dataset='Natural Earth I 1:50m shaded relief with water, v3.2.0',url='https://naciscdn.org/naturalearth/50m/raster/NE1_50M_SR_W.zip',licence='Public domain',terms='https://www.naturalearthdata.com/about/terms-of-use/',archive_sha256=sha(archive),output_sha256=hashlib.sha256((ROOT/'assets/world/earth-terrain.jpg').read_bytes()).hexdigest(),processing='GDAL bounded-cache resampling to 1800x900; JPEG quality 92'),indent=2))
sources=[]
def window(url,key,side,method):
 path=CACHE/(key+'.npy')
 if not path.exists():
  if not A.fetch or A.offline:raise RuntimeError(f'Missing cached window {key}; use --fetch')
  with rasterio.Env(GDAL_DISABLE_READDIR_ON_OPEN='EMPTY_DIR',CPL_VSIL_CURL_ALLOWED_EXTENSIONS='.tif',GDAL_HTTP_TIMEOUT='35',GDAL_CACHEMAX=32*1024*1024):
   with rasterio.open(url) as d:
    a=d.read(1,out_shape=(side,side),resampling=method,masked=True).filled(0)
    np.save(path,a)
  print('cached',key,flush=True)
 return np.load(path),dict(url=url,sha256_sample=sha(path),sample_shape=[side,side])
def dem(tile):
 lon,lat=tile;key=f'Copernicus_DSM_COG_30_S{-lat:02}_00_E{lon:03}_00_DEM'
 url=f'https://copernicus-dem-90m.s3.amazonaws.com/{key}/{key}.tif'
 # Pure ocean tiles are absent in the land DEM catalog. Their absence is checked
 # against S3's object response, never substituted for other network/data errors.
 try:a,src=window(url,key,PPD,Resampling.average)
 except rasterio.errors.RasterioIOError:
  if A.fetch and not A.offline and requests.head(url,timeout=20).status_code==404:
   a=np.zeros((PPD,PPD),dtype=np.float32);np.save(CACHE/(key+'.npy'),a);src=dict(url=url,coverage='ocean tile absent',sha256_sample=sha(CACHE/(key+'.npy')),sample_shape=[PPD,PPD])
  else:raise
 return lon,lat,a,src
height=np.zeros((H,W),dtype='<i2')
with ThreadPoolExecutor(max_workers=2) as ex:
 for lon,lat,a,src in ex.map(dem,[(x,y) for y in range(SOUTH,NORTH) for x in range(WEST,EAST)]):
  y=(NORTH-lat-1)*PPD;x=(lon-WEST)*PPD;height[y:y+PPD,x:x+PPD]=np.clip(np.rint(a),-32767,32767).astype('<i2');sources.append(src)
landcover=np.zeros((H,W),dtype='u1')
for lat in [-9,-6]:
 for lon in [36,39]:
  key=f'ESA_WorldCover_10m_2021_v200_S{-lat:02}E{lon:03}_Map'
  url=f'https://esa-worldcover.s3.eu-central-1.amazonaws.com/v200/2021/map/{key}.tif'
  a,src=window(url,key,PPD*3,Resampling.mode);sources.append(src)
  y=(NORTH-lat-3)*PPD;x=(lon-WEST)*PPD;nx=min(PPD*3,W-x)
  landcover[y:y+PPD*3,x:x+nx]=a[:,:nx]
# WorldCover's open-ocean nodata cells in this coastal window have zero DEM.
# Fail on missing land coverage rather than silently treating it as farmland.
assert np.all(height[landcover==0]==0), 'Unclassified cells contain land relief'
landcover[landcover==0]=80
# Surface heights in water are always zero; DSM forest/building heights are
# retained on land. This is a surface model, not surveyed bare-earth ground.
height[landcover==80]=0
height.tofile(OUT/'height.i16');landcover.tofile(OUT/'landcover.u8')
# Geographic province lookup stores province identity, never current owner.
catalog=json.loads((ROOT/'assets/world/earth.json').read_text());xx,yy=np.meshgrid(WEST+(np.arange(W)+.5)/PPD,NORTH-(np.arange(H)+.5)/PPD)
province=np.full((H,W),65535,dtype='<u2')
for p in catalog['provinces']:
 parts=[Polygon(np.array(g['rings'][0])/1e6,[np.array(r)/1e6 for r in g['rings'][1:]]) for g in p['geometry']];g=MultiPolygon(parts)
 lo,la,hi,ha=g.bounds
 if hi<WEST or lo>EAST or ha<SOUTH or la>NORTH:continue
 province[contains_xy(g,xx,yy)]=p['id']
province.tofile(OUT/'province.u16')
xml=CACHE/'usgs-mrds.gml'
url='https://mrdata.usgs.gov/services/wfs/mrds';params={'service':'WFS','version':'1.0.0','request':'GetFeature','typeName':'ms:mrds','bbox':f'{WEST},{SOUTH},{EAST},{NORTH}','srsName':'EPSG:4326','maxFeatures':'10000','outputFormat':'GML2'}
if not xml.exists():
 if not A.fetch or A.offline:raise RuntimeError('Missing USGS source cache')
 r=requests.get(url,params=params,timeout=45);r.raise_for_status();xml.write_bytes(r.content)
ns={'m':'http://mapserver.gis.umn.edu/mapserver','g':'http://www.opengis.net/gml'}
records=ET.parse(xml).findall('.//m:mrds',ns);assert 0<len(records)<10000
TYPES={'FE':'IronOre','CU':'Copper','GRF':'Graphite','SIL':'Silica','MN':'Manganese','NI':'Nickel','CO':'Cobalt','AL':'Bauxite','MG':'Magnesium','PB':'Lead','AG':'Silver','ZN':'Zinc','NB':'Niobium','REE':'RareEarths','TH':'Thorium','TI':'Titanium','TI_M':'Titanium','V':'Vanadium','GEM':'Gemstones','P':'Phosphate'}
deposits=[]
for f in records:
 def get(k):return f.findtext('m:'+k,default='',namespaces=ns)
 name=get('site_name')
 if any(k in name.lower() for k in ['plant','smelter','refinery']):continue
 coords=f.find('.//g:Point/g:coordinates',ns).text;x,y=map(float,coords.split(',')); ix=min(W-1,max(0,int((x-WEST)*PPD)));iy=min(H-1,max(0,int((NORTH-y)*PPD)));pid=int(province[iy,ix]);
 if pid==65535:continue
 seen=set()
 for code in get('code_list').split():
  kind=TYPES.get(code)
  if not kind or kind in seen:continue
  seen.add(kind); ident=f"mrds:{get('dep_id')}:{kind}";seed=int.from_bytes(hashlib.sha256(ident.encode()).digest()[:8],'little')
  deposits.append(dict(id=ident,name=name,position=[round(x*1e6),round(y*1e6)],resource_type=kind,quantity=100000+seed%900001,quality=350+(seed>>12)%551,extraction_difficulty=250+(seed>>24)%601,discovery='Reported',province=pid,source_id=get('dep_id'),source_url=get('url')))
deposits.sort(key=lambda d:d['id']);(OUT/'deposits.json').write_text(json.dumps(deposits,indent=2))
(OUT/'mrds-source.gml').write_bytes(xml.read_bytes())
manifest=dict(schema=1,bounds=[WEST,SOUTH,EAST,NORTH],width=W,height=H,samples_per_degree=PPD,layout='row-major north-to-south; height signed little-endian i16 metres; landcover ESA classes, open-ocean nodata normalized to water (80); province little-endian u16, 65535 = unassigned',datasets=sources,geology=dict(url=url,query=params,sha256=sha(xml),record_count=len(records),deposit_count=len(deposits),filter='Processing plants excluded. Multiple commodities may share one occurrence.'),estimates='Deposit quantities, grade/quality and difficulty are deterministic gameplay estimates, NOT USGS measured reserves or assay values. Source point locations/commodities are retained.',credits=['Copernicus DEM GLO-90; see ../licenses/Copernicus-GLO90-license.pdf','© ESA WorldCover project 2021 / Contains modified Copernicus Sentinel data (2021) processed by ESA WorldCover consortium; CC BY 4.0; https://doi.org/10.5281/zenodo.7254221','Mineral Resources Data System, U.S. Geological Survey; USGS public-domain data policy; source occurrence URLs retained'],outputs={p.name:sha(p) for p in sorted(OUT.iterdir()) if p.name!='manifest.json' and p.suffix in ['.i16','.u8','.u16','.json','.gml','.rgb']})
(OUT/'manifest.json').write_text(json.dumps(manifest,indent=2));print('prepared',W,H,'samples;',len(deposits),'deposits',flush=True)
