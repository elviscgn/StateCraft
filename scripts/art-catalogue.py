#!/usr/bin/env python3
"""2D catalogue reconciliation, source registration and coverage. Never runs Rust."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import shutil
from PIL import Image
ROOT=Path(__file__).resolve().parents[1]; ART=ROOT/'assets/art'
BASE=('Use case: stylized-concept. Asset type: original StateCraft strategy-game economic inventory icon. '
      'Industrial atlas art direction: restrained hand-painted gouache realism, convincing functional objects and observed materials, '
      'confident large shapes readable at 40 pixels, no glossy loot illustration. Warm upper-left diffuse light, muted ochre, '
      'charcoal, blue-grey and ivory; subtle painterly surface without distracting strokes. '
      'One coherent item grouping, entire subject fully inside the central 76% of a square composition. '
      'Genuine transparent background. No text, labels, numerals, borders, badges, flags, insignia, brands, watermark, scenery or people. '
      'No glow, exaggerated shine or unnecessary decoration. Subject: ')

def write(path,value):
    temp=path.with_suffix(path.suffix+'.tmp')
    temp.write_text(json.dumps(value,indent=2,ensure_ascii=False)+'\n')
    temp.replace(path)
def load(path):return json.loads(path.read_text())
def reconcile():
    draft=load(ART/'reference/statecraft_catalogue_119_draft.json')
    removed={'clay','stone','rice','potatoes'}; merged={'hydraulic-systems':'mechanical-components'}
    held={'milk','cheese'};explicit={'furniture','household-appliances','cooking-oil','clothing'}
    subjects=dict(line.split('|',1) for line in (ART/'item-subjects.txt').read_text().splitlines() if line)
    reuse={'iron-ore':'good/iron-ore','steel':'good/steel','wheat':'good/grain'}
    rows=[]
    for original in draft['items']:
        row=dict(original);id=row['id']; row['historical_id']=id
        row['design_status']='removed' if id in removed else 'merged' if id in merged else 'needs-decision' if id in held else 'explicitly-retained' if id in explicit else 'retained-draft'
        row['merge_into']=merged.get(id);row['art_asset']=reuse.get(id)
        row['dependency_questions']=[x for x in row['recipe'] if x in ['Clay','Stone','Milk','Hydraulic systems']]
        if id not in removed and id not in merged and id not in held:
            row['art_brief']=BASE+subjects[id] if id in subjects else None
            assert row['art_brief'] or row['art_asset'],id
        rows.append(row)
    original_by_name={i['name']:i['id'] for i in draft['items']}
    edges=[]
    for edge in draft['edges']:
        e=dict(edge);e['source_id']=original_by_name.get(e['source']);e['target_id']=original_by_name.get(e['target'])
        e['requires_design_review']=bool(e['source_id'] in removed|held|set(merged) or e['target_id'] in removed|held|set(merged))
        edges.append(e)
    write(ART/'catalogue.json',{'schema':1,'status':'Reconciled historical art scope; not a final 104-item economic specification','historical_count':119,'retained_count':114,'ready_for_art':112,'held_for_decision':['milk','cheese'],'target_104_gap':10,'items':rows,'historical_edges':edges,'rules':'Relationships preserved from reference, flagged rather than silently rewritten. Hydraulics visual brief included in mechanical components.'})
    # Round-robin across all 12 sectors, so each production wave covers the full scope.
    groups={}
    for row in rows:
        if row.get('art_brief') and not row.get('art_asset'):groups.setdefault(row['category'],[]).append(row)
    queue=[]
    while any(groups.values()):
        for group in groups.values():
            if group:
                row=group.pop(0);queue.append({'id':row['id'],'name':row['name'],'category':row['category'],'prompt':row['art_brief']})
    write(ART/'generation-queue.json',queue)
    print(f'Reconciled: {len(rows)} historical; 114 retained, 112 ready, 2 held; {len(queue)} new icon briefs')
    report()

def register(id,source,prompt_override=None):
    queue={x['id']:x for x in load(ART/'generation-queue.json')};row=dict(queue[id])
    if prompt_override: row['prompt']=prompt_override
    source=Path(source); assert source.is_file() and source.suffix=='.png'
    attempts=ART/'generation-attempts'; attempts.mkdir(exist_ok=True)
    write(attempts/(id+'.json'),{'id':id,'tool_source':str(source),'prompt':row['prompt']})
    image=Image.open(source).convert('RGBA');assert image.getextrema()[3][0]==0,'True alpha required'
    destination=ART/f'source/{id}-v1.png'
    if destination.exists():
        assert destination.read_bytes()==source.read_bytes(),f'Will not overwrite accepted source {destination}'
    else:shutil.copy2(source,destination)
    image=image.crop(image.getbbox());image.thumbnail((224,224),Image.Resampling.LANCZOS)
    canvas=Image.new('RGBA',(256,256));canvas.alpha_composite(image,((256-image.width)//2,(256-image.height)//2))
    runtime=ART/f'goods/{id}-v1.png';canvas.save(runtime,optimize=True)
    manifest=load(ART/'manifest.json');asset_id=f'catalogue/{id}'
    assert asset_id not in [a['id'] for a in manifest['assets']],id
    manifest['assets'].append({'id':asset_id,'catalogue_id':id,'kind':'good','source':str(destination.relative_to(ART)),'source_sha256':hashlib.sha256(destination.read_bytes()).hexdigest(),'runtime':str(runtime.relative_to(ART)),'runtime_sha256':hashlib.sha256(runtime.read_bytes()).hexdigest(),'prompt':row['prompt'],'method':'OpenAI built-in image_gen; model version not exposed','created':'2026-11-05','status':'generated; contact-sheet QA pending','rights':'Original generated StateCraft artwork; no third-party reference images supplied'})
    write(ART/'manifest.json',manifest)
    print(f'Saved {id}')

def report():
    cat=load(ART/'catalogue.json');manifest=load(ART/'manifest.json');assets={a['id']:a for a in manifest['assets']};coverage=[]
    for row in cat['items']:
        binding=row.get('art_asset') or 'catalogue/'+row['id'];a=assets.get(binding)
        status='excluded' if row['design_status'] in ['removed','merged'] else 'held' if row['design_status']=='needs-decision' else 'generated' if a else 'missing'
        coverage.append({'id':row['id'],'name':row['name'],'sector':row['category'],'design_status':row['design_status'],'art_status':status,'asset_id':binding if a else None,'runtime':a['runtime'] if a else None,'dependency_questions':row['dependency_questions']})
    write(ART/'coverage.json',{'summary':dict(Counter(r['art_status'] for r in coverage)),'items':coverage})
    print(Counter(r['art_status'] for r in coverage))

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('command',choices=['reconcile','register','report','pending']);p.add_argument('--id');p.add_argument('--source');p.add_argument('--prompt');args=p.parse_args()
    if args.command=='reconcile':reconcile()
    elif args.command=='register':register(args.id,args.source,args.prompt)
    elif args.command=='pending':
        done={a['id'] for a in load(ART/'manifest.json')['assets']}
        print(json.dumps([r for r in load(ART/'generation-queue.json') if 'catalogue/'+r['id'] not in done],indent=2))
    else:report()
