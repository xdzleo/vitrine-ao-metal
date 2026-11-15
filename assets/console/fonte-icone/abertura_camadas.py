"""As três camadas da abertura do Tungsten, 1024x640, em PNG (viram BC7 no build).

- boot-metal.png: o W em brasa do ícone sobre preto puro (preto = sem W).
- boot-luz.png:   R = halo do filamento, G = núcleo branco.
- boot-ordem.png: cinza = em que ponto do filamento (0..1) cada pixel acende.

Imprime também o caminho do filamento normalizado, para a ponta acesa no Rust.
Uso: python abertura_camadas.py <pasta de saída>
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import distance_transform_edt, gaussian_filter

OUT = Path(sys.argv[1]); OUT.mkdir(parents=True, exist_ok=True)
W, H = 2048, 1280          # desenhado em 2x
OW, OH = 1024, 640


def blur(a, r):
    return gaussian_filter(a.astype(np.float32), sigma=r / 2.0, mode="nearest")


def mask_from(fn):
    im = Image.new("L", (W, H), 0); fn(ImageDraw.Draw(im))
    return np.asarray(im, dtype=np.float32) / 255.0


def mix(a, b, t):
    return a + (b - a) * t


sys.path.insert(0, str(Path(__file__).parent))
import marca  # noqa: E402

S = 2048.0                 # a mesma unidade do ícone: o W é o mesmo
cx, cy = W / 2, H * 0.47
wmask, topo, pe, P = marca.mascara((H, W), cx, cy, S, 0.98)
th = marca.TRACO * S * 0.98

# ---- o corpo: o W em brasa, chapado, como no ícone (a camada ainda se chama
# "metal": é o que o shader mostra depois que o filamento passou)
metal = np.clip(marca.brasa((H, W), topo, pe) * wmask[..., None], 0, 255)

# ---- o filamento: corre pelo meio do traço
fil = np.vstack([P[0] + (P[1] - P[0]) * 0.05, P[1:4], P[4] + (P[3] - P[4]) * 0.05])
fl = [tuple(p) for p in fil]


def line_mask(width):
    return mask_from(lambda d: d.line(fl, fill=255, width=int(width), joint="curve"))


core = np.clip(blur(line_mask(0.016 * S), 0.004 * S) * 1.15, 0, 1)
# O halo: forte em volta do fio, largo por fora do W e fraco por dentro (é o que
# deixa o corpo em brasa baixa enquanto o fio ainda corre).
halo = blur(line_mask(0.03 * S), 0.02 * S) * 0.9 + blur(wmask, 0.07 * S) * (0.75 * (1 - wmask) + 0.22 * wmask)
halo = np.clip(halo, 0, 1)

# ---- a ordem: o comprimento do filamento até o ponto mais próximo, de 0 a 1
seg = np.linalg.norm(np.diff(fil, axis=0), axis=1)
acum = np.concatenate([[0], np.cumsum(seg)]); total = acum[-1]
ordem_px = np.full((H, W), -1.0, np.float32)
for i in range(len(seg)):
    n = int(seg[i] * 2) + 2
    for k in range(n):
        f = k / (n - 1)
        x, y = fil[i] + (fil[i + 1] - fil[i]) * f
        xi, yi = int(round(x)), int(round(y))
        if 0 <= xi < W and 0 <= yi < H:
            ordem_px[yi, xi] = (acum[i] + seg[i] * f) / total
_, (iy, ix) = distance_transform_edt(ordem_px < 0, return_indices=True)
ordem = ordem_px[iy, ix]


def save(arr, name, mode="RGB"):
    im = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8), mode)
    im.resize((OW, OH), Image.LANCZOS).save(OUT / name)


save(metal, "boot-metal.png")
save(np.dstack([halo * 255, core * 255, np.zeros_like(core)]), "boot-luz.png")
save(np.dstack([ordem * 255] * 3), "boot-ordem.png")

# O caminho, em coordenadas da textura (0..1), e onde cada canto cai no comprimento.
norm = [(round(float(x / W), 4), round(float(y / H), 4)) for x, y in fil]
print("CAMINHO", norm)
print("ACUM", [round(float(a / total), 4) for a in acum])

# Prévia: tudo aceso sobre preto, como no fim da animação.
m = np.asarray(Image.open(OUT / "boot-metal.png"), np.float32)
l = np.asarray(Image.open(OUT / "boot-luz.png"), np.float32) / 255
fio = l[..., :1] * np.array([255, 92, 15]) * 1.6 + l[..., 1:2] * np.array([255, 235, 200]) * 1.4
Image.fromarray(np.clip(m + fio, 0, 255).astype(np.uint8)).save(OUT / "previa.png")
print("ok")
