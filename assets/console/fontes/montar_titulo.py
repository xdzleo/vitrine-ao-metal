"""Monta a letra dos títulos do tema Matrix a partir da Chakra Petch (OFL), que fica fora do
repositório: só o latim que a interface usa, com nome próprio, como em `montar.py`.

    python montar_titulo.py <pasta com ChakraPetch-SemiBold/Bold.ttf>

Cada peso vira uma família de um peso só: o GDI não inventa negrito em cima dela.
"""
import pathlib
import sys

from fontTools import subset
from fontTools.ttLib import TTFont

origem, destino = pathlib.Path(sys.argv[1]), pathlib.Path(__file__).parent
letras = list(range(0x20, 0x7f)) + list(range(0xa0, 0x100)) + [0x2026, 0x2022, 0x2014, 0x2013, 0x2018, 0x2019, 0x201c, 0x201d, 0x2122, 0x2192]
for peso, familia, arquivo in (("SemiBold", "Vitrine Titulo", "titulo-media.ttf"), ("Bold", "Vitrine Titulo Forte", "titulo-forte.ttf")):
    f = TTFont(origem / f"ChakraPetch-{peso}.ttf")
    op = subset.Options()
    op.layout_features = []
    op.hinting = True
    op.name_IDs = ["*"]
    op.notdef_outline = True
    s = subset.Subsetter(op)
    s.populate(unicodes=letras)
    s.subset(f)
    for r in list(f["name"].names):
        novo = {1: familia, 2: "Regular", 3: familia, 4: familia, 6: familia.replace(" ", "")}.get(r.nameID)
        if novo:
            r.string = novo
        elif r.nameID in (16, 17, 21, 22, 25):
            f["name"].names.remove(r)
    # A mesma altura de linha da Tungsten Sans: as duas letras se apoiam na mesma base.
    f["hhea"].ascent, f["hhea"].descent, f["hhea"].lineGap = 1000, -200, 0
    f["OS/2"].sTypoAscender, f["OS/2"].sTypoDescender, f["OS/2"].sTypoLineGap = 1000, -200, 0
    f["OS/2"].usWinAscent, f["OS/2"].usWinDescent = 1112, 249
    f["OS/2"].usWeightClass = 400
    f["OS/2"].fsSelection = 0x40
    f["head"].macStyle = 0
    f.save(destino / arquivo)
    cm = f.getBestCmap()
    print(familia, len(cm), "letras", (destino / arquivo).stat().st_size, "bytes; faltam:", [hex(c) for c in letras if c not in cm])
