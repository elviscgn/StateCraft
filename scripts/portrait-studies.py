#!/usr/bin/env python3
"""Country-aligned fictional portrait briefs, non-destructive registration and review."""
import argparse
from datetime import datetime, timezone
import hashlib
import html
import json
from pathlib import Path
import re
import shutil
import zipfile
from PIL import Image, ImageDraw, ImageFont
ROOT=Path(__file__).resolve().parents[1];ART=ROOT/'assets/art';OUT=ROOT/'artifacts/art-review'
BASE=('Use case: stylized-concept. Asset type: original fictional civilian head-of-state portrait study for StateCraft, '
      'an industrial and geopolitical grand-strategy game on a fictional political Earth. '
      'Industrial atlas art direction matching the existing studies: refined restrained editorial oil/gouache portrait, '
      'convincing anatomy, natural skin texture and imperfections, subtle visible brushwork, no glossy photoreal render. '
      'Soft warm upper-left window light and a muted graphite/umber painted studio backdrop. '
      'Vertical 4:5 bust, shoulders visible, full head and hair comfortably inside frame with breathing room above. '
      'Eye level; face occupies the upper central half of the portrait, gaze near the viewer. '
      'This is one individual from a diverse fictional country, not a representative ethnic archetype. '
      'No resemblance to any real politician, actor or other identifiable public figure. '
      'No flags, insignia, medals, campaign symbols, text, watermark, glamour retouching, elaborate props or background scenery. '
      'Subject: ')
def read(p):return json.loads(p.read_text())
def write(p,value):
 temp=p.with_suffix(p.suffix+'.tmp');temp.write_text(json.dumps(value,indent=2,ensure_ascii=False)+'\n');temp.replace(p)
def slug(name):return re.sub('[^a-z0-9]+','-',name.lower()).strip('-')
def briefs():
 earth=ROOT/'assets/world/earth.json'
 countries=read(earth)['countries'] if earth.exists() else [{'name':c['country_name'],'flag':c['country_flag'],'region':c['region'],'label':c['map_label']} for c in read(ART/'portrait-scope.json')['countries']]
 subjects=read(ART/'portrait-subjects.json');manifest=read(ART/'manifest.json');existing={a['id'] for a in manifest['assets']}
 queue=[];scope=[]
 for c in countries:
  id=slug(c['name']);row={'id':id,'country_name':c['name'],'country_flag':c['flag'],'region':c['region'],'map_label':c['label'],'asset_id':'portrait/'+id,'canonical_officeholder':False}
  if c['name'] in subjects:
   row.update(subjects[c['name']]);row['prompt']=BASE+row['subject']
  else:assert row['asset_id'] in existing,c['name']
  scope.append(row)
  if row['asset_id'] not in existing:queue.append(row)
 write(ART/'portrait-scope.json',{'schema':1,'country_count':len(scope),'authority':'assets/world/earth.json; matched against main and Opus newer worktree on 2026-11-05','policy':'Original fictional visual studies. Character ages, ancestry, gender and wardrobe are art choices, not country demographics or assigned political leaders. No world-state changes.','countries':scope})
 write(ART/'portrait-generation-queue.json',queue)
 print(f'{len(scope)} countries; {len(queue)} portraits to generate')
 report()
def register(id,source,prompt_override=None):
 scope=read(ART/'portrait-scope.json');row=next(r for r in scope['countries'] if r['id']==id);source=Path(source)
 assert source.is_file() and source.suffix=='.png'
 attempts=ROOT/'artifacts/local/portrait-attempts';attempts.mkdir(parents=True,exist_ok=True)
 write(attempts/(id+'.json'),{'id':id,'tool_source':str(source),'prompt':prompt_override or row['prompt']})
 image=Image.open(source);assert image.width>=384 and image.height>=480
 assert .79<=image.width/image.height<=.81,'Expected a vertical 4:5 portrait without face distortion'
 manifest=read(ART/'manifest.json');assert row['asset_id'] not in {a['id'] for a in manifest['assets']},'Never overwrite accepted portraits'
 dest=ART/f'source/{id}-v1.png'
 assert not dest.exists(),'Never overwrite accepted source'
 shutil.copy2(source,dest)
 # The image-generation brief requests 4:5. Accepted 4:5 sources downsample directly;
 # the narrow tolerance permits source-size rounding with no crop of face or hair.
 image=image.convert('RGB').resize((384,480),Image.Resampling.LANCZOS);runtime=ART/f'portraits/{id}-v1.png';image.save(runtime,optimize=True)
 manifest['assets'].append({'id':row['asset_id'],'kind':'portrait','country_name':row['country_name'],'country_flag':row['country_flag'],'source':str(dest.relative_to(ART)),'source_sha256':hashlib.sha256(dest.read_bytes()).hexdigest(),'runtime':str(runtime.relative_to(ART)),'runtime_sha256':hashlib.sha256(runtime.read_bytes()).hexdigest(),'prompt':prompt_override or row['prompt'],'method':'OpenAI built-in image_gen; model version not exposed','created':datetime.now(timezone.utc).date().isoformat(),'status':'Fictional visual study; no canonical officeholder assigned; visual QA pending','rights':'Original generated StateCraft artwork; no real-person or third-party portrait supplied','study_age':row['age'],'study_gender':row['gender'],'canonical_officeholder':False})
 write(ART/'manifest.json',manifest);print('Saved portrait: '+row['country_name'])
def report():
 scope=read(ART/'portrait-scope.json');assets={a['id']:a for a in read(ART/'manifest.json')['assets']};rows=[]
 for c in scope['countries']:
  a=assets.get(c['asset_id']);rows.append({'country_name':c['country_name'],'id':c['id'],'region':c['region'],'art_status':'generated' if a else 'missing','asset_id':c['asset_id'] if a else None,'runtime':a['runtime'] if a else None,'canonical_officeholder':False})
 result={'countries':len(rows),'generated':sum(r['art_status']=='generated' for r in rows),'missing':sum(r['art_status']=='missing' for r in rows),'items':rows};write(ART/'portrait-coverage.json',result);print({k:v for k,v in result.items() if k!='items'})
def gallery():
 OUT.mkdir(parents=True,exist_ok=True);scope=read(ART/'portrait-scope.json');manifest=read(ART/'manifest.json');assets={a['id']:a for a in manifest['assets']};rows=[(c,assets.get(c['asset_id'])) for c in scope['countries']];ready=[(c,a) for c,a in rows if a]
 style='''<style>body{font-family:var(--font-sans);color:var(--foreground)}p,small{color:var(--muted-foreground)}p{font-size:13px;line-height:1.5}h2{font-size:18px}.controls{display:flex;gap:10px;flex-wrap:wrap;margin:12px 0}input,select{font:inherit;padding:8px;background:var(--card);color:var(--foreground);border:1px solid var(--border);border-radius:8px}.gallery{max-height:1100px;overflow:auto;display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:12px}figure{margin:0;background:var(--card);border:1px solid var(--border);border-radius:var(--radius);overflow:hidden}img{width:100%;aspect-ratio:4/5;object-fit:contain;display:block}figcaption{padding:10px;font-size:14px}small{display:block;font-size:11px;margin-top:4px}.pending{aspect-ratio:4/5;display:grid;place-items:center;color:var(--muted-foreground)}@media(max-width:500px){.gallery{grid-template-columns:repeat(2,minmax(0,1fr))}}</style>'''
 regions=list(dict.fromkeys(c['region'] for c,_ in rows));options='<option value="">All regions</option>'+''.join(f'<option>{html.escape(x)}</option>' for x in regions)
 parts=['<!doctype html><html><head><meta charset="utf-8">'+style+'</head><body><h2>StateCraft · fictional portrait studies</h2>',f'<p>{len(ready)} / {len(rows)} countries illustrated. Original fictional people; no canonical leaders assigned. Warm painted light, natural faces and contemporary civilian dress.</p><div class="controls"><input id="q" placeholder="Find a country" aria-label="Find a country"><select id="region" aria-label="Region">'+options+'</select></div><div class="gallery">']
 groups={}
 for c,a in rows:groups.setdefault(c['region'],[]).append((c,a))
 for group in groups.values():group.sort(key=lambda pair:pair[0]['id'] in ['zanzibar','nordmark'])
 display=[]
 while any(groups.values()):
  for group in groups.values():
   if group:display.append(group.pop(0))
 for c,a in display:
  picture=f'<img loading="lazy" src="{ART/a["runtime"]}" alt="Fictional portrait study for {html.escape(c["country_name"])}">' if a else '<div class="pending">Not generated yet</div>'
  age=a.get('study_age',c.get('age')) if a else c.get('age');age_text=f' · age {age}' if age else ''
  parts.append(f'<figure data-name="{html.escape(c["country_name"].lower())}" data-region="{html.escape(c["region"])}">{picture}<figcaption>{html.escape(c["country_name"])}<small>{html.escape(c["region"])}{age_text} · visual study</small></figcaption></figure>')
 parts.append('</div><script>function filter(){let q=document.getElementById("q").value.toLowerCase(),r=document.getElementById("region").value;document.querySelectorAll("figure").forEach(n=>n.hidden=!n.dataset.name.includes(q)||(r&&n.dataset.region!==r));document.querySelector(".gallery").scrollTop=0;}document.getElementById("q").oninput=filter;document.getElementById("region").onchange=filter;</script></body></html>')
 document=''.join(parts);(OUT/'portraits.html').write_text(document.replace(str(ART),'../../assets/art'));preview=ROOT/'artifacts/local/portrait-preview.html';preview.parent.mkdir(parents=True,exist_ok=True);preview.write_text(document)
 font=ImageFont.truetype(str(ROOT/'assets/fonts/work-sans-variable.ttf'),19);label=ImageFont.truetype(str(ROOT/'assets/fonts/work-sans-variable.ttf'),13)
 cols=6;w=200;h=300;sheet=Image.new('RGB',(cols*w,((len(ready)+cols-1)//cols)*h),(38,43,42));d=ImageDraw.Draw(sheet)
 for n,(c,a) in enumerate(ready):
  x=n%cols*w;y=n//cols*h;im=Image.open(ART/a['runtime']).convert('RGB').resize((192,240),Image.Resampling.LANCZOS);sheet.paste(im,(x+4,y));d.text((x+6,y+247),c['country_name'],font=font,fill=(235,229,212));d.text((x+6,y+273),c['region'],font=label,fill=(175,178,166))
 sheet.save(OUT/'StateCraft-portrait-studies.png',optimize=True);print('Built portrait gallery and sheet')
def export():
 report();coverage=read(ART/'portrait-coverage.json');assert coverage['missing']==0,'Complete the country scope before exporting'
 archive=ROOT/'artifacts/local/StateCraft-portrait-studies.zip';archive.parent.mkdir(parents=True,exist_ok=True)
 manifest=read(ART/'manifest.json');portrait_assets=[a for a in manifest['assets'] if a['kind']=='portrait']
 with zipfile.ZipFile(archive,'w',allowZip64=True) as z:
  for a in portrait_assets:
   for revision in [*a.get('previous_revisions',[]),a]:
    for key in ['source','runtime']:z.write(ART/revision[key],'assets/art/'+revision[key],compress_type=zipfile.ZIP_STORED)
  z.writestr('assets/art/manifest.json',json.dumps({'assets':portrait_assets},indent=2),compress_type=zipfile.ZIP_DEFLATED)
  for relative in ['assets/art/portrait-scope.json','assets/art/portrait-subjects.json','assets/art/portrait-coverage.json','assets/art/portrait-generation-queue.json','assets/art/portrait-qa.json','scripts/portrait-studies.py','scripts/art-requirements.txt','artifacts/art-review/portraits.html','artifacts/art-review/StateCraft-portrait-studies.png','docs/portrait-studies.md','assets/fonts/work-sans-variable.ttf','assets/fonts/worksans-OFL.txt','assets/fonts/work-sans-provenance.json']:
   p=ROOT/relative;z.write(p,relative,compress_type=zipfile.ZIP_STORED if p.suffix=='.png' else zipfile.ZIP_DEFLATED)
 print(f'Portrait archive: {archive.stat().st_size/1024/1024:.1f} MiB')
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('command',choices=['briefs','register','report','pending','gallery','export']);p.add_argument('--id');p.add_argument('--source');p.add_argument('--prompt');args=p.parse_args()
 if args.command=='briefs':briefs()
 elif args.command=='register':register(args.id,args.source,args.prompt)
 elif args.command=='report':report()
 elif args.command=='gallery':gallery()
 elif args.command=='export':export()
 else:
  existing={a['id'] for a in read(ART/'manifest.json')['assets']};print(json.dumps([c for c in read(ART/'portrait-generation-queue.json') if c['asset_id'] not in existing],indent=2))
