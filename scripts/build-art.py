#!/usr/bin/env python3
"""Offline deterministic image derivatives and provenance checks. Requires Pillow."""
import hashlib
import json
from pathlib import Path
from PIL import Image
ROOT = Path(__file__).resolve().parents[1]
ART = ROOT / 'assets/art'

def main():
    manifest = json.loads((ART / 'manifest.json').read_text())
    for asset in manifest['assets']:
        source = ART / asset['source']
        assert hashlib.sha256(source.read_bytes()).hexdigest() == asset['source_sha256'], source
        with Image.open(source) as image:
            image = image.convert('RGBA' if asset['kind'] == 'good' else 'RGB')
            if asset['kind'] == 'good':
                assert image.getextrema()[3][0] == 0, 'Goods require actual alpha'
                # Normalize occupied area; never key out colour or repaint generated art.
                image = image.crop(image.getbbox())
                image.thumbnail((224, 224), Image.Resampling.LANCZOS)
                canvas = Image.new('RGBA', (256, 256))
                canvas.alpha_composite(image, ((256-image.width)//2, (256-image.height)//2))
                image = canvas
            else:
                image = image.resize((384, 480), Image.Resampling.LANCZOS)
            image.save(ART / asset['runtime'], optimize=True)
        asset['runtime_sha256'] = hashlib.sha256((ART / asset['runtime']).read_bytes()).hexdigest()
    (ART / 'manifest.json').write_text(json.dumps(manifest, indent=2)+'\n')
    print(f"Verified and built {len(manifest['assets'])} assets")

if __name__ == '__main__':
    main()
