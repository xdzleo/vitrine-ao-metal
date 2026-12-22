"""Os pictogramas do tema PS5ish: `assets/console/icones/tungsten-ps.ttf`.

No desenho do console de hoje (chapas cheias, traço de 8 em 100, cantos quase retos), refeitos
aqui em geometria: nada é cópia de arquivo da Sony. Os que o console não tem (celular, escudo,
paleta, ventoinha...) vêm do Phosphor Icons (MIT), pacote `@phosphor-icons/web` 2.1.2.

As métricas são as da `tungsten-icons.ttf`: em de 2048, ascendente 2048, descendente 0, o
desenho no meio do em. Aqui cada um é feito numa caixa de 100×100, com o y para baixo.

Uso: python icones_ps.py <pasta .../package/src do Phosphor> <saída .ttf>   (fonttools, shapely)
"""
import json, math, sys
from pathlib import Path
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from shapely import affinity as af
from shapely.geometry import LineString, Point, Polygon, box
from shapely.ops import unary_union as U

EM = 2048
def ret(x, y, w, h, r=0.0):
    if r <= 0: return box(x, y, x + w, y + h)
    return box(x + r, y + r, x + w - r, y + h - r).buffer(r, quad_segs=12)
def bola(x, y, r, ry=None):
    c = Point(x, y).buffer(r, quad_segs=24)
    return c if ry is None else af.scale(c, 1, ry / r, origin=(x, y))
def traco(pts, w, ponta="flat", junta="mitre"):
    return LineString(pts).buffer(w / 2, cap_style=ponta, join_style=junta, quad_segs=12)
def arco(cx, cy, r, a0, a1, w, ry=None, ponta="flat"):
    ry = r if ry is None else ry
    pts = [(cx + r * math.cos(math.radians(a)), cy + ry * math.sin(math.radians(a))) for a in [a0 + (a1 - a0) * k / 40 for k in range(41)]]
    return traco(pts, w, ponta, "round")
def estrela(x, y, r):
    pts = []
    for k in range(32):
        a = math.pi * 2 * k / 32
        c, s = abs(math.cos(a)), abs(math.sin(a))
        d = r / ((c ** .5 + s ** .5) ** 2)
        pts.append((x + d * math.cos(a), y + d * math.sin(a)))
    return Polygon(pts)
def pol(*p): return Polygon(p)
def macio(g, r): return g.buffer(-r).buffer(2 * r, quad_segs=12).buffer(-r)

def casa():
    g = pol((50, 10), (92, 49), (92, 90), (8, 90), (8, 49))
    return macio(g, 1.5).difference(U([ret(37, 66, 26, 30), bola(50, 67, 13)]))
def pilha(): return U([ret(21, 8, 58, 8), ret(14, 24, 72, 9), ret(7, 41, 86, 51, 2)])
def sino():
    corpo = U([bola(50, 38, 24), ret(26, 38, 48, 22), pol((26, 56), (74, 56), (90, 76), (90, 79), (10, 79), (10, 76))])
    return U([macio(corpo, 1.5), bola(50, 13, 6), pol((40, 84), (60, 84), (57, 91), (50, 94), (43, 91))])
def base():
    fr = U([bola(42, 27, 15), af.scale(bola(42, 62, 24), 1, .9), ret(18, 60, 48, 1)]).difference(ret(0, 63, 100, 40))
    at = U([bola(63, 34, 11), bola(66, 62, 18)]).difference(ret(0, 63, 100, 40)).difference(fr.buffer(4))
    anel = bola(50, 62, 50, 25).difference(bola(50, 57, 41, 17.5))
    corte = pol((-5, 20), (105, 20), (105, 48), (82, 46), (18, 46), (-5, 48))
    return U([fr, at, anel.difference(corte).difference(fr.buffer(3)).difference(at.buffer(3))])
def nota():
    return U([traco([(36, 80), (36, 16), (86, 11), (86, 74)], 7), ret(33, 14, 0.1, .1), bola(24, 81, 13), bola(74, 76, 13), pol((33, 13), (89, 7), (89, 17), (33, 23))])
def baixar():
    t = pol((22, 48), (78, 48), (50, 95))
    return U([bola(50, 8, 6), bola(50, 30, 6), t.difference(t.buffer(-7.5, join_style="mitre"))])
def som(ondas=2):
    p = [pol((6, 32), (26, 32), (52, 8), (52, 92), (26, 68), (6, 68))]
    if ondas >= 1: p.append(arco(44, 50, 24, -42, 42, 7))
    if ondas >= 2: p.append(arco(44, 50, 45, -42, 42, 7))
    return U(p)
def mudo(): return U([som(0), traco([(66, 35), (94, 65)], 8), traco([(94, 35), (66, 65)], 8)])
def mic(): return U([ret(35, 2, 30, 56, 9), arco(50, 42, 28, 0, 180, 8), ret(18, 36, 8, 7), ret(74, 36, 8, 7), ret(46, 68, 8, 20), ret(28, 88, 44, 8, 3)])
def controle():
    meia = pol((50, 30), (62, 30), (66, 24), (80, 24), (86, 30), (98, 74), (94, 82), (84, 83), (78, 80), (67, 63), (50, 63))
    g = U([meia, af.scale(meia, -1, 1, origin=(50, 50))])
    return macio(g, 3.2)
def energia(): return U([ret(45.5, 3, 9, 46), arco(50, 54, 40, -60, 240, 8.5)])
def rosto(x=0, y=0, w=100, boca=True, olho=.075):
    g = ret(x, y, w, w, w * .24)
    f = [bola(x + w * .31, y + w * .38, w * olho), bola(x + w * .69, y + w * .38, w * olho)]
    if boca: f.append(arco(x + w * .5, y + w * .50, w * .25, 25, 155, w * .09, w * .21, "round"))
    return g.difference(U(f))
def amigos():
    fr, at = rosto(2, 38, 58), rosto(40, 4, 56)
    return U([fr, at.difference(ret(2, 38, 58, 58, 14).buffer(5))])
def trofeu():
    taca = pol((27, 4), (73, 4), (73, 28), (70, 44), (62, 56), (55, 62), (55, 74), (60, 86), (66, 94), (66, 98), (34, 98), (34, 94), (40, 86), (45, 74), (45, 62), (38, 56), (30, 44), (27, 28))
    aba = U([traco([(29, 11), (5, 11), (6, 26), (12, 38), (22, 46), (33, 50)], 7, "flat", "round"), traco([(71, 11), (95, 11), (94, 26), (88, 38), (78, 46), (67, 50)], 7, "flat", "round")])
    return U([macio(taca, 1.2), aba])
def megafone():
    return U([pol((4, 37), (20, 33), (74, 12), (74, 80), (34, 65), (36, 86), (22, 90), (16, 63), (4, 61)),
              traco([(84, 30), (96, 22)], 5), traco([(85, 47), (99, 47)], 5), traco([(84, 63), (96, 71)], 5)])
def captura():
    q = U([traco([(4, 24), (4, 8), (24, 8)], 7), traco([(38, 8), (54, 8)], 7), traco([(68, 8), (88, 8), (88, 22)], 7), traco([(4, 44), (4, 60), (24, 60)], 7)])
    cam = U([ret(40, 48, 58, 42, 5), ret(56, 40, 26, 14, 3)]).difference(bola(69, 69, 13)).union(bola(69, 69, 6))
    return U([q.difference(cam.buffer(5)), cam])
def disco():
    corpo = U([ret(8, 22, 84, 56), bola(50, 78, 42, 14)]).difference(bola(50, 22, 47, 20))
    return U([corpo, bola(50, 21, 42, 13.5)])
def tendencia():
    return U([traco([(6, 8), (6, 90), (96, 90)], 7), traco([(20, 62), (44, 44), (56, 56), (80, 30)], 7.5), pol((64, 18), (94, 12), (90, 43))])
def ladrilhos():
    def l(x, y, g, a=0):
        return af.rotate(ret(x, y, 45, 45, 3).difference(af.translate(g, x + 22.5, y + 22.5)), a, origin=(x + 22.5, y + 22.5))
    q = box(-12, -12, 12, 12); q = q.difference(q.buffer(-4.2, join_style="mitre"))
    t = pol((0, -15), (15, 11), (-15, 11)); t = t.difference(t.buffer(-4.2, join_style="mitre"))
    x = U([traco([(-11, -11), (11, 11)], 4.8), traco([(11, -11), (-11, 11)], 4.8)])
    o = bola(0, 0, 14).difference(bola(0, 0, 9.6))
    return U([l(0, 9, q), l(51.5, 0, t, -13), l(0, 59, x), l(50, 59, o)])
def cometa():
    b = bola(28, 76, 25).difference(bola(28, 76, 14)).difference(U([ret(24.5, 48, 7, 56), ret(0, 72.5, 56, 7)]))
    cauda = arco(46, 14, 48, 0, 72, 7)
    return U([b, bola(28, 76, 8), cauda, estrela(50, 14, 14), estrela(38, 36, 9), estrela(68, 28, 9)])
def globo():
    a = bola(50, 50, 46).difference(bola(50, 50, 39))
    m = bola(50, 50, 21, 46).difference(bola(50, 50, 14.5, 39))
    l = U([ret(8, 31, 84, 6.5), ret(8, 62, 84, 6.5)]).intersection(bola(50, 50, 44))
    return U([a, m, l])
def cubo():
    v = 3.2
    topo = pol((50, 3), (92, 25), (50, 47), (8, 25))
    esq = pol((6, 31), (50 - v, 54), (50 - v, 98), (6, 75))
    return U([topo, esq, af.scale(esq, -1, 1, origin=(50, 50))])
def tela(): return ret(0, 20, 100, 60, 3).difference(box(13, 30, 87, 70))
def pessoa(x=50):
    c = U([bola(x, 29, 23, 26), pol((x - 8, 48), (x + 8, 48), (x + 10, 58), (x + 32, 68), (x + 40, 80), (x + 41, 93), (x - 41, 93), (x - 40, 80), (x - 32, 68), (x - 10, 58))])
    return macio(c, 2)
def pessoa_status():
    p = pessoa(43)
    return U([p.difference(bola(80, 82, 23)), bola(80, 82, 17)])
def sair():
    return U([arco(42, 38, 26, 180, 360, 13), ret(9.5, 37, 13, 47), ret(61.5, 37, 13, 24), pol((56, 72), (78, 72), (98, 60), (98, 96), (62, 96), (74, 86))])
def relogio(): return bola(50, 50, 46).difference(U([ret(46, 20, 8, 34), ret(28, 46, 26, 8)]))
def ordem():
    return U([ret(20, 10, 9, 62), pol((4, 62), (45, 62), (24.5, 90)), ret(48, 12, 46, 9), ret(48, 34, 38, 9), ret(48, 56, 30, 9)])
def grade():
    q = [ret(2 + 21 * c, 14 + 21 * l, 17, 17) for l in range(2) for c in range(3)] + [ret(2, 56, 17, 17), ret(23, 56, 17, 17)]
    ctl = af.translate(af.scale(controle(), .62, .72, origin=(50, 50)), 18, 12)
    return U([U(q).difference(ctl.buffer(5)), ctl])
def ajustes_finos():
    return U([ret(2, 26, 96, 8), ret(2, 66, 96, 8), bola(66, 30, 15), bola(34, 70, 15)]).difference(U([bola(66, 30, 7), bola(34, 70, 7)]))
def pontos(): return U([bola(14, 50, 10.5), bola(50, 50, 10.5), bola(86, 50, 10.5)])
def seta(): return traco([(34, 14), (68, 50), (34, 86)], 9)
def pasta_baixo(): return U([ret(45, 6, 10, 52), pol((26, 46), (74, 46), (50, 74)), traco([(8, 68), (8, 90), (92, 90), (92, 68)], 9)])

# Os dos painéis do centro de controle.
def desligar(): return bola(50, 50, 42).difference(bola(50, 50, 33.5))
def reinicio():
    raio = lambda a: af.rotate(ret(45.5, 5, 9, 25, 1.5), a, origin=(50, 50))
    return U([raio(45 * k) for k in range(8)])
def entrada():
    # A seta entrando no círculo aberto: de onde o som vem, ou para onde vai.
    c = arco(58, 50, 36, -142, 142, 8.5)
    return U([c, ret(4, 45.7, 52, 8.6), traco([(42, 32), (60, 50), (42, 68)], 8.6)])
def nivel_do_mic():
    m = af.scale(U([ret(35, 2, 30, 56, 9), arco(50, 42, 28, 0, 180, 8), ret(18, 36, 8, 7), ret(74, 36, 8, 7), ret(46, 68, 8, 12)]), .80, .80, origin=(50, 0))
    return U([m, ret(12, 82, 76, 7), bola(66, 85.5, 13)]).difference(bola(66, 85.5, 6))
def pausa(): return U([ret(20, 12, 20, 76, 2), ret(60, 12, 20, 76, 2)])
def proxima(): return U([pol((12, 14), (70, 50), (12, 86)), ret(74, 14, 12, 72, 1.5)])
def anterior(): return af.scale(proxima(), -1, 1, origin=(50, 50))
def silencio():
    faixa = traco([(8, 10), (90, 92)], 18)
    return U([sino().difference(faixa), traco([(10, 12), (88, 90)], 7.5)])

# Os do teclado e os das conversas.
def seta_cheia():
    return pol((50, 6), (94, 50), (70, 50), (70, 94), (30, 94), (30, 50), (6, 50))
def maiuscula():
    g = seta_cheia()
    return g.difference(g.buffer(-8, join_style="mitre"))
def travada():
    g = af.scale(seta_cheia(), 1, .76, origin=(50, 6))
    return U([g, ret(30, 82, 40, 11)])
def espaco(): return traco([(4, 38), (4, 60), (96, 60), (96, 38)], 11)
def apagar():
    g = macio(pol((2, 50), (30, 17), (98, 17), (98, 83), (30, 83)), 2)
    return g.difference(U([traco([(49, 36), (77, 64)], 9), traco([(77, 36), (49, 64)], 9)]))
def ponta(a=0): return lambda: af.rotate(pol((24, 8), (24, 92), (80, 50)), a, origin=(50, 50))
def triangulo():
    g = pol((50, 8), (98, 91), (2, 91))
    return g.difference(g.buffer(-10, join_style="mitre"))
def quadrado(): return box(6, 6, 94, 94).difference(box(16, 16, 84, 84))
def fone():
    a = arco(50, 46, 38, 140, 400, 10)
    haste = traco([(82, 62), (76, 78), (66, 88), (54, 91)], 8, "flat", "round")
    return U([a, ret(12, 42, 15, 30, 5), ret(73, 42, 15, 30, 5), haste, bola(52, 91, 8)])
def baloes():
    fr = U([ret(34, 8, 62, 50, 9), pol((62, 52), (84, 52), (66, 78))])
    at = U([ret(4, 40, 48, 36, 8), pol((16, 70), (34, 70), (34, 94))])
    return U([fr, at.difference(fr.buffer(5))])
def grupo():
    def p(x, k): return af.scale(U([bola(x, 30, 17, 19), pol((x - 6, 44), (x + 6, 44), (x + 8, 53), (x + 24, 60), (x + 30, 70), (x + 31, 84), (x - 31, 84), (x - 30, 70), (x - 24, 60), (x - 8, 53))]), k, k, origin=(x, 84))
    meio = macio(p(50, 1), 1.5)
    lados = U([p(21, .74), p(79, .74)]).difference(meio.buffer(5))
    return U([meio, lados])

DAQUI = [("CASA", casa), ("PILHA", pilha), ("SINO", sino), ("BASE", base), ("NOTA", nota), ("BAIXAR", baixar), ("SOM", som), ("MUDO", mudo),
    ("MIC", mic), ("CONTROLE", controle), ("ENERGIA", energia), ("AMIGOS", amigos), ("TROFEU", trofeu), ("MEGAFONE", megafone), ("CAPTURA", captura),
    ("DISCO", disco), ("TENDENCIA", tendencia), ("LADRILHOS", ladrilhos), ("COMETA", cometa), ("GLOBO", globo), ("CUBO", cubo), ("TELA", tela),
    ("PESSOA", pessoa), ("STATUS", pessoa_status), ("ROSTO", rosto), ("SAIR", sair), ("RELOGIO", relogio), ("ORDEM", ordem), ("GRADE", grade),
    ("FINOS", ajustes_finos), ("PONTOS", pontos), ("SETA", seta), ("GUARDAR", pasta_baixo)]
# Os que o console não tem: do Phosphor.
DE_FORA = [("CELULAR", "device-mobile", "fill"), ("ESCUDO", "shield-check", "fill"), ("PALETA", "palette", "fill"), ("NUVEM", "cloud", "fill"),
    ("ELO", "link", "bold"), ("FOTO", "camera", "fill"), ("GRAVAR", "record", "fill"), ("PARAR", "stop", "fill"), ("TOCAR", "play", "fill"),
    ("VENTO", "fan", "fill"), ("MEDIDOR", "gauge", "fill"), ("FECHAR", "x", "bold"), ("CORACAO", "heart", "bold"), ("CORACAO_CHEIO", "heart", "fill"),
    ("CERTO", "check", "bold"), ("LUPA", "magnifying-glass", "bold"), ("ENGRENAGEM", "gear", "fill"), ("APPS", "squares-four", "fill"),
    ("FLIPER", "joystick", "fill"), ("CADEADO", "lock", "fill"), ("CAMADAS", "stack", "fill"), ("PASTA", "folder", "fill"), ("MAIS", "plus", "bold"), ("GIRAR", "arrows-clockwise", "bold")]
# Os que chegaram depois ficam no fim: o código dos outros não muda.
DEPOIS = [("DESLIGAR", desligar), ("REINICIO", reinicio), ("ENTRADA", entrada), ("NIVEL_DO_MIC", nivel_do_mic), ("PAUSA", pausa), ("PROXIMA", proxima),
    ("ANTERIOR", anterior), ("SILENCIO", silencio),
    ("MAIUSCULA", maiuscula), ("MAIUSCULA_CHEIA", seta_cheia), ("TRAVADA", travada), ("ESPACO", espaco), ("APAGAR", apagar),
    ("PARA_DIREITA", ponta()), ("PARA_BAIXO", ponta(90)), ("PARA_ESQUERDA", ponta(180)), ("PARA_CIMA", ponta(270)),
    ("TRIANGULO", triangulo), ("QUADRADO", quadrado), ("FONE", fone), ("BALOES", baloes), ("GRUPO", grupo)]
# Fora de F000 a F0FF: ali o GDI troca os códigos pelos de 00 a FF.
PRIMEIRO = 0xE101

def main():
    src, saida = Path(sys.argv[1]), Path(sys.argv[2])
    pesos = {}
    for p, arq in (("fill", "Phosphor-Fill.ttf"), ("bold", "Phosphor-Bold.ttf")):
        f = TTFont(src / p / arq)
        sel = json.loads((src / p / "selection.json").read_text(encoding="utf-8"))
        pesos[p] = (f.getGlyphSet(), f.getBestCmap(), {i["properties"]["name"].split(",")[0].strip(): i["properties"]["code"] for i in sel["icons"]})
    ordem_, glifos, cmap = [".notdef"], {".notdef": TTGlyphPen(None).glyph()}, {}
    lado = EM * .94
    for n, (nome, *resto) in enumerate(DAQUI + DE_FORA + DEPOIS):
        pena = TTGlyphPen(None)
        if len(resto) == 1:
            g = resto[0]().buffer(0)
            ponto = lambda p: (round((p[0] - 50) / 100 * lado + EM / 2), round((50 - p[1]) / 100 * lado + EM / 2))
            for pg in getattr(g, "geoms", [g]):
                if pg.area < .2: continue
                pg = pg.simplify(.04)
                for anel, horario in [(pg.exterior, True)] + [(i, False) for i in pg.interiors]:
                    pts = [ponto(p) for p in list(anel.coords)[:-1]]
                    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(pts, pts[1:] + pts[:1]))
                    if (area < 0) != horario: pts.reverse()
                    pena.moveTo(pts[0]); [pena.lineTo(p) for p in pts[1:]]; pena.closePath()
        else:
            conjunto, mapa, codigos = pesos[resto[1]]
            e = 2.0 * 1.14
            conjunto[mapa[codigos[f"{resto[0]}-{resto[1]}"]]].draw(TransformPen(pena, (e, 0, 0, e, EM / 2 - 512 * e, EM / 2 - 448 * e)))
        nome = nome.lower(); ordem_.append(nome); glifos[nome] = pena.glyph(); cmap[PRIMEIRO + n] = nome
        print(f"pub const {nome.upper()}: char = '\\u{{{PRIMEIRO + n:x}}}';")
    fb = FontBuilder(EM, isTTF=True)
    fb.setupGlyphOrder(ordem_); fb.setupCharacterMap(cmap); fb.setupGlyf(glifos)
    fb.setupHorizontalMetrics({n: (EM, 0) for n in ordem_})
    fb.setupHorizontalHeader(ascent=EM, descent=0, lineGap=0)
    fb.setupOS2(sTypoAscender=EM, sTypoDescender=0, sTypoLineGap=0, usWinAscent=EM, usWinDescent=0, ulCodePageRange1=1)
    fb.setupNameTable({"familyName": "Tungsten PS Icones", "styleName": "Regular", "uniqueFontIdentifier": "Tungsten PS Icones 1.0", "fullName": "Tungsten PS Icones",
        "psName": "TungstenPSIcones", "version": "Version 1.0", "copyright": "Drawn for Tungsten; some glyphs from Phosphor Icons, Copyright (c) 2020-2021 Phosphor Icons, MIT License.", "licenseDescription": "MIT License"})
    fb.setupPost()
    for n in ordem_:
        g = fb.font["glyf"][n]; g.recalcBounds(fb.font["glyf"]); fb.font["hmtx"][n] = (EM, getattr(g, "xMin", 0) or 0)
    fb.save(saida)
    print("//", saida.name, len(ordem_) - 1, "glifos", saida.stat().st_size, "bytes")

if __name__ == "__main__":
    main()
