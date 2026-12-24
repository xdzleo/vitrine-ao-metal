"""Import the user's Hydra notification artwork/font. No artwork is invented.

Build-time only: fonttools+brotli, Pillow, PyMuPDF, and Microsoft's texconv.
The original SVG/PNG/WOFF2 bytes and their hashes are retained for comparison.
"""
from pathlib import Path
import argparse, hashlib, json, shutil, subprocess, sys
ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'artifacts/python-deps'))
from fontTools.ttLib import TTFont
from PIL import Image
import fitz

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('hydra', type=Path)
    args = parser.parse_args()
    out = ROOT / 'assets/notifications'
    original = out / 'originals'
    original.mkdir(parents=True, exist_ok=True)
    atlas = Image.new('RGBA', (512, 256))
    provenance = []
    for slot, name in enumerate(['trophy.svg', 'ellipses.png', 'xbox.svg']):
        source = args.hydra / 'src/renderer/src/assets/icons' / name
        data = source.read_bytes(); (original / name).write_bytes(data)
        provenance.append({'file': name, 'sha256': hashlib.sha256(data).hexdigest(), 'source': str(source.relative_to(args.hydra))})
        if name.endswith('.svg'):
            # currentColor is white in Hydra's Xbox chip, exactly as in its CSS.
            svg = data.replace(b'currentColor', b'#ffffff')
            document = fitz.open(stream=svg, filetype='svg')
            page = document[0]; pix = page.get_pixmap(matrix=fitz.Matrix(128/page.rect.width,128/page.rect.height),alpha=True)
            image = Image.frombytes('RGBa',(pix.width,pix.height),pix.samples).convert('RGBA')
        else:
            image = Image.open(source).convert('RGBA').resize((128,128),Image.Resampling.LANCZOS)
        atlas.paste(image,(slot*128,0))
    atlas.save(out / 'notification-art.png')
    fonts = args.hydra / 'node_modules/@fontsource/noto-sans'
    for weight in [400,700]:
        source = fonts / 'files' / f'noto-sans-latin-{weight}-normal.woff2'
        data = source.read_bytes(); (original/source.name).write_bytes(data)
        font = TTFont(source); font.flavor = None; font.save(out / f'NotoSans-{weight}.ttf')
        provenance.append({'file':source.name,'sha256':hashlib.sha256(data).hexdigest(),'source':str(source.relative_to(args.hydra))})
    shutil.copyfile(fonts/'LICENSE',out/'NotoSans-OFL.txt')
    work=ROOT/'artifacts/notification-art'; work.mkdir(parents=True,exist_ok=True)
    texconv=ROOT/'artifacts/controller-glyphs/texconv.exe'
    assert hashlib.sha256(texconv.read_bytes()).hexdigest()=='dcfdec10244e02cf5037fba089c55fb7e1326b1c8181742d77d15fa5cb5eef06'
    subprocess.run([str(texconv),'-nologo','-y','-m','1','-f','BC7_UNORM','-pmalpha','-bc','x','-nogpu','-o',str(work),str(out/'notification-art.png')],check=True)
    dds=(work/'notification-art.dds').read_bytes()
    assert len(dds[148:])==512*256
    (out/'notification-art.bc7').write_bytes(dds[148:])
    (out/'provenance.json').write_text(json.dumps({'repository':'https://github.com/xdzleo/Hydra-xbox-steam','theme':'hydra','artwork':provenance},indent=2)+'\n',encoding='utf-8')

if __name__=='__main__': main()
