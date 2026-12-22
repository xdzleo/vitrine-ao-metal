"""Monta as duas letras do tema PS5ish a partir da Open Sans variável (OFL), que fica fora do
repositório.

    python montar_ps.py <OpenSans[wdth,wght].ttf>

A letra do PS5 é a SST, da Sony, que não pode ir aqui. A Open Sans é a mais parecida das
livres. Aqui ela ganha o "g" de um andar só (`salt`), os pesos 325 e 640, e as PROPORÇÕES
medidas na tela do console em 4K (`MEDIDAS`): a largura de cada letra, as folgas dos lados e
até onde as hastes sobem e descem. O desenho continua sendo o da Open Sans. As cópias têm nome
próprio, para não brigar com uma Open Sans instalada no Windows, e só o latim que a interface usa.
"""
import sys, pathlib
from fontTools.ttLib import TTFont
from fontTools import subset
from fontTools.varLib import instancer

# Por letra, em milésimos do corpo: a largura da tinta, a folga da esquerda e a da
# direita. As que não apareceram na tela seguem as parentes (`PARENTES`).
MEDIDAS = {
    "a": (412, 53, 75), "b": (461, 87, 58), "c": (378, 61, 36), "d": (461, 52, 91), "e": (447, 51, 58), "f": (354, -1, -47), "g": (459, 62, 86), "h": (423, 80, 89),
    "k": (388, 79, 3), "l": (58, 85, 92), "m": (750, 86, 75), "n": (423, 86, 80), "o": (477, 54, 59), "p": (459, 89, 57), "r": (247, 86, 7), "s": (342, 52, 62),
    "t": (286, 18, 31), "u": (413, 88, 90), "v": (465, 14, 6), "w": (726, 31, 27), "x": (440, 19, 18), "y": (461, 21, 7), "z": (389, 45, 46), "q": (461, 53, 90),
    "A": (631, 6, -2), "B": (449, 102, 54), "C": (510, 70, 29), "D": (540, 79, 51), "E": (391, 98, 47), "F": (372, 99, 39), "H": (496, 84, 105), "I": (58, 99, 100),
    "L": (373, 99, 5), "M": (668, 98, 96), "N": (503, 97, 84), "O": (609, 61, 66), "P": (452, 97, 43), "R": (489, 93, 25), "S": (426, 58, 40), "T": (503, 9, 15),
    "U": (515, 86, 83), "W": (843, 39, 32), "0": (503, 34, 34), "1": (240, 95, 236), "2": (441, 65, 65), "3": (439, 66, 66), "4": (507, 32, 32), "5": (431, 70, 70),
    "6": (473, 49, 49), "7": (430, 70, 70), "8": (497, 37, 37), "9": (496, 38, 38), ".": (72, 88, 97), ",": (108, 59, 94), "#": (496, 43, 44), "/": (368, 13, 14),
    "@": (832, 63, 64), "[": (147, 79, 37), "]": (147, 40, 79),
}
PARENTES = {"G": "C", "Q": "O", "K": "R", "V": "A", "X": "A", "Y": "T", "Z": "T"}
# Onde as hastes param (a Open Sans, o console): em cima, embaixo e as maiúsculas redondas.
SOBE, DESCE, BAIXAS = (760, 730), (-240, -194), 0.987
REDONDAS = "COSGQ023456789"


def normais(pts, fins):
    """A direção para fora em cada ponto do contorno, pelos vizinhos."""
    fora, de = [(0.0, 0.0)] * len(pts), 0
    for fim in fins:
        n = fim - de + 1
        c = pts[de:fim + 1]
        for i in range(n):
            soma = [0.0, 0.0]
            for a, b in ((c[i - 1], c[i]), (c[i], c[(i + 1) % n])):
                dx, dy = b[0] - a[0], b[1] - a[1]
                m = (dx * dx + dy * dy) ** 0.5
                if m: soma[0] -= dy / m; soma[1] += dx / m
            m = max(abs(soma[0]), abs(soma[1]), 1e-6)
            fora[de + i] = (soma[0] / m, soma[1] / m)
        de = fim + 1
    return fora


def proporcoes(f, base):
    """Leva as letras às medidas do console sem afinar nem engrossar os traços. Na forte valem
    as mesmas mudanças, na proporção da fina (`base`)."""
    from fontTools.ttLib.tables._g_l_y_f import GlyphCoordinates
    u, glyf, hmtx, cmap = f["head"].unitsPerEm, f["glyf"], f["hmtx"], f.getBestCmap()
    mil = u / 1000
    haste = (lambda g: g.xMax - g.xMin)(glyf[cmap[ord("l")]])
    antes, meio = {}, {}
    for ch in [chr(c) for c in cmap if chr(c).isascii()]:
        g = glyf[cmap[ord(ch)]]
        if g.numberOfContours > 0: antes[ch] = (g.xMin / mil, g.xMax / mil, hmtx[cmap[ord(ch)]][0] / mil)
    b = base or antes
    alvo = {}
    for ch, (x0, x1, passo) in antes.items():
        m = MEDIDAS.get(ch)
        if ch in PARENTES:
            r = MEDIDAS[PARENTES[ch]]; p = b[PARENTES[ch]]
            k = r[0] / (p[1] - p[0])
            m = ((b[ch][1] - b[ch][0]) * k, b[ch][0] * k, (b[ch][2] - b[ch][1]) * k)
        if not m: continue
        # Na fina, a medida; na forte, a mesma diferença.
        larg = (x1 - x0) * m[0] / (b[ch][1] - b[ch][0]) if base else m[0]
        esq = x0 + m[1] - b[ch][0] if base else m[1]
        dir_ = passo - x1 + m[2] - (b[ch][2] - b[ch][1]) if base else m[2]
        alvo[ch] = (larg, esq, dir_)
    redondo = lambda v: int(round(v))
    for ch in list(alvo) + ["i", "j", "\u0131"]:
        nome = cmap.get(ord(ch)) or next((c.glyphName for c in glyf[cmap[0xed]].components if c.glyphName not in ("acute",)), None)
        g = glyf[nome]
        pts = [tuple(map(float, p)) for p in g.coordinates]
        n = normais(pts, g.endPtsOfContours)
        ox0, ox1 = min(p[0] for p in pts), max(p[0] for p in pts)
        passo = hmtx[nome][0]
        if ch in alvo:
            larg, esq, dir_ = (v * mil for v in alvo[ch])
            w = ox1 - ox0
            fino = w < haste * 1.8
            s = larg / w if fino else (larg - haste) / (w - haste)
            d = 0 if fino else haste * (1 - s) / 2
            novo = [(esq + d + (x - ox0) * s + d * nx, y + (0 if fino else 0)) for (x, y), (nx, _) in zip(pts, n)]
            passo = esq + larg + dir_
        else:
            novo = pts
        # Para cima e para baixo: só o que passa da altura do "x" e o que desce da linha.
        def vertical(y, ny):
            x_h = 560 * mil
            t = haste * 0.45
            if ch in "bdfhkl" and y > x_h: k = (SOBE[1] * mil - x_h * BAIXAS) / (SOBE[0] * mil - x_h); return x_h * BAIXAS + (y - x_h) * k + t * (1 - k) * ny
            if ch in "gpqyj" and y < 0: k = DESCE[1] / DESCE[0]; return y * k + (t * (1 - k) * ny if ch in "gyj" else 0)
            if ch.islower() and ch not in "t" and (ch not in "ij" or y < x_h): return y * BAIXAS
            if ch in REDONDAS: k = 1.024; return 357 * mil + (y - 357 * mil) * k
            if ch in "[]": return 360 * mil + (y - 360 * mil) * 1.14
            if ch in ".,": k = 0.82 if y >= 0 else 1.0; return y * k
            return y
        novo = [(x, vertical(y, ny)) for (x, y), (_, ny) in zip(novo, n)]
        # O pingo do "i" e do "j" tem a largura da haste.
        if ch in "ij":
            de = 0
            for fim in g.endPtsOfContours:
                parte = novo[de:fim + 1]
                if min(p[1] for p in parte) > 560 * mil:
                    a, z = min(p[0] for p in parte), max(p[0] for p in parte)
                    c, k = (a + z) / 2, (haste * 1.06) / (z - a)
                    cy = max(p[1] for p in parte)
                    novo[de:fim + 1] = [(c + (x - c) * k, cy + (y - cy) * k) for x, y in parte]
                de = fim + 1
        g.coordinates = GlyphCoordinates([(redondo(x), redondo(y)) for x, y in novo])
        g.recalcBounds(glyf)
        hmtx[nome] = (redondo(passo), g.xMin)
        meio[nome] = ((g.xMin + g.xMax) / 2 - (ox0 + ox1) / 2, redondo(passo))
    # As acentuadas: o acento anda com o meio da letra, e o passo é o dela.
    for c, nome in cmap.items():
        g = glyf[nome]
        if not g.isComposite(): continue
        dono = g.components[0].glyphName
        if dono not in meio: continue
        anda, passo = meio[dono]
        for k in g.components[1:]:
            if k.glyphName != dono: k.x += redondo(anda)
        if c != 0x2026: hmtx[nome] = (passo, hmtx[nome][1])
        else:
            for i, k in enumerate(g.components): k.x = i * passo
            hmtx[nome] = (passo * 3, hmtx[nome][1])
        g.recalcBounds(glyf); hmtx[nome] = (hmtx[nome][0], g.xMin)
    hmtx[cmap[0x20]] = hmtx[cmap[0xa0]] = (redondo(258 * mil), 0)
    return antes


base = None
destino = pathlib.Path(__file__).parent
letras = list(range(0x20, 0x7f)) + list(range(0xa0, 0x100)) + [0x2026, 0x2022, 0x2014, 0x2013, 0x2018, 0x2019, 0x201c, 0x201d, 0x2122, 0x2192, 0x2190]
for nome, familia, peso in (("fina", "Tungsten PS Fina", 325), ("forte", "Tungsten PS Forte", 640)):
    f = TTFont(sys.argv[1])
    limites = {"wght": peso}
    if any(a.axisTag == "wdth" for a in f["fvar"].axes): limites["wdth"] = 100
    instancer.instantiateVariableFont(f, limites, inplace=True)
    troca = {}
    for reg in f["GSUB"].table.FeatureList.FeatureRecord:
        if reg.FeatureTag == "salt":
            for i in reg.Feature.LookupListIndex:
                for st in f["GSUB"].table.LookupList.Lookup[i].SubTable:
                    st = getattr(st, "ExtSubTable", st)
                    troca.update(getattr(st, "mapping", {}))
                    troca.update({k: v[0] for k, v in getattr(st, "alternates", {}).items()})
    for tabela in f["cmap"].tables:
        if ord("g") in tabela.cmap: tabela.cmap[ord("g")] = troca.get(tabela.cmap[ord("g")], tabela.cmap[ord("g")])
    op = subset.Options(); op.layout_features = []; op.hinting = False; op.name_IDs = ["*"]; op.notdef_outline = True
    s = subset.Subsetter(op); s.populate(unicodes=letras); s.subset(f)
    base = proporcoes(f, base) if base is None else (proporcoes(f, base), base)[1]
    f["OS/2"].usWeightClass = 400
    f["OS/2"].fsSelection = 0x40
    f["head"].macStyle = 0
    for r in list(f["name"].names):
        novo = {1: familia, 2: "Regular", 3: familia, 4: familia, 6: familia.replace(" ", "")}.get(r.nameID)
        if novo: r.string = novo
        elif r.nameID in (16, 17, 21, 22, 25): f["name"].names.remove(r)
    if "STAT" in f: del f["STAT"]
    saida = destino / f"tungsten-ps-{nome}.ttf"
    f.save(saida)
    print(familia, saida.stat().st_size, "g ->", troca.get("g"))
