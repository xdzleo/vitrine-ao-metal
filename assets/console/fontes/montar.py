"""Monta a letra da Tungsten a partir da Barlow (OFL), que fica fora do repositório.

    python montar.py <pasta com Barlow-Regular/Medium/SemiBold/Bold.ttf>

Três coisas que o GDI não faz sozinho: fica só o latim que a interface usa, os algarismos
viram os de largura fixa (a porcentagem do download não treme) e a família ganha nome
próprio, para não brigar com uma Barlow instalada no Windows.
"""
import sys, pathlib
from fontTools.ttLib import TTFont
from fontTools import subset

origem, destino = pathlib.Path(sys.argv[1]), pathlib.Path(__file__).parent
letras = list(range(0x20, 0x7f)) + list(range(0xa0, 0x100)) + [0x2026, 0x2022, 0x2014, 0x2013, 0x2018, 0x2019, 0x201c, 0x201d, 0x2122, 0x2192]
for peso in ("Regular", "Medium", "SemiBold", "Bold"):
    f = TTFont(origem / f"Barlow-{peso}.ttf")
    troca = {}
    for reg in f["GSUB"].table.FeatureList.FeatureRecord:
        if reg.FeatureTag == "tnum":
            for i in reg.Feature.LookupListIndex:
                for st in f["GSUB"].table.LookupList.Lookup[i].SubTable:
                    troca.update(getattr(getattr(st, "ExtSubTable", st), "mapping", {}))
    for tabela in f["cmap"].tables:
        for cod in range(0x30, 0x3a):
            if cod in tabela.cmap:
                tabela.cmap[cod] = troca.get(tabela.cmap[cod], tabela.cmap[cod])
    op = subset.Options(); op.layout_features = []; op.hinting = True; op.name_IDs = ["*"]; op.notdef_outline = True
    s = subset.Subsetter(op); s.populate(unicodes=letras); s.subset(f)
    familia = "Tungsten Sans" + ("" if peso in ("Regular", "Bold") else f" {peso}")
    estilo = peso if peso in ("Regular", "Bold") else "Regular"
    for r in list(f["name"].names):
        novo = {1: familia, 2: estilo, 3: f"{familia} {estilo}", 4: f"{familia} {estilo}", 6: f"TungstenSans-{peso}"}.get(r.nameID)
        if novo: r.string = novo
        elif r.nameID in (16, 17, 21, 22, 25): f["name"].names.remove(r)
    f.save(destino / f"tungsten-sans-{peso.lower()}.ttf")
    cm, hm = f.getBestCmap(), f["hmtx"]
    print(peso, familia, {hm[cm[c]][0] for c in range(0x30, 0x3a)}, (destino / f"tungsten-sans-{peso.lower()}.ttf").stat().st_size)
