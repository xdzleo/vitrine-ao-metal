"""A marca do Matrix: uma grade de cinco por cinco luzes, com as acesas formando um M.

A mesma geometria serve ao ícone (`icone_matrix.py`), às camadas da abertura do tema Xbox
(`abertura_camadas.py`) e, no Rust, à intro do tema Matrix (`src/matrix_intro.rs`).
Desenho original: nada de imagem, letra ou logotipo de terceiros.
"""
import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import gaussian_filter

LADO = 5
# As acesas, linha por linha: as duas hastes e o V curto do meio.
DESENHO = ["#...#",
           "##.##",
           "#.#.#",
           "#...#",
           "#...#"]
# O vão entre as células, em frações da célula, e o canto delas.
VAO, CANTO = 0.24, 0.24

# A luz, da linha de cima à de baixo.
LUZ = [(0.00, (214, 255, 230)), (0.30, (92, 250, 160)), (0.62, (30, 222, 118)), (1.00, (8, 138, 74))]


def acesa(col, lin):
    return DESENHO[lin][col] == "#"


def mix(a, b, t):
    return a + (b - a) * t


def blur(a, raio):
    return gaussian_filter(a.astype(np.float32), sigma=raio / 2.0, mode="nearest")


def cor_da_luz(t):
    for (t0, c0), (t1, c1) in zip(LUZ, LUZ[1:]):
        if t <= t1:
            return mix(np.array(c0, np.float32), np.array(c1, np.float32), (t - t0) / (t1 - t0))
    return np.array(LUZ[-1][1], np.float32)


def celulas(cx, cy, lado):
    """(coluna, linha, x, y, tamanho) das 25 células de uma marca de `lado` por `lado`."""
    c = lado / (LADO + (LADO - 1) * VAO)
    passo = c * (1 + VAO)
    x0, y0 = cx - lado / 2, cy - lado / 2
    return [(i, j, x0 + i * passo, y0 + j * passo, c) for j in range(LADO) for i in range(LADO)]


def mascara(forma, cx, cy, lado, acesas=True):
    """As células acesas (ou as apagadas), 0..1, num campo `forma` = (alto, largo)."""
    im = Image.new("L", (forma[1], forma[0]), 0)
    d = ImageDraw.Draw(im)
    for i, j, x, y, c in celulas(cx, cy, lado):
        if acesa(i, j) == acesas:
            d.rounded_rectangle([x, y, x + c, y + c], radius=c * CANTO, fill=255)
    return np.asarray(im, np.float32) / 255.0


def luz(forma, cy, lado):
    """O degradê da luz, do topo ao pé da marca, num campo (alto, largo, 3)."""
    ys = np.clip((np.arange(forma[0], dtype=np.float32) - (cy - lado / 2)) / lado, 0, 1)
    linha = np.array([cor_da_luz(float(t)) for t in ys], np.float32)
    return np.broadcast_to(linha[:, None, :], (forma[0], forma[1], 3)).copy()
