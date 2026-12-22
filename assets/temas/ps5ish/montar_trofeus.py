"""As imagens dos troféus que o tema de origem não traz, desenhadas aqui: a platina, o emblema do
nível, a placa do troféu que ainda não saiu e as quatro pirâmides da raridade.

Tudo é desenho nosso (curvas e degradês), nas proporções da tela do console. Uso:
    python montar_trofeus.py
"""
from pathlib import Path
import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter

AQUI = Path(__file__).parent / "imagens"
Z = 3  # cada unidade do desenho vira Z pixels antes de reduzir


def curva(p0, p1, p2, p3, n=40):
    t = np.linspace(0, 1, n)[:, None]
    p0, p1, p2, p3 = map(np.array, (p0, p1, p2, p3))
    return [tuple(v) for v in (1 - t) ** 3 * p0 + 3 * (1 - t) ** 2 * t * p1 + 3 * (1 - t) * t * t * p2 + t ** 3 * p3]


class Folha:
    def __init__(s, w, h):
        s.w, s.h = w, h
        s.cor = np.zeros((h * Z, w * Z, 3), np.float32)
        s.alfa = np.zeros((h * Z, w * Z), np.float32)
        s.y, s.x = np.mgrid[0 : h * Z, 0 : w * Z].astype(np.float32) / Z

    def poligono(s, pontos, suave=0.0):
        m = Image.new("L", (s.w * Z, s.h * Z), 0)
        ImageDraw.Draw(m).polygon([(x * Z, y * Z) for x, y in pontos], fill=255)
        return s._m(m, suave)

    def linha(s, pontos, grossa, fecha=False, suave=0.0):
        m = Image.new("L", (s.w * Z, s.h * Z), 0)
        d = ImageDraw.Draw(m)
        p = [(x * Z, y * Z) for x, y in pontos]
        if fecha: p = p + p[:1]
        d.line(p, fill=255, width=round(grossa * Z), joint="curve")
        r = grossa * Z / 2
        for x, y in p: d.ellipse((x - r, y - r, x + r, y + r), fill=255)
        return s._m(m, suave)

    def _m(s, m, suave):
        if suave: m = m.filter(ImageFilter.GaussianBlur(suave * Z))
        return np.asarray(m, np.float32) / 255

    def disco(s, cx, cy, r, rampa=1.0):
        return np.clip((r - np.hypot(s.x - cx, s.y - cy)) / rampa + 0.5, 0, 1)

    def pinta(s, m, cor, forca=1.0):
        """`cor`: um tom, ou um tom por pixel."""
        a = m * forca
        c = np.broadcast_to(np.asarray(cor, np.float32), s.cor.shape)
        fora = a + s.alfa * (1 - a)
        com = np.where(fora > 1e-6, (a / np.maximum(fora, 1e-6)), 0)[..., None]
        s.cor = s.cor * (1 - com) + c * com
        s.alfa = fora

    def degrade(s, v, paradas):
        t, c = zip(*paradas)
        return np.stack([np.interp(v, t, [k[i] for k in c]) for i in range(3)], -1)

    def grava(s, nome, caixa, tam):
        a = np.clip(s.alfa, 0, 1)[..., None]
        # Reduz já multiplicado: a borda não ganha halo.
        pre = np.concatenate([s.cor * a, a * 255], -1)
        x0, y0, x1, y1 = [round(v * Z) for v in caixa]
        planos = [Image.fromarray(pre[y0:y1, x0:x1, k]).resize(tam, Image.LANCZOS) for k in range(4)]
        p = np.stack([np.asarray(q) for q in planos], -1)
        al = np.clip(p[..., 3:], 0, 255)
        rgb = np.clip(np.where(al > 0.5, p[..., :3] * 255 / np.maximum(al, 0.5), 0), 0, 255)
        Image.fromarray(np.concatenate([rgb, al], -1).round().astype(np.uint8), "RGBA").save(AQUI / nome, optimize=True)
        print(nome, tam)


def espelho(p, eixo): return [(2 * eixo - x, y) for x, y in p]


def platina():
    f = Folha(690, 720)
    E = 345
    cx, cy, r = E, 197, 139
    prata = f.degrade(f.y, [(140, (120, 222, 232)), (230, (150, 214, 222)), (320, (196, 212, 214)), (450, (206, 208, 206)), (560, (188, 190, 188)), (640, (150, 152, 150))])
    # Os dois dedos de cima, que seguram a esfera.
    dedo = curva((190, 146), (150, 190), (138, 262), (190, 318)) + curva((190, 318), (240, 368), (292, 384), (306, 470)) + curva((306, 470), (308, 520), (304, 560), (296, 598)) \
        + [(345, 600), (345, 320)] + curva((280, 322), (228, 300), (186, 226), (194, 148))
    # Os de baixo, mais finos.
    baixo = curva((166, 352), (214, 430), (262, 452), (266, 520)) + curva((266, 520), (268, 548), (262, 566), (256, 584)) + [(300, 604)] + curva((300, 590), (304, 510), (300, 440), (244, 402)) + curva((244, 402), (214, 384), (190, 368), (166, 352))
    pe = curva((256, 566), (250, 604), (222, 612), (217, 640)) + curva((217, 640), (240, 662), (450, 662), (473, 640)) + curva((473, 640), (468, 612), (440, 604), (434, 566)) + [(400, 580), (290, 580)]
    f.pinta(f.poligono(pe), f.degrade(f.x, [(215, (120, 122, 120)), (262, (214, 216, 214)), (320, (232, 234, 232)), (362, (128, 130, 126)), (410, (176, 178, 175)), (440, (206, 208, 206)), (474, (112, 114, 112))]))
    f.pinta(f.linha(curva((219, 642), (250, 662), (440, 662), (471, 642)), 5, suave=1.5), (70, 72, 74), 0.75)
    for lado in (0, 1):
        m = (lambda p: p) if lado == 0 else (lambda p: espelho(p, E))
        esc = 1.0 if lado == 0 else 0.93
        f.pinta(f.poligono(m(baixo)), prata * esc)
        f.pinta(f.linha(m(curva((172, 356), (220, 428), (268, 452), (272, 520)) + curva((272, 520), (274, 550), (268, 570), (262, 584))), 5, suave=1.5), (252, 252, 250), 0.85)
        f.pinta(f.linha(m(curva((226, 392), (300, 432), (312, 510), (294, 594))), 6, suave=1.2), (26, 30, 34), 0.95)
    for lado in (0, 1):
        m = (lambda p: p) if lado == 0 else (lambda p: espelho(p, E))
        f.pinta(f.poligono(m(dedo)), prata if lado == 0 else prata * 0.95)
        # A luz na quina de fora e a sombra por dentro.
        f.pinta(f.linha(m(curva((184, 156), (152, 200), (146, 262), (196, 314)) + curva((196, 314), (246, 364), (298, 384), (312, 470))), 7, suave=2.5), (246, 250, 250), 0.8)
    # A faceta escura da direita do pé.
    f.pinta(f.poligono(curva((352, 440), (380, 420), (404, 402), (420, 392)) + curva((420, 392), (390, 450), (382, 520), (398, 596)) + [(352, 612)], 5), f.degrade(f.y, [(400, (150, 152, 148)), (470, (92, 95, 90)), (600, (120, 122, 118))]), 0.92)
    f.pinta(f.poligono(curva((352, 470), (368, 500), (372, 560), (356, 604)) + [(352, 604)], 4), (206, 208, 200), 0.8)
    # A luz que desce da esfera pelo meio.
    luz = f.poligono(curva((262, 318), (300, 356), (322, 392), (332, 470)) + [(340, 560), (350, 560)] + curva((358, 470), (368, 392), (392, 356), (428, 318)), 5)
    f.pinta(luz, f.degrade(f.y, [(310, (150, 240, 250)), (400, (206, 250, 250)), (470, (214, 240, 236)), (560, (206, 208, 204))]), np.interp(f.y, [320, 430, 560], [1, 0.95, 0.0]))
    # A esfera: o fio escuro em volta, a borda de luz, o vidro.
    f.pinta(f.disco(cx, cy, r + 9, 5) * (f.y < 330), (18, 40, 58), np.interp(f.y, [70, 130, 300, 330], [0, 0.85, 0.7, 0]))
    f.pinta(f.disco(cx, cy, r), f.degrade(f.y, [(56, (112, 226, 250)), (190, (96, 206, 246)), (330, (186, 248, 252))]))
    d = np.hypot(f.x - cx, f.y - cy) / r
    vidro = f.degrade(f.y + (f.x - cx) * -0.10, [(64, (52, 150, 240)), (120, (34, 96, 226)), (185, (46, 72, 206)), (232, (58, 122, 226)), (285, (96, 200, 244)), (336, (196, 250, 253))])
    escuro = np.exp(-(((f.x - 408) / 70) ** 2 + ((f.y - 158) / 74) ** 2))[..., None]
    vidro = vidro * (1 - 0.55 * escuro) + np.array([24, 22, 128], np.float32) * 0.55 * escuro
    claro = np.exp(-(((f.x - 236) / 46) ** 2 + ((f.y - 210) / 84) ** 2))[..., None]
    vidro = vidro * (1 - 0.65 * claro) + np.array([92, 190, 250], np.float32) * 0.65 * claro
    f.pinta(f.disco(cx, cy, r - 7, 4), vidro)
    f.pinta(f.disco(cx, cy, r - 1) * np.clip((d - 0.86) / 0.12, 0, 1), (140, 236, 252), 0.55)
    # O reflexo no alto, à esquerda.
    f.pinta(np.exp(-(((f.x - 284) / 26) ** 2 + ((f.y - 122) / 19) ** 2)), (236, 250, 255), 0.95)
    f.pinta(np.exp(-(((f.x - 330) / 70) ** 2 + ((f.y - 82) / 12) ** 2)) * f.disco(cx, cy, r - 6, 6), (190, 236, 255), 0.45)
    # Os quatro sinais.
    s = (206, 220, 255)
    f.pinta(f.linha([(276, 144), (331, 144), (331, 196), (276, 196)], 8, True), s, 0.95)
    f.pinta(f.linha([(388, 136), (421, 195), (355, 195)], 8, True), s, 0.95)
    f.pinta(f.linha([(279, 222), (331, 272)], 9), s, 0.95)
    f.pinta(f.linha([(331, 222), (279, 272)], 9), s, 0.95)
    f.pinta(f.linha([(388 + 31 * np.cos(a), 245 + 31 * np.sin(a)) for a in np.linspace(0, 6.283, 60)], 8), s, 0.95)
    f.grava("Trophy_Platinum.png", (150, 50, 540, 662), (195, 306))


def taca_cheia(E, y, k=1.0):
    """A taça dos ícones: o copo, as duas alças (com o vão), a haste e o pé. `E`: o eixo; `y`: o alto."""
    P = lambda dx, dy: (E + dx * k, y + dy * k)
    copo = [P(-55, 0), P(55, 0)] + curva(P(56, 0), P(56, 70), P(46, 112), P(18, 136)) + curva(P(18, 136), P(12, 170), P(18, 190), P(36, 212)) + [P(36, 228), P(-36, 228), P(-36, 212)] \
        + curva(P(-36, 212), P(-18, 190), P(-12, 170), P(-18, 136)) + curva(P(-18, 136), P(-46, 112), P(-56, 70), P(-56, 0))
    alca = [P(-40, 7), P(-106, 7)] + curva(P(-106, 7), P(-114, 7), P(-114, 14), P(-113, 20)) + curva(P(-113, 20), P(-106, 78), P(-70, 122), P(-18, 136)) + [P(0, 136), P(0, 7)]
    vao = [P(-93, 26), P(-60, 26)] + curva(P(-60, 26), P(-60, 66), P(-50, 88), P(-34, 110)) + curva(P(-34, 110), P(-68, 92), P(-88, 62), P(-93, 26))
    return copo, alca, vao


def desenha_taca(f, E, y, k):
    copo, alca, vao = taca_cheia(E, y, k)
    m = f.poligono(copo)
    for g in (lambda p: p, lambda p: espelho(p, E)):
        m = np.maximum(m, f.poligono(g(alca)) * (1 - f.poligono(g(vao))))
    return m


def oculto():
    # 4,4 unidades por pixel de 1080: a caixa de 118 mede 519.
    f = Folha(520, 520)
    c = 259.6
    hexa = [(c, c - 213), (c + 189, c - 107), (c + 189, c + 107), (c, c + 213), (c - 189, c + 107), (c - 189, c - 107)]
    m = f.poligono(hexa, 9)
    m = np.clip((m - 0.5) * 9 + 0.5, 0, 1)  # os cantos arredondados
    f.pinta(m, (57, 60, 69))
    f.pinta(desenha_taca(f, 243, 128, 1.0), (255, 255, 255))
    # O cadeado, com a folga em volta.
    x0, y0, x1, y1 = 288, 318, 396, 396
    corpo = lambda g: f.poligono([(x0 - g, y0 - g + 10), (x0 - g + 10, y0 - g), (x1 + g - 10, y0 - g), (x1 + g, y0 - g + 10), (x1 + g, y1 + g - 10), (x1 + g - 10, y1 + g), (x0 - g + 10, y1 + g), (x0 - g, y1 + g - 10)])
    ex = (x0 + x1) / 2
    arco = [(ex - 31, 330)] + [(ex - 31 * np.cos(a), 300 - 31 * np.sin(a)) for a in np.linspace(0, np.pi, 30)] + [(ex + 31, 330)]
    vao = f.poligono(arco)
    f.pinta(np.maximum(np.maximum(corpo(9), f.linha(arco, 32)), 0), (57, 60, 69))
    f.pinta(np.maximum(corpo(0), f.linha(arco, 15) * (f.y < 325)), (255, 255, 255))
    f.pinta(np.maximum(f.disco(ex, 350, 14), f.poligono([(ex - 6, 354), (ex + 6, 354), (ex + 7, 378), (ex - 7, 378)])), (57, 60, 69))
    f.grava("Trofeu_Oculto.png", (0, 0, 519, 519), (372, 372))


def nivel():
    # O emblema do nível: 8 unidades por pixel de 1080, 68×64.
    f = Folha(560, 530)
    D = 90  # o recorte de onde as medidas saíram começava em 90
    X = lambda p: [(x - D + 10, y - 100) for x, y in p]
    ex = 358 - D + 10
    claro = f.degrade(f.y, [(10, (206, 128, 124)), (60, (238, 170, 160)), (200, (232, 158, 134)), (400, (214, 146, 142)), (510, (226, 140, 160))])
    cy = 262
    f.pinta(f.disco(ex, cy, 256), (128, 54, 62))
    f.pinta(f.disco(ex, cy, 256) - f.disco(ex, cy, 250), (222, 150, 146), 0.8)
    f.pinta(f.disco(ex, cy, 241), claro)
    f.pinta(f.disco(ex, cy, 196), f.degrade(f.y + (f.x - ex) * 0.25, [(70, (164, 72, 70)), (260, (160, 62, 66)), (440, (118, 48, 60))]))
    f.pinta(f.disco(ex, cy, 200, 10) - f.disco(ex, cy, 190, 14), (112, 42, 50), 0.6)
    # A sombra da taça e ela.
    ty = 243 - 100
    m = desenha_taca(f, ex, ty, 1.22)
    s = np.asarray(Image.fromarray((m * 255).astype(np.uint8)).transform((f.w * Z, f.h * Z), Image.AFFINE, (1, 0, -14 * Z, 0, 1, -14 * Z)).filter(ImageFilter.GaussianBlur(9 * Z)), np.float32) / 255
    f.pinta(s * f.disco(ex, cy, 194), (70, 24, 36), 0.6)
    # As asas: três fitas de cada lado, que descem e se juntam no pé.
    base = f.poligono([(ex - 200, 405), (ex + 200, 405), (ex + 150, 480), (ex, 512), (ex - 150, 480)], 3)
    f.pinta(base * f.disco(ex, cy, 256), (126, 48, 62))
    for g in (lambda p: p, lambda p: espelho(p, ex)):
        fitas = [
            [(12, 278), (60, 328)] + curva((60, 328), (120, 356), (170, 372), (196, 400)) + curva((196, 400), (216, 424), (206, 470), (236, 490)) + [(ex, 497)],
            [(26, 348), (66, 376)] + curva((66, 376), (110, 396), (150, 408), (166, 428)) + [(172, 470)],
            [(60, 418), (84, 430), (126, 444), (134, 466)],
        ]
        for n, p in enumerate(fitas):
            f.pinta(f.linha(g(p), 36 - 4 * n), (110, 40, 54))
        for n, p in enumerate(fitas):
            f.pinta(f.linha(g(p), 27 - 2 * n), claro)
    pe = np.clip((f.y - 488) / 3, 0, 1) * f.disco(ex, cy, 250) * (np.abs(f.x - ex) < 92)
    f.pinta(pe, claro)
    f.pinta(m, f.degrade(f.y, [(143, (240, 186, 164)), (300, (228, 156, 138)), (420, (238, 176, 156))]))
    f.grava("Nivel.png", (0, 0, 556, 524), (272, 256))


def raridade():
    # A pirâmide: 12 unidades por pixel. As quatro faixas, do topo ao pé.
    for n in range(4):
        f = Folha(300, 240)
        topo, pe, ex, meia = 4, 236, 146, 140
        larg = lambda y: meia * (y - topo) / (pe - topo)
        for k, (a, b) in enumerate([(topo, 78), (90, 128), (140, 180), (192, pe)]):
            m = f.poligono([(ex - larg(a), a), (ex + larg(a), a), (ex + larg(b), b), (ex - larg(b), b)])
            f.pinta(m, (255, 255, 255), 1.0 if k == n else 0.33)
        f.grava(f"Raridade_{n + 1}.png", (0, 0, 292, 240), (96, 79))


if __name__ == "__main__":
    platina(); oculto(); nivel(); raridade()
