"""Os pictogramas do guia do tema Xbox Series: `assets/console/icones/tungsten-guia.ttf`.

São só os que o Segoe Fluent Icons do Windows não tem (o botão do guia, os balões, o
controle, o compartilhar, o Menu, a taça e o diamante) e os do Início (os cinco atalhos do
alto, a tela com o pincel e o G do gamerscore) e da loja (a sacola, o fechar e as estrelas) e os dos blocos das
Configurações (a rede, os cabos, a energia, o console e os discos) e os do guia do Xbox 360, DESENHADOS AQUI, em traços, na medida em
que aparecem no console em 1080p. O resto dos ícones do guia vem da fonte do próprio
Windows, em tempo de execução.

A régua dos desenhos é uma caixa de 48 com o centro em (24, 24); o em da fonte são 42
dela, a mesma proporção entre desenho e célula do Segoe Fluent Icons.

Uso: python guia_fonte.py <saída .ttf>     (precisa de fonttools e skia-pathops)
"""
import math
import sys
from pathlib import Path

import pathops
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen

EM = 2048
CAIXA = 42.0
U = 48.0 / 520.0  # os pontos abaixo foram lidos numa ampliação em que a caixa tem 520
TRACO = 28.0


def traco(desenhos, largura=TRACO, ponta=pathops.LineCap.BUTT_CAP):
    """Cada desenho é uma lista de comandos de caneta; sai o contorno do traço."""
    tudo = pathops.Path()
    for d in desenhos:
        p = pathops.Path()
        cheio(p, d)
        p.stroke(largura, ponta, pathops.LineJoin.ROUND_JOIN, 4)
        p.convertConicsToQuads(0.05)
        tudo.addPath(p)
    tudo.simplify(fix_winding=True)
    return tudo


def cheio(p, d):
    pen = p.getPen()
    for c, *a in d:
        {"M": pen.moveTo, "L": pen.lineTo}.get(c, lambda *_: None)(*a[:1]) if c in "ML" else None
        if c == "Q":
            pen.qCurveTo(*a)
        elif c == "C":
            pen.curveTo(*a)
        elif c == "Z":
            pen.closePath()
        elif c == "E":
            pen.endPath()


def circulo(cx, cy, r):
    k = 0.5522847498 * r
    return [("M", (cx + r, cy)), ("C", (cx + r, cy + k), (cx + k, cy + r), (cx, cy + r)),
            ("C", (cx - k, cy + r), (cx - r, cy + k), (cx - r, cy)), ("C", (cx - r, cy - k), (cx - k, cy - r), (cx, cy - r)),
            ("C", (cx + k, cy - r), (cx + r, cy - k), (cx + r, cy)), ("Z",)]


def espelho(d):
    return [(c, *[(520 - x, y) for x, y in a]) for c, *a in d]


def arco(a0, a1, r=218.0, n=24):
    """Pontos do disco do botão, do ângulo a0 ao a1 (graus, y para baixo)."""
    return [("L", (260 + r * math.cos(math.radians(a0 + (a1 - a0) * i / n)), 260 + r * math.sin(math.radians(a0 + (a1 - a0) * i / n)))) for i in range(n + 1)]


def ang(x, y):
    return math.degrees(math.atan2(y - 260, x - 260))


def botao():
    alto = [("M", (152, 73)), *arco(ang(152, 71) , ang(368, 71)), ("Q", (318, 78), (260, 108)), ("Q", (202, 78), (152, 73)), ("Z",)]
    a, b = ang(84, 389), ang(116, 97)
    lado = [("M", (118, 100)), ("Q", (152, 108), (198, 162)), ("C", (140, 232), (92, 320), (84, 389)), *arco(a, b + 360), ("Z",)]
    baixo = [("M", (260, 216)), ("C", (330, 276), (404, 362), (412, 402)), ("Q", (414, 412), (406, 421)), *arco(ang(406, 421), ang(114, 421)),
             ("Q", (106, 412), (108, 402)), ("C", (116, 362), (190, 276), (260, 216)), ("Z",)]
    p = pathops.Path()
    for d in (alto, lado, espelho(lado), baixo):
        q = pathops.Path()
        cheio(q, d)
        q.simplify(fix_winding=True)
        p.addPath(q)
    p.simplify(fix_winding=True)
    return p


def baloes():
    return traco([
        [("M", (197, 72)), ("L", (392, 72)), ("Q", (437, 72), (437, 117)), ("L", (437, 314)), ("L", (370, 245)), ("L", (197, 245)),
         ("Q", (152, 245), (152, 200)), ("L", (152, 117)), ("Q", (152, 72), (197, 72)), ("Z",)],
        [("M", (106, 202)), ("Q", (82, 218), (82, 250)), ("L", (82, 452)), ("L", (150, 383)), ("L", (322, 383)), ("Q", (366, 383), (366, 338)), ("Q", (366, 316), (359, 300)), ("E",)],
    ])


def controle():
    meia = [("L", (412, 182)), ("C", (400, 146), (388, 122), (348, 122))]
    corpo = [("M", (172, 122)), ("C", (132, 122), (120, 146), (108, 182)), ("L", (62, 308)), ("C", (44, 362), (66, 396), (97, 396)),
             ("C", (113, 396), (122, 388), (135, 372)), ("L", (160, 340)), ("Q", (175, 320), (198, 320)), ("L", (322, 320)), ("Q", (345, 320), (360, 340)),
             ("L", (385, 372)), ("C", (398, 388), (407, 396), (423, 396)), ("C", (454, 396), (476, 362), (458, 308)), *meia,
             ("L", (336, 122)), ("L", (324, 131)), ("L", (196, 131)), ("L", (184, 122)), ("Z",)]
    p = traco([corpo])
    ponto = pathops.Path()
    cheio(ponto, circulo(260, 195, 23))
    p.addPath(ponto)
    p.simplify(fix_winding=True)
    return p


def compartilhar():
    p = traco([
        [("M", (82, 285)), ("L", (82, 391)), ("Q", (82, 435), (126, 435)), ("L", (394, 435)), ("Q", (438, 435), (438, 391)), ("L", (438, 285)), ("E",)],
        [("M", (260, 92)), ("L", (260, 332)), ("E",)],
        [("M", (152, 198)), ("L", (260, 90)), ("L", (368, 198)), ("E",)],
    ])
    return p


def menu():
    return traco([circulo(260, 260, 204), [("M", (176, 196)), ("L", (344, 196)), ("E",)], [("M", (176, 260)), ("L", (344, 260)), ("E",)],
                  [("M", (176, 324)), ("L", (344, 324)), ("E",)]], 25.0)


def taca():
    alca = [("M", (152, 118)), ("L", (84, 118)), ("L", (84, 168)), ("Q", (84, 238), (164, 244)), ("E",)]
    return traco([
        [("M", (152, 76)), ("L", (368, 76)), ("L", (368, 210)), ("C", (368, 330), (152, 330), (152, 210)), ("Z",)],
        alca, espelho(alca), [("M", (260, 300)), ("L", (260, 392)), ("E",)],
        [("M", (172, 440)), ("Q", (172, 392), (220, 392)), ("L", (300, 392)), ("Q", (348, 392), (348, 440)), ("Z",)],
    ])


def diamante():
    return traco([
        [("M", (146, 92)), ("L", (374, 92)), ("L", (462, 206)), ("L", (260, 438)), ("L", (58, 206)), ("Z",)],
        [("M", (58, 206)), ("L", (462, 206)), ("E",)],
        [("M", (260, 92)), ("L", (172, 206)), ("L", (260, 438)), ("L", (348, 206)), ("Z",)],
    ], 24.0)


def soma(*partes):
    p = pathops.Path()
    for q in partes:
        p.addPath(q)
    p.simplify(fix_winding=True)
    return p


def tinta(*desenhos):
    p = pathops.Path()
    for d in desenhos:
        cheio(p, d)
    p.simplify(fix_winding=True)
    return p


def poli(*pontos, fecha=True):
    return [("M", pontos[0]), *[("L", q) for q in pontos[1:]], ("Z",) if fecha else ("E",)]


def caixa(x0, y0, x1, y1, r=0.0):
    if r <= 0:
        return poli((x0, y0), (x1, y0), (x1, y1), (x0, y1))
    return [("M", (x0 + r, y0)), ("L", (x1 - r, y0)), ("Q", (x1, y0), (x1, y0 + r)), ("L", (x1, y1 - r)), ("Q", (x1, y1), (x1 - r, y1)),
            ("L", (x0 + r, y1)), ("Q", (x0, y1), (x0, y1 - r)), ("L", (x0, y0 + r)), ("Q", (x0, y0), (x0 + r, y0)), ("Z",)]


# Os do Início: o traço dos atalhos do alto é mais fino que o do guia.
FINO = 22.0


def livros():
    return traco([caixa(97, 141, 163, 381, 6), caixa(207, 141, 273, 381, 6), poli((320, 190), (372, 176), (421, 367), (369, 381))], FINO)


def loja():
    corpo = [("M", (108, 154)), ("L", (414, 154)), ("L", (414, 362)), ("Q", (414, 416), (360, 416)), ("L", (162, 416)), ("Q", (108, 416), (108, 362)), ("Z",)]
    alca = [("M", (174, 154)), ("L", (174, 130)), ("Q", (174, 110), (194, 110)), ("L", (328, 110)), ("Q", (348, 110), (348, 130)), ("L", (348, 154)), ("E",)]
    return soma(traco([corpo, alca], FINO), tinta(caixa(184, 207, 249, 272), caixa(270, 207, 337, 272), caixa(184, 293, 249, 360), caixa(270, 293, 337, 360)))


def passe():
    """A plaquinha de duas palavras, com as letras feitas aqui."""
    g = 19.0
    m = g / 2

    def letra(x0, y0, x1, y1, qual):
        a, b, c, d = x0 + m, y0 + m, x1 - m, y1 - m
        meio = (y0 + y1) / 2
        if qual == "G":
            return [("M", (c, b + 10)), ("Q", (c - 9, b), (a + 25, b)), ("Q", (a, b), (a, meio)), ("Q", (a, d), (a + 25, d)), ("Q", (c - 8, d), (c, d - 4)), ("L", (c, meio + 5)), ("L", (c - 22, meio + 5)), ("E",)]
        if qual == "S":
            return [("M", (c, b + 5)), ("Q", (c - 10, b), (a + 20, b)), ("Q", (a, b), (a, b + 12)), ("Q", (a, meio - 4), ((a + c) / 2, meio)), ("Q", (c, meio + 4), (c, d - 12)), ("Q", (c, d), (c - 20, d)), ("Q", (a + 10, d), (a, d - 5)), ("E",)]
        if qual == "P":
            return [("M", (a, y1)), ("L", (a, b)), ("L", (c - 16, b)), ("Q", (c, b), (c, b + 14)), ("Q", (c, b + 28), (c - 16, b + 28)), ("L", (a, b + 28)), ("E",)]
        raise KeyError(qual)

    def a_(x0, y0, x1, y1):
        cx = (x0 + x1) / 2
        fora = poli((x0, y1), (cx - 13, y0), (cx + 13, y0), (x1, y1), (x1 - 21, y1), (x1 - 26, y1 - 14), (x0 + 26, y1 - 14), (x0 + 21, y1))
        return fora, poli((cx, y0 + 17), (cx - 8, y1 - 28), (cx + 8, y1 - 28))

    def m_(x0, y0, x1, y1):
        cx = (x0 + x1) / 2
        return poli((x0, y1), (x0 + 5, y0), (x0 + 27, y0), (cx, y0 + 38), (x1 - 27, y0), (x1 - 5, y0), (x1, y1), (x1 - 19, y1), (x1 - 21, y0 + 32), (cx + 7, y1), (cx - 7, y1), (x0 + 21, y0 + 32), (x0 + 19, y1))

    def e_(x0, y0, x1, y1):
        k = 15
        b = (y0 + y1) / 2
        return poli((x0, y0), (x1, y0), (x1, y0 + k), (x0 + g, y0 + k), (x0 + g, b - 7), (x1 - 4, b - 7), (x1 - 4, b + 7), (x0 + g, b + 7), (x0 + g, y1 - k), (x1, y1 - k), (x1, y1), (x0, y1))

    cima, baixo = (186, 254), (272, 340)
    fora, furo = a_(180, cima[0], 254, cima[1])
    fora2, furo2 = a_(191, baixo[0], 265, baixo[1])
    cheias = pathops.op(tinta(fora, fora2, m_(260, cima[0], 342, cima[1]), e_(351, cima[0], 411, cima[1])), tinta(furo, furo2), pathops.PathOp.DIFFERENCE)
    riscos = traco([letra(115, cima[0], 178, cima[1], "G"), letra(138, baixo[0], 192, baixo[1], "P"), letra(269, baixo[0], 324, baixo[1], "S"), letra(332, baixo[0], 387, baixo[1], "S")], g)
    return soma(traco([caixa(93, 157, 439, 377)], 11.0), cheias, riscos)


def lupa():
    k = 0.70710678 * 97
    return traco([circulo(218, 224, 97), [("M", (218 + k, 224 + k)), ("L", (396, 402)), ("E",)]], 25.0)


def engrenagem():
    cx, cy = 260.0, 261.0

    def em(eixo, ao_longo, lado):
        a = math.radians(eixo)
        return (cx + ao_longo * math.cos(a) - lado * math.sin(a), cy + ao_longo * math.sin(a) + lado * math.cos(a))

    d = [("M", em(-90, 116, -53))]
    for n in range(6):
        e = -90 + 60 * n
        d += [("L", em(e, 152, -40)), ("Q", em(e, 165, -36), em(e, 165, -24)), ("L", em(e, 165, 24)), ("Q", em(e, 165, 36), em(e, 152, 40)), ("L", em(e, 116, 48)),
              ("Q", em(e, 101, 58), em(e + 60, 116, -48))]
    d[0] = ("M", em(-90, 116, -48))
    d.append(("Z",))
    return traco([d, circulo(cx, cy, 57)], FINO)


def pincel():
    """A tela com o pincel, do cartão de personalizar."""
    R = pathops.LineCap.ROUND_CAP
    tela = [("M", (374, 63)), ("L", (112, 63)), ("Q", (66, 63), (66, 109)), ("L", (66, 332)), ("Q", (66, 379), (112, 379)), ("L", (418, 379)), ("Q", (464, 379), (464, 332)), ("L", (464, 156)), ("E",)]
    pes = [[("M", (198, 379)), ("L", (198, 458)), ("E",)], [("M", (330, 379)), ("L", (330, 458)), ("E",)]]
    cabo = [("M", (290, 199)), ("L", (400, 88)), ("Q", (432, 58), (450, 80)), ("Q", (462, 100), (440, 124)), ("L", (338, 226))]
    ponta = [("M", (143, 299)), ("L", (214, 299)), ("Q", (222, 285), (222, 252)), ("C", (222, 190), (312, 190), (314, 246)), ("C", (314, 286), (270, 299), (214, 299)), ("E",)]
    return soma(traco([tela, *pes], 27.0), traco([[("M", (143, 458)), ("L", (385, 458)), ("E",)], ponta, [*cabo, ("E",)]], 25.0, R))


def selo_g():
    """O disco do gamerscore, com o G vazado. Ocupa a célula inteira."""
    r, cx, cy = 80.0, 262.0, 262.0

    def p(a, raio=r):
        return (cx + raio * math.cos(math.radians(a)), cy + raio * math.sin(math.radians(a)))

    arco_g = [("M", p(-44)), *[("L", p(-44 - 276 * i / 40)) for i in range(1, 41)], ("L", (cx + 62, cy + 14)), ("L", (cx + 8, cy + 14)), ("E",)]
    return pathops.op(tinta(circulo(260, 260, 227)), traco([arco_g], 50.0), pathops.PathOp.DIFFERENCE)


def sacola():
    """A sacola cheia com a lateral vazada e as duas alças, como na loja do console."""
    corpo = pathops.op(tinta(caixa(154, 184, 366, 392, 22)), tinta(caixa(310, 208, 346, 368, 10)), pathops.PathOp.DIFFERENCE)

    def alca(x0, x1):
        m = (x0 + x1) / 2
        return [("M", (x0, 190)), ("L", (x0, 164)), ("C", (x0, 122), (x1, 122), (x1, 164)), ("L", (x1, 190)), ("E",)]

    return soma(corpo, traco([alca(196, 268), alca(240, 322)], 17.0))


def fechar():
    """O disco com as duas janelas, do pé da lista da loja."""
    de_tras = [("M", (232, 283)), ("L", (206, 283)), ("Q", (192, 283), (192, 269)), ("L", (192, 215)), ("Q", (192, 201), (206, 201)), ("L", (288, 201)), ("Q", (302, 201), (302, 215)), ("L", (302, 226)), ("E",)]
    return traco([circulo(260, 260, 123), de_tras, caixa(236, 238, 332, 312, 13)], 17.0)


def pontas(r=134.0, dentro=0.42, cx=260.0, cy=268.0):
    return poli(*[(cx + (r if k % 2 == 0 else r * dentro) * math.sin(math.radians(36 * k)), cy - (r if k % 2 == 0 else r * dentro) * math.cos(math.radians(36 * k))) for k in range(10)])


def lupa_da_loja():
    """A lupa da loja: fina, e com o cabo para a esquerda."""
    return traco([circulo(301, 215, 84), [("M", (240, 276)), ("L", (142, 374)), ("E",)]], 17.0)


def estrela():
    return soma(tinta(pontas()), traco([pontas()], 8.0))


def vazia():
    return pathops.op(estrela(), tinta(pontas(98.0, 0.42)), pathops.PathOp.DIFFERENCE)


def meia():
    return soma(vazia(), pathops.op(estrela(), tinta(caixa(0, 0, 260, 520)), pathops.PathOp.INTERSECTION))


def apps():
    """Os três quadros e o losango, de "Apps" na biblioteca."""
    colunas = [caixa(104, 104, 260, 420, 22), [("M", (104, 266)), ("L", (416, 266)), ("E",)]]
    canto = [("M", (230, 420)), ("L", (394, 420)), ("Q", (416, 420), (416, 398)), ("L", (416, 254)), ("E",)]
    return traco([*colunas, canto, poli((351, 86), (438, 173), (351, 260), (264, 173))], 24.0)


def grupos():
    """A estrela que vira lista, de "Grupos" na biblioteca."""
    k = 13 / 3
    e = [(343, 1030), (304, 1030), (292, 1005), (280, 1030), (251, 1037), (273, 1058), (267, 1087), (298, 1071)]
    p = [(260 + (x - 295) * k, 260 + (y - 1047) * k) for x, y in e]
    return traco([[("M", p[0]), *[("L", q) for q in p[1:]], ("E",)], *[[("M", (316, 260 + (y - 1047) * k)), ("L", (468, 260 + (y - 1047) * k)), ("E",)] for y in (1050, 1069)]], 24.0)


def funil():
    return traco([poli((98, 118), (422, 118), (299, 250), (299, 402), (221, 402), (221, 250))], 20.0)


def baixo():
    """A seta fina das caixas de escolha."""
    return traco([[("M", (92, 172)), ("L", (260, 340)), ("L", (428, 172)), ("E",)]], 24.0)


def canto():
    """O canto branco da opção em uso, com o visto vazado."""
    visto = traco([[("M", (330, 122)), ("L", (366, 158)), ("L", (438, 86)), ("E",)]], 22.0)
    return pathops.op(tinta(poli((0, 0), (520, 0), (520, 520))), visto, pathops.PathOp.DIFFERENCE)


# As marcas dos dois serviços de conversa, dos traçados do Simple Icons (CC0), numa caixa de 24.
DISCORD = "M20.317 4.3698a19.7913 19.7913 0 00-4.8851-1.5152.0741.0741 0 00-.0785.0371c-.211.3753-.4447.8648-.6083 1.2495-1.8447-.2762-3.68-.2762-5.4868 0-.1636-.3933-.4058-.8742-.6177-1.2495a.077.077 0 00-.0785-.037 19.7363 19.7363 0 00-4.8852 1.515.0699.0699 0 00-.0321.0277C.5334 9.0458-.319 13.5799.0992 18.0578a.0824.0824 0 00.0312.0561c2.0528 1.5076 4.0413 2.4228 5.9929 3.0294a.0777.0777 0 00.0842-.0276c.4616-.6304.8731-1.2952 1.226-1.9942a.076.076 0 00-.0416-.1057c-.6528-.2476-1.2743-.5495-1.8722-.8923a.077.077 0 01-.0076-.1277c.1258-.0943.2517-.1923.3718-.2914a.0743.0743 0 01.0776-.0105c3.9278 1.7933 8.18 1.7933 12.0614 0a.0739.0739 0 01.0785.0095c.1202.099.246.1981.3728.2924a.077.077 0 01-.0066.1276 12.2986 12.2986 0 01-1.873.8914.0766.0766 0 00-.0407.1067c.3604.698.7719 1.3628 1.225 1.9932a.076.076 0 00.0842.0286c1.961-.6067 3.9495-1.5219 6.0023-3.0294a.077.077 0 00.0313-.0552c.5004-5.177-.8382-9.6739-3.5485-13.6604a.061.061 0 00-.0312-.0286zM8.02 15.3312c-1.1825 0-2.1569-1.0857-2.1569-2.419 0-1.3332.9555-2.4189 2.157-2.4189 1.2108 0 2.1757 1.0952 2.1568 2.419 0 1.3332-.9555 2.4189-2.1569 2.4189zm7.9748 0c-1.1825 0-2.1569-1.0857-2.1569-2.419 0-1.3332.9554-2.4189 2.1569-2.4189 1.2108 0 2.1757 1.0952 2.1568 2.419 0 1.3332-.946 2.4189-2.1568 2.4189Z"
ZAP = "M17.472 14.382c-.297-.149-1.758-.867-2.03-.967-.273-.099-.471-.148-.67.15-.197.297-.767.966-.94 1.164-.173.199-.347.223-.644.075-.297-.15-1.255-.463-2.39-1.475-.883-.788-1.48-1.761-1.653-2.059-.173-.297-.018-.458.13-.606.134-.133.298-.347.446-.52.149-.174.198-.298.298-.497.099-.198.05-.371-.025-.52-.075-.149-.669-1.612-.916-2.207-.242-.579-.487-.5-.669-.51-.173-.008-.371-.01-.57-.01-.198 0-.52.074-.792.372-.272.297-1.04 1.016-1.04 2.479 0 1.462 1.065 2.875 1.213 3.074.149.198 2.096 3.2 5.077 4.487.709.306 1.262.489 1.694.625.712.227 1.36.195 1.871.118.571-.085 1.758-.719 2.006-1.413.248-.694.248-1.289.173-1.413-.074-.124-.272-.198-.57-.347m-5.421 7.403h-.004a9.87 9.87 0 01-5.031-1.378l-.361-.214-3.741.982.998-3.648-.235-.374a9.86 9.86 0 01-1.51-5.26c.001-5.45 4.436-9.884 9.888-9.884 2.64 0 5.122 1.03 6.988 2.898a9.825 9.825 0 012.893 6.994c-.003 5.45-4.437 9.884-9.885 9.884m8.413-18.297A11.815 11.815 0 0012.05 0C5.495 0 .16 5.335.157 11.892c0 2.096.547 4.142 1.588 5.945L.057 24l6.305-1.654a11.882 11.882 0 005.683 1.448h.005c6.554 0 11.89-5.335 11.893-11.893a11.821 11.821 0 00-3.48-8.413Z"


def marca(tracado, lado):
    from fontTools.svgLib.path import parse_path
    p = pathops.Path()
    k = lado / 24.0
    parse_path(tracado, TransformPen(p.getPen(), (k, 0, 0, k, 260 - lado / 2, 260 - lado / 2)))
    p.simplify(fix_winding=True)
    return p


def do_bloco(x, y):
    """Os dos blocos das Configurações foram lidos numa ampliação de 6 vezes, com o centro em (180, 180)."""
    k = 520 / 48 / 6
    return (260 + (x - 180) * k, 260 + (y - 180) * k)


def no_bloco(*d):
    return [(c, *[do_bloco(*q) for q in a]) for c, *a in d]


def rodinha(cx, cy):
    """A engrenagem pequena do canto dos ícones de ajuste: cheia, com oito dentes e o miolo vazado."""
    pts = []
    for n in range(8):
        a = math.radians(45 * n - 90)
        for lado, r in ((-0.30, 35), (-0.16, 48), (0.16, 48), (0.30, 35)):
            pts.append(do_bloco(cx + r * math.cos(a + lado), cy + r * math.sin(a + lado)))
    x, y = do_bloco(cx, cy)
    return pathops.op(tinta(poli(*pts)), tinta(circulo(x, y, 20 * 520 / 48 / 6)), pathops.PathOp.DIFFERENCE)


def rede():
    x, y = do_bloco(162, 152)
    ondas = [no_bloco(("M", (125, 110)), ("Q", (92, 152), (125, 194)), ("E",)), no_bloco(("M", (107, 94)), ("Q", (56, 152), (105, 209)), ("E",)),
             no_bloco(("M", (199, 110)), ("Q", (230, 150), (205, 188)), ("E",)), no_bloco(("M", (221, 94)), ("Q", (262, 142), (240, 184)), ("E",))]
    return soma(traco([circulo(x, y, 48), no_bloco(("M", (162, 180)), ("L", (162, 250)), ("E",)), *ondas], 25.0), rodinha(243, 243))


def cabos():
    ponta = no_bloco(("M", (135, 80)), ("C", (146, 90), (153, 103), (153, 118)), ("C", (153, 137), (146, 146), (135, 146)), ("C", (124, 146), (117, 137), (117, 118)), ("C", (117, 103), (124, 90), (135, 80)), ("Z",))
    corpo = no_bloco(("M", (179, 122)), ("L", (261, 122)), ("L", (249, 184)), ("Q", (247, 192), (239, 192)), ("L", (196, 192)), ("Q", (188, 192), (186, 184)), ("Z",))
    return traco([ponta, no_bloco(("M", (135, 146)), ("L", (135, 290)), ("E",)), no_bloco(("M", (193, 122)), ("L", (193, 81)), ("L", (243, 81)), ("L", (243, 122)), ("E",)),
                  corpo, no_bloco(("M", (217, 192)), ("L", (217, 290)), ("E",))], 25.0)


def energia():
    def volta(a0, a1):
        p = [do_bloco(150 + 69 * math.cos(math.radians(a0 + (a1 - a0) * i / 40)), 166 + 69 * math.sin(math.radians(a0 + (a1 - a0) * i / 40))) for i in range(41)]
        return poli(*p, fecha=False)

    folha = no_bloco(("M", (291, 166)), ("L", (238, 166)), ("C", (205, 166), (180, 191), (180, 223)), ("C", (180, 255), (205, 280), (236, 280)), ("C", (267, 280), (291, 255), (291, 223)), ("Z",))
    return traco([volta(-110, -276), volta(-70, -17), no_bloco(("M", (150, 70)), ("L", (150, 146)), ("E",)), folha, no_bloco(("M", (177, 283)), ("L", (256, 204)), ("E",))], 25.0)


def console():
    caixa_ = no_bloco(("M", (287, 200)), ("L", (287, 118)), ("L", (78, 118)), ("L", (78, 236)), ("L", (186, 236)), ("E",))
    x, y = do_bloco(257, 150)
    return soma(traco([caixa_, no_bloco(("M", (92, 150)), ("L", (182, 150)), ("E",))], 25.0), tinta(circulo(x, y, 13)), rodinha(243, 245))


def discos():
    r = [no_bloco(("M", (136, 84)), ("L", (292, 84)), ("L", (292, 178)), ("L", (136, 178)), ("Z",)), no_bloco(("M", (136, 96)), ("L", (79, 96)), ("L", (79, 168)), ("L", (136, 168)), ("E",)),
         no_bloco(("M", (79, 202)), ("L", (292, 202)), ("L", (292, 258)), ("L", (79, 258)), ("Z",)), no_bloco(("M", (107, 258)), ("L", (107, 287)), ("L", (292, 287)), ("L", (292, 258)), ("E",))]
    pontos = [circulo(*do_bloco(x, y), 7) for x in (99, 117) for y in (116, 132, 148)]
    return soma(traco(r, 25.0), tinta(*pontos, circulo(*do_bloco(250, 230), 13)))


def do_360(cy):
    """Os do guia do Xbox 360 foram lidos numa ampliação de 4,5 vezes, cada um na linha dele (`cy`)."""
    k = 14 / 4.5
    return lambda *pts: [(260 + (x - 97) * k, 260 + (y - cy) * k) for x, y in pts]


def cantos(cheia, r=9.0):
    """A forma com os cantos de fora um pouco redondos."""
    return soma(tinta(cheia), traco([cheia], r))


def pessoa_360():
    q = do_360(85)
    x, y = q((88, 51))[0]
    return soma(tinta(circulo(x, y, 59)), cantos(poli(*q((60, 96), (132, 73), (132, 146), (98, 146)))))


def grupo_360():
    q = do_360(267)

    def cabeca(cx, cy, r):
        x, y = q((cx, cy))[0]
        return circulo(x, y, r)

    meio = cantos(poli(*q((79, 278), (135, 264), (133, 327), (106, 327))))
    esquerda = cantos(poli(*q((40, 270), (68, 262), (72, 268), (57, 275), (70, 303), (59, 303))), 6.0)
    direita = cantos(poli(*q((116, 255), (118, 247), (155, 238), (154, 281), (147, 281), (145, 251))), 6.0)
    return soma(tinta(cabeca(93, 242, 50), cabeca(55, 246, 33), cabeca(127, 222, 33)), meio, esquerda, direita)


def envelope_360():
    q = do_360(448)
    dobra = traco([[("M", q((30, 407))[0]), ("L", q((97, 462))[0]), ("L", q((164, 407))[0]), ("E",)]], 22.0)
    return pathops.op(tinta(poli(*q((38, 412), (156, 412), (156, 491), (38, 491)))), dobra, pathops.PathOp.DIFFERENCE)


def sinal_360():
    q = do_360(630)
    x, y = q((97, 668))[0]
    sol = [("M", (x - 78, y)), *[("L", (x + 78 * math.cos(math.radians(a)), y + 78 * math.sin(math.radians(a)))) for a in range(180, 361, 6)], ("E",)]
    riscos = [[("M", q(a)[0]), ("L", q(b)[0]), ("E",)] for a, b in [((38, 666), (72, 666)), ((122, 666), (156, 666)), ((97, 599), (97, 643)), ((55, 622), (72, 643)), ((139, 622), (122, 643))]]
    return traco([sol, *riscos], 31.0, pathops.LineCap.ROUND_CAP)


def balao_360():
    q = do_360(812)
    (x0, y0), (x1, y1) = q((39, 751), (155, 832))
    return soma(tinta(caixa(x0, y0, x1, y1, 30)), tinta(poli(*q((76, 828), (119, 861), (111, 828)))))


def arcos_360(quais):
    """Os quartos do anel do controle, com o vão entre eles."""
    v = []
    for n in quais:
        pts = [(260 + 132 * math.cos(math.radians(a)), 260 + 132 * math.sin(math.radians(a))) for a in range(90 * n + 10, 90 * n + 81, 5)]
        v.append(poli(*pts, fecha=False))
    return v


def anel_360():
    return traco(arcos_360([0, 1, 3]), 22.0)


def anel_aceso_360():
    return traco(arcos_360([2]), 34.0)


def controle_360():
    """O controle cheio das abas de jogadores, com o botão do guia vazado."""
    q = lambda *pts: [(260 + (x - 21.5) * 14, 260 + (y - 18) * 14) for x, y in pts]
    corpo = cantos([("M", q((13.2, 8.8))[0]), ("L", q((15, 8.8))[0]), ("Q", *q((16.8, 9), (18.4, 10.6))), ("L", q((24.6, 10.6))[0]), ("Q", *q((26.2, 9), (28, 8.8))),
                    ("L", q((29.8, 8.8))[0]), ("Q", *q((31.4, 9), (32.2, 11.4))), ("C", *q((33.8, 16), (35.2, 21), (35.4, 25))), ("Q", *q((35.4, 27.4), (33.6, 27.4))),
                    ("C", *q((31.4, 27.2), (29.4, 21.8), (21.5, 21.8))), ("C", *q((13.6, 21.8), (11.6, 27.2), (9.4, 27.4))), ("Q", *q((7.6, 27.4), (7.6, 25))),
                    ("C", *q((7.8, 21), (9.2, 16), (10.8, 11.4))), ("Q", *q((11.6, 9), (13.2, 8.8))), ("Z",)], 14.0)
    x, y = q((21.5, 14.3))[0]
    return pathops.op(corpo, tinta(circulo(x, y, 31)), pathops.PathOp.DIFFERENCE)


def trofeu_360():
    """A taça trancada do cartão do jogador."""
    q = lambda *pts: [(260 + (x - 26.5) * 11, 260 + (y - 25.5) * 11) for x, y in pts]
    copo = tinta(poli(*q((14, 8.3), (34, 8.3), (33.6, 14), (31.5, 21), (26, 27.5), (24.5, 32), (24.5, 37), (27.5, 39), (27.5, 42.5), (17.5, 42.5), (17.5, 39), (20.6, 37), (20.6, 28.5), (16.5, 21.5), (14.4, 14))))
    alcas = traco([[("M", q((15, 11.5))[0]), ("C", *q((8.5, 10.5), (9.5, 20.5), (17, 21.5))), ("E",)], [("M", q((33, 11.5))[0]), ("C", *q((39.5, 10.5), (38.5, 20.5), (31, 21.5))), ("E",)]], 23.0)
    (x0, y0), (x1, y1) = q((28, 29.5), (43.7, 42.5))
    arco_ = [[("M", q((31, 30))[0]), ("L", q((31, 26.5))[0]), ("C", *q((31, 20.8), (40.7, 20.8), (40.7, 26.5))), ("L", q((40.7, 30))[0]), ("E",)]]
    tranca = soma(tinta(caixa(x0, y0, x1, y1, 14)), traco(arco_, 31.0))
    folga = soma(tinta(caixa(x0 - 20, y0 - 10, x1 + 20, y1 + 30, 14)), traco(arco_, 66.0), tinta(poli(*q((31, 30), (31, 25), (40.7, 25), (40.7, 30)))))
    return soma(pathops.op(soma(copo, alcas), folga, pathops.PathOp.DIFFERENCE), tranca)


MAPA = [("botao", 0xE000, botao), ("baloes", 0xE001, baloes), ("controle", 0xE002, controle), ("compartilhar", 0xE003, compartilhar),
        ("menu", 0xE004, menu), ("taca", 0xE005, taca), ("diamante", 0xE006, diamante),
        ("livros", 0xE007, livros), ("loja", 0xE008, loja), ("passe", 0xE009, passe), ("lupa", 0xE00A, lupa), ("engrenagem", 0xE00B, engrenagem),
        ("pincel", 0xE00C, pincel), ("selo_g", 0xE00D, selo_g),
        ("sacola", 0xE00E, sacola), ("fechar", 0xE00F, fechar), ("estrela", 0xE010, estrela), ("meia", 0xE011, meia), ("vazia", 0xE012, vazia), ("lupa_da_loja", 0xE013, lupa_da_loja),
        ("apps", 0xE014, apps), ("grupos", 0xE015, grupos), ("funil", 0xE016, funil), ("baixo", 0xE017, baixo), ("canto", 0xE018, canto),
        ("discord", 0xE019, lambda: marca(DISCORD, 510.0)), ("zap", 0xE01A, lambda: marca(ZAP, 470.0)),
        ("rede", 0xE01B, rede), ("cabos", 0xE01C, cabos), ("energia", 0xE01D, energia), ("console", 0xE01E, console), ("discos", 0xE01F, discos),
        ("pessoa_360", 0xE020, pessoa_360), ("grupo_360", 0xE021, grupo_360), ("envelope_360", 0xE022, envelope_360), ("sinal_360", 0xE023, sinal_360),
        ("balao_360", 0xE024, balao_360), ("anel_360", 0xE025, anel_360), ("anel_aceso_360", 0xE026, anel_aceso_360), ("controle_360", 0xE027, controle_360),
        ("trofeu_360", 0xE028, trofeu_360)]


def main():
    saida = Path(sys.argv[1])
    ordem, glifos, cmap = [".notdef"], {".notdef": TTGlyphPen(None).glyph()}, {}
    k = U * EM / CAIXA
    t = (k, 0, 0, -k, EM / 2 - 260 * k, EM / 2 + 260 * k)
    for nome, codigo, desenho in MAPA:
        pena = TTGlyphPen(None)
        desenho().draw(TransformPen(Cu2QuPen(pena, 1.0, reverse_direction=False), t))
        ordem.append(nome)
        glifos[nome] = pena.glyph()
        cmap[codigo] = nome
    fb = FontBuilder(EM, isTTF=True)
    fb.setupGlyphOrder(ordem)
    fb.setupCharacterMap(cmap)
    fb.setupGlyf(glifos)
    fb.setupHorizontalMetrics({n: (EM, 0) for n in ordem})
    fb.setupHorizontalHeader(ascent=EM, descent=0, lineGap=0)
    fb.setupOS2(sTypoAscender=EM, sTypoDescender=0, sTypoLineGap=0, usWinAscent=EM, usWinDescent=0, ulCodePageRange1=1)
    fb.setupNameTable({"familyName": "Tungsten Guia", "styleName": "Regular", "uniqueFontIdentifier": "Tungsten Guia 1.0",
                       "fullName": "Tungsten Guia", "psName": "TungstenGuia", "version": "Version 1.0"})
    fb.setupPost()
    glyf = fb.font["glyf"]
    for n in ordem:
        g = glyf[n]
        g.recalcBounds(glyf)
        fb.font["hmtx"][n] = (EM, getattr(g, "xMin", 0) or 0)
    fb.save(saida)
    print("ok", saida, len(ordem) - 1, "glifos", saida.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
