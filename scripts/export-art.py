#!/usr/bin/env python3
"""Export the 2D library and a presentation sheet, without build artefacts."""
import json
from pathlib import Path
import zipfile
from PIL import Image, ImageDraw, ImageFont
ROOT=Path(__file__).resolve().parents[1];ART=ROOT/'assets/art';OUT=ROOT/'artifacts/art-review';OUT.mkdir(parents=True,exist_ok=True)
cat=json.loads((ART/'catalogue.json').read_text());manifest=json.loads((ART/'manifest.json').read_text());assets={a['id']:a for a in manifest['assets']};sectors={}
for row in cat['items']:
 if row['design_status'] in ['removed','merged','needs-decision']:continue
 asset=assets.get(row.get('art_asset') or 'catalogue/'+row['id'])
 if not asset:raise SystemExit('Cannot export an incomplete ready-for-art catalogue: '+row['id'])
 sectors.setdefault(row['category'],[]).append((row,asset))
fontpath=ROOT/'assets/fonts/work-sans-variable.ttf';font=ImageFont.truetype(str(fontpath),17);heading=ImageFont.truetype(str(fontpath),25);title=ImageFont.truetype(str(fontpath),37)
columns=8;cell=160;rowheight=184;height=125+sum(48+((len(rows)+columns-1)//columns)*rowheight for rows in sectors.values())+55
sheet=Image.new('RGB',(1280,height),(38,43,42));d=ImageDraw.Draw(sheet);d.text((25,18),'STATECRAFT  /  INDUSTRIAL ATLAS',font=title,fill=(237,228,207));d.text((27,70),'112 retained-draft item illustrations · 12 sectors · original generated artwork',font=font,fill=(179,178,164));top=125
for sector,rows in sectors.items():
 d.text((22,top),sector,font=heading,fill=(213,183,129));top+=48
 for n,(row,a) in enumerate(rows):
  x=n%columns*cell;y=top+n//columns*rowheight;im=Image.open(ART/a['runtime']).convert('RGBA');im.thumbnail((140,140),Image.Resampling.LANCZOS);sheet.paste(im,(x+(cell-im.width)//2,y),im)
  words=row['name'].split();lines=['']
  for word in words:
   trial=(lines[-1]+' '+word).strip()
   if d.textlength(trial,font=font)>150 and lines[-1]:lines.append(word)
   else:lines[-1]=trial
  for offset,line in enumerate(lines):d.text((x+7,y+141+offset*19),line,font=font,fill=(235,229,212))
 top+=((len(rows)+columns-1)//columns)*rowheight
d.text((25,height-36),'Historical art scope, not a frozen 104-item economy. Milk and Cheese remain held for a dairy decision.',font=font,fill=(179,178,164));sheet.save(OUT/'StateCraft-item-atlas.png',optimize=True)
archive=ROOT/'artifacts/local/StateCraft-2D-art-library.zip'
archive.parent.mkdir(parents=True,exist_ok=True)
with zipfile.ZipFile(archive,'w',allowZip64=True) as z:
 for p in sorted(ART.rglob('*')):
  if not p.is_file() or p.name=='.DS_Store' or p.suffix=='.tmp' or p.name=='recovery-candidates.json':continue
  if 'generation-attempts' in p.parts:continue
  z.write(p,str(p.relative_to(ROOT)),compress_type=zipfile.ZIP_STORED if p.suffix=='.png' else zipfile.ZIP_DEFLATED)
 for relative in ['docs/asset-pipeline.md','docs/catalogue-decisions.md','scripts/art-catalogue.py','scripts/art-gallery.py','scripts/export-art.py','scripts/build-art.py','scripts/check-art.py','scripts/art-requirements.txt','artifacts/art-review/gallery.html','artifacts/art-review/StateCraft-item-atlas.png','artifacts/art-review/qa-40px.png']:
  p=ROOT/relative;z.write(p,relative,compress_type=zipfile.ZIP_STORED if p.suffix=='.png' else zipfile.ZIP_DEFLATED)
 # Include the expanded portrait tools/review when that collection exists.
 for relative in ['docs/portrait-studies.md','scripts/portrait-studies.py','artifacts/art-review/portraits.html','artifacts/art-review/StateCraft-portrait-studies.png']:
  p=ROOT/relative
  if p.exists():z.write(p,relative,compress_type=zipfile.ZIP_STORED if p.suffix=='.png' else zipfile.ZIP_DEFLATED)
 # Include font used by the offline review/export scripts with its licence/provenance.
 for relative in ['assets/fonts/work-sans-variable.ttf','assets/fonts/worksans-OFL.txt','assets/fonts/work-sans-provenance.json']:
  z.write(ROOT/relative,relative,compress_type=zipfile.ZIP_DEFLATED)
print(f'Exported {archive} ({archive.stat().st_size/1024/1024:.1f} MiB)')
