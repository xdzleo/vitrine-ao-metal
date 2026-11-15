"""A marca do Tungsten: um W grosso, em brasa. A mesma geometria serve ao ícone
(`icone_tungsten.py`) e à abertura (`abertura_camadas.py`).

Tudo é dado numa unidade `S` (o lado do ícone): quem chama escolhe o centro.
"""
import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import gaussian_filter

# Meia largura, meia altura e espessura do traço, em frações de S.
MEIA_LARGURA, MEIA_ALTURA, TRACO = 0.300, 0.215, 0.118
# O pico do meio fica abaixo do topo: é o que faz ler W, e não um zigue-zague.
PICO = -0.34

# A brasa, de cima para baixo: quase branca, âmbar, laranja, vermelho.
BRASA = [
    (0.00, (255, 240, 200)),
    (0.30, (255, 184, 77)),
    (0.66, (255, 122, 26)),
    (1.00, (238, 62, 12)),
]


def mix(a, b, t):
    return a + (b - a) * t


def blur(a, raio):
    return gaussian_filter(a.astype(np.float32), sigma=raio / 2.0, mode="nearest")


def cantos(cx, cy, S, escala=1.0):
    """Os cinco cantos do W (linha do meio do traço)."""
    w, h = MEIA_LARGURA * S * escala, MEIA_ALTURA * S * escala
    P = np.array([(-1, -1), (-0.5, 1), (0, PICO), (0.5, 1), (1, -1)], np.float32)
    return np.stack([cx + P[:, 0] * w, cy + P[:, 1] * h], 1)


def _contorno(pts, meia):
    """Contorno de uma polilinha grossa, com as junções em meia-esquadria."""
    def normal(a, b):
        d = b - a
        d = d / np.linalg.norm(d)
        return np.array([-d[1], d[0]])
    esq, dir_ = [], []
    n = len(pts)
    for i in range(n):
        if i in (0, n - 1):
            nn = normal(pts[0], pts[1]) if i == 0 else normal(pts[-2], pts[-1])
            esq.append(pts[i] + nn * meia)
            dir_.append(pts[i] - nn * meia)
            continue
        n1, n2 = normal(pts[i - 1], pts[i]), normal(pts[i], pts[i + 1])
        m = n1 + n2
        m = m / np.linalg.norm(m)
        k = meia / max(np.dot(m, n1), 0.2)
        esq.append(pts[i] + m * k)
        dir_.append(pts[i] - m * k)
    return [tuple(p) for p in esq] + [tuple(p) for p in reversed(dir_)]


def mascara(forma, cx, cy, S, escala=1.0, traco=1.0):
    """O W cheio, 0..1, num campo `forma` = (alto, largo). Devolve também o topo
    e o pé (para o degradê) e os cantos."""
    H, W = forma
    P = cantos(cx, cy, S, escala)
    th = TRACO * S * escala * traco
    h = MEIA_ALTURA * S * escala
    # As pontas de cima passam do topo e são cortadas retas; os pés também.
    d0 = (P[0] - P[1]) / np.linalg.norm(P[0] - P[1])
    d4 = (P[4] - P[3]) / np.linalg.norm(P[4] - P[3])
    pts = np.vstack([P[0] + d0 * th * 1.5, P[1:4], P[4] + d4 * th * 1.5])
    im = Image.new("L", (W, H), 0)
    ImageDraw.Draw(im).polygon(_contorno(pts, th / 2), fill=255)
    m = np.asarray(im, dtype=np.float32) / 255.0
    topo, pe = cy - h, cy + h + th * 0.36
    yy = np.arange(H, dtype=np.float32)[:, None]
    m = m * ((yy >= topo) & (yy <= pe))
    return blur(m, 1.2), topo, pe, P


def brasa(forma, topo, pe):
    """O degradê da brasa, de `topo` a `pe`, num campo (alto, largo, 3)."""
    H, W = forma
    t = np.clip((np.arange(H, dtype=np.float32) - topo) / (pe - topo), 0, 1)
    cor = np.zeros((H, 3), np.float32)
    for (t0, c0), (t1, c1) in zip(BRASA, BRASA[1:]):
        f = np.clip((t - t0) / (t1 - t0), 0, 1)[:, None]
        dentro = (t >= t0)[:, None]
        cor = np.where(dentro, mix(np.array(c0, np.float32), np.array(c1, np.float32), f), cor)
    return np.broadcast_to(cor[:, None, :], (H, W, 3)).copy()
