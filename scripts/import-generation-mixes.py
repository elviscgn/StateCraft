"""Build an offline 2023 Ember mix subset from a downloaded CSV (no runtime network).
Usage: python3 scripts/import-generation-mixes.py path/to/release_generation_yearly_global.csv
The mapping is an authored proxy for fictional territories, weighted by generation.
"""
import csv,json,hashlib,sys
from pathlib import Path
from decimal import Decimal
mapping={
'Zanzibar':['Tanzania (the United Republic of)'],'Swahilia':['Tanzania (the United Republic of)','Kenya','Uganda'],'Nubia':['Egypt','Sudan','Ethiopia'],
'Congo':['Congo (DRC)','Congo'],'Sahelia':['Nigeria','Niger','Mali','Ghana'],
'Zambezia':['Zambia','Zimbabwe','Mozambique','Malawi'],'Angola':['Angola'],'Kalaharia':['Namibia','Botswana'],
'Azania':['South Africa'],'Madagascar':['Madagascar'],'Maghreb':['Algeria','Morocco','Tunisia','Libya'],
'Anatolia':['Türkiye'],'Arabia':['Saudi Arabia','United Arab Emirates'],'Persiara':['Iran'],'Hindustan':['India','Pakistan','Bangladesh'],
'Turkestan':['Kazakhstan','Uzbekistan'],'Siberia':['Russia'],'Eastasia':['China'],'Mekong':['Thailand','Viet Nam','Myanmar','Cambodia','Lao PDR'],
'Nusantara':['Indonesia','Malaysia','The Philippines'],'Albiora':['United Kingdom','Ireland'],'Iberonne':['France','Spain','Portugal'],
'Rhenmark':['Germany','Poland','Netherlands','Belgium'],'Nordmark':['Norway','Sweden','Finland','Denmark'],
'Danubria':['Romania','Hungary','Bulgaria','Greece'],'Borealia':['Canada'],'Cascadia':['United States'],
'Laurentia':['United States'],'Meso-Cariba':['Mexico','Cuba'],'Andesia':['Chile','Peru','Colombia'],
'Amazonia':['Brazil'],'Pampasia':['Argentina','Uruguay'],'Australis':['Australia'],'Moanara':['New Zealand']}

source = Path(sys.argv[1])
rows = [r for r in csv.DictReader(source.open()) if r['Year'] == '2023']
countries = {}
for name, areas in mapping.items():
    quantities = [Decimal(0)] * 5
    for area in areas:
        fuels = {r['Electricity source']: Decimal(r['Generation (TWh)'] or '0') for r in rows if r['Area'] == area}
        assert 'Total generation' in fuels, area
        four = [fuels.get(f, Decimal(0)) for f in ['Coal','Gas','Solar','Wind']]
        other = max(Decimal(0), fuels['Total generation'] - sum(four))
        quantities = [a+b for a,b in zip(quantities, four+[other])]
    total = sum(quantities)
    shares = [int(q * 1000 / total) for q in quantities]
    # Stable largest remainder: preserve an exact 1,000 permille total.
    order = sorted(range(5), key=lambda i: (-(quantities[i]*1000/total-shares[i]),i))
    for i in order[:1000-sum(shares)]: shares[i] += 1
    countries[name] = {'areas': areas, 'permille': shares}
output = {
    'source': 'Ember Yearly Electricity Data',
    'url': 'https://ember-energy.org/data/yearly-electricity-data/',
    'download': 'https://files.ember-energy.org/public-downloads/generation/outputs/release_generation_yearly_global.csv',
    'licence': 'CC-BY-4.0', 'retrieved': '2026-11-06', 'year': 2023,
    'source_sha256': hashlib.sha256(source.read_bytes()).hexdigest(),
    'order': ['coal','gas','solar','wind','other'],
    'note': 'Authored territorial proxies weighted by observed electricity generation, not exact fictional-boundary statistics. Both US territories use the US mix; Zanzibar uses Tanzania. Other includes nuclear, hydro, bioenergy, other renewables and other fossil; retained as inherited untyped generation, never relabelled solar/wind.',
    'countries': countries,
}
root = Path(__file__).resolve().parents[1]
(root/'assets/world/generation-mixes.json').write_text(json.dumps(output, indent=2)+'\n')
