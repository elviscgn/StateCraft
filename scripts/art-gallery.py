#!/usr/bin/env python3
"""Build offline browsable artwork review and compact QA contact sheets."""
from collections import defaultdict
import html
import json
from pathlib import Path
from PIL import Image,ImageDraw,ImageFont
ROOT=Path(__file__).resolve().parents[1];ART=ROOT/'assets/art';OUT=ROOT/'artifacts/art-review';OUT.mkdir(parents=True,exist_ok=True)
manifest=json.loads((ART/'manifest.json').read_text());assets={a['id']:a for a in manifest['assets']};cat=json.loads((ART/'catalogue.json').read_text())
sectors=defaultdict(list)
for row in cat['items']:
 if row['design_status'] in ['removed','merged']:continue
 asset=assets.get(row.get('art_asset') or 'catalogue/'+row['id']);sectors[row['category']].append((row,asset))
css='''<style>body{font-family:var(--font-sans);color:var(--foreground)}h2{font-size:17px;margin:24px 0 12px}p,small{color:var(--muted-foreground);font-size:13px}.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(110px,1fr));gap:8px}figure{margin:0;background:var(--card);border:1px solid var(--border);border-radius:var(--radius);overflow:hidden}img{display:block;width:100%;aspect-ratio:1;object-fit:contain;background:#282d2c}.missing{height:110px;display:grid;place-items:center;color:var(--muted-foreground);font-size:12px}figcaption{padding:9px;font-size:12px}small{display:block;font-size:11px;margin-top:3px}.portraits{display:grid;grid-template-columns:1fr 1fr;gap:12px}.portraits img{aspect-ratio:4/5}button{font:inherit;padding:6px 12px;background:var(--card);color:var(--foreground);border:1px solid var(--border);border-radius:8px;cursor:pointer}body.light img{background:#eee5d6}body.compact .grid{grid-template-columns:repeat(auto-fit,minmax(65px,1fr))}body.compact .grid img{height:64px}input,select{font:inherit;padding:8px;max-width:100%;background:var(--card);color:var(--foreground);border:1px solid var(--border);border-radius:8px}.sectors{max-height:700px;overflow:auto;padding-right:5px}.controls{display:flex;gap:8px;flex-wrap:wrap;margin:12px 0}</style>'''
parts=['<!doctype html><html><head><meta charset="utf-8">'+css+'</head><body>', '<h2>StateCraft · industrial atlas</h2><p>Reconciled historical draft. Artwork scope is not a frozen 104-item economy. No 3D assets.</p><div class="controls"><input id="search" placeholder="Find an item" aria-label="Find an item"><button onclick="document.body.classList.toggle(\'light\')">Light / dark backing</button><button onclick="document.body.classList.toggle(\'compact\')">Small-icon review</button></div>']
options='<option value="">All sectors</option>'+''.join(f'<option>{html.escape(sector)}</option>' for sector in sectors)
parts.append('<label style="display:block;margin:10px 0">Browse sector <select id="sector">'+options+'</select></label><div class="sectors">')
ready=0;missing=0
for sector,rows in sectors.items():
 parts.append('<section data-sector="'+html.escape(sector)+'"><h2>'+html.escape(sector)+'</h2><div class="grid">')
 accepted=[]
 for row,asset in rows:
  status='Dairy decision pending' if row['design_status']=='needs-decision' else 'Not generated yet'
  if asset:
   ready+=1;accepted.append((row,asset));body=f'<img loading="lazy" alt="{html.escape(row["name"])}" src="{ART/asset["runtime"]}">'
  else:
   missing+=1;body=f'<div class="missing">{status}</div>'
  parts.append(f'<figure data-name="{html.escape(row["name"].lower())}">{body}<figcaption>{html.escape(row["name"])}<small>{row["id"]}</small></figcaption></figure>')
 parts.append('</div></section>')
 if accepted:
  columns=6;cell=150;sheet=Image.new('RGB',(columns*cell,((len(accepted)+columns-1)//columns)*185),(38,43,42));draw=ImageDraw.Draw(sheet)
  try:font=ImageFont.truetype(str(ROOT/'assets/fonts/work-sans-variable.ttf'),14)
  except OSError:font=ImageFont.load_default()
  for n,(row,a) in enumerate(accepted):
   x=n%columns*cell;y=n//columns*185;im=Image.open(ART/a['runtime']).convert('RGBA');im.thumbnail((136,136),Image.Resampling.LANCZOS);sheet.paste(im,(x+(cell-im.width)//2,y+5),im);words=row['name'].split();lines=['']
   for word in words:
    trial=(lines[-1]+' '+word).strip()
    if draw.textlength(trial,font=font)>140 and lines[-1]:lines.append(word)
    else:lines[-1]=trial
   for offset,line in enumerate(lines):draw.text((x+5,y+145+offset*17),line,font=font,fill=(233,227,213))
  key=sector.lower().replace(' & ','-').replace(' ','-');sheet.save(OUT/f'qa-{key}.png',optimize=True)
parts.append('</div>')
parts.append('<h2>Fictional portrait studies</h2><p><a href="portraits.html">Open the full country portrait collection</a></p><div class="portraits">')
for key in ['zanzibar','nordmark']:
 portrait_runtime=assets['portrait/'+key]['runtime']
 parts.append(f'<figure><img src="{ART/portrait_runtime}"><figcaption>{key.title()}<small>Visual study · no canonical officeholder assigned</small></figcaption></figure>')
parts.append('</div><script>function filter(){let q=document.getElementById("search").value.toLowerCase(),s=document.getElementById("sector").value;document.querySelectorAll("[data-name]").forEach(n=>n.hidden=!n.dataset.name.includes(q));document.querySelectorAll("[data-sector]").forEach(n=>n.hidden=(s&&n.dataset.sector!==s)||!n.querySelector("figure:not([hidden])"));document.querySelector(".sectors").scrollTop=0;}document.getElementById("search").oninput=filter;document.getElementById("sector").onchange=filter;</script></body></html>')
parts.insert(2,f'<p><strong>{ready} / 112</strong> retained draft entries have artwork. Milk and Cheese remain held; five removals/merges are excluded. Scroll the sector gallery below.</p>')
document=''.join(parts)
preview=ROOT/'artifacts/local/art-preview.html'
preview.parent.mkdir(parents=True,exist_ok=True)
preview.write_text(document)
(OUT/'gallery.html').write_text(document.replace(str(ART),'../../assets/art'));print(f'Gallery: {ready} artwork bindings, {missing} unfilled/held entries')
# Lightweight sheet for checking the entire batch at actual UI scale.
rows=[(r,a) for group in sectors.values() for r,a in group if a];sheet=Image.new('RGB',(720,((len(rows)+7)//8)*88),(38,43,42));draw=ImageDraw.Draw(sheet)
for n,(r,a) in enumerate(rows):
 x=n%8*90;y=n//8*88;im=Image.open(ART/a['runtime']).convert('RGBA');im.thumbnail((40,40),Image.Resampling.LANCZOS);sheet.paste(im,(x+25,y+5),im);draw.text((x+3,y+50),r['name'][:14],fill=(235,229,215))
sheet.save(OUT/'qa-40px.png',optimize=True)
